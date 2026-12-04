use super::*;
use crate::synth::test_support::{amplitude_at, largest_step, render, root_mean_square};
use atrium_core::layers::LayerSetting;
use atrium_recipe::RecipeDef;

const RATE: f32 = 48_000.0;
/// D5 at A4 = 440 Hz.
const D5: f64 = 587.329_5;

fn recipe(yaml: &str) -> Recipe {
    serde_yaml::from_str::<RecipeDef>(yaml)
        .expect("parses")
        .resolve()
        .expect("valid")
}

fn source(yaml: &str, seed: u64) -> RecipeSource {
    RecipeSource::new(Vec3::ZERO, &recipe(yaml), 1.0, seed)
}

fn stretch(samples: &[f32], from: f32, to: f32) -> &[f32] {
    &samples[(from * RATE) as usize..(to * RATE) as usize]
}

/// The recipe of Astral Ambience "Calm", as `sources/recipes/calm.yaml` has it.
pub(crate) const CALM: &str = "
chords:
  - { name: Am7, notes: [A2, E3, G3, C4] }
  - { name: D, notes: [D2, A2, D3, A3, D4], colour: [E4, F4] }
  - { name: C, notes: [G2, C3, G3, C4], colour: [D4, F4] }
start: Am7
change: { Am7: { D: 1 }, D: { C: 1 }, C: { D: 1 } }
hold: { Am7: 12 s, D: 12..14 s, C: 10..12 s }
swell: { in: 2..6 s, out: 5..24 s, stagger: 0..3 s }
voice: { voices: 5, detune: 27 cents, drift: 2..11 cents, drift_over: 0.5..3 s,
         wander: 8, wander_over: 8..20 s }
";

/// A3 (220 Hz) as a pair 27 cents either side, nothing drifting: lines at
/// 220 · 2^(∓27/1200) = 216.6 and 223.5 Hz, and next to nothing at 220.
#[test]
fn a_pair_sits_either_side_of_its_note() {
    let mut pad = source(
        "chords: [{ name: A, notes: [A3] }]\nhold: 100 s\n\
         voice: { voices: 2, detune: 27 cents, drift: 0, wander: 0, brightness: 0 }",
        1,
    );
    let samples = render(4.0, RATE, |rate| pad.next_sample(rate));
    let steady = stretch(&samples, 1.0, 4.0);
    let low = amplitude_at(steady, RATE, 220.0 * 2f64.powf(-27.0 / 1200.0));
    let high = amplitude_at(steady, RATE, 220.0 * 2f64.powf(27.0 / 1200.0));
    let middle = amplitude_at(steady, RATE, 220.0);
    assert!(
        low > 10.0 * middle && high > 10.0 * middle,
        "{low} {high} {middle}"
    );
    assert!((low / high - 1.0).abs() < 0.1, "{low} {high}");
}

/// Two chords taking turns every 6 s, swelling in over 1 s and out over 1 s:
/// A3 alone at 4.5–5.5 s (after the piece's 4 s fade-in), D5 alone at
/// 8–9 s, both halfway through the change.
/// (D5, 587.3 Hz, is not a harmonic of A3's timbre, as A4 would be.)
#[test]
fn chords_swell_in_and_out_on_their_turns() {
    let mut pad = source(
        "chords: [{ name: low, notes: [A3] }, { name: high, notes: [D5] }]\n\
         change: alternate\nhold: 6 s\nswell: { in: 1 s, out: 1 s }\n\
         voice: { voices: 1, drift: 0, wander: 0, brightness: 0 }",
        1,
    );
    let samples = render(10.0, RATE, |rate| pad.next_sample(rate));
    let level = |from, to, frequency| amplitude_at(stretch(&samples, from, to), RATE, frequency);
    let full = level(4.5, 5.5, 220.0);
    assert!(level(4.5, 5.5, D5) < 0.01 * full);
    let high_full = level(8.0, 9.0, D5);
    assert!((high_full / full - 1.0).abs() < 0.05, "{high_full} {full}");
    assert!(level(8.0, 9.0, 220.0) < 0.01 * full);
    // At 6.5 s each is halfway through its raised cosine: both near half.
    let low_halfway = level(6.4, 6.6, 220.0) / full;
    let high_halfway = level(6.4, 6.6, D5) / full;
    assert!((0.3..0.7).contains(&low_halfway), "{low_halfway}");
    assert!((0.3..0.7).contains(&high_halfway), "{high_halfway}");
}

#[test]
fn it_starts_without_a_click() {
    let mut pad = source(CALM, 3);
    let samples = render(1.0, RATE, |rate| pad.next_sample(rate));
    let loudest = samples
        .iter()
        .fold(0.0f32, |peak, sample| peak.max(sample.abs()));
    assert!(
        largest_step(&samples[..(0.1 * RATE) as usize]) < 0.002,
        "{}",
        largest_step(&samples)
    );
    assert!(loudest > 0.0);
}

#[test]
fn the_same_seed_gives_the_same_samples() {
    let take = |seed| {
        let mut pad = source(CALM, seed);
        render(2.0, RATE, |rate| pad.next_sample(rate))
    };
    assert_eq!(take(4), take(4));
    assert_ne!(take(4), take(5));
}

/// Calm's chords change, its notes swell 20–30 dB, but the whole holds still
/// (measured 1.7 dB standard deviation): over two minutes the level of each
/// 2 s varies by less than 2.5 dB (standard deviation), once its 4 s fade-in
/// is over.
#[test]
fn calm_holds_its_level_while_its_chords_change() {
    let mut pad = source(CALM, 7);
    let samples = render(120.0, RATE, |rate| pad.next_sample(rate));
    let levels: Vec<f64> = samples[(6.0 * RATE) as usize..]
        .chunks((2.0 * RATE) as usize)
        .map(|chunk| 20.0 * root_mean_square(chunk).log10())
        .collect();
    let mean = levels.iter().sum::<f64>() / levels.len() as f64;
    let spread = (levels
        .iter()
        .map(|level| (level - mean).powi(2))
        .sum::<f64>()
        / levels.len() as f64)
        .sqrt();
    assert!(spread < 2.5, "{spread} dB");
}

/// Five voices on A3 spread across ±27 cents: lines at −27, −13.5, 0, +13.5
/// and +27 cents, each about as loud, and little half-way between two.
#[test]
fn five_voices_spread_evenly_across_the_detune() {
    let mut pad = source(
        "chords: [{ name: A, notes: [A3] }]\nhold: 100 s\n\
         voice: { voices: 5, detune: 27 cents, drift: 0, wander: 0, brightness: 0 }",
        1,
    );
    let samples = render(9.0, RATE, |rate| pad.next_sample(rate));
    let steady = stretch(&samples, 5.0, 9.0);
    let at = |cents: f64| amplitude_at(steady, RATE, 220.0 * 2f64.powf(cents / 1200.0));
    let lines: Vec<f64> = [-27.0, -13.5, 0.0, 13.5, 27.0]
        .iter()
        .map(|cents| at(*cents))
        .collect();
    let quietest = lines.iter().cloned().fold(f64::INFINITY, f64::min);
    let loudest = lines.iter().cloned().fold(0.0, f64::max);
    assert!(loudest / quietest < 1.2, "{lines:?}");
    assert!(
        at(-20.25) < 0.2 * quietest,
        "{} against {quietest}",
        at(-20.25)
    );
}

