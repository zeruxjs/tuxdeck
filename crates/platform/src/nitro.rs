//! Fixed, documented sysfs attributes only. Never open an EC or evaluate WMI.
use super::{attribute, capability, read};
use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};
use tuxdeck_hardware::{Access, Capability, Feature, Snapshot, Verification, acer::Evidence};

type Probe = Result<String, ErrorKind>;
fn children(path: &Path) -> Result<Vec<PathBuf>, ErrorKind> {
    let mut paths = fs::read_dir(path)
        .map_err(|e| e.kind())?
        .take(257)
        .map(|v| v.map(|e| e.path()).map_err(|e| e.kind()))
        .collect::<Result<Vec<_>, _>>()?;
    if paths.len() > 256 {
        return Err(ErrorKind::InvalidData);
    }
    paths.sort();
    Ok(paths)
}
fn number(path: &Path) -> Result<u32, ErrorKind> {
    read(path)?.parse().map_err(|_| ErrorKind::InvalidData)
}
fn filename(p: &Path) -> &str {
    p.file_name().and_then(|s| s.to_str()).unwrap_or_default()
}

fn cooling(class: &Path) -> Probe {
    let mut states = Vec::new();
    for path in children(&class.join("thermal"))? {
        if !filename(&path).starts_with("cooling_device") {
            continue;
        }
        if read(&path.join("type"))? != "Fan" {
            continue;
        }
        let max = number(&path.join("max_state"))?;
        let cur = number(&path.join("cur_state"))?;
        if cur > max {
            return Err(ErrorKind::InvalidData);
        }
        states.push(format!("{} {cur}/{max}", filename(&path)));
        if states.len() == 16 {
            break;
        }
    }
    if states.is_empty() {
        return Err(ErrorKind::NotFound);
    }
    Ok(format!("{} · Logical states only", states.join(", ")))
}

// ACPI state tables describe reference speeds. Only _FST feedback is current.
fn acpi_fans(sys: &Path) -> Probe {
    let mut fans = Vec::new();
    let mut error = ErrorKind::NotFound;
    // ACPI enumerates hundreds of unrelated nodes on the reference host.
    // Bound the scan separately and avoid sorting or opening non-fan entries.
    for (index, entry) in fs::read_dir(sys.join("bus/acpi/devices"))
        .map_err(|e| e.kind())?
        .enumerate()
    {
        if index >= 4096 {
            return Err(ErrorKind::InvalidData);
        }
        let fan = entry.map_err(|e| e.kind())?.path();
        let id = filename(&fan);
        if !(id.starts_with("PNP0C0B:") || id.starts_with("INT3404:")) {
            continue;
        }
        match number(&fan.join("fan_speed_rpm")) {
            Ok(rpm) if rpm != u32::MAX => fans.push(format!("{id} · {rpm} RPM")),
            Ok(_) => error = ErrorKind::InvalidData,
            Err(ErrorKind::NotFound) => continue,
            Err(kind) => error = kind,
        }
    }
    if fans.is_empty() {
        Err(error)
    } else {
        Ok(fans.join(", "))
    }
}

fn pwm(class: &Path) -> Probe {
    for chip in children(&class.join("hwmon"))? {
        for file in children(&chip)? {
            if filename(&file)
                .strip_prefix("pwm")
                .and_then(|s| s.strip_suffix("_enable"))
                .is_some_and(|s| s.parse::<u16>().is_ok_and(|n| n > 0))
            {
                let mode = number(&file)?;
                return Ok(format!(
                    "{} · {} = {mode} · Driver-specific",
                    filename(&chip),
                    filename(&file)
                ));
            }
        }
    }
    Err(ErrorKind::NotFound)
}

