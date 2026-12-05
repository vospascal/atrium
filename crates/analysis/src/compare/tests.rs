//! The comparison's acceptance checks (docs/compare-plan.md, "How we know it
//! is right") that need no render or recording: signals whose differences
//! are known by hand. The ones that render the meadow's wind or read a
//! blackbird take are in the engine, `src/offline/tests/comparison.rs`.

use serde_json::Value;

use super::*;
use crate::signal::Settings;
use crate::test_signals::{interleave, Noise, RATE};

fn report(interleaved: &[f32], channels: usize, full_scale_db_spl: Option<f64>) -> Report {
    crate::analyse(
        &Signal {
            interleaved,
            channels,
            sample_rate: RATE,
            channel_names: Vec::new(),
        },
        &Settings { full_scale_db_spl },
    )
}

fn compared<'a>(name: &str, report: &'a Report, timeline: Option<&str>) -> Compared<'a> {
    Compared {
        name: name.to_owned(),
        heading: format!("{name}, a test signal"),
        report,
        halves: None,
        timeline: timeline.map(str::to_owned),
        signal: None,
    }
}

/// The two halves of one channel, analysed apart.
fn halves(samples: &[f32]) -> [Report; 2] {
    let middle = samples.len() / 2;
    [
        report(&samples[..middle], 1, None),
        report(&samples[middle..], 1, None),
    ]
}

/// Two independent ears of white noise, `seconds` long.
fn stereo_noise(seed: u64, seconds: f64) -> Vec<f32> {
    let mut noise = Noise::new(seed);
    let left = noise.white(0.05, seconds);
    let right = noise.white(0.05, seconds);
    interleave(&[&left, &right])
}

/// Every number named `name` anywhere in `value`.
fn every(value: &Value, name: &str, found: &mut Vec<f64>) {
    match value {
        Value::Object(fields) => {
            for (key, field) in fields {
                if key == name {
                    if let Some(number) = field.as_f64() {
                        found.push(number);
                    }
                }
                every(field, name, found);
            }
        }
        Value::Array(items) => items.iter().for_each(|item| every(item, name, found)),
        _ => {}
    }
}

/// The same file against itself: every difference in the JSON is 0, every
/// texture class identical (no finite SNR), and the two line up, the
/// largest difference over time 0.
#[test]
fn a_file_against_itself() {
    let samples = stereo_noise(3, 20.0);
    let found = report(&samples, 2, None);
    let file = compared("noise", &found, Some("scene, seed 1, 0-20 s"));
    let comparison = compare(&file, std::slice::from_ref(&file));
    let other = &comparison.others[0];
    let json = serde_json::to_value(&comparison).expect("serialises");

    let mut differences = Vec::new();
    every(&json, "difference", &mut differences);
    assert!(differences.len() > 100, "{} differences", differences.len());
    assert!(differences.iter().all(|difference| *difference == 0.0));
    assert_eq!(other.colour.rms_difference_decibels, 0.0);
    assert_eq!(other.colour.centroid_hertz.ratio, Some(1.0));
    assert_eq!(other.texture.level_removed_decibels, 0.0);
    for class in &other.texture.classes {
        assert_eq!(class.snr_decibels, None, "{:?}", class.class);
        assert!(class.converged && class.largest.is_empty());
    }
    assert!(other.lines_up);
    assert_eq!(other.over_time.largest_laf.unwrap().values.difference, 0.0);
    assert_eq!(
        other.over_time.largest_width.unwrap().values.difference,
        0.0
    );
    assert!(other
        .space
        .as_ref()
        .is_some_and(|space| !space.width_noticeable));
    assert_eq!(other.level.absolute, None);
}

