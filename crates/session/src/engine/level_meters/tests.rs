use super::*;
use crate::api::{Position, SourceSignal};

const ORIGIN: Position = Position {
    x: 0.0,
    y: 0.0,
    z: 0.0,
};

fn source(sound: &str, gain_db: f32, relative_rms: Option<f32>) -> SourceTelemetry {
    SourceTelemetry {
        sound: Some(sound.to_owned()),
        slot: 0,
        position: ORIGIN,
        gain_db,
        muted: false,
        facing: ORIGIN,
        signal: relative_rms.map(|relative_rms| SourceSignal {
            relative_rms,
            low_share: 0.3,
            high_share: 0.3,
            layer_rms: vec![relative_rms],
        }),
        take: Some(0),
        level_db: SILENT_LEVEL_DB,
        peak_held_db: SILENT_LEVEL_DB,
    }
}

fn spl_of(sound: &str) -> Option<f32> {
    match sound {
        "frog" => Some(65.0),
        "robin" => Some(80.0),
        _ => None,
    }
}

/// Feed one sound's meter `input_db` after each of `steps` seconds.
fn fed(steps: &[(f32, f32)]) -> Ballistics {
    let mut meter = Ballistics::SILENT;
    for (input_db, seconds) in steps {
        meter.feed(*input_db, *seconds);
    }
    meter
}

/// The physics of what the meter reads: sound pressure at the listener is the
/// level at the reference distance, less 6 dB for every doubling of distance
/// (here the gain a source 10 m from a 1 m reference reports, -20 dB), and
/// half the calibrated RMS is 6.02 dB down.
#[test]
fn the_level_is_the_sounds_level_plus_the_gain_plus_how_far_the_signal_is_from_calibration() {
    assert!((heard_level_db(65.0, &source("frog", 0.0, Some(1.0))) - 65.0).abs() < 1e-4);
    assert!((heard_level_db(65.0, &source("frog", -20.0, Some(1.0))) - 45.0).abs() < 1e-4);
    assert!((heard_level_db(65.0, &source("frog", -20.0, Some(0.5))) - 38.98).abs() < 0.01);
    assert!(
        (heard_level_db(65.0, &source("frog", -20.0, None)) - 45.0).abs() < 1e-4,
        "with no signal measured, the sound's steady level"
    );
}

#[test]
fn a_sound_that_cannot_be_heard_reads_the_threshold_of_hearing() {
    let mut muted = source("frog", 0.0, Some(1.0));
    muted.muted = true;
    assert_eq!(heard_level_db(65.0, &muted), SILENT_LEVEL_DB);
    let mut resting = source("frog", 0.0, Some(1.0));
    resting.take = None;
    assert_eq!(heard_level_db(65.0, &resting), SILENT_LEVEL_DB);
    assert_eq!(
        heard_level_db(65.0, &source("frog", 0.0, Some(0.0))),
        SILENT_LEVEL_DB
    );
    assert_eq!(
        heard_level_db(65.0, &source("frog", -120.0, Some(1e-6))),
        SILENT_LEVEL_DB,
        "far below hearing is the floor, not a negative level"
    );
    assert_eq!(
        heard_level_db(65.0, &source("frog", f32::NAN, Some(1.0))),
        SILENT_LEVEL_DB
    );
}

#[test]
fn a_louder_input_is_shown_at_once() {
    let meter = fed(&[(40.0, 0.0), (65.0, 0.066)]);
    assert_eq!(meter.level_db, 65.0, "instant attack");
}

/// 20 dB a second: a second after a 70 dB reading of silence, the meter is at 50.
#[test]
fn a_falling_input_releases_at_twenty_decibels_a_second() {
    let meter = fed(&[(70.0, 0.0), (SILENT_LEVEL_DB, 1.0)]);
    assert!((meter.level_db - 50.0).abs() < 1e-4);
    let meter = fed(&[(70.0, 0.0), (SILENT_LEVEL_DB, 0.5)]);
    assert!((meter.level_db - 60.0).abs() < 1e-4);
    let mut steps = vec![(70.0, 0.0)];
    steps.extend(std::iter::repeat_n((SILENT_LEVEL_DB, 0.05), 20));
    assert!(
        (fed(&steps).level_db - 50.0).abs() < 1e-3,
        "many short steps release as fast as one long one"
    );
}

