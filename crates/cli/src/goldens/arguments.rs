//! `atrium-cli goldens`'s command line.

use std::path::PathBuf;

use super::file::{check_name, parse_output};

pub(super) const USAGE: &str = "\
usage: atrium-cli goldens [name...] [--json] [--directory <dir>]
       atrium-cli goldens --add <scene.yaml> --reason <why> [options]
       atrium-cli goldens --bless <name|all> --reason <why>
       atrium-cli goldens --remove <name>

Every golden is a file in goldens/ (the list is the files present): how a
scene is rendered, the hash of the samples, and the analyser's key numbers.
With no option, every golden (or those named) is rendered again, headless,
as `atrium-cli run <scene> --seconds <n> --render` renders it, and compared:
  identical             the samples are the recorded ones, bit for bit
  same within tolerance other samples, every number within its tolerance:
                        rounding, as another platform's maths library makes it
  changed               a number moved beyond its tolerance (each is listed,
                        what is heard first), or the seed, channels or length
  failed                the golden or its scene could not be read or built
Exit 0 when none changed or failed, 1 when one did, 2 for a usage error. The
last line sums up; `--json` gives all of it as one JSON document instead.

A golden proves a sound unchanged, not right: listening judges. A change that
moves one on purpose is recorded with `--bless`, and its reason.

  --add <scene.yaml>     record a new golden of a scene, from the repository root
      --headphones       binaural on two channels (named <scene>); without it
                         the scene's own speakers and mode (named <scene>-speakers)
      --mode <name>      world_locked, vbap, hrtf, dbap or ambisonics on the
                         scene's speakers (named <scene>-<mode>)
      --seconds <n>      length of the render, 1 or more (default 30)
      --start <n>        start this far into the scene (default 0)
      --weather-speed <n>  the weather this many times as fast (default 1)
      --name <name>      the file's name, instead of the one above
      --reason <why>     required: why this is recorded
  --bless <name|all>     render again and record what it is now, replacing the
                         numbers and the hash and keeping how it is made;
                         --reason is required
  --remove <name>        delete a golden
  --directory <dir>      where the goldens are (default goldens)
  --json                 with the check: the result as JSON
";

/// The seconds a golden renders when `--add` says nothing.
const DEFAULT_SECONDS: f64 = 30.0;

/// What `--add` records.
#[derive(Debug, PartialEq)]
pub(super) struct Add {
    pub(super) scene: String,
    /// `headphones`, `scene` or a mode's name.
    pub(super) output: String,
    pub(super) seconds: f64,
    pub(super) start_seconds: f64,
    pub(super) weather_speed: f64,
    pub(super) name: String,
    pub(super) reason: String,
}

#[derive(Debug, PartialEq)]
pub(super) enum Action {
    /// The goldens named, or all of them.
    Check {
        names: Vec<String>,
        json: bool,
    },
    Add(Add),
    /// `Some(name)`, or `None` for all.
    Bless {
        name: Option<String>,
        reason: String,
    },
    Remove(String),
}

#[derive(Debug, PartialEq)]
pub(super) struct Arguments {
    pub(super) directory: PathBuf,
    pub(super) action: Action,
}

pub(super) fn parse(arguments: &[String]) -> Result<Arguments, String> {
    let mut directory = PathBuf::from("goldens");
    let mut names = Vec::new();
    let mut json = false;
    let mut add = None;
    let mut bless = None;
    let mut remove = None;
    let mut headphones = false;
    let mut mode = None;
    let mut seconds = None;
    let mut start = None;
    let mut weather_speed = None;
    let mut name = None;
    let mut reason = None;

    let mut remaining = arguments.iter();
    while let Some(argument) = remaining.next() {
        if !argument.starts_with("--") {
            names.push(argument.clone());
            continue;
        }
        let (flag, inline) = match argument.split_once('=') {
            Some((flag, value)) => (flag, Some(value.to_owned())),
            None => (argument.as_str(), None),
        };
        match flag {
            "--json" | "--headphones" if inline.is_some() => {
                return Err(format!("{flag} takes no value"));
            }
            "--json" => {
                json = true;
                continue;
            }
            "--headphones" => {
                headphones = true;
                continue;
            }
            _ => {}
        }
        let value = match inline {
            Some(value) => value,
            None => remaining
                .next()
                .cloned()
                .ok_or_else(|| format!("{flag} needs a value"))?,
        };
        match flag {
            "--directory" => directory = PathBuf::from(value),
            "--add" => once(&mut add, flag, value)?,
            "--bless" => once(&mut bless, flag, value)?,
            "--remove" => once(&mut remove, flag, value)?,
            "--mode" => once(&mut mode, flag, value)?,
            "--name" => once(&mut name, flag, value)?,
            "--reason" => once(&mut reason, flag, value)?,
            "--seconds" => once(&mut seconds, flag, number(flag, &value)?)?,
            "--start" => once(&mut start, flag, number(flag, &value)?)?,
            "--weather-speed" => once(&mut weather_speed, flag, number(flag, &value)?)?,
            other => return Err(format!("unknown option {other}")),
        }
    }

    let actions = [add.is_some(), bless.is_some(), remove.is_some()];
    if actions.into_iter().filter(|given| *given).count() > 1 {
        return Err("one of --add, --bless and --remove at a time".into());
    }
    let adding = [
        (headphones, "--headphones"),
        (mode.is_some(), "--mode"),
        (seconds.is_some(), "--seconds"),
        (start.is_some(), "--start"),
        (weather_speed.is_some(), "--weather-speed"),
        (name.is_some(), "--name"),
    ];
    let action = if let Some(scene) = add {
        if !names.is_empty() || json {
            return Err("--add takes the scene, and no name or --json".into());
        }
        if headphones && mode.is_some() {
            return Err("--headphones or --mode, not both".into());
        }
        let reason = reason.ok_or("--add needs --reason: why is this recorded?")?;
        let output = match (headphones, mode) {
            (true, _) => "headphones".to_owned(),
            (false, Some(mode)) => {
                parse_output(&mode)?;
                mode
            }
            (false, None) => "scene".to_owned(),
        };
        let stem = std::path::Path::new(&scene)
            .file_stem()
            .and_then(|stem| stem.to_str())
            .ok_or_else(|| format!("`{scene}` is not a scene file"))?
            .to_owned();
        let name = name.unwrap_or_else(|| match output.as_str() {
            "headphones" => stem,
            "scene" => format!("{stem}-speakers"),
            mode => format!("{stem}-{mode}"),
        });
        check_name(&name)?;
        Action::Add(Add {
            scene,
            output,
            seconds: seconds.unwrap_or(DEFAULT_SECONDS),
            start_seconds: start.unwrap_or(0.0),
            weather_speed: weather_speed.unwrap_or(1.0),
            name,
            reason,
        })
    } else {
        if let Some((_, flag)) = adding.into_iter().find(|(given, _)| *given) {
            return Err(format!("{flag} goes with --add"));
        }
        if let Some(target) = bless {
            if !names.is_empty() || json {
                return Err("--bless takes one name, or `all`, and no --json".into());
            }
            let reason = reason.ok_or("--bless needs --reason: why is this recorded?")?;
            let name = if target == "all" {
                None
            } else {
                check_name(&target)?;
                Some(target)
            };
            Action::Bless { name, reason }
        } else if let Some(target) = remove {
            if !names.is_empty() || json || reason.is_some() {
                return Err("--remove takes one name, and nothing else".into());
            }
            check_name(&target)?;
            Action::Remove(target)
        } else {
            if reason.is_some() {
                return Err("--reason goes with --add or --bless".into());
            }
            Action::Check { names, json }
        }
    };
    Ok(Arguments { directory, action })
}

