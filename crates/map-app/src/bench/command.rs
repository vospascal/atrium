//! The bench's commands, read from the command line. Nothing here opens a window or a file.

use std::path::PathBuf;

use crate::bench::hitch::Hitch;
use crate::by_size::Quality;

use crate::debug_view::DebugView;
use crate::weather::{Moment, Pins};
use crate::wind::Wind;

pub const USAGE: &str = "\
bench commands (see the README, \"Shaders and the bench\"):
  atrium-map --bench [<scenario>]                  a scenario in a window; the shader's files are read from
                                                   the source folder and loaded again when one is saved
  atrium-map --bench-sheet <out.png> [<scenario>...]   every scenario (or those named) at its first time, with
                                                   its label and its sketch, as one picture or a few
                                                   (out-1.png ...); prints what each took
  atrium-map --bench-picture <scenario> <out.png> [--time <s>] [--size <w>x<h>] [--wind <speed>,<from>] [--weather <cover>[,<rain>]]
                                                   [--pin <name>=<value>[,...]] (any value of the weather)
                                                   [--debug depth|flow|kind|sea|wetness|filled|shelter|slope|phase|near|circle|occlusion|
                                                    dew|rain|puddles]
                                                   [--dof off|mild|tilt] [--ao on|off] [--hour <0 to 24>]
                                                   [--quality low|medium|high]
                                                   [--camera \"view=<east>,<north>,<metres> tilt=<degrees> turn=<degrees>\"]
                                                   one scenario as a picture of any size, at another hour or
                                                   from another camera if asked
  atrium-map --bench-day <scenario> <folder> [--day <seed>,<day>] [--hours <from>,<to>] [--time <s>] [--frames <n>] [--size <w>x<h>]
                                                   the whole day, or the hours asked for, passing over a scenario, its weather and light worked
                                                   out as the map's window does, as n pictures (300) to be shown 25 a
                                                   second: frame-0000.png ...; the scenario's own `weather-at:` day
                                                   unless one is given
  atrium-map --bench-profile [<scenario>...] [--size <w>x<h>] [--frames <n>] [--hour <0 to 24>]
                                                   [--quality low|medium|high] [--function <name>[,<name>...]] [--from-source]
                                                   what a frame of each costs, and each part of it (plants,
                                                   trees, their shadows, water, the passes over the frame):
                                                   the median of n frames (15), whole and without the part;
                                                   or what each function named of the water's or the plants'
                                                   shader costs, by a frame in which it does nothing. The
                                                   shaders as built, or as the source folder has them now
  atrium-map --bench-hitch <scenario>|dutch|chalk|cornish [--start <columns>x<rows>] [--hours <from>..<to>]
                                                   [--speed <hours of the day a second>] [--walk | --zoom] [--day <seed>,<day>]
                                                   [--size <w>x<h>]
                                                   the day's clock run fast over it without a window, and the
                                                   slowest frames of the frame's thread with what ran in them
  atrium-map --bench-check [<scenario>...] [--from-source]
                                                   draws each scenario at each of its times and compares it
                                                   with its approved picture; fails if one differs
  atrium-map --bench-approve <scenario>|all --reason \"why it is right\"
                                                   keeps the pictures as the approved ones, with the reason";

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Window {
        scenario: Option<String>,
    },
    Sheet {
        output: PathBuf,
        only: Vec<String>,
    },
    Picture {
        scenario: String,
        output: PathBuf,
        seconds: Option<f32>,
        size: (u32, u32),
        /// What is held of the weather instead of what the scenario says of it (`--wind`, `--weather`, `--pin`).
        pins: Box<Pins>,
        debug: DebugView,
        /// `None` keeps what the scenario says.
        passes: Option<crate::passes::Passes>,
        /// The hour and the camera to see it at instead of the scenario's (`Scenario::seen`).
        hour: Option<f64>,
        camera: Option<String>,
        quality: Option<Quality>,
    },
    /// A whole day passing over a scenario, a numbered picture a step.
    Day {
        scenario: String,
        folder: PathBuf,
        /// The seed and the day; the scenario's own `weather-at:` without.
        at: Option<Moment>,
        /// From which hour of it to which.
        hours: std::ops::Range<f64>,
        /// The world's time it begins at; the scenario's first without.
        seconds: Option<f32>,
        frames: u32,
        size: (u32, u32),
    },
    Profile {
        only: Vec<String>,
        size: (u32, u32),
        frames: usize,
        /// The hour of the light instead of each scenario's (`Scenario::seen`).
        hour: Option<f64>,
        /// The quality in place of each scenario's: `low` is what the window starts at.
        quality: Option<Quality>,
        /// The shader's functions to say the cost of, in place of the frame's parts.
        functions: Vec<String>,
        from_source: bool,
    },
    Hitch(Box<Hitch>),
    Check {
        only: Vec<String>,
        /// With the shaders as the source folder has them now, not as built.
        from_source: bool,
    },
    Approve {
        /// `None` is every scenario.
        scenario: Option<String>,
        reason: String,
    },
}

