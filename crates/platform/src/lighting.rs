//! Nitro lighting readback. Stored intensity is independent of physical LED state.
use super::read;
use std::path::Path;

pub fn level() -> Option<u8> {
    let root =
        Path::new("/sys/bus/wmi/drivers/tuxdeck_nitro/7A4DDFE7-5B5D-40B4-8595-4408E0CC7F56/hwmon");
    let mut chips = std::fs::read_dir(root)
        .ok()?
        .take(64)
        .flatten()
        .map(|e| e.path())
        .filter(|p| read(&p.join("name")).as_deref() == Ok("tuxdeck_nitro"));
    let chip = chips.next()?;
    if chips.next().is_some() {
        return None;
    }
    read(&chip.join("keyboard_level"))
        .ok()?
        .parse::<u8>()
        .ok()
        .filter(|v| *v <= 100)
}

const CONTROLLER: &str = "/sys/bus/wmi/drivers/tuxdeck_nitro/7A4DDFE7-5B5D-40B4-8595-4408E0CC7F56";

pub fn recovery_available() -> bool {
    let root = Path::new(CONTROLLER);
    root.join("keyboard_effects")
        .try_exists()
        .is_ok_and(|exists| !exists)
        && read(&root.join("keyboard_lighting")).as_deref()
            == Ok("00006400000000000000000000000000000000")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    SingleRed,
    FourRgb,
}

/// Only an explicit LED color topology is decisive. A brightness-only LED,
/// a global firmware level, and the WMI zone registers are all ambiguous.
pub fn nitro_layout() -> Option<Option<Layout>> {
    let id = Path::new("/sys/class/dmi/id");
    if read(&id.join("sys_vendor")).as_deref() != Ok("Acer")
        || read(&id.join("product_name")).as_deref() != Ok("Nitro AN515-56")
    {
        return None;
    }
    if rgb_controller().is_some() {
        return Some(Some(Layout::FourRgb));
    }
    Some(topology(Path::new("/sys/class/leds")))
}

fn topology(root: &Path) -> Option<Layout> {
    let mut zones = Vec::new();
    for led in std::fs::read_dir(root).ok()?.take(256) {
        let path = led.ok()?.path();
        let name = path.file_name()?.to_str()?;
        let kind = name.rsplit(':').next()?;
        if kind != "kbd_backlight" && !kind.starts_with("kbd_backlight-") {
            continue;
        }
        let link = path.canonicalize().ok()?;
        if !link.starts_with("/sys/devices/platform")
            || link
                .components()
                .any(|c| c.as_os_str().as_encoded_bytes().starts_with(b"usb"))
        {
            continue;
        }
        let owner = link.parent()?.parent()?.to_path_buf();
        let channels = read(&path.join("multi_index")).ok();
        let red = name.split(':').nth_back(1) == Some("red");
        let rgb = channels.as_deref().is_some_and(|v| {
            let mut list = v.split_whitespace().collect::<Vec<_>>();
            list.sort_unstable();
            list == ["blue", "green", "red"]
        });
        zones.push((owner, red && channels.is_none(), rgb));
    }
    match zones.as_slice() {
        [(_, true, false)] => Some(Layout::SingleRed),
        [a, b, c, d] if [a, b, c, d].iter().all(|z| z.0 == a.0 && z.2) => Some(Layout::FourRgb),
        _ => None,
    }
}

/// The optional enrolled controller identifies support separately from a
/// stored level. A generic Acer model match never enables these operations.
pub fn rgb_controller() -> Option<String> {
    rgb_status().map(|(state, _)| state)
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RgbSupport {
    Original,
    Animations,
    BreathingSpeed,
    Color,
}
pub fn rgb_status() -> Option<(String, RgbSupport)> {
    use RgbSupport::*;
    let root = Path::new(CONTROLLER);
    let support = match read(&root.join("keyboard_effects")).ok()?.as_str() {
        "breathing wave" => Original,
        "breathing wave neon shifting zoom" => Animations,
        "breathing wave neon shifting zoom breathing-speed" => BreathingSpeed,
        _ => return None,
    };
    let state = read(&root.join("keyboard_lighting")).ok()?;
    if state.len() != 38 || !state.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let current = &state[..14];
    let valid = matches!(current, "01046401ff00ff" | "0305640132ff32")
        || (support == BreathingSpeed && matches!(current, "01026401ff00ff" | "01086401ff00ff"))
        || (support != Original
            && matches!(
                current,
                "0204640132ff32" | "04046401001eff" | "0504640100ff00"
            ));
    valid.then(|| (current.to_owned(), support))
}

/// Only accept recognized states from the regular Nitro driver.
pub fn keyboard_timeout() -> Option<u8> {
    let path = Path::new(
        "/sys/bus/wmi/drivers/tuxdeck_nitro/61EF69EA-865C-4BC3-A502-A0DEBA0CB531/keyboard_timeout",
    );
    match read(path).ok()?.as_str() {
        "0" => Some(0),
        "30" => Some(30),
        _ => None,
    }
}
