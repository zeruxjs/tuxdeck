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
    CoolingState,
    AcpiFanSpeed,
    NitroCpuFan,
    NitroGpuFan,
    NitroCpuMode,
    NitroGpuMode,
    NitroCpuDuty,
    NitroGpuDuty,
    NitroCpuTemp,
    NitroGpuTemp,
    NitroCharge,
    NitroTimeout,
    NitroUsb,
    NitroKeyboard,
    FanMode,
    ChargeType,
    ChargeStart,
    ChargeEnd,
    KeyboardLight,
    KeyboardColor,
    UsbCharging,
    PlatformProfile,
    CpuPolicy,
}
impl Feature {
    /// Keep the model-specific diagnostics separate from generic navigation.
    pub fn is_nitro_diagnostic(self) -> bool {
        matches!(
            self,
            Self::NitroCpuFan
                | Self::NitroGpuFan
                | Self::NitroCpuMode
                | Self::NitroGpuMode
                | Self::NitroCpuDuty
                | Self::NitroGpuDuty
                | Self::NitroCpuTemp
                | Self::NitroGpuTemp
                | Self::NitroCharge
                | Self::NitroTimeout
                | Self::NitroUsb
                | Self::NitroKeyboard
                | Self::CoolingState
                | Self::AcpiFanSpeed
                | Self::FanMode
                | Self::ChargeType
                | Self::ChargeStart
                | Self::ChargeEnd
                | Self::KeyboardLight
                | Self::KeyboardColor
                | Self::UsbCharging
                | Self::PlatformProfile
                | Self::CpuPolicy
        )
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Battery => "Battery charge",
            Self::Brightness => "Screen brightness",
            Self::Temperature => "Temperature input",
            Self::FanSpeed => "Fan speed input",
            Self::FanControl => "Fan control",
            Self::NitroCpuFan => "CPU fan",
            Self::NitroGpuFan => "GPU fan",
            Self::NitroCpuMode => "CPU fan mode",
            Self::NitroGpuMode => "GPU fan mode",
            Self::NitroCpuDuty => "CPU fan duty",
            Self::NitroGpuDuty => "GPU fan duty",
            Self::NitroCpuTemp => "CPU temperature",
            Self::NitroGpuTemp => "GPU temperature",
            Self::NitroCharge => "Firmware charge limit",
            Self::NitroTimeout => "Keyboard timeout",
            Self::NitroUsb => "USB charging cutoff",
            Self::NitroKeyboard => "Firmware keyboard level",
            Self::AcpiFanSpeed => "ACPI fan speed feedback",
            Self::CoolingState => "Thermal cooling states",
            Self::FanMode => "Fan PWM mode",
            Self::ChargeType => "Battery charge type",
            Self::ChargeStart => "Charge start threshold",
            Self::ChargeEnd => "Charge limit",
            Self::KeyboardLight => "Keyboard backlight",
            Self::KeyboardColor => "Keyboard color channels",
            Self::UsbCharging => "Power-off USB charging",
            Self::PlatformProfile => "Platform performance profile",
            Self::CpuPolicy => "CPU frequency policy",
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
    pub nitro: Option<acer::Evidence>,
    /// Enumerated USB devices excluding interfaces and root hubs.
    pub usb_devices: Option<usize>,
}

pub trait Provider {
    /// Return a bounded snapshot even when individual reads fail.
    fn probe(&self) -> Snapshot;
}

pub mod acer;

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
pub mod cooling;
