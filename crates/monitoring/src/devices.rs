use super::{Frame, read};
use std::{fs, path::Path};

fn number(path: impl AsRef<Path>) -> Option<u64> {
    read(path)?.trim().parse().ok()
}
fn gpu(frame: &mut Frame, dir: &Path, name: &str) {
    let driver = fs::read_link(dir.join("driver"))
        .ok()
        .and_then(|p| Some(p.file_name()?.to_str()?.to_owned()))
        .unwrap_or_else(|| "unknown driver".into());
    let label = format!("{name} · {driver}");
    if read(dir.join("power/runtime_status")).is_some_and(|v| v.trim() == "suspended") {
        frame.push("Graphics", &label, "Suspended".into(), None, false);
        return;
    }
    let busy = number(dir.join("gpu_busy_percent")).filter(|n| *n <= 100);
    frame.metric(
        "Graphics",
        &format!("{label} · Activity"),
        busy.map(|v| v as f64),
        "%",
        String::new(),
    );
    let used = number(dir.join("mem_info_vram_used"));
    let total = number(dir.join("mem_info_vram_total"));
    frame.metric(
        "Graphics",
        &format!("{label} · VRAM"),
        used.map(|v| v as f64 / 1048576.),
        "MiB",
        total
            .map(|v| format!(" / {} MiB", v / 1048576))
            .unwrap_or_default(),
    );
}

fn fan_note(rpm: bool, value: Option<f64>) -> String {
    if rpm && value == Some(0.0) {
        " · Rotation unconfirmed".into()
    } else {
        String::new()
    }
}

fn sensors(frame: &mut Frame, dir: &Path) {
    let mut count = [0; 2];
    for dev in fs::read_dir(dir).into_iter().flatten().take(128).flatten() {
        let path = dev.path();
        let Some(chip) = read(path.join("name")) else {
            continue;
        };
        let mut files: Vec<_> = fs::read_dir(&path)
            .into_iter()
            .flatten()
            .take(512)
            .flatten()
            .map(|e| e.file_name())
            .collect();
        files.sort();
        for file in files {
            let Some(id) = file.to_str().and_then(|n| n.strip_suffix("_input")) else {
                continue;
            };
            for (i, (prefix, unit, scale)) in [("temp", "°C", 1000.), ("fan", "RPM", 1.)]
                .into_iter()
                .enumerate()
            {
                if count[i] >= 64
                    || !id
                        .strip_prefix(prefix)
                        .is_some_and(|s| s.parse::<u16>().is_ok())
                {
                    continue;
                }
                let label = read(path.join(format!("{id}_label"))).unwrap_or_default();
                let title = format!(
                    "{} · {} · {id} {}",
                    chip.trim(),
                    dev.file_name().to_string_lossy(),
                    label.trim()
                );
                let value = read(path.join(&file))
                    .and_then(|v| v.trim().parse::<i64>().ok())
                    .filter(|v| i == 0 || *v >= 0)
                    .map(|v| v as f64 / scale);
                frame.metric(
                    "Sensors",
                    title.trim(),
                    value,
                    unit,
                    fan_note(prefix == "fan", value),
                );
                count[i] += 1;
            }
        }
    }
    for (n, title) in count.into_iter().zip(["Temperature", "Fan speed"]) {
        if n == 0 {
            frame.note(title, "No hwmon inputs found");
        }
    }
}

