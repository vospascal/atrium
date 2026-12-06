//! What `Engine::execute` promises across every command: each command's
//! name and outcome, merging, unsaved, a panic put back, and that no
//! parameter breaks it.

use std::sync::Arc;

use atrium::config::SceneConfig;
use atrium_world::EntityId;

use crate::api::{Band, SceneDescription, Story, Weather};
use crate::engine::lab::records::{LabCandidate, LabFader, LabLayer, LabPassage};
use crate::engine::test_support::{
    play_for, quiet, redo, refused_alike, run, scene_state, stepped, stepped_scene, travel, undo,
    BLOCK_SECONDS,
};
use crate::engine::undo::Version;
use crate::engine::Engine;
use crate::listening_setup::SpeakerChannel;
use crate::output::{ChannelMode, Output, RenderMode};
use crate::{Command, Document, EngineError, Position, SceneKind};

fn at(x: f32, y: f32, z: f32) -> Position {
    Position { x, y, z }
}

/// A weather for the examples.
fn weather() -> Weather {
    let band = |low, high| Band { low, high };
    Weather {
        story: Story::Drifting,
        wind: band(0.1, 0.5),
        rain: band(0.0, 0.0),
        storm: band(0.0, 0.0),
        daylight: band(1.0, 1.0),
        wind_from: 200.0,
    }
}

/// One of every command, valid for a scene with the sound `sound`, its layer
/// `layer` and its take `take`. `position` numbers them by declaration, and
/// the match there has no catch-all, so a command added without an example
/// here does not pass `every_command_has_an_example`.
fn examples(sound: &str, layer: &str, take: &str) -> Vec<Command> {
    let sound = || sound.to_owned();
    let layer = || layer.to_owned();
    let place = Some("environments/cathedral.yaml".to_owned());
    vec![
        Command::TransportPause { paused: true },
        Command::TransportSeek { seconds: 12.5 },
        Command::TransportPlayInStep {
            anchor: sound(),
            sounds: vec![sound()],
        },
        Command::SceneKindSet {
            kind: SceneKind::Nature,
        },
        Command::ScenePlace { place },
        Command::SceneWeather { weather: weather() },
        Command::SceneWeatherSpeed { speed: 60.0 },
        Command::SceneAtmosphere {
            temperature_c: 12.0,
            humidity_pct: 70.0,
        },
        Command::SceneSave {
            path: scratch("example.yaml"),
            title: "Example".into(),
        },
        Command::SoundAdd {
            preset: "sources/creatures/cricket.yaml".into(),
            position: Some(at(1.0, 2.0, 0.0)),
        },
        Command::SoundDuplicate {
            sound: sound(),
            position: None,
        },
        Command::SoundIdentity {
            sound: sound(),
            name: "Pond".into(),
            color: Some("#336699".into()),
            group: Some("Creatures".into()),
        },
        Command::SoundRemove { sound: sound() },
        Command::SoundMute {
            sound: sound(),
            muted: true,
        },
        Command::SoundLevel {
            sound: sound(),
            level_db: 50.0,
        },
        Command::SoundPosition {
            sound: sound(),
            position: at(3.0, 4.0, 0.0),
        },
        Command::SoundBeam {
            sound: sound(),
            width: 120.0,
            behind: -20.0,
        },
        Command::SoundSize {
            sound: sound(),
            size: 0.4,
        },
        Command::SoundArc {
            sound: sound(),
            degrees: 90.0,
        },
        Command::SoundAmbient {
            sound: sound(),
            ambient: true,
        },
        Command::SoundFacing {
            sound: sound(),
            facing: at(0.0, 1.0, 0.0),
        },
        Command::LayerMix {
            sound: sound(),
            layer: layer(),
            level_db: -6.0,
            solo: false,
            mute: false,
        },
        Command::LayerPlace {
            sound: sound(),
            layer: layer(),
            place: Some(at(1.0, 0.0, 0.5)),
        },
        Command::LayerColor {
            sound: sound(),
            layer: layer(),
            color: Some("#4fc3f7".into()),
        },
        Command::SoundGap {
            sound: sound(),
            shortest: 1.0,
            longest: 4.0,
        },
        Command::SoundBout {
            sound: sound(),
            fewest: 1,
            most: 3,
        },
        Command::TakeChance {
            sound: sound(),
            take: take.into(),
            chance: 2.0,
        },
        Command::ListenerPosition {
            position: at(1.0, -1.0, 1.6),
        },
        Command::ListenerFacing {
            facing: at(1.0, 0.0, 0.0),
        },
        Command::ListenerHeadTracker { tracker: None },
        Command::ListenerHead { yaw_degrees: 30.0 },
        Command::ListenerHeadCentre,
        Command::OutputSelect {
            output: Output {
                render_mode: RenderMode::Hrtf,
                channel_mode: ChannelMode::Stereo,
            },
        },
        Command::OutputVolume { volume: 0.0 },
        Command::OutputCalibration {
            full_scale_db_spl: Some(80.0),
        },
        Command::OutputProbe {
            probe: atrium_core::probe::Probe::WHOLE.into(),
        },
        Command::OutputListen {
            setup: None,
            play_on: None,
        },
        Command::OutputTestSpeaker {
            channel: SpeakerChannel::Left,
        },
        Command::AuditionPreset { preset: None },
        Command::AuditionTake {
            sound: sound(),
            take: None,
        },
        Command::LabOpenRecording {
            file: "research papers/soft wind.mp3".into(),
        },
        Command::LabGeneratorRun { seed: 3 },
        Command::LabMarkPassage {
            passage: LabPassage {
                name: "Gust 1".into(),
                reference_from: 2.0,
                reference_to: 14.0,
                generator_cue: 30.0,
            },
        },
        Command::LabPlay { playing: false },
        Command::LabLooping { looping: true },
        Command::LabReplay,
        Command::LabHear {
            candidate: LabCandidate::Working,
        },
        Command::LabFaderSet {
            fader: LabFader {
                layer: LabLayer::Body,
                level_db: -2.0,
                solo: false,
                mute: false,
            },
        },
        Command::LabSettingSet {
            name: "move_rest".into(),
            value: 0.5,
        },
        Command::LabRunFreely { run_freely: false },
        Command::LabMatchLevels,
        Command::LabHoldLevelMatch { hold: true },
        Command::LabPinNote {
            text: "the air drops away".into(),
        },
        Command::LabQuestion {
            question: "Does the gust fade?".into(),
        },
        Command::LabVerdict {
            verdict: "better".into(),
        },
        Command::LabSave,
        Command::LabReopen,
        Command::EditUndo {
            document: Document::Scene,
        },
        Command::EditRedo {
            document: Document::Lab,
        },
    ]
}