/// A chord whose three notes may each begin up to 6 s late blooms note by
/// note: the times its notes reach half their level lie more than a second
/// apart. (A3, D#4 and B4: no harmonic of one is another.)
#[test]
fn a_staggered_chord_blooms_note_by_note() {
    let mut pad = source(
        "chords: [{ name: X, notes: [A3, D#4, B4] }]\nhold: 100 s\n\
         swell: { in: 1 s, stagger: 0..6 s }\n\
         voice: { voices: 1, drift: 0, wander: 0, brightness: 0 }",
        11,
    );
    let samples = render(12.0, RATE, |rate| pad.next_sample(rate));
    let half_level_at = |frequency: f64| {
        let full = amplitude_at(stretch(&samples, 10.0, 12.0), RATE, frequency);
        (0..40)
            .map(|step| step as f32 * 0.25)
            .find(|from| {
                amplitude_at(stretch(&samples, *from, from + 0.25), RATE, frequency) > 0.5 * full
            })
            .expect("it begins")
    };
    let times = [
        half_level_at(220.0),
        half_level_at(311.127),
        half_level_at(493.883),
    ];
    let earliest = times.iter().cloned().fold(f32::INFINITY, f32::min);
    let latest = times.iter().cloned().fold(0.0, f32::max);
    assert!(latest - earliest > 1.0, "{times:?}");
}

/// A 400 Hz cutoff: a 2-pole Butterworth leaves 110 Hz all but untouched
/// (−0.03 dB) and takes C6 (1046.5 Hz, 2.62 times the corner) down by
/// 10·log10(1 + 2.62⁴) = 16.7 dB.
#[test]
fn a_cutoff_rolls_off_twelve_decibels_an_octave() {
    let yaml = |cutoff: &str| {
        format!(
            "chords: [{{ name: X, notes: [A2, C6] }}]\nhold: 100 s\n\
             voice: {{ voices: 1, drift: 0, wander: 0, brightness: 0{cutoff} }}"
        )
    };
    let level = |yaml: &str, frequency: f64| {
        let mut pad = source(yaml, 1);
        let samples = render(9.0, RATE, |rate| pad.next_sample(rate));
        amplitude_at(stretch(&samples, 5.0, 9.0), RATE, frequency)
    };
    let (open, warm) = (yaml(""), yaml(", cutoff: 400 Hz"));
    let low = 20.0 * (level(&warm, 110.0) / level(&open, 110.0)).log10();
    let high = 20.0 * (level(&warm, 1046.502) / level(&open, 1046.502)).log10();
    assert!(low.abs() < 0.2, "{low} dB at 110 Hz");
    assert!((high + 16.7).abs() < 0.5, "{high} dB at C6");
}

/// A ping on a chord of D3 alone, its range E4 to D5: the note moved two
/// octaves up into it, D5 (587.3 Hz).
#[test]
fn a_ping_strikes_the_chords_note_in_its_range() {
    let mut pad = source(
        "chords: [{ name: D, notes: [D3] }]\nhold: 100 s\n\
         voice: { voices: 1, drift: 0, wander: 0, brightness: 0, cutoff: 100 Hz }\n\
         pings: [{ range: [E4, D5], every: 6 s, run: 1, ring: 0.5 s, level: 0 }]",
        1,
    );
    let samples = render(8.0, RATE, |rate| pad.next_sample(rate));
    // The first run comes 6 s in; the chord, under a 100 Hz cutoff, is far below.
    let struck = stretch(&samples, 6.0, 6.4);
    let pitch = crate::synth::test_support::peak_frequency(struck, RATE, 400.0, 900.0);
    assert!((pitch - 587.33).abs() < 3.0, "{pitch}");
    let before = amplitude_at(stretch(&samples, 5.5, 5.9), RATE, 587.33);
    let after = amplitude_at(stretch(&samples, 6.0, 6.4), RATE, 587.33);
    assert!(after > 10.0 * before, "{before} {after}");
}

/// A swoosh in 1500–4000 Hz: while it swells, the band holds far more than
/// the octave above it (more than 10 times: two-pole skirts leave 8–16 kHz
/// 12–24 dB down over a span three times wider), and before it there is next
/// to nothing.
#[test]
fn a_swoosh_fills_its_band() {
    let mut pad = source(
        "chords: [{ name: D, notes: [D3] }]\nhold: 100 s\n\
         voice: { voices: 1, drift: 0, wander: 0, brightness: 0, cutoff: 100 Hz }\n\
         swoosh: { every: 5 s, rise: 1 s, fall: 1 s, band: 1500..4000 Hz, level: 0 }",
        1,
    );
    let samples = render(8.0, RATE, |rate| pad.next_sample(rate));
    let spectrum = crate::synth::test_support::averaged_power_spectrum(stretch(&samples, 5.6, 6.4));
    let band = crate::synth::test_support::band_power(&spectrum, RATE, 1500.0, 4000.0);
    let above = crate::synth::test_support::band_power(&spectrum, RATE, 8000.0, 16000.0);
    assert!(band > 10.0 * above, "{band} {above}");
    let quiet = crate::synth::test_support::averaged_power_spectrum(stretch(&samples, 4.0, 4.9));
    let before = crate::synth::test_support::band_power(&quiet, RATE, 1500.0, 4000.0);
    assert!(band > 1000.0 * before, "{band} {before}");
}

/// A chord's own colour level: −20 dB under against the recipe's −6. (B4, not
/// A4: A4 is all but D3's third harmonic, 440.5 Hz.)
#[test]
fn a_chord_may_set_its_own_colour_level() {
    let level = |chord_level: &str| {
        let mut pad = source(
            &format!(
                "chords: [{{ name: D, notes: [D3], colour: [B4]{chord_level} }}]\n\
                 hold: 100 s\ncolour_level: -6\n\
                 voice: {{ voices: 1, drift: 0, wander: 0, brightness: 0 }}"
            ),
            1,
        );
        let samples = render(7.0, RATE, |rate| pad.next_sample(rate));
        amplitude_at(stretch(&samples, 5.0, 7.0), RATE, 493.883)
    };
    let difference = 20.0 * (level(", colour_level: -20") / level("")).log10();
    assert!((difference + 14.0).abs() < 0.3, "{difference} dB");
}

