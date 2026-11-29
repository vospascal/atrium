//! Tones, then transients, each as a gain on a short-time transform; the
//! reasons for every number are in the module header (`parts/mod.rs`).

use super::framing::Framing;
use super::smoothing::{frequency_quantiles, time_medians, Ends};

/// The tone pass's frame (s): the power of two nearest, 32768 samples at
/// 44.1 and 48 kHz, 65536 at 96 kHz; bins 1.46 Hz apart at 48 kHz.
const TONE_FRAME_SECONDS: f64 = 0.68;
/// The span of the time median that makes the steady spectrum (s).
const TONE_STEADY_SECONDS: f64 = 1.5;
/// How far either side of a bin the floor under it is looked for (Hz).
const TONE_FLOOR_HALF_WIDTH_HERTZ: f64 = 25.0;
/// Which quantile of the steady spectrum around a bin is its floor.
const TONE_FLOOR_QUANTILE: f64 = 0.25;
/// A bin is no tone at a steady power up to 4 times its floor (6 dB) and
/// all tone from 8 times (9 dB).
const TONE_RATIO: (f32, f32) = (4.0, 8.0);

/// The transient pass's frame (s): 1024 samples at 44.1 and 48 kHz.
const TRANSIENT_FRAME_SECONDS: f64 = 0.02;
/// The span of the time median that says what is steady in a bin (s).
const TRANSIENT_STEADY_SECONDS: f64 = 0.2;
/// How far either side of a bin the frequency median reaches (Hz).
const TRANSIENT_BROADBAND_HALF_WIDTH_HERTZ: f64 = 500.0;
/// A bin is no transient while the frame's broadband level is up to 3 times
/// its steady level (4.8 dB), and all transient from 6 times (7.8 dB).
const TRANSIENT_RATIO: (f32, f32) = (3.0, 6.0);

/// The tones of one channel: the bins that stand over the floor of the steady
/// spectrum around them.
pub(super) fn tones(signal: &[f64], sample_rate: u32) -> Vec<f64> {
    let framing = Framing::new(TONE_FRAME_SECONDS, sample_rate, signal.len());
    let bins = framing.bins();
    let power = framing.power(signal);
    let half_frames = half_span_in_frames(TONE_STEADY_SECONDS, framing.hop_seconds(sample_rate));
    let steady = time_medians(&power, bins, framing.inside(), half_frames);
    drop(power);
    let floor_half_bins = half_span_in_bins(
        2.0 * TONE_FLOOR_HALF_WIDTH_HERTZ,
        framing.hertz_per_bin(sample_rate),
    );
    let steady = &steady;
    framing.resynthesise(signal, || {
        let mut smoothed = vec![0.0f32; bins];
        let mut floor = vec![0.0f32; bins];
        move |frame: usize, gains: &mut [f32]| {
            let row = &steady[frame * bins..(frame + 1) * bins];
            for (bin, slot) in smoothed.iter_mut().enumerate() {
                let neighbours = &row[bin.saturating_sub(1)..(bin + 2).min(bins)];
                *slot = neighbours.iter().sum::<f32>() / neighbours.len() as f32;
            }
            frequency_quantiles(
                &smoothed,
                floor_half_bins,
                TONE_FLOOR_QUANTILE,
                Ends::Shrink,
                &mut floor,
            );
            for ((gain, level), under) in gains.iter_mut().zip(&smoothed).zip(&floor) {
                *gain = rising(*level, *under, TONE_RATIO);
            }
        }
    })
}

/// The transients of one channel (the tones taken out first): the bins of
/// frames whose broadband level stands over what is steady in them.
pub(super) fn transients(signal: &[f64], sample_rate: u32) -> Vec<f64> {
    let framing = Framing::new(TRANSIENT_FRAME_SECONDS, sample_rate, signal.len());
    let bins = framing.bins();
    let inside = framing.inside();
    let power = framing.power(signal);
    let half_frames =
        half_span_in_frames(TRANSIENT_STEADY_SECONDS, framing.hop_seconds(sample_rate));
    let steady = time_medians(&power, bins, inside.clone(), half_frames);
    let broadband_half_bins = half_span_in_bins(
        2.0 * TRANSIENT_BROADBAND_HALF_WIDTH_HERTZ,
        framing.hertz_per_bin(sample_rate),
    );
    let (power, steady, inside) = (&power, &steady, &inside);
    framing.resynthesise(signal, || {
        let mut broadband = vec![0.0f32; bins];
        move |frame: usize, gains: &mut [f32]| {
            let decided = frame.clamp(inside.start, inside.end - 1);
            let row = decided * bins..(decided + 1) * bins;
            frequency_quantiles(
                &power[row.clone()],
                broadband_half_bins,
                0.5,
                Ends::Mirror,
                &mut broadband,
            );
            for ((gain, level), steady_level) in gains.iter_mut().zip(&broadband).zip(&steady[row])
            {
                *gain = rising(*level, *steady_level, TRANSIENT_RATIO);
            }
        }
    })
}

/// The gain for a bin at `level` over `reference`: 0 up to the ratio
/// `edges.0`, 1 from `edges.1`, a raised cosine in log ratio between, so the
/// gain has no step for a level hovering near the threshold to warble across.
fn rising(level: f32, reference: f32, edges: (f32, f32)) -> f32 {
    if level <= 0.0 {
        return 0.0;
    }
    if reference <= 0.0 {
        return 1.0;
    }
    let ratio = level / reference;
    if ratio <= edges.0 {
        0.0
    } else if ratio >= edges.1 {
        1.0
    } else {
        let position = (ratio / edges.0).ln() / (edges.1 / edges.0).ln();
        0.5 - 0.5 * (std::f32::consts::PI * position).cos()
    }
}

/// Frames either side of the centre for a median spanning `seconds`.
fn half_span_in_frames(seconds: f64, hop_seconds: f64) -> usize {
    ((seconds / 2.0 / hop_seconds).round() as usize).max(1)
}

/// Bins either side of the centre for a window spanning `hertz`.
fn half_span_in_bins(hertz: f64, hertz_per_bin: f64) -> usize {
    ((hertz / 2.0 / hertz_per_bin).round() as usize).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The gain is 0 at and under the lower ratio, 1 at and over the upper,
    /// and one half at their geometric mean.
    #[test]
    fn the_gain_rises_in_log_ratio() {
        assert_eq!(rising(4.0, 1.0, TONE_RATIO), 0.0);
        assert_eq!(rising(8.0, 1.0, TONE_RATIO), 1.0);
        assert!((rising(32f32.sqrt(), 1.0, TONE_RATIO) - 0.5).abs() < 1e-6);
        assert_eq!(rising(0.0, 0.0, TONE_RATIO), 0.0);
        assert_eq!(rising(1.0, 0.0, TONE_RATIO), 1.0);
    }
}