#[test]
fn the_release_stops_at_the_floor() {
    let meter = fed(&[(30.0, 0.0), (SILENT_LEVEL_DB, 60.0)]);
    assert_eq!(meter.level_db, SILENT_LEVEL_DB);
}

/// The peak stays for 2 s, then falls at the release rate until it meets the level.
#[test]
fn a_peak_is_held_for_two_seconds_and_then_falls() {
    let held = fed(&[(70.0, 0.0), (SILENT_LEVEL_DB, 1.9)]);
    assert_eq!(held.held_db, 70.0, "still held at 1.9 s");
    assert!(held.level_db < 35.0, "while the level has fallen");
    // The step that crosses the end of the hold falls for what is left after it.
    let past = fed(&[(70.0, 0.0), (SILENT_LEVEL_DB, 1.9), (SILENT_LEVEL_DB, 0.2)]);
    assert!(
        (past.held_db - 68.0).abs() < 1e-3,
        "0.1 s of fall: {past:?}"
    );
    let falling = fed(&[
        (70.0, 0.0),
        (SILENT_LEVEL_DB, 1.9),
        (SILENT_LEVEL_DB, 0.2),
        (SILENT_LEVEL_DB, 1.0),
    ]);
    assert!((falling.held_db - 48.0).abs() < 1e-3);
    let down = fed(&[
        (70.0, 0.0),
        (SILENT_LEVEL_DB, 1.9),
        (SILENT_LEVEL_DB, 0.2),
        (SILENT_LEVEL_DB, 10.0),
    ]);
    assert_eq!(
        down.held_db, SILENT_LEVEL_DB,
        "it meets the level at the floor"
    );
}

/// A reader that comes back after a long gap finds what the time did, as one
/// that read all along: a peak 3 s ago has fallen 20 dB a second for the one
/// second after its 2 s hold, and the level has gone the whole 3 s.
#[test]
fn a_long_gap_releases_the_level_and_the_peak_as_the_time_it_covers() {
    let after_gap = fed(&[(70.0, 0.0), (SILENT_LEVEL_DB, 3.0)]);
    assert!(
        (after_gap.level_db - 10.0).abs() < 1e-3,
        "3 s of release at 20 dB a second from 70: {after_gap:?}"
    );
    assert!(
        (after_gap.held_db - 50.0).abs() < 1e-3,
        "held 2 s, then 1 s at 20 dB: {after_gap:?}"
    );
    assert_eq!(after_gap.hold_left, 0.0, "the hold has expired");
    let after_three_seconds_of_a_quieter_sound = fed(&[(70.0, 0.0), (30.0, 3.0)]);
    assert_eq!(after_three_seconds_of_a_quieter_sound.level_db, 30.0);
    assert!((after_three_seconds_of_a_quieter_sound.held_db - 50.0).abs() < 1e-3);
    // And a reading is the same however the time was split into readings.
    let mut steps = vec![(70.0, 0.0)];
    steps.extend(std::iter::repeat_n((SILENT_LEVEL_DB, 0.0625), 48));
    let in_steps = fed(&steps);
    assert!(
        (in_steps.held_db - after_gap.held_db).abs() < 1e-3,
        "{in_steps:?}"
    );
    assert!((in_steps.level_db - after_gap.level_db).abs() < 1e-3);
}

#[test]
fn a_louder_peak_renews_the_hold() {
    let renewed = fed(&[
        (60.0, 0.0),
        (SILENT_LEVEL_DB, 1.5),
        (65.0, 0.1),
        (SILENT_LEVEL_DB, 1.5),
    ]);
    assert_eq!(
        renewed.held_db, 65.0,
        "1.5 s after the second peak is inside its hold"
    );
}

