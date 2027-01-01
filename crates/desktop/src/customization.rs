use super::*;
use tuxdeck_storage::{Motion, Theme};

fn apply_motion(mode: Motion, power: &gtk::gio::PowerProfileMonitor) {
    let Some(settings) = gtk::Settings::default() else {
        return;
    };
    match mode {
        Motion::System if !power.is_power_saver_enabled() => {
            settings.reset_property("gtk-enable-animations")
        }
        _ => settings.set_gtk_enable_animations(mode == Motion::On),
    }
}

fn choices<T: Copy + Eq + Default + Send + 'static>(
    panel: &gtk::Box,
    title: &str,
    description: &str,
    items: [(&'static str, T); 3],
    load: fn() -> std::io::Result<T>,
    save: fn(T) -> std::io::Result<()>,
    apply: impl Fn(T) + 'static,
) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    row.add_css_class("preference");
    panel.append(&row);
    let text = column(4, "preference-text");
    text.set_hexpand(true);
    let heading = label(title, "section");
    text.append(&heading);
    text.append(&label(description, "copy"));
    let status = label("Loading…", "copy");
    text.append(&status);
    row.append(&text);
    let options = language::dropdown(&items.map(|(name, _)| name));
    options.set_valign(gtk::Align::Center);
    options.set_sensitive(false);
    options.add_css_class("choice");
    options.update_property(&[gtk::accessible::Property::Label(tr(title))]);
    row.append(&options);
    gtk::glib::spawn_future_local(async move {
        let selected = match relm4::spawn_blocking(load).await {
            Ok(Ok(value)) => {
                status.set_visible(false);
                value
            }
            _ => {
                status.set_label(tr("Could not load your preference. Using System (Auto)."));
                T::default()
            }
        };
        apply(selected);
        if let Some(index) = items.iter().position(|(_, value)| *value == selected) {
            options.set_selected(index as u32);
        }
        options.connect_selected_notify(move |dropdown| {
            let Some(&(_, value)) = items.get(dropdown.selected() as usize) else {
                return;
            };
            apply(value);
            dropdown.set_sensitive(false);
            let dropdown = dropdown.clone();
            let status = status.clone();
            gtk::glib::spawn_future_local(async move {
                let saved = matches!(relm4::spawn_blocking(move || save(value)).await, Ok(Ok(())));
                status.set_label(tr(
                    "Applied for this session only. Unable to save your preference.",
                ));
                status.set_visible(!saved);
                dropdown.set_sensitive(true);
            });
        });
        options.set_sensitive(true);
    });
    row
}

pub(super) fn render(parent: &gtk::Box) {
    let body = column(14, "sheet");
    let panel = column(0, "settings-list");
    body.append(&panel);
    let appearance = choices(
        &panel,
        "Appearance",
        "Use your desktop theme or choose a theme for TuxDeck.",
        [
            ("System (Auto)", Theme::System),
            ("Dark", Theme::Dark),
            ("Light", Theme::Light),
        ],
        Theme::load,
        Theme::save,
        |theme| {
            adw::StyleManager::default().set_color_scheme(match theme {
                Theme::System => adw::ColorScheme::Default,
                Theme::Dark => adw::ColorScheme::ForceDark,
                Theme::Light => adw::ColorScheme::ForceLight,
            })
        },
    );
    panel.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    let power = gtk::gio::PowerProfileMonitor::get_default();
    let mode = std::rc::Rc::new(std::cell::Cell::new(Motion::System));
    let current = mode.clone();
    power.connect_power_saver_enabled_notify(move |power| apply_motion(current.get(), power));
    let motion = choices(
        &panel,
        "Animations",
        "Auto follows your desktop and pauses animations in power saver.",
        [
            ("System (Auto)", Motion::System),
            ("On", Motion::On),
            ("Off", Motion::Off),
        ],
        Motion::load,
        Motion::save,
        move |value| {
            mode.set(value);
            apply_motion(value, &power);
        },
    );
    let mut rows = vec![appearance, motion];
    body.append(&label("Privacy & background activity", "section"));
    if let Some(settings) = background::preferences(&body) {
        panel.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        rows.push(language::selector(&panel, &settings));
        panel.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        let design = language::dropdown(&["Colored", "Plain", "Filled"]);
        design.add_css_class("choice");
        settings.bind("tray-design", &design, "selected").build();
        rows.push(background::setting(
            &panel,
            "Tray Icon Design",
            "Choose the style for TuxDeck and Clipboard icons.",
            &design,
        ));
        let panel = column(0, "settings-list");
        body.append(&panel);
        rows.push(background::switch(
            &panel,
            &settings,
            "keep-running",
            "Keep App Running",
            "Close the window to the tray. Without a supported tray, close exits TuxDeck.",
        ));
        panel.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        let tray = gtk::Switch::new();
        tray.set_halign(gtk::Align::Start);
        rows.push(background::setting(
            &panel,
            "Show on Top",
            "Show the TuxDeck icon in the system tray. Required while Keep App Running is on.",
            &tray,
        ));
        let weak = tray.downgrade();
        let sync = move |s: &gtk::gio::Settings| {
            if let Some(toggle) = weak.upgrade() {
                let keep = s.boolean("keep-running");
                let show = s.boolean("show-tray");
                toggle.set_sensitive(!keep && s.is_writable("show-tray"));
                toggle.set_active(keep || show);
            }
        };
        sync(&settings);
        settings.connect_changed(None, move |s, key| {
            if matches!(key, "keep-running" | "show-tray") {
                sync(s);
            }
        });
        let prefs = settings.clone();
        tray.connect_state_set(move |toggle, show| {
            if !prefs.boolean("keep-running") && prefs.set_boolean("show-tray", show).is_ok() {
                toggle.set_state(show);
            } else {
                toggle.set_state(prefs.boolean("keep-running") || prefs.boolean("show-tray"));
            }
            gtk::glib::Propagation::Stop
        });
        for (key, title, help) in [
            (
                "background",
                "Background Process",
                "Let monitoring continue after Quit. When off, quitting stops monitoring. GNOME clipboard history can also continue.",
            ),
            (
                "background-notice",
                "Show Background Process Notice",
                "Show a reminder at startup when background access is off and enabled features will stop on Quit.",
            ),
        ] {
            panel.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
            rows.push(background::switch(&panel, &settings, key, title, help));
        }
        integration::preferences(&body, &settings, &mut rows);
    }

    sheet(parent, &body, &rows.iter().collect::<Vec<_>>());
}