/// Set `slot` to `value`, once.
fn once<T>(slot: &mut Option<T>, flag: &str, value: T) -> Result<(), String> {
    if slot.replace(value).is_some() {
        return Err(format!("{flag} given twice"));
    }
    Ok(())
}

fn number(flag: &str, value: &str) -> Result<f64, String> {
    value
        .parse::<f64>()
        .ok()
        .filter(|number| number.is_finite())
        .ok_or_else(|| format!("{flag} `{value}` is not a number"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arguments(text: &str) -> Result<Arguments, String> {
        parse(
            &text
                .split_whitespace()
                .map(str::to_owned)
                .collect::<Vec<_>>(),
        )
    }

    #[test]
    fn with_no_option_it_checks_all_or_the_goldens_named() {
        let all = arguments("").expect("reads");
        assert_eq!(all.directory, PathBuf::from("goldens"));
        assert_eq!(
            all.action,
            Action::Check {
                names: vec![],
                json: false
            }
        );
        assert_eq!(
            arguments("frog meadow --json --directory=/tmp/g")
                .expect("reads")
                .action,
            Action::Check {
                names: vec!["frog".into(), "meadow".into()],
                json: true
            }
        );
    }

    #[test]
    fn add_names_the_golden_after_the_scene_and_its_output() {
        let add = |text: &str| match arguments(text).expect("reads").action {
            Action::Add(add) => add,
            other => panic!("{other:?}"),
        };
        let headphones = add("--add scenes/frog.yaml --headphones --reason first");
        assert_eq!(headphones.name, "frog");
        assert_eq!(headphones.output, "headphones");
        assert_eq!((headphones.seconds, headphones.weather_speed), (30.0, 1.0));
        assert_eq!(
            add("--add scenes/frog.yaml --reason first").name,
            "frog-speakers"
        );
        let dbap = add("--add scenes/passing-storm.yaml --mode dbap --seconds 20 --weather-speed 60 --reason r");
        assert_eq!(
            (dbap.name.as_str(), dbap.output.as_str()),
            ("passing-storm-dbap", "dbap")
        );
        assert_eq!((dbap.seconds, dbap.weather_speed), (20.0, 60.0));
        assert_eq!(
            add("--add scenes/frog.yaml --headphones --name frog-short --start 4 --reason r").name,
            "frog-short"
        );
    }

    #[test]
    fn a_reason_is_required_to_add_or_bless() {
        assert!(arguments("--add scenes/frog.yaml").is_err());
        assert!(arguments("--bless frog").is_err());
        assert_eq!(
            arguments("--bless all --reason tuned")
                .expect("reads")
                .action,
            Action::Bless {
                name: None,
                reason: "tuned".into()
            }
        );
        assert_eq!(
            arguments("--remove frog").expect("reads").action,
            Action::Remove("frog".into())
        );
    }

    #[test]
    fn options_that_do_not_go_together_are_refused() {
        for text in [
            "--add a.yaml --headphones --mode vbap --reason r",
            "--add a.yaml --mode stereo --reason r",
            "--add a.yaml --seconds loud --reason r",
            "--add a.yaml --reason r --reason s",
            "--add a.yaml --bless frog --reason r",
            "--add a.yaml frog --reason r",
            "--headphones",
            "--reason because",
            "--bless ../x --reason r",
            "--bless frog --json --reason r",
            "--remove frog --reason r",
            "--add a.yaml --name a/b --reason r",
            "--loud",
            "--directory",
        ] {
            assert!(arguments(text).is_err(), "{text}");
        }
    }
}
