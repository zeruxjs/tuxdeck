//! No sysfs writes. Only a single, explicitly enrolled raw panel is eligible.
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};
use tuxdeck_ipc::{Error, Percent, Result};
use tuxdeck_security::{Grant, Restore};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Reading {
    pub name: String,
    pub path: PathBuf,
    pub max: u32,
    pub current: u32,
}
impl Reading {
    fn percent(&self) -> u32 {
        ((u64::from(self.current) * 100 + u64::from(self.max) / 2) / u64::from(self.max)) as u32
    }
    fn target(&self, percent: Percent) -> u32 {
        // Raw values from hotkeys need not fall on whole percent steps.
        // A request for the displayed value must not quantize them.
        if self.percent() == percent.get() {
            return self.current;
        }
        (u64::from(self.max) * u64::from(percent.get())).div_ceil(100) as u32
    }
}

pub(crate) trait Backend {
    type Permit;
    type Recovery;
    fn read(&self) -> Result<Reading>;
    fn authorize(&self, sender: &str) -> Result<Self::Permit>;
    fn apply(
        &self,
        permit: Self::Permit,
        before: &Reading,
        target: u32,
        validate: impl FnOnce() -> Result<()>,
    ) -> Result<Self::Recovery>;
    fn restore(&self, receipt: Self::Recovery) -> Result<()>;
}

pub(crate) struct Linux(pub gio::DBusConnection, pub Option<String>);

/// The only local enrollment accepted by this build. Generic reads remain available.
fn enrolled_panel(panel: &Reading, release: &str) -> bool {
    let Ok(kernel) = fs::read_to_string("/proc/sys/kernel/osrelease") else {
        return false;
    };
    let dmi = std::path::Path::new("/sys/class/dmi/id");
    let fields = [
        ("sys_vendor", "Acer"),
        ("product_name", "Nitro AN515-56"),
        ("board_name", "Scala_TLM"),
        ("board_version", "V1.10"),
        ("bios_version", "V1.10"),
        ("bios_date", "03/28/2024"),
        ("ec_firmware_release", "1.7"),
    ];
    let Some(pci) = panel.path.ancestors().nth(4) else {
        return false;
    };
    let Some(connector) = panel.path.parent() else {
        return false;
    };
    kernel.trim() == release
        && panel.name == "intel_backlight"
        && panel.max == 19200
        && fields
            .iter()
            .all(|(key, value)| fs::read_to_string(dmi.join(key)).is_ok_and(|s| s.trim() == *value))
        && pci == std::path::Path::new("/sys/devices/pci0000:00/0000:00:02.0")
        && fs::read_to_string(pci.join("vendor")).is_ok_and(|s| s.trim() == "0x8086")
        && fs::read_to_string(pci.join("device")).is_ok_and(|s| s.trim() == "0x9a49")
        && fs::canonicalize(pci.join("driver"))
            .is_ok_and(|p| p == std::path::Path::new("/sys/bus/pci/drivers/i915"))
        && connector
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.ends_with("-eDP-1"))
        && fs::read_to_string(connector.join("status")).is_ok_and(|s| s.trim() == "connected")
}
impl Backend for Linux {
    type Permit = Grant;
    type Recovery = Restore;
    fn read(&self) -> Result<Reading> {
        let mut entries = fs::read_dir("/sys/class/backlight").map_err(|_| Error::Unsupported)?;
        let entry = entries
            .next()
            .ok_or(Error::Unsupported)?
            .map_err(|_| Error::Failed)?;
        if entries.next().is_some() {
            return Err(Error::Conflict);
        }
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| Error::Unsupported)?;
        if name.len() > 64
            || !name
                .bytes()
                .all(|v| v.is_ascii_alphanumeric() || b"_-".contains(&v))
        {
            return Err(Error::Unsupported);
        }
        let path = entry
            .path()
            .canonicalize()
            .map_err(|_| Error::Unsupported)?;
        if !path.starts_with("/sys/devices")
            || path.file_name() != Some(entry.file_name().as_os_str())
        {
            return Err(Error::Unsupported);
        }
        let field = |key: &str| fs::read_to_string(path.join(key)).map_err(|_| Error::Unsupported);
        if field("type")?.trim() != "raw" {
            return Err(Error::Unsupported);
        }
        let number = |key| field(key)?.trim().parse::<u32>().map_err(|_| Error::Failed);
        let max = number("max_brightness")?;
        let current = number("brightness")?;
        if max < 100 || current > max || number("actual_brightness")? != current {
            return Err(Error::Conflict);
        }
        let panel = Reading {
            name,
            path,
            max,
            current,
        };
        if self
            .1
            .as_ref()
            .is_some_and(|release| !enrolled_panel(&panel, release))
        {
            return Err(Error::Unsupported);
        }
        Ok(panel)
    }
    fn authorize(&self, sender: &str) -> Result<Grant> {
        Grant::authorize(&self.0, sender)
    }
    fn apply(
        &self,
        permit: Grant,
        before: &Reading,
        target: u32,
        validate: impl FnOnce() -> Result<()>,
    ) -> Result<Restore> {
        permit.apply(&before.name, target, before.current, validate)
    }
    fn restore(&self, receipt: Restore) -> Result<()> {
        receipt.rollback()
    }
}

