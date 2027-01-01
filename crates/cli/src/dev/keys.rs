use super::*;
use std::net::IpAddr;

fn fresh(path: &Path) -> Result {
    fs::DirBuilder::new().mode(0o700).create(path).map_err(|e| {
        io::Error::new(
            e.kind(),
            format!(
                "Cannot create {} ({e}). Choose a new name or directory.",
                path.display()
            ),
        )
    })
}

fn key_dir(name: &str) -> Result<PathBuf> {
    check(
        valid_name(name),
        "Use a key name starting with a letter or digit, followed by letters, digits, dots, underscores or hyphens",
    )?;
    let keys = state()?.join("keys");
    private_dir(&keys)?;
    Ok(keys.join(name))
}

fn import(args: &[String]) -> Result {
    let opts = Options::parse(args, &["--host", "--name", "--cert"])?;
    if let Some(file) = opts.get("--cert") {
        check(
            opts.get("--host").is_none(),
            "Choose a certificate or public key",
        )?;
        let dir = key_dir(opts.require("--name")?)?;
        let path = Path::new(file);
        let meta = fs::symlink_metadata(path)?;
        check(
            meta.is_file() && meta.len() <= 65536,
            "Expected one small OpenSSH certificate",
        )?;
        let contents = fs::read_to_string(path)?;
        let line = contents.trim_end();
        check(
            !line.chars().any(char::is_control)
                && line
                    .split_whitespace()
                    .next()
                    .is_some_and(|kind| kind.ends_with("-cert-v01@openssh.com")),
            "Invalid OpenSSH certificate line",
        )?;
        let fingerprint = |path: &Path| -> Result<String> {
            let info = capture(tool("ssh-keygen").arg("-lf").arg(path))?;
            info.split_whitespace()
                .nth(1)
                .map(str::to_owned)
                .ok_or_else(|| invalid("Missing fingerprint"))
        };
        let expected = fingerprint(&dir.join("identity.pub"))?;
        let temp = dir.join(format!(".cert-{}", std::process::id()));
        write_new(&temp, format!("{line}\n").as_bytes())?;
        let result = fingerprint(&temp).and_then(|actual| {
            check(
                expected == actual,
                "Certificate does not match the stored public key",
            )?;
            fs::hard_link(&temp, dir.join("identity-cert.pub"))
        });
        fs::remove_file(temp)?;
        return result;
    }
    let line = opts.require("--host")?;
    check(
        line.len() <= 16384 && !line.chars().any(char::is_control),
        "Provide one OpenSSH public key line",
    )?;
    let mut fields = line.split_whitespace();
    let ty = fields.next().unwrap_or_default();
    check(
        matches!(
            ty,
            "ssh-ed25519"
                | "ssh-rsa"
                | "ecdsa-sha2-nistp256"
                | "ecdsa-sha2-nistp384"
                | "ecdsa-sha2-nistp521"
        ) && fields.next().is_some(),
        "Expected an OpenSSH public key, without options",
    )?;
    let name = opts
        .get("--name")
        .or_else(|| {
            line.split_whitespace()
                .nth(2)
                .and_then(|s| s.split('@').next())
        })
        .ok_or_else(|| invalid("Supply --name or a trailing key comment"))?;
    let dir = key_dir(name)?;
    fresh(&dir)?;
    let public = dir.join("identity.pub");
    write_new(&public, format!("{line}\n").as_bytes())?;
    if let Err(e) = run(tool("ssh-keygen").arg("-lf").arg(&public)) {
        fs::remove_file(public)?;
        fs::remove_dir(dir)?;
        return Err(e);
    }
    print_line(&format!(
        "Saved public key {name} locally. No login access granted."
    ))
}