/// The same noise 10 dB louder, both uncalibrated: shape, colour, texture
/// and space the same (to rounding: the louder file's samples are the
/// quieter's times 10^0.5 in f32), absolute level not compared. The texture
/// is the same once the 10 dB is taken out of M1: every class's SNR far
/// above the paper's 30 dB.
///
/// Both calibrated at 100 dB SPL for RMS 1.0, LAeq differs by 10.0 dB, beyond
/// the 1 dB just-noticeable difference.
#[test]
fn the_same_noise_ten_decibels_louder() {
    let quiet = stereo_noise(4, 20.0);
    let gain = 10f32.powf(0.5);
    let loud: Vec<f32> = quiet.iter().map(|sample| sample * gain).collect();
    let (first, second) = (report(&quiet, 2, None), report(&loud, 2, None));
    let comparison = compare(
        &compared("quiet", &first, None),
        &[compared("loud", &second, None)],
    );
    let other = &comparison.others[0];
    assert_eq!(other.level.absolute, None);
    let level = &other.level;
    for shape in [
        level.l10_minus_l90,
        level.lafmax_over_while_sounding,
        level.crest_decibels,
        level.lc_minus_la,
    ] {
        assert!(shape.difference.abs() < 1e-4, "{shape:?}");
    }
    assert!(other.colour.rms_difference_decibels < 1e-4);
    assert!(other.colour.tilt_decibels_per_octave.difference.abs() < 1e-4);
    assert!((other.colour.centroid_hertz.ratio.unwrap() - 1.0).abs() < 1e-6);
    assert!((other.texture.level_removed_decibels - 10.0).abs() < 1e-4);
    for class in &other.texture.classes {
        assert!(
            class.snr_decibels.is_none_or(|snr| snr > 60.0),
            "{:?}: {:?}",
            class.class,
            class.snr_decibels
        );
    }
    let space = other.space.as_ref().expect("two channels");
    assert!(space.width.unwrap().difference.abs() < 1e-4);
    for band in &space.octave_bands {
        assert!(band.iacc.unwrap().difference.abs() < 1e-4);
        assert!(band.envelope_coherence.unwrap().difference.abs() < 1e-4);
    }
    for percentile in &other.over_time.laf_exceeded {
        assert!(percentile.values.difference.abs() < 1e-4);
    }
    assert!(other.over_time.laf_relative_to_l50);

    let (first, second) = (
        report(&quiet, 2, Some(100.0)),
        report(&loud, 2, Some(100.0)),
    );
    let comparison = compare(
        &compared("quiet", &first, None),
        &[compared("loud", &second, None)],
    );
    let absolute = comparison.others[0]
        .level
        .absolute
        .clone()
        .expect("both calibrated");
    assert!(
        (absolute.laeq.difference - 10.0).abs() < 1e-3,
        "{absolute:?}"
    );
    assert!(absolute.laeq_noticeable && absolute.leq_noticeable);
    assert!(!comparison.others[0].over_time.laf_relative_to_l50);
}

/// White against pink noise. White's third octaves rise 10·log10(2) =
/// 3.01 dB per octave (a band's power is its width), pink's are flat, so
/// the tilt differs by −3.0 dB per octave.
///
/// Both are Gaussian, so the spread and peakedness of every subband
/// envelope are alike: M2 and M4 at or above 20 dB. M1 is far below and
/// beyond the scatter: the envelope means are the spectrum (the paper's own
/// reading of them), and pink against white is a different spectrum. M3
/// lies between (15.5 dB against a scatter floor of 19.3 when measured):
/// most subbands' skewness is near zero (−0.04 at 6 kHz), so a small shift
/// is a large part of Σ s², and skewness does shift with the spectrum within
/// a band: in the lowpass subband pink's power crowds at the bottom (35 Hz:
/// −0.40 against −0.50), and in the wide ones the 200 Hz envelope lowpass
/// smooths a tilted band differently. Expected here: above 10 dB, well
/// clear of M1.
#[test]
fn white_against_pink_noise() {
    let mut noise = Noise::new(9);
    let white = noise.white(0.1, 30.0);
    let pink = noise.pink(0.1, 30.0);
    let (first, second) = (report(&white, 1, None), report(&pink, 1, None));
    let white_halves = halves(&white);
    let comparison = compare(
        &Compared {
            halves: Some([&white_halves[0], &white_halves[1]]),
            ..compared("white", &first, None)
        },
        &[compared("pink", &second, None)],
    );
    let other = &comparison.others[0];
    let tilt = other.colour.tilt_decibels_per_octave;
    assert!((tilt.difference + 3.0).abs() <= 0.1, "{tilt:?}");
    let class = |wanted: TextureClass| {
        other
            .texture
            .classes
            .iter()
            .find(|found| found.class == wanted)
            .expect("every class")
    };
    for wanted in [TextureClass::Variance, TextureClass::Kurtosis] {
        assert!(class(wanted).converged, "{:?}", class(wanted));
    }
    let mean = class(TextureClass::EnvelopeMean);
    assert!(!mean.converged && !mean.within_scatter, "{mean:?}");
    let skewness = class(TextureClass::Skewness);
    assert!(
        skewness.snr_decibels.unwrap() > 10.0
            && skewness.snr_decibels.unwrap() > mean.snr_decibels.unwrap(),
        "{skewness:?}"
    );
}

/// Two takes of one white noise, different seeds, 30 s each: what the
/// scatter floor is for. C and C1 fall far below the paper's 20 dB by
/// chance alone (measured: C 7.8, C1 4.3 dB), and every class lies within
/// the floor the reference's halves give (measured: from 1.2 dB below it,
/// M2, to 3.4 dB above, M4).
#[test]
fn two_takes_of_one_noise_differ_only_by_scatter() {
    let first_samples = Noise::new(21).white(0.1, 30.0);
    let second_samples = Noise::new(22).white(0.1, 30.0);
    let (first, second) = (
        report(&first_samples, 1, None),
        report(&second_samples, 1, None),
    );
    let first_halves = halves(&first_samples);
    let comparison = compare(
        &Compared {
            halves: Some([&first_halves[0], &first_halves[1]]),
            ..compared("first", &first, None)
        },
        &[compared("second", &second, None)],
    );
    let classes = &comparison.others[0].texture.classes;
    let correlation = &classes[4];
    assert_eq!(correlation.class, TextureClass::Correlation);
    assert!(!correlation.converged, "{correlation:?}");
    for class in classes {
        assert!(class.within_scatter, "{class:?}");
    }
}

