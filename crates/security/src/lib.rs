//! System-bus sender binding and per-request authorization. No grant caching.
use gio::{
    DBusConnection,
    glib::{Variant, variant::ObjectPath},
    prelude::*,
};
use std::collections::HashMap;
use tuxdeck_ipc::{ACTION, Error, Result};

const LOGIN: &str = "org.freedesktop.login1";
const MANAGER: &str = "/org/freedesktop/login1";
const SESSION: &str = "org.freedesktop.login1.Session";
const DBUS: &str = "org.freedesktop.DBus";
type Properties = HashMap<String, Variant>;

fn call(
    bus: &DBusConnection,
    name: &str,
    path: &str,
    interface: &str,
    method: &str,
    args: Variant,
) -> Result<Variant> {
    bus.call_sync(
        Some(name),
        path,
        interface,
        method,
        Some(&args),
        None,
        gio::DBusCallFlags::NONE,
        if method == "CheckAuthorization" {
            30000
        } else {
            1500
        },
        gio::Cancellable::NONE,
    )
    .map_err(|_| Error::Denied)
}

fn identity(bus: &DBusConnection, sender: &str) -> Result<ObjectPath> {
    if !gio::dbus_is_unique_name(sender) {
        return Err(Error::Denied);
    }
    let credential = |method| {
        call(
            bus,
            DBUS,
            "/org/freedesktop/DBus",
            DBUS,
            method,
            (sender,).to_variant(),
        )?
        .get::<(u32,)>()
        .map(|v| v.0)
        .ok_or(Error::Denied)
    };
    let pid = credential("GetConnectionUnixProcessID")?;
    let uid = credential("GetConnectionUnixUser")?;
    if uid == 0 || pid == 0 {
        return Err(Error::Denied);
    }
    let (path,) = call(
        bus,
        LOGIN,
        MANAGER,
        "org.freedesktop.login1.Manager",
        "GetSessionByPID",
        (pid,).to_variant(),
    )?
    .get::<(ObjectPath,)>()
    .ok_or(Error::Denied)?;
    let (props,) = call(
        bus,
        LOGIN,
        &path,
        "org.freedesktop.DBus.Properties",
        "GetAll",
        (SESSION,).to_variant(),
    )?
    .get::<(Properties,)>()
    .ok_or(Error::Denied)?;
    if !active(&props, uid) {
        return Err(Error::Denied);
    }
    let (sleep,) = call(
        bus,
        LOGIN,
        MANAGER,
        "org.freedesktop.DBus.Properties",
        "Get",
        ("org.freedesktop.login1.Manager", "PreparingForSleep").to_variant(),
    )?
    .get::<(Variant,)>()
    .ok_or(Error::Denied)?;
    if sleep.get::<bool>() != Some(false) {
        return Err(Error::Conflict);
    }
    Ok(path)
}

fn active(props: &Properties, uid: u32) -> bool {
    props
        .get("User")
        .and_then(|v| v.get::<(u32, ObjectPath)>())
        .is_some_and(|v| v.0 == uid)
        && props.get("Active").and_then(Variant::get::<bool>) == Some(true)
        && props.get("Remote").and_then(Variant::get::<bool>) == Some(false)
        && props.get("LockedHint").and_then(Variant::get::<bool>) == Some(false)
        && props.get("Type").and_then(Variant::str) == Some("wayland")
}

fn subject(sender: &str) -> Variant {
    let attributes = Properties::from([("name".into(), sender.to_variant())]);
    (
        ("system-bus-name", attributes),
        ACTION,
        HashMap::<String, String>::new(),
        1u32,
        "",
    )
        .to_variant()
}

/// A short-lived capability bound to the unique sender and original session.
pub struct Grant {
    bus: DBusConnection,
    sender: String,
    session: ObjectPath,
}
impl Grant {
    pub fn authorize(bus: &DBusConnection, sender: &str) -> Result<Self> {
        let session = identity(bus, sender)?;
        let policy = "org.freedesktop.PolicyKit1";
        let decision = call(
            bus,
            policy,
            "/org/freedesktop/PolicyKit1/Authority",
            "org.freedesktop.PolicyKit1.Authority",
            "CheckAuthorization",
            subject(sender),
        )?;
        if !matches!(
            decision.get::<((bool, bool, HashMap<String, String>),)>(),
            Some(((true, false, _),))
        ) {
            return Err(Error::Denied);
        }
        Ok(Self {
            bus: bus.clone(),
            sender: sender.into(),
            session,
        })
    }
    /// Consume the grant. Verify the caller is still connected after authentication.
    pub fn apply(
        self,
        device: &str,
        raw: u32,
        baseline: u32,
        validate: impl FnOnce() -> Result<()>,
    ) -> Result<Restore> {
        if identity(&self.bus, &self.sender)? != self.session {
            return Err(Error::Denied);
        }
        let owner = call(
            &self.bus,
            DBUS,
            "/org/freedesktop/DBus",
            DBUS,
            "GetNameOwner",
            (&self.sender,).to_variant(),
        )?;
        if owner.get::<(String,)>().as_ref().map(|v| &v.0) != Some(&self.sender) {
            return Err(Error::Denied);
        }
        validate()?;
        let target = Restore {
            baseline,
            bus: self.bus,
            session: self.session,
            device: device.into(),
        };
        target.write(raw)?;
        Ok(target)
    }
}
/// Bound to the original session and device. Used only for immediate compensation.
pub struct Restore {
    baseline: u32,
    bus: DBusConnection,
    session: ObjectPath,
    device: String,
}
impl Restore {
    fn write(&self, value: u32) -> Result<()> {
        call(
            &self.bus,
            LOGIN,
            &self.session,
            SESSION,
            "SetBrightness",
            ("backlight", &self.device, value).to_variant(),
        )
        .map(|_| ())
        .map_err(|_| Error::RecoveryFailed)
    }
    pub fn rollback(self) -> Result<()> {
        self.write(self.baseline)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn subject_matches_polkit_abi() {
        let value = subject(":1.25");
        assert_eq!(value.type_().as_str(), "((sa{sv})sa{ss}us)");
        assert!(!gio::dbus_is_unique_name("org.fake.Client"));
    }
    #[test]
    fn rejects_spoofed_or_inactive_sessions() -> std::result::Result<(), Box<dyn std::error::Error>>
    {
        let mut p = Properties::from([
            (
                "User".into(),
                (1000u32, ObjectPath::try_from("/test")?).to_variant(),
            ),
            ("Remote".into(), false.to_variant()),
            ("Active".into(), true.to_variant()),
            ("LockedHint".into(), false.to_variant()),
            ("Type".into(), "wayland".to_variant()),
        ]);
        assert!(active(&p, 1000));
        assert!(!active(&p, 1001));
        for key in ["Remote", "Active", "LockedHint"] {
            let mut other = p.clone();
            other.insert(key.into(), (key != "Active").to_variant());
            assert!(!active(&other, 1000));
        }
        p.remove("Type");
        assert!(!active(&p, 1000));
        Ok(())
    }
}
