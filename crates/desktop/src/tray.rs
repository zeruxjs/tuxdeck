//! Session-only StatusNotifierItem. Closing hides only with a registered host.
use super::*;
use gtk::{
    gio,
    glib::{self, Variant, variant::ObjectPath},
};
use std::{cell::Cell, collections::BTreeMap, rc::Rc};

const ITEM: &str = "org.kde.StatusNotifierItem";
const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const MENU: &str = "com.canonical.dbusmenu";
const XML: &str = include_str!("../../../packaging/dbus/tray.xml");
type Props = BTreeMap<&'static str, Variant>;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Kind {
    #[default]
    App,
    Clipboard,
}

struct Menu {
    kind: Kind,
    panel: std::rc::Weak<history::Panel>,
    shell: std::cell::RefCell<Option<String>>,
    revision: Cell<u32>,
}

impl Menu {
    fn changed(&self, bus: &gio::DBusConnection) {
        let version = self.revision.get().wrapping_add(1);
        self.revision.set(version);
        let shell = self.shell.borrow();
        let Some(owner) = shell.as_deref() else {
            return;
        };
        let _ = bus.emit_signal(
            Some(owner),
            "/Menu",
            MENU,
            "LayoutUpdated",
            Some(&(version, 0i32).to_variant()),
        );
    }
    fn call(
        &self,
        sender: Option<&str>,
        name: &str,
        args: &Variant,
        window: &adw::ApplicationWindow,
        stack: &gtk::Stack,
    ) -> Option<Variant> {
        let panel = self.panel.upgrade();
        let trusted = sender.is_some() && self.shell.borrow().as_deref() == sender;
        let mut rows = Vec::<(i32, String, Option<u64>)>::new();
        if self.kind == Kind::App {
            for (id, title) in [
                (1, "Open TuxDeck"),
                (2, "Clipboard settings"),
                (3, "Quit TuxDeck"),
            ] {
                rows.push((id, tr(title).to_owned(), None));
            }
        } else if let Some(p) = &panel {
            rows.push((4, tr("Search & manage history…").into(), None));
            if trusted {
                // Never recycle a menu ID across revisions: a delayed click must
                // not select the entry that replaced a previously displayed one.
                let base = 100 + ((self.revision.get() % 100_000_000) * 16) as i32;
                let entries = p.menu_entries();
                if entries.is_empty() {
                    rows.push((
                        base,
                        if p.paused() {
                            tr("Private mode · paused")
                        } else {
                            tr("No recent entries")
                        }
                        .into(),
                        None,
                    ));
                }
                for (i, (id, title)) in entries.into_iter().enumerate() {
                    rows.push((base + 1 + i as i32, title, Some(id)));
                }
                if let Some(label) = p.preview_action() {
                    rows.push((8, tr(label).into(), None));
                }
                if p.paused() {
                    rows.push((6, tr("Resume recording").into(), None));
                } else {
                    rows.push((5, tr("Pause · Private mode").into(), None));
                }
                rows.push((7, tr("Clear history…").into(), None));
            }
            rows.push((2, tr("Clipboard settings").into(), None));
        }
        let props = |id: i32| -> Props {
            if id == 0 {
                return BTreeMap::from([("children-display", "submenu".to_variant())]);
            }
            let Some((_, title, entry)) = rows.iter().find(|r| r.0 == id) else {
                return Props::new();
            };
            let mut props = BTreeMap::from([
                ("label", title.to_variant()),
                ("enabled", (id < 100 || entry.is_some()).to_variant()),
                ("visible", true.to_variant()),
            ]);
            let icon = match id {
                1 => Some(APP_ICON),
                2 => Some("preferences-system-symbolic"),
                3 => Some("application-exit-symbolic"),
                4 => Some("system-search-symbolic"),
                5 => Some("media-playback-pause-symbolic"),
                6 => Some("media-playback-start-symbolic"),
                7 => Some("user-trash-symbolic"),
                8 => Some("view-reveal-symbolic"),
                _ => None,
            };
            if let Some(icon) = icon {
                props.insert("icon-name", icon.to_variant());
            }
            props
        };
        let action = |id: i32, event: String| {
            let Some((_, _, entry)) = rows.iter().find(|r| r.0 == id) else {
                return;
            };
            if event != "clicked" {
                return;
            }
            match id {
                1 => window.present(),
                2 => {
                    stack.set_visible_child_name("Clipboard");
                    window.present();
                }
                3 => {
                    if let Some(app) = window.application() {
                        app.quit();
                    }
                }
                _ => {
                    if let Some(p) = &panel {
                        match id {
                            4 => p.quick(None),
                            5 | 6 => p.pause(id == 5),
                            7 => p.confirm_clear(),
                            8 => p.change_previews(),
                            _ => {
                                if let Some(saved) = entry {
                                    p.quick(Some(*saved));
                                }
                            }
                        }
                    }
                }
            }
        };
        match name {
            "GetLayout" => {
                let id = args.child_get::<i32>(0);
                let children = if id == 0 && args.child_get::<i32>(1) != 0 {
                    rows.iter()
                        .map(|(i, _, _)| (*i, props(*i), Vec::<Variant>::new()).to_variant())
                        .collect::<Vec<_>>()
                } else {
                    Vec::new()
                };
                Some((self.revision.get(), (id, props(id), children)).to_variant())
            }
            "GetGroupProperties" => {
                let mut ids = args
                    .child_value(0)
                    .iter()
                    .take(32)
                    .filter_map(|v| v.get::<i32>())
                    .collect::<Vec<_>>();
                if ids.is_empty() {
                    ids.push(0);
                    ids.extend(rows.iter().map(|r| r.0));
                }
                Some(
                    (ids.into_iter()
                        .map(|id| (id, props(id)))
                        .filter(|(_, p)| !p.is_empty())
                        .collect::<Vec<_>>(),)
                        .to_variant(),
                )
            }
            "GetProperty" => Some(
                (props(args.child_get(0))
                    .get(args.child_get::<String>(1).as_str())?
                    .clone(),)
                    .to_variant(),
            ),
            "Event" => {
                action(args.child_get(0), args.child_get(1));
                Some(().to_variant())
            }
            "EventGroup" => {
                for event in args.child_value(0).iter().take(8) {
                    action(event.child_get(0), event.child_get(1));
                }
                Some((Vec::<i32>::new(),).to_variant())
            }
            "AboutToShow" => Some((false,).to_variant()),
            "AboutToShowGroup" => Some((Vec::<i32>::new(), Vec::<i32>::new()).to_variant()),
            _ => None,
        }
    }
}
type Disconnect = Box<dyn FnOnce()>;