pub fn is_bench(first: Option<&str>) -> bool {
    first.is_some_and(|word| word.starts_with("--bench"))
}

/// The command, from the arguments the first of which begins `--bench`.
pub fn parse(arguments: impl IntoIterator<Item = String>) -> Result<Command, String> {
    let mut arguments = arguments.into_iter();
    let first = arguments.next().ok_or("no command")?;
    let rest: Vec<String> = arguments.collect();
    let fail = |why: String| format!("{why}\n\n{USAGE}");
    match first.as_str() {
        "--bench" => match rest.as_slice() {
            [] => Ok(Command::Window { scenario: None }),
            [name] if !name.starts_with("--") => Ok(Command::Window {
                scenario: Some(name.clone()),
            }),
            _ => Err(fail("--bench takes one scenario's name at most".into())),
        },
        "--bench-sheet" => {
            let (output, only) = rest
                .split_first()
                .ok_or_else(|| fail("--bench-sheet needs the picture to write".into()))?;
            if only.iter().any(|word| word.starts_with("--")) {
                return Err(fail(
                    "--bench-sheet takes a picture and scenario names".into(),
                ));
            }
            Ok(Command::Sheet {
                output: PathBuf::from(output),
                only: only.to_vec(),
            })
        }
        "--bench-profile" => {
            let (mut only, mut size, mut frames, mut hour) = (Vec::new(), (1440, 900), 15, None);
            let (mut functions, mut from_source, mut quality) = (Vec::new(), false, None);
            let mut words = rest.into_iter();
            while let Some(word) = words.next() {
                match word.as_str() {
                    "--size" => {
                        let text = words
                            .next()
                            .ok_or_else(|| fail("--size needs a value".into()))?;
                        size = size_of(&text).ok_or_else(|| {
                            fail(format!("--size wants <width>x<height>, not `{text}`"))
                        })?;
                    }
                    "--frames" => {
                        let text = words
                            .next()
                            .ok_or_else(|| fail("--frames needs a value".into()))?;
                        frames = text
                            .parse::<usize>()
                            .ok()
                            .filter(|frames| *frames > 0)
                            .ok_or_else(|| {
                                fail(format!("--frames wants a count from 1, not `{text}`"))
                            })?;
                    }
                    "--hour" => {
                        let text = words
                            .next()
                            .ok_or_else(|| fail("--hour needs a value".into()))?;
                        hour = Some(text.parse::<f64>().map_err(|_| {
                            fail(format!(
                                "--hour wants a number from 0 up to 24, not `{text}`"
                            ))
                        })?);
                    }
                    "--function" => {
                        let text = words
                            .next()
                            .ok_or_else(|| fail("--function needs a value".into()))?;
                        functions.extend(text.split(',').map(String::from));
                    }
                    "--quality" => {
                        let text = words
                            .next()
                            .ok_or_else(|| fail("--quality needs a value".into()))?;
                        quality = Some(quality_of(&text).map_err(fail)?);
                    }
                    "--from-source" => from_source = true,
                    other if other.starts_with("--") => {
                        return Err(fail(format!("unknown argument `{other}`")))
                    }
                    name => only.push(name.to_string()),
                }
            }
            Ok(Command::Profile {
                only,
                size,
                frames,
                hour,
                quality,
                functions,
                from_source,
            })
        }
        "--bench-hitch" => hitch_of(rest).map_err(fail),
        "--bench-check" => {
            let (options, only): (Vec<String>, Vec<String>) =
                rest.into_iter().partition(|word| word.starts_with("--"));
            if options.iter().any(|option| option != "--from-source") {
                return Err(fail(
                    "--bench-check takes scenario names and --from-source only".into(),
                ));
            }
            Ok(Command::Check {
                only,
                from_source: !options.is_empty(),
            })
        }
        "--bench-picture" => {
            let mut words = rest.into_iter();
            let scenario = words
                .next()
                .filter(|word| !word.starts_with("--"))
                .ok_or_else(|| {
                    fail("--bench-picture needs a scenario and a picture to write".into())
                })?;
            let output = words
                .next()
                .filter(|word| !word.starts_with("--"))
                .ok_or_else(|| fail("--bench-picture needs a picture to write".into()))?;
            let (mut seconds, mut size, mut debug) = (None, (1440, 900), DebugView::Off);
            let mut passes: Option<crate::passes::Passes> = None;
            let (mut hour, mut camera, mut quality) = (None, None, None);
            let mut pins = Pins::default();
            while let Some(word) = words.next() {
                let mut value = |name: &str| {
                    words
                        .next()
                        .ok_or_else(|| fail(format!("{name} needs a value")))
                };
                match word.as_str() {
                    "--weather" => {
                        let sky = Pins::parse_sky(&value("--weather")?).map_err(fail)?;
                        pins = pins.under(&sky);
                    }
                    "--pin" => {
                        let held = Pins::parse(&value("--pin")?).map_err(fail)?;
                        pins = pins.under(&held);
                    }
                    "--time" => {
                        let text = value("--time")?;
                        seconds = Some(
                            text.parse::<f32>()
                                .ok()
                                .filter(|seconds| seconds.is_finite() && *seconds >= 0.0)
                                .ok_or_else(|| {
                                    fail(format!("--time wants seconds from 0, not `{text}`"))
                                })?,
                        );
                    }
                    "--size" => {
                        let text = value("--size")?;
                        size = size_of(&text).ok_or_else(|| {
                            fail(format!("--size wants <width>x<height>, not `{text}`"))
                        })?;
                    }
                    "--wind" => {
                        pins = pins.with_wind(Wind::parse(&value("--wind")?).map_err(fail)?);
                    }
                    "--hour" => {
                        let text = value("--hour")?;
                        hour = Some(text.parse::<f64>().map_err(|_| {
                            fail(format!(
                                "--hour wants a number from 0 up to 24, not `{text}`"
                            ))
                        })?);
                    }
                    "--camera" => camera = Some(value("--camera")?),
                    "--quality" => {
                        quality = Some(quality_of(&value("--quality")?).map_err(fail)?);
                    }
                    "--debug" => {
                        let text = value("--debug")?;
                        debug = DebugView::from_name(&text).ok_or_else(|| {
                            fail(format!(
                                "--debug is one of {}, not `{text}`",
                                DebugView::names()
                            ))
                        })?;
                    }
                    "--dof" => {
                        let text = value("--dof")?;
                        let mode =
                            crate::passes::DepthOfField::from_name(&text).ok_or_else(|| {
                                fail(format!(
                                    "--dof is one of {}, not `{text}`",
                                    crate::passes::DepthOfField::names()
                                ))
                            })?;
                        passes.get_or_insert(crate::passes::Passes::NONE).dof = mode;
                    }
                    "--ao" => {
                        let on = match value("--ao")?.as_str() {
                            "on" => true,
                            "off" => false,
                            text => return Err(fail(format!("--ao is on or off, not `{text}`"))),
                        };
                        passes.get_or_insert(crate::passes::Passes::NONE).occlusion = on;
                    }
                    other => return Err(fail(format!("unknown argument `{other}`"))),
                }
            }
            Ok(Command::Picture {
                scenario,
                output: PathBuf::from(output),
                seconds,
                size,
                pins: Box::new(pins),
                debug,
                passes,
                hour,
                camera,
                quality,
            })
        }
        "--bench-day" => {
            let mut words = rest.into_iter();
            let mut name = |what: &str| {
                words
                    .next()
                    .filter(|word| !word.starts_with("--"))
                    .ok_or_else(|| fail(format!("--bench-day needs {what}")))
            };
            let scenario = name("a scenario")?;
            let folder = PathBuf::from(name("a folder to write in")?);
            let (mut at, mut frames, mut size) = (None, 300, (1280, 800));
            let (mut hours, mut seconds) = (0.0..24.0, None);
            while let Some(word) = words.next() {
                let text = words
                    .next()
                    .ok_or_else(|| fail(format!("{word} needs a value")))?;
                match word.as_str() {
                    "--day" => {
                        at = Some(Moment::parse(&format!("{text},0")).map_err(|_| {
                            fail(format!("--day wants <seed>,<day from 0>, not `{text}`"))
                        })?)
                    }
                    "--time" => {
                        seconds = Some(
                            text.parse::<f32>()
                                .ok()
                                .filter(|seconds| *seconds >= 0.0)
                                .ok_or_else(|| {
                                    fail(format!("--time wants seconds from 0, not `{text}`"))
                                })?,
                        )
                    }
                    "--hours" => {
                        hours = text
                            .split_once(',')
                            .and_then(|(from, to)| {
                                Some(from.parse::<f64>().ok()?..to.parse::<f64>().ok()?)
                            })
                            .filter(|hours| {
                                hours.start >= 0.0 && hours.end <= 24.0 && !hours.is_empty()
                            })
                            .ok_or_else(|| {
                                fail(format!(
                                    "--hours wants <from>,<to> in the day, not `{text}`"
                                ))
                            })?
                    }
                    "--frames" => {
                        frames = text
                            .parse::<u32>()
                            .ok()
                            .filter(|frames| (1..=9999).contains(frames))
                            .ok_or_else(|| {
                                fail(format!(
                                    "--frames wants a count from 1 to 9999, not `{text}`"
                                ))
                            })?
                    }
                    "--size" => {
                        size = size_of(&text).ok_or_else(|| {
                            fail(format!("--size wants <width>x<height>, not `{text}`"))
                        })?
                    }
                    other => return Err(fail(format!("unknown argument `{other}`"))),
                }
            }
            Ok(Command::Day {
                scenario,
                folder,
                at,
                hours,
                seconds,
                frames,
                size,
            })
        }
        "--bench-approve" => {
            let mut words = rest.into_iter();
            let name = words
                .next()
                .filter(|word| !word.starts_with("--"))
                .ok_or_else(|| fail("--bench-approve needs a scenario's name or `all`".into()))?;
            let mut reason = None;
            while let Some(word) = words.next() {
                match word.as_str() {
                    "--reason" => {
                        reason = Some(
                            words
                                .next()
                                .ok_or_else(|| fail("--reason needs the words".into()))?,
                        );
                    }
                    other => return Err(fail(format!("unknown argument `{other}`"))),
                }
            }
            let reason = reason
                .filter(|reason| !reason.trim().is_empty())
                .ok_or_else(|| {
                    fail("approving a picture wants a reason: --reason \"why it is right\"".into())
                })?;
            Ok(Command::Approve {
                scenario: (name != "all").then_some(name),
                reason,
            })
        }
        "--bench-help" => Err(USAGE.into()),
        other => Err(fail(format!("`{other}` is not a bench command"))),
    }
}

