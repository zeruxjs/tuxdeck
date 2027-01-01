//! Acer gaming WMI protocol, following Linux v7.0 acer-wmi.c.
//! Codec only. No controller access, calibration, or permission to send packets.
//! A valid reply confirms a setting, never physical rotation or a safe duty.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Fan {
    Cpu,
    Gpu,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Target {
    Automatic,
    Maximum,
    Manual(Percent),
}

/// Wire range only. A device must separately enforce its verified minimum.
/// Zero is excluded because stopping a fan is outside TuxDeck's control policy.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct Percent(u8);

impl TryFrom<u8> for Percent {
    type Error = Error;
    fn try_from(value: u8) -> Result<Self, Error> {
        match value {
            1..=100 => Ok(Self(value)),
            _ => Err(Error::Range),
        }
    }
}

/// Mode and duty use different selectors and different request widths.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Packet {
    ReadMode([u8; 4]),
    ReadDuty([u8; 4]),
    SetMode([u8; 8]),
    SetDuty([u8; 8]),
}

impl Packet {
    pub fn method(self) -> u8 {
        match self {
            Self::SetMode(_) => 14,
            Self::ReadMode(_) => 15,
            Self::SetDuty(_) => 16,
            Self::ReadDuty(_) => 17,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    Range,
    Malformed,
    Firmware(u8),
    ModeMismatch,
    DutyMismatch,
    MissingDuty,
}

/// These are distinct operations. Their safe order and timing are firmware-specific.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Commands {
    pub mode: Packet,
    pub duty: Option<Packet>,
}

fn response(reply: &[u8]) -> Result<u64, Error> {
    let bytes: [u8; 8] = reply.try_into().map_err(|_| Error::Malformed)?;
    if bytes[0] != 0 {
        return Err(Error::Firmware(bytes[0]));
    }
    Ok(u64::from_le_bytes(bytes))
}

pub fn verify_ack(reply: &[u8]) -> Result<(), Error> {
    response(reply).map(|_| ())
}

impl Target {
    fn mode(self) -> u64 {
        match self {
            Self::Automatic => 1,
            Self::Maximum => 2,
            Self::Manual(_) => 3,
        }
    }
}

impl Fan {
    fn index(self) -> u32 {
        match self {
            Self::Cpu => 0,
            Self::Gpu => 3,
        }
    }

    fn speed_id(self) -> u32 {
        match self {
            Self::Cpu => 1,
            Self::Gpu => 4,
        }
    }

    pub fn mode_query(self) -> Packet {
        Packet::ReadMode((1u32 << self.index()).to_le_bytes())
    }

    pub fn duty_query(self) -> Packet {
        Packet::ReadDuty(self.speed_id().to_le_bytes())
    }

    pub fn commands(self, target: Target) -> Commands {
        let selection = 1u64 << self.index();
        let behavior = target.mode() << (16 + 2 * self.index());
        let duty = match target {
            Target::Manual(percent) => {
                let payload = u64::from(self.speed_id()) | (u64::from(percent.0) << 8);
                Some(Packet::SetDuty(payload.to_le_bytes()))
            }
            Target::Automatic | Target::Maximum => None,
        };
        Commands {
            mode: Packet::SetMode((selection | behavior).to_le_bytes()),
            duty,
        }
    }

    /// Check channel-specific mode on both sides of a manual duty read.
    /// An automatic or maximum mode can retain an inactive manual setpoint.
    pub fn verify(
        self,
        target: Target,
        first: &[u8],
        duty: Option<&[u8]>,
        last: &[u8],
    ) -> Result<(), Error> {
        for reply in [first, last] {
            if (response(reply)? >> (8 + 2 * self.index())) & 3 != target.mode() {
                return Err(Error::ModeMismatch);
            }
        }
        if let Target::Manual(percent) = target {
            let actual = (response(duty.ok_or(Error::MissingDuty)?)? >> 8) & 0xff;
            if actual != u64::from(percent.0) {
                return Err(Error::DutyMismatch);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn independent_selectors_and_widths() -> Result<(), Error> {
        let target = Target::Manual(Percent::try_from(75)?);
        let cpu = Fan::Cpu.commands(target);
        let gpu = Fan::Gpu.commands(target);
        assert_eq!(cpu.mode, Packet::SetMode([1, 0, 3, 0, 0, 0, 0, 0]));
        assert_eq!(gpu.mode, Packet::SetMode([8, 0, 192, 0, 0, 0, 0, 0]));
        assert_eq!(cpu.duty, Some(Packet::SetDuty([1, 75, 0, 0, 0, 0, 0, 0])));
        assert_eq!(gpu.duty, Some(Packet::SetDuty([4, 75, 0, 0, 0, 0, 0, 0])));
        assert_eq!(Fan::Gpu.mode_query(), Packet::ReadMode([8, 0, 0, 0]));
        assert_eq!(Fan::Gpu.duty_query(), Packet::ReadDuty([4, 0, 0, 0]));
        assert!(Fan::Cpu.commands(Target::Automatic).duty.is_none());
        assert!(Fan::Gpu.commands(Target::Maximum).duty.is_none());
        assert_eq!(Percent::try_from(0), Err(Error::Range));
        assert_eq!(Percent::try_from(101), Err(Error::Range));
        Ok(())
    }

    #[test]
    fn rejects_stale_mixed_and_failed_replies() -> Result<(), Error> {
        let target = Target::Manual(Percent::try_from(75)?);
        let mixed = [0, 193, 0, 0, 0, 0, 0, 0];
        let auto = [0, 65, 0, 0, 0, 0, 0, 0];
        let duty = [0, 75, 0, 0, 0, 0, 0, 0];
        Fan::Gpu.verify(target, &mixed, Some(&duty), &mixed)?;
        Fan::Cpu.verify(Target::Automatic, &mixed, None, &auto)?;
        assert_eq!(
            Fan::Cpu.verify(target, &mixed, Some(&duty), &mixed),
            Err(Error::ModeMismatch)
        );
        assert_eq!(
            Fan::Gpu.verify(target, &mixed, Some(&duty), &auto),
            Err(Error::ModeMismatch)
        );
        assert_eq!(
            Fan::Gpu.verify(target, &mixed, None, &mixed),
            Err(Error::MissingDuty)
        );
        assert_eq!(
            Fan::Gpu.verify(target, &mixed, Some(&[0; 8]), &mixed),
            Err(Error::DutyMismatch)
        );
        assert_eq!(verify_ack(&[0; 7]), Err(Error::Malformed));
        assert_eq!(verify_ack(&[2; 8]), Err(Error::Firmware(2)));
        Ok(())
    }
}
