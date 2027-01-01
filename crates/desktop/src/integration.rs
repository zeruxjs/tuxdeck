//! Per-user Shell activation. Package updates never reset user choices.
use super::*;
use gtk::{gio, glib};
use std::{cell::Cell, rc::Rc};

pub(super) fn gnome() -> bool {
    env::var("XDG_CURRENT_DESKTOP")
        .is_ok_and(|v| v.split(':').any(|s| s.eq_ignore_ascii_case("gnome")))
}

pub(super) fn watch(widget: &impl IsA<gtk::Widget>, callback: impl Fn(bool) + 'static) {
    if !gnome() {
        return;
    }
    let callback = Rc::new(callback);
    let up = callback.clone();
    let id = gio::bus_watch_name(
        gio::BusType::Session,
        "io.github.tuxdeck.Integration1",
        gio::BusNameWatcherFlags::NONE,
        move |_, _, _| up(true),
        move |_, _| callback(false),
    );
    let id = Cell::new(Some(id));
    widget.connect_destroy(move |_| {
        if let Some(id) = id.take() {
            gio::bus_unwatch_name(id)
        }
    });
}

const UUID: &str = "integration@tuxdeck.local";
const DIRECTORY: &str = "/usr/share/gnome-shell/extensions/integration@tuxdeck.local";
const MASTER: &str = "disable-user-extensions";

async fn request(method: &str) -> Option<glib::Variant> {
    let bus = gio::bus_get_future(gio::BusType::Session).await.ok()?;
    bus.call_future(
        Some("org.gnome.Shell.Extensions"),
        "/org/gnome/Shell/Extensions",
        "org.gnome.Shell.Extensions",
        method,
        Some(&(UUID,).to_variant()),
        None,
        gio::DBusCallFlags::NONE,
        5000,
    )
    .await
    .ok()
}

#[derive(Clone, Copy)]
enum Action {
    None,
    Open,
    Enable,
    Retry,
}

struct Controls {
    prefs: gio::Settings,
    master: Option<gio::Settings>,
    message: gtk::Label,
    button: gtk::Button,
    action: Cell<Action>,
    active: Cell<bool>,
    generation: Cell<u64>,
    startup: bool,
    instructions: Option<gtk::Label>,
}

impl Controls {
    fn show(&self, text: &str, action: Action) {
        if let Some(instructions) = &self.instructions {
            instructions.set_visible(false);
        }
        gio::Settings::unbind(&self.message, "label");
        self.message.set_label(tr(text));
        language::bind(&self.message, "label", text);
        self.message.set_tooltip_text(Some(tr(text)));
        self.action.set(action);
        self.button.set_visible(!matches!(action, Action::None));
        let title = match action {
            Action::None => return,
            Action::Open => "Open Extensions",
            Action::Enable => "Enable TuxDeck",
            Action::Retry => "Check again",
        };
        gio::Settings::unbind(&self.button, "label");
        self.button.set_label(tr(title));
        language::bind(&self.button, "label", title);
        self.button.set_tooltip_text(Some(tr(title)));
    }
    fn refresh(self: &Rc<Self>, manual: bool) {
        let epoch = self.generation.get().wrapping_add(1);
        self.generation.set(epoch);
        if !self.prefs.boolean("integration-enabled") {
            self.show("Desktop Integration is off in Customization.", Action::None);
            return;
        }
        if self.active.get() {
            self.show("GNOME integration active", Action::None);
            return;
        }
        self.show("Checking GNOME…", Action::None);
        let state = self.clone();
        glib::spawn_future_local(async move {
            let dir = std::path::Path::new(DIRECTORY);
            let installed = relm4::spawn_blocking(move || {
                ["metadata.json", "extension.js"]
                    .iter()
                    .all(|file| dir.join(file).is_file())
            })
            .await
            .unwrap_or(false);
            let info = request("GetExtensionInfo").await;
            if state.generation.get() != epoch {
                return;
            }
            if !installed {
                state.show("GNOME integration files are missing. Reinstall the TuxDeck desktop DEB, then sign out and back in.",Action::Retry);
                return;
            }
            let Some((fields,)) =
                info.and_then(|v| v.get::<(std::collections::HashMap<String, glib::Variant>,)>())
            else {
                state.show("TuxDeck is installed, but GNOME Shell did not respond. Check your desktop session.",Action::Retry);
                return;
            };
            if state.master.as_ref().is_some_and(|m| m.boolean(MASTER)) {
                state.show(if fields.is_empty(){
                    "TuxDeck is installed. Turn on the main switch in Extensions, then sign out and back in so GNOME finds TuxDeck. The switch also affects other extensions."
                }else{"GNOME extensions are off. Turn on the main switch in Extensions. This also affects other extensions."},Action::Open);
                return;
            }
            if fields.is_empty() {
                state.show(if state.startup { "TuxDeck will finish GNOME setup at your next login." }else{ "You can keep working. To finish sooner, save your work, open the top-right system menu, choose Power → Log Out, then sign back in to your Linux account." },Action::None);
                if let Some(instructions) = &state.instructions {
                    instructions.set_visible(true);
                }
                return;
            }
            if fields.get("path").and_then(glib::Variant::str) != Some(DIRECTORY) {
                state.show("GNOME found a different copy of TuxDeck. Check for another installation in Extensions.",Action::Open);
                return;
            }
            if fields
                .get("error")
                .and_then(glib::Variant::str)
                .is_some_and(|v| !v.is_empty())
            {
                state.show(
                    "GNOME reported an error loading TuxDeck. Open Extensions to view the error.",
                    Action::Open,
                );
                return;
            }
            if !manual && (!state.startup || state.prefs.boolean("integration-attempted")) {
                state.show(
                    "TuxDeck is installed but inactive in GNOME.",
                    Action::Enable,
                );
                return;
            }
            if state
                .prefs
                .set_boolean("integration-attempted", true)
                .is_err()
            {
                state.show("Desktop Integration preferences are locked.", Action::None);
                return;
            }
            state.show("Starting TuxDeck in GNOME…", Action::None);
            let ok = request("EnableExtension")
                .await
                .and_then(|v| v.get::<(bool,)>())
                == Some((true,));
            if ok {
                glib::timeout_future_seconds(4).await;
            }
            if state.generation.get() == epoch {
                state.show(if ok{"GNOME accepted the request but TuxDeck did not start. Check TuxDeck in Extensions."}else{"GNOME could not enable TuxDeck. Check permissions in Extensions."},Action::Open);
            }
        });
    }
}

