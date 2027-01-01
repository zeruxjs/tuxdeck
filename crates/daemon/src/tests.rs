//! End-to-end private bus. No system-bus address or physical panel is used here.
use super::*;
use gio::{
    DBusConnection,
    glib::{Variant, variant::ObjectPath},
};
use panel::Reading;
use std::{
    collections::HashMap,
    io::{BufRead, BufReader},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, AtomicU32},
    time::Duration,
};
use tuxdeck_security::{Grant, Restore};

struct Private(std::process::Child);
impl Drop for Private {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn connect(address: &str) -> Result<DBusConnection, Failure> {
    Ok(DBusConnection::for_address_sync(
        address,
        gio::DBusConnectionFlags::AUTHENTICATION_CLIENT
            | gio::DBusConnectionFlags::MESSAGE_BUS_CONNECTION,
        None,
        gio::Cancellable::NONE,
    )?)
}

#[derive(Default)]
struct Fixture {
    level: AtomicU32,
    fail_once: AtomicBool,
    allow: AtomicBool,
    pending: AtomicBool,
    managed: AtomicBool,
    wrong_unit: AtomicBool,
    writes: AtomicU32,
}
struct Mock(DBusConnection, Arc<Fixture>);
impl Backend for Mock {
    type Permit = Grant;
    type Recovery = Restore;
    fn read(&self) -> ipc::Result<Reading> {
        if self.1.fail_once.swap(false, Ordering::SeqCst) {
            return Err(Error::Failed);
        }
        Ok(Reading {
            name: "test-panel".into(),
            path: "/fake".into(),
            max: 1000,
            current: self.1.level.load(Ordering::SeqCst),
        })
    }
    fn authorize(&self, sender: &str) -> ipc::Result<Grant> {
        Grant::authorize(&self.0, sender)
    }
    fn apply(
        &self,
        permit: Grant,
        before: &Reading,
        target: u32,
        validate: impl FnOnce() -> ipc::Result<()>,
    ) -> ipc::Result<Restore> {
        permit.apply(&before.name, target, before.current, validate)
    }
    fn restore(&self, receipt: Restore) -> ipc::Result<()> {
        receipt.rollback()
    }
}

fn mocks(bus: &DBusConnection, fixture: &Arc<Fixture>, caller: &str) -> Result<(), Failure> {
    let uid = std::fs::read_to_string("/proc/self/status")?
        .lines()
        .find_map(|l| {
            l.strip_prefix("Uid:")?
                .split_whitespace()
                .next()?
                .parse::<u32>()
                .ok()
        })
        .ok_or("uid")?;
    let interfaces = gio::DBusNodeInfo::for_xml(
        r#"<node>
 <interface name="org.freedesktop.login1.Manager">
 <method name="GetUser"><arg type="u" direction="in"/><arg type="o" direction="out"/></method>
 <method name="GetSessionByPID"><arg type="u" direction="in"/><arg type="o" direction="out"/></method>
 <property name="PreparingForShutdown" type="b" access="read"/>
 <property name="PreparingForSleep" type="b" access="read"/>
 </interface>
 <interface name="org.freedesktop.login1.User">
 <property name="Display" type="(so)" access="read"/>
 </interface>
 <interface name="org.freedesktop.systemd1.Manager">
 <method name="GetUnitByPID"><arg type="u" direction="in"/><arg type="o" direction="out"/></method>
 </interface>
 <interface name="org.freedesktop.login1.Session">
 <property name="Class" type="s" access="read"/>
 <property name="Seat" type="(so)" access="read"/>
 <property name="User" type="(uo)" access="read"/>
 <property name="Active" type="b" access="read"/>
 <property name="Remote" type="b" access="read"/>
 <property name="LockedHint" type="b" access="read"/>
 <property name="Type" type="s" access="read"/>
 <method name="SetBrightness"><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="u" direction="in"/></method>
 </interface>
 <interface name="org.freedesktop.PolicyKit1.Authority">
 <method name="CheckAuthorization"><arg type="(sa{sv})" direction="in"/><arg type="s" direction="in"/><arg type="a{ss}" direction="in"/><arg type="u" direction="in"/><arg type="s" direction="in"/><arg type="(bba{ss})" direction="out"/></method>
 </interface>
 </node>"#,
    )?;
    let path = ObjectPath::try_from("/org/freedesktop/login1/session/test")?;
    let user = ObjectPath::try_from("/user")?;
    let info = |name| {
        interfaces
            .lookup_interface(name)
            .ok_or("missing mock interface")
    };
    let f = fixture.clone();
    let manager = ObjectPath::try_from(format!(
        "/org/freedesktop/systemd1/unit/user_40{uid}_2eservice"
    ))?;
    let invalid = ObjectPath::try_from("/wrong")?;
    bus.register_object(
        "/org/freedesktop/systemd1",
        &info("org.freedesktop.systemd1.Manager")?,
    )
    .method_call(move |_, _, _, _, _, _, reply| {
        let unit = if f.wrong_unit.load(Ordering::SeqCst) {
            invalid.clone()
        } else {
            manager.clone()
        };
        reply.return_value(Some(&(unit,).to_variant()));
    })
    .build()?;
    let display = path.clone();
    bus.register_object("/user", &info("org.freedesktop.login1.User")?)
        .property(move |_, _, _, _, _| ("test", display.clone()).to_variant())
        .build()?;
    let f = fixture.clone();
    let user_path = user.clone();
    let seat = ObjectPath::try_from("/seat")?;
    bus.register_object(
        "/org/freedesktop/login1",
        &info("org.freedesktop.login1.Manager")?,
    )
    .method_call(move |_, _, _, _, method, _, reply| {
        if method == "GetUser" {
            reply.return_value(Some(&(user_path.clone(),).to_variant()))
        } else if f.managed.load(Ordering::SeqCst) {
            reply.return_dbus_error("org.freedesktop.login1.NoSessionForPID", "manager scope")
        } else {
            reply.return_value(Some(&(path.clone(),).to_variant()))
        }
    })
    .property(|_, _, _, _, _| false.to_variant())
    .build()?;
    let f = fixture.clone();
    bus.register_object(
        "/org/freedesktop/login1/session/test",
        &info("org.freedesktop.login1.Session")?,
    )
    .property(move |_, _, _, _, name| match name {
        "User" => (uid, user.clone()).to_variant(),
        "Type" => "wayland".to_variant(),
        "Class" => "user".to_variant(),
        "Seat" => ("seat0", seat.clone()).to_variant(),
        "Active" => true.to_variant(),
        _ => false.to_variant(),
    })
    .method_call(move |_, _, _, _, _, args, reply| {
        if let Some((sub, name, n)) = args.get::<(String, String, u32)>()
            && sub == "backlight"
            && name == "test-panel"
            && n <= 1000
        {
            f.level.store(n, Ordering::SeqCst);
            f.writes.fetch_add(1, Ordering::SeqCst);
            if n == 700 {
                f.fail_once.store(true, Ordering::SeqCst);
            }
            reply.return_value(None);
        } else {
            reply.return_dbus_error("org.test.Invalid", "unexpected target")
        }
    })
    .build()?;
    let caller = caller.to_owned();
    let f = fixture.clone();
    bus.register_object(
        "/org/freedesktop/PolicyKit1/Authority",
        &info("org.freedesktop.PolicyKit1.Authority")?,
    )
    .method_call(move |_, _, _, _, _, args, reply| {
        let subject = args
            .child_value(0)
            .get::<(String, HashMap<String, Variant>)>();
        let valid = subject.is_some_and(|(kind, attrs)| {
            kind == "system-bus-name"
                && attrs.get("name").and_then(Variant::str) == Some(caller.as_str())
        }) && args.child_value(1).str() == Some(ipc::ACTION);
        let allowed = valid && f.allow.load(Ordering::SeqCst);
        f.pending.store(true, Ordering::SeqCst);
        let f = f.clone();
        glib::timeout_add_local_once(Duration::from_millis(200), move || {
            f.pending.store(false, Ordering::SeqCst);
            reply.return_value(Some(
                &((allowed, false, HashMap::<String, String>::new()),).to_variant(),
            ));
        });
    })
    .build()?;
    ipc::claim(bus, "org.freedesktop.systemd1")?;
    ipc::claim(bus, "org.freedesktop.login1")?;
    ipc::claim(bus, "org.freedesktop.PolicyKit1")?;
    Ok(())
}

#[test]
fn private_bus_controls() -> Result<(), Failure> {
    let mut daemon = Private(
        Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--print-address=1"])
            .stdout(Stdio::piped())
            .spawn()?,
    );
    let mut address = String::new();
    BufReader::new(daemon.0.stdout.take().ok_or("missing bus address")?).read_line(&mut address)?;
    let service = connect(address.trim())?;
    let client = connect(address.trim())?;
    let other = connect(address.trim())?;
    let fixture = Arc::new(Fixture::default());
    fixture.level.store(500, Ordering::SeqCst);
    let sleep = Arc::new(AtomicU64::new(0));
    mocks(
        &service,
        &fixture,
        &client.unique_name().ok_or("missing name")?,
    )?;
    let _watch = watch_sleep(&service, sleep.clone());
    let backend = Mock(service.clone(), fixture.clone());
    let mut locked = State::new(Mock(service.clone(), fixture.clone()), None, 0);
    assert!(!locked.status(&sleep)?.2);
    assert_eq!(
        locked.change(&sleep, ":1.99", Percent::new(50)?, 1),
        Err(Error::Unsupported)
    );
    let _id = register(
        &service,
        State::new(backend, Some("test-panel".into()), 100).with_probe(Some("test-panel".into())),
        sleep.clone(),
        Lighting::Disabled,
    )?;
    ipc::claim(&service, ipc::HARDWARE)?;
    let context = glib::MainContext::default();
    context.block_on(async move {
        let run = gio::spawn_blocking(move || -> Result<(), String> {
            let check = || -> Result<(), Failure> {
                let original = ipc::panel(&client)?;
                assert!(original.enabled);
                assert_eq!(original.percent, 50);
                let set = |p, g| ipc::set_panel(&client, Percent::new(p)?, g);
                let raw = |v: Variant| {
                    client.call_sync(
                        Some(ipc::HARDWARE),
                        ipc::PANEL_PATH,
                        ipc::HARDWARE,
                        "SetPanelBrightness",
                        Some(&v),
                        None,
                        gio::DBusCallFlags::NONE,
                        2000,
                        gio::Cancellable::NONE,
                    )
                };
                assert!(raw((55u32, original.generation, ":1.1").to_variant()).is_err());
                for n in [0u32, 4, 101, u32::MAX] {
                    assert!(raw((n, original.generation).to_variant()).is_err());
                }
                assert_eq!(set(55, 0), Err(Error::Conflict));
                assert_eq!(set(55, original.generation), Err(Error::Denied));
                assert_eq!(fixture.writes.load(Ordering::SeqCst), 0);
                std::thread::sleep(Duration::from_millis(1050));
                fixture.allow.store(true, Ordering::SeqCst);
                let response = std::thread::scope(|scope| {
                    let request = scope.spawn(|| set(60, original.generation));
                    for _ in 0..100 {
                        if fixture.pending.load(Ordering::SeqCst) {
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    assert!(fixture.pending.load(Ordering::SeqCst));
                    assert_eq!(
                        ipc::set_panel(&other, Percent::new(40)?, original.generation),
                        Err(Error::Busy)
                    );
                    request.join().map_err(|_| Error::Failed)?
                });
                assert_eq!(response, Ok(60));
                assert_eq!(set(80, original.generation), Err(Error::Conflict));
                let after = ipc::panel(&client)?;
                let signal = |event: &str, preparing: bool| -> Result<(), Failure> {
                    let old = sleep.load(Ordering::Acquire);
                    service.emit_signal(
                        None,
                        "/org/freedesktop/login1",
                        "org.freedesktop.login1.Manager",
                        event,
                        Some(&(preparing,).to_variant()),
                    )?;
                    for _ in 0..200 {
                        if sleep.load(Ordering::Acquire) != old {
                            return Ok(());
                        }
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    Err("sleep signal not received".into())
                };
                signal("PrepareForSleep", true)?;
                assert!(matches!(ipc::panel(&client), Err(Error::Conflict)));
                signal("PrepareForShutdown", true)?;
                signal("PrepareForSleep", false)?;
                assert!(matches!(ipc::panel(&client), Err(Error::Conflict)));
                signal("PrepareForShutdown", false)?;
                assert_eq!(set(80, after.generation), Err(Error::Conflict));
                let resumed = ipc::panel(&client)?;
                assert_eq!(resumed.percent, 60);
                std::thread::sleep(Duration::from_millis(1050));
                assert_eq!(set(70, resumed.generation), Err(Error::Failed));
                assert_eq!(fixture.level.load(Ordering::SeqCst), 600);
                assert_eq!(fixture.writes.load(Ordering::SeqCst), 3);
                std::thread::sleep(Duration::from_millis(1050));
                fixture.managed.store(true, Ordering::SeqCst);
                fixture.wrong_unit.store(true, Ordering::SeqCst);
                let before = ipc::panel(&client)?;
                assert_eq!(
                    ipc::test_panel(&client, before.generation),
                    Err(Error::Denied)
                );
                assert_eq!(fixture.writes.load(Ordering::SeqCst), 3);
                fixture.wrong_unit.store(false, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(1050));
                assert_eq!(ipc::test_panel(&client, before.generation)?, 60);
                assert_eq!(fixture.level.load(Ordering::SeqCst), 600);
                assert_eq!(fixture.writes.load(Ordering::SeqCst), 5);
                // An approved request for the rounded display value must never write.
                fixture.level.store(603, Ordering::SeqCst);
                let unchanged = ipc::panel(&client)?;
                assert_eq!(set(60, unchanged.generation), Ok(60));
                assert_eq!(fixture.level.load(Ordering::SeqCst), 603);
                assert_eq!(fixture.writes.load(Ordering::SeqCst), 5);
                // Disconnect while the authority is deciding. Even a positive
                // answer may no longer be used on behalf of that unique name.
                std::thread::sleep(Duration::from_millis(1050));
                let fresh = ipc::panel(&client)?;
                std::thread::scope(|scope| -> Result<(), Failure> {
                    let request = scope.spawn(|| set(50, fresh.generation));
                    for _ in 0..100 {
                        if fixture.pending.load(Ordering::SeqCst) {
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    assert!(fixture.pending.load(Ordering::SeqCst));
                    client.close_sync(gio::Cancellable::NONE)?;
                    assert!(request.join().map_err(|_| Error::Failed)?.is_err());
                    Ok(())
                })?;
                std::thread::sleep(Duration::from_millis(400));
                assert_eq!(ipc::panel(&other)?.percent, 60);
                assert_eq!(fixture.writes.load(Ordering::SeqCst), 5);
                Ok(())
            };
            check().map_err(|e| e.to_string())
        });
        run.await
            .map_err(|_| "private bus worker failed")?
            .map_err(Failure::from)
    })
}