/// Where a command sits in declaration order: a match with no catch-all, so
/// a new command cannot be left out of the examples unnoticed.
fn position(command: &Command) -> usize {
    match command {
        Command::TransportPause { .. } => 0,
        Command::TransportSeek { .. } => 1,
        Command::TransportPlayInStep { .. } => 2,
        Command::SceneKindSet { .. } => 3,
        Command::ScenePlace { .. } => 4,
        Command::SceneWeather { .. } => 5,
        Command::SceneWeatherSpeed { .. } => 6,
        Command::SceneAtmosphere { .. } => 7,
        Command::SceneSave { .. } => 8,
        Command::SoundAdd { .. } => 9,
        Command::SoundDuplicate { .. } => 10,
        Command::SoundIdentity { .. } => 11,
        Command::SoundRemove { .. } => 12,
        Command::SoundMute { .. } => 13,
        Command::SoundLevel { .. } => 14,
        Command::SoundPosition { .. } => 15,
        Command::SoundBeam { .. } => 16,
        Command::SoundSize { .. } => 17,
        Command::SoundArc { .. } => 18,
        Command::SoundAmbient { .. } => 19,
        Command::SoundFacing { .. } => 20,
        Command::LayerMix { .. } => 21,
        Command::LayerPlace { .. } => 22,
        Command::LayerColor { .. } => 23,
        Command::SoundGap { .. } => 24,
        Command::SoundBout { .. } => 25,
        Command::TakeChance { .. } => 26,
        Command::ListenerPosition { .. } => 27,
        Command::ListenerFacing { .. } => 28,
        Command::ListenerHeadTracker { .. } => 29,
        Command::ListenerHead { .. } => 30,
        Command::ListenerHeadCentre => 31,
        Command::OutputSelect { .. } => 32,
        Command::OutputVolume { .. } => 33,
        Command::OutputCalibration { .. } => 34,
        Command::OutputProbe { .. } => 35,
        Command::OutputListen { .. } => 36,
        Command::OutputTestSpeaker { .. } => 37,
        Command::AuditionPreset { .. } => 38,
        Command::AuditionTake { .. } => 39,
        Command::LabOpenRecording { .. } => 40,
        Command::LabGeneratorRun { .. } => 41,
        Command::LabMarkPassage { .. } => 42,
        Command::LabPlay { .. } => 43,
        Command::LabLooping { .. } => 44,
        Command::LabReplay => 45,
        Command::LabHear { .. } => 46,
        Command::LabFaderSet { .. } => 47,
        Command::LabSettingSet { .. } => 48,
        Command::LabRunFreely { .. } => 49,
        Command::LabMatchLevels => 50,
        Command::LabHoldLevelMatch { .. } => 51,
        Command::LabPinNote { .. } => 52,
        Command::LabQuestion { .. } => 53,
        Command::LabVerdict { .. } => 54,
        Command::LabSave => 55,
        Command::LabReopen => 56,
        Command::EditUndo { .. } => 57,
        Command::EditRedo { .. } => 58,
        // Not part of the app's surface: it exists to panic.
        Command::TestPanic { .. } => usize::MAX,
    }
}

fn scratch(name: &str) -> String {
    let directory = std::env::temp_dir().join(format!("atrium-commands-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("scratch directory");
    directory.join(name).to_str().expect("a path").to_owned()
}

/// The list `atrium-cli commands` prints holds exactly the commands the
/// examples hold. The examples are checked against `Command` by a `match`
/// with no catch-all, so a command added without being listed fails to
/// compile there and, if it were somehow left out of the schema the list is
/// made from, fails here.
#[test]
fn every_command_is_listed_and_nothing_else() {
    let mut known: Vec<String> = examples("frogs", "body", "croak")
        .iter()
        .filter(|command| position(command) != usize::MAX)
        .map(|command| {
            serde_json::to_value(command).expect("a command is JSON")["command"]
                .as_str()
                .expect("an id")
                .to_owned()
        })
        .collect();
    let mut listed: Vec<String> = crate::list_commands()
        .into_iter()
        .map(|command| command.id)
        .filter(|id| id != "test.panic")
        .collect();
    known.sort_unstable();
    listed.sort_unstable();
    assert_eq!(listed, known);
}

#[test]
fn every_command_has_an_example() {
    let all = examples("frogs", "body", "croak");
    let mut positions: Vec<usize> = all.iter().map(position).collect();
    positions.sort_unstable();
    assert_eq!(
        positions,
        (0..all.len()).collect::<Vec<_>>(),
        "every command is in the examples once, and the positions have no gap"
    );
}

/// Every command is plain data: it goes to JSON as `{"command": id,
/// "params": {...}}` and comes back equal, and no two have the same id.
#[test]
fn every_command_round_trips_through_json_with_its_own_id() {
    let mut ids = Vec::new();
    for command in examples("frogs", "body", "croak") {
        let json = serde_json::to_value(&command).expect("serialises");
        let id = json["command"].as_str().expect("an id").to_owned();
        let (area, thing) = id.split_once('.').expect("an id is <area>.<thing>");
        assert!(
            [area, thing].iter().all(|part| {
                !part.is_empty()
                    && part
                        .chars()
                        .all(|letter| letter.is_ascii_lowercase() || letter == '_')
            }),
            "{id} is dotted lower case"
        );
        let text = serde_json::to_string(&command).expect("serialises");
        let back: Command = serde_json::from_str(&text).expect("reads back");
        assert_eq!(back, command, "{text}");
        ids.push(id);
    }
    let mut unique = ids.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), ids.len(), "ids are unique: {ids:?}");
    assert_eq!(ids.len(), 59);

    assert_eq!(
        serde_json::to_string(&Command::SoundLevel {
            sound: "frog".into(),
            level_db: 50.0
        })
        .expect("serialises"),
        r#"{"command":"sound.level","params":{"sound":"frog","level_db":50.0}}"#
    );
    assert_eq!(
        serde_json::to_string(&Command::LabReplay).expect("serialises"),
        r#"{"command":"lab.replay"}"#
    );
    // What an agent writes: optional fields can be left out.
    let written: Command = serde_json::from_str(
        r#"{"command":"sound.add","params":{"preset":"sources/creatures/frog.yaml"}}"#,
    )
    .expect("reads");
    assert_eq!(
        written,
        Command::SoundAdd {
            preset: "sources/creatures/frog.yaml".into(),
            position: None
        }
    );
}