#[derive(Default)]
struct Tray {
    kind: Kind,
    panel: std::rc::Weak<history::Panel>,
    requested: Cell<Option<u32>>,
    epoch: Cell<u64>,
    live: std::cell::RefCell<Option<(Rc<Cell<bool>>, Disconnect)>>,
}

impl Tray {
    fn update(
        self: &Rc<Self>,
        show: bool,
        design: u32,
        root: &adw::ApplicationWindow,
        stack: &gtk::Stack,
    ) {
        let request = show.then_some(design);
        if self.requested.replace(request) == request {
            return;
        }
        let epoch = self.epoch.get().wrapping_add(1);
        self.epoch.set(epoch);
        if let Some((live, disconnect)) = self.live.borrow_mut().take() {
            live.set(false);
            disconnect();
        }
        if !show {
            if self.kind == Kind::App && !root.is_visible() {
                root.present();
            }
            return;
        }
        // SNI has no unregister method. Disconnect only this item's bus client.
        let Ok(address) = env::var("DBUS_SESSION_BUS_ADDRESS") else {
            return;
        };
        let state = self.clone();
        let window = root.downgrade();
        let pages = stack.downgrade();
        glib::spawn_future_local(async move {
            let flags = gio::DBusConnectionFlags::AUTHENTICATION_CLIENT
                | gio::DBusConnectionFlags::MESSAGE_BUS_CONNECTION;
            let Ok(bus) = gio::DBusConnection::for_address_future(&address, flags, None).await
            else {
                return;
            };
            if epoch != state.epoch.get() {
                return;
            }
            let Some((window, pages)) = window.upgrade().zip(pages.upgrade()) else {
                return;
            };
            let live = Rc::new(Cell::new(false));
            match register(&state, design, &window, &pages, bus, live.clone()) {
                Ok(disconnect) => *state.live.borrow_mut() = Some((live, disconnect)),
                Err(_) => eprintln!("event=tray_unavailable"),
            }
        });
    }
}

