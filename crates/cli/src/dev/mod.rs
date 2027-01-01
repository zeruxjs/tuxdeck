//! Local developer tools. No privileged TuxDeck daemon endpoints.
mod keys;
mod network;
mod packages;
mod project;
mod random;

use std::{
    env, fs,
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    process::Command,
};
type Result<T = ()> = io::Result<T>;

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

fn check(ok: bool, message: &str) -> Result {
    if ok { Ok(()) } else { Err(invalid(message)) }
}

fn print_line(text: &str) -> Result {
    writeln!(io::stdout().lock(), "{text}")
}

fn tool(name: &str) -> Command {
    let path = match name {
        "nginx" => "/usr/sbin/nginx".into(),
        "brew" => [
            "/home/linuxbrew/.linuxbrew/bin/brew",
            "/opt/homebrew/bin/brew",
            "/usr/local/bin/brew",
        ]
        .into_iter()
        .find(|p| Path::new(p).is_file())
        .unwrap_or("/usr/bin/brew")
        .into(),
        "certbot" if !Path::new("/usr/bin/certbot").exists() => "/snap/bin/certbot".into(),
        _ => format!("/usr/bin/{name}"),
    };
    Command::new(path)
}

fn run(cmd: &mut Command) -> Result {
    let status = cmd.status().map_err(|e| {
        io::Error::other(format!(
            "Cannot start {} ({e}). Check that the tool is installed.",
            cmd.get_program().to_string_lossy()
        ))
    })?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "{} failed ({status})",
            cmd.get_program().to_string_lossy()
        )))
    }
}

fn capture(cmd: &mut Command) -> Result<String> {
    let output = cmd
        .stderr(std::process::Stdio::inherit())
        .output()
        .map_err(|e| {
            io::Error::other(format!(
                "Cannot start {} ({e})",
                cmd.get_program().to_string_lossy()
            ))
        })?;
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "{} failed ({})",
            cmd.get_program().to_string_lossy(),
            output.status
        )));
    }
    String::from_utf8(output.stdout).map_err(io::Error::other)
}

fn admin(program: &str) -> Result<Command> {
    check(
        Path::new(program).is_file(),
        "Required tool missing. See tux help or the CLI guide.",
    )?;
    let mut cmd = tool("sudo");
    cmd.args(["--", program]);
    Ok(cmd)
}

fn valid_name(name: &str) -> bool {
    name.len() <= 128
        && name
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

fn domain(name: &str) -> bool {
    name.len() <= 253
        && name.split('.').all(|part| {
            valid_name(part) && part.len() <= 63 && !part.contains('_') && !part.ends_with('-')
        })
}

fn private_dir(path: &Path) -> Result {
    match fs::DirBuilder::new().mode(0o700).create(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            let meta = fs::symlink_metadata(path)?;
            check(
                meta.is_dir()
                    && meta.mode() & 0o077 == 0
                    && meta.uid() == fs::metadata("/proc/self")?.uid(),
                "Expected an owned, private directory (0700), without symlinks.",
            )
        }
        Err(e) => Err(e),
    }
}

fn state() -> Result<PathBuf> {
    let root = env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or_else(|| invalid("HOME must be absolute"))?
        .join(".tuxdeck");
    private_dir(&root)?;
    Ok(root)
}

fn write_new(path: &Path, data: &[u8]) -> Result {
    let mut file = fs::OpenOptions::new()
        .mode(0o600)
        .create_new(true)
        .write(true)
        .open(path)?;
    file.write_all(data)?;
    file.sync_all()
}

/// Parse option/value pairs strictly. A typo must never select a default action.
struct Options<'a>(std::collections::BTreeMap<&'a str, &'a str>);
impl<'a> Options<'a> {
    fn parse(args: &'a [String], allowed: &[&str]) -> Result<Self> {
        let mut entries = std::collections::BTreeMap::new();
        for pair in args.chunks(2) {
            let [flag, value] = pair else {
                return Err(invalid("Missing option value"));
            };
            check(
                allowed.contains(&flag.as_str())
                    && !value.is_empty()
                    && !value.starts_with("--")
                    && entries.insert(flag.as_str(), value.as_str()).is_none(),
                "Unexpected, duplicate or empty option. See command help.",
            )?;
        }
        Ok(Self(entries))
    }
    fn get(&self, key: &str) -> Option<&'a str> {
        self.0.get(key).copied()
    }
    fn require(&self, key: &str) -> Result<&'a str> {
        self.get(key)
            .ok_or_else(|| invalid(&format!("Expected {key} VALUE")))
    }
}

pub fn dispatch(name: &str, args: &[String]) -> Result {
    check(
        fs::metadata("/proc/self")?.uid() != 0,
        "Run tux as a normal user. Privileged tools prompt separately.",
    )?;
    match name {
        "doctor" if args.is_empty() => {
            for name in [
                "ssh-keygen",
                "openssl",
                "certbot",
                "nginx",
                "docker",
                "git",
                "apt-get",
                "flatpak",
                "snap",
                "brew",
                "ip",
                "ss",
                "nmcli",
                "python3",
                "curl",
                "gpg",
                "sudo",
            ] {
                let program = tool(name);
                let path = Path::new(program.get_program());
                print_line(&format!(
                    "{name:<14} {}",
                    if path.is_file() {
                        path.display().to_string()
                    } else {
                        "missing".to_owned()
                    }
                ))?;
            }
            Ok(())
        }
        "ssh" => keys::ssh(args),
        "cert" => keys::cert(args),
        "random" => random::generate(args),
        "ip" => network::ip(args),
        "port" => network::port(args),
        "proxy" => project::proxy(args),
        "docker" | "git" => project::project(name, args),
        "apt" | "brew" | "flatpak" | "snap" | "packages" | "update" => {
            packages::dispatch(name, args)
        }
        _ => Err(super::usage()),
    }
}
