//! A golden on disk: `goldens/<name>.json`. How its render is made, the
//! hash of the samples, the numbers kept, and when, at which commit and why
//! it was blessed. The list of goldens is the files present.

use std::path::{Path, PathBuf};

use atrium::offline::{Output, RenderSettings};
use atrium_core::speaker::RenderMode;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::measure::Number;

/// Raised when what a golden file holds changes meaning.
pub(super) const GOLDEN_VERSION: u32 = 1;

/// The platform this runs on, as a golden says where its hash was made.
pub(super) fn current_platform() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

/// The shortest render a golden may be: the analyser needs a few seconds to
/// say anything about movement and events.
pub(super) const SHORTEST_SECONDS: f64 = 1.0;

/// How a golden's render is made: `atrium-cli run <scene> --seconds <n>
/// --render` with these options and nothing else.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Made {
    /// The scene file, from the repository root.
    pub(super) scene: String,
    /// `headphones`, `scene` (its own speakers and mode) or a render mode
    /// on the scene's speakers (`dbap`).
    pub(super) output: String,
    /// The session seed the scene gave when this was recorded.
    pub(super) seed: u64,
    pub(super) seconds: f64,
    pub(super) sample_rate: u32,
    pub(super) block_frames: usize,
    pub(super) start_seconds: f64,
    pub(super) weather_speed: f64,
}

impl Made {
    /// The render's settings. The seed is the scene's own (or the fixed
    /// default), as a render without `--seed` takes it, so a scene whose
    /// seed is edited is noticed.
    pub(super) fn settings(&self) -> Result<RenderSettings, String> {
        if !(self.seconds.is_finite() && self.seconds >= SHORTEST_SECONDS) {
            return Err(format!(
                "seconds must be {SHORTEST_SECONDS} or more, not {}",
                self.seconds
            ));
        }
        Ok(RenderSettings {
            seconds: self.seconds,
            start: self.start_seconds,
            sample_rate: self.sample_rate,
            block_frames: self.block_frames,
            output: parse_output(&self.output)?,
            seed: None,
            weather_speed: self.weather_speed,
            ..RenderSettings::default()
        })
    }
}

/// The words a golden says its output in.
pub(super) fn parse_output(text: &str) -> Result<Output, String> {
    match text {
        "headphones" => Ok(Output::Headphones),
        "scene" => Ok(Output::Scene),
        other => RenderMode::ALL
            .into_iter()
            .find(|mode| mode.as_str() == other)
            .map(Output::Mode)
            .ok_or_else(|| {
                format!(
                    "output `{other}` is not headphones, scene, world_locked, vbap, hrtf, dbap or ambisonics"
                )
            }),
    }
}

/// What the render's samples are.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct SampleFacts {
    pub(super) channels: usize,
    pub(super) frames: usize,
    /// SHA-256 of the samples, 32-bit floats little-endian, interleaved.
    pub(super) sha256: String,
}

/// When and why it was recorded.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Blessed {
    pub(super) date: String,
    pub(super) commit: Option<String>,
    /// Whether tracked files differed from that commit.
    pub(super) dirty: Option<bool>,
    /// The platform whose maths made the hash: another may differ in the
    /// last bits (`goldens/README.md`).
    pub(super) platform: String,
    pub(super) reason: String,
}

/// One number as the file keeps it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Recorded {
    pub(super) name: String,
    pub(super) value: f64,
    pub(super) unit: String,
}

