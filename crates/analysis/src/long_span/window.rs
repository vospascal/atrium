//! One window's measures, from its channels' mean power spectrum: the note
//! profile and what it says (tonal centre, loudest octave), the tuning, the
//! level, the brightness, the layers' balance, the onsets.
//!
//! The spectrum is the mean of 2^n-sample Hann frames half overlapping
//! (the frame is the smallest power of two over 0.65 s: 2^15 at 48 kHz,
//! 1.46 Hz bins, to resolve the semitones at 40 Hz, 2.4 Hz apart). Each
//! channel's is normalised so its bins sum to the window's mean square, and
//! the channels are combined as the report combines levels (the mean of the
//! two ears, the sum of speakers), so the level is the report's and the
//! tonal measures never see two channels cancel.

use crate::notes::{nearest_midi, pitch_class_name};
use crate::onsets::onsets;
use crate::report::{BandBalance, LongSpanWindow};
use crate::short_time::for_each_frame;
use crate::signal::{Calibration, Combination};
use crate::statistics::power_decibels;
use crate::weighting::a_weighting;

/// The note profile covers MIDI notes 28 (E1, 41.2 Hz) to 107 (B7, 3951 Hz):
/// the notes whose centres lie between 40 Hz and 4 kHz.
pub(crate) const FIRST_NOTE: i32 = 28;
const NOTES: usize = 80;
/// The frame is the smallest power of two over this long (s).
const FRAME_SECONDS: f64 = 0.65;
/// The brightness, as the report's colour takes it (Hz).
const CENTROID_LOW: f64 = 20.0;
const CENTROID_HIGH: f64 = 20_000.0;
/// The bands' edges (Hz): sub, low, middle, air.
const BAND_EDGES: [(f64, f64); 4] = [
    (20.0, 60.0),
    (60.0, 250.0),
    (250.0, 2000.0),
    (2000.0, 12_000.0),
];
/// A band's level relative to the whole is not reported below this (dB): a
/// clean render's empty band is at -140, a recording's is not, and the
/// distance between them should not be a hundred decibels of nothing.
const BAND_FLOOR_DECIBELS: f64 = -90.0;

/// What does not change from window to window.
pub(super) struct Tables {
    sample_rate: u32,
    calibration: Calibration,
    combination: Combination,
    channels: usize,
    frame: usize,
    bin_hertz: f64,
    /// The squared A-weighting at each bin.
    a_power: Vec<f64>,
    /// The note-profile index of each bin, if it is in 40 Hz to 4 kHz.
    note_of_bin: Vec<Option<usize>>,
    /// The bins from which and to which the whole and the centroid count.
    whole: (usize, usize),
    centroid: (usize, usize),
    bands: [(usize, usize); 4],
}

impl Tables {
    pub(super) fn new(
        sample_rate: u32,
        channels: usize,
        calibration: Calibration,
        combination: Combination,
    ) -> Self {
        let frame = ((FRAME_SECONDS * sample_rate as f64) as usize).next_power_of_two();
        let bin_hertz = sample_rate as f64 / frame as f64;
        let bins = frame / 2 + 1;
        let hertz = |bin: usize| bin as f64 * bin_hertz;
        let a_power = (0..bins)
            .map(|bin| a_weighting(hertz(bin)).powi(2))
            .collect();
        let note_of_bin = (0..bins)
            .map(|bin| {
                let frequency = hertz(bin);
                if !(40.0..=4000.0).contains(&frequency) {
                    return None;
                }
                let index = nearest_midi(frequency) - FIRST_NOTE;
                (0..NOTES as i32).contains(&index).then_some(index as usize)
            })
            .collect();
        // The bins whose frequency is in [low, high).
        let range = |low: f64, high: f64| {
            let first = (low / bin_hertz).ceil() as usize;
            let end = ((high / bin_hertz).ceil() as usize).min(bins);
            (first.min(end), end)
        };
        let nyquist = sample_rate as f64 / 2.0;
        Self {
            sample_rate,
            calibration,
            combination,
            channels,
            frame,
            bin_hertz,
            a_power,
            note_of_bin,
            whole: range(CENTROID_LOW, nyquist + bin_hertz),
            centroid: range(CENTROID_LOW, CENTROID_HIGH),
            bands: BAND_EDGES.map(|(low, high)| range(low, high)),
        }
    }
}