pub(super) fn install(
    root: &adw::ApplicationWindow,
    stack: &gtk::Stack,
    panel: Option<Rc<history::Panel>>,
) {
    let state = Rc::new(Tray::default());
    let prefs = tuxdeck_clipboard::settings();
    let pages = stack.downgrade();
    let window = root.downgrade();
    let tray = state.clone();
    let clipboard = Rc::new(Tray {
        kind: Kind::Clipboard,
        panel: panel.as_ref().map(Rc::downgrade).unwrap_or_default(),
        ..Default::default()
    });
    let active = Rc::new(Cell::new(false));
    let integrated = active.clone();
    let update = move |s: Option<&gio::Settings>| {
        if let Some((root, stack)) = window.upgrade().zip(pages.upgrade()) {
            let keep = s.is_none_or(|s| s.boolean("keep-running"));
            let show = s.is_none_or(|s| s.boolean("show-tray"));
            let design = s.map_or(0, |s| s.uint("tray-design"));
            tray.update(!integrated.get() && (keep || show), design, &root, &stack);
            clipboard.update(
                !integrated.get()
                    && s.is_some_and(|s| {
                        s.boolean("history-enabled") && s.boolean("show-clipboard-icon")
                    }),
                design,
                &root,
                &stack,
            );
            if !keep && !root.is_visible() && root.application().is_some() {
                root.present();
            }
        }
    };
    let refresh = update.clone();
    let settings = prefs.clone();
    let live = active.clone();
    let weak = root.downgrade();
    integration::watch(root, move |on| {
        if live.replace(on)
            && !on
            && let Some(root) = weak.upgrade()
        {
            root.present();
        }
        refresh(settings.as_ref());
    });
    let initial = update.clone();
    let settings = prefs.clone();
    let started = Cell::new(false);
    let pages = stack.downgrade();
    root.connect_map(move |root| {
        if !started.replace(true) {
            if let Some(app) = root.application() {
                for name in ["show", "settings", "clipboard", "quit-desktop"] {
                    let action = gio::SimpleAction::new(name, None);
                    let window = root.downgrade();
                    let pages = pages.clone();
                    action.connect_activate(move |_, _| {
                        let Some(root) = window.upgrade() else { return };
                        if name == "quit-desktop" {
                            if let Some(app) = root.application() {
                                app.quit();
                            }
                            return;
                        }
                        if name != "show"
                            && let Some(stack) = pages.upgrade()
                        {
                            stack.set_visible_child_name(if name == "settings" {
                                "Settings"
                            } else {
                                "Clipboard"
                            });
                        }
                        root.present();
                    });
                    app.add_action(&action);
                }
            }
            initial(settings.as_ref());
        }
    });
    if let Some(s) = &prefs {
        s.connect_changed(None, move |s, key| {
            if matches!(
                key,
                "keep-running"
                    | "show-tray"
                    | "history-enabled"
                    | "tray-design"
                    | "show-clipboard-icon"
            ) {
                update(Some(s));
            }
        });
    }
    root.connect_close_request(move |window| {
        let keep = prefs.as_ref().is_none_or(|s| s.boolean("keep-running"));
        if keep
            && (active.get()
                || state
                    .live
                    .borrow()
                    .as_ref()
                    .is_some_and(|(live, _)| live.get()))
        {
            window.set_visible(false);
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
}

fn register(
    tray: &Tray,
    design: u32,
    root: &adw::ApplicationWindow,
    stack: &gtk::Stack,
    bus: gio::DBusConnection,
    live: Rc<Cell<bool>>,
) -> Result<Disconnect, Box<dyn std::error::Error>> {
    let kind = tray.kind;
    let node = gio::DBusNodeInfo::for_xml(XML)?;
    let window = root.downgrade();
    let (id, title, base) = match kind {
        Kind::App => ("TuxDeck", "TuxDeck", APP_ICON),
        Kind::Clipboard => ("TuxDeckClipboard", "TuxDeck Clipboard", CLIPBOARD_ICON),
    };
    let icon = format!(
        "{base}{}",
        match design {
            1 => "-plain-symbolic",
            2 => "-filled-symbolic",
            _ => "",
        }
    );
    let picker = tray.panel.clone();
    let path = ObjectPath::try_from("/Menu")?;
    let _item = bus
        .register_object(
            "/StatusNotifierItem",
            &node.lookup_interface(ITEM).ok_or("Missing item")?,
        )
        .property(move |_, _, _, _, key| match key {
            "Menu" => path.to_variant(),
            "Category" => "ApplicationStatus".to_variant(),
            "Status" => "Active".to_variant(),
            "Id" => id.to_variant(),
            "Title" => title.to_variant(),
            "IconName" => icon.to_variant(),
            "ItemIsMenu" => false.to_variant(),
            "WindowId" => 0u32.to_variant(),
            _ => "".to_variant(),
        })
        .method_call(move |_, _, _, _, _, _, reply| {
            if let Some(p) = picker.upgrade() {
                p.quick(None);
            } else if let Some(window) = window.upgrade() {
                window.present();
            }
            reply.return_value(None);
        })
        .build()?;
    let window = root.downgrade();
    let pages = stack.downgrade();
    let menu = Rc::new(Menu {
        kind,
        panel: tray.panel.clone(),
        shell: Default::default(),
        revision: Cell::new(1),
    });
    let shell_watch = tray.panel.upgrade().map(|panel| {
        let weak = Rc::downgrade(&menu);
        let conn = bus.downgrade();
        panel.changed.replace(Some(Box::new(move || {
            if let Some((menu, bus)) = weak.upgrade().zip(conn.upgrade()) {
                menu.changed(&bus);
            }
        })));
        let set = menu.clone();
        let unset = menu.clone();
        gio::bus_watch_name_on_connection(
            &bus,
            "org.gnome.Shell",
            gio::BusNameWatcherFlags::NONE,
            move |bus, _, owner| {
                set.shell.replace(Some(owner.to_string()));
                set.changed(&bus);
            },
            move |bus, _| {
                unset.shell.replace(None);
                unset.changed(&bus);
            },
        )
    });
    let _menu = bus
        .register_object("/Menu", &node.lookup_interface(MENU).ok_or("Missing menu")?)
        .property(|_, _, _, _, key| match key {
            "Version" => 3u32.to_variant(),
            "TextDirection" => "ltr".to_variant(),
            "IconThemePath" => Vec::<String>::new().to_variant(),
            _ => "normal".to_variant(),
        })
        .method_call(move |_, sender, _, _, method, args, reply| {
            let value = window
                .upgrade()
                .zip(pages.upgrade())
                .and_then(|(win, pages)| menu.call(sender, method, &args, &win, &pages));
            if let Some(value) = value {
                reply.return_value(Some(&value));
            } else {
                reply.return_dbus_error(
                    "org.freedesktop.DBus.Error.InvalidArgs",
                    "Unknown menu property",
                );
            }
        })
        .build()?;
    let registered = live.clone();
    let lost = live.clone();
    let weak = root.downgrade();
    let generation = Rc::new(Cell::new(0u64));
    let current = generation.clone();
    let _watch = gio::bus_watch_name_on_connection(
        &bus,
        WATCHER,
        gio::BusNameWatcherFlags::NONE,
        move |bus, _, owner| {
            let state = registered.clone();
            let token = current.clone();
            let epoch = token.get();
            let owner = owner.to_owned();
            glib::spawn_future_local(async move {
                let result = bus
                    .call_future(
                        Some(&owner),
                        "/StatusNotifierWatcher",
                        WATCHER,
                        "RegisterStatusNotifierItem",
                        Some(&("/StatusNotifierItem",).to_variant()),
                        None,
                        gio::DBusCallFlags::NONE,
                        3000,
                    )
                    .await;
                if result.is_err() || epoch != token.get() {
                    return;
                }
                let host = bus
                    .call_future(
                        Some(&owner),
                        "/StatusNotifierWatcher",
                        "org.freedesktop.DBus.Properties",
                        "Get",
                        Some(&(WATCHER, "IsStatusNotifierHostRegistered").to_variant()),
                        None,
                        gio::DBusCallFlags::NONE,
                        3000,
                    )
                    .await;
                if epoch == token.get() {
                    state.set(
                        host.ok()
                            .and_then(|v| v.get::<(Variant,)>())
                            .and_then(|(flag,)| flag.get::<bool>())
                            == Some(true),
                    );
                }
            });
        },
        move |_, _| {
            generation.set(generation.get().wrapping_add(1));
            if lost.replace(false)
                && kind == Kind::App
                && let Some(window) = weak.upgrade()
                && !window.is_visible()
            {
                window.present();
            }
        },
    );
    Ok(Box::new(move || {
        if let Some(watch) = shell_watch {
            gio::bus_unwatch_name(watch);
        }
        gio::bus_unwatch_name(_watch);
        glib::spawn_future_local(async move {
            let _ = bus.close_future().await;
        });
    }))
}
