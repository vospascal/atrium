//! Which files a request may name: the read root and the write root.
//!
//! A file a request names, for a command, a capture or the app's screenshot,
//! must lie inside a folder the session was started with, as SoundCraft's
//! `--automation-read-root` and `--automation-write-root` limit its agents.
//! The path is made absolute against the working directory, symbolic links
//! are followed (what does not exist yet is checked through its nearest
//! folder that does), and the result must lie under the root by whole folder
//! names: `target-other` is not inside `target`.
//!
//! Only what arrives over the control channel is held to this. The app and
//! the command line call `Engine::execute` directly and are the user's own
//! hands.

use std::path::{Component, Path, PathBuf};

use crate::api::EngineError;
use crate::command::Command;

/// The two folders requests are confined to.
#[derive(Debug, Clone)]
pub struct Roots {
    read: PathBuf,
    write: PathBuf,
}

/// Which way a request uses a file.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Use {
    Read,
    Write,
}

impl Roots {
    /// The roots a session is started with: each as given, which must be a
    /// folder that exists, or by default the repository for reading (scenes,
    /// presets, environments and recordings are in it) and its `target/` for
    /// writing (captures, renders and scratch scenes; made if missing).
    pub fn new(read_root: Option<String>, write_root: Option<String>) -> Result<Self, EngineError> {
        let repository = repository_root();
        let read = match read_root {
            Some(path) => existing_folder("read root", Path::new(&path))?,
            None => repository.clone(),
        };
        let write = match write_root {
            Some(path) => existing_folder("write root", Path::new(&path))?,
            None => {
                let target = repository.join("target");
                std::fs::create_dir_all(&target).map_err(|error| {
                    EngineError::Refused(format!("{}: {error}", target.display()))
                })?;
                existing_folder("write root", &target)?
            }
        };
        Ok(Self { read, write })
    }

    pub fn read_root(&self) -> &Path {
        &self.read
    }

    pub fn write_root(&self) -> &Path {
        &self.write
    }

    /// `path`, absolute and with links followed, if a request may read it.
    pub fn read_path(&self, path: &str) -> Result<PathBuf, EngineError> {
        self.inside(path, Use::Read)
    }

    /// `path`, absolute and with links followed, if a request may write it.
    pub fn write_path(&self, path: &str) -> Result<PathBuf, EngineError> {
        self.inside(path, Use::Write)
    }

    fn inside(&self, path: &str, how: Use) -> Result<PathBuf, EngineError> {
        let (root, name) = match how {
            Use::Read => (&self.read, "read"),
            Use::Write => (&self.write, "write"),
        };
        let resolved = resolve(path).map_err(|reason| {
            EngineError::Refused(format!("the path `{path}` cannot be used: {reason}"))
        })?;
        if resolved.starts_with(root) {
            Ok(resolved)
        } else {
            Err(EngineError::Refused(format!(
                "the path `{path}` is outside the {name} root {}: this session lets a request \
                 {name} files only inside it",
                root.display()
            )))
        }
    }

    /// Whether every file `command` names may be used. The match has no
    /// catch-all: a command added without a decision here does not compile.
    pub fn check(&self, command: &Command) -> Result<(), EngineError> {
        for (how, path) in files_named_by(command) {
            self.inside(&path, how)?;
        }
        Ok(())
    }
}

