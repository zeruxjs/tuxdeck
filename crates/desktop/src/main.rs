mod controls;
mod curve;
mod monitor;
use relm4::{ComponentParts, ComponentSender, RelmApp, SimpleComponent, adw, adw::prelude::*, gtk};
use std::{env, fs, io, process::ExitCode};
use tuxdeck_core::{Access, Report};
use tuxdeck_storage::Theme;

struct App {
    root: adw::ApplicationWindow,
    stack: gtk::Stack,
    dashboard: gtk::Box,
    loading: gtk::Label,
}
#[derive(Debug)]
enum Message {
    Ready(Box<Report>, io::Result<Theme>),
}
fn page(stack: &gtk::Stack, title: &str) -> gtk::Box {
    let body = gtk::Box::new(gtk::Orientation::Vertical, 18);
    for side in ["margin-start", "margin-end", "margin-top", "margin-bottom"] {
        body.set_property(side, 20i32);
    }
    let heading = gtk::Label::builder()
        .label(title)
        .xalign(0.)
        .css_classes(["title-1"])
        .build();
    body.append(&heading);
    let clamp = adw::Clamp::builder().maximum_size(720).child(&body).build();
    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&clamp)
        .build();
    stack.add_titled(&scroll, Some(title), title);
    body
}
fn row(group: &adw::PreferencesGroup, title: &str, value: &str) {
    let item = adw::ActionRow::builder()
        .use_markup(false)
        .title(title)
        .subtitle(value)
        .build();
    group.add(&item);
}

fn apply(theme: Theme) {
    adw::StyleManager::default().set_color_scheme(match theme {
        Theme::System => adw::ColorScheme::Default,
        Theme::Light => adw::ColorScheme::ForceLight,
        Theme::Dark => adw::ColorScheme::ForceDark,
    });
}

fn settings(stack: &gtk::Stack, loaded: io::Result<Theme>) -> gtk::SearchEntry {
    let body = page(stack, "Settings");
    let search = gtk::SearchEntry::builder()
        .placeholder_text("Search settings")
        .build();
    body.append(&search);
    let group = adw::PreferencesGroup::builder().title("Appearance").build();
    let status = gtk::Label::builder().wrap(true).build();
    let theme = loaded.unwrap_or_else(|e| {
        eprintln!("event=theme_load_failed kind={:?}", e.kind());
        status.set_label("Could not read appearance settings. Using system theme.");
        Theme::System
    });
    apply(theme);
    let options = gtk::StringList::new(&["System", "Light", "Dark"]);
    let choice = adw::ComboRow::builder()
        .title("Color scheme")
        .model(&options)
        .selected(theme as u32)
        .build();
    group.add(&choice);
    body.append(&group);
    body.append(&status);
    let empty = gtk::Label::new(Some("No matching settings"));
    empty.set_visible(false);
    body.append(&empty);
    search.connect_search_changed(move |entry| {
        let found = "appearance color scheme theme system light dark"
            .contains(&entry.text().trim().to_lowercase());
        group.set_visible(found);
        empty.set_visible(!found);
    });
    choice.connect_selected_notify(move |choice| {
        let theme = match choice.selected() {
            1 => Theme::Light,
            2 => Theme::Dark,
            _ => Theme::System,
        };
        apply(theme);
        choice.set_sensitive(false);
        let choice = choice.clone();
        let status = status.clone();
        gtk::glib::spawn_future_local(async move {
            let result = relm4::spawn_blocking(move || theme.save()).await;
            if matches!(result, Ok(Ok(()))) {
                status.set_label("");
            } else {
                eprintln!("event=theme_save_failed");
                status.set_label("Theme applied for this session only. Could not save settings.");
            }
            choice.set_sensitive(true);
        });
    });
    search
}

