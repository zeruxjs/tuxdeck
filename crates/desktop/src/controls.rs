//! Optional hardware controls. Only an explicit Apply click can request a write.
use super::*;
use tuxdeck_core::controls;

pub(super) fn install(body: &gtk::Box) {
    let group = adw::PreferencesGroup::builder()
        .title("Panel brightness")
        .build();
    let status = adw::ActionRow::builder()
        .title("Checking hardware service…")
        .use_markup(false)
        .build();
    let refresh = gtk::Button::builder()
        .icon_name("view-refresh-symbolic")
        .tooltip_text("Refresh panel status")
        .valign(gtk::Align::Center)
        .build();
    status.add_suffix(&refresh);
    group.add(&status);
    let session = adw::ActionRow::builder()
        .title("Session agent")
        .use_markup(false)
        .build();
    group.add(&session);
    let weak_session = session.downgrade();
    group.connect_map(move |_| {
        let session = weak_session.clone();
        gtk::glib::spawn_future_local(async move {
            let result = gtk::gio::spawn_blocking(controls::features).await;
            if let Some(row) = session.upgrade() {
                match result {
                    Ok(Ok(labels)) if !labels.is_empty() => row.set_subtitle(&labels.join(" · ")),
                    Ok(Ok(_)) => row.set_subtitle("Connected · Waiting for service discovery"),
                    _ => row.set_subtitle("Install tuxdeck-services and check the user D-Bus session. Reopen Hardware to retry."),
                }
            }
        });
    });
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let percent = gtk::Scale::with_range(gtk::Orientation::Horizontal, 5., 100., 1.);
    percent.set_hexpand(true);
    percent.set_draw_value(true);
    percent.set_digits(0);
    percent.set_round_digits(0);
    percent.set_tooltip_text(Some("Panel brightness in percent"));
    let apply = gtk::Button::with_label("Apply");
    actions.append(&percent);
    actions.append(&apply);
    actions.set_visible(false);
    group.add(&actions);
    body.append(&group);
    let current = std::rc::Rc::new(std::cell::Cell::new(None));
    for (button, write) in [(&refresh, false), (&apply, true)] {
        let current = current.clone();
        let status = status.downgrade();
        let actions = actions.downgrade();
        let input = percent.downgrade();
        button.connect_clicked(move |_| {
            let (Some(status), Some(actions), Some(input)) =
                (status.upgrade(), actions.upgrade(), input.upgrade())
            else {
                return;
            };
            let request = current.take();
            let current = current.clone();
            let amount = input.value().round() as u32;
            status.set_sensitive(false);
            actions.set_visible(false);
            status.set_title(if write {
                "Applying brightness…"
            } else {
                "Checking hardware service…"
            });
            status.set_subtitle("");
            gtk::glib::spawn_future_local(async move {
                let result = gtk::gio::spawn_blocking(move || {
                    if write {
                        controls::apply(
                            request.ok_or(controls::Error::Conflict)?,
                            controls::Percent::new(amount)?,
                        )?;
                    }
                    controls::panel()
                })
                .await
                .unwrap_or(Err(controls::Error::Failed));
                status.set_sensitive(true);
                match result {
                    Ok(panel) => {
                        status.set_title(&format!("Panel brightness · {}%", panel.percent));
                        if panel.enabled {
                            current.set(Some(panel));
                            input.set_value(f64::from(panel.percent.max(5)));
                            actions.set_visible(true);
                            status.set_subtitle("Verified panel · Changes are checked by Polkit");
                        } else {
                            status.set_subtitle("Read-only · No verified panel enrolled");
                        }
                    }
                    Err(error) => {
                        status.set_title("Panel controls unavailable");
                        status.set_subtitle(&error.to_string());
                    }
                }
            });
        });
    }
    // Do not activate a system service until Hardware is opened.
    let weak = refresh.downgrade();
    group.connect_map(move |_| {
        if let Some(button) = weak.upgrade()
            && button.is_sensitive()
        {
            button.emit_clicked();
        }
    });
}

use tuxdeck_core::{
    peripherals::{self, Control},
    profiles,
};

