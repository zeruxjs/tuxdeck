//! Fixed Linux discovery paths. Never accept caller-selected paths in IPC.
use std::{
    fs::{self, File},
    io::{ErrorKind, Read},
    path::Path,
};
use tuxdeck_hardware::{Access, Capability, Feature, Identity, Provider, Snapshot, Verification};

pub struct Linux;
impl Provider for Linux {
    fn probe(&self) -> Snapshot {
        discover(Path::new("/sys"), Path::new("/run"))
    }
}

fn read(path: &Path) -> Result<String, ErrorKind> {
    let mut value = String::new();
    File::open(path)
        .and_then(|file| file.take(257).read_to_string(&mut value))
        .map_err(|e| e.kind())?;
    let text = value.trim();
    if value.len() > 256 || text.is_empty() || text.chars().any(char::is_control) {
        return Err(ErrorKind::InvalidData);
    }
    Ok(text.into())
}

fn attribute(root: &Path, class: &str, file: &str, percent: bool) -> Result<String, ErrorKind> {
    let mut failure = ErrorKind::NotFound;
    for entry in fs::read_dir(root.join(class))
        .map_err(|e| e.kind())?
        .take(128)
    {
        let path = entry.map_err(|e| e.kind())?.path();
        if class == "power_supply" {
            match read(&path.join("type")) {
                Ok(value) if value == "Battery" => {}
                Ok(_) => continue,
                Err(kind) => {
                    failure = kind;
                    continue;
                }
            }
        }
        match read(&path.join(file)) {
            Ok(s) => {
                let n = s.parse::<u32>().map_err(|_| ErrorKind::InvalidData)?;
                if percent && n > 100 {
                    return Err(ErrorKind::InvalidData);
                }
                return Ok(if percent {
                    format!("{n}%")
                } else {
                    format!("{n} driver units")
                });
            }
            Err(kind) if kind != ErrorKind::NotFound => failure = kind,
            _ => {}
        }
    }
    Err(failure)
}

fn sensor(root: &Path, prefix: &str) -> Result<String, ErrorKind> {
    let mut failure = ErrorKind::NotFound;
    for device in fs::read_dir(root.join("hwmon"))
        .map_err(|e| e.kind())?
        .take(128)
    {
        let path = device.map_err(|e| e.kind())?.path();
        for item in fs::read_dir(&path).map_err(|e| e.kind())?.take(512) {
            let item = item.map_err(|e| e.kind())?;
            let name = item.file_name();
            let name = name.to_string_lossy();
            if !name
                .strip_prefix(prefix)
                .and_then(|s| s.strip_suffix("_input"))
                .is_some_and(|index| index.parse::<u16>().is_ok())
            {
                continue;
            }
            match read(&item.path())
                .and_then(|s| s.parse::<i64>().map_err(|_| ErrorKind::InvalidData))
            {
                Ok(_) => {
                    return Ok(format!(
                        "{} · {name}",
                        read(&path.join("name")).unwrap_or_else(|_| "hwmon".into())
                    ));
                }
                Err(kind) => failure = kind,
            }
        }
    }
    Err(failure)
}

fn capability(feature: Feature, result: Result<String, ErrorKind>) -> Capability {
    let (access, verification, detail) = match result {
        Ok(s) => (Access::ReadOnly, Verification::Observed, s),
        Err(kind) => (
            Access::from_error(kind),
            Verification::Unverified,
            match kind {
                ErrorKind::NotFound => "No matching sysfs input".into(),
                ErrorKind::PermissionDenied => "Read permission denied".into(),
                _ => format!("Read failed ({kind})"),
            },
        ),
    };
    Capability {
        feature,
        access,
        verification,
        detail,
    }
}

fn graphics(sys: &Path) -> Result<Vec<(u16, u16)>, ErrorKind> {
    let mut ids = Vec::new();
    for entry in fs::read_dir(sys.join("bus/pci/devices"))
        .map_err(|e| e.kind())?
        .take(1024)
    {
        let path = entry.map_err(|e| e.kind())?.path();
        if !read(&path.join("class"))?.starts_with("0x03") {
            continue;
        }
        let number = |name: &str| {
            let raw = read(&path.join(name))?;
            let digits = raw.strip_prefix("0x").ok_or(ErrorKind::InvalidData)?;
            u16::from_str_radix(digits, 16).map_err(|_| ErrorKind::InvalidData)
        };
        ids.push((number("vendor")?, number("device")?));
    }
    ids.sort_unstable();
    Ok(ids)
}

fn discover(sys: &Path, run: &Path) -> Snapshot {
    let root = sys.join("class");
    let mut data = Snapshot::default();
    let mut field = |name| match read(&root.join("dmi/id").join(name)) {
        Ok(value) => Some(value),
        Err(kind) => {
            data.issues.push((name, kind));
            None
        }
    };
    data.identity = Identity {
        brand: field("sys_vendor"),
        product: field("product_name"),
        board: field("board_name"),
        version: field("product_version"),
        bios: field("bios_version"),
        graphics: graphics(sys).unwrap_or_else(|kind| {
            data.issues.push(("PCI graphics", kind));
            Vec::new()
        }),
    };
    data.acer_wmi = sys.join("module/acer_wmi").is_dir();
    data.capabilities = vec![
        capability(
            Feature::Battery,
            attribute(&root, "power_supply", "capacity", true),
        ),
        capability(
            Feature::Brightness,
            attribute(&root, "backlight", "actual_brightness", false),
        ),
        capability(Feature::Temperature, sensor(&root, "temp")),
        capability(Feature::FanSpeed, sensor(&root, "fan")),
    ];
    // A stale marker may be a false positive. Never infer exclusive ownership.
    let conflict =
        run.join("nbfc_service.pid").exists() || run.join("nbfc_service.socket").exists();
    data.capabilities.push(Capability {
        feature: Feature::FanControl,
        access: if conflict {
            Access::Conflict
        } else {
            Access::Unavailable
        },
        verification: Verification::Unverified,
        detail: if conflict {
            "NBFC runtime marker found · possible conflict"
        } else {
            "No verified control profile"
        }
        .into(),
    });
    data
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixture_keeps_partial_evidence() {
        let sys = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/nitro");
        let data = discover(&sys, &sys.join("run"));
        assert_eq!(data.identity.name(), "Acer Nitro AN515-56");
        assert_eq!(data.identity.bios.as_deref(), Some("V1.10"));
        assert_eq!(data.issues.len(), 2);
        assert_eq!(data.identity.graphics, vec![(0x8086, 0x9a49)]);
        assert_eq!(
            data.capabilities
                .iter()
                .map(|c| c.access)
                .collect::<Vec<_>>(),
            [
                Access::Error(ErrorKind::InvalidData),
                Access::Unavailable,
                Access::ReadOnly,
                Access::Unavailable,
                Access::Conflict
            ]
        );
    }
    #[test]
    fn empty_tree_never_gives_access() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"));
        let data = discover(path, path);
        assert_eq!(data.identity.name(), "Unknown device");
        assert!(
            data.capabilities
                .iter()
                .all(|c| c.access == Access::Unavailable)
        );
    }
}