/// A command is named in the undo list, says whether it changed the scene,
/// and one that changed nothing leaves no step; what is never in a document
/// (a mute, the volume) is no step either.
#[test]
fn a_command_is_named_and_a_command_that_changes_nothing_leaves_no_step() {
    let engine = stepped("scenes/frog.yaml");
    quiet(&engine);
    let level = |level_db| Command::SoundLevel {
        sound: "frogs".into(),
        level_db,
    };
    let outcome = run(&engine, level(50.0));
    assert!(outcome.changed);
    assert_eq!(outcome.step.as_deref(), Some("Sound level · Frogs"));
    assert_eq!(outcome.created, None);

    let outcome = run(&engine, level(50.0));
    assert_eq!((outcome.changed, outcome.step), (false, None));
    let outcome = run(
        &engine,
        Command::SoundMute {
            sound: "frogs".into(),
            muted: true,
        },
    );
    assert_eq!((outcome.changed, outcome.step), (false, None));
    let outcome = run(&engine, Command::OutputVolume { volume: 0.5 });
    assert_eq!((outcome.changed, outcome.step), (false, None));
    assert_eq!(
        engine.history(Document::Scene).undoable,
        ["Sound level · Frogs"],
        "only the one change is a step"
    );
    assert!(engine.history(Document::Lab).undoable.is_empty());

    let outcome = run(
        &engine,
        Command::SoundSize {
            sound: "frogs".into(),
            size: 0.3,
        },
    );
    assert_eq!(outcome.step.as_deref(), Some("Sound size · Frogs"));
    let outcome = run(
        &engine,
        Command::EditUndo {
            document: Document::Scene,
        },
    );
    assert!(outcome.changed);
    assert_eq!(
        outcome.step.as_deref(),
        Some("Sound size · Frogs"),
        "the step taken back"
    );
    assert_eq!(
        engine.history(Document::Scene).redoable,
        ["Sound size · Frogs"]
    );
    let outcome = run(
        &engine,
        Command::EditRedo {
            document: Document::Scene,
        },
    );
    assert_eq!(outcome.step.as_deref(), Some("Sound size · Frogs"));
    run(
        &engine,
        Command::EditUndo {
            document: Document::Scene,
        },
    );
    run(
        &engine,
        Command::EditUndo {
            document: Document::Scene,
        },
    );
    assert!(
        matches!(
            engine.execute(Command::EditUndo {
                document: Document::Scene,
            }),
            Err(EngineError::Refused(reason)) if reason == "there is nothing to undo"
        ),
        "nothing to undo is refused, and changes nothing"
    );

    let created = run(
        &engine,
        Command::SoundAdd {
            preset: "sources/creatures/cricket.yaml".into(),
            position: None,
        },
    );
    assert_eq!(created.created.as_deref(), Some("cricket"));
    assert_eq!(created.step.as_deref(), Some("Add sound"));
    let copy = run(
        &engine,
        Command::SoundDuplicate {
            sound: "cricket".into(),
            position: None,
        },
    );
    assert_eq!(copy.created.as_deref(), Some("cricket-2"));
}

/// A drag is one step that goes back to before its first call: a call of
/// the same gesture joins the step, another gesture, another step that can be
/// undone, an undo and a redo end it; a step that is never in a history does
/// not, and neither does time.
#[test]
fn a_gesture_is_one_step_and_only_a_name_joins_it() {
    let engine = stepped("scenes/frog.yaml");
    quiet(&engine);
    let original = engine.scene().sources[0].spl;
    let level = |level_db| Command::SoundLevel {
        sound: "frogs".into(),
        level_db,
    };
    let merged = |level_db, gesture: &str| {
        engine
            .execute_merged(level(level_db), gesture.into())
            .expect("a merged level")
    };
    let steps = || engine.history(Document::Scene).undoable;

    for (index, level_db) in [40.0, 41.0, 42.0].into_iter().enumerate() {
        let outcome = merged(level_db, "level:frogs:1");
        assert!(outcome.changed, "call {index}");
        assert_eq!(outcome.step.as_deref(), Some("Sound level · Frogs"));
        if index == 1 {
            // A mute between is no step of a history: the drag goes on.
            run(
                &engine,
                Command::SoundMute {
                    sound: "frogs".into(),
                    muted: false,
                },
            );
        }
    }
    assert_eq!(steps(), ["Sound level · Frogs"], "three calls, one step");
    assert_eq!(engine.scene().sources[0].spl, 42.0);
    assert!(undo(&engine));
    assert_eq!(engine.scene().sources[0].spl, original, "before the first");
    assert!(redo(&engine));
    assert_eq!(engine.scene().sources[0].spl, 42.0);

    // Another gesture, then the same one again: three steps, not two.
    merged(43.0, "level:frogs:2");
    assert_eq!(steps().len(), 2);
    merged(44.0, "level:frogs:1");
    assert_eq!(
        steps().len(),
        3,
        "the first gesture's key came back too late"
    );

    // Another step that can be undone ends it.
    merged(45.0, "level:frogs:1");
    assert_eq!(steps().len(), 3);
    run(
        &engine,
        Command::SoundSize {
            sound: "frogs".into(),
            size: 0.5,
        },
    );
    merged(46.0, "level:frogs:1");
    assert_eq!(steps().len(), 5);

    // An undo and a redo end it.
    assert!(undo(&engine));
    merged(47.0, "level:frogs:1");
    assert_eq!(
        steps().len(),
        5,
        "the undone step was replaced by a new one"
    );
    assert!(engine.history(Document::Scene).redoable.is_empty());
    assert!(undo(&engine));
    assert!(redo(&engine));
    merged(48.0, "level:frogs:1");
    assert_eq!(steps().len(), 6);

    // A call that changes nothing records nothing and starts nothing.
    let outcome = merged(48.0, "level:frogs:9");
    assert_eq!((outcome.changed, outcome.step), (false, None));
    assert_eq!(steps().len(), 6);

    assert!(matches!(
        engine.execute_merged(level(10.0), "  ".into()),
        Err(EngineError::Refused(reason)) if reason.contains("gesture")
    ));
    // Time alone never joins: a pause longer than the old one-second window.
    merged(49.0, "level:frogs:3");
    std::thread::sleep(std::time::Duration::from_millis(1100));
    merged(50.0, "level:frogs:3");
    assert_eq!(steps().len(), 7);
}

