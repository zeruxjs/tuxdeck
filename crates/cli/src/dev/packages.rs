//! User-scoped install intent. Only explicit tux operations mutate the manifest.
use super::*;
use std::collections::BTreeMap;

type Entries = BTreeMap<(String, String), (String, String)>;
const MANAGERS: &[&str] = &["apt", "flatpak", "brew", "snap"];

fn package(manager: &str, name: &str) -> bool {
    MANAGERS.contains(&manager)
        && name.len() <= 180
        && name
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
        && !name.ends_with('-')
        && name.bytes().all(|b| match manager {
            "apt" => b.is_ascii_lowercase() || b.is_ascii_digit() || b".+-".contains(&b),
            "brew" => b.is_ascii_alphanumeric() || b".+_@-".contains(&b),
            _ => b.is_ascii_alphanumeric() || b"._-".contains(&b),
        })
}
fn version(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 180
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".:+~-_".contains(&b))
}
fn constraint(manager: &str, value: &str) -> Result {
    check(value.len() <= 180, "Constraint too long")?;
    if value == "*" {
        return Ok(());
    }
    check(
        manager == "apt",
        "Only APT resolves version constraints. Use * or omit the version with this manager.",
    )?;
    if let Some(prefix) = value.strip_suffix(".x") {
        check(
            prefix.split('.').count() <= 2
                && prefix
                    .split('.')
                    .all(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit())),
            "Expected MAJOR.x or MAJOR.MINOR.x",
        )
    } else {
        check(
            version(value) && value.as_bytes()[0].is_ascii_digit(),
            "Invalid APT version",
        )
    }
}
fn matches_version(spec: &str, value: &str) -> bool {
    if spec == "*" {
        return true;
    }
    if let Some(prefix) = spec.strip_suffix(".x") {
        let upstream = value.split_once(':').map_or(value, |(_, v)| v);
        upstream.strip_prefix(prefix).is_some_and(|tail| {
            tail.starts_with('.') && tail.as_bytes().get(1).is_some_and(u8::is_ascii_digit)
        })
    } else {
        value == spec
    }
}

fn resolve(name: &str, spec: &str) -> Result<String> {
    let available = capture(tool("apt-cache").args(["madison", name]))?;
    let mut best: Option<&str> = None;
    for line in available.lines() {
        let mut columns = line.split('|').map(str::trim);
        if columns.next() != Some(name) {
            continue;
        }
        let Some(value) = columns.next() else {
            continue;
        };
        if !version(value) || !matches_version(spec, value) {
            continue;
        }
        // Keep APT's candidate policy for unconstrained packages, after
        // confirming an exact package name (never fall back to a regex).
        if spec == "*" {
            return Ok(name.to_owned());
        }
        if let Some(old) = best {
            match tool("dpkg")
                .args(["--compare-versions", value, "gt", old])
                .status()?
                .code()
            {
                Some(0) => {}
                Some(1) => continue,
                _ => return Err(io::Error::other("Cannot compare APT versions")),
            }
        }
        best = Some(value);
    }
    let value=best.ok_or_else(||invalid("No matching APT build. Run tux apt versions NAME and check the exact distribution suffix."))?;
    Ok(format!("{name}={value}"))
}

fn load(path: &Path) -> Result<Entries> {
    let mut entries = Entries::new();
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(entries),
        Err(e) => return Err(e),
        Ok(meta) => check(
            meta.is_file() && meta.len() < 1024 * 1024,
            "Invalid manifest file or size",
        )?,
    }
    for line in fs::read_to_string(path)?.lines() {
        if line.starts_with('#') {
            continue;
        }
        let mut fields = line.split('\t');
        let (Some(manager), Some(name), Some(spec), Some(actual), None) = (
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
        ) else {
            return Err(invalid("Malformed package manifest"));
        };
        check(
            package(manager, name) && version(actual),
            "Invalid manifest record",
        )?;
        constraint(manager, spec)?;
        check(
            entries
                .insert((manager.into(), name.into()), (spec.into(), actual.into()))
                .is_none(),
            "Duplicate manifest entry",
        )?;
    }
    Ok(entries)
}

