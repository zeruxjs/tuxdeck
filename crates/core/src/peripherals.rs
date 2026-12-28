//! Standard UPower changes and read-only OEM evidence. Never accept application-provided object paths.
use gio::{
    DBusConnection,
    glib::{Variant, variant::ObjectPath},
    prelude::*,
};
use std::fmt;

const POWER: &str = "org.freedesktop.UPower";
const ROOT: &str = "/org/freedesktop/UPower";
const KEYBOARD: &str = "org.freedesktop.UPower.KbdBacklight";
const DEVICE: &str = "org.freedesktop.UPower.Device";
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    Keyboard,
    ChargeLimit,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setting {
    pub current: u32,
    pub maximum: u32,
    control: Control,
    path: ObjectPath,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Unavailable,
    Ambiguous,
    Invalid,
    Changed,
    Denied,
    Unconfirmed,
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Unavailable => "No supported UPower interface",
            Self::Ambiguous => "Multiple devices detected. No automatic selection.",
            Self::Invalid => "Value outside the device range",
            Self::Changed => "Device or state changed. Refresh before retrying.",
            Self::Denied => "Service request failed or was denied",
            Self::Unconfirmed => "Change could not be confirmed. Check the current state.",
        })
    }
}
impl std::error::Error for Error {}
type Result<T> = std::result::Result<T, Error>;
fn bus() -> Result<DBusConnection> {
    tuxdeck_ipc::system_bus().map_err(|_| Error::Unavailable)
}
fn get(
    b: &DBusConnection,
    path: &str,
    iface: &str,
    method: &str,
    args: Variant,
) -> Result<Variant> {
    b.call_sync(
        Some(POWER),
        path,
        iface,
        method,
        Some(&args),
        None,
        gio::DBusCallFlags::NONE,
        1500,
        gio::Cancellable::NONE,
    )
    .map_err(|_| Error::Unavailable)
}
fn battery_flag(b: &DBusConnection, path: &str, key: &str) -> Result<bool> {
    get(
        b,
        path,
        "org.freedesktop.DBus.Properties",
        "Get",
        (DEVICE, key).to_variant(),
    )?
    .get::<(Variant,)>()
    .and_then(|(v,)| v.get::<bool>())
    .ok_or(Error::Unavailable)
}
fn read(b: &DBusConnection, control: Control) -> Result<Setting> {
    let method = match control {
        Control::Keyboard => "EnumerateKbdBacklights",
        Control::ChargeLimit => "EnumerateDevices",
    };
    let (paths,) = get(b, ROOT, POWER, method, ().to_variant())?
        .get::<(Vec<ObjectPath>,)>()
        .ok_or(Error::Unavailable)?;
    let mut matches = paths.into_iter().filter(|p| match control {
        Control::Keyboard => p.starts_with("/org/freedesktop/UPower/KbdBacklight"),
        Control::ChargeLimit => p.starts_with("/org/freedesktop/UPower/devices/battery_"),
    });
    let path = matches.next().ok_or(Error::Unavailable)?;
    if matches.next().is_some() {
        return Err(Error::Ambiguous);
    }
    let (current, maximum) = match control {
        Control::Keyboard => {
            let level = |method| {
                get(b, &path, KEYBOARD, method, ().to_variant())?
                    .get::<(i32,)>()
                    .and_then(|(n,)| u32::try_from(n).ok())
                    .ok_or(Error::Unavailable)
            };
            (level("GetBrightness")?, level("GetMaxBrightness")?)
        }
        Control::ChargeLimit => {
            if !battery_flag(b, &path, "PowerSupply")?
                || !battery_flag(b, &path, "ChargeThresholdSupported")?
            {
                return Err(Error::Unavailable);
            }
            (
                u32::from(battery_flag(b, &path, "ChargeThresholdEnabled")?),
                1,
            )
        }
    };
    if maximum == 0 || current > maximum {
        return Err(Error::Unavailable);
    }
    Ok(Setting {
        control,
        path,
        current,
        maximum,
    })
}
/// Report only devices for which the service can return a bounded current value.
pub fn status(control: Control) -> Result<Setting> {
    read(&bus()?, control)
}
/// Read-only firmware reports never contain a UPower write capability.
pub enum Inspection {
    Editable(Setting),
    Report(String),
}

/// Run off the main thread. Only fall back when UPower has no control.
pub fn inspect(control: Control) -> Result<Inspection> {
    match status(control) {
        Ok(s) => Ok(Inspection::Editable(s)),
        Err(Error::Unavailable) => {
            let feature = match control {
                Control::Keyboard => crate::Feature::NitroKeyboard,
                Control::ChargeLimit => crate::Feature::NitroCharge,
            };
            let report = crate::discover()
                .snapshot
                .capabilities
                .into_iter()
                .find(|c| c.feature == feature && c.access == crate::Access::ReadOnly)
                .ok_or(Error::Unavailable)?;
            let hint = match control {
                Control::Keyboard => {
                    "Fn+F9 dims and Fn+F10 brightens on the marked keys. Refresh to read the level."
                }
                Control::ChargeLimit => {
                    "Read-only. A safe charge-limit change has not been verified."
                }
            };
            Ok(Inspection::Report(format!("{} · {hint}", report.detail)))
        }
        Err(e) => Err(e),
    }
}

fn validate(before: &Setting, current: &Setting, target: u32) -> Result<()> {
    if before != current {
        return Err(Error::Changed);
    }
    if target > current.maximum {
        return Err(Error::Invalid);
    }
    Ok(())
}
/// Change one enumerated setting, leaving policy and permissions with UPower.
pub fn apply(before: &Setting, target: u32) -> Result<Setting> {
    change(&bus()?, before, target)
}
fn change(b: &DBusConnection, before: &Setting, target: u32) -> Result<Setting> {
    let current = read(b, before.control)?;
    validate(before, &current, target)?;
    if target == current.current {
        return Ok(current);
    }
    let (iface, method, args) = match current.control {
        Control::Keyboard => (
            KEYBOARD,
            "SetBrightness",
            (i32::try_from(target).map_err(|_| Error::Invalid)?,).to_variant(),
        ),
        Control::ChargeLimit => (DEVICE, "EnableChargeThreshold", (target == 1,).to_variant()),
    };
    b.call_sync(
        Some(POWER),
        &current.path,
        iface,
        method,
        Some(&args),
        None,
        gio::DBusCallFlags::ALLOW_INTERACTIVE_AUTHORIZATION,
        30000,
        gio::Cancellable::NONE,
    )
    .map_err(|_| Error::Denied)?;
    let after = read(b, before.control).map_err(|_| Error::Unconfirmed)?;
    if current.path != after.path || current.maximum != after.maximum || after.current != target {
        return Err(Error::Unconfirmed);
    }
    Ok(after)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_stale_devices_and_invalid_ranges()
    -> std::result::Result<(), Box<dyn std::error::Error>> {
        let mut a = Setting {
            current: 0,
            maximum: 1,
            control: Control::ChargeLimit,
            path: ObjectPath::try_from("/battery")?,
        };
        let old = a.clone();
        assert_eq!(validate(&old, &a, 1), Ok(()));
        assert_eq!(validate(&old, &a, 2), Err(Error::Invalid));
        a.path = ObjectPath::try_from("/other")?;
        assert_eq!(validate(&old, &a, 1), Err(Error::Changed));
        Ok(())
    }
}

#[cfg(test)]
#[path = "peripheral_bus.rs"]
mod peripheral_bus;
