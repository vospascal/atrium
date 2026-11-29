//! The headless session a run steps: the engine, time moving on in blocks,
//! and the frames it rendered.

use std::sync::Arc;

use atrium::config::SceneConfig;
use atrium::offline::{RenderFacts, RenderSettings, Rendered};
use atrium_session::{Command, Engine, EngineError};

/// The stepped session `settings` describe, playing `scene_path` and ready
/// for its first block: the output and seed applied to the scene
/// (`RenderSettings::prepare_scene`), then what the options ask of a session
/// before it plays (the weather's speed, the start, the probe) as commands.
/// The one place a stepped render is made ready, for `run` and for `goldens`,
/// so a golden and a render are the same thing.
pub(crate) fn open(
    scene_path: &str,
    settings: &RenderSettings,
) -> Result<(Arc<Engine>, RenderFacts), String> {
    let config = SceneConfig::load(scene_path).map_err(|error| error.to_string())?;
    let (config, facts) = settings.prepare_scene(config)?;
    let engine = Engine::stepped(config, settings.sample_rate, settings.block_frames)
        .map_err(|error| error.to_string())?;
    let channels = engine.frame_channels();
    if let Some(only) = settings.probe.only_channel {
        if only as usize >= channels {
            return Err(format!(
                "the probe's channel {only} is not one of this output's {channels}"
            ));
        }
    }
    let setup = |command: Command| {
        engine
            .execute(command)
            .map(|_| ())
            .map_err(|error| error.to_string())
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
    Ok((engine, facts))
}

/// `scene_path` rendered for `settings.seconds`, with no step: what
/// `atrium-cli run <scene> --seconds <n> --render` writes, as frames.
pub(crate) fn render(scene_path: &str, settings: &RenderSettings) -> Result<Rendered, String> {
    let (engine, facts) = open(scene_path, settings)?;
    let mut stepping = Stepping::new(
        engine,
        settings.sample_rate,
        settings.block_frames,
        settings.start,
        settings.turn_degrees_per_second,
        true,
    );
    let frames = (settings.seconds * settings.sample_rate as f64).round() as usize;
    stepping
        .advance(frames)
        .map_err(|error| error.to_string())?;
    let (samples, channels) = stepping.into_frames();
    Ok(Rendered::new(samples, channels, facts, settings.clone()))
}

/// A stepped engine and the time it has been moved on by.
pub(super) struct Stepping {
    engine: Arc<Engine>,
    sample_rate: u32,
    block_frames: usize,
    /// The head turning steadily (degrees per second, positive to the left),
    /// or 0.
    turn_degrees_per_second: f64,
    /// The scene's time (s) the turn is counted from, and the frames
    /// rendered since: the head's heading follows the scene's time, so a
    /// run from `--start` faces where a run from 0 faces at that moment.
    turn_origin_seconds: f64,
    since_origin: usize,
    /// What was rendered, if it is wanted.
    frames: Option<Vec<f32>>,
}

impl Stepping {
    /// `engine`, playing from `start` seconds into the scene, with its
    /// frames kept if `keep_frames`.
    pub(super) fn new(
        engine: Arc<Engine>,
        sample_rate: u32,
        block_frames: usize,
        start: f64,
        turn_degrees_per_second: f64,
        keep_frames: bool,
    ) -> Self {
        Self {
            engine,
            sample_rate,
            block_frames,
            turn_degrees_per_second,
            turn_origin_seconds: start,
            since_origin: 0,
            frames: keep_frames.then(Vec::new),
        }
    }

    /// The scene was moved to `seconds`: a steady turn goes on from there.
    pub(super) fn moved_to(&mut self, seconds: f64) {
        self.turn_origin_seconds = seconds;
        self.since_origin = 0;
    }

    /// Move time on `frames` frames, a block at a time. With a head turning,
    /// the head is turned to where it has got to before every block, as the
    /// render has always done it: a tracker's packet at the block's start.
    pub(super) fn advance(&mut self, frames: usize) -> Result<(), EngineError> {
        if self.turn_degrees_per_second == 0.0 {
            self.keep(self.engine.advance_frames(frames));
            self.since_origin += frames;
            return Ok(());
        }
        let mut advanced = 0;
        while advanced < frames {
            let block = self.block_frames.min(frames - advanced);
            let seconds =
                self.turn_origin_seconds + self.since_origin as f64 / self.sample_rate as f64;
            self.engine.execute(Command::ListenerHead {
                yaw_degrees: self.turn_degrees_per_second * seconds,
            })?;
            self.keep(self.engine.advance_frames(block));
            advanced += block;
            self.since_origin += block;
        }
        Ok(())
    }

    fn keep(&mut self, rendered: Vec<f32>) {
        if let Some(frames) = &mut self.frames {
            frames.extend_from_slice(&rendered);
        }
    }

    /// Everything rendered since the start, with its channels.
    pub(super) fn into_frames(self) -> (Vec<f32>, usize) {
        let channels = self.engine.frame_channels();
        (self.frames.unwrap_or_default(), channels)
    }
}