/// Noise against the same noise swung fully at 4 Hz: the modulation power
/// differs, most at the filter centred nearest 4 Hz, 0.5·400^(7/19) =
/// 4.55 Hz (its neighbour 3.32 Hz is further on a log scale).
#[test]
fn noise_against_noise_modulated_at_four_hertz() {
    let steady = Noise::new(5).white(0.1, 20.0);
    let swinging: Vec<f32> = steady
        .iter()
        .enumerate()
        .map(|(index, sample)| {
            let time = index as f64 / RATE as f64;
            (*sample as f64 * (1.0 + (std::f64::consts::TAU * 4.0 * time).sin())) as f32
        })
        .collect();
    let (first, second) = (report(&steady, 1, None), report(&swinging, 1, None));
    let comparison = compare(
        &compared("steady", &first, None),
        &[compared("swinging", &second, None)],
    );
    let power = comparison.others[0]
        .texture
        .classes
        .iter()
        .find(|class| class.class == TextureClass::ModulationPower)
        .expect("a class");
    assert!(power.snr_decibels.unwrap() < 20.0, "{power:?}");
    assert!(!power.converged);
    let expected = 0.5 * 400f64.powf(7.0 / 19.0);
    assert!((expected - 4.55).abs() < 0.01);
    assert!(
        (power.largest[0].hertz - expected).abs() < 1e-9,
        "{power:?}"
    );
}

/// A report read back from its JSON compares as the report itself: the
/// JSON carries every number the comparison reads, to the last bit.
#[test]
fn a_report_against_its_json() {
    let first_samples = stereo_noise(6, 10.0);
    let second_samples = stereo_noise(7, 10.0);
    let first = report(&first_samples, 2, None);
    let second = report(&second_samples, 2, Some(94.0));
    let text = serde_json::to_string(&second).expect("serialises");
    let read: Report = serde_json::from_str(&text).expect("reads");
    let reference = compared("first", &first, None);
    assert_eq!(
        compare(&reference, &[compared("second", &second, None)]),
        compare(&reference, &[compared("second", &read, None)])
    );
}

/// Files line up only when both name one timeline and are as long.
#[test]
fn what_lines_up() {
    let samples = stereo_noise(8, 2.0);
    let found = report(&samples, 2, None);
    let shorter = report(&samples[..samples.len() / 2], 2, None);
    let render = |report| compared("render", report, Some("meadow, seed 1, 0-2 s"));
    assert!(lines_up(&render(&found), &render(&found)));
    assert!(!lines_up(&render(&found), &render(&shorter)));
    assert!(!lines_up(
        &compared("recording", &found, None),
        &compared("recording", &found, None)
    ));
    assert!(!lines_up(
        &render(&found),
        &compared("render", &found, Some("meadow, seed 2, 0-2 s"))
    ));
}

/// The summary names every file and its colour, says what was not
/// compared and why, and gives each texture class a row.
#[test]
fn the_summary_reads_alone() {
    let first_samples = stereo_noise(10, 6.0);
    let second_samples = Noise::new(11).white(0.05, 6.0);
    let first = report(&first_samples, 2, None);
    let second = report(&second_samples, 1, None);
    let comparison = compare(
        &compared("stereo", &first, None),
        &[compared("mono", &second, None)],
    );
    let text = comparison_summary(&comparison);
    assert!(
        text.contains("ref (black)") && text.contains("1 (blue)"),
        "{text}"
    );
    assert!(text.contains("absolute level not compared for stereo, mono"));
    assert!(text.contains("space       not compared"));
    for label in [
        "M1 envelope mean",
        "M4 kurtosis",
        "C1 modulation",
        "LAF distribution",
    ] {
        assert!(text.contains(label), "{label}:\n{text}");
    }
}

/// `seconds` of a tone at `frequency` whose pitch swings `cents` either
/// side at 0.2 Hz.
fn wandering(frequency: f64, cents: f64, seconds: f64) -> Vec<f32> {
    let mut phase = 0.0f64;
    (0..(seconds * RATE as f64) as usize)
        .map(|index| {
            let time = index as f64 / RATE as f64;
            let swing = (std::f64::consts::TAU * 0.2 * time).sin();
            phase +=
                std::f64::consts::TAU * frequency * 2f64.powf(cents * swing / 1200.0) / RATE as f64;
            (0.2 * phase.sin()) as f32
        })
        .collect()
}