pub(super) fn collect(frame: &mut Frame) {
    let mut cards = 0;
    for card in fs::read_dir("/sys/class/drm")
        .into_iter()
        .flatten()
        .take(128)
        .flatten()
    {
        let name = card.file_name();
        let Some(name) = name.to_str() else { continue };
        if name
            .strip_prefix("card")
            .is_some_and(|n| n.parse::<u32>().is_ok())
        {
            gpu(frame, &card.path().join("device"), name);
            cards += 1;
        }
    }
    if cards == 0 {
        frame.note("Graphics", "No DRM cards visible");
    }
    sensors(frame, Path::new("/sys/class/hwmon"));
    let Ok(power) = tuxdeck_power::snapshot() else {
        frame.note("Power", "Power supplies unavailable");
        return;
    };
    frame.note(
        "AC adapter",
        match power.mains {
            Some(true) => "Online",
            Some(false) => "Offline",
            None => "Unknown",
        },
    );
    if power.batteries.is_empty() {
        frame.note("Battery", "No system battery detected");
    }
    for b in power.batteries {
        frame.on_battery |= b.status == "Discharging";
        frame.metric(
            "Power",
            &format!("{} · Charge", b.name),
            b.charge,
            "%",
            format!(" · {}", b.status),
        );
        frame.metric(
            "Power",
            &format!("{} · Health", b.name),
            b.health,
            "%",
            String::new(),
        );
        frame.metric(
            "Power",
            &format!("{} · Battery power", b.name),
            b.watts,
            "W",
            String::new(),
        );
    }
}

/// Read only cooling channels. Avoid a process or device inventory on the Nitro page.
pub fn cooling_frame() -> Frame {
    let mut frame = Frame::default();
    let paths = fs::read_dir("/sys/class/hwmon")
        .into_iter()
        .flatten()
        .take(128)
        .flatten();
    for dev in paths {
        let path = dev.path();
        let Some(name) = read(path.join("name")) else {
            continue;
        };
        let channels: &[(&str, &str)] = match name.trim() {
            "tuxdeck_nitro" => &[
                ("fan1", "CPU fan"),
                ("fan2", "GPU fan"),
                ("temp1", "CPU firmware"),
                ("temp2", "GPU firmware"),
            ],
            "coretemp" => &[("temp1", "CPU package")],
            _ => continue,
        };
        for &(id, title) in channels {
            let rpm = id.starts_with("fan");
            let value = number(path.join(format!("{id}_input")))
                .filter(|&n| {
                    if rpm {
                        n < 65535
                    } else {
                        (1000..=125000).contains(&n)
                    }
                })
                .map(|n| n as f64 / if rpm { 1. } else { 1000. });
            frame.metric(
                "Sensors",
                title,
                value,
                if rpm { "RPM" } else { "°C" },
                fan_note(rpm, value),
            );
        }
    }
    frame
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gpu_and_sensor_hotplug() -> std::io::Result<()> {
        let dir = std::env::temp_dir().join(format!("tuxdeck-devices-{}", std::process::id()));
        fs::create_dir(&dir)?;
        for (key, v) in [
            ("gpu_busy_percent", "42"),
            ("mem_info_vram_used", "2097152"),
            ("mem_info_vram_total", "4194304"),
        ] {
            fs::write(dir.join(key), v)?;
        }
        let mut frame = Frame::default();
        gpu(&mut frame, &dir, "card0");
        assert_eq!(frame.rows[0].value, Some(42.));
        assert_eq!(frame.rows[1].value, Some(2.));
        let hw = dir.join("hwmon0");
        fs::create_dir(&hw)?;
        for (key, v) in [
            ("name", "fixture"),
            ("temp1_input", "45200"),
            ("fan1_input", "1200"),
            ("fan2_input", "0"),
        ] {
            fs::write(hw.join(key), v)?;
        }
        sensors(&mut frame, &dir);
        assert!(frame.rows.iter().any(|r| r.value == Some(45.2)));
        assert!(frame.rows.iter().any(|r| r.value == Some(1200.)));
        assert!(
            frame
                .rows
                .iter()
                .any(|r| r.value == Some(0.) && r.text.contains("Rotation unconfirmed"))
        );
        fs::remove_dir_all(hw)?;
        let mut empty = Frame::default();
        sensors(&mut empty, &dir);
        assert!(empty.rows.iter().all(|r| r.value.is_none()));
        fs::remove_dir_all(dir)
    }
}
