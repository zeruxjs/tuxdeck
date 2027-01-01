//! AN515-56 discovery. A match describes observed hardware only.
//! No EC addresses, firmware commands or write grants exist in this profile.
use super::Snapshot;
pub mod fan_protocol;
pub mod fan_session;

pub fn nitro(snapshot: &Snapshot) -> Option<(&'static str, &'static str)> {
    let id = &snapshot.identity;
    (id.brand.as_deref() == Some("Acer") && id.product.as_deref() == Some("Nitro AN515-56"))
        .then_some(("Nitro", "AN515-56"))
}

/// Firmware and kernel evidence specific to the observed reference device.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Evidence {
    pub board_version: Option<String>,
    pub bios_date: Option<String>,
    pub ec_version: Option<String>,
    pub bound: bool,
    pub event_guid: bool,
    pub gaming_guid: bool,
    pub standard_parameters: bool,
    pub ec_write_support: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    DifferentModel,
    Incomplete,
    DifferentVariant,
    DifferentFirmware,
    DriverMismatch,
    Observed,
}

impl Profile {
    /// Classify independently of any permission to modify the device.
    pub fn classify(s: &Snapshot) -> Self {
        if nitro(s).is_none() {
            return Self::DifferentModel;
        }
        let Some(e) = &s.nitro else {
            return Self::Incomplete;
        };
        let id = &s.identity;
        let (Some(board), Some(rev), Some(bios), Some(date), Some(ec)) = (
            id.board.as_deref(),
            e.board_version.as_deref(),
            id.bios.as_deref(),
            e.bios_date.as_deref(),
            e.ec_version.as_deref(),
        ) else {
            return Self::Incomplete;
        };
        if id.graphics.is_empty() {
            return Self::Incomplete;
        }
        if board != "Scala_TLM"
            || rev != "V1.10"
            || id.graphics != [(0x10de, 0x1f9d), (0x8086, 0x9a49)]
        {
            return Self::DifferentVariant;
        }
        if bios != "V1.10" || date != "03/28/2024" || ec != "1.7" {
            return Self::DifferentFirmware;
        }
        if !s.acer_wmi || !e.bound || !e.event_guid || !e.gaming_guid || !e.standard_parameters {
            return Self::DriverMismatch;
        }
        Self::Observed
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::DifferentModel => "Generic discovery",
            Self::Incomplete => "Missing board, firmware or PCI evidence",
            Self::DifferentVariant => "Board or graphics differs from the reference",
            Self::DifferentFirmware => "Unverified BIOS or EC firmware revision",
            Self::DriverMismatch => "WMI binding, interface or driver settings differ",
            Self::Observed => "Reference hardware and firmware match · Read-only",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Identity;
    #[test]
    fn every_layer_must_match() {
        let mut s = Snapshot {
            identity: Identity {
                brand: Some("Acer".into()),
                product: Some("Nitro AN515-56".into()),
                board: Some("Scala_TLM".into()),
                bios: Some("V1.10".into()),
                graphics: vec![(0x10de, 0x1f9d), (0x8086, 0x9a49)],
                ..Default::default()
            },
            acer_wmi: true,
            nitro: Some(Evidence {
                board_version: Some("V1.10".into()),
                bios_date: Some("03/28/2024".into()),
                ec_version: Some("1.7".into()),
                bound: true,
                event_guid: true,
                gaming_guid: true,
                standard_parameters: true,
                ec_write_support: Some(true),
            }),
            ..Default::default()
        };
        assert_eq!(Profile::classify(&s), Profile::Observed);
        s.acer_wmi = false;
        assert_eq!(Profile::classify(&s), Profile::DriverMismatch);
        s.acer_wmi = true;
        if let Some(e) = &mut s.nitro {
            e.ec_version = Some("1.8".into());
        }
        assert_eq!(Profile::classify(&s), Profile::DifferentFirmware);
        s.identity.graphics.pop();
        assert_eq!(Profile::classify(&s), Profile::DifferentVariant);
        s.identity.bios = None;
        assert_eq!(Profile::classify(&s), Profile::Incomplete);
        s.identity.product = Some("Nitro AN515-57".into());
        assert_eq!(Profile::classify(&s), Profile::DifferentModel);
    }
}