impl From<&Number> for Recorded {
    fn from(number: &Number) -> Self {
        Self {
            name: number.name.clone(),
            value: number.value,
            unit: number.unit.to_owned(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Golden {
    pub(super) golden_version: u32,
    pub(super) made: Made,
    pub(super) samples: SampleFacts,
    pub(super) blessed: Blessed,
    pub(super) numbers: Vec<Recorded>,
}

impl Golden {
    /// The file's text: its sections as pretty JSON, and each number on a
    /// line of its own, so a diff of a blessing reads as what moved.
    pub(super) fn to_text(&self) -> String {
        fn section<T: Serialize>(value: &T) -> String {
            let text = serde_json::to_string_pretty(value).expect("plain data");
            text.replace('\n', "\n  ")
        }
        let numbers: Vec<String> = self
            .numbers
            .iter()
            .map(|number| {
                format!(
                    "    {{\"name\": {}, \"value\": {}, \"unit\": {}}}",
                    Value::from(number.name.as_str()),
                    Value::from(number.value),
                    Value::from(number.unit.as_str()),
                )
            })
            .collect();
        format!(
            "{{\n  \"golden_version\": {},\n  \"made\": {},\n  \"samples\": {},\n  \"blessed\": {},\n  \"numbers\": [\n{}\n  ]\n}}\n",
            self.golden_version,
            section(&self.made),
            section(&self.samples),
            section(&self.blessed),
            numbers.join(",\n"),
        )
    }
}

/// The path of the golden called `name` in `directory`.
pub(super) fn path_of(directory: &Path, name: &str) -> PathBuf {
    directory.join(format!("{name}.json"))
}

/// A name that is a file's stem and nothing else: letters, digits, `-`, `_`
/// and `.`, not starting with a dot.
pub(super) fn check_name(name: &str) -> Result<(), String> {
    let valid = !name.is_empty()
        && !name.starts_with('.')
        && name
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || "-_.".contains(letter));
    if valid {
        Ok(())
    } else {
        Err(format!(
            "`{name}` is not a name: use letters, digits, `-`, `_` and `.`"
        ))
    }
}

/// The golden called `name`.
pub(super) fn read(directory: &Path, name: &str) -> Result<Golden, String> {
    check_name(name)?;
    let path = path_of(directory, name);
    let text = std::fs::read_to_string(&path).map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            format!(
                "no golden called `{name}`: {} does not exist (the list is the files in {})",
                path.display(),
                directory.display()
            )
        } else {
            format!("{}: {error}", path.display())
        }
    })?;
    let golden: Golden =
        serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?;
    if golden.golden_version != GOLDEN_VERSION {
        return Err(format!(
            "{}: golden_version {}, this reads {GOLDEN_VERSION}: bless it to record it again",
            path.display(),
            golden.golden_version
        ));
    }
    Ok(golden)
}

/// Write `golden` as `name`, replacing a file of that name.
pub(super) fn write(directory: &Path, name: &str, golden: &Golden) -> Result<PathBuf, String> {
    check_name(name)?;
    std::fs::create_dir_all(directory)
        .map_err(|error| format!("{}: {error}", directory.display()))?;
    let path = path_of(directory, name);
    std::fs::write(&path, golden.to_text())
        .map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(path)
}

/// The names of the goldens in `directory`, in alphabetical order: the files
/// present. A directory that is not there has none.
pub(super) fn list(directory: &Path) -> Result<Vec<String>, String> {
    let entries = match std::fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(format!("{}: {error}", directory.display())),
    };
    let mut names = Vec::new();
    for entry in entries {
        let path = entry
            .map_err(|error| format!("{}: {error}", directory.display()))?
            .path();
        if path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            if let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) {
                names.push(stem.to_owned());
            }
        }
    }
    names.sort();
    Ok(names)
}

