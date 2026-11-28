//! The note that leads in each octave: the top line of a piece ("C5 leads
//! while the C chord sounds, D5 while D does"), and how far the octave's
//! level swings against the whole file.
//!
//! Frames are Hann-windowed, 4 s long, every 2 s. The notes run from C2
//! (MIDI 36, 65.41 Hz) to B7 (MIDI 107, 3951 Hz) against A4 = 440 Hz
//! (frequency = 440·2^((midi − 69)/12)). A note's band runs 50 cents either
//! side of it, so the bands tile the range and every bin belongs to one note
//! at most; a note's power in a frame is the sum of its bins. Octave `o` in
//! scientific pitch (4 is C4 to B4) holds MIDI 12·(o+1) to 12·(o+1)+11; an
//! octave with a note whose band reaches over 0.45 × the sample rate is left
//! out whole.
//!
//! A frame counts for an octave when the octave's power (the sum of its
//! twelve notes) is no more than 70 dB under the file's mean power (the mean
//! over frames of each frame's power over all bins). Over its counted
//! frames, each frame's leading note is its loudest, and its dominance the
//! leading note's power over the octave's. An octave is reported when it
//! holds tones: at least four counted frames and a mean dominance of at
//! least 0.25. Four counted frames need at least a 10 s file.
//!
//! Why 0.25 parts tones from noise: noise spreads an octave's power over its
//! twelve notes. Each note's band is a fixed 100 cents, so its width in
//! hertz grows with the note: the top note's band is 2^(11/12) = 1.89 times
//! as wide as the bottom note's. Pink noise (power per hertz ∝ 1/f) gives
//! every note the same expected power, 1/12 = 0.083 of the octave; white
//! noise (flat per hertz) gives each note its width's share, the top note
//! 1.89 / 16.8 = 0.112 (16.8 = the twelve widths summed, the bottom one 1).
//! The frame-to-frame scatter of a narrow band's power then lifts the
//! loudest of twelve above its expected share, most in the low octaves,
//! whose bands hold the fewest bins (C2: fifteen). Measured over 60 s of
//! noise, the mean dominance per octave ran from 0.09 (octave 7) to 0.13
//! (octave 2) for pink and from 0.11 to 0.14 for white (octave 7 at the
//! 0.112 above): well under 0.25. A single held tone has a dominance near 1.
//!
//! Known gaps. Notes are read against A4 = 440 Hz: a piece tuned elsewhere
//! (A = 449 Hz is 35 cents up) still falls in the right bands up to 50 cents
//! off, beyond that it reads as the neighbouring note. A chord of four equal
//! notes in one octave has a dominance near 0.25 and may fall either side of
//! the gate.

use std::array::from_fn;
use std::ops::Range;

use crate::report::{LeadingNote, OctaveLead, Spread};
use crate::short_time::for_each_frame;
use crate::statistics::{decibels_power, mean, quantile};

/// The frame length (s): a 0.25 Hz bin, so the 3.8 Hz band of C2 still holds
/// fifteen bins.
const FRAME_SECONDS: usize = 4;
/// From one frame to the next (s).
const HOP_SECONDS: usize = 2;
/// The lowest octave read (C2, 65.41 Hz, to B2).
const LOWEST_OCTAVE: i32 = 2;
/// The highest octave read (C7 to B7, 3951 Hz).
const HIGHEST_OCTAVE: i32 = 7;
const NOTES_PER_OCTAVE: usize = 12;
/// The tuning reference: MIDI 69 is A4 at 440 Hz.
const REFERENCE_MIDI: i32 = 69;
const REFERENCE_HERTZ: f64 = 440.0;
/// A note whose band reaches over this fraction of the sample rate is left
/// out, and its octave with it: too near Nyquist to trust.
const HIGHEST_FRACTION_OF_RATE: f64 = 0.45;
/// A frame counts for an octave when the octave is no more than this far
/// under the file's mean power (dB).
const FLOOR_DECIBELS: f64 = 70.0;
/// An octave is reported over at least this many counted frames.
const MINIMUM_FRAMES: usize = 4;
/// An octave is reported when its leading notes hold at least this share of
/// its power on average (noise: 0.09 to 0.14, see above).
const MINIMUM_DOMINANCE: f64 = 0.25;
/// A note that leads in fewer than this share of the counted frames is not
/// listed.
const SHARE_FLOOR: f64 = 0.05;
/// At most this many leading notes are listed.
const MOST_NOTES: usize = 3;