/// A steady 100 Hz and 300 Hz against the same 100 Hz with the 300 Hz
/// wandering ±10 cents: both partials pair up, the 100 Hz one the same, the
/// 300 Hz one 10/√2 = 7.07 cents more wander and a wider band. Neither
/// pulses; nothing is detuned (one channel each, so not even asked).
#[test]
fn a_steady_tone_against_a_wandering_one() {
    let seconds = 40.0;
    let low = crate::test_signals::sine(100.0, 0.3, seconds);
    let mix = |high: Vec<f32>| -> Vec<f32> { low.iter().zip(&high).map(|(a, b)| a + b).collect() };
    let steady = report(&mix(wandering(300.0, 0.0, seconds)), 1, None);
    let moving = report(&mix(wandering(300.0, 10.0, seconds)), 1, None);
    let comparison = compare(
        &compared("steady", &steady, None),
        &[compared("wandering", &moving, None)],
    );
    let movement = &comparison.others[0].movement;
    assert_eq!(movement.matched_partials.len(), 2, "{movement:#?}");
    let low_pair = &movement.matched_partials[0];
    let high_pair = &movement.matched_partials[1];
    assert!((low_pair.frequency_hertz.reference - 100.0).abs() < 0.05);
    let low_wander = low_pair
        .pitch_standard_deviation_cents
        .expect("long")
        .difference;
    assert!(low_wander.abs() < 0.2, "{low_wander}");
    let high_wander = high_pair
        .pitch_standard_deviation_cents
        .expect("long")
        .difference;
    assert!((high_wander - 7.07).abs() < 0.5, "{high_wander}");
    assert!(high_pair.width_hertz.difference > 1.5, "{high_pair:?}");
    assert!(movement.partials.detuned.is_none());
    assert!(movement.pulse.reference.is_none() && movement.pulse.other.is_none());
    let text = comparison_summary(&comparison);
    assert!(text.contains("median pitch sd (cents)"), "{text}");
    assert!(text.contains("same partials, file - ref"), "{text}");
}

/// A steady 500 Hz tone against the same tone swung ±50 % at 4 Hz: only the
/// other pulses, at 4 Hz, so the pulse's differences are not taken.
#[test]
fn a_tone_against_its_pulsed_twin() {
    let seconds = 20.0;
    let tone = crate::test_signals::sine(500.0, 0.3, seconds);
    let pulsed: Vec<f32> = tone
        .iter()
        .enumerate()
        .map(|(index, sample)| {
            let time = index as f64 / RATE as f64;
            (*sample as f64 * (1.0 + 0.5 * (std::f64::consts::TAU * 4.0 * time).sin())) as f32
        })
        .collect();
    let first = report(&tone, 1, None);
    let second = report(&pulsed, 1, None);
    let comparison = compare(
        &compared("steady", &first, None),
        &[compared("pulsed", &second, None)],
    );
    let pulse = &comparison.others[0].movement.pulse;
    assert!(pulse.reference.is_none(), "{pulse:?}");
    let found = pulse.other.as_ref().expect("the twin pulses");
    assert!((found.rate_hertz - 4.0).abs() < 0.01, "{found:?}");
    assert!(pulse.rate_hertz.is_none());
}

/// Add to `signal` a ping at `frequency` Hz of peak `amplitude` from
/// `start` s, falling 20 dB in `ring` s, with a 3 ms raised-cosine attack.
fn add_ping(signal: &mut [f32], frequency: f64, amplitude: f64, start: f64, ring: f64) {
    let rate = RATE as f64;
    let attack = 0.003;
    let first = (start * rate).round() as usize;
    for (index, sample) in signal.iter_mut().enumerate().skip(first) {
        let since = (index - first) as f64 / rate;
        let envelope = if since < attack {
            0.5 - 0.5 * (std::f64::consts::PI * since / attack).cos()
        } else {
            1.0
        };
        let decay = 10f64.powf(-since / ring);
        *sample +=
            (amplitude * envelope * decay * (std::f64::consts::TAU * frequency * since).sin())
                as f32;
    }
}

/// 26 s of a quiet 220 Hz pad (A3) with pings every `gap` s from 1 s to
/// 24 s, cycling through C5, E5 and G5 (so a note returns no sooner than
/// 1.5 s, after its one-second history), each ringing 20 dB in 0.3 s.
fn pings_over_a_pad(gap: f64) -> Vec<f32> {
    let notes = [523.25, 659.26, 783.99];
    let mut signal = crate::test_signals::sine(220.0, 0.05, 26.0);
    let pings = ((24.0 - 1.0) / gap).round() as usize + 1;
    for index in 0..pings {
        let start = 1.0 + index as f64 * gap;
        add_ping(&mut signal, notes[index % notes.len()], 0.05, start, 0.3);
    }
    signal
}

