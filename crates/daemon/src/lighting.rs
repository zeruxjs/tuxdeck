//! Compare and apply one bounded lighting request after interactive authorization.
use std::{
    fs,
    io::Write,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};
use tuxdeck_ipc::{Error, Result};
use tuxdeck_security::Grant;
const DEVICE: &str = "/sys/bus/wmi/devices/7A4DDFE7-5B5D-40B4-8595-4408E0CC7F56";
const DARK: &str = "00006400000000000000000000000000000000";
const RED: &str = "00006400ff0000ff0000ff0000ff0000ff0000";

pub fn change(
    bus: &gio::DBusConnection,
    sender: &str,
    sleep: &AtomicU64,
    effect: Option<tuxdeck_ipc::lighting::Effect>,
) -> Result<()> {
    let epoch = sleep.load(Ordering::Acquire);
    let device = Path::new(DEVICE);
    let endpoint = device.join("keyboard_lighting");
    let check = || {
        if epoch & 3 != 0
            || sleep.load(Ordering::Acquire) != epoch
            || ["ec_sys", "facer", "linuwu_sense", "acer_nitro_ec"]
                .iter()
                .any(|m| Path::new("/sys/module").join(m).exists())
            || Path::new("/run/nbfc_service.socket").exists()
        {
            return Err(Error::Conflict);
        }
        let driver = fs::canonicalize(device.join("driver")).map_err(|_| Error::Unsupported)?;
        if driver != Path::new("/sys/bus/wmi/drivers/tuxdeck_nitro")
            || !fs::symlink_metadata(&endpoint).is_ok_and(|m| m.is_file())
        {
            return Err(Error::Unsupported);
        }
        let raw = fs::read_to_string(&endpoint).map_err(|_| Error::Unsupported)?;
        let state = raw.trim();
        if state.len() != 38 || !state.bytes().all(|v| v.is_ascii_hexdigit()) {
            return Err(Error::Failed);
        }
        Ok(state.to_owned())
    };
    let before = check()?;
    let target = if let Some(effect) = effect {
        let encoded = effect.encoded();
        let requested = format!("{encoded}{}", &before[14..]);
        if before == requested {
            return Ok(());
        }
        Grant::keyboard_effect(bus, sender)?;
        requested
    } else {
        if before != DARK {
            return Err(Error::Conflict);
        }
        Grant::keyboard_recovery(bus, sender)?;
        RED.to_owned()
    };
    if check()? != before {
        return Err(Error::Conflict);
    }
    let mut file = fs::OpenOptions::new()
        .write(true)
        .open(&endpoint)
        .map_err(|_| Error::Denied)?;
    let request = format!("{before}{target}");
    if file.write(request.as_bytes()).map_err(|_| Error::Failed)? != request.len()
        || fs::read_to_string(&endpoint)
            .map_err(|_| Error::Failed)?
            .trim()
            != target
    {
        return Err(Error::Failed);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recovery_only_changes_the_five_color_triplets() {
        assert_eq!(DARK, format!("00006400{}", "000000".repeat(5)));
        assert_eq!(RED, format!("00006400{}", "ff0000".repeat(5)));
    }
}
