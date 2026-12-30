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
    let options = gtk::DropDown::from_strings(&items.map(|(name, _)| name));
    options.set_valign(gtk::Align::Center);
    options.set_sensitive(false);
    options.add_css_class("choice");
    options.update_property(&[gtk::accessible::Property::Label(title)]);
    row.append(&options);
    gtk::glib::spawn_future_local(async move {
        let selected = match relm4::spawn_blocking(load).await {
            Ok(Ok(value)) => {
                status.set_visible(false);
                value
            }
            _ => {
                status.set_label("Could not load your preference. Using System (Auto).");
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
                status.set_label("Applied for this session only. Unable to save your preference.");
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
    sheet(parent, &body, &[&appearance, &motion]);
}
