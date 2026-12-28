//! Unprivileged client of the system power profile provider. No service impersonation.
use gio::{DBusConnection, glib::Variant, prelude::*};
use std::{collections::HashMap, fmt};

const SERVICE: &str = "org.freedesktop.UPower.PowerProfiles";
const PATH: &str = "/org/freedesktop/UPower/PowerProfiles";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
type Properties = HashMap<String, Variant>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Saver,
    Balanced,
    Performance,
}
impl Mode {
    pub fn key(self) -> &'static str {
        match self {
            Self::Saver => "power-saver",
            Self::Balanced => "balanced",
            Self::Performance => "performance",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        [Self::Saver, Self::Balanced, Self::Performance]
            .into_iter()
            .find(|m| m.key() == s)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct State {
    pub active: Mode,
    pub choices: Vec<Mode>,
    pub held: bool,
    pub degraded: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Unavailable,
    Invalid,
    Changed,
    Held,
    Rejected,
    Readback,
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Unavailable => "Power profile service unavailable",
            Self::Invalid => "Unsupported power profile",
            Self::Changed => "Profile state changed. Refresh before applying.",
            Self::Held => "An application holds a power profile",
            Self::Rejected => "Profile request denied or timed out. Check the current profile.",
            Self::Readback => "Could not verify the requested profile. Refresh before retrying.",
        })
    }
}
impl std::error::Error for Error {}
fn parse(p: &Properties) -> Result<State, Error> {
    let active = p
        .get("ActiveProfile")
        .and_then(Variant::str)
        .and_then(Mode::parse)
        .ok_or(Error::Invalid)?;
    let list = p
        .get("Profiles")
        .and_then(Variant::get::<Vec<Properties>>)
        .ok_or(Error::Invalid)?;
    let mut choices = Vec::new();
    for entry in list {
        if let Some(mode) = entry
            .get("Profile")
            .and_then(Variant::str)
            .and_then(Mode::parse)
            && !choices.contains(&mode)
        {
            choices.push(mode)
        }
    }
    if !choices.contains(&active) {
        return Err(Error::Invalid);
    }
    let held = !p
        .get("ActiveProfileHolds")
        .and_then(Variant::get::<Vec<Properties>>)
        .ok_or(Error::Invalid)?
        .is_empty();
    let degraded = p
        .get("PerformanceDegraded")
        .and_then(Variant::str)
        .is_some_and(|s| !s.is_empty());
    Ok(State {
        active,
        choices,
        held,
        degraded,
    })
}

trait Provider {
    fn read(&self) -> Result<State, Error>;
    fn set(&self, mode: Mode) -> Result<(), Error>;
}
struct Service(DBusConnection);
impl Service {
    fn connect() -> Result<Self, Error> {
        tuxdeck_ipc::system_bus()
            .map(Self)
            .map_err(|_| Error::Unavailable)
    }
}
impl Provider for Service {
    fn read(&self) -> Result<State, Error> {
        let response = self
            .0
            .call_sync(
                Some(SERVICE),
                PATH,
                PROPERTIES,
                "GetAll",
                Some(&(SERVICE,).to_variant()),
                None,
                gio::DBusCallFlags::NONE,
                2000,
                gio::Cancellable::NONE,
            )
            .map_err(|_| Error::Unavailable)?;
        let (p,) = response.get::<(Properties,)>().ok_or(Error::Invalid)?;
        parse(&p)
    }
    fn set(&self, mode: Mode) -> Result<(), Error> {
        self.0
            .call_sync(
                Some(SERVICE),
                PATH,
                PROPERTIES,
                "Set",
                Some(&(SERVICE, "ActiveProfile", mode.key().to_variant()).to_variant()),
                None,
                gio::DBusCallFlags::ALLOW_INTERACTIVE_AUTHORIZATION,
                30000,
                gio::Cancellable::NONE,
            )
            .map(|_| ())
            .map_err(|_| Error::Rejected)
    }
}
fn change(provider: &impl Provider, before: &State, mode: Mode) -> Result<State, Error> {
    let current = provider.read()?;
    if current != *before {
        return Err(Error::Changed);
    }
    if current.active == mode {
        return Ok(current);
    }
    if current.held {
        return Err(Error::Held);
    }
    if !current.choices.contains(&mode) {
        return Err(Error::Invalid);
    }
    provider.set(mode)?;
    // Never overwrite an intervening policy change on a mismatched readback.
    let after = provider.read().map_err(|_| Error::Readback)?;
    if after.active != mode {
        return Err(Error::Readback);
    }
    Ok(after)
}
/// Synchronous. Call on a worker thread.
pub fn status() -> Result<State, Error> {
    Service::connect()?.read()
}
/// Request one explicitly chosen profile and confirm the provider's reply.
pub fn apply(before: &State, mode: Mode) -> Result<State, Error> {
    change(&Service::connect()?, before, mode)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    struct Fake(RefCell<State>, bool);
    impl Provider for Fake {
        fn read(&self) -> Result<State, Error> {
            Ok(self.0.borrow().clone())
        }
        fn set(&self, mode: Mode) -> Result<(), Error> {
            if self.1 {
                self.0.borrow_mut().active = mode;
            }
            Ok(())
        }
    }
    #[test]
    fn change_restore_and_preconditions() -> Result<(), Error> {
        let mut original = State {
            active: Mode::Performance,
            choices: vec![Mode::Performance, Mode::Balanced],
            held: false,
            degraded: false,
        };
        let fake = Fake(RefCell::new(original.clone()), true);
        assert_eq!(change(&fake, &original, Mode::Saver), Err(Error::Invalid));
        let new = change(&fake, &original, Mode::Balanced)?;
        assert_eq!(
            change(&fake, &original, Mode::Performance),
            Err(Error::Changed)
        );
        assert_eq!(change(&fake, &new, original.active)?, original);
        let stale = Fake(RefCell::new(original.clone()), false);
        assert_eq!(
            change(&stale, &original, Mode::Balanced),
            Err(Error::Readback)
        );
        original.held = true;
        fake.0.replace(original.clone());
        assert_eq!(change(&fake, &original, Mode::Balanced), Err(Error::Held));
        Ok(())
    }
}