/// A chord's own `level` lifts the whole chord, its notes and its colour: +6 dB
/// of both against a chord that names none, and a level of 0 changes no
/// sample.
#[test]
fn a_chord_may_set_its_own_level() {
    let render_with = |chord_level: &str| {
        let mut pad = source(
            &format!(
                "chords: [{{ name: D, notes: [D3], colour: [B4]{chord_level} }}]\n\
                 hold: 100 s\ncolour_level: -6\n\
                 voice: {{ voices: 1, drift: 0, wander: 0, brightness: 0 }}"
            ),
            1,
        );
        render(7.0, RATE, |rate| pad.next_sample(rate))
    };
    let plain = render_with("");
    let louder = render_with(", level: 6");
    let note = |samples: &[f32]| amplitude_at(stretch(samples, 5.0, 7.0), RATE, 146.83);
    let colour = |samples: &[f32]| amplitude_at(stretch(samples, 5.0, 7.0), RATE, 493.883);
    for (name, measure) in [("note", note as fn(&[f32]) -> f64), ("colour", colour)] {
        let difference = 20.0 * (measure(&louder) / measure(&plain)).log10();
        assert!((difference - 6.0).abs() < 0.3, "{name}: {difference} dB");
    }
    assert_eq!(
        plain,
        render_with(", level: 0"),
        "a level of 0 changes no sample"
    );
}

/// A recipe with sections plays: its first chord already sounding, and a chord
/// of the second section arriving when the first's time is up.
#[test]
fn a_recipe_with_sections_plays_its_sections_chords() {
    let yaml = "
chords: [{ name: A, notes: [A3] }, { name: B, notes: [E4] }]
sections:
  - { name: one, begins: A, change: { A: { A: 1 } }, lasts: 4 s }
  - { name: two, begins: B, change: { B: { B: 1 } }, lasts: 1000 s }
hold: 4 s
swell: { in: 1 s, out: 1 s }
voice: { voices: 1, drift: 0, wander: 0, brightness: 0 }
";
    let mut pad = source(yaml, 1);
    let samples = render(14.0, RATE, |rate| pad.next_sample(rate));
    let at =
        |from: f32, to: f32, hertz: f64| amplitude_at(stretch(&samples, from, to), RATE, hertz);
    let (a_first, b_first) = (at(3.0, 3.8, 220.0), at(3.0, 3.8, 329.63));
    assert!(a_first > 50.0 * b_first, "{a_first} {b_first}");
    let (a_later, b_later) = (at(11.0, 14.0, 220.0), at(11.0, 14.0, 329.63));
    assert!(b_later > 50.0 * a_later, "{a_later} {b_later}");
}

/// Pings and a swoosh added to a recipe leave its chords as they were: the
/// same seed gives the same chord samples with the events' layers muted.
#[test]
fn events_leave_the_chords_as_they_were() {
    let chords = "chords: [{ name: D, notes: [D3, A3] }]\nhold: 10 s\n";
    let mut plain = source(chords, 3);
    let mut eventful = source(
        &format!("{chords}pings: [{{}}, {{ range: [C5, G5] }}]\nswoosh: {{ every: 1 s }}\n"),
        3,
    );
    let mut mix = LayerMix::untouched();
    let muted = LayerSetting {
        mute: true,
        ..LayerSetting::UNTOUCHED
    };
    mix.set(2, muted);
    mix.set(3, muted);
    mix.settle();
    let a = render(12.0, RATE, |rate| plain.next_sample(rate));
    let b = render(12.0, RATE, |rate| eventful.next_mixed(rate, &mut mix));
    let largest = a
        .iter()
        .zip(&b)
        .map(|(x, y)| (x - y).abs())
        .fold(0.0f32, f32::max);
    assert!(largest < 1e-6, "{largest}");
}

/// Two kinds of ping, a lower and a higher, on a chord of D3: each moves the
/// note into its own range (D4 and D5) and sounds at its own level.
#[test]
fn each_kind_of_ping_rings_in_its_range_at_its_level() {
    let mut pad = source(
        "chords: [{ name: D, notes: [D3] }]\nhold: 100 s\n\
         voice: { voices: 1, drift: 0, wander: 0, brightness: 0, cutoff: 100 Hz }\n\
         pings:\n\
         - { range: [C4, B4], every: 6 s, ring: 1 s, level: 0 }\n\
         - { range: [C5, B5], every: 6 s, ring: 1 s, level: -12 }",
        1,
    );
    let samples = render(8.0, RATE, |rate| pad.next_sample(rate));
    let struck = stretch(&samples, 6.0, 6.4);
    let low = amplitude_at(struck, RATE, 293.665);
    let high = amplitude_at(struck, RATE, 587.33);
    let difference = 20.0 * (high / low).log10();
    assert!((difference + 12.0).abs() < 0.5, "{difference} dB");
}

/// Two sections of 10 s alternating, each with a kind of ping of its own
/// (A4 in the first, E5 in the second), and one of the whole recipe (C6),
/// each striking every 3 s with 0.3 s to fall 20 dB. Over a minute, the
/// whole recipe's kind sounds in both sections, and each section's own
/// only while it plays (heard a while after the section changes, for the
/// last strike to have rung out).
#[test]
fn a_sections_own_pings_sound_only_while_it_plays() {
    let yaml = "
chords: [{ name: A, notes: [A3] }, { name: B, notes: [B3] }]
sections:
  - name: one
    begins: A
    change: { A: { A: 1 } }
    lasts: 10 s
    pings: [{ notes: [A4], every: 3 s, run: 1, ring: 0.3 s, level: 0 }]
  - name: two
    begins: B
    change: { B: { B: 1 } }
    lasts: 10 s
    pings: [{ notes: [E5], every: 3 s, run: 1, ring: 0.3 s, level: 0 }]
section_change: alternate
hold: 10 s
swell: { in: 1 s, out: 1 s }
voice: { voices: 1, drift: 0, wander: 0, brightness: 0 }
pings: [{ notes: [C6], every: 3 s, run: 1, ring: 0.3 s, level: 0 }]
";
    let mut pad = source(yaml, 1);
    let mut mix = only_the_events();
    let samples = render(62.0, RATE, |rate| pad.next_mixed(rate, &mut mix));
    let a4 = 440.0;
    let e5 = 659.255;
    let c6 = 1046.502;
    for window in 0..6 {
        let from = 10.0 * window as f32 + 1.0;
        let heard = stretch(&samples, from, from + 8.0);
        let (own_a, own_e, whole) = (
            amplitude_at(heard, RATE, a4),
            amplitude_at(heard, RATE, e5),
            amplitude_at(heard, RATE, c6),
        );
        let (this, other) = if window % 2 == 0 {
            (own_a, own_e)
        } else {
            (own_e, own_a)
        };
        assert!(this > 20.0 * other, "window {window}: {this} {other}");
        assert!(whole > 0.0, "window {window}: the whole recipe's kind");
        assert!(whole > this * 1e-3, "window {window}");
    }
}

/// A mix that leaves only the events: the chords and their colour muted.
fn only_the_events() -> LayerMix {
    let mut mix = LayerMix::untouched();
    let muted = LayerSetting {
        mute: true,
        ..LayerSetting::UNTOUCHED
    };
    mix.set(CHORDS_LAYER, muted);
    mix.set(COLOUR_LAYER, muted);
    mix.settle();
    mix
}

