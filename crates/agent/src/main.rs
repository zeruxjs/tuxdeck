//! User-bus capability discovery. The agent never proxies privileged operations.
use gio::{glib, prelude::*};
use std::{cell::RefCell, collections::BTreeSet, rc::Rc};
use tuxdeck_ipc as ipc;

type Features = Rc<RefCell<BTreeSet<&'static str>>>;
fn watch(
    source: &gio::DBusConnection,
    session: &gio::DBusConnection,
    features: &Features,
    name: &str,
    label: &'static str,
) {
    let update = |present: bool| {
        let set = features.clone();
        let bus = session.clone();
        move || {
            let changed = if present {
                set.borrow_mut().insert(label)
            } else {
                set.borrow_mut().remove(label)
            };
            if changed
                && bus
                    .emit_signal(
                        None,
                        ipc::SESSION_PATH,
                        ipc::SESSION,
                        "FeaturesChanged",
                        None,
                    )
                    .is_err()
            {
                eprintln!("event=session_signal_failed");
            }
        }
    };
    let add = update(true);
    let remove = update(false);
    // Watches intentionally live for the full agent lifetime.
    let _watch = gio::bus_watch_name_on_connection(
        source,
        name,
        gio::BusNameWatcherFlags::NONE,
        move |_, _, _| add(),
        move |_, _| remove(),
    );
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let status = std::fs::read_to_string("/proc/self/status")?;
    let ids = status
        .lines()
        .find_map(|l| l.strip_prefix("Uid:"))
        .ok_or("Unknown user")?;
    if ids.split_whitespace().any(|v| v == "0") {
        return Err("The session agent cannot run as root".into());
    }
    let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)?;
    bus.set_exit_on_close(true);
    let info = gio::DBusNodeInfo::for_xml(ipc::SESSION_XML)?
        .lookup_interface(ipc::SESSION)
        .ok_or("Missing session interface")?;
    let features = Features::default();
    let active = features.clone();
    let _id = bus
        .register_object(ipc::SESSION_PATH, &info)
        .method_call(move |_, _, _, _, _, _, reply| {
            let labels = active.borrow().iter().copied().collect::<Vec<_>>();
            reply.return_value(Some(&(labels,).to_variant()));
        })
        .build()?;
    watch(
        &bus,
        &bus,
        &features,
        "org.freedesktop.portal.Desktop",
        "portal",
    );
    let system_bus = ipc::system_bus()?;
    system_bus.set_exit_on_close(true);
    {
        let system = &system_bus;
        for (name, label) in [
            ("org.freedesktop.UPower", "upower"),
            ("org.freedesktop.login1", "logind"),
            ("org.freedesktop.UPower.PowerProfiles", "power-profiles"),
            (ipc::HARDWARE, "hardware-service"),
        ] {
            watch(system, &bus, &features, name, label);
        }
    }
    ipc::claim(&bus, ipc::SESSION)?;
    glib::MainLoop::new(None, false).run();
    Ok(())
}
