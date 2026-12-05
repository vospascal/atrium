//! Lasting pairings kept on disk, one file per receiver, so a receiver that
//! showed its PIN once is not asked again. A file holds a secret key: it is
//! written readable by its owner alone.

use std::path::{Path, PathBuf};

use crate::{Credentials, Receiver};

/// The pairings in one folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pairings {
    directory: PathBuf,
}

impl Pairings {
    /// The pairings kept in `directory`.
    pub fn new(directory: impl Into<PathBuf>) -> Self {
        Self {
            directory: directory.into(),
        }
    }

    /// The pairings Atrium keeps for this user: in Application Support on
    /// macOS, in `$XDG_CONFIG_HOME` (or `~/.config`) elsewhere.
    pub fn standard() -> Result<Self, String> {
        let home = std::env::var_os("HOME").ok_or("no home folder to keep pairings in")?;
        let base = if cfg!(target_os = "macos") {
            Path::new(&home).join("Library/Application Support")
        } else {
            std::env::var_os("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| Path::new(&home).join(".config"))
        };
        Ok(Self::new(base.join("Atrium/pairings")))
    }

    /// The folder they are kept in.
    pub fn directory(&self) -> &Path {
        &self.directory
    }

    /// The pairing with `receiver`, if one is kept.
    pub fn get(&self, receiver: &Receiver) -> Result<Option<Credentials>, String> {
        let path = self.path(receiver);
        match std::fs::read_to_string(&path) {
            Ok(text) => Credentials::from_text(&text)
                .map(Some)
                .map_err(|error| format!("{}: {error}", path.display())),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(format!("{}: {error}", path.display())),
        }
    }

    /// Keep `credentials` as the pairing with `receiver`; where it went.
    pub fn keep(&self, receiver: &Receiver, credentials: &Credentials) -> Result<PathBuf, String> {
        let path = self.path(receiver);
        std::fs::create_dir_all(&self.directory)
            .map_err(|error| format!("{}: {error}", self.directory.display()))?;
        write_private(&path, credentials.to_text().as_bytes())
            .map_err(|error| format!("{}: {error}", path.display()))?;
        Ok(path)
    }

    /// One file per receiver, named by what it answers to (its MAC address
    /// or Cast UUID), so a renamed receiver keeps its pairing.
    fn path(&self, receiver: &Receiver) -> PathBuf {
        let name: String = receiver
            .id
            .chars()
            .map(|character| {
                if character.is_ascii_alphanumeric() {
                    character.to_ascii_lowercase()
                } else {
                    '-'
                }
            })
            .collect();
        self.directory.join(format!("{name}.txt"))
    }
}

/// Write `bytes` to `path`, readable and writable by its owner alone.
fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)?.write_all(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Protocol, Route};

    fn receiver() -> Receiver {
        Receiver {
            name: "Living Room".into(),
            protocol: Protocol::AirPlay,
            route: Route::AirPlayVideo,
            model: None,
            id: "0EEDFED28516".into(),
            host: "living-room.local.".into(),
            addresses: Vec::new(),
            port: 7000,
        }
    }

    #[test]
    fn a_kept_pairing_reads_back_and_only_its_owner_reads_it() {
        let directory =
            std::env::temp_dir().join(format!("atrium-pairings-{}", std::process::id()));
        let pairings = Pairings::new(&directory);
        assert_eq!(pairings.get(&receiver()), Ok(None));
        let text = format!(
            "atrium-pairing 1\nATRIUM\n{}\n6c72\n{}\n",
            "11".repeat(32),
            "22".repeat(32)
        );
        let credentials = Credentials::from_text(&text).expect("reads");
        assert!(
            !format!("{credentials:?}").contains("1111"),
            "the secret stays out of debug"
        );
        let path = pairings.keep(&receiver(), &credentials).expect("kept");
        assert_eq!(path, directory.join("0eedfed28516.txt"));
        assert_eq!(pairings.get(&receiver()), Ok(Some(credentials)));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        let _ = std::fs::remove_dir_all(directory);
    }
}