/// The files `command` reads or writes, by the name it gives them or, for
/// the lab's session, where the engine keeps it.
fn files_named_by(command: &Command) -> Vec<(Use, String)> {
    let lab_session = || {
        crate::engine::lab::session_file()
            .to_string_lossy()
            .into_owned()
    };
    match command {
        Command::ScenePlace { place } => place
            .iter()
            .map(|place| (Use::Read, place.clone()))
            .collect(),
        Command::SoundAdd { preset, .. } => vec![(Use::Read, preset.clone())],
        Command::AuditionPreset { preset } => preset
            .iter()
            .map(|preset| (Use::Read, preset.clone()))
            .collect(),
        Command::LabOpenRecording { file } => vec![(Use::Read, file.clone())],
        Command::LabReopen => vec![(Use::Read, lab_session())],
        Command::SceneSave { path, .. } => vec![(Use::Write, path.clone())],
        Command::LabSave => vec![(Use::Write, lab_session())],
        Command::TransportPause { .. }
        | Command::TransportSeek { .. }
        | Command::TransportPlayInStep { .. }
        | Command::SceneKindSet { .. }
        | Command::SceneWeather { .. }
        | Command::SceneWeatherSpeed { .. }
        | Command::SceneAtmosphere { .. }
        | Command::SoundDuplicate { .. }
        | Command::SoundIdentity { .. }
        | Command::SoundRemove { .. }
        | Command::SoundMute { .. }
        | Command::SoundLevel { .. }
        | Command::SoundPosition { .. }
        | Command::SoundBeam { .. }
        | Command::SoundSize { .. }
        | Command::SoundArc { .. }
        | Command::SoundAmbient { .. }
        | Command::SoundFacing { .. }
        | Command::LayerMix { .. }
        | Command::LayerPlace { .. }
        | Command::LayerColor { .. }
        | Command::SoundGap { .. }
        | Command::SoundBout { .. }
        | Command::TakeChance { .. }
        | Command::ListenerPosition { .. }
        | Command::ListenerFacing { .. }
        | Command::ListenerHeadTracker { .. }
        | Command::ListenerHead { .. }
        | Command::ListenerHeadCentre
        | Command::OutputSelect { .. }
        | Command::OutputVolume { .. }
        | Command::OutputCalibration { .. }
        | Command::OutputProbe { .. }
        | Command::OutputListen { .. }
        | Command::OutputTestSpeaker { .. }
        | Command::AuditionTake { .. }
        | Command::LabGeneratorRun { .. }
        | Command::LabMarkPassage { .. }
        | Command::LabPlay { .. }
        | Command::LabLooping { .. }
        | Command::LabReplay
        | Command::LabHear { .. }
        | Command::LabFaderSet { .. }
        | Command::LabSettingSet { .. }
        | Command::LabRunFreely { .. }
        | Command::LabMatchLevels
        | Command::LabHoldLevelMatch { .. }
        | Command::LabPinNote { .. }
        | Command::LabQuestion { .. }
        | Command::LabVerdict { .. }
        | Command::EditUndo { .. }
        | Command::EditRedo { .. } => Vec::new(),
        #[cfg(test)]
        Command::TestPanic { .. } => Vec::new(),
    }
}

/// The repository the engine was built from, where scenes and presets are,
/// or the working directory if the build has been moved away from it.
fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .or_else(|_| std::env::current_dir())
        .unwrap_or_else(|_| PathBuf::from("."))
}

fn existing_folder(name: &str, path: &Path) -> Result<PathBuf, EngineError> {
    let canonical = path
        .canonicalize()
        .map_err(|error| EngineError::Refused(format!("the {name} {}: {error}", path.display())))?;
    if canonical.is_dir() {
        Ok(canonical)
    } else {
        Err(EngineError::Refused(format!(
            "the {name} {} is not a folder",
            path.display()
        )))
    }
}

