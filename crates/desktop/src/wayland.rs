use super::*;
use std::time::{Duration, Instant};

#[track_caller]
fn wait_for(condition: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(7);
    let ctx = gtk::glib::MainContext::default();
    while !condition() {
        assert!(Instant::now() < end, "GTK condition timed out");
        ctx.iteration(false);
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn shortcut(root: &adw::ApplicationWindow, key: gtk::gdk::Key) -> bool {
    let controllers = root.observe_controllers();
    for ctrl in controllers.iter::<gtk::glib::Object>().flatten() {
        let Ok(ctrl) = ctrl.downcast::<gtk::ShortcutController>() else {
            continue;
        };
        for item in ctrl
            .iter::<gtk::glib::Object>()
            .flatten()
            .filter_map(|o| o.downcast::<gtk::Shortcut>().ok())
        {
            if let Some(trigger) = item.trigger().and_downcast::<gtk::KeyvalTrigger>()
                && trigger.keyval() == key
                && trigger.modifiers() == gtk::gdk::ModifierType::CONTROL_MASK
                && let Some(action) = item.action()
            {
                return action.activate(gtk::ShortcutActionFlags::empty(), root, None);
            }
        }
    }
    false
}

#[test]
#[ignore = "requires a non-root Wayland session"]
fn native_settings_navigation() -> Result<(), Box<dyn std::error::Error>> {
    assert!(non_root(&fs::read_to_string("/proc/self/status")?));
    assert_eq!(env::var("XDG_SESSION_TYPE")?, "wayland");
    gtk::gdk::set_allowed_backends("wayland");
    adw::init()?;
    let root = App::init_root();
    let app = App::shell(root.clone());
    let report = tuxdeck_core::discover();
    let hardware = report
        .snapshot
        .capabilities
        .iter()
        .any(|c| c.access == Access::ReadOnly);
    let nitro = report.nitro_details().is_some();
    let search = app.render(report, Ok(Theme::Dark));
    let split = app
        .stack
        .ancestor(adw::OverlaySplitView::static_type())
        .and_downcast::<adw::OverlaySplitView>()
        .ok_or("missing split view")?;
    root.present();
    wait_for(|| root.width() > 680 && split.shows_sidebar());
    assert_eq!(shortcut(&root, gtk::gdk::Key::_4), nitro);
    if nitro {
        assert_eq!(app.stack.visible_child_name().as_deref(), Some("Nitro"));
        let page = app.stack.child_by_name("Nitro").ok_or("missing Nitro")?;
        let expander = descendant::<gtk::Expander>(&page).ok_or("missing live cooling")?;
        let charts = expander.child().ok_or("missing chart container")?;
        assert!(charts.first_child().is_none());
        expander.set_expanded(true);
        wait_for(|| charts.first_child().is_some());
        expander.set_expanded(false);
        wait_for(|| charts.first_child().is_none());
    }
    assert_eq!(shortcut(&root, gtk::gdk::Key::_2), hardware);
    if hardware {
        assert_eq!(app.stack.visible_child_name().as_deref(), Some("Hardware"));
        // Explicit opt-in on the enrolled reference hardware. Never click Apply.
        if env::var_os("TUXDECK_CHECK_ENROLLED_PANEL").is_some() {
            let page = app
                .stack
                .child_by_name("Hardware")
                .ok_or("missing Hardware page")?;
            let slider = descendant::<gtk::Scale>(&page).ok_or("missing brightness slider")?;
            wait_for(|| slider.is_mapped() && slider.is_sensitive());
            let panel = tuxdeck_core::controls::panel()?;
            assert!(panel.enabled);
            assert_eq!(slider.value().round() as u32, panel.percent.max(5));
        }
    }
    root.set_default_size(360, 620);
    wait_for(|| root.width() <= 380 && split.is_collapsed() && !split.shows_sidebar());
    split.set_show_sidebar(true);
    assert!(shortcut(&root, gtk::gdk::Key::f));
    wait_for(|| {
        !split.shows_sidebar()
            && gtk::prelude::GtkWindowExt::focus(&root)
                .is_some_and(|w| w.is_ancestor(&search) || w == search)
    });
    assert_eq!(app.stack.visible_child_name().as_deref(), Some("Settings"));
    let group = search.next_sibling().ok_or("missing group")?;
    search.set_text("unmatched");
    wait_for(|| !group.is_visible());
    search.set_text("Dark");
    wait_for(|| group.is_visible());
    assert_eq!(
        adw::StyleManager::default().color_scheme(),
        adw::ColorScheme::ForceDark
    );
    assert!(shortcut(&root, gtk::gdk::Key::_1));
    assert_eq!(app.stack.visible_child_name().as_deref(), Some("Dashboard"));
    root.set_default_size(940, 680);
    wait_for(|| !split.is_collapsed() && split.shows_sidebar());
    assert!(shortcut(&root, gtk::gdk::Key::comma));
    assert_eq!(app.stack.visible_child_name().as_deref(), Some("Settings"));
    assert!(shortcut(&root, gtk::gdk::Key::_3));
    let page = app
        .stack
        .child_by_name("Monitor")
        .ok_or("missing monitor")?;
    let picker = descendant::<gtk::DropDown>(&page).ok_or("missing category selector")?;
    let cards = picker
        .next_sibling()
        .and_then(|status| status.next_sibling())
        .ok_or("missing metrics")?;
    wait_for(|| descendant::<gtk::DrawingArea>(&cards).is_some_and(|area| area.is_visible()));
    for index in 1..11 {
        picker.set_selected(index);
        assert!(cards.first_child().is_some());
    }
    assert!(shortcut(&root, gtk::gdk::Key::_1));
    wait_for(|| cards.first_child().is_none());
    let then = Instant::now();
    wait_for(|| then.elapsed() > Duration::from_millis(4300));
    assert!(cards.first_child().is_none());
    assert!(shortcut(&root, gtk::gdk::Key::_3));
    wait_for(|| cards.first_child().is_some());
    // Exercise a refresh even on CI hosts with no Acer hardware.
    let sensors = gtk::Box::new(gtk::Orientation::Vertical, 0);
    controls::nitro_sensors(
        &sensors,
        &Report {
            snapshot: Default::default(),
            details: vec![],
        },
    );
    let group =
        descendant::<adw::PreferencesGroup>(sensors.upcast_ref()).ok_or("missing sensor group")?;
    let refresh = group
        .header_suffix()
        .and_downcast::<gtk::Button>()
        .ok_or("missing sensor refresh")?;
    refresh.emit_clicked();
    assert!(!refresh.is_sensitive());
    wait_for(|| refresh.is_sensitive());
    root.close();
    let empty = App::shell(App::init_root());
    empty.render(
        Report {
            snapshot: Default::default(),
            details: vec![],
        },
        Ok(Theme::System),
    );
    assert!(empty.stack.child_by_name("Nitro").is_none());
    assert!(!shortcut(&empty.root, gtk::gdk::Key::_4));
    assert!(empty.stack.child_by_name("Hardware").is_none());
    assert!(!shortcut(&empty.root, gtk::gdk::Key::_2));
    empty.root.close();
    Ok(())
}

fn descendant<T: IsA<gtk::Widget>>(root: &gtk::Widget) -> Option<T> {
    let mut child = root.first_child();
    while let Some(node) = child {
        if let Some(found) = node
            .clone()
            .downcast::<T>()
            .ok()
            .or_else(|| descendant(&node))
        {
            return Some(found);
        }
        child = node.next_sibling();
    }
    None
}