/// Pings every 0.5 s (47 of them) against itself and against pings every
/// 1.0 s (24), both over the same pad in 26 s files.
///
/// Against itself: every foreground difference 0, the strikes' frequency
/// ratio 1, the beats the same, each octave's leads the same on both sides.
///
/// Against the sparser train: 47 against 24 strikes in 26 s, 108.5 against
/// 55.4 a minute (−53.1); gaps 0.5 against 1.0 s; beats of 0.5 and 1.0 s
/// (strikes every second cohere at 1, 2, 3 … Hz, and the beat is the slowest);
/// both ring 0.3 s. Both trains' median note is E5 (47 strikes: 16 C5, 16
/// E5, 15 G5; 24: eight each), so the ratio is 1. Neither has a swell of
/// noise. The pad's A3 leads octave 3 in both.
#[test]
fn pings_against_half_as_many() {
    let dense = report(&pings_over_a_pad(0.5), 1, None);
    let sparse = report(&pings_over_a_pad(1.0), 1, None);
    let comparison = compare(
        &compared("dense", &dense, None),
        &[
            compared("dense", &dense, None),
            compared("sparse", &sparse, None),
        ],
    );

    let itself = &comparison.others[0].foreground;
    let strikes = &itself.strikes;
    assert_eq!(strikes.per_minute.difference, 0.0);
    for found in [
        strikes.gap_median_seconds,
        strikes.ring_median_seconds,
        strikes.prominence_median_decibels,
        strikes.beat_period_seconds,
    ] {
        assert_eq!(found.expect("both have it").difference, 0.0, "{strikes:?}");
    }
    assert_eq!(strikes.frequency_median_hertz.unwrap().ratio, Some(1.0));
    assert_eq!(strikes.reference_beat, strikes.other_beat);
    assert_eq!(itself.noise_swells.per_minute.difference, 0.0);
    assert!(!itself.leading_notes.is_empty());
    for octave in &itself.leading_notes {
        assert_eq!(octave.reference, octave.other, "{octave:?}");
        assert_eq!(octave.relative_decibels_median.unwrap().difference, 0.0);
    }

    let against = &comparison.others[1].foreground;
    let strikes = &against.strikes;
    let expected = (24.0 - 47.0) / 26.0 * 60.0;
    assert!(
        (strikes.per_minute.difference - expected).abs() < 0.01,
        "{strikes:?}"
    );
    let gap = strikes.gap_median_seconds.expect("both have gaps");
    assert!((gap.reference - 0.5).abs() <= 0.02, "{gap:?}");
    assert!((gap.difference - 0.5).abs() <= 0.02, "{gap:?}");
    let beat = strikes.beat_period_seconds.expect("both keep a beat");
    assert!((beat.reference - 0.5).abs() <= 0.01, "{beat:?}");
    assert!((beat.other - 1.0).abs() <= 0.02, "{beat:?}");
    let ring = strikes.ring_median_seconds.expect("both ring");
    assert!((ring.reference - 0.3).abs() <= 0.05, "{ring:?}");
    assert!(ring.difference.abs() <= 0.05, "{ring:?}");
    let frequency = strikes.frequency_median_hertz.expect("both strike");
    assert!((frequency.reference - 659.26).abs() <= 2.0, "{frequency:?}");
    assert!(
        (frequency.ratio.unwrap() - 1.0).abs() <= 0.005,
        "{frequency:?}"
    );
    let swells = &against.noise_swells;
    assert_eq!(swells.per_minute.difference, 0.0);
    assert!(swells.low_median_hertz.is_none() && swells.rise_median_seconds.is_none());
    let third = against
        .leading_notes
        .iter()
        .find(|octave| octave.octave == 3)
        .expect("the pad's octave");
    for side in [&third.reference, &third.other] {
        let lead = side.as_ref().expect("both hold the pad").notes[0];
        assert_eq!(crate::notes::note_name(i32::from(lead.midi)), "A3");
    }

    let text = comparison_summary(&comparison);
    for wanted in [
        "struck notes per minute",
        "ref: a beat every 0.50",
        "s (120 a minute)",
        "2: a beat every 1.00",
        "s (60 a minute)",
        "leads C3-B3",
    ] {
        assert!(text.contains(wanted), "{wanted}:\n{text}");
    }
    let alone = crate::summary("dense", &dense);
    for wanted in [
        "47 notes struck and ringing out",
        "notes C5 to G5",
        "commonest 16 C5, 16 E5, 15 G5",
        "a beat every 0.50",
        "s (120 /min)",
        "none: no swell of noise",
    ] {
        assert!(alone.contains(wanted), "{wanted}:\n{alone}");
    }
}