/// Whatever is fed, the peak is never under the level, and neither is under the floor.
#[test]
fn the_held_peak_is_never_below_the_level() {
    let mut meter = Ballistics::SILENT;
    let mut state = 12345u32;
    for _ in 0..2000 {
        // A cheap deterministic scatter of levels and step lengths.
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        let input = (state >> 16) as f32 / 65535.0 * 90.0;
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        let seconds = (state >> 16) as f32 / 65535.0 * 0.3;
        meter.feed(input, seconds);
        assert!(meter.held_db >= meter.level_db, "{meter:?}");
        assert!(meter.level_db >= SILENT_LEVEL_DB);
        assert!(
            meter.level_db >= input,
            "attack is instant: {meter:?} after {input}"
        );
    }
}

#[test]
fn update_gives_each_sound_its_own_meter_by_id() {
    let start = 0.0;
    let mut meters = LevelMeters::default();
    let mut frame = vec![
        source("frog", -20.0, Some(1.0)),
        source("robin", 0.0, Some(1.0)),
    ];
    meters.update(&mut frame, spl_of, false, start);
    assert!((frame[0].level_db - 45.0).abs() < 1e-4);
    assert!((frame[1].level_db - 80.0).abs() < 1e-4);
    assert_eq!(frame[1].peak_held_db, frame[1].level_db);

    // The robin falls silent: a second later it has released 20 dB, the frog is as it was.
    let mut later = vec![
        source("frog", -20.0, Some(1.0)),
        source("robin", 0.0, Some(0.0)),
    ];
    meters.update(&mut later, spl_of, false, start + 1.0);
    assert!((later[0].level_db - 45.0).abs() < 1e-4);
    assert!((later[1].level_db - 60.0).abs() < 1e-3);
    assert!(
        (later[1].peak_held_db - 80.0).abs() < 1e-4,
        "its peak is held"
    );
}

#[test]
fn a_voice_that_is_not_a_scene_sound_has_no_meter() {
    let mut meters = LevelMeters::default();
    let mut audition = source("preview", 0.0, Some(1.0));
    audition.sound = None;
    let mut unknown = source("nobody", 0.0, Some(1.0));
    unknown.level_db = 50.0;
    let mut frame = vec![audition, unknown];
    meters.update(&mut frame, spl_of, false, 0.0);
    assert!(frame
        .iter()
        .all(|source| source.level_db == SILENT_LEVEL_DB));
    assert!(frame
        .iter()
        .all(|source| source.peak_held_db == SILENT_LEVEL_DB));
}

/// A paused scene stands still: nothing reaches the listener, whatever the last frame measured.
#[test]
fn a_paused_scene_reads_silent_and_releases() {
    let start = 0.0;
    let mut meters = LevelMeters::default();
    let mut playing = vec![source("robin", 0.0, Some(1.0))];
    meters.update(&mut playing, spl_of, false, start);
    let mut paused = vec![source("robin", 0.0, Some(1.0))];
    meters.update(&mut paused, spl_of, true, start + 0.5);
    assert!((paused[0].level_db - 70.0).abs() < 1e-3);
}

#[test]
fn a_sound_taken_out_loses_its_meter_and_starts_from_silence_when_it_returns() {
    let start = 0.0;
    let mut meters = LevelMeters::default();
    meters.update(&mut [source("robin", 0.0, Some(1.0))], spl_of, false, start);
    meters.update(
        &mut [source("frog", 0.0, Some(1.0))],
        spl_of,
        false,
        start + 0.01,
    );
    assert!(!meters.meters.contains_key("robin"));
    let mut back = vec![source("robin", 0.0, Some(0.0))];
    meters.update(&mut back, spl_of, false, start + 0.02);
    assert_eq!(
        back[0].level_db, SILENT_LEVEL_DB,
        "no 80 dB left from before"
    );
}
