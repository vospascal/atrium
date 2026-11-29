//! `atrium-cli run`'s command line: the scene, how it is rendered, and the
//! steps to take, in the order they were given.

use std::path::PathBuf;

use atrium::audio::wav::SampleFormat;
use atrium::offline::{Output, RenderSettings};
use atrium_core::speaker::RenderMode;

use super::probe::parse_probe;

pub(super) const USAGE: &str = "\
usage: atrium-cli run <scene.yaml> [options]

A headless session of the scene, with no sound device: the same engine the
app plays, stepped by hand. It takes its steps in the order given, writes one
JSON line to the standard output for each command (what it did) and each query
(what it answered), and speaks to a person on the standard error. It stops at
the first step that fails: exit 1 and a line {\"error\": ..., \"step\": n}.
A step that is not understood, or any other usage error, exits 2 and takes no
step at all.

Steps (`atrium-cli commands` lists them, `atrium-cli describe <id>` shows one):
  --cmd 'id={json}'      send a command, such as 'sound.level={\"sound\":\"frogs\",\"level_db\":50}';
                         `id` alone for one with no parameters (repeatable)
  --query 'id={json}'    ask a query, such as 'scene.describe' (repeatable)
  --script <file.jsonl>  steps from a file, one JSON object per line:
                           {\"command\": \"sound.level\", \"params\": {...}}
                           {\"query\": \"scene.describe\"}
                           {\"advance\": 10}      time moves on 10 s; edits before it are
                                                heard from its next block
  --seconds <n>          advance n seconds after the last step (default 0: what a
                         script advanced is all there is)

What is rendered is everything advanced:
  --render[=<path>]      write it as a WAV and a JSON sidecar beside it (default
                         target/renders/<scene>-<output>-seed<seed>….wav)
  --format <f32|s16>     32-bit float (default) or 16-bit
  --normalise[=<dBFS>]   one gain on every channel so the loudest sample peaks
                         at -1 dBFS (or the level given); the gain is in the
                         sidecar. Without it the file is at the engine's own
                         level, often -50 dBFS or lower
  --analyse              analyse the render and print its summary (to stderr)
  --save <scene.yaml>    save the scene as it is after the steps (scene.save)

How the session is made:
  --start <seconds>      start this far into the scene, as the timeline seeks (default 0)
  --sample-rate <hz>     output rate (default 48000)
  --block <frames>       frames per engine call, as the audio callback (default 512)
  --headphones           binaural on two channels, whatever speakers the scene names
  --mode <name>          world_locked, vbap, hrtf, dbap or ambisonics on the scene's speakers
  --seed <n>             the session seed (default: the scene's seed:, else 1)
  --probe <list>         listen to parts alone, comma-separated:
                           direct, reflections, reverb, ambient   only these parts
                           none                                   no part at all
                           no-air-absorption, no-moving-air, no-ground-effect,
                           no-wall-colour, no-near-field, no-headphone-equalisation
                           channel=<L|R|C|LFE|Ls|Rs|index>         one channel alone
  --turn <deg/s>         the head turning steadily, positive to the left
  --weather-speed <n>    the weather this many times as fast (default 1)
";

/// Where `--normalise` puts the loudest sample when it names no level: just
/// under full scale, so a 16-bit file does not clip.
const NORMALISED_PEAK_DECIBELS: f64 = -1.0;

/// A step as the command line gave it, before it is read.
#[derive(Debug, PartialEq)]
pub(super) enum StepText {
    /// `--cmd`: `id` or `id={json}`.
    Command(String),
    /// `--query`: `id` or `id={json}`.
    Query(String),
    /// `--script`: a JSON lines file.
    Script(PathBuf),
}

/// What the command line asked for.
#[derive(Debug)]
pub(super) struct Arguments {
    pub(super) scene: String,
    /// How the session is made. Its `seconds` are set from the steps once
    /// they are read: what is advanced, which no option says.
    pub(super) settings: RenderSettings,
    pub(super) probe_text: Option<String>,
    /// The sample format, if `--format` named one.
    pub(super) format: Option<SampleFormat>,
    /// `--render`: `Some(None)` for the default path.
    pub(super) render: Option<Option<PathBuf>>,
    /// The peak (dBFS) `--normalise` brings the render to, if asked.
    pub(super) normalise: Option<f64>,
    pub(super) analyse: bool,
    pub(super) save: Option<PathBuf>,
    pub(super) steps: Vec<StepText>,
    /// `--seconds`: advanced after the last step.
    pub(super) seconds: Option<f64>,
}

pub(super) fn parse(arguments: &[String]) -> Result<Arguments, String> {
    let mut scene = None;
    let mut settings = RenderSettings::default();
    let mut probe_text = None;
    let mut format = None;
    let mut render = None;
    let mut normalise = None;
    let mut analyse = false;
    let mut save = None;
    let mut steps = Vec::new();
    let mut seconds = None;
    let mut headphones = false;
    let mut mode = None;

    let mut remaining = arguments.iter().peekable();
    while let Some(argument) = remaining.next() {
        if !argument.starts_with("--") {
            if scene.replace(argument.clone()).is_some() {
                return Err(format!("one scene only, and `{argument}` is a second"));
            }
            continue;
        }
        let (flag, inline) = match argument.split_once('=') {
            Some((flag, value)) => (flag, Some(value.to_owned())),
            None => (argument.as_str(), None),
        };
        match flag {
            "--headphones" | "--analyse" if inline.is_some() => {
                return Err(format!("{flag} takes no value"));
            }
            "--headphones" => {
                headphones = true;
                continue;
            }
            "--analyse" => {
                analyse = true;
                continue;
            }
            // Its level only with `=`, so `--normalise -3` is never misread.
            "--normalise" => {
                let peak: f64 = match inline {
                    Some(value) => number(flag, &value)?,
                    None => NORMALISED_PEAK_DECIBELS,
                };
                if !peak.is_finite() || peak > 0.0 {
                    return Err(format!(
                        "--normalise={peak} is not a peak at or below full scale; give 0 dBFS or less"
                    ));
                }
                normalise = Some(peak);
                continue;
            }
            // Its path after `=`, or as the next word when that is a .wav
            // file: a scene is never one, so it is never taken for it.
            "--render" => {
                let path = inline.or_else(|| {
                    remaining
                        .next_if(|next| {
                            !next.starts_with('-') && next.to_lowercase().ends_with(".wav")
                        })
                        .cloned()
                });
                render = Some(path.map(PathBuf::from));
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
            "--cmd" => steps.push(StepText::Command(value)),
            "--query" => steps.push(StepText::Query(value)),
            "--script" => steps.push(StepText::Script(PathBuf::from(value))),
            "--seconds" => {
                let value: f64 = number(flag, &value)?;
                if !(value.is_finite() && value >= 0.0) {
                    return Err(format!("--seconds {value} is not a time of 0 or more"));
                }
                seconds = Some(value);
            }
            "--save" => save = Some(PathBuf::from(value)),
            "--start" => settings.start = number(flag, &value)?,
            "--sample-rate" => settings.sample_rate = number(flag, &value)?,
            "--block" => settings.block_frames = number(flag, &value)?,
            "--mode" => {
                mode = Some(
                    RenderMode::ALL
                        .into_iter()
                        .find(|mode| mode.as_str() == value)
                        .ok_or_else(|| {
                            format!(
                                "--mode `{value}` is not one of world_locked, vbap, hrtf, dbap, ambisonics"
                            )
                        })?,
                )
            }
            "--seed" => settings.seed = Some(number(flag, &value)?),
            "--probe" => {
                settings.probe = parse_probe(&value)?;
                probe_text = Some(value);
            }
            "--turn" => settings.turn_degrees_per_second = number(flag, &value)?,
            "--weather-speed" => settings.weather_speed = number(flag, &value)?,
            "--format" => {
                format = Some(match value.as_str() {
                    "f32" => SampleFormat::Float32,
                    "s16" => SampleFormat::Pcm16,
                    other => return Err(format!("--format `{other}` is not f32 or s16")),
                })
            }
            other => return Err(format!("unknown option {other}")),
        }
    }
    settings.output = match (headphones, mode) {
        (true, Some(_)) => return Err("--headphones or --mode, not both".into()),
        (true, None) => Output::Headphones,
        (false, Some(mode)) => Output::Mode(mode),
        (false, None) => Output::Scene,
    };
    if render.is_none() {
        for (given, flag) in [
            (normalise.is_some(), "--normalise"),
            (format.is_some(), "--format"),
            (analyse, "--analyse"),
        ] {
            if given {
                return Err(format!("{flag} works on the render: add --render"));
            }
        }
    }
    Ok(Arguments {
        scene: scene.ok_or("which scene? give a scene file")?,
        settings,
        probe_text,
        format,
        render,
        normalise,
        analyse,
        save,
        steps,
        seconds,
    })
}

fn number<T: std::str::FromStr>(flag: &str, value: &str) -> Result<T, String> {
    value
        .parse()
        .map_err(|_| format!("{flag} `{value}` is not a number of the right kind"))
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
    fn options_are_read_with_a_space_or_an_equals_sign() {
        let read = arguments(
            "scenes/a.yaml --seconds 12.5 --start=20 --headphones --seed 7 --render --format s16 --turn -30",
        )
        .expect("reads");
        assert_eq!(read.scene, "scenes/a.yaml");
        assert_eq!(read.seconds, Some(12.5));
        assert_eq!(read.settings.start, 20.0);
        assert_eq!(read.settings.output, Output::Headphones);
        assert_eq!(read.settings.seed, Some(7));
        assert_eq!(read.settings.turn_degrees_per_second, -30.0);
        assert_eq!(read.format, Some(SampleFormat::Pcm16));
        assert_eq!(
            arguments("a.yaml --mode dbap")
                .expect("reads")
                .settings
                .output,
            Output::Mode(RenderMode::Dbap)
        );
        assert!(arguments("a.yaml --mode stereo").is_err());
        assert!(arguments("a.yaml --headphones --mode vbap").is_err());
        assert!(arguments("--seconds 3").is_err(), "no scene");
        assert!(arguments("a.yaml --seconds").is_err(), "no value");
        assert!(arguments("a.yaml --seconds -1").is_err());
        assert!(arguments("a.yaml --headphones=yes").is_err());
        assert!(arguments("a.yaml --loud").is_err());
    }

    #[test]
    fn normalise_takes_its_level_only_after_an_equals_sign() {
        assert_eq!(arguments("a.yaml").expect("reads").normalise, None);
        let plain = arguments("a.yaml --render --normalise --seconds 3").expect("reads");
        assert_eq!(plain.normalise, Some(NORMALISED_PEAK_DECIBELS));
        assert_eq!(plain.seconds, Some(3.0));
        assert_eq!(
            arguments("a.yaml --render --normalise=-6")
                .expect("reads")
                .normalise,
            Some(-6.0)
        );
        assert!(arguments("a.yaml --render --normalise=2").is_err());
        assert!(arguments("a.yaml --render --normalise=loud").is_err());
    }

    #[test]
    fn the_render_takes_a_path_only_when_it_is_one() {
        assert_eq!(arguments("a.yaml").expect("reads").render, None);
        assert_eq!(
            arguments("a.yaml --render").expect("reads").render,
            Some(None)
        );
        assert_eq!(
            arguments("a.yaml --render out/x.wav --seconds 3")
                .expect("reads")
                .render,
            Some(Some(PathBuf::from("out/x.wav")))
        );
        assert_eq!(
            arguments("a.yaml --render=out/x.wav")
                .expect("reads")
                .render,
            Some(Some(PathBuf::from("out/x.wav")))
        );
        // A scene after it is a scene, not its path.
        let read = arguments("--render a.yaml").expect("reads");
        assert_eq!((read.scene.as_str(), read.render), ("a.yaml", Some(None)));
        for flag in ["--normalise", "--format s16", "--analyse"] {
            assert!(arguments(&format!("a.yaml {flag}")).is_err(), "{flag}");
        }
    }

    #[test]
    fn steps_keep_the_order_they_were_given_in() {
        let read = arguments(
            "a.yaml --cmd sound.level={} --query scene.describe --script s.jsonl --cmd lab.replay",
        )
        .expect("reads");
        assert_eq!(
            read.steps,
            [
                StepText::Command("sound.level={}".into()),
                StepText::Query("scene.describe".into()),
                StepText::Script(PathBuf::from("s.jsonl")),
                StepText::Command("lab.replay".into()),
            ]
        );
    }
}
