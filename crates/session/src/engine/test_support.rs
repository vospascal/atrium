//! What the engine's tests share. Engines here are stepped: they open no
//! sound device, and time moves only when a test advances it.

use std::sync::Arc;
use std::time::{Duration, Instant};

use atrium::config::SceneConfig;

use super::{Driving, Engine};
use crate::api::{SceneKind, Telemetry};
use crate::command::{Command, Document, Outcome};

/// The rate every stepped test engine renders at (Hz).
pub(crate) const SAMPLE_RATE: u32 = 48_000;

/// One audio callback's frames, as the engine renders them: a stepped test
/// that waits for something moves time on by this much at a time.
pub(crate) const BLOCK_FRAMES: usize = 512;

/// One block of time (s): what a stepped test moves on by between two
/// edits, so the audio thread has taken the first before the second is sent.
pub(crate) const BLOCK_SECONDS: f64 = BLOCK_FRAMES as f64 / SAMPLE_RATE as f64;

/// The scene at `path` (from the repository root) playing with no device.
pub(crate) fn stepped(path: &str) -> Arc<Engine> {
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .expect("repository root");
    Engine::stepped(path.into(), SAMPLE_RATE).expect("scene should play")
}

/// `document` playing with no device.
pub(crate) fn stepped_from(document: SceneConfig) -> Arc<Engine> {
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .expect("repository root");
    Engine::start(
        document,
        Driving::Stepped {
            sample_rate: SAMPLE_RATE,
        },
    )
    .expect("it plays")
}

/// An empty scene of `kind` playing with no device, with no file yet, as
/// `Engine::new_scene` starts one.
pub(crate) fn stepped_scene(kind: SceneKind) -> Arc<Engine> {
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .expect("repository root");
    Engine::start(
        SceneConfig::empty(kind.into()),
        Driving::Stepped {
            sample_rate: SAMPLE_RATE,
        },
    )
    .expect("it plays")
}

/// Execute `command`, which a test expects to succeed.
pub(crate) fn run(engine: &Engine, command: Command) -> Outcome {
    engine
        .execute(command.clone())
        .unwrap_or_else(|error| panic!("{command:?} failed: {error}"))
}

/// Set the volume to nothing: a test that listens to numbers, not sound.
pub(crate) fn quiet(engine: &Engine) {
    run(engine, Command::OutputVolume { volume: 0.0 });
}

/// Undo the scene's last step; whether there was one.
pub(crate) fn undo(engine: &Engine) -> bool {
    run(
        engine,
        Command::EditUndo {
            document: Document::Scene,
        },
    )
    .changed
}

/// Redo the scene's last undone step; whether there was one.
pub(crate) fn redo(engine: &Engine) -> bool {
    run(
        engine,
        Command::EditRedo {
            document: Document::Scene,
        },
    )
    .changed
}

/// Move a stepped engine on `seconds`, discarding what it rendered.
pub(crate) fn play_for(engine: &Engine, seconds: f64) {
    engine.advance(seconds);
}

/// The newest telemetry for which `ready` holds, a block at a time for up to
/// two seconds of the scene's time. A device engine is polled on the wall
/// clock instead.
pub(crate) fn telemetry_when(engine: &Engine, ready: impl Fn(&Telemetry) -> bool) -> Telemetry {
    match engine.driving {
        Driving::Device => {
            let deadline = Instant::now() + Duration::from_secs(2);
            loop {
                if let Some(telemetry) = engine.latest_telemetry() {
                    if ready(&telemetry) {
                        return telemetry;
                    }
                }
                assert!(Instant::now() < deadline, "the engine never reported it");
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        Driving::Stepped { .. } => {
            let block_seconds = BLOCK_SECONDS;
            let blocks = (2.0 / block_seconds) as usize;
            for _ in 0..blocks {
                engine.advance(block_seconds);
                if let Some(telemetry) = engine.latest_telemetry() {
                    if ready(&telemetry) {
                        return telemetry;
                    }
                }
            }
            panic!("the engine never reported it in two seconds of its time");
        }
    }
}
