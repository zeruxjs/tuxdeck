//! Session worker. No GTK, system bus, clipboard data or persistent samples.
use gio::{glib, prelude::*};
use std::{cell::RefCell, rc::Rc};
use tuxdeck_clipboard::{BUS, PATH, XML};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if !std::fs::read_to_string("/proc/self/status")?
        .lines()
        .find_map(|l| l.strip_prefix("Uid:"))
        .is_some_and(|line| {
            line.split_whitespace()
                .filter(|v| v.parse::<u32>().is_ok_and(|n| n > 0))
                .count()
                == 4
        })
    {
        return Err("Requires a regular user session".into());
    }
    let settings = tuxdeck_clipboard::settings().ok_or("Missing background preferences")?;
    let loop_ = glib::MainLoop::new(None, false);
    let shutdown = loop_.clone();
    settings.connect_changed(Some("background"), move |prefs, _| {
        if !prefs.boolean("background") {
            shutdown.quit();
        }
    });
    // Login activation must not claim a name or read counters when opted out.
    if !settings.boolean("background") {
        return Ok(());
    }
    let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)?;
    bus.set_exit_on_close(true);
    let info = gio::DBusNodeInfo::for_xml(XML)?
        .lookup_interface(BUS)
        .ok_or("Missing interface")?;
    let summary = Rc::new(RefCell::new(String::new()));
    let latest = summary.clone();
    let _object = bus
        .register_object(PATH, &info)
        .method_call(move |_, _, _, _, _, _, reply| {
            reply.return_value(Some(&(latest.borrow().as_str(),).to_variant()));
        })
        .build()?;
    if tuxdeck_ipc::claim(&bus, BUS).is_err() {
        return Ok(());
    }
    let timer = RefCell::new(None::<glib::SourceId>);
    let refresh = move |s: &gio::Settings| {
        if let Some(id) = timer.borrow_mut().take() {
            id.remove();
        }
        if !s.boolean("monitor") {
            *summary.borrow_mut() = "Resource monitoring is off".to_owned();
            return;
        }
        let mut sampler = tuxdeck_monitoring::Aggregate::default();
        *summary.borrow_mut() = sampler.summary();
        let current = summary.clone();
        *timer.borrow_mut() = Some(glib::timeout_add_seconds_local(5, move || {
            *current.borrow_mut() = sampler.summary();
            glib::ControlFlow::Continue
        }));
    };
    refresh(&settings);
    settings.connect_changed(Some("monitor"), move |s, _| refresh(s));
    let exe = gio::File::for_path(std::env::current_exe()?);
    let monitor = exe.monitor_file(gio::FileMonitorFlags::NONE, gio::Cancellable::NONE)?;
    let stop = loop_.clone();
    monitor.connect_changed(move |_, _, _, event| {
        if matches!(
            event,
            gio::FileMonitorEvent::Deleted | gio::FileMonitorEvent::MovedOut
        ) {
            stop.quit();
        }
    });
    loop_.run();
    Ok(())
}
