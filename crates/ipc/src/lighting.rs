//! AN515-56 lighting. Only documented fields cross the service boundary.
use super::{Error, Result, request, system_bus};
use gio::prelude::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Effect {
    mode: u8,
    speed: u8,
    level: u8,
    direction: u8,
    color: u32,
}

pub type Fields = (u8, u8, u8, u8, u32);
impl Effect {
    pub const PURPLE: Self = Self {
        mode: 1,
        speed: 4,
        level: 100,
        direction: 1,
        color: 0xff00ff,
    };
    pub const WAVE: Self = Self {
        mode: 3,
        speed: 5,
        level: 100,
        direction: 1,
        color: 0x32ff32,
    };
    pub const SLOW: Self = Self {
        speed: 2,
        ..Self::PURPLE
    };
    pub const FAST: Self = Self {
        speed: 8,
        ..Self::PURPLE
    };
    pub const PRESETS: [Self; 7] = [
        Self::PURPLE,
        Self::WAVE,
        Self {
            mode: 2,
            speed: 4,
            level: 100,
            direction: 1,
            color: 0x32ff32,
        },
        Self {
            mode: 4,
            speed: 4,
            level: 100,
            direction: 1,
            color: 0x001eff,
        },
        Self {
            mode: 5,
            speed: 4,
            level: 100,
            direction: 1,
            color: 0x00ff00,
        },
        Self::SLOW,
        Self::FAST,
    ];
    pub fn command(self) -> &'static str {
        match self.mode {
            1 => "breathing",
            3 => "wave",
            2 => "neon",
            4 => "shifting",
            5 => "zoom",
            _ => "unknown",
        }
    }
    pub fn title(self) -> &'static str {
        match self.mode {
            1 if self.speed == 2 => "Slow purple breathing",
            1 if self.speed == 8 => "Fast purple breathing",
            1 => "Purple breathing",
            3 => "Rainbow wave",
            2 => "Neon",
            4 => "Blue shifting",
            5 => "Green zoom",
            _ => "Unknown",
        }
    }
    pub fn new((mode, speed, level, direction, color): Fields) -> Result<Self> {
        let effect = Self {
            mode,
            speed,
            level,
            direction,
            color,
        };
        if Self::PRESETS.contains(&effect) {
            Ok(effect)
        } else {
            Err(Error::Invalid)
        }
    }
    pub fn decode(text: &str) -> Result<Self> {
        Self::PRESETS
            .into_iter()
            .find(|e| e.encoded() == text)
            .ok_or(Error::Unsupported)
    }
    pub fn fields(self) -> Fields {
        (
            self.mode,
            self.speed,
            self.level,
            self.direction,
            self.color,
        )
    }
    pub fn encoded(self) -> String {
        let (m, s, b, d, c) = self.fields();
        format!("{m:02x}{s:02x}{b:02x}{d:02x}{c:06x}")
    }
    pub fn apply(self) -> Result<()> {
        request(
            &system_bus()?,
            "SetKeyboardEffect",
            self.fields().to_variant(),
        )?
        .get::<()>()
        .ok_or(Error::Failed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn historical_requests() -> Result<()> {
        assert_eq!(
            Effect::new((1, 4, 100, 1, 0xff00ff))?.encoded(),
            "01046401ff00ff"
        );
        assert_eq!(
            Effect::new((3, 5, 100, 1, 0x32ff32))?.encoded(),
            "0305640132ff32"
        );
        for (effect, encoded) in Effect::PRESETS.into_iter().zip([
            "01046401ff00ff",
            "0305640132ff32",
            "0204640132ff32",
            "04046401001eff",
            "0504640100ff00",
            "01026401ff00ff",
            "01086401ff00ff",
        ]) {
            assert_eq!(Effect::decode(encoded)?, effect);
            assert_eq!(Effect::new(effect.fields())?, effect);
        }
        for bad in [
            (1, 3, 100, 1, 0xff00ff),
            (1, 4, 35, 1, 0xff00ff),
            (1, 4, 100, 1, 0xff00fe),
            (0, 4, 100, 1, 0),
            (6, 4, 100, 1, 0),
            (1, 0, 100, 1, 0),
            (1, 4, 101, 1, 0),
            (1, 4, 100, 0, 0),
            (3, 5, 100, 1, 0x1000000),
        ] {
            assert!(Effect::new(bad).is_err());
        }
        Ok(())
    }
}