/// The lab's mixer has a history of its own, on the same mechanism: a fader
/// dragged is one step, a solo or a mute a step of its own, and undoing the
/// lab leaves the scene's history alone.
#[test]
fn the_labs_mixer_has_its_own_history() {
    let engine = stepped("scenes/frog.yaml");
    quiet(&engine);
    let fader = |layer, level_db, solo, mute| Command::LabFaderSet {
        fader: LabFader {
            layer,
            level_db,
            solo,
            mute,
        },
    };
    let level_of = |engine: &Engine| engine.lab_state().mix[1].level_db;
    for level_db in [-1.0, -2.0, -3.0] {
        let outcome = engine
            .execute_merged(
                fader(LabLayer::Body, level_db, false, false),
                "fader:body:1".into(),
            )
            .expect("a fader moves");
        assert_eq!(outcome.step.as_deref(), Some("Lab fader"));
    }
    let soloed = run(&engine, fader(LabLayer::Body, -3.0, true, false));
    assert!(soloed.changed, "a solo is a step of its own");
    let same = run(&engine, fader(LabLayer::Body, -3.0, true, false));
    assert_eq!((same.changed, same.step), (false, None));
    assert!(matches!(
        engine.execute(fader(LabLayer::Body, f32::NAN, false, false)),
        Err(EngineError::Refused(_))
    ));
    assert_eq!(
        engine.history(Document::Lab).undoable,
        ["Lab fader", "Lab fader"]
    );
    assert!(engine.history(Document::Scene).undoable.is_empty());

    let lab_undo = || {
        travel(
            &engine,
            Command::EditUndo {
                document: Document::Lab,
            },
        )
    };
    assert!(lab_undo());
    assert_eq!(level_of(&engine), -3.0);
    assert!(!engine.lab_state().mix[1].solo);
    assert!(lab_undo());
    assert_eq!(level_of(&engine), 0.0, "before the first call of the drag");
    assert!(!lab_undo(), "nothing more to undo");
    let redone = run(
        &engine,
        Command::EditRedo {
            document: Document::Lab,
        },
    );
    assert_eq!(redone.step.as_deref(), Some("Lab fader"));
    assert_eq!(level_of(&engine), -3.0);
    assert!(!undo(&engine), "the scene's history was never touched");
}

/// A scene starts saved when it was opened from a file and unsaved when it
/// has none; any change makes it unsaved, saving makes it saved, and a
/// change undone back to the saved version is saved again; a refused command
/// changes nothing.
#[test]
fn unsaved_follows_the_saved_version() {
    let engine = stepped("scenes/frog.yaml");
    quiet(&engine);
    assert!(!engine.unsaved(), "as opened");
    assert!(engine
        .execute(Command::SoundLevel {
            sound: "nobody".into(),
            level_db: 10.0
        })
        .is_err());
    run(&engine, Command::OutputVolume { volume: 0.5 });
    run(
        &engine,
        Command::SoundMute {
            sound: "frogs".into(),
            muted: true,
        },
    );
    assert!(
        !engine.unsaved(),
        "the listener's own state is not the scene's"
    );
    run(
        &engine,
        Command::SoundLevel {
            sound: "frogs".into(),
            level_db: 50.0,
        },
    );
    assert!(engine.unsaved());
    assert!(undo(&engine));
    assert!(!engine.unsaved(), "back to the version opened");
    assert!(redo(&engine));
    assert!(engine.unsaved());
    let path = scratch("unsaved.yaml");
    run(
        &engine,
        Command::SceneSave {
            path: path.clone(),
            title: "Unsaved".into(),
        },
    );
    assert!(!engine.unsaved(), "saved");
    run(
        &engine,
        Command::SoundSize {
            sound: "frogs".into(),
            size: 0.2,
        },
    );
    assert!(engine.unsaved());
    assert!(undo(&engine));
    assert!(!engine.unsaved(), "back to the version saved");
    assert!(undo(&engine));
    assert!(
        engine.unsaved(),
        "before the save, the scene differs from the file"
    );
    let _ = std::fs::remove_file(&path);

    let new = stepped_scene(SceneKind::Nature);
    quiet(&new);
    assert!(!new.unsaved(), "a new scene has nothing to lose yet");
    run(
        &new,
        Command::ListenerPosition {
            position: Position {
                x: 1.0,
                y: 1.0,
                z: 0.0,
            },
        },
    );
    assert!(
        new.unsaved(),
        "changed, the new scene has something to lose"
    );
    let path = scratch("new-unsaved.yaml");
    run(
        &new,
        Command::SceneSave {
            path: path.clone(),
            title: String::new(),
        },
    );
    assert!(!new.unsaved());
    let _ = std::fs::remove_file(&path);
}

/// What the scene is: its document and what is described of it, to compare
/// before and after.
fn state(engine: &Engine) -> (Version, SceneDescription) {
    scene_state(engine)
}

/// A command that panics half way, after it changed a level, leaves the
/// scene, its history and what is heard as they were, and says so. At full
/// volume, since a stepped engine opens no device: what is heard is what the
/// render gives, bit for bit, of an engine that never saw the command.
#[test]
fn a_panic_leaves_the_scene_and_what_is_heard_as_it_was() {
    let build = || {
        std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
            .expect("repository root");
        let mut document = SceneConfig::load("scenes/default.yaml").expect("loads");
        document.seed = Some(7);
        crate::engine::test_support::stepped_from(document)
    };
    let (probed, twin) = (build(), build());
    for engine in [&probed, &twin] {
        run(
            engine,
            Command::SoundLevel {
                sound: "campfire".into(),
                level_db: 60.0,
            },
        );
        play_for(engine, BLOCK_SECONDS);
    }
    let before = state(&probed);
    let steps = probed.history(Document::Scene).undoable;

    let failed = probed.execute(Command::TestPanic {
        sound: "campfire".into(),
        level_db: 90.0,
    });
    match failed {
        Err(EngineError::Internal(reason)) => assert!(reason.contains("probe panics")),
        other => panic!("expected an internal error, got {other:?}"),
    }
    assert_eq!(state(&probed).0, before.0, "the document is as it was");
    assert_eq!(state(&probed).1, before.1, "and so is what is shown");
    assert_eq!(probed.history(Document::Scene).undoable, steps, "no step");
    let level = |engine: &Engine| {
        engine
            .scene()
            .sources
            .iter()
            .find(|source| source.id == "campfire")
            .map(|source| source.spl)
    };
    assert_eq!(level(&probed), Some(60.0));

    // What is heard is what a twin that never saw the command plays.
    let heard = |engine: &Engine| {
        let mut all = Vec::new();
        for _ in 0..4 {
            all.extend(engine.advance(0.25));
        }
        all
    };
    let (first, second) = (heard(&probed), heard(&twin));
    assert!(
        first.iter().any(|sample| *sample != 0.0),
        "something is heard"
    );
    assert!(
        first.len() == second.len()
            && first
                .iter()
                .zip(&second)
                .all(|(first, second)| first.to_bits() == second.to_bits()),
        "the render after a panic differs from one that never saw it"
    );

    // The engine carries on: its locks are not stuck.
    run(
        &probed,
        Command::SoundLevel {
            sound: "campfire".into(),
            level_db: 55.0,
        },
    );
    assert_eq!(level(&probed), Some(55.0));
}

