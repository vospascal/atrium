//! Tests that cross the engine's modules: one playing scene taken through
//! everything an editor does to it.

use atrium::config::SceneConfig;
use atrium::offline::{RenderSettings, Rendering};

use super::test_support::{quiet, run, stepped, stepped_from, telemetry_when, SAMPLE_RATE};
use super::Engine;
use crate::api::{EngineError, Position, Telemetry};
use crate::Command;

/// What the editor's layers and library do to a playing scene, at zero
/// volume.
#[test]
fn layers_and_library_change_the_playing_scene() {
    let engine = stepped("scenes/frog.yaml");
    quiet(&engine);
    // Whether the sound `sound` plays; `None` is the audition voice.
    let playing = |telemetry: &Telemetry, sound: Option<&str>| {
        telemetry
            .sources
            .iter()
            .any(|source| source.sound.as_deref() == sound)
    };
    let add = |preset: &str, position: Option<Position>| {
        run(
            &engine,
            Command::SoundAdd {
                preset: preset.into(),
                position,
            },
        )
        .created
        .expect("a sound is created")
    };
    let info = |id: &str| {
        engine
            .scene()
            .sources
            .into_iter()
            .find(|source| source.id == id)
            .unwrap_or_else(|| panic!("no {id}"))
    };
    let scene = engine.scene();
    assert_eq!(scene.sources.len(), 1);
    assert_eq!(scene.sources[0].id, "frogs");
    assert_eq!(scene.sources[0].group.as_deref(), Some("Creatures"));

    // Hearing a preset before placing it: it plays, and is not in the scene.
    run(
        &engine,
        Command::AuditionPreset {
            preset: Some("sources/creatures/cricket.yaml".into()),
        },
    );
    telemetry_when(&engine, |telemetry| playing(telemetry, None));
    assert_eq!(
        engine.scene().sources.len(),
        1,
        "an audition is not a layer"
    );
    run(&engine, Command::AuditionPreset { preset: None });
    telemetry_when(&engine, |telemetry| !playing(telemetry, None));

    // Adding one: the next voice, an id from the preset's name, its group,
    // and a place 2 m ahead of a listener who faces north.
    let added = info(&add("sources/creatures/frog.yaml", None));
    assert_eq!((added.id.as_str(), added.name.as_str()), ("frog", "Frog"));
    assert_eq!(added.slot, 1);
    assert_eq!(added.group.as_deref(), Some("Creatures"));
    assert!((added.position.y - scene.listener.y - 2.0).abs() < 1e-3);
    assert!((added.position.x - scene.listener.x).abs() < 1e-3);
    let second = add("sources/creatures/frog.yaml", None);
    assert_eq!(second, "frog-2", "ids stay unique");
    assert_eq!(engine.scene().sources.len(), 3);
    telemetry_when(&engine, |telemetry| {
        playing(telemetry, Some("frog")) && playing(telemetry, Some("frog-2"))
    });

    // A layer's mute and level.
    run(
        &engine,
        Command::SoundMute {
            sound: "frog".into(),
            muted: true,
        },
    );
    telemetry_when(&engine, |telemetry| {
        telemetry
            .sources
            .iter()
            .any(|source| source.sound.as_deref() == Some("frog") && source.muted)
    });
    run(
        &engine,
        Command::SoundLevel {
            sound: "frog".into(),
            level_db: 50.0,
        },
    );
    assert_eq!(info("frog").spl, 50.0);

    // Removing a layer: its voice falls silent, the scene forgets it, and
    // the next sound added takes the freed voice and the freed id.
    run(
        &engine,
        Command::SoundRemove {
            sound: "frog".into(),
        },
    );
    telemetry_when(&engine, |telemetry| !playing(telemetry, Some("frog")));
    let left: Vec<(String, u16)> = engine
        .scene()
        .sources
        .iter()
        .map(|source| (source.id.clone(), source.slot))
        .collect();
    assert_eq!(left, [("frogs".to_string(), 0), ("frog-2".to_string(), 2)]);
    assert!(
        matches!(
            engine.execute(Command::SoundRemove {
                sound: "frog".into()
            }),
            Err(EngineError::Refused(_))
        ),
        "a sound that is gone cannot be removed again"
    );
    let again = info(&add("sources/creatures/frog.yaml", None));
    assert_eq!((again.id.as_str(), again.slot), ("frog", 1));
    assert!(
        engine
            .execute(Command::SoundAdd {
                preset: "sources/creatures/no-such-preset.yaml".into(),
                position: None
            })
            .is_err(),
        "a preset that is not there"
    );
    telemetry_when(&engine, |telemetry| playing(telemetry, Some("frog")));
    assert_eq!(engine.scene().sources.len(), 3);
    assert_eq!(engine.scene().sources[2].id, "frog", "added ones go last");

    // A shape and a direction: a half circle's beam is 90° to each side, and
    // a sound turned north faces +Y on the audio thread too.
    assert_eq!(engine.scene().sources[0].width, 360.0);
    assert_eq!(engine.scene().sources[0].beam_half_angle, None);
    run(
        &engine,
        Command::SoundBeam {
            sound: "frogs".into(),
            width: 180.0,
            behind: -60.0,
        },
    );
    let shaped = engine.scene().sources[0].clone();
    assert_eq!((shaped.width, shaped.behind), (180.0, -60.0));
    let beam = shaped.beam_half_angle.expect("a half circle has a beam");
    assert!((beam - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
    let north = Position {
        x: 0.0,
        y: 3.0,
        z: 9.0,
    };
    run(
        &engine,
        Command::SoundFacing {
            sound: "frogs".into(),
            facing: north,
        },
    );
    let turned = engine.scene().sources[0].facing;
    assert!(turned.x.abs() < 1e-6 && (turned.y - 1.0).abs() < 1e-6 && turned.z == 0.0);
    telemetry_when(&engine, |telemetry| {
        telemetry.sources.iter().any(|source| {
            source.sound.as_deref() == Some("frogs")
                && source.facing.x.abs() < 1e-3
                && source.facing.y > 0.999
        })
    });

    // A sound dragged on the map: the scene remembers where it was put.
    let moved = Position {
        x: added.position.x + 4.0,
        y: added.position.y - 1.0,
        z: added.position.z,
    };
    run(
        &engine,
        Command::SoundPosition {
            sound: "frog".into(),
            position: moved,
        },
    );
    assert_eq!(info("frog").position, moved);
    telemetry_when(&engine, |telemetry| {
        telemetry
            .sources
            .iter()
            .any(|source| source.sound.as_deref() == Some("frog") && source.position == moved)
    });
    assert_eq!(info("frog-2").spl, 65.0, "only that layer");

    // Saving: every change above is in the file, and a hand-written scene
    // is never saved over.
    let saved = std::env::temp_dir().join(format!("atrium-saved-{}.yaml", std::process::id()));
    let saved = saved.to_str().expect("utf-8").to_owned();
    let _ = std::fs::remove_file(&saved);
    assert!(engine
        .execute(Command::SceneSave {
            path: "scenes/frog.yaml".into(),
            title: "Frog".into()
        })
        .is_err());
    run(
        &engine,
        Command::SceneSave {
            path: saved.clone(),
            title: "Three frogs".into(),
        },
    );
    let written = SceneConfig::load(&saved).expect("the saved scene reads");
    assert_eq!(written.title.as_deref(), Some("Three frogs"));
    let ids: Vec<&str> = written.sounds.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(ids, ["frogs", "frog-2", "frog"]);
    let (_, frogs) = written.sounds.iter().next().expect("frogs");
    assert_eq!(frogs.shape.width, Some(180.0));
    assert_eq!(frogs.shape.facing, Some(0.0), "north");
    let (_, frog) = written.sounds.iter().nth(2).expect("frog");
    let expected = engine.sounds().place_at(moved.into());
    assert!((frog.place.x - expected.x).abs() < 0.01 && (frog.place.y - expected.y).abs() < 0.01);
    let rebuilt = written.build().expect("the saved scene builds");
    assert_eq!(rebuilt.description.sources.len(), 3);
    let _ = std::fs::remove_file(&saved);
}

/// What the meter of a playing sound reads is what physics says it should: not
/// above the sound's level at 1 m plus the gain to the listener (with the
/// headroom of a loud passage over the calibration), above the floor while it
/// sounds, and never under the peak it holds; and it does not depend on the
/// master volume, which `quiet` has set to 0.
#[test]
fn a_sounds_meter_reads_its_level_at_the_listener_whatever_the_volume() {
    let engine = stepped("scenes/noises.yaml");
    quiet(&engine);
    let sound = "orange-noise";
    let spl = engine
        .scene()
        .sources
        .iter()
        .find(|source| source.id == sound)
        .expect("the orange noise")
        .spl;
    // Its measure has settled after a few seconds.
    engine.advance(3.0);
    let telemetry = telemetry_when(&engine, |telemetry| {
        telemetry
            .sources
            .iter()
            .any(|source| source.sound.as_deref() == Some(sound) && source.level_db > 0.0)
    });
    assert_eq!(telemetry.volume, 0.0, "the output is silent");
    let noise = telemetry
        .sources
        .iter()
        .find(|source| source.sound.as_deref() == Some(sound))
        .expect("the noise");
    let steady = spl + noise.gain_db;
    assert!(
        noise.level_db > 0.0 && noise.level_db <= steady + 20.0,
        "level {} against a steady {steady}",
        noise.level_db
    );
    assert!(noise.peak_held_db >= noise.level_db);
}

#[test]
fn a_missing_scene_fails_before_any_audio_starts() {
    match Engine::new("scenes/does-not-exist.yaml".into(), None, None) {
        Err(EngineError::Scene(reason)) => assert!(reason.contains("does-not-exist")),
        Err(other) => panic!("expected a scene error, got {other}"),
        Ok(_) => panic!("a missing scene must not start an engine"),
    }
}

/// The engine stepped and the offline render are one path: the same scene
/// and seed give the same samples, bit for bit, whether the whole is asked
/// for in one `advance` or in several. Both are checked on a scene with
/// takes (the meadow's birds, on its speakers) and one with weather on 5.1
/// (the passing storm), ten seconds each, ending on a partial block.
///
/// The engine sends the audio thread nothing the render does not (no master
/// gain, no output change), so the equality needs no allowance.
#[test]
fn a_stepped_engine_renders_what_the_offline_render_renders() {
    const SECONDS: f64 = 10.0;
    for path in ["scenes/meadow-birds.yaml", "scenes/passing-storm.yaml"] {
        std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
            .expect("repository root");
        let mut document = SceneConfig::load(path).expect("scene loads");
        document.seed = Some(7);
        let rendered = Rendering::prepare(
            document.clone(),
            &RenderSettings {
                seconds: SECONDS,
                sample_rate: SAMPLE_RATE,
                ..RenderSettings::default()
            },
        )
        .expect("it prepares")
        .run();
        let channels = rendered.channels();
        assert!(rendered.frames().iter().any(|sample| *sample != 0.0));

        let whole = stepped_from(document.clone()).advance(SECONDS);
        assert_eq!(whole.len(), rendered.frames().len(), "{path}: the length");
        assert!(
            same_samples(&whole, rendered.frames()),
            "{path}: the engine plays otherwise than the render"
        );

        // 0.512 s is 48 whole blocks, so calls between blocks leave the
        // blocks as one call has them.
        let engine = stepped_from(document);
        let mut in_pieces = Vec::new();
        while in_pieces.len() < rendered.frames().len() {
            let left = rendered.frames().len() / channels - in_pieces.len() / channels;
            let seconds = (0.512f64).min(left as f64 / SAMPLE_RATE as f64);
            in_pieces.extend(engine.advance(seconds));
        }
        assert!(
            same_samples(&in_pieces, rendered.frames()),
            "{path}: advancing in pieces changed the samples"
        );
    }
}

/// The scene description reports the meadow's features, in the frame its
/// sources are in, and a bird that perches moves between the spots of its
/// features: telemetry carries its position, which lies in a tree's crown
/// (4 m inside it, between 0.55 and 0.95 of its height) whenever it is not
/// in the air, and visits more than one tree in a minute and a half.
#[test]
fn the_description_reports_the_features_and_a_bird_hops_between_them() {
    use crate::api::FeatureKind;

    let mut document = {
        std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
            .expect("repository root");
        SceneConfig::load("scenes/meadow-birds.yaml").expect("scene loads")
    };
    document.seed = Some(3);
    let engine = stepped_from(document);
    quiet(&engine);
    let scene = engine.scene();

    assert_eq!(scene.features.len(), 25);
    let kind_of = |id: &str| {
        scene
            .features
            .iter()
            .find(|feature| feature.id == id)
            .unwrap_or_else(|| panic!("no feature {id}"))
    };
    let oak = kind_of("oak");
    assert_eq!(oak.kind, FeatureKind::Tree);
    assert_eq!(
        (oak.name.as_str(), oak.size, oak.height),
        ("Oak", 5.5, 14.0)
    );
    // The scene writes [9, 11]; the listener stands at the middle of the 60 m
    // meadow, so the world frame has it at [39, 41]: the frame the sources
    // and the speakers are in.
    assert_eq!(
        oak.points,
        vec![Position {
            x: 39.0,
            y: 41.0,
            z: 0.0
        }]
    );
    assert_eq!(kind_of("copse").kind, FeatureKind::Wood);
    assert_eq!(kind_of("brook").kind, FeatureKind::Stream);
    assert_eq!(kind_of("west-fence").points.len(), 2);
    assert_eq!(kind_of("pond").height, 0.0);
    assert_ne!(oak.seed, kind_of("ash").seed, "each tree draws differently");

    let trees: Vec<_> = ["oak", "ash", "lime"].map(kind_of).into();
    let in_a_crown = |position: &Position| {
        trees.iter().position(|tree| {
            let across = (position.x - tree.points[0].x).hypot(position.y - tree.points[0].y);
            across <= 0.8 * tree.size + 1e-3
                && (0.55 * tree.height - 1e-3..=0.95 * tree.height + 1e-3).contains(&position.z)
        })
    };
    let mut visited = Vec::new();
    let mut in_the_air = 0;
    let mut landed = 0;
    for _ in 0..18 {
        engine.advance(5.0);
        let telemetry = telemetry_when(&engine, |_| true);
        let blackbird = telemetry
            .sources
            .iter()
            .find(|source| source.sound.as_deref() == Some("blackbird"))
            .expect("the blackbird");
        match in_a_crown(&blackbird.position) {
            Some(tree) => {
                landed += 1;
                if !visited.contains(&tree) {
                    visited.push(tree);
                }
            }
            None => in_the_air += 1,
        }
    }
    assert!(landed > in_the_air, "it perches more than it flies");
    assert!(
        visited.len() >= 2,
        "in 90 s it sat in {} tree(s); {in_the_air} looks were in the air",
        visited.len()
    );
}

/// Whether two sample runs are the same, bit for bit.
fn same_samples(first: &[f32], second: &[f32]) -> bool {
    first.len() == second.len()
        && first
            .iter()
            .zip(second)
            .all(|(first, second)| first.to_bits() == second.to_bits())
}

/// Telemetry is the newest value, not a queue: a session advanced a long way
/// in one call, and read for the first time, gives the frame of the end of
/// it, the same one a session advanced in small steps and read at the end
/// gives. A ring that held the first frames and dropped the rest read the
/// fourth frame, from the fade-in, whatever the advance.
#[test]
fn a_long_advance_read_once_gives_the_frame_that_small_steps_end_on() {
    const BLOCKS: usize = 563;
    const BLOCKS_PER_POLL: usize = 8;
    let block = super::test_support::BLOCK_FRAMES;
    let start = || {
        let engine = stepped("scenes/noise-colours-test.yaml");
        quiet(&engine);
        engine
    };

    let at_once = start();
    at_once.advance_frames(BLOCKS * block);
    let at_once_frame = at_once
        .latest_telemetry()
        .expect("a frame after six seconds");

    let in_steps = start();
    for _ in 0..BLOCKS {
        in_steps.advance_frames(block);
    }
    let in_steps_frame = in_steps
        .latest_telemetry()
        .expect("a frame after six seconds");
    assert_eq!(
        at_once_frame, in_steps_frame,
        "one call or many, the same frame"
    );
    assert_eq!(
        at_once.scene_time(),
        in_steps.scene_time(),
        "and the same scene time"
    );

    // The frame is the newest, from within one frame interval (6 callbacks) of the end.
    let end_seconds = (BLOCKS * block) as f64 / SAMPLE_RATE as f64;
    assert!(
        (end_seconds - at_once_frame.scene_seconds) < 7.0 * block as f64 / SAMPLE_RATE as f64
            && at_once_frame.scene_seconds <= end_seconds,
        "the frame is from {} s of {end_seconds} s",
        at_once_frame.scene_seconds
    );
    let level = |telemetry: &Telemetry| telemetry.sources[0].level_db;
    assert!(
        level(&at_once_frame) > 50.0,
        "the pink noise is at its level, not in its fade-in: {} dB",
        level(&at_once_frame)
    );

    // Asked again with nothing rendered since, the same frame.
    assert_eq!(at_once.latest_telemetry(), Some(at_once_frame.clone()));

    // A reader that polls every few blocks reads a meter close to the one a
    // reader of the end alone reads (the release holds each reading up a
    // little between gusts of a noise).
    let polled = start();
    let mut polled_frame = None;
    for _ in 0..BLOCKS / BLOCKS_PER_POLL {
        polled.advance_frames(BLOCKS_PER_POLL * block);
        polled_frame = polled.latest_telemetry();
    }
    let polled_frame = polled_frame.expect("polled frames");
    assert!(
        (level(&polled_frame) - level(&at_once_frame)).abs() < 2.0,
        "polled {} dB, read once {} dB",
        level(&polled_frame),
        level(&at_once_frame)
    );
}

/// A 5.1 listening setup makes the engine render 5.1, and its telemetry
/// (what the editor's Output line shows) says so, whatever the scene names.
#[test]
fn a_surround_setup_is_what_telemetry_reports() {
    let engine = stepped("scenes/meadow-birds.yaml");
    let setup = crate::setup_for_speakers(
        "Living room".into(),
        crate::OutputMode::Surround51,
        crate::Room {
            width: 5.0,
            depth: 6.0,
            height: 2.6,
        },
    );
    run(
        &engine,
        Command::OutputListen {
            setup: Some(setup),
            play_on: None,
        },
    );
    let telemetry = telemetry_when(&engine, |telemetry| {
        telemetry.output.channel_mode == crate::ChannelMode::Surround51
    });
    assert_eq!(
        telemetry.output.channel_mode,
        crate::ChannelMode::Surround51
    );
}
