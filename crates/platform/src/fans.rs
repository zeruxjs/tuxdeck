//! Paired fan telemetry. A monitoring profile never grants write access.
use super::read;
use std::{fs, path::Path};
use tuxdeck_hardware::acer::Profile;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Firmware,
    Manual,
    Maximum,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Reading {
    pub rpm: Option<u16>,
    pub mode: Option<Mode>,
    pub temperature: Option<u32>,
    /// Controller setting, never a percentage derived from the tachometer.
    pub manual_target: Option<u8>,
}

#[derive(Clone, Copy)]
pub struct Monitor {
    conflict: bool,
    gpu: &'static str,
}

impl Monitor {
    pub fn discover() -> Option<Self> {
        let sys = Path::new("/sys");
        let mut snapshot = super::identity(sys);
        tuxdeck_hardware::acer::nitro(&snapshot)?;
        let (ec, markers) = super::fan_conflicts(sys, Path::new("/run"));
        super::nitro::identify(sys, &mut snapshot, ec);
        (Profile::classify(&snapshot) == Profile::Observed).then_some(Self {
            conflict: !markers.is_empty(),
            gpu: if snapshot.identity.graphics.contains(&(0x10de, 0x1f9d)) {
                "NVIDIA GeForce GTX 1650"
            } else {
                "GPU"
            },
        })
    }
    pub fn gpu_name(self) -> &'static str {
        self.gpu
    }
    pub fn conflict(self) -> bool {
        self.conflict
    }
    /// Rediscover the hwmon index after module removal or resume.
    pub fn sample(self) -> Option<[Reading; 2]> {
        sample(Path::new("/sys/class/hwmon"))
    }
}

/// Firmware can retain an old manual duty while automatic cooling is active.
/// Only read a target in manual mode and reject a transition during sampling.
pub(super) fn read_mode(chip: &Path, channel: u8) -> (Option<Mode>, Option<u8>) {
    let mode = || match read(&chip.join(format!("pwm{channel}_enable"))).as_deref() {
        Ok("2") => Some(Mode::Firmware),
        Ok("1") => Some(Mode::Manual),
        Ok("0") => Some(Mode::Maximum),
        _ => None,
    };
    let before = mode();
    if before != Some(Mode::Manual) {
        return (before, None);
    }
    let target = read(&chip.join(format!("pwm{channel}")))
        .ok()
        .and_then(|s| s.parse::<u8>().ok())
        .map(|raw| ((u16::from(raw) * 100 + 127) / 255) as u8);
    if mode() != before {
        return (None, None);
    }
    (before, target)
}

fn sample(root: &Path) -> Option<[Reading; 2]> {
    let mut chips = fs::read_dir(root)
        .ok()?
        .take(256)
        .flatten()
        .map(|entry| entry.path())
        .filter(|p| read(&p.join("name")).as_deref() == Ok("tuxdeck_nitro"));
    let chip = chips.next()?;
    if chips.next().is_some() {
        return None;
    }
    let channel = |n: u8, expected: &str| {
        if read(&chip.join(format!("fan{n}_label"))).as_deref() != Ok(expected) {
            return Reading::default();
        }
        let number = |name: String| read(&chip.join(name)).ok()?.parse::<u32>().ok();
        let (mode, manual_target) = read_mode(&chip, n);
        Reading {
            rpm: number(format!("fan{n}_input"))
                .and_then(|v| u16::try_from(v).ok())
                .filter(|v| *v != u16::MAX),
            mode,
            manual_target,
            temperature: number(format!("temp{n}_input"))
                .filter(|v| (1000..=125000).contains(v))
                .map(|v| v / 1000),
        }
    };
    Some([channel(1, "CPU"), channel(2, "GPU")])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserve_zero_and_reject_bad_channels() -> std::io::Result<()> {
        let root = std::env::temp_dir().join(format!("td-fan-{}", std::process::id()));
        fs::create_dir(&root)?;
        let chip = root.join("hwmon7");
        fs::create_dir(&chip)?;
        for (file, value) in [
            ("name", "tuxdeck_nitro"),
            ("fan1_label", "CPU"),
            ("fan2_label", "GPU"),
            ("fan1_input", "65535"),
            ("fan2_input", "0"),
            ("pwm1_enable", "2"),
            ("pwm2_enable", "9"),
        ] {
            fs::write(chip.join(file), value)?;
        }
        assert_eq!(
            sample(&root),
            Some([
                Reading {
                    mode: Some(Mode::Firmware),
                    ..Default::default()
                },
                Reading {
                    rpm: Some(0),
                    ..Default::default()
                }
            ])
        );
        fs::write(chip.join("pwm1"), "128")?;
        assert_eq!(read_mode(&chip, 1), (Some(Mode::Firmware), None));
        fs::write(chip.join("pwm1_enable"), "1")?;
        assert_eq!(read_mode(&chip, 1), (Some(Mode::Manual), Some(50)));
        fs::write(chip.join("pwm1"), "256")?;
        assert_eq!(read_mode(&chip, 1), (Some(Mode::Manual), None));
        fs::write(chip.join("pwm1_enable"), "0")?;
        assert_eq!(read_mode(&chip, 1), (Some(Mode::Maximum), None));
        fs::write(chip.join("fan2_input"), "2310")?;
        assert_eq!(sample(&root).and_then(|v| v[1].rpm), Some(2310));
        fs::remove_file(chip.join("fan2_input"))?;
        assert_eq!(sample(&root).and_then(|v| v[1].rpm), None);
        fs::write(chip.join("fan2_input"), "2310")?;
        fs::write(chip.join("fan2_label"), "CPU")?;
        assert_eq!(sample(&root).map(|v| v[1]), Some(Reading::default()));
        fs::remove_dir_all(root)
    }
}