fn quality_of(name: &str) -> Result<Quality, String> {
    Quality::from_name(name)
        .ok_or_else(|| format!("--quality is one of {}, not `{name}`", Quality::names()))
}

/// `--bench-hitch`'s words.
fn hitch_of(rest: Vec<String>) -> Result<Command, String> {
    let mut words = rest.into_iter();
    let target = words
        .next()
        .filter(|word| !word.starts_with("--"))
        .ok_or("--bench-hitch needs a scenario or a coast")?;
    let mut hitch = Hitch {
        target,
        start: crate::command_line::DEFAULT_START,
        hours: [0.0, 24.0],
        speed: 1.0,
        walk: false,
        zoom: false,
        day: None,
        size: (1440, 900),
    };
    while let Some(word) = words.next() {
        if word == "--walk" {
            hitch.walk = true;
            continue;
        }
        if word == "--zoom" {
            hitch.zoom = true;
            continue;
        }
        let text = words.next().ok_or(format!("{word} needs a value"))?;
        match word.as_str() {
            "--start" => {
                let (columns, rows) = size_of(&text)
                    .ok_or(format!("--start wants <columns>x<rows>, not `{text}`"))?;
                hitch.start = (columns as usize, rows as usize);
            }
            "--hours" => {
                hitch.hours = text
                    .split_once("..")
                    .and_then(|(from, to)| Some([from.parse().ok()?, to.parse().ok()?]))
                    .filter(|[from, to]| 0.0 <= *from && from < to && *to <= 48.0)
                    .ok_or(format!("--hours wants <from>..<to>, not `{text}`"))?;
            }
            "--speed" => {
                hitch.speed = text
                    .parse::<f64>()
                    .ok()
                    .filter(|speed| speed.is_finite() && *speed > 0.0)
                    .ok_or(format!("--speed wants hours a second, not `{text}`"))?;
            }
            "--day" => {
                hitch.day = Some(
                    Moment::parse(&format!("{text},0"))
                        .map_err(|_| format!("--day wants <seed>,<day from 0>, not `{text}`"))?,
                );
            }
            "--size" => {
                hitch.size =
                    size_of(&text).ok_or(format!("--size wants <width>x<height>, not `{text}`"))?;
            }
            other => return Err(format!("unknown argument `{other}`")),
        }
    }
    Ok(Command::Hitch(Box::new(hitch)))
}