/// Three swells of white noise 12 dB over a white bed (in every band),
/// rising over 2 s and falling over 3 s, peaking at 10, 20 and 30 s of a
/// 40 s file, against itself and against the bed alone. Against itself:
/// every swell difference 0, the edges' ratios 1. Against the bed: 4.5
/// swells a minute against none, and no medians to compare. The swells
/// fill every third octave from the 500 Hz band (lower edge 10^2.65 = 446.7 Hz) to the
/// 16 kHz band (upper edge 17.8 kHz), base-ten edges.
#[test]
fn swells_of_noise_against_none() {
    let mut noise = Noise::new(31);
    let bed = noise.white(0.01, 40.0);
    let layer = noise.white(0.04, 40.0);
    let swelling: Vec<f32> = bed
        .iter()
        .zip(&layer)
        .enumerate()
        .map(|(index, (bed_sample, layer_sample))| {
            let time = index as f64 / RATE as f64;
            let gain: f64 = [10.0, 20.0, 30.0]
                .iter()
                .map(|peak| {
                    let offset = time - peak;
                    if (-2.0..=0.0).contains(&offset) {
                        (1.0 + (std::f64::consts::PI * offset / 2.0).cos()) / 2.0
                    } else if offset > 0.0 && offset <= 3.0 {
                        (1.0 + (std::f64::consts::PI * offset / 3.0).cos()) / 2.0
                    } else {
                        0.0
                    }
                })
                .sum();
            bed_sample + (gain * *layer_sample as f64) as f32
        })
        .collect();
    let swells = report(&swelling, 1, None);
    let steady = report(&bed, 1, None);
    let comparison = compare(
        &compared("swells", &swells, None),
        &[
            compared("swells", &swells, None),
            compared("bed", &steady, None),
        ],
    );

    let itself = &comparison.others[0].foreground.noise_swells;
    assert_eq!(itself.per_minute.difference, 0.0);
    for found in [itself.low_median_hertz, itself.high_median_hertz] {
        assert_eq!(found.expect("both swell").ratio, Some(1.0), "{itself:?}");
    }
    for found in [
        itself.rise_median_seconds,
        itself.fall_median_seconds,
        itself.height_median_decibels,
    ] {
        assert_eq!(found.expect("both swell").difference, 0.0, "{itself:?}");
    }

    let against = &comparison.others[1].foreground.noise_swells;
    assert!(
        (against.per_minute.reference - 4.5).abs() < 1e-9,
        "{against:?}"
    );
    assert_eq!(against.per_minute.other, 0.0);
    assert!(against.low_median_hertz.is_none() && against.high_median_hertz.is_none());
    assert!(against.rise_median_seconds.is_none() && against.height_median_decibels.is_none());
    let low = itself.low_median_hertz.unwrap().reference;
    let high = itself.high_median_hertz.unwrap().reference;
    assert!((low - 446.7).abs() < 1.0, "{low}");
    assert!((high - 17_782.8).abs() < 1.0, "{high}");

    let text = comparison_summary(&comparison);
    assert!(text.contains("noise swells per minute"), "{text}");
    let alone = crate::summary("swells", &swells);
    assert!(
        alone.contains("3 swells of noise in a band, typically 447 Hz to 17.8 kHz"),
        "{alone}"
    );
}

/// Hiss with a 12-sample burst every `gap` seconds, 0.3 in amplitude over
/// hiss of 0.01: far over 25 dB, so every burst counts at every rise.
fn bursts_every(gap: f64, seconds: f64) -> Vec<f32> {
    let mut signal = Noise::new(31).white(0.01, seconds);
    let mut time = gap;
    while time < seconds - 0.1 {
        let start = (time * RATE as f64) as usize;
        for (index, sample) in signal[start..start + 12].iter_mut().enumerate() {
            *sample += if index % 2 == 0 { 0.3 } else { -0.3 };
        }
        time += gap;
    }
    signal
}

/// Clicks every 0.25 s against clicks every 0.5 s, 20 s each: 4 a second
/// against 2 at every rise (−2), gaps of an even rhythm in both (a variation
/// near 0, no difference to speak of), against itself nothing; against a
/// file with no clicks the rates fall to 0 and the number that needs clicks
/// (the variation) is not compared. The summary says so, and a report with
/// clicks survives JSON.
#[test]
fn a_crackle_against_a_sparser_one_and_none() {
    let dense = report(&bursts_every(0.25, 20.0), 1, None);
    let sparse = report(&bursts_every(0.5, 20.0), 1, None);
    let hiss = report(&Noise::new(32).white(0.01, 20.0), 1, None);
    let comparison = compare(
        &compared("dense", &dense, None),
        &[
            compared("dense", &dense, None),
            compared("sparse", &sparse, None),
            compared("hiss", &hiss, None),
        ],
    );

    let itself = &comparison.others[0].foreground.clicks;
    assert_eq!(itself.rates.len(), 5);
    assert!(itself
        .rates
        .iter()
        .all(|rate| rate.per_second.difference == 0.0));
    assert_eq!(itself.gap_variation.expect("79 gaps").difference, 0.0);
    assert!(itself.gap_variation.unwrap().reference < 0.05, "{itself:?}");
    assert!(itself.hiss_decibels_under.is_some());

    let against = &comparison.others[1].foreground.clicks;
    for rate in &against.rates {
        assert!(
            (rate.per_second.reference - 4.0).abs() < 0.2
                && (rate.per_second.other - 2.0).abs() < 0.2
                && (rate.per_second.difference + 2.0).abs() < 0.1,
            "{rate:?}"
        );
    }
    let colour = &against.colour;
    assert_eq!(colour.len(), 3);
    assert!(colour
        .iter()
        .all(|band| band.relative_decibels.difference.abs() < 3.0));

    let none = &comparison.others[2].foreground.clicks;
    assert!(none.rates.iter().all(|rate| rate.per_second.other == 0.0));
    assert!(none.gap_variation.is_none() && none.colour.is_empty());
    assert!(none.min_per_ten_seconds.is_none() || none.min_per_ten_seconds.unwrap().other == 0.0);

    let text = comparison_summary(&comparison);
    assert!(text.contains("clicks per s over 10 dB"), "{text}");
    assert!(text.contains("gap variation"), "{text}");
    let alone = crate::summary("dense", &dense);
    assert!(alone.contains("clicks a second above 3 kHz"), "{alone}");
    assert!(alone.contains("4.0 over 10 dB"), "{alone}");
    assert!(alone.contains("a rhythm"), "{alone}");

    let read: Report =
        serde_json::from_str(&serde_json::to_string(&dense).expect("serialises")).expect("reads");
    assert_eq!(read.foreground.clicks, dense.foreground.clicks);
}