/// A command whose parameters are wrong says what to fix and changes nothing:
/// the undo list, the scene and its document are as they were.
#[test]
fn a_refused_command_changes_nothing() {
    let engine = stepped("scenes/frog.yaml");
    quiet(&engine);
    let before = state(&engine);
    let refused = |command: Command, contains: &str| {
        match engine.execute(command) {
            Err(EngineError::Refused(reason)) => {
                assert!(reason.contains(contains), "{reason}")
            }
            other => panic!("expected a refusal naming `{contains}`, got {other:?}"),
        }
        assert_eq!(state(&engine), before);
        assert!(engine.history(Document::Scene).undoable.is_empty());
    };
    refused(
        Command::SoundLevel {
            sound: "toad".into(),
            level_db: 50.0,
        },
        "no sound `toad` in the scene; its sounds are frogs",
    );
    refused(
        Command::SoundLevel {
            sound: "frogs".into(),
            level_db: f32::NAN,
        },
        "`level_db` must be a number, not NaN",
    );
    refused(
        Command::SoundSize {
            sound: "frogs".into(),
            size: f32::INFINITY,
        },
        "`size`",
    );
    refused(
        Command::SoundPosition {
            sound: "frogs".into(),
            position: at(0.0, 1e30, 0.0),
        },
        "`position.y` must be from -10000 to 10000",
    );
    refused(
        Command::SoundIdentity {
            sound: "frogs".into(),
            name: "Pond".into(),
            color: Some("red".into()),
            group: None,
        },
        "#rrggbb",
    );
    refused(
        Command::SoundGap {
            sound: "frogs".into(),
            shortest: 5.0,
            longest: 1.0,
        },
        "`shortest` to `longest`",
    );
    refused(
        Command::LayerMix {
            sound: "frogs".into(),
            layer: "body".into(),
            level_db: 0.0,
            solo: false,
            mute: false,
        },
        "has no layers",
    );
}

/// `check` answers what `execute` would, without running anything: a
/// command that can run is enabled with no reason, and each kind of state
/// that refuses one is disabled with the reason `execute` then gives, word
/// for word, and nothing in the scene changes. (No free voice and no free
/// layer voice are held by the audition and layer-voice tests, which have
/// the scenes that fill them.)
#[test]
fn check_says_what_execute_says_and_changes_nothing() {
    let engine = stepped("scenes/frog.yaml");
    quiet(&engine);
    let level = |sound: &str, level_db: f32| Command::SoundLevel {
        sound: sound.into(),
        level_db,
    };
    let enabled = engine.check(&level("frogs", 50.0));
    assert_eq!((enabled.enabled, enabled.reason), (true, None));
    assert_eq!(
        refused_alike(&engine, level("toad", 50.0)),
        "there is no sound `toad` in the scene; its sounds are frogs"
    );
    assert_eq!(
        refused_alike(&engine, level("frogs", f32::NAN)),
        "`level_db` must be a number, not NaN"
    );

    // Nothing to undo or redo, in the scene and in the lab.
    let step = |document, undo: bool| {
        if undo {
            Command::EditUndo { document }
        } else {
            Command::EditRedo { document }
        }
    };
    assert_eq!(
        refused_alike(&engine, step(Document::Scene, true)),
        "there is nothing to undo"
    );
    assert_eq!(
        refused_alike(&engine, step(Document::Scene, false)),
        "there is nothing to redo"
    );
    assert_eq!(
        refused_alike(&engine, step(Document::Lab, true)),
        "there is nothing to undo in the lab's mixer"
    );
    run(&engine, level("frogs", 50.0));
    assert!(engine.check(&step(Document::Scene, true)).enabled);
    run(&engine, step(Document::Scene, true));
    assert!(
        !engine.check(&step(Document::Scene, true)).enabled,
        "undone, there is nothing more to undo"
    );
    assert!(engine.check(&step(Document::Scene, false)).enabled);

    // The lab, with no recording open and no passage marked.
    let passage = LabPassage {
        name: "Gust".into(),
        reference_from: 1.0,
        reference_to: 3.0,
        generator_cue: 0.0,
    };
    assert_eq!(
        refused_alike(&engine, Command::LabMarkPassage { passage }),
        "open a recording before marking a passage"
    );
    assert_eq!(
        refused_alike(&engine, Command::LabPlay { playing: true }),
        "mark a passage before playing it"
    );
    assert!(
        engine.check(&Command::LabPlay { playing: false }).enabled,
        "pausing needs no passage"
    );
    assert!(refused_alike(
        &engine,
        Command::LabSettingSet {
            name: "no such setting".into(),
            value: 1.0
        }
    )
    .contains("has no setting"));

    // A sound that loops has no takes to repeat.
    run(
        &engine,
        Command::SoundGap {
            sound: "frogs".into(),
            shortest: 0.0,
            longest: 0.0,
        },
    );
    assert!(refused_alike(
        &engine,
        Command::SoundBout {
            sound: "frogs".into(),
            fewest: 1,
            most: 2
        }
    )
    .contains("plays all the time"));

    // A listening session has no weather and keeps standard air; a generator
    // in it has no takes.
    let listening = stepped_scene(SceneKind::Listening);
    quiet(&listening);
    assert_eq!(
        refused_alike(&listening, Command::SceneWeather { weather: weather() }),
        "a listening session has no weather"
    );
    assert_eq!(
        refused_alike(
            &listening,
            Command::SceneAtmosphere {
                temperature_c: 20.0,
                humidity_pct: 50.0
            }
        ),
        "a listening session keeps standard air"
    );
    let noise = run(
        &listening,
        Command::SoundAdd {
            preset: "sources/noise/pink.yaml".into(),
            position: None,
        },
    )
    .created
    .expect("pink noise");
    play_for(&listening, BLOCK_SECONDS);
    assert!(refused_alike(
        &listening,
        Command::SoundGap {
            sound: noise,
            shortest: 1.0,
            longest: 2.0
        }
    )
    .contains("has no takes, so it has no rests"));
    // The nature scene takes the weather the listening one refuses.
    assert!(
        engine
            .check(&Command::SceneWeather { weather: weather() })
            .enabled
    );
}