/// A still chord of A3 under one kind of ping at A4: its range, A4 to G5,
/// holds A once. The first ping strikes 6 s in, the next at 12 s.
fn a4_ping(settings: &str) -> RecipeSource {
    source(
        &format!(
            "chords: [{{ name: A, notes: [A3] }}]\nhold: 100 s\n\
             voice: {{ voices: 1, drift: 0, wander: 0, brightness: 0 }}\n\
             pings: [{{ range: [A4, G5], every: 6 s, run: 1, level: 0{settings} }}]"
        ),
        1,
    )
}

/// A chord of D3 alone and a range of C4 to D5: D fits as D4 (293.66 Hz) and
/// as D5 (587.33 Hz). Thirty single pings 2 s apart, each 0.3 s to fall
/// 20 dB: every one is one or the other (10 times louder than the other in
/// its first 0.2 s), and both occur.
#[test]
fn a_note_fitting_twice_sounds_in_either_octave() {
    let mut pad = source(
        "chords: [{ name: D, notes: [D3] }]\nhold: 100 s\n\
         voice: { voices: 1, drift: 0, wander: 0, brightness: 0 }\n\
         pings: [{ range: [C4, D5], every: 2 s, run: 1, ring: 0.3 s, level: 0 }]",
        1,
    );
    let mut mix = only_the_events();
    let samples = render(62.0, RATE, |rate| pad.next_mixed(rate, &mut mix));
    let (mut lower, mut higher) = (0, 0);
    for strike in 1..=30 {
        let at = 2.0 * strike as f32;
        let struck = stretch(&samples, at, at + 0.2);
        let d4 = amplitude_at(struck, RATE, 293.665);
        let d5 = amplitude_at(struck, RATE, D5);
        if d4 > 10.0 * d5 {
            lower += 1;
        } else if d5 > 10.0 * d4 {
            higher += 1;
        }
    }
    assert_eq!(lower + higher, 30, "{lower} at D4, {higher} at D5");
    assert!(lower >= 3 && higher >= 3, "{lower} at D4, {higher} at D5");
}

/// `partials: [{ ratio: 2, level: -20 }]`, an octave: just after the
/// strike, 880 Hz stands 20 dB (within 1) under 440 Hz, both following the
/// strike's envelope; without it the octave is more than 50 dB under (a
/// pure tone).
#[test]
fn an_octave_partial_sounds_at_its_level_under_the_note() {
    let octave_db = |settings: &str| {
        let mut pad = a4_ping(settings);
        let mut mix = only_the_events();
        let samples = render(7.0, RATE, |rate| pad.next_mixed(rate, &mut mix));
        let struck = stretch(&samples, 6.0, 6.5);
        20.0 * (amplitude_at(struck, RATE, 880.0) / amplitude_at(struck, RATE, 440.0)).log10()
    };
    let with = octave_db(", ring: 2 s, partials: [{ ratio: 2, level: -20 }]");
    assert!((with + 20.0).abs() < 1.0, "{with} dB");
    let without = octave_db(", ring: 2 s");
    assert!(without < -50.0, "{without} dB");
}

/// A struck bar's third mode, `{ ratio: 5.40, level: -31 }`, on A4: just
/// after the strike, 440 · 5.40 = 2376 Hz stands 31 dB (within 1) under
/// 440 Hz. It is not a harmonic, so its phase runs on its own across the
/// note's cycles: were it read as 5.40 times the note's phase, wrapped,
/// it would jump every cycle and spread into a buzz, not a line.
#[test]
fn a_bars_partial_sounds_at_its_level_under_the_note() {
    let mut pad = a4_ping(", ring: 2 s, partials: [{ ratio: 5.40, level: -31 }]");
    let mut mix = only_the_events();
    let samples = render(7.0, RATE, |rate| pad.next_mixed(rate, &mut mix));
    let struck = stretch(&samples, 6.0, 6.5);
    let partial_db =
        20.0 * (amplitude_at(struck, RATE, 2376.0) / amplitude_at(struck, RATE, 440.0)).log10();
    assert!((partial_db + 31.0).abs() < 1.0, "{partial_db} dB");
}

/// C8 (4186.0 Hz) with a partial at 5.40 times, 22 604 Hz: under 48 kHz's
/// Nyquist (24 kHz) it sounds 31 dB (within 1) under the note; over 44.1
/// kHz's (22 050 Hz) it is silent, where read anyway it would fold to
/// 44 100 − 22 604 = 21 496 Hz at about −31 dB. Silent there: more than 80
/// dB under the note at 21 496 Hz.
#[test]
fn a_partial_over_the_nyquist_is_silent() {
    let partial_db = |rate: f32, at: f64| {
        let mut pad = source(
            "chords: [{ name: A, notes: [A3] }]\nhold: 100 s\n\
             voice: { voices: 1, drift: 0, wander: 0, brightness: 0 }\n\
             pings: [{ notes: [C8], every: 2 s, run: 1, ring: 2 s, level: 0, \
             partials: [{ ratio: 5.40, level: -31 }] }]",
            1,
        );
        let mut mix = only_the_events();
        let samples = render(3.0, rate, |rate| pad.next_mixed(rate, &mut mix));
        let struck = &samples[(2.0 * rate) as usize..(2.5 * rate) as usize];
        20.0 * (amplitude_at(struck, rate, at) / amplitude_at(struck, rate, 4186.009)).log10()
    };
    let heard = partial_db(48_000.0, 4186.009 * 5.40);
    assert!((heard + 31.0).abs() < 1.0, "{heard} dB at 48 kHz");
    let folded = partial_db(44_100.0, 44_100.0 - 4186.009 * 5.40);
    assert!(folded < -80.0, "{folded} dB at 44.1 kHz");
}

/// A kind of ping with its own notes, `[B4, E5]`, over a chord of D3: twenty
/// single pings 2 s apart, each 0.3 s to fall 20 dB. Every one strikes B4
/// (493.88 Hz) or E5 (659.26 Hz), 10 times louder than the other in its
/// first 0.2 s, both occur, and none takes the chord's note: D4 and D5, where
/// a range would move D3, stay 40 dB under the strike.
#[test]
fn a_ping_from_its_notes_strikes_exactly_one_of_them() {
    let mut pad = source(
        "chords: [{ name: D, notes: [D3] }]\nhold: 100 s\n\
         voice: { voices: 1, drift: 0, wander: 0, brightness: 0 }\n\
         pings: [{ notes: [B4, E5], every: 2 s, run: 1, ring: 0.3 s, level: 0 }]",
        1,
    );
    let mut mix = only_the_events();
    let samples = render(42.0, RATE, |rate| pad.next_mixed(rate, &mut mix));
    let (mut b4_count, mut e5_count) = (0, 0);
    for strike in 1..=20 {
        let at = 2.0 * strike as f32;
        let struck = stretch(&samples, at, at + 0.2);
        let b4 = amplitude_at(struck, RATE, 493.883);
        let e5 = amplitude_at(struck, RATE, 659.255);
        if b4 > 10.0 * e5 {
            b4_count += 1;
        } else if e5 > 10.0 * b4 {
            e5_count += 1;
        }
        let chord_note = amplitude_at(struck, RATE, 293.665).max(amplitude_at(struck, RATE, D5));
        assert!(chord_note < 0.01 * b4.max(e5), "strike {strike}");
    }
    assert_eq!(b4_count + e5_count, 20, "{b4_count} B4, {e5_count} E5");
    assert!(
        b4_count >= 3 && e5_count >= 3,
        "{b4_count} B4, {e5_count} E5"
    );
}