/// One frame's power per note of one octave, C first.
type OctavePowers = [f64; NOTES_PER_OCTAVE];

/// The octaves of `samples` that hold tones, lowest first, each with the
/// notes that lead in it.
pub(crate) fn leading_notes(samples: &[f32], sample_rate: u32) -> Vec<OctaveLead> {
    let window = FRAME_SECONDS * sample_rate as usize;
    let hop = HOP_SECONDS * sample_rate as usize;
    let octaves = octave_bands(window, sample_rate);
    let mut totals = Vec::new();
    let mut powers: Vec<Vec<OctavePowers>> = vec![Vec::new(); octaves.len()];
    for_each_frame(samples, window, hop, |_, power| {
        totals.push(power.iter().sum::<f64>());
        for ((_, bands), frames) in octaves.iter().zip(&mut powers) {
            frames.push(from_fn(|note| power[bands[note].clone()].iter().sum()));
        }
    });
    let mean_power = mean(&totals);
    octaves
        .iter()
        .zip(&powers)
        .filter_map(|((octave, _), frames)| octave_lead(*octave, frames, mean_power))
        .collect()
}

/// Each octave read at `sample_rate`, with the bins of each of its notes in
/// frames of `window` samples. Neighbouring notes share one edge, computed
/// once, so no bin falls in two bands or between them.
fn octave_bands(window: usize, sample_rate: u32) -> Vec<(i32, [Range<usize>; NOTES_PER_OCTAVE])> {
    let highest_hertz = HIGHEST_FRACTION_OF_RATE * sample_rate as f64;
    // Bin k sits at k·rate/window Hz; a band takes the bins from its lower
    // edge up to, not including, its upper edge.
    let first_bin_from = |hertz: f64| (hertz * window as f64 / sample_rate as f64).ceil() as usize;
    (LOWEST_OCTAVE..=HIGHEST_OCTAVE)
        .filter_map(|octave| {
            let first = first_midi(octave);
            let edges: [f64; NOTES_PER_OCTAVE + 1] =
                from_fn(|index| lower_edge_hertz(first + index as i32));
            (edges[NOTES_PER_OCTAVE] <= highest_hertz).then(|| {
                let bands =
                    from_fn(|note| first_bin_from(edges[note])..first_bin_from(edges[note + 1]));
                (octave, bands)
            })
        })
        .collect()
}

/// The MIDI number of the C that begins `octave`.
fn first_midi(octave: i32) -> i32 {
    NOTES_PER_OCTAVE as i32 * (octave + 1)
}

/// Where the band of `midi` begins: 50 cents under the note.
fn lower_edge_hertz(midi: i32) -> f64 {
    REFERENCE_HERTZ * 2f64.powf(((midi - REFERENCE_MIDI) as f64 - 0.5) / 12.0)
}

/// The decision for one octave from its note powers per frame (`frames`, in
/// order of time) and the file's mean power per frame: `None` when it does
/// not hold tones.
fn octave_lead(octave: i32, frames: &[OctavePowers], mean_power: f64) -> Option<OctaveLead> {
    let floor = mean_power * decibels_power(-FLOOR_DECIBELS);
    let mut levels = Vec::new();
    let mut leaders = Vec::new();
    let mut dominance_sum = 0.0;
    for notes in frames {
        let octave_power: f64 = notes.iter().sum();
        if !(octave_power > 0.0 && octave_power >= floor) {
            continue;
        }
        let leader = loudest(notes);
        levels.push(10.0 * (octave_power / mean_power).log10());
        leaders.push(leader);
        dominance_sum += notes[leader] / octave_power;
    }
    let counted = leaders.len();
    if counted < MINIMUM_FRAMES || dominance_sum / (counted as f64) < MINIMUM_DOMINANCE {
        return None;
    }

    let mut led = [0usize; NOTES_PER_OCTAVE];
    for &leader in &leaders {
        led[leader] += 1;
    }
    let mut notes: Vec<LeadingNote> = led
        .iter()
        .enumerate()
        .map(|(note, &count)| LeadingNote {
            midi: (first_midi(octave) + note as i32) as u8,
            share: count as f64 / counted as f64,
        })
        .filter(|note| note.share >= SHARE_FLOOR)
        .collect();
    // Stable: of equal shares, the lower note stays first.
    notes.sort_by(|first, second| second.share.total_cmp(&first.share));
    notes.truncate(MOST_NOTES);

    let changes = leaders.windows(2).filter(|pair| pair[0] != pair[1]).count();
    let minutes = counted as f64 * HOP_SECONDS as f64 / 60.0;
    Some(OctaveLead {
        octave,
        relative_decibels: Spread {
            median: quantile(&levels, 0.5)?,
            p10: quantile(&levels, 0.1)?,
            p90: quantile(&levels, 0.9)?,
        },
        notes,
        changes_per_minute: changes as f64 / minutes,
    })
}