fn render(entries: &Entries) -> String {
    let mut text = String::from("# manager\tpackage\trequested\tinstalled\n");
    for ((manager, name), (spec, value)) in entries {
        text.push_str(&format!("{manager}\t{name}\t{spec}\t{value}\n"));
    }
    text
}

fn save(path: &Path, entries: &Entries) -> Result {
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let text = render(entries);
    check(text.len() < 1024 * 1024, "Manifest too large")?;
    write_new(&tmp, text.as_bytes())?;
    fs::rename(tmp, path)?;
    fs::File::open(state()?)?.sync_all()
}

fn installed(manager: &str, name: &str) -> Result<String> {
    let result = match manager {
        "apt" => {
            capture(tool("dpkg-query").args(["-W", "-f=${db:Status-Status}\t${Version}", name]))?
                .strip_prefix("installed\t")
                .unwrap_or_default()
                .to_string()
        }
        "flatpak" => capture(tool("flatpak").args(["info", "--user", "--show-commit", name]))?,
        "snap" => capture(tool("snap").env("LC_ALL", "C").args(["list", name]))?
            .lines()
            .nth(1)
            .and_then(|s| s.split_whitespace().nth(2))
            .unwrap_or_default()
            .into(),
        "brew" => capture(tool("brew").args(["list", "--versions", name]))?
            .split_whitespace()
            .next_back()
            .unwrap_or_default()
            .into(),
        _ => return Err(invalid("Unknown manager")),
    };
    let value = result.trim();
    check(
        version(value),
        "Cannot verify installed version or revision. Manifest unchanged.",
    )?;
    Ok(value.to_owned())
}

fn change(manager: &str, op: &str, name: &str, spec: &str, dry: bool) -> Result {
    let remove = matches!(op, "remove" | "purge");
    let mut cmd = match manager {
        "apt" => {
            let mut cmd = admin("/usr/bin/apt-get")?;
            if remove {
                installed("apt", name)?;
                cmd.args([op, name]);
            } else {
                let target = resolve(name, spec)?;
                cmd.args(["--no-remove", "install"]);
                if op == "update" {
                    cmd.arg("--only-upgrade");
                }
                cmd.arg(target);
            }
            cmd
        }
        "flatpak" => {
            let mut cmd = tool("flatpak");

            match op {
                "remove" => cmd.args(["uninstall", "--user", name]),
                "purge" => cmd.args(["uninstall", "--user", "--delete-data", name]),
                "update" => cmd.args(["update", "--user", name]),
                _ => cmd.args(["install", "--user", "flathub", name]),
            };
            cmd
        }
        "brew" => {
            check(
                op != "purge",
                "Homebrew has no equivalent data purge. Use remove.",
            )?;
            let mut cmd = tool("brew");
            cmd.args([
                match op {
                    "remove" => "uninstall",
                    "update" => "upgrade",
                    _ => "install",
                },
                name,
            ]);
            cmd
        }
        "snap" => {
            let mut cmd = admin("/usr/bin/snap")?;
            match op {
                "purge" => cmd.args(["remove", "--purge", name]),
                "update" => cmd.args(["refresh", name]),
                _ => cmd.args([op, name]),
            };
            cmd
        }
        _ => return Err(invalid("Unsupported manager")),
    };
    if dry {
        return print_line(&format!("{cmd:?}"));
    }
    run(&mut cmd)
}

