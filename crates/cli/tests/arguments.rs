use std::process::Command;
#[test]
fn rejects_unknown_operations() -> std::io::Result<()> {
    for args in [
        vec!["write"],
        vec!["test-panel", "99"],
        vec!["discover", "extra"],
        vec!["--help", "extra"],
        vec!["brightness", "50", "other"],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_tuxdeck-cli"))
            .args(args)
            .output()?;
        assert_eq!(out.status.code(), Some(2));
        assert!(out.stdout.is_empty());
    }
    Ok(())
}

#[test]
fn monitor_finishes_with_one_read_only_report() -> std::io::Result<()> {
    let out = Command::new(env!("CARGO_BIN_EXE_tuxdeck-cli"))
        .arg("monitor")
        .output()?;
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    for key in ["CPU:", "Memory:", "Swap:", "Uptime:"] {
        assert!(text.contains(key), "missing {key}");
    }
    assert!(text.contains("[Processes]") || text.contains("Processes: Unavailable"));
    Ok(())
}

#[test]
fn invalid_percent_rejected_before_dbus() -> std::io::Result<()> {
    for invalid in ["0", "4", "101", "-1", "99999999999", "/sys", "50%"] {
        let out = Command::new(env!("CARGO_BIN_EXE_tuxdeck-cli"))
            .args(["brightness", invalid])
            .output()?;
        assert!(!out.status.success());
        assert!(String::from_utf8_lossy(&out.stderr).contains("5 and 100"));
    }
    Ok(())
}

#[test]
fn preview_latches_firmware_and_rejects_unsafe_curves() -> std::io::Result<()> {
    let run = |plan: &str| {
        Command::new(env!("CARGO_BIN_EXE_tuxdeck-cli"))
            .args(["fan-preview", plan, "45,90,50"])
            .output()
    };
    let result = run("30:40,60:70,80:100")?;
    assert!(result.status.success());
    let output = String::from_utf8_lossy(&result.stdout);
    assert!(output.contains("Simulation only"));
    assert!(output.contains("SimulatedPercent(55)"));
    assert_eq!(output.matches("Firmware").count(), 2);
    for invalid in ["0", "101", "30:80,50:50,80:100", "50:40,80:90"] {
        assert!(!run(invalid)?.status.success());
    }
    Ok(())
}

#[test]
fn nested_help_and_completion_do_not_run_commands() -> std::io::Result<()> {
    for args in [
        vec!["report", "save", "-h"],
        vec!["report", "save", "--help"],
        vec!["help", "report", "save"],
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_tuxdeck-cli"))
            .args(args)
            .output()?;
        assert!(result.status.success());
        assert!(String::from_utf8_lossy(&result.stdout).contains("tuxdeck report save PATH"));
    }
    let result = Command::new(env!("CARGO_BIN_EXE_tuxdeck-cli"))
        .args(["__complete", "report", "save"])
        .output()?;
    assert_eq!(result.stdout, b"@files\n");
    Ok(())
}

#[test]
fn both_entry_points_identify_the_same_build() -> std::io::Result<()> {
    use std::os::unix::process::CommandExt;
    for name in ["tux", "tuxdeck"] {
        for flag in ["version", "--version", "-v"] {
            let result = Command::new(env!("CARGO_BIN_EXE_tuxdeck-cli"))
                .arg0(name)
                .arg(flag)
                .output()?;
            assert!(result.status.success());
            assert_eq!(
                result.stdout,
                format!("TuxDeck {}\n", env!("CARGO_PKG_VERSION")).as_bytes()
            );
        }
    }
    Ok(())
}

#[test]
fn developer_help_never_invokes_actions() -> std::io::Result<()> {
    for group in [
        "ssh", "cert", "proxy", "docker", "git", "ip", "port", "random", "apt", "snap", "brew",
        "flatpak", "update", "packages", "doctor",
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_tuxdeck-cli"))
            .args([group, "--help"])
            .output()?;
        assert!(output.status.success());
        assert!(String::from_utf8_lossy(&output.stdout).contains(&format!("Usage: tux {group}")));
    }
    Ok(())
}

#[test]
fn developer_argument_validation_precedes_execution() -> std::io::Result<()> {
    for args in [
        vec!["random", "--alphabet", "aa"],
        vec!["random", "--length", "0"],
        vec!["random", "--count", "2", "--count", "4"],
        vec!["ssh", "--get", "--name", "../work"],
        vec!["cert", "local", "--domain", "a/b"],
        vec!["proxy", "show", "--to", "80", "--host", "bad;host"],
        vec!["port", "kill", "8080", "--pid", "-1"],
        vec!["port", "reserve", "0"],
        vec!["ip", "set-dns", "uuid", "1.1.1.1"],
        vec!["docker", "install", "unexpected"],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_tuxdeck-cli"))
            .args(args)
            .output()?;
        assert!(!output.status.success());
    }
    Ok(())
}

#[test]
fn entry_points_scope_help_completion_and_dispatch() -> std::io::Result<()> {
    use std::os::unix::process::CommandExt;
    for (entry, visible, hidden, owner) in [
        ("tux", "docker", "brightness", "tuxdeck"),
        ("tuxdeck", "brightness", "docker", "tux"),
    ] {
        let run = |args: &[&str]| {
            Command::new(env!("CARGO_BIN_EXE_tuxdeck-cli"))
                .arg0(entry)
                .args(args)
                .output()
        };
        for flag in ["--help", "__complete"] {
            let result = run(&[flag])?;
            assert!(result.status.success());
            let text = String::from_utf8_lossy(&result.stdout);
            let has = |name: &str| {
                text.lines()
                    .any(|line| line.split_whitespace().next() == Some(name))
            };
            assert!(has(visible));
            assert!(!has(hidden));
        }
        let result = run(&[hidden, "invalid"])?;
        assert_eq!(result.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&result.stderr).contains(&format!("Use {owner} {hidden}")));
    }
    Ok(())
}
