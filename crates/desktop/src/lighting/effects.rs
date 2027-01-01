//! One hardware selector. Only user interaction submits a request.
use super::*;
use std::cell::Cell;
use tuxdeck_core::KeyboardEffect as Effect;
use tuxdeck_platform::lighting::RgbSupport;

const MODES: [&str; 5] = ["Breathing", "Neon", "Wave", "Shifting", "Zoom"];

#[derive(Clone)]
pub(super) struct Controls {
    group: gtk::Box,
    mode: gtk::DropDown,
    speed: gtk::DropDown,
    speed_row: gtk::Box,
    color: gtk::ColorDialogButton,
    color_row: gtk::Box,
    color_notice: gtk::Label,
    live_color: Rc<Cell<bool>>,
    active: Rc<Cell<Option<Effect>>>,
    preview: Option<gio::Settings>,
}

impl Controls {
    pub(super) fn show(&self, reading: Option<(String, RgbSupport)>) {
        self.active.set(None);
        let Some((effect, support)) =
            reading.and_then(|(v, s)| Effect::decode(&v).ok().map(|e| (e, s)))
        else {
            self.group.set_visible(false);
            return;
        };
        let (mode, speed, level, direction, rgb) = effect.fields();
        self.mode.set_selected(u32::from(mode - 1));
        self.speed.set_selected(match speed {
            2 => 0,
            8 => 2,
            _ => 1,
        });
        self.speed_row.set_visible(
            mode == 1 && matches!(support, RgbSupport::BreathingSpeed | RgbSupport::Color),
        );
        let adjustable = matches!(mode, 1 | 4 | 5);
        let live = support == RgbSupport::Color;
        self.live_color.set(live);
        self.color_row
            .set_visible(adjustable && (live || self.preview.is_some()));
        self.color_notice.set_visible(adjustable && !live);
        let hex = format!("#{rgb:06x}");
        if let Ok(value) = gtk::gdk::RGBA::parse(&hex) {
            self.color.set_rgba(&value);
        }
        if let Some(prefs) = &self.preview {
            let _ = prefs.set_uint("lighting-effect", mode.into());
            let _ = prefs.set_uint("lighting-direction", u32::from(direction == 1));
            let _ = prefs.set_int("lighting-level", level.into());
            let _ = prefs.set_int("lighting-speed", speed.into());
            let _ = prefs.set_string("lighting-accent", &hex);
        }
        self.active.set(Some(effect));
        self.group.set_visible(true);
    }
}

pub(super) fn controls(
    body: &gtk::Box,
    refresh: &gtk::Button,
    rows: &mut Vec<gtk::Box>,
) -> Controls {
    let group = card(body, "Keyboard lighting");
    group.set_visible(false);
    let preview = tuxdeck_clipboard::settings().filter(|s| {
        s.settings_schema()
            .is_some_and(|v| v.has_key("lighting-effect"))
    });
    if let Some(prefs) = &preview {
        // Mirror readback for drawing only. Never replay a saved profile.
        prefs.delay();
        preview::attach(&group, prefs);
    }
    let mode = language::dropdown(&MODES);
    mode.add_css_class("choice");
    rows.push(background::setting(
        &group,
        "Effect",
        "Select an animation for the whole keyboard.",
        &mode,
    ));
    let speed = language::dropdown(&["Slow", "Normal", "Fast"]);
    speed.add_css_class("choice");
    let speed_row = background::setting(&group, "Speed", "Adjust the breathing rate.", &speed);
    let dialog = gtk::ColorDialog::new();
    dialog.set_with_alpha(false);
    dialog.set_title(tr("Effect color"));
    let color = gtk::ColorDialogButton::new(Some(dialog));
    color.set_size_request(80, 44);
    let color_row = background::setting(
        &group,
        "Effect color",
        "Choose a color for the animation.",
        &color,
    );
    rows.extend([speed_row.clone(), color_row.clone()]);
    let live_color = Rc::new(Cell::new(false));
    let color_notice = label(
        "Color preview only. The current driver uses fixed colors.",
        "copy",
    );
    group.append(&color_notice);
    let message = plain_label("", "copy");
    message.set_visible(false);
    group.append(&message);
    let active = Rc::new(Cell::new(None::<Effect>));
    let weak = group.downgrade();
    refresh.connect_sensitive_notify(move |r| {
        if let Some(group) = weak.upgrade() {
            group.set_sensitive(r.is_sensitive());
        }
    });
    let weak = refresh.downgrade();
    let send = Rc::new(move |target: Effect| {
        let Some(refresh) = weak.upgrade().filter(|r| r.is_sensitive() && r.is_mapped()) else {
            return;
        };
        refresh.set_sensitive(false);
        message.set_visible(false);
        let message = message.clone();
        glib::spawn_future_local(async move {
            let result = relm4::spawn_blocking(move || target.apply()).await;
            if !matches!(result, Ok(Ok(()))) {
                message.set_label(tr(
                    "The keyboard change could not be confirmed. Check the driver and service.",
                ));
                message.set_visible(true);
            }
            refresh.set_sensitive(true);
            refresh.emit_clicked();
        });
    });
    let current = active.clone();
    let apply = send.clone();
    mode.connect_selected_notify(move |d| {
        let Some(old) = current.get() else { return };
        let Some(id) = d.selected().checked_add(1) else {
            return;
        };
        if id != u32::from(old.fields().0)
            && let Some(effect) = Effect::PRESETS
                .iter()
                .find(|e| u32::from(e.fields().0) == id)
        {
            apply(*effect);
        }
    });
    let current = active.clone();
    let apply = send.clone();
    speed.connect_selected_notify(move |d| {
        let Some(old) = current.get() else { return };
        let (m, s, l, dir, c) = old.fields();
        let Some(&v) = [2, 4, 8].get(d.selected() as usize) else {
            return;
        };
        if m == 1
            && s != v
            && let Ok(e) = Effect::new((m, v, l, dir, c))
        {
            apply(e);
        }
    });
    let current = active.clone();
    let enabled = live_color.clone();
    let drawing = preview.clone();
    color.connect_rgba_notify(move |button| {
        let Some(old) = current.get() else { return };
        let (m, s, l, dir, c) = old.fields();
        let value = button.rgba();
        let [r, g, b] =
            [value.red(), value.green(), value.blue()].map(|v| (255. * v).round() as u8);
        let rgb = u32::from_be_bytes([0, r, g, b]);
        if !enabled.get() {
            if let Some(prefs) = &drawing {
                let _ = prefs.set_string("lighting-accent", &format!("#{rgb:06x}"));
            }
            return;
        }
        if rgb == 0 {
            if let Ok(value) = gtk::gdk::RGBA::parse(format!("#{c:06x}")) {
                button.set_rgba(&value);
            }
            return;
        }
        if rgb != c
            && let Ok(e) = Effect::new((m, s, l, dir, rgb))
        {
            send(e);
        }
    });
    Controls {
        group,
        mode,
        speed,
        speed_row,
        color,
        color_row,
        live_color,
        color_notice,
        active,
        preview,
    }
}
