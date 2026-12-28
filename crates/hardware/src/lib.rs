//! Read-only evidence. No descriptor grants permission to change hardware.
use std::io::ErrorKind;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Identity {
    pub brand: Option<String>,
    pub product: Option<String>,
    pub board: Option<String>,
    pub version: Option<String>,
    /// Display-class PCI vendor and device IDs, independent of slot order.
    pub graphics: Vec<(u16, u16)>,
    pub bios: Option<String>,
}
impl Identity {
    /// Preserve the reported product even for unrecognized machines.
    pub fn name(&self) -> String {
        match (&self.brand, &self.product) {
            (Some(a), Some(b)) => format!("{a} {b}"),
            (Some(s), None) | (None, Some(s)) => s.clone(),
            _ => "Unknown device".into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    ReadOnly,
    Unavailable,
    PermissionRequired,
    Conflict,
    Error(ErrorKind),
}
impl Access {
    /// Keep absent and unreadable attributes distinct.
    pub fn from_error(kind: ErrorKind) -> Self {
        match kind {
            ErrorKind::NotFound => Self::Unavailable,
            ErrorKind::PermissionDenied => Self::PermissionRequired,
            other => Self::Error(other),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verification {
    Observed,
    Unverified,
    Simulated,
}

/// Stable feature identity independent of the displayed label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feature {
    Battery,
    Brightness,
    Temperature,
    FanSpeed,
    FanControl,
}
impl Feature {
    pub fn label(self) -> &'static str {
        match self {
            Self::Battery => "Battery charge",
            Self::Brightness => "Screen brightness",
            Self::Temperature => "Temperature input",
            Self::FanSpeed => "Fan speed input",
            Self::FanControl => "Fan control",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capability {
    pub feature: Feature,
    pub access: Access,
    pub verification: Verification,
    pub detail: String,
}

#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    pub identity: Identity,
    pub capabilities: Vec<Capability>,
    pub issues: Vec<(&'static str, ErrorKind)>,
    pub acer_wmi: bool,
}

pub trait Provider {
    /// Return a bounded snapshot even when individual reads fail.
    fn probe(&self) -> Snapshot;
}

/// Discovery only. A match never selects a firmware control profile.
pub mod acer {
    use super::*;
    pub fn nitro(snapshot: &Snapshot) -> Option<(&'static str, &'static str)> {
        let id = &snapshot.identity;
        (id.brand.as_deref() == Some("Acer") && id.product.as_deref() == Some("Nitro AN515-56"))
            .then_some(("Nitro", "AN515-56"))
    }
}

/// Fixture provider for consumers testing without Linux device access.
pub struct Mock(pub Snapshot);
impl Provider for Mock {
    fn probe(&self) -> Snapshot {
        let mut data = self.0.clone();
        for cap in &mut data.capabilities {
            cap.verification = Verification::Simulated;
        }
        data
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unknown_and_near_match() {
        let mut s = Snapshot::default();
        assert_eq!(s.identity.name(), "Unknown device");
        s.identity.brand = Some("Acer".into());
        s.identity.product = Some("Nitro AN515-58".into());
        assert_eq!(acer::nitro(&s), None);
        assert_eq!(
            Access::from_error(ErrorKind::PermissionDenied),
            Access::PermissionRequired
        );
    }
}