/// Delete the golden called `name`.
pub(super) fn remove(directory: &Path, name: &str) -> Result<PathBuf, String> {
    check_name(name)?;
    let path = path_of(directory, name);
    std::fs::remove_file(&path).map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            format!(
                "no golden called `{name}`: {} does not exist",
                path.display()
            )
        } else {
            format!("{}: {error}", path.display())
        }
    })?;
    Ok(path)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub(in crate::goldens) fn golden() -> Golden {
        Golden {
            golden_version: GOLDEN_VERSION,
            made: Made {
                scene: "scenes/frog.yaml".into(),
                output: "headphones".into(),
                seed: 1,
                seconds: 30.0,
                sample_rate: 48_000,
                block_frames: 512,
                start_seconds: 0.0,
                weather_speed: 1.0,
            },
            samples: SampleFacts {
                channels: 2,
                frames: 1_440_000,
                sha256: "ab".repeat(32),
            },
            blessed: Blessed {
                date: "2026-11-29".into(),
                commit: Some("d354911".into()),
                dirty: Some(false),
                platform: "macos-aarch64".into(),
                reason: "first goldens, \"phase 7\"".into(),
            },
            numbers: vec![
                Recorded {
                    name: "LAeq".into(),
                    value: 43.13,
                    unit: "dB SPL".into(),
                },
                Recorded {
                    name: "noise swells".into(),
                    value: 2.0,
                    unit: "swells".into(),
                },
            ],
        }
    }

    pub(in crate::goldens) fn temporary_directory(name: &str) -> PathBuf {
        let directory =
            std::env::temp_dir().join(format!("atrium-goldens-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).expect("a directory");
        directory
    }

    #[test]
    fn a_golden_survives_its_file() {
        let original = golden();
        let text = original.to_text();
        // Each number on its own line, the file valid JSON.
        assert!(text.contains(r#"    {"name": "LAeq", "value": 43.13, "unit": "dB SPL"},"#));
        let read: Golden = serde_json::from_str(&text).expect("JSON");
        assert_eq!(read, original);
    }

    #[test]
    fn the_list_is_the_files_present_and_a_missing_one_says_so() {
        let directory = temporary_directory("list");
        assert_eq!(list(&directory).expect("lists"), Vec::<String>::new());
        write(&directory, "b-second", &golden()).expect("written");
        write(&directory, "a-first", &golden()).expect("written");
        std::fs::write(directory.join("notes.txt"), "not a golden").expect("a file");
        assert_eq!(list(&directory).expect("lists"), ["a-first", "b-second"]);
        assert_eq!(read(&directory, "a-first").expect("read"), golden());

        let missing = read(&directory, "nothere").expect_err("no such golden");
        assert!(missing.contains("no golden called `nothere`"), "{missing}");
        assert!(remove(&directory, "nothere").is_err());
        remove(&directory, "a-first").expect("removed");
        assert_eq!(list(&directory).expect("lists"), ["b-second"]);
        assert_eq!(
            list(&directory.join("absent")).expect("a missing directory has none"),
            Vec::<String>::new()
        );
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn a_file_of_another_version_or_a_name_that_is_a_path_is_refused() {
        let directory = temporary_directory("version");
        let mut other = golden();
        other.golden_version = GOLDEN_VERSION + 1;
        write(&directory, "future", &other).expect("written");
        assert!(read(&directory, "future")
            .expect_err("another version")
            .contains("bless it"));
        for name in ["", "../x", "a/b", ".hidden", "with space"] {
            assert!(check_name(name).is_err(), "{name:?}");
        }
        assert!(check_name("recipe-calm-2.short_1").is_ok());
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn the_output_words_are_the_cli_ones() {
        assert_eq!(parse_output("headphones"), Ok(Output::Headphones));
        assert_eq!(parse_output("scene"), Ok(Output::Scene));
        assert_eq!(parse_output("dbap"), Ok(Output::Mode(RenderMode::Dbap)));
        assert!(parse_output("stereo").is_err());
    }

    #[test]
    fn a_render_shorter_than_the_analyser_needs_is_refused() {
        let mut made = golden().made;
        made.seconds = 0.5;
        assert!(made.settings().is_err());
        made.seconds = f64::NAN;
        assert!(made.settings().is_err());
        made.seconds = 5.0;
        let settings = made.settings().expect("settings");
        assert_eq!((settings.seconds, settings.seed), (5.0, None));
    }
}