/// A chord of D#3 (155.56 Hz; no harmonic of it near E2's) under a pedal on
/// E2 (82.41 Hz), `level: 9`, both one voice of brightness 0, nothing
/// drifting or wandering: from the piece's fade-in on, E2 stands 9 dB
/// (within 0.2) over D#3 at their fundamentals. The pedal is at full from
/// the first sample, under the fade-in every layer shares (a raised cosine
/// over 4 s, whose square averages 3/8): its stem's RMS over the first 4 s is
/// √(3/8), −4.26 dB (within 0.1), of its RMS after; the chord's first notes
/// rise over 1 s more and are quieter still.
#[test]
fn the_pedal_sounds_from_the_first_sample_at_its_level() {
    let yaml = "chords: [{ name: D#, notes: [D#3] }]\nhold: 100 s\n\
                voice: { voices: 1, drift: 0, wander: 0, brightness: 0 }\n\
                pedal: { notes: [E2], level: 9, voice: { voices: 1, drift: 0, wander: 0, brightness: 0 } }";
    let mut pad = source(yaml, 1);
    let mut mix = LayerMix::untouched();
    let mut stems = [0.0f32; MOST_LAYERS];
    let (mut whole, mut pedal) = (Vec::new(), Vec::new());
    for _ in 0..(9.0 * RATE) as usize {
        pad.next_stems(RATE, &mut mix, &mut stems);
        whole.push(stems[..3].iter().sum::<f32>());
        pedal.push(stems[2]);
    }
    let steady = stretch(&whole, 5.0, 9.0);
    let over_db =
        20.0 * (amplitude_at(steady, RATE, 82.407) / amplitude_at(steady, RATE, 155.563)).log10();
    assert!((over_db - 9.0).abs() < 0.2, "{over_db} dB");
    let fade_db = 20.0
        * (root_mean_square(stretch(&pedal, 0.0, 4.0))
            / root_mean_square(stretch(&pedal, 4.0, 8.0)))
        .log10();
    assert!((fade_db + 4.26).abs() < 0.1, "{fade_db} dB");
}

/// Two chords taking turns every 6 s, each swelling in and out over 1 s,
/// over a pedal on E2: the pedal's level, every second from 5 to 20 s
/// (through two changes), stays within 0.1 dB: it does not turn with them.
#[test]
fn the_pedal_does_not_swell_with_the_chords() {
    let mut pad = source(
        "chords: [{ name: low, notes: [A3] }, { name: high, notes: [D5] }]\n\
         change: alternate\nhold: 6 s\nswell: { in: 1 s, out: 1 s }\n\
         voice: { voices: 1, drift: 0, wander: 0, brightness: 0 }\n\
         pedal: { notes: [E2], level: 9, voice: { voices: 1, drift: 0, wander: 0, brightness: 0 } }",
        1,
    );
    let samples = render(20.0, RATE, |rate| pad.next_sample(rate));
    let levels: Vec<f64> = (5..20)
        .map(|second| {
            let window = stretch(&samples, second as f32, second as f32 + 1.0);
            20.0 * amplitude_at(window, RATE, 82.407).log10()
        })
        .collect();
    let loudest = levels.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let quietest = levels.iter().cloned().fold(f64::INFINITY, f64::min);
    assert!(loudest - quietest < 0.1, "{levels:?}");
}

/// One chord, A3, `hold: 6 s`, `swell: { in: 2 s, out: 4 s }`: it holds for
/// good, so its level every half second from 5 to 30 s stays within 0.1 dB.
/// Before, the planner gave the same chord a new turn every 6 s, swelling in
/// over 2 s with fresh phases while the last swelled out over 4: the level
/// moved by several dB at every hold (at 6, 12, 18 s, ...).
#[test]
fn a_held_chord_does_not_dip_at_its_hold() {
    let mut pad = source(
        "chords: [{ name: A, notes: [A3] }]\nhold: 6 s\nswell: { in: 2 s, out: 4 s }\n\
         voice: { voices: 1, drift: 0, wander: 0, brightness: 0 }",
        1,
    );
    let samples = render(30.0, RATE, |rate| pad.next_sample(rate));
    let levels: Vec<f64> = (10..60)
        .map(|half| {
            let from = half as f32 * 0.5;
            20.0 * root_mean_square(stretch(&samples, from, from + 0.5)).log10()
        })
        .collect();
    let loudest = levels.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let quietest = levels.iter().cloned().fold(f64::INFINITY, f64::min);
    assert!(loudest - quietest < 0.1, "{levels:?}");
}

/// A recipe with a pedal, pings and a swoosh has five layers, the pedal the
/// third (`layers`), and hands each over as its own stem: the pedal's stem
/// holds E2 and the chords' none of it (more than 60 dB under), and the
/// stems add up to `next_mixed` bit for bit.
#[test]
fn the_pedal_is_its_own_layer_and_stem() {
    let yaml = "chords: [{ name: D, notes: [D3, A3], colour: [E4] }]\nhold: 100 s\n\
                voice: { voices: 1, drift: 0, wander: 0, brightness: 0 }\n\
                pedal: { notes: [E2], level: 9 }\n\
                pings: [{ every: 1 s }]\nswoosh: { every: 1 s, rise: 0.3 s, fall: 0.3 s }\n";
    assert_eq!(
        recipe(yaml).layers(),
        ["chords", "colour", "pedal", "pings", "swoosh"]
    );
    let mut stemmed = source(yaml, 5);
    let mut whole = source(yaml, 5);
    assert_eq!(stemmed.layer_count(), 5);
    let mut stem_mix = LayerMix::untouched();
    let mut whole_mix = LayerMix::untouched();
    let mut stems = [0.0f32; MOST_LAYERS];
    let (mut chords, mut pedal) = (Vec::new(), Vec::new());
    for _ in 0..(8.0 * RATE) as usize {
        stemmed.next_stems(RATE, &mut stem_mix, &mut stems);
        let added = stems[..5].iter().fold(0.0f32, |sum, stem| sum + stem);
        assert_eq!(
            added.to_bits(),
            whole.next_mixed(RATE, &mut whole_mix).to_bits()
        );
        chords.push(stems[CHORDS_LAYER]);
        pedal.push(stems[2]);
    }
    let in_pedal = amplitude_at(stretch(&pedal, 4.0, 8.0), RATE, 82.407);
    let in_chords = amplitude_at(stretch(&chords, 4.0, 8.0), RATE, 82.407);
    assert!(in_chords < 0.001 * in_pedal, "{in_chords} {in_pedal}");
}