/// The mean power spectrum of the window: the mean square on each bin, the
/// channels combined.
fn power_spectrum(tables: &Tables, channels: &[Vec<f32>]) -> Vec<f64> {
    let bins = tables.frame / 2 + 1;
    let frame = tables.frame as f64;
    // Parseval for a Hann frame, whose squared taper sums to 3/8 of its
    // length: the two-sided |X|² of a frame sum to N·Σw²·(mean square).
    let per_frame = 1.0 / (frame * 0.375 * frame);
    let mut combined = vec![0.0f64; bins];
    for channel in channels {
        let mut sum = vec![0.0f64; bins];
        let mut frames = 0usize;
        for_each_frame(channel, tables.frame, tables.frame / 2, |_, power| {
            for (total, value) in sum.iter_mut().zip(power) {
                *total += value;
            }
            frames += 1;
        });
        if frames == 0 {
            continue;
        }
        let scale = per_frame / frames as f64;
        for (bin, (total, value)) in combined.iter_mut().zip(&sum).enumerate() {
            // The one-sided spectrum folds the negative frequencies in.
            let sides = if bin == 0 || bin == bins - 1 {
                1.0
            } else {
                2.0
            };
            *total += value * scale * sides;
        }
    }
    let scale = tables.combination.scale(tables.channels);
    combined.iter_mut().for_each(|power| *power *= scale);
    combined
}

/// Everything the report keeps of the window that starts at `start_seconds`
/// and holds `channels`, one buffer each.
pub(super) fn measure_window(
    tables: &Tables,
    start_seconds: f64,
    window_seconds: f64,
    channels: &[Vec<f32>],
) -> LongSpanWindow {
    let power = power_spectrum(tables, channels);

    let mut profile = vec![0.0f64; NOTES];
    for (bin, value) in power.iter().enumerate() {
        if let Some(note) = tables.note_of_bin[bin] {
            profile[note] += value;
        }
    }
    let (tonal_centre, tonal_centre_share, loudest_octave) = tonal_summary(&profile);
    let length = profile
        .iter()
        .map(|value| value * value)
        .sum::<f64>()
        .sqrt();
    if length > 0.0 {
        profile.iter_mut().for_each(|value| *value /= length);
    }

    let sum = |(first, end): (usize, usize), weight: &dyn Fn(usize) -> f64| -> f64 {
        (first..end).map(|bin| power[bin] * weight(bin)).sum()
    };
    let a_weighted = sum((0, power.len()), &|bin| tables.a_power[bin]);
    let whole = sum(tables.whole, &|_| 1.0);
    let moment = sum(tables.centroid, &|bin| bin as f64 * tables.bin_hertz);
    let centroid_power = sum(tables.centroid, &|_| 1.0);
    let band = |range: (usize, usize)| {
        if whole > 0.0 {
            power_decibels(sum(range, &|_| 1.0) / whole).max(BAND_FLOOR_DECIBELS)
        } else {
            BAND_FLOOR_DECIBELS
        }
    };
    let [sub, low, middle, air] = tables.bands.map(band);

    let onset_count = onsets(channels, tables.sample_rate).len();
    LongSpanWindow {
        start_seconds,
        tonal_centre,
        tonal_centre_share,
        tuning_cents: super::tuning::tuning_cents(&power, tables.bin_hertz),
        loudest_octave,
        laeq: tables.calibration.level(a_weighted),
        centroid_hertz: if centroid_power > 0.0 {
            moment / centroid_power
        } else {
            0.0
        },
        bands: BandBalance {
            sub_decibels: sub,
            low_decibels: low,
            middle_decibels: middle,
            air_decibels: air,
        },
        onsets_per_minute: onset_count as f64 * 60.0 / window_seconds,
        note_profile: profile,
    }
}

/// The strongest pitch class, its share of the folded power, and the octave
/// with most of the power, of a profile not yet scaled.
fn tonal_summary(profile: &[f64]) -> (String, f64, i32) {
    let mut classes = [0.0f64; 12];
    let mut octaves = [0.0f64; 8];
    for (index, value) in profile.iter().enumerate() {
        let midi = FIRST_NOTE + index as i32;
        classes[midi.rem_euclid(12) as usize] += value;
        octaves[(midi.div_euclid(12) - 1) as usize] += value;
    }
    let total: f64 = classes.iter().sum();
    let strongest = classes
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map_or(0, |(class, _)| class);
    let octave = octaves
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map_or(1, |(octave, _)| octave as i32);
    let share = if total > 0.0 {
        classes[strongest] / total
    } else {
        0.0
    };
    (pitch_class_name(strongest).to_owned(), share, octave)
}
