//! Minimal system-bus service. No shell, network or direct device writes.
mod panel;
use gio::{glib, prelude::*};
use panel::{Backend, Linux, State};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};
use tuxdeck_ipc::{self as ipc, Error, Percent};

type Failure = Box<dyn std::error::Error>;

fn register<B: Backend + Send + 'static>(
    bus: &gio::DBusConnection,
    state: State<B>,
    sleep: Arc<AtomicU64>,
) -> Result<gio::RegistrationId, Failure> {
    let info = gio::DBusNodeInfo::for_xml(ipc::HARDWARE_XML)?
        .lookup_interface(ipc::HARDWARE)
        .ok_or("missing interface")?;
    let state = Arc::new(Mutex::new(state));
    let busy = std::rc::Rc::new(std::cell::Cell::new(false));
    Ok(bus
        .register_object(ipc::PANEL_PATH, &info)
        .method_call(move |_, sender, _, _, method, params, reply| {
            let Some(sender) = sender.filter(|s| gio::dbus_is_unique_name(s)) else {
                return reply.return_dbus_error(&Error::Denied.name(), "Missing bus identity");
            };
            let command = match method {
                "GetPanel" => None,
                "TestPanel" => match params.get::<(u64,)>() {
                    Some((g,)) => Some((None, g)),
                    None => {
                        return reply
                            .return_dbus_error(&Error::Invalid.name(), "Expected generation");
                    }
                },
                "SetPanelBrightness" => match params
                    .get::<(u32, u64)>()
                    .and_then(|(p, g)| Some((Percent::new(p).ok()?, g)))
                {
                    Some((p, g)) => Some((Some(p), g)),
                    None => {
                        return reply
                            .return_dbus_error(&Error::Invalid.name(), "Invalid brightness");
                    }
                },
                _ => {
                    return reply
                        .return_dbus_error(&Error::Unsupported.name(), "Unknown operation");
                }
            };
            if busy.replace(true) {
                return reply.return_dbus_error(&Error::Busy.name(), "Request in progress");
            }
            let busy = busy.clone();
            let sender = sender.to_owned();
            let state = state.clone();
            let sleep = sleep.clone();
            glib::spawn_future_local(async move {
                let result = gio::spawn_blocking(move || {
                    let mut state = state.lock().map_err(|_| Error::Failed)?;
                    match command {
                        None => state.status(&sleep).map(|v| v.to_variant()),
                        Some((None, g)) => state
                            .test_panel(&sleep, &sender, g)
                            .map(|value| (value,).to_variant()),
                        Some((Some(p), g)) => state
                            .change(&sleep, &sender, p, g)
                            .map(|value| (value,).to_variant()),
                    }
                })
                .await
                .unwrap_or(Err(Error::Failed));
                busy.set(false);
                match result {
                    Ok(value) => reply.return_value(Some(&value)),
                    Err(error) => reply.return_dbus_error(&error.name(), &error.to_string()),
                }
            });
        })
        .build()?)
}

// The low bits mark sleep and shutdown independently. Every signal advances
// the revision so a completed suspend/resume invalidates old snapshots.
fn watch_sleep(bus: &gio::DBusConnection, epoch: Arc<AtomicU64>) -> [gio::SignalSubscription; 2] {
    [("PrepareForSleep", 1u64), ("PrepareForShutdown", 2u64)].map(|(signal, mask)| {
        let epoch = epoch.clone();
        bus.subscribe_to_signal(
            Some("org.freedesktop.login1"),
            Some("org.freedesktop.login1.Manager"),
            Some(signal),
            Some("/org/freedesktop/login1"),
            None,
            gio::DBusSignalFlags::NONE,
            move |event| {
                if let Some((preparing,)) = event.parameters.get::<(bool,)>() {
                    epoch
                        .try_update(Ordering::AcqRel, Ordering::Acquire, |v| {
                            Some((v.wrapping_add(4) & !mask) | (u64::from(preparing) * mask))
                        })
                        .ok();
                }
            },
        )
    })
}

fn main() -> Result<(), Failure> {
    let args: Vec<_> = std::env::args().skip(1).take(4).collect();
    let (enrolled, probe, kernel) = match args.as_slice() {
        [] => (None, None, None),
        [flag, name, release]
            if name == "intel_backlight" && !release.is_empty() && release.len() <= 128 =>
        {
            match flag.as_str() {
                "--test-panel" => (None, Some(name.clone()), Some(release.clone())),
                "--verified-panel" => (Some(name.clone()), None, Some(release.clone())),
                _ => return Err("Unknown panel mode".into()),
            }
        }
        _ => {
            return Err(
                "usage: tuxdeck-daemon [--verified-panel|--test-panel intel_backlight KERNEL]"
                    .into(),
            );
        }
    };
    let bus = ipc::system_bus()?;
    bus.set_exit_on_close(true);
    let sleep = Arc::new(AtomicU64::new(0));
    let _sub = watch_sleep(&bus, sleep.clone());
    let seed = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos() as u64;
    let _id = register(
        &bus,
        State::new(Linux(bus.clone(), kernel), enrolled, seed).with_probe(probe),
        sleep,
    )?;
    ipc::claim(&bus, ipc::HARDWARE)?;
    glib::MainLoop::new(None, false).run();
    Ok(())
}

#[cfg(test)]
mod tests;