pub(super) fn bind(
    body: &gtk::Box,
    s: &gio::Settings,
    message: &gtk::Label,
    button: &gtk::Button,
    instructions: Option<&gtk::Label>,
) {
    let startup = instructions.is_some();
    let master = gio::SettingsSchemaSource::default()
        .and_then(|source| source.lookup("org.gnome.shell", true))
        .filter(|schema| schema.has_key(MASTER))
        .map(|schema| gio::Settings::new_full(&schema, gio::SettingsBackend::NONE, None));
    let controls = Rc::new(Controls {
        prefs: s.clone(),
        master,
        message: message.clone(),
        button: button.clone(),
        action: Cell::new(Action::None),
        active: Cell::new(false),
        generation: Cell::new(0),
        startup,
        instructions: instructions.cloned(),
    });
    button.set_visible(false);
    let weak = Rc::downgrade(&controls);
    button.connect_clicked(move |_|{
        let Some(c)=weak.upgrade() else{return};
        match c.action.get(){
            Action::None=>(),
            Action::Open=>{
                let launched=["org.gnome.Extensions.desktop","com.mattjakeman.ExtensionManager.desktop"].iter()
                    .filter_map(|id|gio::DesktopAppInfo::new(id))
                    .any(|app|app.launch(&[],gio::AppLaunchContext::NONE).is_ok());
                if !launched{c.show("Open GNOME Extensions manually. If unavailable, install the GNOME Extensions app.",Action::Retry);}
            }
            Action::Enable|Action::Retry=>c.refresh(true),
        }
    });
    if let Some(master) = &controls.master {
        let weak = Rc::downgrade(&controls);
        master.connect_changed(Some(MASTER), move |_, _| {
            if let Some(c) = weak.upgrade() {
                c.refresh(false);
            }
        });
    }
    let weak = Rc::downgrade(&controls);
    s.connect_changed(Some("integration-enabled"), move |prefs, _| {
        if let Some(c) = weak.upgrade() {
            if startup && !prefs.boolean("integration-enabled") {
                let _ = prefs.set_boolean("integration-attempted", false);
                glib::spawn_future_local(async {
                    let _ = request("DisableExtension").await;
                });
            }
            c.refresh(false);
        }
    });
    watch(body, move |active| {
        controls.active.set(active);
        controls.refresh(false);
    });
}

pub(super) fn preferences(body: &gtk::Box, s: &gio::Settings, rows: &mut Vec<gtk::Box>) {
    if !gnome() {
        return;
    }
    let group = column(6, "settings-list");
    body.append(&group);
    group.append(&label("Desktop Integration", "bar-title"));
    for (key, title, help) in [
        (
            "integration-enabled",
            "Enable Desktop Integration",
            "Use GNOME panel icons and capture across apps when history is enabled. Turning off clears Shell history and persists across updates.",
        ),
        (
            "integration-notice",
            "Show Integration Notice",
            "List features missing GNOME access at startup.",
        ),
        (
            "integration-status",
            "Show Integration Status",
            "Display the current GNOME connection below.",
        ),
    ] {
        rows.push(background::switch(&group, s, key, title, help));
    }
    let status = label("Checking GNOME…", "copy");
    group.append(&status);
    s.bind("integration-status", &status, "visible")
        .get_only()
        .build();
    let button = gtk::Button::with_label(tr("Enable in GNOME"));
    button.add_css_class("action-deck");
    group.append(&button);
    bind(body, s, &status, &button, None);
}