#[derive(Clone, Copy)]
enum Kind {
    Profile,
    Device(Control),
}
enum Setting {
    Profile(profiles::State),
    Device(peripherals::Setting),
    Report(String),
}
impl Kind {
    fn title(self) -> &'static str {
        match self {
            Self::Profile => "System power profile",
            Self::Device(Control::Keyboard) => "Keyboard brightness",
            Self::Device(Control::ChargeLimit) => "Battery charge limit",
        }
    }
    fn fetch(self) -> Result<Setting, String> {
        match self {
            Self::Profile => profiles::status()
                .map(Setting::Profile)
                .map_err(|e| e.to_string()),
            Self::Device(kind) => peripherals::inspect(kind)
                .map(|result| match result {
                    peripherals::Inspection::Editable(s) => Setting::Device(s),
                    peripherals::Inspection::Report(s) => Setting::Report(s),
                })
                .map_err(|e| e.to_string()),
        }
    }
}

impl Setting {
    fn apply(self, index: u32) -> Result<Self, String> {
        match self {
            Self::Profile(before) => {
                let mode = before
                    .choices
                    .get(index as usize)
                    .ok_or("Select a profile")?;
                profiles::apply(&before, *mode)
                    .map(Self::Profile)
                    .map_err(|e| e.to_string())
            }
            Self::Report(_) => Err("Read-only firmware report".into()),
            Self::Device(before) => peripherals::apply(&before, index)
                .map(Self::Device)
                .map_err(|e| e.to_string()),
        }
    }
}

#[derive(Clone)]
struct Editor {
    row: adw::ActionRow,
    actions: gtk::Box,
    picker: gtk::DropDown,
    level: gtk::SpinButton,
    toggle: gtk::Switch,
}
impl Editor {
    fn show(&self, kind: Kind, setting: &Setting) {
        let keyboard = matches!(kind, Kind::Device(Control::Keyboard));
        self.level.set_visible(keyboard);
        self.picker.set_visible(matches!(kind, Kind::Profile));
        self.toggle
            .set_visible(matches!(kind, Kind::Device(Control::ChargeLimit)));
        let editable = match setting {
            Setting::Report(message) => {
                self.row.set_subtitle(message);
                false
            }
            Setting::Profile(current) => {
                self.row.set_subtitle(if current.held {
                    "Profile held by an application"
                } else if current.degraded {
                    "System performance is limited"
                } else {
                    current.active.key()
                });
                let names = current.choices.iter().map(|m| m.key()).collect::<Vec<_>>();
                self.picker.set_model(Some(&gtk::StringList::new(&names)));
                if let Some(index) = current.choices.iter().position(|m| *m == current.active) {
                    self.picker.set_selected(index as u32);
                }
                !current.held && current.choices.len() > 1
            }
            Setting::Device(s) if keyboard => {
                self.level.set_range(0., f64::from(s.maximum));
                self.level.set_value(f64::from(s.current));
                self.row
                    .set_subtitle(&format!("{} / {}", s.current, s.maximum));
                true
            }
            Setting::Device(s) => {
                self.toggle.set_active(s.current == 1);
                self.row
                    .set_subtitle("Uses the charge threshold defined by the device");
                true
            }
        };
        self.actions.set_visible(editable);
    }
}

