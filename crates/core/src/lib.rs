//! Shared discovery use case for desktop and CLI.
pub use tuxdeck_hardware::{Access, Feature, Snapshot};
use tuxdeck_hardware::{Provider, acer};

#[derive(Debug)]
pub struct Report {
    pub snapshot: Snapshot,
    pub details: Vec<(&'static str, String)>,
}

impl Report {
    /// Evidence for a read-only OEM page. Missing evidence never enables controls.
    pub fn nitro_details(&self) -> Option<Vec<(&'static str, String)>> {
        acer::nitro(&self.snapshot)?;
        let e = self.snapshot.nitro.as_ref()?;
        let flag = |v| {
            if v {
                "Observed".to_string()
            } else {
                "Not confirmed".to_string()
            }
        };
        let text = |v: &Option<String>| v.clone().unwrap_or_else(|| "Unknown".into());
        Some(vec![
            (
                "Discovery profile",
                acer::Profile::classify(&self.snapshot).description().into(),
            ),
            ("Board revision", text(&e.board_version)),
            ("BIOS date", text(&e.bios_date)),
            ("EC firmware", text(&e.ec_version)),
            ("Acer WMI driver binding", flag(e.bound)),
            ("WMI event interface", flag(e.event_guid)),
            ("WMI GUID 4", flag(e.gaming_guid)),
            ("Reference driver parameters", flag(e.standard_parameters)),
            (
                "ec_sys write support",
                match e.ec_write_support {
                    Some(true) => "Enabled · Potential conflict",
                    Some(false) => "Disabled",
                    None => "Not observed",
                }
                .into(),
            ),
        ])
    }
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
    if let Some(count) = snapshot.usb_devices {
        details.push(("USB devices", count.to_string()));
    }
    for (field, kind) in &snapshot.issues {
        details.push((field, format!("Unavailable ({kind})")));
    }
    Report { snapshot, details }
}

/// Shared monitoring sessions for command-line and graphical clients.
pub use tuxdeck_monitoring as monitoring;

/// Shared optional service clients. Invoke off the GTK main thread.
pub mod controls {
    pub use ipc::{Error, Panel, Percent, Result, features};
    use tuxdeck_ipc as ipc;
    pub fn panel() -> Result<Panel> {
        ipc::panel(&ipc::system_bus()?)
    }
    pub fn test_panel() -> Result<u32> {
        let bus = ipc::system_bus()?;
        let before = ipc::panel(&bus)?;
        let restored = ipc::test_panel(&bus, before.generation)?;
        if restored != before.percent || ipc::panel(&bus)?.percent != restored {
            return Err(Error::RecoveryFailed);
        }
        Ok(restored)
    }
    pub fn apply(panel: Panel, requested: Percent) -> Result<u32> {
        if !panel.enabled {
            return Err(Error::Unsupported);
        }
        ipc::set_panel(&ipc::system_bus()?, requested, panel.generation)
    }
}
pub mod peripherals;
pub mod profiles;
pub use tuxdeck_hardware::cooling;
pub use tuxdeck_ipc::lighting::Effect as KeyboardEffect;
pub use tuxdeck_ipc::restore_keyboard_red;
pub use tuxdeck_platform::lighting::rgb_controller;