/// A pedal added to a recipe leaves its chords as they were: with the pedal
/// muted, the same seed gives the same samples as the recipe without it.
#[test]
fn a_pedal_leaves_the_chords_as_they_were() {
    let chords = "chords: [{ name: D, notes: [D3, A3] }]\nhold: 10 s\n";
    let mut plain = source(chords, 3);
    let mut pedalled = source(&format!("{chords}pedal: {{ notes: [D2] }}\n"), 3);
    let mut mix = LayerMix::untouched();
    mix.set(
        2,
        LayerSetting {
            mute: true,
            ..LayerSetting::UNTOUCHED
        },
    );
    mix.settle();
    let a = render(12.0, RATE, |rate| plain.next_sample(rate));
    let b = render(12.0, RATE, |rate| pedalled.next_mixed(rate, &mut mix));
    let largest = a
        .iter()
        .zip(&b)
        .map(|(x, y)| (x - y).abs())
        .fold(0.0f32, f32::max);
    assert!(largest < 1e-6, "{largest}");
}

/// A strike falling 20 dB in 0.3 s and `tail: { level: -12, ring: 8 s,
/// detune: 8 cents }`. The strike's peak is a sine of amplitude A (level 0:
/// `VOICE_AMPLITUDE`), power A²/2. Two seconds on, the strike is 133 dB down
/// and gone; the tail's power over a second around it (about two of its
/// beats) is 10^(−12/10) · A²/2 falling 20 dB every 8 s: −12 − 20 · 2/8 =
/// −17 dB against the strike's peak (within 2). Without a tail: nothing.
/// And the tail wavers: its two equal voices beat at 440 · (2^(8/1200) − 1)
/// = 2.04 Hz, so between 2 and 4 s its level over 50 ms steps swings by more
/// than 10 dB (a step on a null of the beat is about 20 dB under one on its
/// crest).
#[test]
fn the_tail_lingers_at_its_level_and_wavers() {
    let peak_power = (VOICE_AMPLITUDE as f64).powi(2) / 2.0;
    let render_ping = |settings: &str| {
        let mut pad = a4_ping(settings);
        let mut mix = only_the_events();
        render(11.0, RATE, |rate| pad.next_mixed(rate, &mut mix))
    };
    let tailed = render_ping(", ring: 0.3 s, tail: { level: -12, ring: 8 s, detune: 8 cents }");
    let level_db = |from, to| {
        10.0 * (root_mean_square(stretch(&tailed, from, to)).powi(2) / peak_power).log10()
    };
    let lingering = level_db(7.5, 8.5);
    assert!((lingering + 17.0).abs() < 2.0, "{lingering} dB");
    let plain = render_ping(", ring: 0.3 s");
    let silent = 10.0 * (root_mean_square(stretch(&plain, 7.5, 8.5)).powi(2) / peak_power).log10();
    assert!(silent < -60.0, "{silent} dB");
    let steps: Vec<f64> = (0..40)
        .map(|step| {
            let from = 8.0 + 0.05 * step as f32;
            level_db(from, from + 0.05)
        })
        .collect();
    let loudest = steps.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let quietest = steps.iter().cloned().fold(f64::INFINITY, f64::min);
    assert!(loudest - quietest > 10.0, "{loudest} {quietest}");
}

/// The same swoosh in 500–16 000 Hz, white and brown, at its peak. White:
/// the octave 2–4 kHz holds half the power of 4–8 kHz, −3 dB (within 1).
/// Brown: power per hertz ∝ 1/f² gives an octave's power ∝ 1/f, so 2–4 kHz
/// holds twice 4–8 kHz, +3 dB (within 1); its tilt's corner, 250 Hz, makes
/// it 250 · (atan 16 − atan 8) / (250 · (atan 32 − atan 16)) = +2.98 dB. And
/// both have the same RMS (within 1 dB): the level means the same.
/// (In 1000–8000 Hz the octaves would sit under the band's skirts: 4–8 kHz
/// loses about a quarter of its power to the 8 kHz low-pass, and white reads
/// −1.9 dB; octaves clear of both edges read what the colour says.)
#[test]
fn a_brown_swoosh_falls_six_decibels_an_octave_at_the_same_level() {
    let measure = |colour: &str| {
        let mut pad = source(
            &format!(
                "chords: [{{ name: D, notes: [D3] }}]\nhold: 100 s\n\
                 swoosh: {{ every: 5 s, rise: 1 s, fall: 1 s, band: 500..16000 Hz, \
                 colour: {colour}, level: 0 }}"
            ),
            1,
        );
        let mut mix = only_the_events();
        let samples = render(7.0, RATE, |rate| pad.next_mixed(rate, &mut mix));
        let peak = stretch(&samples, 5.6, 6.4);
        let spectrum = crate::synth::test_support::averaged_power_spectrum(peak);
        let octave = |low, high| crate::synth::test_support::band_power(&spectrum, RATE, low, high);
        let tilt = 10.0 * (octave(2000.0, 4000.0) / octave(4000.0, 8000.0)).log10();
        (tilt, root_mean_square(peak))
    };
    let (white_tilt, white_level) = measure("white");
    let (brown_tilt, brown_level) = measure("brown");
    assert!((white_tilt + 3.0).abs() < 1.0, "white {white_tilt} dB");
    assert!((brown_tilt - 3.0).abs() < 1.0, "brown {brown_tilt} dB");
    let difference = 20.0 * (brown_level / white_level).log10();
    assert!(difference.abs() < 1.0, "{difference} dB");
}

/// Two octaves fit and the choice picks between them, lowest first; one
/// fits and it is taken; none fits and the octave just under the range's
/// low end is taken, as before. D3 (146.83 Hz) into C4–D5 is D4 or D5 (D5
/// equal to D3 · 4 within rounding); into E4–C5, a range under an octave
/// missing D, D4.
#[test]
fn a_pings_octave_is_one_that_fits() {
    let note = |semitones_from_a4: f64| 440.0 * 2f64.powf(semitones_from_a4 / 12.0);
    let (d3, c4, e4, c5, d5) = (note(-19.0), note(-9.0), note(-5.0), note(3.0), note(5.0));
    assert!((ping_octave(d3, c4, d5, 0.2) - 293.665).abs() < 0.01);
    assert!((ping_octave(d3, c4, d5, 0.7) - D5).abs() < 0.01);
    assert!((ping_octave(d3, e4, c5, 0.7) - 293.665).abs() < 0.01);
    assert!((ping_octave(d3, 440.0, 880.0, 0.9) - D5).abs() < 0.01);
}