/// The worst one command asks of the edit ring: an undo that takes the
/// sound out of every voice and puts another in its place, on a stepped
/// engine that is not advanced meanwhile. The ring holds two edits a voice
/// and one for the audition voice, so it succeeds; with the eight it once
/// held it was refused.
#[test]
fn undoing_a_change_to_every_sound_fits_the_edit_ring_without_advancing() {
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .expect("repository root");
    let scene = SceneConfig::load("scenes/frog.yaml").expect("reads");
    let (id, robin) = scene
        .sounds
        .iter()
        .next()
        .map(|(id, sound)| (id.to_string(), sound.clone()))
        .expect("a sound");
    let mut robin = robin;
    robin.sound.preset = Some("sources/creatures/birds/robin.yaml".into());
    let voices = atrium_core::telemetry::MAX_SOURCES - 1;
    let mut seeded = SceneConfig::empty(atrium::config::SceneKind::Nature);
    seeded.environment = scene.environment.clone();
    for copy in 1..=voices {
        let mut placed = robin.clone();
        placed.place.x += copy as f32 * 0.5;
        seeded
            .sounds
            .push(
                EntityId::new(format!("{id}-{copy}")).expect("an id"),
                placed,
            )
            .expect("added");
    }
    let path = scratch("fifteen-robins.yaml");
    seeded.save(&path).expect("saved");
    let engine: Arc<Engine> = stepped(&path);
    let _ = std::fs::remove_file(&path);
    quiet(&engine);
    assert_eq!(engine.scene().sources.len(), voices);
    let original = state(&engine);

    // One gesture takes every sound out and puts a frog in each voice. Time
    // moves between calls, as between a person's.
    let gesture = "replace-everything";
    let ids: Vec<String> = engine
        .scene()
        .sources
        .iter()
        .map(|source| source.id.clone())
        .collect();
    for sound in ids {
        engine
            .execute_merged(Command::SoundRemove { sound }, gesture.into())
            .expect("removed");
        play_for(&engine, BLOCK_SECONDS);
    }
    for _ in 0..voices {
        engine
            .execute_merged(
                Command::SoundAdd {
                    preset: "sources/creatures/cricket.yaml".into(),
                    position: None,
                },
                gesture.into(),
            )
            .expect("added");
        play_for(&engine, BLOCK_SECONDS);
    }
    assert_eq!(
        engine.history(Document::Scene).undoable,
        ["Remove sound · Frogs"],
        "one step for all of it"
    );

    // Thirty sounds change hands in this one undo, and nothing is advanced.
    assert!(undo(&engine), "the ring holds the worst undo");
    assert_eq!(state(&engine).0, original.0);
    play_for(&engine, BLOCK_SECONDS);
    assert!(redo(&engine), "and the worst redo, once time has moved");
    play_for(&engine, BLOCK_SECONDS);
    assert!(undo(&engine));
}

