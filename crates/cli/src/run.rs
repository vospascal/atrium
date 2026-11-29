//! `atrium-cli run`: a stepped session of a scene, taken step by step.
//!
//! The steps are read first and run after (`steps`), so one that is not
//! understood stops the run before it has done anything. What the session
//! renders is what the app would play, block for block (`session`); the
//! render is written as `atrium::offline` writes a render, with its sidecar
//! (`files`).

mod arguments;
mod files;
mod probe;
mod session;
mod steps;

use std::time::Instant;

use atrium::audio::wav::SampleFormat;
use atrium::config::SceneConfig;
use atrium::offline::{Output, Provenance, Rendered};
use atrium_session::{Command, Engine};
use serde_json::json;

use arguments::{parse, USAGE};
use session::Stepping;
use steps::{read_steps, Step};

/// The seconds a run that renders nothing carries in its settings, which
/// check that a render is of some length. Nothing reads them.
const NOTHING_RENDERED_SECONDS: f64 = 1.0;

/// A run stopped: at which step, or before the first, and why.
struct Failure {
    step: Option<usize>,
    reason: String,
}

impl Failure {
    fn before_the_steps(reason: impl ToString) -> Self {
        Self {
            step: None,
            reason: reason.to_string(),
        }
    }

    fn at(step: usize, reason: impl ToString) -> Self {
        Self {
            step: Some(step),
            reason: reason.to_string(),
        }
    }

    /// Say it: a JSON line on the standard output, where the steps' answers
    /// are, and words on the standard error.
    fn report(&self) {
        match self.step {
            Some(step) => {
                println!("{}", json!({ "error": self.reason, "step": step }));
                eprintln!("atrium-cli run: step {step}: {}", self.reason);
            }
            None => {
                println!("{}", json!({ "error": self.reason }));
                eprintln!("atrium-cli run: {}", self.reason);
            }
        }
    }
}

/// `atrium-cli run`: the arguments after the subcommand. The exit code.
pub fn main(arguments: &[String]) -> i32 {
    if arguments
        .iter()
        .any(|argument| argument == "--help" || argument == "-h")
    {
        print!("{USAGE}");
        return 0;
    }
    let arguments = match parse(arguments) {
        Ok(arguments) => arguments,
        Err(message) => {
            eprintln!("atrium-cli run: {message}\n\n{USAGE}");
            return 2;
        }
    };
    let sample_rate = arguments.settings.sample_rate;
    let steps = match read_steps(&arguments.steps, sample_rate) {
        Ok(steps) => steps,
        Err(misread) => {
            Failure::at(misread.step, misread.reason).report();
            return 2;
        }
    };
    let last_advance = arguments
        .seconds
        .map_or(0, |seconds| (seconds * sample_rate as f64).round() as usize);
    let total_frames = last_advance
        + steps
            .iter()
            .map(|step| match step {
                Step::Advance { frames } => *frames,
                _ => 0,
            })
            .sum::<usize>();
    if total_frames == 0 && arguments.render.is_some() {
        eprintln!(
            "atrium-cli run: nothing to render: advance time with --seconds or a script's \
             {{\"advance\": seconds}}\n\n{USAGE}"
        );
        return 2;
    }
    match execute(arguments, steps, last_advance, total_frames) {
        Ok(()) => 0,
        Err(failure) => {
            failure.report();
            1
        }
    }
}

