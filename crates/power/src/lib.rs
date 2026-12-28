//! Read-only Linux power supply snapshots. Never read serial numbers or uevents.
use std::{fs, path::Path};

#[derive(Debug, Default)]
pub struct Power {
    pub batteries: Vec<Battery>,
    pub mains: Option<bool>,
}
#[derive(Debug)]
pub struct Battery {
    pub name: String,
    pub status: String,
    pub charge: Option<f64>,
    pub health: Option<f64>,
    pub watts: Option<f64>,
}

fn field(dir: &Path, key: &str) -> Option<String> {
    let value = fs::read_to_string(dir.join(key)).ok()?;
    let text = value.trim();
    (!text.is_empty() && text.len() <= 64 && !text.chars().any(char::is_control))
        .then(|| text.to_owned())
}
fn battery(dir: &Path, name: String) -> Battery {
    let number = |key| field(dir, key)?.parse::<u64>().ok().map(|v| v as f64);
    let ratio = |full, design| {
        let design = number(design)?;
        (design > 0.).then_some(100. * number(full)? / design)
    };
    let magnitude = |key| {
        field(dir, key)?
            .parse::<i64>()
            .ok()
            .map(|v| v.unsigned_abs() as f64 / 1e6)
    };
    Battery {
        name,
        status: field(dir, "status").unwrap_or_else(|| "Unknown".into()),
        charge: number("capacity").filter(|n| *n <= 100.),
        health: ratio("energy_full", "energy_full_design")
            .or_else(|| ratio("charge_full", "charge_full_design")),
        watts: magnitude("power_now")
            .or_else(|| Some(magnitude("current_now")? * magnitude("voltage_now")?)),
    }
}
/// Enumerate present batteries and AC adapters each time to handle hotplug.
pub fn snapshot() -> std::io::Result<Power> {
    let mut result = Power::default();
    for item in fs::read_dir("/sys/class/power_supply")?.take(64).flatten() {
        let dir = item.path();
        match field(&dir, "type").as_deref() {
            Some("Battery")
                if field(&dir, "present").as_deref() != Some("0")
                    && field(&dir, "scope").as_deref() != Some("Device") =>
            {
                result.batteries.push(battery(
                    &dir,
                    item.file_name().to_string_lossy().into_owned(),
                ))
            }
            Some("Mains") => match field(&dir, "online").as_deref() {
                Some("1") => result.mains = Some(true),
                Some("0") if result.mains.is_none() => result.mains = Some(false),
                _ => {}
            },
            _ => {}
        }
    }
    result.batteries.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn units_and_fallback() -> std::io::Result<()> {
        let dir = std::env::temp_dir().join(format!("tuxdeck-power-{}", std::process::id()));
        fs::create_dir(&dir)?;
        for (key, value) in [
            ("energy_full_design", "0"),
            ("energy_full", "100"),
            ("charge_full", "300"),
            ("charge_full_design", "400"),
            ("voltage_now", "12000000"),
            ("current_now", "-1500000"),
            ("capacity", "101"),
        ] {
            fs::write(dir.join(key), value)?;
        }
        let b = battery(&dir, String::new());
        assert_eq!((b.health, b.watts, b.charge), (Some(75.), Some(18.), None));
        fs::write(dir.join("power_now"), "0")?;
        assert_eq!(battery(&dir, String::new()).watts, Some(0.));
        fs::remove_dir_all(dir)
    }
}