fn navigation(root: &adw::ApplicationWindow, stack: &gtk::Stack, search: &gtk::SearchEntry) {
    let actions = gtk::gio::SimpleActionGroup::new();
    let shortcuts = gtk::ShortcutController::new();
    shortcuts.set_propagation_phase(gtk::PropagationPhase::Capture);
    for (name, key, page) in [
        ("dashboard", gtk::gdk::Key::_1, "Dashboard"),
        ("hardware", gtk::gdk::Key::_2, "Hardware"),
        ("nitro", gtk::gdk::Key::_4, "Nitro"),
        ("monitor", gtk::gdk::Key::_3, "Monitor"),
        ("settings", gtk::gdk::Key::comma, "Settings"),
        ("search", gtk::gdk::Key::f, "Settings"),
    ] {
        if stack.child_by_name(page).is_none() {
            continue;
        }
        let action = gtk::gio::SimpleAction::new(name, None);
        let stack = stack.downgrade();
        let search = search.downgrade();
        action.connect_activate(move |_, _| {
            if let Some(stack) = stack.upgrade() {
                stack.set_visible_child_name(page);
                if name == "search"
                    && let Some(entry) = search.upgrade()
                {
                    entry.grab_focus();
                    entry.select_region(0, -1);
                }
            }
        });
        actions.add_action(&action);
        shortcuts.add_shortcut(gtk::Shortcut::new(
            Some(gtk::KeyvalTrigger::new(
                key,
                gtk::gdk::ModifierType::CONTROL_MASK,
            )),
            Some(gtk::NamedAction::new(&format!("nav.{name}"))),
        ));
    }
    root.insert_action_group("nav", Some(&actions));
    root.add_controller(shortcuts);
}

impl SimpleComponent for App {
    type Init = ();
    type Input = Message;
    type Output = ();
    type Root = adw::ApplicationWindow;
    type Widgets = ();

    fn init_root() -> Self::Root {
        adw::ApplicationWindow::builder()
            .title("TuxDeck")
            .default_width(940)
            .default_height(680)
            .width_request(320)
            .height_request(320)
            .build()
    }
    fn init(_: (), root: Self::Root, sender: ComponentSender<Self>) -> ComponentParts<Self> {
        let model = Self::shell(root);
        relm4::spawn_blocking(move || {
            let _ = sender.input_sender().send(Message::Ready(
                Box::new(tuxdeck_core::discover()),
                Theme::load(),
            ));
        });
        ComponentParts { model, widgets: () }
    }

    fn update(&mut self, Message::Ready(report, theme): Message, _: ComponentSender<Self>) {
        self.render(*report, theme);
    }
}