/// `path` made absolute against the working directory with every link
/// followed. What does not exist yet is appended to its nearest existing
/// folder, and may not use `..`, which a link could turn into a way out.
fn resolve(path: &str) -> Result<PathBuf, String> {
    if path.trim().is_empty() {
        return Err("it is empty".into());
    }
    if path.contains('\0') {
        return Err("it holds a null character".into());
    }
    let absolute = std::env::current_dir()
        .map_err(|error| error.to_string())?
        .join(path);
    let mut existing = absolute.as_path();
    let mut missing = Vec::new();
    // The nearest ancestor that exists.
    while !existing.exists() {
        let name = existing
            .file_name()
            .ok_or("it names no file")?
            .to_os_string();
        missing.push(name);
        existing = existing.parent().ok_or("it has no folder")?;
    }
    let mut resolved = existing.canonicalize().map_err(|error| error.to_string())?;
    for name in missing.into_iter().rev() {
        if Path::new(&name)
            .components()
            .any(|component| matches!(component, Component::ParentDir | Component::CurDir))
        {
            return Err("it goes up a folder (`..`) through a place that does not exist".into());
        }
        resolved.push(name);
    }
    Ok(resolved)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let directory =
            std::env::temp_dir().join(format!("atrium-roots-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("a scratch folder");
        directory.canonicalize().expect("it exists")
    }

    fn roots(read: &Path, write: &Path) -> Roots {
        Roots::new(
            Some(read.to_string_lossy().into_owned()),
            Some(write.to_string_lossy().into_owned()),
        )
        .expect("roots that exist")
    }

    /// Inside is allowed, a sibling whose name only starts the same is not,
    /// and neither is a way up through `..`, even in a part that does not
    /// exist yet.
    #[test]
    fn a_path_must_lie_inside_by_whole_folder_names() {
        let base = scratch("names");
        let inside = base.join("out");
        let sibling = base.join("out-other");
        std::fs::create_dir_all(&inside).expect("folder");
        std::fs::create_dir_all(&sibling).expect("folder");
        let roots = roots(&base, &inside);

        let allowed = inside.join("a/b/c.wav");
        assert_eq!(
            roots
                .write_path(allowed.to_str().expect("utf-8"))
                .expect("inside"),
            allowed
        );
        for refused in [
            sibling.join("c.wav"),
            inside.join("../c.wav"),
            base.join("c.wav"),
        ] {
            let error = roots
                .write_path(refused.to_str().expect("utf-8"))
                .expect_err(&format!("{} is outside", refused.display()));
            assert!(error.to_string().contains("write root"), "{error}");
        }
        // `..` through a place that does not exist is not walked.
        assert!(roots
            .write_path(inside.join("new/../../c.wav").to_str().expect("utf-8"))
            .is_err());
        // Reading may reach the whole read root.
        assert!(roots
            .inside(sibling.join("x").to_str().expect("utf-8"), Use::Read)
            .is_ok());
        assert!(roots.inside("", Use::Read).is_err());
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A link inside the root that points outside is followed, and refused.
    #[test]
    fn a_link_out_of_the_root_is_followed_and_refused() {
        let base = scratch("links");
        let inside = base.join("in");
        let outside = base.join("outside");
        std::fs::create_dir_all(&inside).expect("folder");
        std::fs::create_dir_all(&outside).expect("folder");
        std::os::unix::fs::symlink(&outside, inside.join("way-out")).expect("a link");
        let roots = roots(&base, &inside);
        for through_link in ["way-out/c.wav", "way-out/new/c.wav"] {
            let path = inside.join(through_link);
            assert!(
                roots.write_path(path.to_str().expect("utf-8")).is_err(),
                "{through_link}"
            );
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Each command that names a file says so, so the check cannot be
    /// walked round by choosing which command to send.
    #[test]
    fn the_commands_that_name_files_are_checked() {
        let base = scratch("commands");
        let write = base.join("w");
        std::fs::create_dir_all(&write).expect("folder");
        let roots = roots(&base, &write);
        let outside = |command: Command| roots.check(&command).is_err();
        assert!(outside(Command::SceneSave {
            path: "/etc/passwd".into(),
            title: String::new()
        }));
        assert!(outside(Command::SoundAdd {
            preset: "/etc/passwd".into(),
            position: None
        }));
        assert!(outside(Command::ScenePlace {
            place: Some("/etc/hosts".into())
        }));
        assert!(outside(Command::LabOpenRecording {
            file: "/etc/hosts".into()
        }));
        assert!(roots
            .check(&Command::SceneSave {
                path: write.join("x.yaml").to_string_lossy().into_owned(),
                title: String::new()
            })
            .is_ok());
        assert!(roots.check(&Command::ScenePlace { place: None }).is_ok());
        let _ = std::fs::remove_dir_all(&base);
    }
}
