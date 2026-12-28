//! Shared discovery use case for desktop and CLI.
pub use tuxdeck_hardware::{Access, Snapshot};
use tuxdeck_hardware::{Provider, acer};

#[derive(Debug)]
pub struct Report {
    pub snapshot: Snapshot,
    pub details: Vec<(&'static str, String)>,
}

pub fn discover() -> Report {
    inspect(&tuxdeck_platform::Linux)
}

/// Build diagnostics without granting control access to any provider.
pub fn inspect(provider: &impl Provider) -> Report {
    let snapshot = provider.probe();
    let id = &snapshot.identity;
    let mut details = vec![("Device", id.name())];
    if let Some((series, model)) = acer::nitro(&snapshot) {
        details.extend([
            ("Series", series.into()),
            ("Model", model.into()),
            (
                "Acer WMI",
                if snapshot.acer_wmi {
                    "Module present"
                } else {
                    "Not observed"
                }
                .into(),
            ),
            ("OEM controls", "Unverified".into()),
        ]);
    }
    for (name, value) in [
        ("Board", &id.board),
        ("Product version", &id.version),
        ("BIOS", &id.bios),
    ] {
        details.push((name, value.clone().unwrap_or_else(|| "Unknown".into())));
    }
    for (vendor, device) in &id.graphics {
        details.push(("Graphics (PCI)", format!("{vendor:04x}:{device:04x}")));
    }
    for (field, kind) in &snapshot.issues {
        details.push((field, format!("Unavailable ({kind})")));
    }
    Report { snapshot, details }
}
