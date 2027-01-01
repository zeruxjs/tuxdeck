//! Versioned D-Bus contracts. Never accept a client-supplied identity or path.
use gio::{
    DBusConnection,
    glib::{self, Variant},
    prelude::*,
};
use std::fmt;
pub mod lighting;

pub const HARDWARE: &str = "io.github.tuxdeck.Hardware1";
pub const PANEL_PATH: &str = "/io/github/tuxdeck/Hardware1";
pub const SESSION: &str = "io.github.tuxdeck.Session1";
pub const SESSION_PATH: &str = "/io/github/tuxdeck/Session1";
pub const ACTION: &str = "io.github.tuxdeck.set-panel-brightness";
pub const HARDWARE_XML: &str =
    include_str!("../../../packaging/dbus/io.github.tuxdeck.Hardware1.xml");
pub const SESSION_XML: &str =
    include_str!("../../../packaging/dbus/io.github.tuxdeck.Session1.xml");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    Denied,
    Conflict,
    Unsupported,
    Busy,
    Failed,
    Unavailable,
    RecoveryFailed,
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Invalid => "Expected brightness between 5 and 100 percent",
            Self::Denied => "Unlock the local Wayland session and approve the administrator prompt. Check the Polkit agent if no prompt appears.",
            Self::Conflict => "Unlock the screen and wait for panel brightness to settle. Refresh before retrying.",
            Self::Unsupported => "No verified panel is enabled",
            Self::Busy => "Another request is active or rate limited",
            Self::Failed => "Operation could not be verified",
            Self::Unavailable => "Check that tuxdeck-services is installed and D-Bus is running. Refresh before retrying a timed-out request.",
            Self::RecoveryFailed => "Panel state uncertain. Check the display and use the brightness keys if necessary.",
        })
    }
}
impl std::error::Error for Error {}
impl Error {
    pub fn name(self) -> String {
        format!("{HARDWARE}.Error.{self:?}")
    }
    fn remote(e: glib::Error) -> Self {
        let name = gio::DBusError::remote_error(&e);
        [
            Self::Invalid,
            Self::Denied,
            Self::Conflict,
            Self::Unsupported,
            Self::Busy,
            Self::Failed,
            Self::RecoveryFailed,
        ]
        .into_iter()
        .find(|v| Some(v.name().as_str()) == name.as_deref())
        .unwrap_or(Self::Unavailable)
    }
}
pub type Result<T> = std::result::Result<T, Error>;

/// Only validated values can cross the control boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Percent(u32);
impl Percent {
    pub fn new(value: u32) -> Result<Self> {
        if (5..=100).contains(&value) {
            Ok(Self(value))
        } else {
            Err(Error::Invalid)
        }
    }
    pub fn get(self) -> u32 {
        self.0
    }
}
#[derive(Debug, Clone, Copy)]
pub struct Panel {
    pub percent: u32,
    pub generation: u64,
    pub enabled: bool,
}

/// Pin the Linux system bus. Ignore address overrides in privileged processes.
pub fn system_bus() -> Result<DBusConnection> {
    DBusConnection::for_address_sync(
        "unix:path=/run/dbus/system_bus_socket",
        gio::DBusConnectionFlags::AUTHENTICATION_CLIENT
            | gio::DBusConnectionFlags::MESSAGE_BUS_CONNECTION,
        None,
        gio::Cancellable::NONE,
    )
    .map_err(|_| Error::Unavailable)
}

/// Claim a fixed name without queueing behind an existing instance.
pub fn claim(bus: &DBusConnection, name: &str) -> Result<()> {
    let response = bus
        .call_sync(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
            "RequestName",
            Some(&(name, 4u32).to_variant()),
            None,
            gio::DBusCallFlags::NONE,
            2000,
            gio::Cancellable::NONE,
        )
        .map_err(|_| Error::Unavailable)?;
    if response.get::<(u32,)>() == Some((1,)) {
        Ok(())
    } else {
        Err(Error::Busy)
    }
}

fn request(bus: &DBusConnection, method: &str, args: Variant) -> Result<Variant> {
    bus.call_sync(
        Some(HARDWARE),
        PANEL_PATH,
        HARDWARE,
        method,
        Some(&args),
        None,
        gio::DBusCallFlags::NONE,
        if method == "GetPanel" { 3000 } else { 65000 },
        gio::Cancellable::NONE,
    )
    .map_err(Error::remote)
}
pub fn panel(bus: &DBusConnection) -> Result<Panel> {
    let (percent, generation, enabled) = request(bus, "GetPanel", ().to_variant())?
        .get::<(u32, u64, bool)>()
        .ok_or(Error::Failed)?;
    if percent > 100 {
        return Err(Error::Failed);
    }
    Ok(Panel {
        percent,
        generation,
        enabled,
    })
}
/// Request the separately enrolled probe. No raw value or device name crosses IPC.
pub fn test_panel(bus: &DBusConnection, generation: u64) -> Result<u32> {
    request(bus, "TestPanel", (generation,).to_variant())?
        .get::<(u32,)>()
        .map(|v| v.0)
        .filter(|v| *v <= 100)
        .ok_or(Error::Failed)
}

pub fn set_panel(bus: &DBusConnection, value: Percent, generation: u64) -> Result<u32> {
    request(
        bus,
        "SetPanelBrightness",
        (value.get(), generation).to_variant(),
    )?
    .get::<(u32,)>()
    .map(|v| v.0)
    .filter(|v| *v <= 100)
    .ok_or(Error::Failed)
}
pub fn features() -> Result<Vec<String>> {
    let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)
        .map_err(|_| Error::Unavailable)?;
    bus.call_sync(
        Some(SESSION),
        SESSION_PATH,
        SESSION,
        "GetFeatures",
        None,
        None,
        gio::DBusCallFlags::NONE,
        3000,
        gio::Cancellable::NONE,
    )
    .map_err(Error::remote)?
    .get::<(Vec<String>,)>()
    .map(|v| v.0)
    .filter(|v| {
        v.len() <= 16
            && v.iter()
                .all(|s| s.len() <= 64 && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-'))
    })
    .ok_or(Error::Failed)
}

/// No client-selected bytes, paths, effects or system identifiers.
pub fn restore_keyboard_red() -> Result<()> {
    request(&system_bus()?, "RestoreKeyboardRed", ().to_variant())?
        .get::<()>()
        .ok_or(Error::Failed)
}