/// Every command with hostile values (not numbers, enormous, negative,
/// empty and endless texts, sounds that are not there) either does what it
/// says or is refused: it never panics, and a refusal leaves the scene and
/// its document as they were. FieldCraft's `hostile_params_never_panic`.
fn hostile(command: &Command) -> Vec<Command> {
    const NUMBERS: [f32; 8] = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::MAX,
        f32::MIN,
        -1.0,
        1e30,
        -1e-30,
    ];
    let endless = "x".repeat(10_000);
    let texts = [
        "",
        " ",
        "no-such-sound",
        "../../etc/passwd",
        "#zzzzzz",
        "\0",
        "\u{1F980}\u{202E}",
        endless.as_str(),
    ];
    let numbers = |build: &dyn Fn(f32) -> Command| {
        NUMBERS
            .iter()
            .map(|&number| build(number))
            .collect::<Vec<_>>()
    };
    let strings = |build: &dyn Fn(String) -> Command| {
        texts
            .iter()
            .map(|text| build((*text).to_owned()))
            .collect::<Vec<_>>()
    };
    let points = |build: &dyn Fn(Position) -> Command| {
        let mut all = Vec::new();
        for &number in &NUMBERS {
            for axis in 0..3 {
                let mut point = at(0.5, 0.5, 0.5);
                match axis {
                    0 => point.x = number,
                    1 => point.y = number,
                    _ => point.z = number,
                }
                all.push(build(point));
            }
        }
        all
    };
    let mut all = Vec::new();
    match command.clone() {
        Command::TransportPause { .. }
        | Command::SceneKindSet { .. }
        | Command::OutputSelect { .. }
        | Command::OutputProbe { .. }
        | Command::OutputTestSpeaker { .. }
        | Command::LabPlay { .. }
        | Command::LabLooping { .. }
        | Command::LabReplay
        | Command::ListenerHeadCentre
        | Command::LabHear { .. }
        | Command::LabRunFreely { .. }
        | Command::LabMatchLevels
        | Command::LabHoldLevelMatch { .. }
        | Command::LabSave
        | Command::LabReopen => {
            // Nothing to put wrong: a switch, or a file that is the lab's.
        }
        Command::SoundAmbient { ambient, .. } => {
            all.extend(strings(&|sound| Command::SoundAmbient { sound, ambient }));
        }
        Command::TransportSeek { .. } => {
            all.extend(numbers(&|seconds| Command::TransportSeek { seconds }))
        }
        Command::TransportPlayInStep { anchor, sounds } => {
            all.extend(strings(&|text| Command::TransportPlayInStep {
                anchor: text,
                sounds: sounds.clone(),
            }));
            all.extend(strings(&|text| Command::TransportPlayInStep {
                anchor: anchor.clone(),
                sounds: vec![text],
            }));
            all.push(Command::TransportPlayInStep {
                anchor,
                sounds: vec!["frogs".into(); 10_000],
            });
        }
        Command::ScenePlace { .. } => {
            all.extend(strings(&|text| Command::ScenePlace { place: Some(text) }))
        }
        Command::OutputListen { .. } => {
            all.extend(strings(&|text| Command::OutputListen {
                setup: Some(crate::setup_for_headphones(text)),
                play_on: None,
            }));
            all.extend(strings(&|text| Command::OutputListen {
                setup: None,
                play_on: Some(text),
            }));
            let room = crate::listening_setup::LIVING_ROOM;
            let mut setup = crate::setup_for_speakers("Room".into(), crate::OutputMode::Quad, room);
            setup.placements.push(crate::SpeakerPlacement {
                layout: ChannelMode::Quad,
                speakers: setup.speakers(ChannelMode::Quad),
            });
            for &number in &NUMBERS {
                for field in 0..5 {
                    let mut hostile = setup.clone();
                    match field {
                        0 => hostile.room.width = number,
                        1 => hostile.seat.x = number,
                        2 => hostile.placements[0].speakers[0].position.y = number,
                        3 => hostile.placements[0].speakers[1].position.z = number,
                        _ => hostile.calibration = Some(number),
                    }
                    all.push(Command::OutputListen {
                        setup: Some(hostile),
                        play_on: None,
                    });
                }
            }
        }
        Command::SceneWeather { weather } => {
            for &number in &NUMBERS {
                for field in 0..9 {
                    let mut hostile = weather.clone();
                    match field {
                        0 => hostile.wind.low = number,
                        1 => hostile.wind.high = number,
                        2 => hostile.rain.low = number,
                        3 => hostile.rain.high = number,
                        4 => hostile.storm.low = number,
                        5 => hostile.storm.high = number,
                        6 => hostile.daylight.low = number,
                        7 => hostile.daylight.high = number,
                        _ => hostile.wind_from = number,
                    }
                    all.push(Command::SceneWeather { weather: hostile });
                }
            }
        }
        Command::SceneWeatherSpeed { .. } => {
            all.extend(numbers(&|speed| Command::SceneWeatherSpeed { speed }))
        }
        Command::SceneAtmosphere {
            temperature_c,
            humidity_pct,
        } => {
            all.extend(numbers(&|number| Command::SceneAtmosphere {
                temperature_c: number,
                humidity_pct,
            }));
            all.extend(numbers(&|number| Command::SceneAtmosphere {
                temperature_c,
                humidity_pct: number,
            }));
        }
        Command::SceneSave { path, title } => {
            // Paths that cannot write a file: a hostile text must never leave
            // one in the repository.
            for text in [
                "",
                " ",
                "\0",
                endless.as_str(),
                "/no-such-directory/atrium.yaml",
            ] {
                all.push(Command::SceneSave {
                    path: text.to_owned(),
                    title: title.clone(),
                });
            }
            all.extend(strings(&|text| Command::SceneSave {
                path: path.clone(),
                title: text,
            }));
        }
        Command::SoundAdd { preset, position } => {
            all.extend(strings(&|text| Command::SoundAdd {
                preset: text,
                position,
            }));
            all.extend(points(&|point| Command::SoundAdd {
                preset: preset.clone(),
                position: Some(point),
            }));
        }
        Command::SoundDuplicate { sound, .. } => {
            all.extend(strings(&|text| Command::SoundDuplicate {
                sound: text,
                position: None,
            }));
            all.extend(points(&|point| Command::SoundDuplicate {
                sound: sound.clone(),
                position: Some(point),
            }));
        }
        Command::SoundIdentity {
            sound,
            name,
            color,
            group,
        } => {
            all.extend(strings(&|text| Command::SoundIdentity {
                sound: text,
                name: name.clone(),
                color: color.clone(),
                group: group.clone(),
            }));
            all.extend(strings(&|text| Command::SoundIdentity {
                sound: sound.clone(),
                name: text,
                color: color.clone(),
                group: group.clone(),
            }));
            all.extend(strings(&|text| Command::SoundIdentity {
                sound: sound.clone(),
                name: name.clone(),
                color: Some(text),
                group: group.clone(),
            }));
            all.extend(strings(&|text| Command::SoundIdentity {
                sound: sound.clone(),
                name: name.clone(),
                color: color.clone(),
                group: Some(text),
            }));
        }
        Command::SoundRemove { .. } => all.extend(strings(&|sound| Command::SoundRemove { sound })),
        Command::SoundMute { muted, .. } => {
            all.extend(strings(&|sound| Command::SoundMute { sound, muted }))
        }
        Command::SoundLevel { sound, .. } => {
            all.extend(strings(&|text| Command::SoundLevel {
                sound: text,
                level_db: 50.0,
            }));
            all.extend(numbers(&|level_db| Command::SoundLevel {
                sound: sound.clone(),
                level_db,
            }));
        }
        Command::SoundPosition { sound, .. } => {
            all.extend(strings(&|text| Command::SoundPosition {
                sound: text,
                position: at(1.0, 1.0, 0.0),
            }));
            all.extend(points(&|position| Command::SoundPosition {
                sound: sound.clone(),
                position,
            }));
        }
        Command::SoundBeam {
            sound,
            width,
            behind,
        } => {
            all.extend(strings(&|text| Command::SoundBeam {
                sound: text,
                width,
                behind,
            }));
            all.extend(numbers(&|number| Command::SoundBeam {
                sound: sound.clone(),
                width: number,
                behind,
            }));
            all.extend(numbers(&|number| Command::SoundBeam {
                sound: sound.clone(),
                width,
                behind: number,
            }));
        }
        Command::SoundSize { sound, .. } => {
            all.extend(strings(&|text| Command::SoundSize {
                sound: text,
                size: 0.5,
            }));
            all.extend(numbers(&|size| Command::SoundSize {
                sound: sound.clone(),
                size,
            }));
        }
        Command::SoundArc { sound, .. } => {
            all.extend(strings(&|text| Command::SoundArc {
                sound: text,
                degrees: 90.0,
            }));
            all.extend(numbers(&|degrees| Command::SoundArc {
                sound: sound.clone(),
                degrees,
            }));
        }
        Command::SoundFacing { sound, .. } => {
            all.extend(strings(&|text| Command::SoundFacing {
                sound: text,
                facing: at(1.0, 0.0, 0.0),
            }));
            all.extend(points(&|facing| Command::SoundFacing {
                sound: sound.clone(),
                facing,
            }));
        }
        Command::LayerMix {
            sound,
            layer,
            level_db,
            solo,
            mute,
        } => {
            all.extend(strings(&|text| Command::LayerMix {
                sound: text,
                layer: layer.clone(),
                level_db,
                solo,
                mute,
            }));
            all.extend(strings(&|text| Command::LayerMix {
                sound: sound.clone(),
                layer: text,
                level_db,
                solo,
                mute,
            }));
            all.extend(numbers(&|number| Command::LayerMix {
                sound: sound.clone(),
                layer: layer.clone(),
                level_db: number,
                solo,
                mute,
            }));
        }
        Command::LayerPlace { sound, layer, .. } => {
            all.extend(strings(&|text| Command::LayerPlace {
                sound: text,
                layer: layer.clone(),
                place: None,
            }));
            all.extend(strings(&|text| Command::LayerPlace {
                sound: sound.clone(),
                layer: text,
                place: None,
            }));
            all.extend(points(&|point| Command::LayerPlace {
                sound: sound.clone(),
                layer: layer.clone(),
                place: Some(point),
            }));
        }
        Command::LayerColor { sound, layer, .. } => {
            all.extend(strings(&|text| Command::LayerColor {
                sound: text,
                layer: layer.clone(),
                color: None,
            }));
            all.extend(strings(&|text| Command::LayerColor {
                sound: sound.clone(),
                layer: text,
                color: None,
            }));
            all.extend(strings(&|text| Command::LayerColor {
                sound: sound.clone(),
                layer: layer.clone(),
                color: Some(text),
            }));
        }
        Command::SoundGap {
            sound,
            shortest,
            longest,
        } => {
            all.extend(strings(&|text| Command::SoundGap {
                sound: text,
                shortest,
                longest,
            }));
            all.extend(numbers(&|number| Command::SoundGap {
                sound: sound.clone(),
                shortest: number,
                longest,
            }));
            all.extend(numbers(&|number| Command::SoundGap {
                sound: sound.clone(),
                shortest,
                longest: number,
            }));
        }
        Command::SoundBout {
            sound,
            fewest,
            most,
        } => {
            all.extend(strings(&|text| Command::SoundBout {
                sound: text,
                fewest,
                most,
            }));
            for (fewest, most) in [(0, 0), (0, 1), (5, 1), (u32::MAX, u32::MAX), (1, u32::MAX)] {
                all.push(Command::SoundBout {
                    sound: sound.clone(),
                    fewest,
                    most,
                });
            }
        }
        Command::TakeChance {
            sound,
            take,
            chance,
        } => {
            all.extend(strings(&|text| Command::TakeChance {
                sound: text,
                take: take.clone(),
                chance,
            }));
            all.extend(strings(&|text| Command::TakeChance {
                sound: sound.clone(),
                take: text,
                chance,
            }));
            all.extend(numbers(&|number| Command::TakeChance {
                sound: sound.clone(),
                take: take.clone(),
                chance: number,
            }));
        }
        Command::ListenerPosition { .. } => {
            all.extend(points(&|position| Command::ListenerPosition { position }))
        }
        Command::ListenerFacing { .. } => {
            all.extend(points(&|facing| Command::ListenerFacing { facing }))
        }
        Command::ListenerHeadTracker { .. } => {
            // A tracker that this platform lacks would be refused; none is
            // started, because the port is a machine's, not a test's.
            all.push(Command::ListenerHeadTracker { tracker: None });
        }
        Command::ListenerHead { .. } => {
            all.extend(
                NUMBERS
                    .iter()
                    .map(|&number| Command::ListenerHead {
                        yaw_degrees: f64::from(number),
                    })
                    .chain(
                        [f64::NAN, f64::INFINITY, f64::MAX, f64::MIN, 1e10, -1e10]
                            .map(|yaw_degrees| Command::ListenerHead { yaw_degrees }),
                    ),
            );
        }
        Command::OutputVolume { .. } => {
            all.extend(numbers(&|volume| Command::OutputVolume { volume }))
        }
        Command::OutputCalibration { .. } => {
            all.extend(numbers(&|level| Command::OutputCalibration {
                full_scale_db_spl: Some(level),
            }))
        }
        Command::AuditionPreset { .. } => all.extend(strings(&|text| Command::AuditionPreset {
            preset: Some(text),
        })),
        Command::AuditionTake { sound, take } => {
            all.extend(strings(&|text| Command::AuditionTake {
                sound: text,
                take: Some("x".into()),
            }));
            all.extend(strings(&|text| Command::AuditionTake {
                sound: sound.clone(),
                take: Some(text),
            }));
            let _ = take;
        }
        Command::LabOpenRecording { .. } => {
            all.extend(strings(&|file| Command::LabOpenRecording { file }))
        }
        Command::LabGeneratorRun { .. } => {
            all.push(Command::LabGeneratorRun { seed: 0 });
            all.push(Command::LabGeneratorRun { seed: u32::MAX });
        }
        Command::LabMarkPassage { passage } => {
            all.extend(numbers(&|number| Command::LabMarkPassage {
                passage: LabPassage {
                    reference_from: number,
                    ..passage.clone()
                },
            }));
            all.extend(numbers(&|number| Command::LabMarkPassage {
                passage: LabPassage {
                    reference_to: number,
                    ..passage.clone()
                },
            }));
            all.extend(numbers(&|number| Command::LabMarkPassage {
                passage: LabPassage {
                    generator_cue: number,
                    ..passage.clone()
                },
            }));
            all.extend(strings(&|name| Command::LabMarkPassage {
                passage: LabPassage {
                    name,
                    ..passage.clone()
                },
            }));
        }
        Command::LabFaderSet { fader } => {
            all.extend(numbers(&|level_db| Command::LabFaderSet {
                fader: LabFader { level_db, ..fader },
            }));
        }
        Command::LabSettingSet { name, value } => {
            all.extend(strings(&|text| Command::LabSettingSet {
                name: text,
                value,
            }));
            all.extend(numbers(&|number| Command::LabSettingSet {
                name: name.clone(),
                value: number,
            }));
        }
        Command::LabPinNote { .. } => all.extend(strings(&|text| Command::LabPinNote { text })),
        Command::LabQuestion { .. } => {
            all.extend(strings(&|question| Command::LabQuestion { question }))
        }
        Command::LabVerdict { .. } => {
            all.extend(strings(&|verdict| Command::LabVerdict { verdict }))
        }
        Command::EditUndo { .. } | Command::EditRedo { .. } => {}
        Command::TestPanic { .. } => {}
    }
    all
}

