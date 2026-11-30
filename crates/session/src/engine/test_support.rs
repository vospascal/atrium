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
    let document = SceneConfig::load(path).expect("scene should load");
    Engine::stepped(document, SAMPLE_RATE, BLOCK_FRAMES).expect("scene should play")
}

/// `document` playing with no device.
pub(crate) fn stepped_from(document: SceneConfig) -> Arc<Engine> {
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .expect("repository root");
    Engine::stepped(document, SAMPLE_RATE, BLOCK_FRAMES).expect("it plays")
}

/// An empty scene of `kind` playing with no device, with no file yet, as
/// `Engine::new_scene` starts one.
pub(crate) fn stepped_scene(kind: SceneKind) -> Arc<Engine> {
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .expect("repository root");
    Engine::stepped(SceneConfig::empty(kind.into()), SAMPLE_RATE, BLOCK_FRAMES).expect("it plays")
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

/// Undo the scene's last step; whether there was one. With none the
/// command is refused, which reads as no.
pub(crate) fn undo(engine: &Engine) -> bool {
    travel(
        engine,
        Command::EditUndo {
            document: Document::Scene,
        },
    )
}

/// Redo the scene's last undone step; whether there was one.
pub(crate) fn redo(engine: &Engine) -> bool {
    travel(
        engine,
        Command::EditRedo {
            document: Document::Scene,
        },
    )
}

/// Whether an undo or a redo went anywhere: a refusal is a step that is not
/// there, and any other failure is a bug.
pub(crate) fn travel(engine: &Engine, command: Command) -> bool {
    match engine.execute(command.clone()) {
        Ok(outcome) => outcome.changed,
        Err(crate::EngineError::Refused(_)) => false,
        Err(error) => panic!("{command:?} failed: {error}"),
    }
}

/// What the scene is: its document and what is described of it, to compare
/// before and after.
pub(crate) fn scene_state(engine: &Engine) -> (super::undo::Version, crate::api::SceneDescription) {
    let scene = super::lock(&engine.scene);
    (super::undo::Version::of(&scene), scene.description.clone())
}

/// Hold `command`, which the engine's state refuses, to what `check` promises:
/// it says the command is disabled, with the reason `execute` then refuses
/// with word for word, and neither changes the scene. Returns the reason.
pub(crate) fn refused_alike(engine: &Engine, command: Command) -> String {
    let before = scene_state(engine);
    let availability = engine.check(&command);
    assert_eq!(
        scene_state(engine),
        before,
        "{command:?}: check changed the scene"
    );
    assert!(!availability.enabled, "{command:?} should be disabled");
    let refusal = engine
        .execute(command.clone())
        .expect_err("a disabled command is refused");
    assert_eq!(
        availability.reason.as_deref(),
        Some(refusal.to_string().as_str()),
        "{command:?}: check and execute gave different reasons"
    );
    assert_eq!(
        scene_state(engine),
        before,
        "{command:?}: the refusal changed the scene"
    );
    refusal.to_string()
}

/// Move a stepped engine on `seconds`, discarding what it rendered.
pub(crate) fn play_for(engine: &Engine, seconds: f64) {
    engine.advance(seconds);
}

/// The newest telemetry for which `ready` holds, among frames the audio thread
/// took after this call began (telemetry is the newest value, so a frame from
/// before an edit would otherwise answer for it), a block at a time for up to
/// two seconds of the scene's time. A device engine is polled on the wall
/// clock instead.
pub(crate) fn telemetry_when(engine: &Engine, ready: impl Fn(&Telemetry) -> bool) -> Telemetry {
    let newest_clock = || {
        super::lock(&engine.telemetry)
            .newest()
            .map(|frame| frame.clock_samples)
    };
    let before = newest_clock();
    let fresh_and_ready = || {
        if newest_clock() > before {
            engine
                .latest_telemetry()
                .filter(|telemetry| ready(telemetry))
        } else {
            None
        }
    };
    match engine.driving {
        Driving::Device => {
            let deadline = Instant::now() + Duration::from_secs(2);
            loop {
                if let Some(telemetry) = fresh_and_ready() {
                    return telemetry;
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
                if let Some(telemetry) = fresh_and_ready() {
                    return telemetry;
                }
            }
            panic!("the engine never reported it in two seconds of its time");
        }
    }
}