/// `report` with what is heard set by hand: the specific loudness of every
/// 0.1 Bark step in critical band b is `loudness(b)`, the specific
/// roughness of every channel `roughness`.
fn with_heard(report: &Report, loudness: impl Fn(usize) -> f64, roughness: f64) -> Report {
    Report {
        heard: Some(crate::Heard {
            loudness_mean_sone: (0..24).map(&loudness).sum(),
            loudness_n5_sone: 1.2 * (0..24).map(&loudness).sum::<f64>(),
            loudness_n50_sone: 0.9 * (0..24).map(&loudness).sum::<f64>(),
            specific_loudness: (0..240).map(|step| loudness(step / 10)).collect(),
            sharpness_median_acum: 1.0,
            roughness_median_asper: roughness * 23.5,
            specific_roughness: vec![roughness; 47],
            combination: "single".to_owned(),
        }),
        ..report.clone()
    }
}

/// The heard bands are Zwicker's critical bands: 0–1 Bark is 0–100 Hz, 8–9
/// Bark 920–1080 Hz, 23–24 Bark 12–15.5 kHz. Each band's loudness is the
/// mean of its ten steps; the `largest` list orders the bands by the size of
/// their difference, either sign: a band 0.3 louder in the file, then one
/// 0.2 softer, then one 0.1 louder, then the 21 equal ones in band order.
#[test]
fn heard_bands_are_critical_bands_largest_difference_first() {
    let samples = Noise::new(20).white(0.05, 2.0);
    let base = report(&samples, 1, None);
    let reference = with_heard(&base, |_| 0.5, 0.01);
    let other = with_heard(
        &base,
        |band| match band {
            3 => 0.6,
            8 => 0.3,
            15 => 0.8,
            _ => 0.5,
        },
        0.02,
    );
    let comparison = compare(
        &compared("ref", &reference, None),
        &[compared("file", &other, None)],
    );
    let heard = comparison.others[0].heard.as_ref().expect("both heard");
    assert_eq!(heard.bands.len(), 24);
    let edges = |band: usize| (heard.bands[band].low_hertz, heard.bands[band].high_hertz);
    assert_eq!(edges(0), (0.0, 100.0));
    assert_eq!(edges(8), (920.0, 1080.0));
    assert_eq!(edges(23), (12_000.0, 15_500.0));
    assert_eq!(
        (heard.bands[8].low_bark, heard.bands[8].high_bark),
        (8.0, 9.0)
    );
    let order: Vec<f64> = heard.largest.iter().map(|band| band.low_bark).collect();
    assert_eq!(&order[..4], &[15.0, 8.0, 3.0, 0.0]);
    assert!((heard.largest[0].specific_loudness.difference - 0.3).abs() < 1e-12);
    assert!((heard.largest[1].specific_loudness.difference + 0.2).abs() < 1e-12);
    // Every channel 0.01 asper/Bark: the bands inside read 0.01, the ends
    // (one edge channel missing) 0.0075.
    assert!((heard.bands[8].specific_roughness.reference - 0.01).abs() < 1e-12);
    assert!((heard.bands[23].specific_roughness.reference - 0.0075).abs() < 1e-12);
    assert!((heard.loudness_mean_sone.difference - 0.2).abs() < 1e-9);

    let text = comparison_summary(&comparison);
    assert!(text.contains("loudness N5 (sone)"), "{text}");
    assert!(text.contains("largest heard differences, 1"), "{text}");
    // The first row: band 15-16 Bark, 2700-3150 Hz, +60 % of 0.5.
    assert!(text.contains("2700-3150"), "{text}");
    assert!(text.contains("+60 %"), "{text}");
}

