//! Each measure on a signal whose answer is known by hand, at 8 kHz so that
//! minutes of it are cheap. What is asserted are relations the signal fixes,
//! not values chosen after the fact.

use super::*;
use crate::report::LongSpan;
use crate::test_signals::tones_at;

const RATE: u32 = 8000;
/// A3, C#4, E4: an A major chord, and D4, F#4, A4: a D major chord, with no
/// note in common (A4 is the next octave of A3, not the same note).
const CHORD_A: [(f64, f64); 3] = [(220.0, 0.1), (277.18, 0.1), (329.63, 0.1)];
const CHORD_B: [(f64, f64); 3] = [(293.66, 0.1), (369.99, 0.1), (440.0, 0.1)];

fn measured(samples: &[f32], channels: usize) -> Option<LongSpan> {
    long_span(
        &Signal {
            interleaved: samples,
            channels,
            sample_rate: RATE,
            channel_names: Vec::new(),
        },
        &Settings::default(),
    )
}

fn mono(samples: &[f32]) -> LongSpan {
    measured(samples, 1).expect("long enough")
}

/// 30 s windows: a boundary at `seconds` is window `seconds / 30`.
fn near(found: f64, wanted: f64) -> bool {
    (found - wanted).abs() <= 30.0
}

/// One chord for five minutes: every window is the same notes, so every pair
/// at every lag is alike, nothing is novel, and nothing changes.
#[test]
fn a_steady_chord_is_alike_at_every_distance_and_has_no_change() {
    let span = mono(&tones_at(RATE, 300.0, &CHORD_A));
    assert_eq!(span.windows.len(), 10);
    assert!(!span.likeness_by_lag.is_empty());
    for lag in &span.likeness_by_lag {
        assert!(lag.notes.minimum > 0.999, "{lag:?}");
        assert!(lag.layers.maximum_decibels < 0.05, "{lag:?}");
    }
    assert!(span.change_points.is_empty());
    assert!(span.novelty.iter().all(|value| value.abs() < 1e-3));
    assert!(span
        .similarity
        .iter()
        .enumerate()
        .all(|(index, row)| (row[index] - 1.0).abs() < 1e-9));
    // One of the chord's three notes' classes leads, with about a third.
    let window = &span.windows[0];
    assert!(["A", "C#", "E"].contains(&window.tonal_centre.as_str()));
    assert!(window.tonal_centre_share > 0.3 && window.tonal_centre_share < 0.4);
    assert_eq!(span.drift.tonal_centre_changes_per_hour, 0.0);
    // The lags that fit among ten windows: 30 s, 1, 2 and 4 min.
    let lags: Vec<f64> = span
        .likeness_by_lag
        .iter()
        .map(|lag| lag.lag_seconds)
        .collect();
    assert_eq!(lags, [30.0, 60.0, 120.0, 240.0]);
}

/// Two chords with no note in common, five minutes each: one change point at
/// five minutes, give or take a window, the likeness across it near 0, within
/// each chord near 1, and the lags that cross the join pay for it.
#[test]
fn two_chords_have_one_change_point_where_they_meet() {
    let samples: Vec<f32> = tones_at(RATE, 300.0, &CHORD_A)
        .into_iter()
        .chain(tones_at(RATE, 300.0, &CHORD_B))
        .collect();
    let span = mono(&samples);
    assert_eq!(span.change_points.len(), 1, "{:?}", span.novelty);
    let point = span.change_points[0];
    assert!(near(point.seconds, 300.0), "{}", point.seconds);
    assert!(point.novelty > 0.9, "{point:?}");
    assert!(point.likeness_drop > 0.9, "{point:?}");
    // Window 9 is the last of the first chord, 10 the first of the second.
    assert!(span.similarity[9][10] < 0.05);
    assert!(span.similarity[0][9] > 0.999 && span.similarity[10][19] > 0.999);
    // At 30 s one pair in nineteen crosses: the least alike is the join,
    // the mean stays near 1. At 4 min nearly half do.
    let first = &span.likeness_by_lag[0];
    assert!(
        first.notes.minimum < 0.05 && first.notes.mean > 0.9,
        "{first:?}"
    );
    let last = span.likeness_by_lag.last().expect("lags");
    assert!(last.notes.mean < first.notes.mean - 0.2, "{last:?}");
    // The tonal centre changed once, between two files' chords.
    assert!(span.drift.tonal_centre_changes_per_hour > 0.0);
}

/// Two chords crossfaded in power over two minutes: still one change, at the
/// middle of the fade (6 min), but a turn of minutes, not of a window. By
/// hand: with linear power fading `u` from 0 to 1 the likeness to the first
/// chord is (1−u)/√((1−u)²+u²), which is 90 % of its drop at u = 0.326 and
/// 10 % at u = 0.909: 0.58 of the fade, 70 s of the 120 s.
#[test]
fn a_slow_fade_is_one_change_that_takes_a_while() {
    let fade = 120.0;
    let from = tones_at(RATE, fade, &CHORD_A);
    let to = tones_at(RATE, fade, &CHORD_B);
    let crossfade = from.iter().zip(&to).enumerate().map(|(index, (a, b))| {
        let u = index as f64 / from.len() as f64;
        (a * (1.0 - u).sqrt() as f32) + (b * u.sqrt() as f32)
    });
    let samples: Vec<f32> = tones_at(RATE, 300.0, &CHORD_A)
        .into_iter()
        .chain(crossfade)
        .chain(tones_at(RATE, 300.0, &CHORD_B))
        .collect();
    let span = mono(&samples);
    assert_eq!(span.change_points.len(), 1, "{:?}", span.novelty);
    let point = span.change_points[0];
    assert!(near(point.seconds, 360.0), "{}", point.seconds);
    let turn = point.turn_seconds.expect("a turn");
    // Slower than a switch, so less novel (0.45 measured), still far over
    // what steady material scatters to.
    assert!(point.novelty > 0.3 && point.novelty < 0.9, "{point:?}");
    assert!(
        (turn - 0.58 * fade).abs() <= 30.0,
        "the turn takes {turn} s, by hand 70"
    );

    // The hard switch of the test above takes under a window.
    let hard: Vec<f32> = tones_at(RATE, 300.0, &CHORD_A)
        .into_iter()
        .chain(tones_at(RATE, 300.0, &CHORD_B))
        .collect();
    let hard_turn = mono(&hard).change_points[0].turn_seconds.expect("a turn");
    assert!(hard_turn <= 30.0, "{hard_turn}");
    assert!(turn > 2.0 * hard_turn);
}