impl App {
    fn shell(root: adw::ApplicationWindow) -> Self {
        let stack = gtk::Stack::builder().vexpand(true).build();
        let loading = gtk::Label::new(Some("Discovering hardware…"));
        let dashboard = page(&stack, "Dashboard");
        dashboard.append(&loading);
        let nav = gtk::StackSidebar::builder().stack(&stack).build();
        let split = adw::OverlaySplitView::builder()
            .sidebar(&nav)
            .content(&stack)
            .build();
        let header = adw::HeaderBar::new();
        let toggle = gtk::ToggleButton::builder()
            .icon_name("sidebar-show-symbolic")
            .tooltip_text("Show navigation")
            .build();
        split
            .bind_property("show-sidebar", &toggle, "active")
            .bidirectional()
            .sync_create()
            .build();
        header.pack_start(&toggle);
        let layout = adw::ToolbarView::new();
        layout.add_top_bar(&header);
        layout.set_content(Some(&split));
        root.set_content(Some(&layout));
        let narrow = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
            adw::BreakpointConditionLengthType::MaxWidth,
            680.,
            adw::LengthUnit::Sp,
        ));
        narrow.add_setter(&split, "collapsed", Some(&true.to_value()));
        narrow.add_setter(&split, "show-sidebar", Some(&false.to_value()));
        root.add_breakpoint(narrow);
        let weak = split.downgrade();
        stack.connect_visible_child_notify(move |_| {
            if let Some(view) = weak.upgrade()
                && view.is_collapsed()
            {
                view.set_show_sidebar(false);
            }
        });
        Self {
            root,
            stack,
            dashboard,
            loading,
        }
    }

    fn render(&self, report: Report, theme: io::Result<Theme>) -> gtk::SearchEntry {
        let body = &self.dashboard;
        body.remove(&self.loading);
        let device = adw::PreferencesGroup::builder()
            .title("This computer")
            .build();
        let nitro = report.nitro_details().map(|details| {
            let panel = page(&self.stack, "Nitro");
            let evidence = adw::PreferencesGroup::builder()
                .title("AN515-56 · Read-only evidence")
                .description("Manufacturer controls are locked. Values were read at startup.")
                .build();
            for (key, value) in details {
                row(&evidence, key, &value);
            }
            controls::services(&panel);
            monitor::cooling(&panel);
            curve::install(&panel);
            controls::nitro_sensors(&panel, &report);
            panel.append(&evidence);
            let interfaces = adw::PreferencesGroup::builder()
                .title("Hardware interfaces")
                .build();
            panel.append(&interfaces);
            interfaces
        });
        for (key, value) in report.details {
            row(&device, key, &value);
        }
        body.append(&device);
        let diagnostics = adw::PreferencesGroup::builder()
            .title("Hardware availability")
            .build();
        let inputs = adw::PreferencesGroup::builder()
            .title("Read-only snapshot")
            .description("Captured when TuxDeck opened")
            .build();
        let mut available = false;
        for cap in report.snapshot.capabilities {
            if let Some(group) = &nitro {
                if controls::SENSORS.contains(&cap.feature) {
                    continue;
                }
                if cap.feature.is_nitro_diagnostic() {
                    row(group, cap.feature.label(), &cap.detail);
                    continue;
                }
                if matches!(
                    cap.feature,
                    tuxdeck_core::Feature::FanControl | tuxdeck_core::Feature::FanSpeed
                ) {
                    row(group, cap.feature.label(), &cap.detail);
                }
            }
            if cap.access == Access::ReadOnly {
                available = true;
                row(&inputs, cap.feature.label(), &cap.detail);
            } else {
                row(&diagnostics, cap.feature.label(), &cap.detail);
            }
        }
        body.append(&diagnostics);
        if available {
            let hardware = page(&self.stack, "Hardware");
            hardware.append(&inputs);
            if nitro.is_none() {
                controls::services(&hardware);
            }
            controls::install(&hardware);
        }
        monitor::install(&self.stack);
        let search = settings(&self.stack, theme);
        navigation(&self.root, &self.stack, &search);
        search
    }
}

fn main() -> ExitCode {
    // Check real, effective, saved and filesystem UID before initializing GTK.
    let allowed = fs::read_to_string("/proc/self/status").is_ok_and(|s| non_root(&s));
    if !allowed
        || env::var("XDG_SESSION_TYPE").as_deref() != Ok("wayland")
        || env::var_os("WAYLAND_DISPLAY").is_none_or(|s| s.is_empty())
    {
        eprintln!("TuxDeck requires a non-root Wayland session.");
        return ExitCode::FAILURE;
    }
    gtk::gdk::set_allowed_backends("wayland");
    RelmApp::new("io.github.tuxdeck.TuxDeck").run::<App>(());
    ExitCode::SUCCESS
}

fn non_root(status: &str) -> bool {
    let Some(ids) = status.lines().find_map(|l| l.strip_prefix("Uid:")) else {
        return false;
    };
    let mut ids = ids.split_whitespace();
    (0..4).all(|_| {
        ids.next()
            .is_some_and(|s| s.parse::<u32>().is_ok_and(|id| id > 0))
    }) && ids.next().is_none()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fail_closed() {
        assert!(non_root("Uid: 1000 1000 1000 1000"));
        for line in ["", "Uid: 1", "Uid: 1000 0 0 1000", "Uid: x 1 1 1"] {
            assert!(!non_root(line));
        }
    }
}

#[cfg(test)]
mod wayland;
