use std::{env, fs, io, process::Command};
use tuxdeck_storage::Theme;

#[test]
fn theme_survives_restart() -> io::Result<()> {
    // Isolate XDG settings and avoid mutating the test runner's environment.
    match env::var("TUXDECK_TEST_THEME_STEP").as_deref() {
        Ok("save") => {
            Theme::Light.save()?;
            return tuxdeck_storage::save_curve([45, 65, 90]);
        }
        Ok("load") => {
            assert_eq!(Theme::load()?, Theme::Light);
            assert_eq!(tuxdeck_storage::load_curve()?, Some([45, 65, 90]));
            return Ok(());
        }
        _ => {}
    }
    let dir = env::temp_dir().join(format!("tuxdeck-restart-{}", std::process::id()));
    fs::create_dir(&dir)?;
    for step in ["save", "load"] {
        let status = Command::new(env::current_exe()?)
            .args(["--exact", "theme_survives_restart"])
            .env("XDG_CONFIG_HOME", &dir)
            .env("TUXDECK_TEST_THEME_STEP", step)
            .status()?;
        assert!(status.success());
    }
    fs::remove_dir_all(dir)
}