pub fn ssh(args: &[String]) -> Result {
    let Some((op, rest)) = args.split_first() else {
        return Err(super::super::usage());
    };
    match op.trim_start_matches("--") {
        "add" => import(rest),
        "create" => {
            let opts = Options::parse(rest, &["--name", "--type", "--comment", "--bits"])?;
            let name = opts.require("--name")?;
            let dir = key_dir(name)?;
            let mut cmd = tool("ssh-keygen");
            let ty = opts.get("--type").unwrap_or("ed25519");
            match ty {
                "ed25519" if opts.get("--bits").is_none() => {}
                "rsa" => {
                    let bits = opts.get("--bits").unwrap_or("4096");
                    check(matches!(bits, "3072" | "4096"), "Use RSA 3072 or 4096")?;
                    cmd.args(["-b", bits]);
                }
                _ => return Err(invalid("Use ed25519 or rsa. Only RSA accepts --bits")),
            }
            let comment = opts.get("--comment").unwrap_or(name);
            check(
                comment.len() <= 256 && !comment.chars().any(char::is_control),
                "Invalid comment",
            )?;
            fresh(&dir)?;
            run(cmd
                .args(["-t", ty, "-C", comment, "-f"])
                .arg(dir.join("identity")))
        }
        "get" => {
            let opts = Options::parse(rest, &["--name", "--type", "--out"])?;
            let dir = key_dir(opts.require("--name")?)?;
            let ty = opts.get("--type").unwrap_or("public");
            check(
                ty == "private" || opts.get("--out").is_none(),
                "--out only applies to private key export",
            )?;
            let path = dir.join(match ty {
                "id" | "public" => "identity.pub",
                "private" => "identity",
                "cert" => "identity-cert.pub",
                _ => return Err(invalid("Use id, public, private or cert")),
            });
            let meta = fs::symlink_metadata(&path)?;
            check(
                meta.is_file() && meta.len() <= 65536,
                "Expected a small regular key file",
            )?;
            match ty {
                "id" => run(tool("ssh-keygen").arg("-lf").arg(path)),
                "private" => match opts.get("--out") {
                    Some(dest) => write_new(Path::new(dest), &fs::read(path)?),
                    None => print_line(&path.display().to_string()),
                },
                _ => io::stdout().lock().write_all(&fs::read(path)?),
            }
        }
        "list" if rest.is_empty() => {
            let root = state()?.join("keys");
            private_dir(&root)?;
            for entry in fs::read_dir(root)? {
                let entry = entry?;
                if entry.file_type()?.is_dir() && entry.path().join("identity.pub").is_file() {
                    print_line(&entry.file_name().to_string_lossy())?;
                }
            }
            Ok(())
        }
        _ => Err(invalid("See tux ssh --help")),
    }
}

pub fn cert(args: &[String]) -> Result {
    let Some((op, rest)) = args.split_first() else {
        return Err(invalid("Choose local or online"));
    };
    match op.trim_start_matches("--") {
        "local" => {
            let opts = Options::parse(rest, &["--domain", "--out", "--days"])?;
            let host = opts.get("--domain").unwrap_or("localhost");
            let days = opts.get("--days").unwrap_or("30");
            check(
                days.parse::<u16>().is_ok_and(|d| (1..=397).contains(&d)),
                "Choose 1..397 days",
            )?;
            let san = if host == "localhost" {
                "DNS:localhost,IP:127.0.0.1,IP:::1".to_owned()
            } else if let Ok(ip) = host.parse::<IpAddr>() {
                format!("IP:{ip}")
            } else {
                check(domain(host), "Invalid DNS name or IP")?;
                format!("DNS:{host}")
            };
            let dir = Path::new(opts.get("--out").unwrap_or("tux-cert"));
            fresh(dir)?;
            run(tool("openssl").current_dir(dir).args([
                "req",
                "-x509",
                "-newkey",
                "ec",
                "-pkeyopt",
                "ec_paramgen_curve:P-256",
                "-noenc",
                "-days",
                days,
                "-keyout",
                "key.pem",
                "-out",
                "cert.pem",
                "-subj",
                &format!("/CN={}", if host.len() <= 64 { host } else { "local" }),
                "-addext",
                &format!("subjectAltName={san}"),
                "-addext",
                "basicConstraints=critical,CA:FALSE",
                "-addext",
                "extendedKeyUsage=serverAuth",
            ]))?;
            print_line(&format!(
                "Self-signed cert.pem and unencrypted key.pem in {}. Trust store unchanged.",
                dir.display()
            ))
        }
        "online" => {
            let opts = Options::parse(rest, &["--domain"])?;
            let host = opts.require("--domain")?;
            check(
                domain(host)
                    && host.contains('.')
                    && host.parse::<IpAddr>().is_err()
                    && !host.ends_with(".localhost"),
                "Use a public DNS name you control",
            )?;
            let certbot = tool("certbot");
            let path = certbot
                .get_program()
                .to_str()
                .ok_or_else(|| invalid("Invalid Certbot path"))?;
            check(
                Path::new(path).is_file(),
                "Install Certbot first (tux apt install certbot)",
            )?;
            run(admin(path)?.args(["certonly", "--standalone", "-d", host]))
        }
        _ => Err(invalid("Choose local or online")),
    }
}