fn editor(group: &adw::PreferencesGroup, kind: Kind) {
    let row = adw::ActionRow::builder()
        .title(kind.title())
        .use_markup(false)
        .build();
    let refresh = gtk::Button::builder()
        .icon_name("view-refresh-symbolic")
        .valign(gtk::Align::Center)
        .tooltip_text("Refresh status")
        .build();
    row.add_suffix(&refresh);
    group.add(&row);
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let picker = gtk::DropDown::from_strings(&[]);
    picker.set_hexpand(true);
    picker.set_tooltip_text(Some(kind.title()));
    let level = gtk::SpinButton::with_range(0., 1., 1.);
    level.set_tooltip_text(Some(kind.title()));
    let apply = gtk::Button::with_label("Apply");
    actions.append(&picker);
    let toggle = gtk::Switch::builder()
        .valign(gtk::Align::Center)
        .tooltip_text("Battery charge limit")
        .build();
    actions.append(&toggle);
    actions.append(&level);
    actions.append(&apply);
    actions.set_visible(false);
    group.add(&actions);
    let state = std::rc::Rc::new(std::cell::RefCell::new(None::<Setting>));
    for (button, write) in [(&refresh, false), (&apply, true)] {
        let state = state.clone();
        let row = row.downgrade();
        let picker = picker.downgrade();
        let level = level.downgrade();
        let toggle = toggle.downgrade();
        let actions = actions.downgrade();
        button.connect_clicked(move |_| {
            let Some(row) = row.upgrade() else { return };
            let Some(actions) = actions.upgrade() else {
                return;
            };
            let Some(picker) = picker.upgrade() else {
                return;
            };
            let Some(level) = level.upgrade() else { return };
            let Some(toggle) = toggle.upgrade() else {
                return;
            };
            let ui = Editor {
                toggle,
                row,
                actions,
                picker,
                level,
            };
            let prior = state.take();
            let state = state.clone();
            let selected = if ui.toggle.is_visible() {
                u32::from(ui.toggle.is_active())
            } else if ui.level.is_visible() {
                ui.level.value_as_int() as u32
            } else {
                ui.picker.selected()
            };
            ui.row.set_sensitive(false);
            ui.row
                .set_subtitle(if write { "Applying…" } else { "Checking…" });
            ui.actions.set_visible(false);
            gtk::glib::spawn_future_local(async move {
                let result = gtk::gio::spawn_blocking(move || {
                    if write {
                        prior.ok_or("Refresh before changing")?.apply(selected)
                    } else {
                        kind.fetch()
                    }
                })
                .await
                .unwrap_or_else(|_| Err("Service unavailable".into()));
                ui.row.set_sensitive(true);
                match result {
                    Err(e) => ui.row.set_subtitle(&e),
                    Ok(current) => {
                        ui.show(kind, &current);
                        state.replace(Some(current));
                    }
                }
            });
        });
    }
    let weak = refresh.downgrade();
    group.connect_map(move |_| {
        if let Some(b) = weak.upgrade()
            && b.is_sensitive()
        {
            b.emit_clicked();
        }
    });
}

/// Only explicit Apply clicks invoke service setters. Mapping reads support.
pub(super) fn services(body: &gtk::Box) {
    let group = adw::PreferencesGroup::builder()
        .title("Linux controls")
        .description("Power profiles use the system service. TuxDeck never changes the fan mode in this build.")
        .build();
    for kind in [
        Kind::Profile,
        Kind::Device(Control::Keyboard),
        Kind::Device(Control::ChargeLimit),
    ] {
        editor(&group, kind);
    }
    body.append(&group);
}

use tuxdeck_core::Feature;

pub(super) const SENSORS: [Feature; 12] = [
    Feature::NitroCpuFan,
    Feature::NitroGpuFan,
    Feature::NitroCpuMode,
    Feature::NitroGpuMode,
    Feature::NitroCpuDuty,
    Feature::NitroGpuDuty,
    Feature::NitroCpuTemp,
    Feature::NitroGpuTemp,
    Feature::NitroCharge,
    Feature::NitroTimeout,
    Feature::NitroUsb,
    Feature::NitroKeyboard,
];

/// Rerun identity checks on refresh. Never keep a reading from a removed driver.
pub(super) fn nitro_sensors(body: &gtk::Box, initial: &Report) {
    let refresh = gtk::Button::builder()
        .icon_name("view-refresh-symbolic")
        .tooltip_text("Refresh Nitro sensors")
        .build();
    let group = adw::PreferencesGroup::builder()
        .title("Firmware sensors")
        .description("Read-only snapshot · Fan duty is a stored setting, not a speed measurement")
        .header_suffix(&refresh)
        .build();
    let rows = SENSORS.map(|feature| {
        let item = adw::ActionRow::builder()
            .title(feature.label())
            .use_markup(false)
            .build();
        group.add(&item);
        (feature, item)
    });
    let display = move |report: Option<&Report>| {
        for (feature, item) in &rows {
            let value = report
                .and_then(|r| {
                    r.snapshot
                        .capabilities
                        .iter()
                        .find(|c| c.feature == *feature)
                })
                .map(|c| c.detail.as_str())
                .unwrap_or(if report.is_some() {
                    "Hardware or firmware match required"
                } else {
                    "Sensor refresh failed"
                });
            item.set_subtitle(value);
        }
    };
    display(Some(initial));
    refresh.connect_clicked(move |button| {
        button.set_sensitive(false);
        let button = button.clone();
        let render = display.clone();
        gtk::glib::spawn_future_local(async move {
            let report = gtk::gio::spawn_blocking(tuxdeck_core::discover).await;
            render(report.as_ref().ok());
            button.set_sensitive(true);
        });
    });
    body.append(&group);
}