fn peripheral(wmi: &Path, key: &str) -> Probe {
    let guid = match key {
        "charge_limit" => "79772EC5-04B1-4BFD-843C-61E7F77B6CC9",
        "keyboard_timeout" | "usb_cutoff" => "61EF69EA-865C-4BC3-A502-A0DEBA0CB531",
        _ => return Err(ErrorKind::InvalidInput),
    };
    let path = wmi.join(guid);
    let driver = fs::read_link(path.join("driver")).map_err(|e| e.kind())?;
    if filename(&driver) != "tuxdeck_nitro" {
        return Err(ErrorKind::NotFound);
    }
    let n = number(&path.join(key))?;
    let value = match (key, n) {
        (_, 0) => "Off".to_owned(),
        ("charge_limit", 1) => "On".to_owned(),
        ("keyboard_timeout", 30) => "30 seconds".to_owned(),
        ("usb_cutoff", 10 | 20 | 30) => format!("{n}%"),
        _ => return Err(ErrorKind::InvalidData),
    };
    Ok(format!("{value} · Firmware report, unverified"))
}

fn wmi_status(class: &Path, attribute: &str) -> Probe {
    for chip in children(&class.join("hwmon"))? {
        if read(&chip.join("name")).as_deref() != Ok("tuxdeck_nitro") {
            continue;
        }
        if matches!(attribute, "pwm1" | "pwm2") {
            use super::fans::{Mode, read_mode};
            return match read_mode(&chip, if attribute == "pwm1" { 1 } else { 2 }) {
                (Some(Mode::Firmware), _) => Ok("Firmware automatic · No manual target".into()),
                (Some(Mode::Maximum), _) => Ok("Firmware maximum · No manual target".into()),
                (Some(Mode::Manual), Some(percent)) => {
                    Ok(format!("{percent}% · Manual target, not RPM"))
                }
                _ => Err(ErrorKind::InvalidData),
            };
        }
        let n = number(&chip.join(attribute))?;
        if matches!(attribute, "temp1_input" | "temp2_input") {
            if !(1000..=125000).contains(&n) {
                return Err(ErrorKind::InvalidData);
            }
            return Ok(format!("{} °C · WMI", n / 1000));
        }
        if matches!(attribute, "pwm1_enable" | "pwm2_enable") {
            return match n {
                0 => Ok("Full speed".into()),
                1 => Ok("Manual".into()),
                2 => Ok("Automatic".into()),
                _ => Err(ErrorKind::InvalidData),
            };
        }
        if attribute == "keyboard_level" {
            if n > 100 {
                return Err(ErrorKind::InvalidData);
            }
            return Ok(format!("{n} · Firmware setting, read-only"));
        }
        if n >= u32::from(u16::MAX) {
            return Err(ErrorKind::InvalidData);
        }
        if n == 0 {
            return Ok("0 RPM reported · Rotation unconfirmed".into());
        }
        return Ok(format!("{n} RPM · WMI"));
    }
    Err(ErrorKind::NotFound)
}

fn keyboard(class: &Path, color: bool) -> Probe {
    for led in children(&class.join("leds"))? {
        let name = filename(&led);
        if name.split(':').next_back() != Some("kbd_backlight") {
            continue;
        }
        if color {
            match read(&led.join("multi_index")) {
                Ok(channels) => return Ok(format!("{name} · {channels}")),
                Err(ErrorKind::NotFound) => continue,
                Err(e) => return Err(e),
            }
        }
        let max = number(&led.join("max_brightness"))?;
        let value = number(&led.join("brightness"))?;
        if max == 0 || value > max {
            return Err(ErrorKind::InvalidData);
        }
        return Ok(format!("{name} · {value}/{max}"));
    }
    Err(ErrorKind::NotFound)
}
// A charge type describes the driver's policy, never a numeric threshold.
fn charge_type(class: &Path) -> Probe {
    let mut batteries = children(&class.join("power_supply"))?
        .into_iter()
        .filter(|path| read(&path.join("type")).as_deref() == Ok("Battery"));
    let battery = batteries.next().ok_or(ErrorKind::NotFound)?;
    if batteries.next().is_some() {
        return Err(ErrorKind::InvalidData);
    }
    let policy = read(&battery.join("charge_type"))?;
    Ok(format!("{} · {policy}", filename(&battery)))
}