/// Its stems added up in layer order are `next_mixed` of a second recipe made
/// alike, bit for bit over 10 s at 48 kHz: `next_mixed` is that sum, one
/// code path. All four layers sound: a chord with colour, pings every
/// second or so, a swoosh every second; each stem carries power.
#[test]
fn its_stems_add_up_to_the_whole() {
    let yaml = "chords: [{ name: D, notes: [D3, A3], colour: [E4] }]\nhold: 100 s\n\
                pings: [{ every: 1 s }]\nswoosh: { every: 1 s, rise: 0.3 s, fall: 0.3 s }\n";
    let mut stemmed = source(yaml, 5);
    let mut whole = source(yaml, 5);
    assert!(stemmed.layers_separable());
    assert_eq!(stemmed.layer_count(), 4);
    let mut stem_mix = LayerMix::untouched();
    let mut whole_mix = LayerMix::untouched();
    let mut stems = [0.0f32; MOST_LAYERS];
    let mut powers = [0.0f64; 4];
    for _ in 0..(10.0 * RATE) as usize {
        assert!(stemmed.next_stems(RATE, &mut stem_mix, &mut stems));
        let added = stems[..4].iter().fold(0.0f32, |sum, stem| sum + stem);
        let expected = whole.next_mixed(RATE, &mut whole_mix);
        assert_eq!(added.to_bits(), expected.to_bits());
        for (power, stem) in powers.iter_mut().zip(&stems) {
            *power += (*stem as f64).powi(2);
        }
    }
    assert!(powers.iter().all(|&power| power > 0.0), "{powers:?}");
}

/// A chord under one noise layer, `noise`, written as YAML's flow list
/// items; the chord muted in [`only_the_events`].
fn noisy(noise: &str) -> RecipeSource {
    source(
        &format!("chords: [{{ name: D, notes: [D3] }}]\nhold: 100 s\nnoise: [{noise}]"),
        1,
    )
}

/// The noise layers' stems alone (the chords and colour muted), from 5 s
/// (after the piece's 4 s fade-in) to `seconds`.
fn noise_alone(noise: &str, seconds: f32) -> Vec<f32> {
    let mut pad = noisy(noise);
    let mut mix = only_the_events();
    let samples = render(seconds, RATE, |rate| pad.next_mixed(rate, &mut mix));
    samples[(5.0 * RATE) as usize..].to_vec()
}

/// A level against one chord note at full, as an RMS: its peak amplitude,
/// `VOICE_AMPLITUDE`, times 10^(level/20).
fn decibels_against_a_chord_note(power: f64) -> f64 {
    10.0 * (power / (VOICE_AMPLITUDE as f64).powi(2)).log10()
}

/// White noise in 500–2000 Hz, `level: -6`. Its scale makes the colour's
/// power between the edges 10^(−6/10) of a chord note's peak amplitude
/// squared. Through the band's two fourth-order Butterworths, worked out
/// from their digital responses: the layer's whole RMS is the level +0.11 dB
/// (the skirts outside the edges give back a little more than the corners
/// take inside them), and between the edges it is the level −0.62 dB. Over
/// 20 s each reading has a spread of about 0.02 dB; within 0.2 dB of both,
/// so within 0.5 dB of the level.
#[test]
fn a_white_noise_layer_sounds_at_its_level() {
    let samples = noise_alone(
        "{ name: hiss, band: 500..2000 Hz, colour: white, level: -6 }",
        25.0,
    );
    let whole = decibels_against_a_chord_note(root_mean_square(&samples).powi(2));
    assert!((whole - (-6.0 + 0.11)).abs() < 0.2, "{whole} dB");
    let spectrum = crate::synth::test_support::averaged_power_spectrum(&samples);
    let all = crate::synth::test_support::band_power(&spectrum, RATE, 0.0, RATE / 2.0);
    let inside = crate::synth::test_support::band_power(&spectrum, RATE, 500.0, 2000.0);
    let between_the_edges = whole + 10.0 * (inside / all).log10();
    assert!(
        (between_the_edges - (-6.0 - 0.62)).abs() < 0.2,
        "{between_the_edges} dB"
    );
}

/// The band's edges are fourth-order Butterworths: an analogue one is
/// 10 · log10(1 / (1 + 2⁸)) = −24.1 dB an octave beyond its corner. Digital
/// (the bilinear map, corners prewarped), for white noise in 500–2000 Hz at
/// 48 kHz: at 250 Hz −24.08 dB and at 4 kHz −24.67 dB against 1 kHz (where
/// both edges together take 0.03 dB). Measured as power per hertz over
/// ±4 % around each, within 1.5 dB of −24.1, and so at least 21 dB down.
#[test]
fn a_noise_layers_skirts_fall_twenty_four_decibels_an_octave() {
    let samples = noise_alone("{ name: hiss, band: 500..2000 Hz, level: 0 }", 35.0);
    let spectrum = crate::synth::test_support::averaged_power_spectrum(&samples);
    let density = |hertz: f32| {
        crate::synth::test_support::band_density_db(&spectrum, RATE, 0.96 * hertz, 1.04 * hertz)
    };
    let middle = density(1000.0);
    for hertz in [250.0, 4000.0] {
        let down = density(hertz) - middle;
        assert!((down + 24.1).abs() < 1.5, "{down} dB at {hertz} Hz");
        assert!(down < -21.0, "{down} dB at {hertz} Hz");
    }
}

/// The power of each third octave from 315 Hz to 2 kHz (centres
/// 1000 · 2^(k/3)), as power per hertz times its width.
fn third_octaves(samples: &[f32]) -> Vec<f64> {
    let spectrum = crate::synth::test_support::averaged_power_spectrum(samples);
    (-5..=3)
        .map(|step| {
            let centre = 1000.0 * 2f32.powf(step as f32 / 3.0);
            let (low, high) = (
                centre * 2f32.powf(-1.0 / 6.0),
                centre * 2f32.powf(1.0 / 6.0),
            );
            crate::synth::test_support::band_density_db(&spectrum, RATE, low, high)
                + 10.0 * ((high - low) as f64).log10()
        })
        .collect()
}

/// Pink noise in 200–3200 Hz: Kellet's filter is within 0.04 dB of 1/f, so
/// every third octave from 315 Hz to 2 kHz holds the same power; through the
/// edges' digital responses the nine are within −0.09 to +0.05 dB of their
/// mean. Measured within 1.5 dB of it.
#[test]
fn a_pink_noise_layer_is_flat_in_third_octaves() {
    let samples = noise_alone("{ name: air, band: 200..3200 Hz, colour: pink }", 25.0);
    let thirds = third_octaves(&samples);
    let mean = thirds.iter().sum::<f64>() / thirds.len() as f64;
    for (step, third) in thirds.iter().enumerate() {
        assert!(
            (third - mean).abs() < 1.5,
            "third {step}: {third} against {mean}"
        );
    }
}

/// Brown noise in 200–3200 Hz falls 6 dB an octave: its tilt, a one-pole
/// with its corner an octave under the band (100 Hz), gives power per hertz
/// ∝ 1 / (1 + (f/100)²), whose least-squares slope over the third octaves
/// from 315 Hz to 2 kHz is −5.87 dB an octave. Measured within 1 dB of −6.
/// White in the same band is flat (0 within 0.5 dB an octave).
#[test]
fn a_brown_noise_layer_falls_six_decibels_an_octave() {
    let slope = |colour: &str| {
        let samples = noise_alone(
            &format!("{{ name: deep, band: 200..3200 Hz, colour: {colour} }}"),
            25.0,
        );
        let spectrum = crate::synth::test_support::averaged_power_spectrum(&samples);
        crate::synth::test_support::spectral_slope_db_per_octave(&spectrum, RATE, 281.0, 2245.0)
    };
    let brown = slope("brown");
    assert!((brown + 6.0).abs() < 1.0, "brown {brown} dB an octave");
    let white = slope("white");
    assert!(white.abs() < 0.5, "white {white} dB an octave");
}