/// Send `engine` every hostile command made from the examples for its
/// scene, and hold it to the promise.
fn sweep(engine: &Engine, sound: &str, layer: &str, take: &str) {
    let mut sent = 0;
    let (mut refused, mut done) = (0, 0);
    for example in examples(sound, layer, take) {
        for command in hostile(&example) {
            let before = state(engine);
            sent += 1;
            let availability = engine.check(&command);
            assert_eq!(
                state(engine),
                before,
                "{command:?}: check changed the scene"
            );
            match engine.execute(command.clone()) {
                Err(EngineError::Internal(reason)) => {
                    panic!("{command:?} panicked: {reason}")
                }
                Err(error) => {
                    refused += 1;
                    if !availability.enabled {
                        assert_eq!(
                            availability.reason.as_deref(),
                            Some(error.to_string().as_str()),
                            "{command:?}: check and execute gave different reasons"
                        );
                    }
                    assert_eq!(
                        state(engine),
                        before,
                        "{command:?} was refused but changed the scene"
                    );
                }
                Ok(_) => done += 1,
            }
        }
        // Moving on, so a command that was done is heard before the next.
        play_for(engine, BLOCK_SECONDS);
    }
    println!("{sound}: {sent} hostile commands, {refused} refused, {done} done");
    assert!(sent > 500 && refused > sent / 2);
}

// The two sweeps are two tests so they run side by side.
#[test]
fn hostile_params_never_panic_and_a_refusal_changes_nothing() {
    let frog = stepped("scenes/frog.yaml");
    quiet(&frog);
    let take = frog.scene().sources[0].takes[0].name.clone();
    sweep(&frog, "frogs", "none", &take);

    // Hostile commands do not leave the engine stuck.
    run(
        &frog,
        Command::SoundLevel {
            sound: "frogs".into(),
            level_db: 66.0,
        },
    );
}

#[test]
fn hostile_params_never_panic_on_a_recipe_with_layers() {
    let calm = stepped("scenes/recipe-calm-2.yaml");
    quiet(&calm);
    let pad = calm.scene().sources[0].id.clone();
    sweep(&calm, &pad, "pings", "none");
}

/// A sound exactly where the listener stands has no direction. The binaural
/// renderer's lookup of one answered with NaN, which the convolver cannot
/// take, so the audio thread panicked: found by the hostile sweep, which put a
/// sound and the listener at one point.
#[test]
fn a_sound_where_the_listener_stands_plays_on() {
    let engine = stepped("scenes/frog.yaml");
    run(
        &engine,
        Command::SoundPosition {
            sound: "frogs".into(),
            position: at(0.5, 0.5, 0.5),
        },
    );
    run(
        &engine,
        Command::ListenerPosition {
            position: at(0.5, 0.5, 0.5),
        },
    );
    let heard = engine.advance(0.5);
    assert!(heard.iter().all(|sample| sample.is_finite()));
}