/// A tone 40 cents sharp of A4 reads +40 in every window; a chord on 440
/// reads 0.
#[test]
fn tuning_is_read_in_cents_from_the_nearest_note() {
    let sharp = 440.0 * 2f64.powf(0.4 / 12.0);
    let span = mono(&tones_at(RATE, 240.0, &[(sharp, 0.2)]));
    for window in &span.windows {
        let cents = window.tuning_cents.expect("a tone is a peak");
        assert!((cents - 40.0).abs() < 3.0, "{cents}");
    }
    let drift = &span.drift;
    assert!((drift.tuning_median_cents.expect("tuned") - 40.0).abs() < 3.0);

    // A flat chord: every note 25 cents under equal temperament.
    let flat = 2f64.powf(-0.25 / 12.0);
    let chord: Vec<(f64, f64)> = CHORD_A
        .iter()
        .map(|(frequency, amplitude)| (frequency * flat, *amplitude))
        .collect();
    let span = mono(&tones_at(RATE, 240.0, &chord));
    let cents = span.windows[3].tuning_cents.expect("peaks");
    assert!((cents + 25.0).abs() < 3.0, "{cents}");
    // And the same chord at concert pitch reads about 0 (the chord's own
    // just-tuned notes: 277.18 and 329.63 are the equal-tempered ones).
    let span = mono(&tones_at(RATE, 240.0, &CHORD_A));
    assert!(span.windows[3].tuning_cents.expect("peaks").abs() < 3.0);
}

/// A tone's level, brightness, band balance, octave and class, each fixed by
/// the tone: 1 kHz at −20 dBFS is LAeq −20 (A-weighting is 0 dB there), a
/// centroid of 1 kHz, all its power in the middle band; 220 Hz is A in
/// octave 3.
#[test]
fn a_tone_reads_its_level_colour_octave_and_class() {
    let span = mono(&tones_at(RATE, 240.0, &[(1000.0, 0.1 * 2f64.sqrt())]));
    let window = &span.windows[2];
    assert!((window.laeq + 20.0).abs() < 0.1, "{}", window.laeq);
    assert!((window.centroid_hertz - 1000.0).abs() < 10.0);
    assert!(window.bands.middle_decibels > -0.1);
    assert!(window.bands.sub_decibels < -40.0);
    assert_eq!(span.unit, crate::report::LevelUnit::FullScale);

    let span = mono(&tones_at(RATE, 240.0, &[(220.0, 0.2)]));
    let window = &span.windows[2];
    assert_eq!(window.tonal_centre, "A");
    assert!(window.tonal_centre_share > 0.9);
    assert_eq!(window.loudest_octave, 3);
    // 220 Hz is in the low band: 60 to 250 Hz.
    assert!(window.bands.low_decibels > -0.5);
}

/// The calibration shifts the level into dB SPL; two ears are averaged, and
/// a tone in antiphase between them does not cancel.
#[test]
fn two_ears_are_averaged_not_summed_and_never_cancel() {
    let tone = tones_at(RATE, 240.0, &[(1000.0, 0.1 * 2f64.sqrt())]);
    let samples: Vec<f32> = tone.iter().flat_map(|sample| [*sample, -*sample]).collect();
    let span = long_span(
        &Signal {
            interleaved: &samples,
            channels: 2,
            sample_rate: RATE,
            channel_names: Vec::new(),
        },
        &Settings {
            full_scale_db_spl: Some(114.0),
        },
    )
    .expect("long enough");
    assert_eq!(span.unit, crate::report::LevelUnit::SoundPressureLevel);
    // −20 dBFS + 114: the report's own overall LAeq for these ears.
    assert!((span.windows[1].laeq - 94.0).abs() < 0.1);
    assert!((span.windows[1].centroid_hertz - 1000.0).abs() < 10.0);
}

/// Under four minutes there is no long span, and at four minutes there is.
#[test]
fn a_short_file_has_none() {
    assert!(measured(&tones_at(RATE, 239.0, &CHORD_A), 1).is_none());
    assert!(measured(&tones_at(RATE, 240.0, &CHORD_A), 1).is_some());
}

/// The section survives JSON, which the comparison reads back.
#[test]
fn the_long_span_round_trips_through_json() {
    let span = mono(&tones_at(RATE, 240.0, &CHORD_A));
    let text = serde_json::to_string(&span).expect("serialises");
    let back: LongSpan = serde_json::from_str(&text).expect("reads back");
    assert_eq!(back, span);
}