/// `<width>x<height>`, both from 1.
fn size_of(text: &str) -> Option<(u32, u32)> {
    let (width, height) = text.split_once('x')?;
    Some((width.parse::<u32>().ok()?, height.parse::<u32>().ok()?))
        .filter(|(width, height)| *width > 0 && *height > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &str) -> Vec<String> {
        text.split_whitespace().map(str::to_string).collect()
    }

    #[test]
    fn every_bench_command_reads() {
        assert_eq!(
            parse(words("--bench")).unwrap(),
            Command::Window { scenario: None }
        );
        assert_eq!(
            parse(words("--bench sea")).unwrap(),
            Command::Window {
                scenario: Some("sea".into())
            }
        );
        assert_eq!(
            parse(words("--bench-sheet out.png a b")).unwrap(),
            Command::Sheet {
                output: "out.png".into(),
                only: vec!["a".into(), "b".into()]
            }
        );
        assert_eq!(
            parse(words(
                "--bench-profile a b --size 2880x1800 --frames 9 --hour 19 --quality low --function swell,marks --from-source"
            ))
            .unwrap(),
            Command::Profile {
                only: vec!["a".into(), "b".into()],
                size: (2880, 1800),
                frames: 9,
                hour: Some(19.0),
                quality: Some(Quality::Low),
                functions: vec!["swell".into(), "marks".into()],
                from_source: true,
            }
        );
        assert_eq!(
            parse(words("--bench-check")).unwrap(),
            Command::Check {
                only: vec![],
                from_source: false
            }
        );
        assert_eq!(
            parse(words(
                "--bench-picture sea o.png --time 1.5 --size 800x500 --wind 8,225"
            ))
            .unwrap(),
            Command::Picture {
                scenario: "sea".into(),
                output: "o.png".into(),
                seconds: Some(1.5),
                size: (800, 500),
                pins: Box::new(Pins::default().with_wind(Wind::new(8.0, 225.0).unwrap())),
                debug: DebugView::Off,
                passes: None,
                hour: None,
                camera: None,
                quality: None,
            }
        );
        let mut asked = words("--bench-picture sea o.png --hour 19 --camera");
        asked.push("view=1,2,300 tilt=40 turn=10".into());
        let Ok(Command::Picture { hour, camera, .. }) = parse(asked) else {
            panic!("a picture at an hour, from a camera");
        };
        assert_eq!(
            (hour, camera.as_deref()),
            (Some(19.0), Some("view=1,2,300 tilt=40 turn=10"))
        );
        let Ok(Command::Picture { debug, .. }) =
            parse(words("--bench-picture sea o.png --debug flow"))
        else {
            panic!("a picture");
        };
        assert_eq!(debug, DebugView::Flow);
        assert!(parse(words("--bench-picture sea o.png --debug smoke")).is_err());
    }

    #[test]
    fn approving_wants_a_scenario_or_all_and_a_reason() {
        let approve = ["--bench-approve", "sea", "--reason", "the surf is wider"].map(String::from);
        assert_eq!(
            parse(approve).unwrap(),
            Command::Approve {
                scenario: Some("sea".into()),
                reason: "the surf is wider".into()
            }
        );
        let all = ["--bench-approve", "all", "--reason", "new look"].map(String::from);
        assert!(matches!(
            parse(all).unwrap(),
            Command::Approve { scenario: None, .. }
        ));
        assert!(parse(words("--bench-approve sea"))
            .unwrap_err()
            .contains("reason"));
        assert!(parse(words("--bench-approve"))
            .unwrap_err()
            .contains("scenario"));
        let empty = ["--bench-approve", "sea", "--reason", "  "].map(String::from);
        assert!(parse(empty).unwrap_err().contains("reason"));
    }

    #[test]
    fn mistakes_say_what_is_wrong_and_the_usage() {
        for (line, says) in [
            ("--bench a b", "at most"),
            ("--bench-sheet", "picture to write"),
            ("--bench-picture sea", "picture to write"),
            ("--bench-picture sea o.png --time soon", "seconds"),
            ("--bench-picture sea o.png --size big", "<width>x<height>"),
            ("--bench-picture sea o.png --wind", "needs a value"),
            ("--bench-nonsense", "not a bench command"),
        ] {
            let error = parse(words(line)).unwrap_err();
            assert!(error.contains(says), "{line}: {error}");
            assert!(error.contains("bench commands"), "{line}");
        }
    }

    #[test]
    fn only_words_that_begin_bench_are_the_benchs() {
        assert!(is_bench(Some("--bench-sheet")));
        assert!(!is_bench(Some("--picture")));
        assert!(!is_bench(None));
    }
}