/// Build the session and take the steps, then write what was asked of the
/// render. `total_frames` is all the steps and `--seconds` will advance.
fn execute(
    arguments: arguments::Arguments,
    steps: Vec<Step>,
    last_advance: usize,
    total_frames: usize,
) -> Result<(), Failure> {
    let arguments::Arguments {
        scene,
        mut settings,
        probe_text,
        format,
        render,
        normalise,
        analyse,
        save,
        ..
    } = arguments;
    settings.seconds = if total_frames > 0 {
        total_frames as f64 / settings.sample_rate as f64
    } else {
        NOTHING_RENDERED_SECONDS
    };
    let provenance = render
        .is_some()
        .then(|| Provenance::of(&scene))
        .transpose()
        .map_err(|error| Failure::before_the_steps(format!("{scene}: {error}")))?;
    eprintln!("Loading scene: {scene}");
    let config = SceneConfig::load(&scene).map_err(Failure::before_the_steps)?;
    let (config, facts) = settings
        .prepare_scene(config)
        .map_err(Failure::before_the_steps)?;

    let built_at = Instant::now();
    let engine = Engine::stepped(config, settings.sample_rate, settings.block_frames)
        .map_err(Failure::before_the_steps)?;
    let channels = engine.frame_channels();
    if let Some(only) = settings.probe.only_channel {
        if only as usize >= channels {
            return Err(Failure::before_the_steps(format!(
                "the probe's channel {only} is not one of this output's {channels}"
            )));
        }
    }
    // What the options ask of the session before its first block, as the
    // render has always set it up. Not steps: they are not numbered and say
    // nothing on the standard output.
    let setup = |command: Command| {
        engine
            .execute(command)
            .map(|_| ())
            .map_err(Failure::before_the_steps)
    };
    if settings.weather_speed != 1.0 {
        setup(Command::SceneWeatherSpeed {
            speed: settings.weather_speed as f32,
        })?;
    }
    if settings.start > 0.0 {
        setup(Command::TransportSeek {
            seconds: settings.start as f32,
        })?;
    }
    if !settings.probe.is_whole() {
        setup(Command::OutputProbe {
            probe: settings.probe.into(),
        })?;
    }
    let built_in = built_at.elapsed().as_secs_f64();
    let output_name = match settings.output {
        Output::Headphones => "headphones".to_owned(),
        Output::Scene | Output::Mode(_) => facts.render_mode.as_str().to_owned(),
    };
    eprintln!(
        "Session: {output_name}, seed {}, from {} s, {} Hz, {}-frame blocks",
        facts.seed, settings.start, settings.sample_rate, settings.block_frames
    );

    let mut stepping = Stepping::new(
        engine.clone(),
        settings.sample_rate,
        settings.block_frames,
        settings.start,
        settings.turn_degrees_per_second,
        render.is_some(),
    );
    let stepped_at = Instant::now();
    let mut taken = 0;
    for step in steps {
        taken += 1;
        match step {
            Step::Command(command) => {
                let moved_to = match &command {
                    Command::TransportSeek { seconds } => Some(f64::from(*seconds)),
                    _ => None,
                };
                let outcome = engine
                    .execute(command)
                    .map_err(|error| Failure::at(taken, error))?;
                if let Some(seconds) = moved_to {
                    stepping.moved_to(seconds);
                }
                println!("{}", to_line(&outcome, taken)?);
            }
            Step::Query(query) => {
                let answer = engine
                    .query(query)
                    .map_err(|error| Failure::at(taken, error))?;
                println!("{answer}");
            }
            Step::Advance { frames } => stepping
                .advance(frames)
                .map_err(|error| Failure::at(taken, error))?,
        }
    }
    if last_advance > 0 {
        stepping
            .advance(last_advance)
            .map_err(|error| Failure::at(taken + 1, error))?;
    }
    if let Some(path) = save {
        taken += 1;
        let outcome = engine
            .execute(Command::SceneSave {
                path: path.display().to_string(),
                title: String::new(),
            })
            .map_err(|error| Failure::at(taken, error))?;
        println!("{}", to_line(&outcome, taken)?);
        eprintln!("Saved {}", path.display());
    }
    if total_frames > 0 {
        let stepped_in = stepped_at.elapsed().as_secs_f64();
        eprintln!(
            "Built the scene in {built_in:.2} s; advanced {} s in {stepped_in:.2} s, {:.1}× real time",
            settings.seconds,
            settings.seconds / stepped_in.max(1e-9)
        );
    }

    let Some(requested) = render else {
        return Ok(());
    };
    let (frames, channels) = stepping.into_frames();
    let mut rendered = Rendered::new(frames, channels, facts, settings.clone());
    if let Some(peak_decibels) = normalise {
        rendered.normalise(peak_decibels);
    }
    let wav = requested.unwrap_or_else(|| {
        files::default_output(
            &scene,
            &output_name,
            rendered.seed(),
            &settings,
            probe_text.as_deref(),
            normalise.is_some(),
        )
    });
    let provenance = provenance.expect("a render has its provenance");
    files::write_and_report(
        &rendered,
        &provenance,
        &wav,
        format.unwrap_or(SampleFormat::Float32),
        normalise.is_some(),
    )
    .map_err(|error| Failure::before_the_steps(format!("{}: {error}", wav.display())))?;
    if analyse {
        analyse_render(&wav).map_err(Failure::before_the_steps)?;
    }
    Ok(())
}

/// The analysis of the render just written, as `atrium-cli analyse` makes it,
/// said on the standard error.
fn analyse_render(wav: &std::path::Path) -> Result<(), String> {
    crate::analyse::analyse_file(wav, &mut std::io::stderr()).map_err(|error| error.to_string())
}

/// What a command did, as the JSON line it is answered with.
fn to_line(outcome: &atrium_session::Outcome, step: usize) -> Result<String, Failure> {
    serde_json::to_string(outcome).map_err(|error| Failure::at(step, error))
}