pub fn dispatch(manager: &str, args: &[String]) -> Result {
    let (args, dry) = match args {
        [rest @ .., flag] if flag == "--dry-run" => (rest, true),
        _ => (args, false),
    };
    if let ("apt", [verb, name]) = (manager, args)
        && verb == "versions"
        && package(manager, name)
    {
        return run(tool("apt-cache").args(["madison", name]));
    }
    if manager == "apt" && matches!(args,[verb] if verb=="refresh") {
        if dry {
            return print_line("sudo apt-get update");
        }
        return run(admin("/usr/bin/apt-get")?.arg("update"));
    }
    let root = state()?;
    let path = root.join("packages.tsv");
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
        .open(root.join("packages.lock"))?;
    lock.try_lock()
        .map_err(|_| io::Error::other("Another tux package operation is running"))?;
    let mut entries = load(&path)?;
    if manager == "packages" || matches!(args,[op] if op=="list") && manager != "update" {
        check(
            matches!(args, []) || matches!(args,[op] if op=="list"),
            "Expected packages list",
        )?;
        entries.retain(|(m, _), _| manager == "packages" || manager == m);
        return io::stdout().lock().write_all(render(&entries).as_bytes());
    }
    if (manager == "update" && args.is_empty())
        || matches!(args,[op] if op=="update" && manager!="update")
    {
        let todo: Vec<_> = entries
            .keys()
            .filter(|(m, _)| manager == "update" || manager == m)
            .cloned()
            .collect();
        if todo.is_empty() {
            return print_line("No recorded packages to update.");
        }
        for (m, name) in todo {
            let spec = entries[&(m.clone(), name.clone())].0.clone();
            print_line(&format!("Updating {m} {name} ({spec})"))?;
            change(&m, "update", &name, &spec, dry)?;
            if !dry {
                record(&path, &mut entries, &m, &name, &spec)?;
            }
        }
        return Ok(());
    }
    check(MANAGERS.contains(&manager), "Use tux update [--dry-run]")?;
    let [verb, name, rest @ ..] = args else {
        return Err(invalid("Expected ACTION PACKAGE"));
    };
    let op = match verb.as_str() {
        "install" | "remove" | "purge" | "update" => verb.as_str(),
        "uninstall" => "remove",
        _ => return Err(invalid("Unknown package operation")),
    };
    check(
        package(manager, name),
        "Invalid package name. Use native package IDs without paths or flags.",
    )?;
    let key = (manager.to_string(), name.to_string());
    let previous = entries.get(&key).map(|(s, _)| s.as_str()).unwrap_or("*");
    let spec = match rest {
        [] if op == "update" => previous,
        [] => "*",
        [value] if op == "install" => value,
        [flag, value] if op == "install" && flag == "--version" => value,
        _ => return Err(invalid("Only install accepts a version")),
    }
    .to_owned();
    constraint(manager, &spec)?;
    change(manager, op, name, &spec, dry)?;
    if dry {
        return Ok(());
    }
    if matches!(op, "remove" | "purge") {
        entries.remove(&key);
        save(&path, &entries)
    } else {
        record(&path, &mut entries, manager, name, &spec)
    }
}

fn record(path: &Path, entries: &mut Entries, manager: &str, name: &str, spec: &str) -> Result {
    let value = installed(manager, name)?;
    check(
        matches_version(spec, &value),
        "Installed version differs from the request. Inspect the manager. Manifest unchanged.",
    )?;
    entries.insert((manager.into(), name.into()), (spec.into(), value));
    save(path, entries)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn constraints_respect_boundaries_and_epochs() {
        assert!(matches_version("2.x", "1:2.11.0-4"));
        assert!(matches_version("2.3.x", "2.3.15-1"));
        assert!(!matches_version("2.3.x", "2.30.1"));
        assert!(!matches_version("2.x", "20.3.4"));
        assert!(!matches_version("2.3.4", "2.3.4-1"));
        assert!(matches_version("*", "3:6.7-1"));
        assert!(constraint("flatpak", "1.x").is_err());
        assert!(constraint("apt", "1..x").is_err());
        assert!(constraint("apt", "--allow-unauthenticated").is_err());
    }
    #[test]
    fn package_names_cannot_supply_actions_or_paths() {
        for invalid in [
            "-y",
            "../evil.deb",
            "two packages",
            "pkg-",
            "pkg=other",
            "pkg\napt",
            "*.deb",
        ] {
            assert!(!package("apt", invalid));
        }
        assert!(package("apt", "libstdc++6"));
        assert!(package("flatpak", "org.example.Tool"));
    }
}
