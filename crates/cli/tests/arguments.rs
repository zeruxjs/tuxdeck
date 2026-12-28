use std::process::Command;
#[test]
fn rejects_unknown_operations() -> std::io::Result<()> {
    for args in [
        vec!["write"],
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
