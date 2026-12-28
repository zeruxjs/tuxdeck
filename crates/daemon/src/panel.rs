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

pub(crate) struct Linux(pub gio::DBusConnection);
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
        Ok(Reading {
            name,
            path,
            max,
            current,
        })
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
        if epoch % 2 != 0 {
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
    pub fn change(
        &mut self,
        sleep: &AtomicU64,
        sender: &str,
        percent: Percent,
        generation: u64,
    ) -> Result<u32> {
        let before = self.refresh(sleep)?;
        if !self.enabled(&before) {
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
        let target = before.target(percent);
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
            return Ok(expected.percent());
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