/// The index of the loudest note; of equal ones, the lowest.
fn loudest(notes: &OctavePowers) -> usize {
    let mut leader = 0;
    for (note, power) in notes.iter().enumerate() {
        if *power > notes[leader] {
            leader = note;
        }
    }
    leader
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_signals::{sine, Noise, RATE};

    /// `second` added into `first`, sample by sample.
    fn mixed(mut first: Vec<f32>, second: &[f32]) -> Vec<f32> {
        for (sample, added) in first.iter_mut().zip(second) {
            *sample += added;
        }
        first
    }

    /// One frame with all of an octave's power in `note`.
    fn tone(note: usize, power: f64) -> OctavePowers {
        let mut notes = [0.0; NOTES_PER_OCTAVE];
        notes[note] = power;
        notes
    }

    /// Frames of 4 s every 2 s over 60 s: (60 − 4) / 2 + 1 = 29 frames,
    /// starting at 0, 2, …, 56 s. C5 sounds to 40 s: the 19 frames starting
    /// at 0 to 36 s hear C5 only, the 9 starting at 40 to 56 s D5 only, and
    /// the frame starting at 38 s hears 2 s of each, mirrored under the
    /// symmetric Hann window, so it is a tie the noise settles (with this
    /// seed, for D5: 19 and 10 frames). C5 leads in
    /// 19 or 20 of 29 frames (0.655 or 0.690), D5 in the rest (0.345 or
    /// 0.310): within 0.05 of 2/3 and 1/3 either way. Either way the lead
    /// changes once over 29 counted frames × 2 s = 58 s: 60/58 = 1.034 per
    /// minute. The bed of pink noise sits about 40 dB under the tones in
    /// every other octave, so those octaves count but hold no tones.
    #[test]
    fn a_top_line_from_c5_to_d5_over_pink_noise() {
        let mut line = sine(523.25, 0.1, 40.0);
        line.extend(sine(587.33, 0.1, 20.0));
        let bed = Noise::new(5).pink(0.003, 60.0);
        let leads = leading_notes(&mixed(line, &bed), RATE);
        assert_eq!(leads.len(), 1, "{leads:?}");
        let lead = &leads[0];
        assert_eq!(lead.octave, 5);
        assert_eq!(lead.notes.len(), 2, "{lead:?}");
        assert_eq!(lead.notes[0].midi, 72);
        assert_eq!(lead.notes[1].midi, 74);
        assert!((lead.notes[0].share - 2.0 / 3.0).abs() <= 0.05, "{lead:?}");
        assert!((lead.notes[1].share - 1.0 / 3.0).abs() <= 0.05, "{lead:?}");
        let c5_frames = (lead.notes[0].share * 29.0).round();
        assert!(c5_frames == 19.0 || c5_frames == 20.0, "{lead:?}");
        assert!((lead.notes[0].share + lead.notes[1].share - 1.0).abs() < 1e-12);
        let expected = 60.0 / 58.0;
        assert!(
            (lead.changes_per_minute - expected).abs() <= 0.05 * expected,
            "{lead:?}"
        );
    }

    /// Noise holds no tones: pink noise gives each note 1/12 of an octave on
    /// average, white noise the top note 0.112; the loudest of twelve
    /// scattered bands stays far under the 0.25 gate in every octave
    /// (measured: mean dominance 0.09 to 0.14).
    #[test]
    fn noise_alone_has_no_leading_notes() {
        let pink = Noise::new(7).pink(0.05, 60.0);
        assert_eq!(leading_notes(&pink, RATE), Vec::new());
        let white = Noise::new(8).white(0.05, 60.0);
        assert_eq!(leading_notes(&white, RATE), Vec::new());
    }

    /// A2 at amplitude 0.2 (power 0.02) with A5 at 0.02 (power 0.0002), 30 s:
    /// 14 frames. The file's power per frame is the sum, 0.0202, so octave
    /// 5 sits at 10·log10(0.0002 / 0.0202) = −20.04 dB and octave 2 at
    /// 10·log10(0.02 / 0.0202) = −0.04 dB, in every frame. Each is led by its
    /// A (MIDI 45 and 81) throughout: share 1, no changes. The other octaves
    /// hold only the window's side lobes, over 100 dB down: not counted.
    #[test]
    fn levels_of_two_octaves_against_the_file() {
        let pair = mixed(sine(110.0, 0.2, 30.0), &sine(880.0, 0.02, 30.0));
        let leads = leading_notes(&pair, RATE);
        assert_eq!(leads.len(), 2, "{leads:?}");
        let (low, high) = (&leads[0], &leads[1]);
        assert_eq!(low.octave, 2);
        assert_eq!(high.octave, 5);
        assert!(
            (low.relative_decibels.median + 0.04).abs() <= 0.5,
            "{low:?}"
        );
        assert!(
            (high.relative_decibels.median + 20.04).abs() <= 0.5,
            "{high:?}"
        );
        assert_eq!(
            low.notes,
            vec![LeadingNote {
                midi: 45,
                share: 1.0
            }]
        );
        assert_eq!(
            high.notes,
            vec![LeadingNote {
                midi: 81,
                share: 1.0
            }]
        );
        assert_eq!(low.changes_per_minute, 0.0);
        assert_eq!(high.changes_per_minute, 0.0);
    }

    /// 452.9 Hz sits 0.007 Hz over the edge between A4 and A#4
    /// (440·2^(1/24) = 452.893 Hz), its window's main lobe split across the
    /// two bands. Whichever holds more leads, but the octave's power is the
    /// whole tone, counted once: its level is the file's, 0 dB. In 0.25 Hz
    /// bins the tone sits at bin 1811.6 and the edge at 1811.57, so A#4
    /// (bins from 1812) holds the nearer bins and leads in every frame of
    /// the 20 s (9 frames); the test asks only that the shares of MIDI 69
    /// and 70 sum to 1.
    #[test]
    fn a_tone_on_a_band_edge_is_counted_once() {
        let leads = leading_notes(&sine(452.9, 0.1, 20.0), RATE);
        assert_eq!(leads.len(), 1, "{leads:?}");
        let lead = &leads[0];
        assert_eq!(lead.octave, 4);
        assert!(lead
            .notes
            .iter()
            .all(|note| note.midi == 69 || note.midi == 70));
        let shares: f64 = lead.notes.iter().map(|note| note.share).sum();
        assert!((shares - 1.0).abs() < 1e-12, "{lead:?}");
        assert!(lead.relative_decibels.median.abs() <= 0.5, "{lead:?}");
    }

    /// Under 10 s there are fewer than four frames: nothing is reported.
    #[test]
    fn a_short_file_has_no_leading_notes() {
        assert_eq!(leading_notes(&sine(440.0, 0.1, 9.0), RATE), Vec::new());
    }

    /// Ten frames of octave 4 led by C, C, C, E, E, E, C, C, C, G: C leads
    /// 6/10, E 3/10, G 1/10 (MIDI 60, 64, 67). Three changes over 10 frames
    /// × 2 s = 1/3 minute: 9 per minute. The octave's powers 1, 0.1 and 0.01
    /// against a mean power of 1 are 0, −10 and −20 dB.
    #[test]
    fn shares_order_and_changes_from_a_table() {
        let powers = [1.0, 1.0, 1.0, 0.1, 0.1, 0.1, 0.01, 0.01, 0.01, 0.01];
        let leaders = [0, 0, 0, 4, 4, 4, 0, 0, 0, 7];
        let frames: Vec<OctavePowers> = leaders
            .iter()
            .zip(powers)
            .map(|(&note, power)| tone(note, power))
            .collect();
        let lead = octave_lead(4, &frames, 1.0).expect("tones");
        assert_eq!(lead.octave, 4);
        let listed: Vec<(u8, f64)> = lead.notes.iter().map(|n| (n.midi, n.share)).collect();
        assert_eq!(listed, vec![(60, 0.6), (64, 0.3), (67, 0.1)]);
        assert!((lead.changes_per_minute - 9.0).abs() < 1e-12);
        // Sorted: −20 ×4, −10 ×3, 0 ×3; position 4.5 of 9 is −10.
        assert!((lead.relative_decibels.median + 10.0).abs() < 1e-9);
        assert!((lead.relative_decibels.p10 + 20.0).abs() < 1e-9);
        assert!(lead.relative_decibels.p90.abs() < 1e-9);
    }

    /// At most three notes: of 20 frames led by C ×8, D ×6, E ×4, F ×2,
    /// F (0.1, over the floor) is the fourth and is not listed.
    #[test]
    fn at_most_three_notes_are_listed() {
        let mut frames = Vec::new();
        for (note, count) in [(0, 8), (2, 6), (4, 4), (5, 2)] {
            frames.extend(std::iter::repeat_n(tone(note, 1.0), count));
        }
        let lead = octave_lead(3, &frames, 1.0).expect("tones");
        let listed: Vec<(u8, f64)> = lead.notes.iter().map(|n| (n.midi, n.share)).collect();
        assert_eq!(listed, vec![(48, 0.4), (50, 0.3), (52, 0.2)]);
    }

    /// The floor: of 25 frames, a note leading one (0.04) is left out; of 20
    /// frames, a note leading one (exactly 0.05) is kept.
    #[test]
    fn notes_leading_under_five_percent_are_left_out() {
        let mut frames = vec![tone(9, 1.0); 24];
        frames.push(tone(11, 1.0));
        let lead = octave_lead(4, &frames, 1.0).expect("tones");
        assert_eq!(
            lead.notes,
            vec![LeadingNote {
                midi: 69,
                share: 0.96
            }]
        );

        let mut frames = vec![tone(9, 1.0); 19];
        frames.push(tone(11, 1.0));
        let lead = octave_lead(4, &frames, 1.0).expect("tones");
        assert_eq!(
            lead.notes,
            vec![
                LeadingNote {
                    midi: 69,
                    share: 0.95
                },
                LeadingNote {
                    midi: 71,
                    share: 0.05
                },
            ]
        );
    }

    /// Powers 4, 3, 3, 2, 2, 2 sum to 16: the leader holds exactly 0.25 and
    /// the octave is reported. Raise the last to 2.25: 4 / 16.25 = 0.246,
    /// and it is not.
    #[test]
    fn the_dominance_gate_at_a_quarter() {
        let even: OctavePowers = [4.0, 3.0, 3.0, 2.0, 2.0, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        assert!(octave_lead(4, &[even; 6], 16.0).is_some());
        let mut spread = even;
        spread[5] = 2.25;
        assert!(octave_lead(4, &[spread; 6], 16.0).is_none());
    }

    /// Three frames are too few, four enough. Frames 80 dB under the mean
    /// power do not count toward the four; frames 60 dB under do. Silent
    /// frames never count, even against a silent file.
    #[test]
    fn four_counted_frames_at_least() {
        assert!(octave_lead(4, &[tone(0, 1.0); 3], 1.0).is_none());
        assert!(octave_lead(4, &[tone(0, 1.0); 4], 1.0).is_some());

        let mut frames = vec![tone(0, 1.0); 3];
        frames.extend(vec![tone(0, 1e-8); 5]);
        assert!(octave_lead(4, &frames, 1.0).is_none());

        let mut frames = vec![tone(0, 1.0); 3];
        frames.push(tone(0, 1e-6));
        let lead = octave_lead(4, &frames, 1.0).expect("four counted");
        // Sorted: −60, 0, 0, 0; position 0.3 of 3: 0.7 × −60 = −42.
        assert!((lead.relative_decibels.p10 + 42.0).abs() < 1e-9);

        assert!(octave_lead(4, &[[0.0; NOTES_PER_OCTAVE]; 6], 0.0).is_none());
    }
}
