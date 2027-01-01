use super::*;

#[test]
#[ignore = "requires a non-root Wayland session"]
fn native_settings_navigation() -> Result<(), Box<dyn std::error::Error>> {
    assert!(non_root(&fs::read_to_string("/proc/self/status")?));
    assert_eq!(env::var("XDG_SESSION_TYPE")?, "wayland");
    gtk::gdk::set_allowed_backends("wayland");
    adw::init()?;
    let root = App::init_root();
    let stack = shell(&root);
    root.present();
    assert_eq!(stack.visible_child_name().as_deref(), Some("Dashboard"));
    for name in [
        "Settings",
        "Keyboard Backlit",
        CUSTOM,
        "Clipboard",
        "Create a device group",
        "Join a device group",
        ABOUT,
    ] {
        let page = stack.child_by_name(name).ok_or("Missing page")?;
        stack.set_visible_child(&page);
        assert_eq!(stack.visible_child_name().as_deref(), Some(name));
        assert_eq!(
            page.first_child().is_some(),
            matches!(
                name,
                "Settings" | "Clipboard" | ABOUT | CUSTOM | "Keyboard Backlit"
            )
        );
    }
    root.close();
    Ok(())
}
