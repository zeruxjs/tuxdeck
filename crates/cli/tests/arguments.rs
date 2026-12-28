use std::process::Command;
#[test]
fn rejects_unknown_operations() -> std::io::Result<()> {
    for args in [
        vec!["write"],
        vec!["discover", "extra"],
        vec!["--help", "extra"],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_tuxdeck-cli"))
            .args(args)
            .output()?;
        assert_eq!(out.status.code(), Some(2));
        assert!(out.stdout.is_empty());
    }
    Ok(())
}
