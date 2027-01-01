//! Non-sensitive preferences in a private XDG configuration directory.
use std::{
    env,
    fs::{self, DirBuilder, File, OpenOptions},
    io::{self, ErrorKind, Read, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

fn directory() -> io::Result<PathBuf> {
    env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .map(|p| p.join(".config"))
        })
        .map(|p| p.join("tuxdeck"))
        .ok_or(ErrorKind::NotFound.into())
}

fn validate(path: &Path, dir: bool) -> io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if !(if dir { meta.is_dir() } else { meta.is_file() }) || meta.permissions().mode() & 0o077 != 0
    {
        return Err(ErrorKind::PermissionDenied.into());
    }
    Ok(())
}

impl Theme {
    pub fn load() -> io::Result<Self> {
        match Self::read(&directory()?) {
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Self::System),
            other => other,
        }
    }
    fn read(dir: &Path) -> io::Result<Self> {
        validate(dir, true)?;
        let path = dir.join("theme");
        validate(&path, false)?;
        let mut value = String::new();
        File::open(path)?.take(16).read_to_string(&mut value)?;
        match value.as_str() {
            "system" => Ok(Self::System),
            "light" => Ok(Self::Light),
            "dark" => Ok(Self::Dark),
            _ => Err(ErrorKind::InvalidData.into()),
        }
    }
    pub fn save(self) -> io::Result<()> {
        self.write(&directory()?)
    }
    fn write(self, dir: &Path) -> io::Result<()> {
        let value = match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        };
        save_private(dir, "theme", value.as_bytes())
    }
}

/// Save an offline editor draft. No actuator reads these files.
pub fn save_curve(values: [u8; 3]) -> io::Result<()> {
    save_private(&directory()?, "curve-draft", &values)
}

pub fn load_curve() -> io::Result<Option<[u8; 3]>> {
    let dir = directory()?;
    let path = dir.join("curve-draft");
    for (p, is_dir) in [(&dir, true), (&path, false)] {
        match validate(p, is_dir) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            result => result?,
        }
    }
    let mut bytes = Vec::new();
    File::open(path)?.take(4).read_to_end(&mut bytes)?;
    bytes
        .try_into()
        .map(Some)
        .map_err(|_| ErrorKind::InvalidData.into())
}

fn save_private(dir: &Path, name: &str, value: &[u8]) -> io::Result<()> {
    DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    validate(dir, true)?;
    let temp = dir.join(format!(".{name}-{}", std::process::id()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)?;
    let result = file
        .write_all(value)
        .and_then(|_| fs::rename(&temp, dir.join(name)));
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

/// Local UI motion override, independent of the system power policy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Motion {
    #[default]
    System,
    On,
    Off,
}

impl Motion {
    pub fn load() -> io::Result<Self> {
        let dir = directory()?;
        let path = dir.join("motion");
        for (p, is_dir) in [(&dir, true), (&path, false)] {
            match validate(p, is_dir) {
                Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Self::System),
                result => result?,
            }
        }
        let mut value = String::new();
        File::open(path)?.take(16).read_to_string(&mut value)?;
        match value.as_str() {
            "system" => Ok(Self::System),
            "on" => Ok(Self::On),
            "off" => Ok(Self::Off),
            _ => Err(ErrorKind::InvalidData.into()),
        }
    }

    pub fn save(self) -> io::Result<()> {
        save_private(
            &directory()?,
            "motion",
            match self {
                Self::System => b"system",
                Self::On => b"on",
                Self::Off => b"off",
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip_and_reject_invalid_files() -> io::Result<()> {
        let dir = env::temp_dir().join(format!("tuxdeck-test-{}", std::process::id()));
        DirBuilder::new().mode(0o700).create(&dir)?;
        Theme::Dark.write(&dir)?;
        assert_eq!(Theme::read(&dir)?, Theme::Dark);
        let path = dir.join("theme");
        fs::write(&path, "darkness")?;
        assert!(matches!(Theme::read(&dir),Err(e) if e.kind()==ErrorKind::InvalidData));
        fs::remove_file(&path)?;
        std::os::unix::fs::symlink("/dev/null", &path)?;
        assert!(Theme::read(&dir).is_err());
        fs::remove_dir_all(dir)
    }
}