fn platform_profile(sys: &Path) -> Probe {
    match read(&sys.join("firmware/acpi/platform_profile")) {
        Err(ErrorKind::NotFound) => {}
        result => return result,
    }
    for path in children(&sys.join("class/platform-profile"))? {
        match read(&path.join("profile")) {
            Err(ErrorKind::NotFound) => continue,
            result => return result,
        }
    }
    Err(ErrorKind::NotFound)
}
fn cpu(sys: &Path) -> Probe {
    let policy = sys.join("devices/system/cpu/cpu0/cpufreq");
    Ok(format!(
        "CPU 0 · {} · {}",
        read(&policy.join("scaling_driver"))?,
        read(&policy.join("scaling_governor"))?
    ))
}

pub(super) fn identify(sys: &Path, s: &mut Snapshot, ec_write_support: Option<bool>) {
    let class = sys.join("class");
    let dmi = class.join("dmi/id");
    let params = sys.join("module/acer_wmi/parameters");
    let wmi = sys.join("bus/wmi/devices");
    let driver = sys.join("devices/platform/acer-wmi/driver");
    let bound = driver
        .canonicalize()
        .ok()
        .zip(
            sys.join("bus/platform/drivers/acer-wmi")
                .canonicalize()
                .ok(),
        )
        .is_some_and(|(a, b)| a == b);
    let standard_parameters = [
        ("force_series", "0"),
        ("force_caps", "-1"),
        ("predator_v4", "N"),
        ("ec_raw_mode", "N"),
    ]
    .iter()
    .all(|(key, value)| read(&params.join(key)).as_deref() == Ok(*value));
    s.nitro = Some(Evidence {
        board_version: read(&dmi.join("board_version")).ok(),
        bios_date: read(&dmi.join("bios_date")).ok(),
        ec_version: read(&dmi.join("ec_firmware_release")).ok(),
        event_guid: wmi.join("676AA15E-6A47-4D9F-A2CC-1E6D18D14026").is_dir(),
        gaming_guid: wmi.join("7A4DDFE7-5B5D-40B4-8595-4408E0CC7F56").is_dir(),
        bound,
        standard_parameters,
        ec_write_support,
    });
}