/// White, pink and brown in 500–2000 Hz at the same level hold the same
/// power between the edges: worked out through the edges' digital
/// responses, −0.62, −0.60 and −0.60 dB under the level. Measured within
/// 0.5 dB of each other.
#[test]
fn the_three_colours_have_the_same_band_level() {
    let inside = |colour: &str| {
        let samples = noise_alone(
            &format!("{{ name: hiss, band: 500..2000 Hz, colour: {colour}, level: -10 }}"),
            25.0,
        );
        let spectrum = crate::synth::test_support::averaged_power_spectrum(&samples);
        let all = crate::synth::test_support::band_power(&spectrum, RATE, 0.0, RATE / 2.0);
        let between = crate::synth::test_support::band_power(&spectrum, RATE, 500.0, 2000.0);
        decibels_against_a_chord_note(root_mean_square(&samples).powi(2))
            + 10.0 * (between / all).log10()
    };
    let levels = [inside("white"), inside("pink"), inside("brown")];
    let loudest = levels.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let quietest = levels.iter().cloned().fold(f64::INFINITY, f64::min);
    assert!(loudest - quietest < 0.5, "{levels:?}");
}

/// The scale by hand. White in 500–2000 Hz at 48 kHz: uniform noise's power
/// 1/3 spread over 24 kHz, of which the band holds 1500 Hz, so scale² =
/// 3 · 24000 / 1500 = 48. Pink: P · ln(ω_high / ω_low) with P read at the
/// band's middle against the filter's power gain integrated over the band
/// (trapezoids, 20 000 of them): within 0.05 dB, for the hum's band, the
/// air's and 20 Hz–20 kHz, at 44.1, 48 and 96 kHz.
#[test]
fn the_noise_scale_is_the_band_share_worked_out_by_hand() {
    let white = noise_scale(NoiseColour::White, 500.0, 2000.0, 48_000.0);
    assert!((white * white - 48.0).abs() < 1e-9, "{}", white * white);
    for rate in [44_100.0, 48_000.0, 96_000.0] {
        for (low, high) in [(150.0, 260.0), (1500.0, 9000.0), (20.0, 20_000.0)] {
            let top = f64::min(high, 0.45 * rate);
            let (omega_low, omega_high) = (
                std::f64::consts::TAU * low / rate,
                std::f64::consts::TAU * top / rate,
            );
            let steps = 20_000;
            let width = (omega_high - omega_low) / steps as f64;
            let integral: f64 = (0..=steps)
                .map(|step| {
                    let ends = if step == 0 || step == steps { 0.5 } else { 1.0 };
                    ends * KelletPinkFilter::power_gain(omega_low + step as f64 * width)
                })
                .sum::<f64>()
                * width;
            let exact = (3.0 * std::f64::consts::PI / integral).sqrt();
            let scale = noise_scale(NoiseColour::Pink, low, high, rate);
            let off = 20.0 * (scale / exact).log10();
            assert!(off.abs() < 0.05, "{low}..{high} Hz at {rate}: {off} dB");
        }
    }
}

/// A recipe with pings, a swoosh and two noise layers: the noises are the
/// last two layers, keyed by their names (`Recipe::layers`), each its own
/// stem; the stems add up to `next_mixed` bit for bit; the hum's stem holds
/// its band (150–260 Hz more than 100 times 1–4 kHz) and the air's its own
/// (1.5–9 kHz more than 100 times 150–260 Hz).
#[test]
fn a_noise_layer_is_its_own_layer_and_stem() {
    let yaml = "chords: [{ name: D, notes: [D3, A3], colour: [E4] }]\nhold: 100 s\n\
                pings: [{ every: 1 s }]\nswoosh: { every: 1 s, rise: 0.3 s, fall: 0.3 s }\n\
                noise:\n\
                - { name: hum, band: 150..260 Hz, level: -20 }\n\
                - { name: air, band: 1500..9000 Hz, colour: pink, level: -30 }\n";
    assert_eq!(
        recipe(yaml).layers(),
        ["chords", "colour", "pings", "swoosh", "hum", "air"]
    );
    let mut stemmed = source(yaml, 5);
    let mut whole = source(yaml, 5);
    assert_eq!(stemmed.layer_count(), 6);
    let mut stem_mix = LayerMix::untouched();
    let mut whole_mix = LayerMix::untouched();
    let mut stems = [0.0f32; MOST_LAYERS];
    let (mut hum, mut air) = (Vec::new(), Vec::new());
    for _ in 0..(8.0 * RATE) as usize {
        stemmed.next_stems(RATE, &mut stem_mix, &mut stems);
        let added = stems[..6].iter().fold(0.0f32, |sum, stem| sum + stem);
        assert_eq!(
            added.to_bits(),
            whole.next_mixed(RATE, &mut whole_mix).to_bits()
        );
        hum.push(stems[4]);
        air.push(stems[5]);
    }
    let power = |samples: &[f32], low, high| {
        let spectrum =
            crate::synth::test_support::averaged_power_spectrum(stretch(samples, 4.0, 8.0));
        crate::synth::test_support::band_power(&spectrum, RATE, low, high)
    };
    assert!(power(&hum, 150.0, 260.0) > 100.0 * power(&hum, 1000.0, 4000.0));
    assert!(power(&air, 1500.0, 9000.0) > 100.0 * power(&air, 150.0, 260.0));
}

/// Noise layers added to a recipe leave everything else as it was: its
/// chords, pings and swoosh, sample for sample with the noises muted. Each
/// noise has a stream of its own.
#[test]
fn noise_layers_leave_the_chords_as_they_were() {
    let rest = "chords: [{ name: D, notes: [D3, A3] }]\nhold: 10 s\n\
                pings: [{}]\nswoosh: { every: 1 s }\n";
    let mut plain = source(rest, 3);
    let mut noisy = source(
        &format!(
            "{rest}noise: [{{ name: hum, band: 150..260 Hz }}, \
             {{ name: air, band: 1500..9000 Hz, colour: pink }}]\n"
        ),
        3,
    );
    let mut mix = LayerMix::untouched();
    let muted = LayerSetting {
        mute: true,
        ..LayerSetting::UNTOUCHED
    };
    mix.set(4, muted);
    mix.set(5, muted);
    mix.settle();
    let a = render(12.0, RATE, |rate| plain.next_sample(rate));
    let b = render(12.0, RATE, |rate| noisy.next_mixed(rate, &mut mix));
    let largest = a
        .iter()
        .zip(&b)
        .map(|(x, y)| (x - y).abs())
        .fold(0.0f32, f32::max);
    assert!(largest < 1e-6, "{largest}");
}