/// What is heard is compared only when both files have it: an
/// uncalibrated file has none (`analyse` leaves it out), and the summary
/// says so.
#[test]
fn heard_is_none_unless_both_files_have_it() {
    let samples = Noise::new(21).white(0.05, 2.0);
    let uncalibrated = report(&samples, 1, None);
    assert!(uncalibrated.heard.is_none());
    let heard = with_heard(&uncalibrated, |_| 0.5, 0.01);
    for (first, second) in [(&heard, &uncalibrated), (&uncalibrated, &heard)] {
        let comparison = compare(
            &compared("ref", first, None),
            &[compared("file", second, None)],
        );
        assert!(comparison.others[0].heard.is_none());
        assert!(comparison_summary(&comparison).contains("heard       not compared"));
    }
}

/// The comparison's heard differences survive a round trip through JSON,
/// the `largest` list included, and the version says they are there.
#[test]
fn heard_differences_round_trip_through_json() {
    let samples = Noise::new(22).white(0.05, 2.0);
    let base = report(&samples, 1, None);
    let reference = with_heard(&base, |band| 0.1 * band as f64, 0.01);
    let other = with_heard(&base, |band| 0.3 + 0.05 * band as f64, 0.03);
    let comparison = compare(
        &compared("ref", &reference, None),
        &[compared("file", &other, None)],
    );
    assert_eq!(comparison.comparison_version, 6);
    let text = serde_json::to_string(&comparison).expect("serialises");
    let read: Comparison = serde_json::from_str(&text).expect("reads");
    assert_eq!(read, comparison);
    let heard = read.others[0].heard.as_ref().expect("heard");
    assert_eq!(heard.largest.len(), 24);
    let report_text = serde_json::to_string(&other).expect("serialises");
    let report_read: Report = serde_json::from_str(&report_text).expect("reads");
    assert_eq!(report_read.heard, other.heard);
    assert_eq!(report_read.report_version, 6);
}

/// Parts compared part by part: the largest heard differences over the
/// whole and its parts name their part, largest first; the tone share is
/// the tones' loudness over the three parts', a band nobody hears has
/// none, and it needs all three parts.
#[test]
fn parts_rank_across_parts_and_share_tones() {
    let samples = Noise::new(23).white(0.05, 2.0);
    let base = report(&samples, 1, None);
    let flat = |value: f64| with_heard(&base, move |_| value, 0.01);
    let pair = |reference: &Report, other: &Report| {
        compare(
            &compared("ref", reference, None),
            &[compared("file", other, None)],
        )
    };
    let whole = pair(
        &flat(1.0),
        &with_heard(&base, |band| if band == 2 { 1.1 } else { 1.0 }, 0.01),
    );
    let tones = pair(
        &with_heard(&base, |band| if band == 23 { 0.0 } else { 0.6 }, 0.01),
        &with_heard(
            &base,
            |band| match band {
                5 => 0.1,
                23 => 0.0,
                _ => 0.6,
            },
            0.01,
        ),
    );
    let transients = pair(
        &with_heard(&base, |band| if band == 23 { 0.0 } else { 0.1 }, 0.01),
        &with_heard(&base, |band| if band == 23 { 0.0 } else { 0.1 }, 0.01),
    );
    let noise = pair(
        &with_heard(&base, |band| if band == 23 { 0.0 } else { 0.3 }, 0.01),
        &with_heard(
            &base,
            |band| match band {
                9 => 0.0,
                23 => 0.0,
                _ => 0.3,
            },
            0.01,
        ),
    );
    let parts = vec![
        (crate::PartName::Tones, tones),
        (crate::PartName::Transients, transients),
        (crate::PartName::Noise, noise),
    ];
    let largest = super::parts::largest_across_parts(&whole, &parts, 0);
    assert_eq!(largest.len(), 12);
    let named: Vec<(&str, f64)> = largest
        .iter()
        .take(3)
        .map(|(part, band)| (*part, band.low_bark))
        .collect();
    assert_eq!(named, [("tones", 5.0), ("noise", 9.0), ("whole", 2.0)]);

    use super::parts::{tone_shares, Side};
    let reference = tone_shares(&parts, Side::Reference).expect("three parts");
    assert!((reference[0].unwrap() - 0.6).abs() < 1e-12);
    assert_eq!(reference[23], None);
    let other = tone_shares(&parts, Side::Other(0)).expect("three parts");
    assert!((other[5].unwrap() - 0.1 / 0.5).abs() < 1e-12);
    assert!((other[9].unwrap() - 0.6 / 0.7).abs() < 1e-12);
    assert!(tone_shares(&parts[..2], Side::Reference).is_none());

    let text = parts_summary(&whole, &parts);
    for wanted in [
        "-- tones --",
        "-- noise --",
        "centroid (Hz)",
        "tone share",
        "loudness does not add",
    ] {
        assert!(text.contains(wanted), "{wanted}:\n{text}");
    }
}