pub(super) fn probe(sys: &Path, s: &mut Snapshot, ec_write_support: Option<bool>) {
    identify(sys, s, ec_write_support);
    let class = sys.join("class");
    let wmi = sys.join("bus/wmi/devices");
    if tuxdeck_hardware::acer::Profile::classify(s) == tuxdeck_hardware::acer::Profile::Observed {
        for (feature, key) in [
            (Feature::NitroCpuFan, "fan1_input"),
            (Feature::NitroGpuFan, "fan2_input"),
            (Feature::NitroCpuMode, "pwm1_enable"),
            (Feature::NitroGpuMode, "pwm2_enable"),
            (Feature::NitroCpuDuty, "pwm1"),
            (Feature::NitroGpuDuty, "pwm2"),
            (Feature::NitroCpuTemp, "temp1_input"),
            (Feature::NitroGpuTemp, "temp2_input"),
            (Feature::NitroCharge, "charge_limit"),
            (Feature::NitroTimeout, "keyboard_timeout"),
            (Feature::NitroUsb, "usb_cutoff"),
            (Feature::NitroKeyboard, "keyboard_level"),
        ] {
            let result = match feature {
                Feature::NitroCharge | Feature::NitroTimeout | Feature::NitroUsb => {
                    peripheral(&wmi, key)
                }
                _ => wmi_status(&class, key),
            };
            let mut item = capability(feature, result);
            match item.access {
                Access::Unavailable if !sys.join("module/tuxdeck_nitro").is_dir() => {
                    item.detail = "The optional tuxdeck_nitro sensor driver is not loaded".into();
                }
                Access::Unavailable => {
                    item.detail = "The sensor driver did not expose this channel".into()
                }
                Access::Error(_) if feature == Feature::NitroTimeout => {
                    item.detail = "The firmware did not return a recognized keyboard timeout. No change was made.".into();
                }
                _ => {}
            }
            s.capabilities.push(item);
        }
    }
    for (feature, result) in [
        (Feature::CoolingState, cooling(&class)),
        (Feature::AcpiFanSpeed, acpi_fans(sys)),
        (Feature::FanMode, pwm(&class)),
        (Feature::ChargeType, charge_type(&class)),
        (
            Feature::ChargeStart,
            attribute(
                &class,
                "power_supply",
                "charge_control_start_threshold",
                true,
            ),
        ),
        (
            Feature::ChargeEnd,
            attribute(&class, "power_supply", "charge_control_end_threshold", true),
        ),
        (Feature::KeyboardLight, keyboard(&class, false)),
        (Feature::KeyboardColor, keyboard(&class, true)),
        (Feature::PlatformProfile, platform_profile(sys)),
        (Feature::CpuPolicy, cpu(sys)),
    ] {
        s.capabilities.push(capability(feature, result));
    }
    if s.capabilities
        .iter()
        .any(|cap| cap.feature == Feature::NitroUsb && cap.access == Access::ReadOnly)
    {
        return;
    }
    // USB enumeration and runtime power policies cannot establish S5 charging.
    s.capabilities.push(Capability {
        feature: Feature::UsbCharging,
        access: Access::Unavailable,
        verification: Verification::Unverified,
        detail: "Power-off charging behavior has not been physically verified".into(),
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discover;
    use std::{
        io,
        os::unix::fs::{DirBuilderExt, symlink},
    };
    use tuxdeck_hardware::acer::Profile;

    struct Tree(PathBuf);
    impl Drop for Tree {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    impl Tree {
        fn new(kind: &str) -> io::Result<Self> {
            let root = std::env::temp_dir().join(format!("tuxdeck-{kind}-{}", std::process::id()));
            fs::DirBuilder::new().mode(0o700).create(&root)?;
            Ok(Self(root))
        }
        fn populate(&self, files: &[(&str, &str)]) -> io::Result<()> {
            for (path, value) in files {
                let path = self.0.join(path);
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::write(path, value)?;
            }
            Ok(())
        }
        fn snapshot(&self) -> Snapshot {
            discover(&self.0, &self.0.join("run"))
        }
    }
    fn access(data: &Snapshot, feature: Feature) -> Option<Access> {
        data.capabilities
            .iter()
            .find(|c| c.feature == feature)
            .map(|c| c.access)
    }
    const MODEL: &[(&str, &str)] = &[
        ("class/dmi/id/sys_vendor", "Acer"),
        ("class/dmi/id/product_name", "Nitro AN515-56"),
    ];

    #[test]
    fn profile_requires_bound_driver_and_exact_firmware() -> io::Result<()> {
        let t = Tree::new("profile")?;
        t.populate(MODEL)?;
        t.populate(&[
            ("class/dmi/id/board_name", "Scala_TLM"),
            ("class/dmi/id/board_version", "V1.10"),
            ("class/dmi/id/bios_version", "V1.10"),
            ("class/dmi/id/bios_date", "03/28/2024"),
            ("class/dmi/id/ec_firmware_release", "1.7"),
            ("bus/pci/devices/a/class", "0x030000"),
            ("bus/pci/devices/a/vendor", "0x8086"),
            ("bus/pci/devices/a/device", "0x9a49"),
            ("bus/pci/devices/b/class", "0x030000"),
            ("bus/pci/devices/b/vendor", "0x10de"),
            ("bus/pci/devices/b/device", "0x1f9d"),
            ("module/acer_wmi/parameters/force_series", "0"),
            ("module/acer_wmi/parameters/force_caps", "-1"),
            ("module/acer_wmi/parameters/predator_v4", "N"),
            ("module/acer_wmi/parameters/ec_raw_mode", "N"),
            ("module/ec_sys/parameters/write_support", "Y"),
        ])?;
        for dir in [
            "bus/platform/drivers/acer-wmi",
            "devices/platform/acer-wmi",
            "bus/wmi/devices/676AA15E-6A47-4D9F-A2CC-1E6D18D14026",
            "bus/wmi/devices/7A4DDFE7-5B5D-40B4-8595-4408E0CC7F56",
        ] {
            fs::create_dir_all(t.0.join(dir))?;
        }
        assert_eq!(Profile::classify(&t.snapshot()), Profile::DriverMismatch);
        symlink(
            t.0.join("bus/platform/drivers/acer-wmi"),
            t.0.join("devices/platform/acer-wmi/driver"),
        )?;
        let data = t.snapshot();
        assert_eq!(Profile::classify(&data), Profile::Observed);
        assert_eq!(access(&data, Feature::FanControl), Some(Access::Conflict));
        t.populate(&[
            ("module/ec_sys/parameters/write_support", "N"),
            ("module/acer_wmi/parameters/predator_v4", "Y"),
        ])?;
        assert_eq!(Profile::classify(&t.snapshot()), Profile::DriverMismatch);
        assert_eq!(
            access(&t.snapshot(), Feature::FanControl),
            Some(Access::Unavailable)
        );
        t.populate(&[("class/dmi/id/bios_version", "V1.11")])?;
        assert_eq!(Profile::classify(&t.snapshot()), Profile::DifferentFirmware);
        t.populate(&[("class/dmi/id/product_name", "Nitro AN515-58")])?;
        assert!(t.snapshot().nitro.is_none());
        assert!(access(&t.snapshot(), Feature::ChargeEnd).is_none());
        Ok(())
    }
    #[test]
    fn peripheral_requires_adapter_and_known_value() -> io::Result<()> {
        let t = Tree::new("nitro-charge")?;
        let dir = t.0.join("79772EC5-04B1-4BFD-843C-61E7F77B6CC9");
        fs::create_dir(&dir)?;
        fs::write(dir.join("charge_limit"), "1")?;
        assert!(peripheral(&t.0, "charge_limit").is_err());
        symlink("../../drivers/tuxdeck_nitro", dir.join("driver"))?;
        assert!(peripheral(&t.0, "charge_limit").is_ok());
        fs::write(dir.join("charge_limit"), "2")?;
        assert_eq!(
            peripheral(&t.0, "charge_limit"),
            Err(ErrorKind::InvalidData)
        );
        Ok(())
    }
    #[test]
    fn wmi_sensor_values_stay_separate() -> io::Result<()> {
        let t = Tree::new("wmi-status")?;
        t.populate(&[
            ("hwmon/hwmon0/name", "other"),
            ("hwmon/hwmon0/fan1_input", "1"),
            ("hwmon/hwmon1/name", "tuxdeck_nitro"),
            ("hwmon/hwmon1/fan1_input", "3175"),
            ("hwmon/hwmon1/fan2_input", "0"),
            ("hwmon/hwmon1/keyboard_level", "50"),
            ("hwmon/hwmon1/pwm1_enable", "2"),
            ("hwmon/hwmon1/pwm2_enable", "3"),
            ("hwmon/hwmon1/pwm1", "128"),
            ("hwmon/hwmon1/pwm2", "256"),
        ])?;
        assert_eq!(
            wmi_status(&t.0, "fan1_input").as_deref(),
            Ok("3175 RPM · WMI")
        );
        assert_eq!(wmi_status(&t.0, "pwm1_enable").as_deref(), Ok("Automatic"));
        assert_eq!(wmi_status(&t.0, "pwm2_enable"), Err(ErrorKind::InvalidData));
        assert_eq!(
            wmi_status(&t.0, "pwm1").as_deref(),
            Ok("Firmware automatic · No manual target")
        );
        assert_eq!(wmi_status(&t.0, "pwm2"), Err(ErrorKind::InvalidData));
        assert_eq!(
            wmi_status(&t.0, "fan2_input").as_deref(),
            Ok("0 RPM reported · Rotation unconfirmed")
        );
        t.populate(&[
            ("hwmon/hwmon1/fan2_input", "65535"),
            ("hwmon/hwmon1/keyboard_level", "101"),
        ])?;
        assert_eq!(wmi_status(&t.0, "fan2_input"), Err(ErrorKind::InvalidData));
        assert_eq!(
            wmi_status(&t.0, "keyboard_level"),
            Err(ErrorKind::InvalidData)
        );
        Ok(())
    }
    #[test]
    fn reference_speed_is_not_live_feedback() -> io::Result<()> {
        let t = Tree::new("acpi-fan")?;
        for i in 0..370 {
            fs::create_dir_all(t.0.join(format!("bus/acpi/devices/OTHER:{i}")))?;
        }
        t.populate(&[("bus/acpi/devices/PNP0C0B:00/state1", "25:0:3200:12500:1250")])?;
        assert_eq!(acpi_fans(&t.0), Err(ErrorKind::NotFound));
        t.populate(&[("bus/acpi/devices/PNP0C0B:00/fan_speed_rpm", "not-defined")])?;
        assert_eq!(acpi_fans(&t.0), Err(ErrorKind::InvalidData));
        t.populate(&[("bus/acpi/devices/PNP0C0B:00/fan_speed_rpm", "1250")])?;
        assert_eq!(acpi_fans(&t.0).as_deref(), Ok("PNP0C0B:00 · 1250 RPM"));
        Ok(())
    }
    #[test]
    fn capabilities_are_independent_and_never_imply_writes() -> io::Result<()> {
        let t = Tree::new("interfaces")?;
        t.populate(MODEL)?;
        t.populate(&[
            ("class/thermal/cooling_device0/type", "Fan"),
            ("class/thermal/cooling_device0/max_state", "1"),
            ("class/thermal/cooling_device0/cur_state", "0"),
            ("class/hwmon/hwmon0/pwm1_enable", "2"),
            ("class/power_supply/BAT0/type", "Battery"),
            ("class/power_supply/BAT0/charge_type", "Long Life"),
            ("class/power_supply/BAT0/charge_control_end_threshold", "80"),
            ("class/leds/input1::capslock/brightness", "1"),
            ("class/leds/acer::kbd_backlight/brightness", "1"),
            ("class/leds/acer::kbd_backlight/max_brightness", "3"),
            (
                "class/platform-profile/platform-profile-0/profile",
                "balanced",
            ),
            ("devices/system/cpu/cpu0/cpufreq/scaling_driver", "test"),
            ("devices/system/cpu/cpu0/cpufreq/scaling_governor", "test"),
        ])?;
        let data = t.snapshot();
        for feature in [
            Feature::CoolingState,
            Feature::FanMode,
            Feature::ChargeType,
            Feature::ChargeEnd,
            Feature::KeyboardLight,
            Feature::PlatformProfile,
            Feature::CpuPolicy,
        ] {
            assert_eq!(
                access(&data, feature),
                Some(Access::ReadOnly),
                "{feature:?}"
            );
        }
        for feature in [
            Feature::FanSpeed,
            Feature::FanControl,
            Feature::ChargeStart,
            Feature::KeyboardColor,
            Feature::UsbCharging,
        ] {
            assert_eq!(
                access(&data, feature),
                Some(Access::Unavailable),
                "{feature:?}"
            );
        }
        t.populate(&[
            (
                "class/leds/acer::kbd_backlight/multi_index",
                "red green blue",
            ),
            ("class/leds/acer::kbd_backlight/brightness", "4"),
            ("class/thermal/cooling_device0/cur_state", "2"),
            (
                "class/power_supply/BAT0/charge_control_end_threshold",
                "120",
            ),
            (
                "class/power_supply/BAT0/charge_control_start_threshold",
                "50",
            ),
            ("firmware/acpi/platform_profile", "quiet"),
            ("run/fancontrol.pid", "42"),
        ])?;
        let data = t.snapshot();
        assert_eq!(access(&data, Feature::FanControl), Some(Access::Conflict));
        assert_eq!(access(&data, Feature::ChargeStart), Some(Access::ReadOnly));
        assert_eq!(
            access(&data, Feature::KeyboardColor),
            Some(Access::ReadOnly)
        );
        assert!(
            data.capabilities
                .iter()
                .any(|c| c.feature == Feature::PlatformProfile && c.detail == "quiet")
        );
        for feature in [
            Feature::CoolingState,
            Feature::ChargeEnd,
            Feature::KeyboardLight,
        ] {
            assert_eq!(
                access(&data, feature),
                Some(Access::Error(ErrorKind::InvalidData))
            );
        }
        Ok(())
    }
}