pub(crate) struct State<B> {
    backend: B,
    enrolled: Option<String>,
    probe: Option<String>,
    observed: Option<Reading>,
    epoch: u64,
    generation: u64,
    last: Option<Instant>,
}
impl<B: Backend> State<B> {
    pub fn new(backend: B, enrolled: Option<String>, seed: u64) -> Self {
        Self {
            backend,
            enrolled,
            probe: None,
            observed: None,
            epoch: 0,
            generation: seed,
            last: None,
        }
    }
    fn enabled(&self, panel: &Reading) -> bool {
        self.enrolled.as_ref() == Some(&panel.name)
    }
    fn invalidate(&mut self) {
        self.observed = None;
        self.generation = self.generation.wrapping_add(1);
    }
    fn refresh(&mut self, sleep: &AtomicU64) -> Result<Reading> {
        let epoch = sleep.load(Ordering::Acquire);
        if epoch & 3 != 0 {
            return Err(Error::Conflict);
        }
        let panel = self.backend.read().inspect_err(|_| self.invalidate())?;
        if self.epoch != epoch || self.observed.as_ref() != Some(&panel) {
            self.invalidate();
            self.observed = Some(panel.clone());
            self.epoch = epoch;
        }
        Ok(panel)
    }
    pub fn status(&mut self, sleep: &AtomicU64) -> Result<(u32, u64, bool)> {
        let panel = self.refresh(sleep)?;
        Ok((panel.percent(), self.generation, self.enabled(&panel)))
    }
    pub fn with_probe(mut self, probe: Option<String>) -> Self {
        self.probe = probe;
        self
    }

    /// One bounded increase and exact rollback. No caller-provided target.
    pub fn test_panel(&mut self, sleep: &AtomicU64, sender: &str, generation: u64) -> Result<u32> {
        self.transaction(sleep, sender, None, generation)
    }

    pub fn change(
        &mut self,
        sleep: &AtomicU64,
        sender: &str,
        percent: Percent,
        generation: u64,
    ) -> Result<u32> {
        self.transaction(sleep, sender, Some(percent), generation)
    }

    fn transaction(
        &mut self,
        sleep: &AtomicU64,
        sender: &str,
        percent: Option<Percent>,
        generation: u64,
    ) -> Result<u32> {
        let before = self.refresh(sleep)?;
        let testing = percent.is_none();
        let target = if let Some(value) = percent {
            before.target(value)
        } else {
            if self.probe.as_ref() != Some(&before.name) || !(5..=96).contains(&before.percent()) {
                return Err(Error::Unsupported);
            }
            before
                .current
                .saturating_add(before.max / 100 * 3)
                .min(before.max)
        };
        if !testing && !self.enabled(&before) {
            return Err(Error::Unsupported);
        }
        if generation != self.generation {
            return Err(Error::Conflict);
        }
        if self
            .last
            .is_some_and(|t| t.elapsed() < Duration::from_secs(1))
        {
            return Err(Error::Busy);
        }
        self.last = Some(Instant::now());
        let permit = self.backend.authorize(sender)?;
        if self.refresh(sleep)? != before || generation != self.generation {
            return Err(Error::Conflict);
        }
        if target == before.current {
            return Ok(before.percent());
        }
        self.invalidate();
        let receipt = self.backend.apply(permit, &before, target, || {
            // A bus round trip can span a hotkey change or suspend.
            if self.backend.read()? != before || sleep.load(Ordering::Acquire) != self.epoch {
                return Err(Error::Conflict);
            }
            Ok(())
        })?;
        // Never compensate across suspend, hotplug or an unrelated external change.
        if self.epoch != sleep.load(Ordering::Acquire) {
            return Err(Error::RecoveryFailed);
        }
        let mut expected = before.clone();
        expected.current = target;
        let actual = self.backend.read();
        if actual.as_ref() == Ok(&expected) {
            if !testing {
                return Ok(expected.percent());
            }
            std::thread::sleep(Duration::from_millis(1200));
            if self.backend.read().as_ref() != Ok(&expected)
                || self.epoch != sleep.load(Ordering::Acquire)
            {
                return Err(Error::RecoveryFailed);
            }
            self.backend
                .restore(receipt)
                .map_err(|_| Error::RecoveryFailed)?;
            if self.backend.read().as_ref() != Ok(&before) {
                return Err(Error::RecoveryFailed);
            }
            return Ok(before.percent());
        }
        if actual.as_ref() == Ok(&before) {
            return Err(Error::Failed);
        }
        // A transient read error may clear. Only undo our own exact target.
        if actual.is_err()
            && self.backend.read().as_ref() == Ok(&expected)
            && self.epoch == sleep.load(Ordering::Acquire)
        {
            self.backend
                .restore(receipt)
                .map_err(|_| Error::RecoveryFailed)?;
            if self.backend.read().as_ref() == Ok(&before) {
                return Err(Error::Failed);
            }
        }
        Err(Error::RecoveryFailed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applying_displayed_percent_preserves_raw_value() -> Result<()> {
        let mut panel = Reading {
            name: "intel_backlight".into(),
            path: PathBuf::new(),
            max: 19200,
            current: 5894,
        };
        assert_eq!(panel.percent(), 31);
        assert_eq!(panel.target(Percent::new(31)?), 5894);
        assert_eq!(panel.target(Percent::new(32)?), 6144);
        for raw in 0..=panel.max {
            panel.current = raw;
            if let Ok(p) = Percent::new(panel.percent()) {
                assert_eq!(panel.target(p), raw);
            }
        }
        Ok(())
    }
}
