//! One file filtered to have the colour of another: a listening test. If ours,
//! filtered to the original's long-term spectrum, then sounds right, the
//! difference was colour; if it still sounds wrong, the difference is in
//! movement, texture or tones, and tweaking levels will not find it. So the
//! match is faithful in colour and does not carry the original's notes over:
//! both spectra are smoothed before their ratio is taken.
//!
//! The method, step by step:
//!
//! - **Long-term average spectrum: Welch.** Each channel is cut into Hann
//!   frames overlapping by half (Welch, IEEE Trans. Audio Electroacoustics
//!   AU-15(2), 1967, 70–73), each frame's one-sided power spectral density
//!   taken as 2·|X|² / (fs·Σw²) (Heinzel, Rüdiger and Schilling, "Spectrum and
//!   spectral density estimation by the DFT", MPI Garching 2002, §9), in power
//!   per hertz so files at different sample rates compare. The frame is the
//!   smallest power of two at least 0.68 s long (32768 samples at 44.1 and
//!   48 kHz): its bins are 1.46 Hz apart at 48 kHz, a fifteenth of an octave
//!   at 31.5 Hz, so the lowest bands are resolved finer than the smoothing
//!   below (an 8192 frame's Hann main lobe is half an octave wide there).
//!   A three-minute file still has over five hundred frames per channel. A
//!   file shorter than a frame is read as one frame of the largest power of
//!   two that fits.
//! - **Channels as the crate adds them.** The channels' spectra combine as
//!   their levels do (`signal.rs`, "how channels add up"): two ears are
//!   averaged, three or more speakers summed. Matching colour band by band
//!   then also matches the overall level as the crate reads it.
//! - **Smoothed in log frequency, so notes do not become comb filters.** Each
//!   spectrum is averaged in power under a two-sided exponential window in
//!   log frequency, w(x) = exp(−|x|/b) with x in octaves and b = 1/(12·ln 2)
//!   octave, whose half-power width is 1/6 octave (the fractional-octave
//!   smoothing of Hatziantoniou and Mourjopoulos, JAES 48(4), 2000, with this
//!   window). Two reasons for this window. Its equivalent rectangular width,
//!   2b = 0.24 octave, is about the ear's critical band where most of a piece
//!   sits (Glasberg and Moore, Hearing Research 47, 1990: the ERB is 0.23
//!   octave at 500 Hz, 0.19 at 1 kHz), so colour is resolved as finely as it
//!   is heard and no finer. And because w(x + Δ) ≥ w(x)·e^(−Δ/b), a smoothed
//!   spectrum can change by at most a factor e^(Δ/b) over Δ octaves whatever
//!   it contains: at most 3.01 dB per 1/12 octave, however strong a line. A
//!   Gaussian or rectangular window of the same width has no such bound (a
//!   strong line enters a rectangle in one step). A line is still seen as the
//!   energy it adds to its critical band, as the ear hears it, but as a broad
//!   rise, not a spike.
//! - **The gain** is √(reference / other) of the smoothed spectra, between
//!   31.5 Hz and the lower of 16 kHz and 0.9 × the lower Nyquist (above
//!   that a file's anti-alias rolloff is not its colour), on a grid of 48
//!   points per octave interpolated linearly in decibels. Outside the range
//!   the edge value is held. It is clamped to ±30 dB; where the clamp bites
//!   the per-band summary shows ±30. A silent reference gives −30 dB
//!   everywhere, a silent `other` stays silent.
//! - **Applied as one zero-phase gain** on one Fourier transform of each
//!   whole channel (`spectrum.rs`, the crate's standing decision: exact at
//!   every frequency, no phase change), the same curve on every channel so
//!   the stereo image is kept.

use crate::bands::third_octaves;
use crate::signal::{Combination, Signal};
use crate::spectrum::Spectrum;
use crate::statistics::{decibels_power, power_decibels};
use realfft::RealFftPlanner;

/// One third octave of the gain applied.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BandGain {
    pub centre_hertz: f64,
    pub gain_db: f64,
}

/// `other` filtered to have `reference`'s colour.
#[derive(Clone, Debug)]
pub struct ColourMatch {
    /// `other`'s samples, interleaved, its channel count and length.
    pub interleaved: Vec<f32>,
    /// The gain applied, summarised per IEC 61260-1 third octave from 25 Hz up to the lower
    /// Nyquist (the mean of the curve's power gain over the band), for printing.
    pub gains: Vec<BandGain>,
}

/// The shortest Welch frame (s); the frame is the next power of two.
const FRAME_SECONDS: f64 = 0.68;

/// The smoothing window's decay (octaves): half power 1/6 octave apart.
const SMOOTHING_DECAY_OCTAVES: f64 = 1.0 / (12.0 * std::f64::consts::LN_2);

/// How far either side the smoothing window is summed (octaves): its weight
/// there is e^(−25), 109 dB down.
const SMOOTHING_REACH_OCTAVES: f64 = 3.0;

/// The gain curve's range (Hz): the third octave centred on 31.5 Hz up to
/// 16 kHz, or 0.9 × the lower Nyquist if that is lower.
const LOWEST_HERTZ: f64 = 31.5;
const HIGHEST_HERTZ: f64 = 16_000.0;
const NYQUIST_FRACTION: f64 = 0.9;

/// Points per octave of the gain curve.
const CURVE_POINTS_PER_OCTAVE: f64 = 48.0;

/// The largest boost or cut (dB).
const LIMIT_DECIBELS: f64 = 30.0;

/// `other` filtered to have `reference`'s colour: both long-term spectra
/// smoothed in log frequency, the square root of their ratio applied to each
/// of `other`'s channels as one zero-phase gain.
pub fn match_colour(reference: &Signal, other: &Signal) -> ColourMatch {
    let lower_nyquist = reference.sample_rate.min(other.sample_rate) as f64 / 2.0;
    let curve = GainCurve::between(
        &LongTermSpectrum::of(reference),
        &LongTermSpectrum::of(other),
        lower_nyquist,
    );
    let filtered: Vec<Vec<f32>> = (0..other.channels)
        .map(|index| {
            Spectrum::of(&other.channel(index), other.sample_rate)
                .filtered(|frequency| decibels_power(curve.decibels_at(frequency)).sqrt())
        })
        .collect();
    let frames = other.frames();
    let interleaved = (0..frames)
        .flat_map(|frame| filtered.iter().map(move |channel| channel[frame]))
        .collect();
    ColourMatch {
        interleaved,
        gains: curve.band_gains(lower_nyquist),
    }
}

/// A file's long-term power spectral density (power per hertz), channels
/// combined, at the Welch bins above DC.
struct LongTermSpectrum {
    /// log2 of each bin's frequency (Hz).
    octaves: Vec<f64>,
    /// 1 / frequency, the width in log frequency each bin stands for, up to a
    /// constant.
    log_widths: Vec<f64>,
    /// Power per hertz.
    densities: Vec<f64>,
}

impl LongTermSpectrum {
    fn of(signal: &Signal) -> Self {
        let length = signal.frames();
        let nominal =
            ((FRAME_SECONDS * signal.sample_rate as f64).ceil() as usize).next_power_of_two();
        let frame = if length >= nominal {
            nominal
        } else if length >= 2 {
            1 << length.ilog2()
        } else {
            return Self {
                octaves: Vec::new(),
                log_widths: Vec::new(),
                densities: Vec::new(),
            };
        };
        let hop = frame / 2;
        let mut starts: Vec<usize> = (0..=(length - frame) / hop)
            .map(|index| index * hop)
            .collect();
        if starts.last().is_some_and(|last| last + frame < length) {
            starts.push(length - frame);
        }
        let window: Vec<f64> = (0..frame)
            .map(|index| 0.5 - 0.5 * (std::f64::consts::TAU * index as f64 / frame as f64).cos())
            .collect();
        let window_power: f64 = window.iter().map(|weight| weight * weight).sum();

        let mut planner = RealFftPlanner::<f64>::new();
        let forward = planner.plan_fft_forward(frame);
        let mut input = forward.make_input_vec();
        let mut bins = forward.make_output_vec();
        let mut sums = vec![0.0f64; bins.len()];
        for channel in 0..signal.channels {
            let samples = signal.channel(channel);
            for start in &starts {
                for ((slot, sample), weight) in
                    input.iter_mut().zip(&samples[*start..]).zip(&window)
                {
                    *slot = *sample as f64 * weight;
                }
                forward
                    .process(&mut input, &mut bins)
                    .expect("buffers are the planner's own");
                for (sum, bin) in sums.iter_mut().zip(&bins) {
                    *sum += bin.norm_sqr();
                }
            }
        }
        let combination = Combination::for_channels(signal.channels);
        let scale = combination.scale(signal.channels) * 2.0
            / (signal.sample_rate as f64 * window_power * starts.len() as f64);
        let spacing = signal.sample_rate as f64 / frame as f64;
        let frequencies: Vec<f64> = (1..sums.len())
            .map(|index| index as f64 * spacing)
            .collect();
        Self {
            octaves: frequencies
                .iter()
                .map(|frequency| frequency.log2())
                .collect(),
            log_widths: frequencies
                .iter()
                .map(|frequency| 1.0 / frequency)
                .collect(),
            densities: sums[1..].iter().map(|sum| sum * scale).collect(),
        }
    }

    /// The density averaged in power under the smoothing window centred on
    /// `octave` (log2 Hz).
    fn smoothed_at(&self, octave: f64) -> f64 {
        let first = self
            .octaves
            .partition_point(|bin| *bin < octave - SMOOTHING_REACH_OCTAVES);
        let end = self
            .octaves
            .partition_point(|bin| *bin <= octave + SMOOTHING_REACH_OCTAVES);
        let (weighted, total) = (first..end).fold((0.0, 0.0), |(weighted, total), index| {
            let weight = (-(self.octaves[index] - octave).abs() / SMOOTHING_DECAY_OCTAVES).exp()
                * self.log_widths[index];
            (weighted + weight * self.densities[index], total + weight)
        });
        if total > 0.0 {
            weighted / total
        } else {
            0.0
        }
    }
}

/// The gain in decibels on a grid uniform in log frequency.
struct GainCurve {
    /// log2 of the first point's frequency (Hz).
    first_octave: f64,
    /// Octaves between points.
    step_octaves: f64,
    decibels: Vec<f64>,
}

impl GainCurve {
    fn between(reference: &LongTermSpectrum, other: &LongTermSpectrum, lower_nyquist: f64) -> Self {
        let first_octave = LOWEST_HERTZ.log2();
        let last_octave = HIGHEST_HERTZ
            .min(NYQUIST_FRACTION * lower_nyquist)
            .log2()
            .max(first_octave);
        let steps = ((last_octave - first_octave) * CURVE_POINTS_PER_OCTAVE)
            .ceil()
            .max(1.0) as usize;
        let step_octaves = (last_octave - first_octave) / steps as f64;
        let decibels = (0..=steps)
            .map(|index| {
                let octave = first_octave + index as f64 * step_octaves;
                gain_decibels(reference.smoothed_at(octave), other.smoothed_at(octave))
            })
            .collect();
        Self {
            first_octave,
            step_octaves,
            decibels,
        }
    }

    /// The gain at `frequency` (Hz): interpolated in decibels between the
    /// grid's points, the edge value held outside.
    fn decibels_at(&self, frequency: f64) -> f64 {
        let last = self.decibels.len() - 1;
        if frequency <= 0.0 || self.step_octaves == 0.0 {
            return self.decibels[0];
        }
        let position = (frequency.log2() - self.first_octave) / self.step_octaves;
        if position <= 0.0 {
            return self.decibels[0];
        }
        if position >= last as f64 {
            return self.decibels[last];
        }
        let index = position.floor() as usize;
        let fraction = position - index as f64;
        self.decibels[index] + fraction * (self.decibels[index + 1] - self.decibels[index])
    }

    /// The mean power gain over each third octave below `nyquist`, the band
    /// sampled at 64 points evenly spaced in hertz (what a flat spectrum in
    /// the band receives).
    fn band_gains(&self, nyquist: f64) -> Vec<BandGain> {
        const POINTS: usize = 64;
        third_octaves(nyquist)
            .into_iter()
            .map(|band| {
                let width = (band.high - band.low) / POINTS as f64;
                let mean_power = (0..POINTS)
                    .map(|index| {
                        decibels_power(self.decibels_at(band.low + (index as f64 + 0.5) * width))
                    })
                    .sum::<f64>()
                    / POINTS as f64;
                BandGain {
                    centre_hertz: band.nominal,
                    gain_db: power_decibels(mean_power),
                }
            })
            .collect()
    }
}

/// 10·log10(reference / other) clamped to ±30 dB: +30 where only `other` is
/// silent, −30 where only the reference is, 0 where both are.
fn gain_decibels(reference: f64, other: f64) -> f64 {
    match (reference > 0.0, other > 0.0) {
        (false, false) => 0.0,
        (true, false) => LIMIT_DECIBELS,
        (false, true) => -LIMIT_DECIBELS,
        (true, true) => (10.0 * (reference / other).log10()).clamp(-LIMIT_DECIBELS, LIMIT_DECIBELS),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bands::band_powers;
    use crate::test_signals::{interleave, sine, Noise, RATE};

    fn mono(samples: &[f32], sample_rate: u32) -> Signal<'_> {
        Signal {
            interleaved: samples,
            channels: 1,
            sample_rate,
            channel_names: Vec::new(),
        }
    }

    /// Third-octave levels (dB) from 40 Hz to 12.5 kHz, with their centres.
    fn third_octave_levels(samples: &[f32], sample_rate: u32) -> Vec<(f64, f64)> {
        let spectrum = Spectrum::of(samples, sample_rate);
        let bands: Vec<_> = third_octaves(sample_rate as f64 / 2.0)
            .into_iter()
            .filter(|band| band.nominal >= 40.0 && band.nominal <= 12_500.0)
            .collect();
        bands
            .iter()
            .zip(band_powers(&spectrum, &bands))
            .map(|(band, power)| (band.nominal, power_decibels(power)))
            .collect()
    }

    /// The largest third-octave difference (dB) between two files.
    fn largest_band_difference(
        first: &[f32],
        first_rate: u32,
        second: &[f32],
        second_rate: u32,
    ) -> f64 {
        third_octave_levels(first, first_rate)
            .iter()
            .zip(third_octave_levels(second, second_rate))
            .map(|((centre, first_level), (other_centre, second_level))| {
                assert_eq!(*centre, other_centre);
                (first_level - second_level).abs()
            })
            .fold(0.0, f64::max)
    }

    /// White noise matched to pink: every third octave from 40 Hz to
    /// 12.5 kHz within 0.5 dB of the pink reference's (measured 0.36 dB at
    /// 40 Hz, the scatter of 20 s of noise in the lowest bands; 0.09 dB or
    /// less from 200 Hz up).
    #[test]
    fn white_matched_to_pink_has_pink_third_octaves_within_half_a_decibel() {
        let pink = Noise::new(1).pink(0.1, 20.0);
        let white = Noise::new(2).white(0.05, 20.0);
        let matched = match_colour(&mono(&pink, RATE), &mono(&white, RATE));
        assert_eq!(matched.interleaved.len(), white.len());
        let difference = largest_band_difference(&matched.interleaved, RATE, &pink, RATE);
        assert!(difference <= 0.5, "{difference:.3} dB");
    }

    /// A file matched to itself comes back within 1e-4 of its peak, every
    /// band's gain within 0.01 dB of 0.
    #[test]
    fn matched_to_itself_is_unchanged() {
        let left = Noise::new(3).pink(0.1, 4.0);
        let right = Noise::new(4).white(0.05, 4.0);
        let samples = interleave(&[&left, &right]);
        let signal = Signal {
            interleaved: &samples,
            channels: 2,
            sample_rate: RATE,
            channel_names: Vec::new(),
        };
        let matched = match_colour(&signal, &signal);
        let peak = samples
            .iter()
            .fold(0.0f32, |peak, sample| peak.max(sample.abs()));
        let error = matched
            .interleaved
            .iter()
            .zip(&samples)
            .map(|(out, input)| (out - input).abs())
            .fold(0.0f32, f32::max);
        assert!(error <= 1e-4 * peak, "{error} against peak {peak}");
        assert_eq!(matched.gains.len(), 30);
        for gain in &matched.gains {
            assert!(gain.gain_db.abs() <= 0.01, "{gain:?}");
        }
    }

    /// The bin of the strongest component between `low` and `high` Hz, and
    /// how far the most prominent 63-bin average there stands over its
    /// neighbourhood's mean (dB; the mean taken as the median of the bins
    /// within 1/12 octave over ln 2, as for exponentially scattered powers),
    /// skipping `exclude` Hz around `excluded_hertz`.
    fn peak_and_largest_line(
        samples: &[f32],
        low: f64,
        high: f64,
        excluded_hertz: f64,
        exclude: f64,
    ) -> (usize, f64) {
        let spectrum = Spectrum::of(samples, RATE);
        let spacing = spectrum.hertz_per_bin();
        let powers: Vec<f64> = spectrum
            .bins()
            .iter()
            .map(|bin| bin.norm_sqr() as f64)
            .collect();
        let range = spectrum.bin_range(low, high);
        let peak = range
            .clone()
            .max_by(|first, second| powers[*first].total_cmp(&powers[*second]))
            .expect("bins in range");
        let mut largest = f64::MIN;
        for index in range.step_by(31) {
            let frequency = index as f64 * spacing;
            if (frequency - excluded_hertz).abs() < exclude {
                continue;
            }
            let neighbours = spectrum.bin_range(
                frequency * 2f64.powf(-1.0 / 12.0),
                frequency * 2f64.powf(1.0 / 12.0),
            );
            // Average the periodogram over 63 bins (12 Hz), so a line stands
            // out from noise whose single bins scatter by an exponential law.
            let local: f64 = (index.saturating_sub(31)..index + 32)
                .map(|bin| powers[bin])
                .sum::<f64>()
                / 63.0;
            let mut around: Vec<f64> = neighbours.map(|bin| powers[bin]).collect();
            around.sort_by(f64::total_cmp);
            let median = around[around.len() / 2] / std::f64::consts::LN_2;
            largest = largest.max(power_decibels(local) - power_decibels(median));
        }
        (peak, largest)
    }

    /// A 1 kHz sine over white noise, matched to pink: the sine's peak stays
    /// in its bin (within one), and no new line appears anywhere from 100 Hz
    /// to 15 kHz: the most prominent 12 Hz average stands no further out of
    /// its neighbourhood in the output than in the input (measured 1.78 dB
    /// against 1.81, noise's own scatter), where the sine itself stands
    /// 30 dB out by the same measure.
    #[test]
    fn a_sine_stays_where_it_was_and_no_line_appears() {
        let mut noise = Noise::new(5).white(0.05, 4.0);
        let tone = sine(1000.0, 0.1, 4.0);
        noise
            .iter_mut()
            .zip(&tone)
            .for_each(|(sample, tone)| *sample += tone);
        let pink = Noise::new(6).pink(0.1, 4.0);
        let matched = match_colour(&mono(&pink, RATE), &mono(&noise, RATE));
        let (input_peak, input_line) = peak_and_largest_line(&noise, 100.0, 15_000.0, 1000.0, 60.0);
        let (output_peak, output_line) =
            peak_and_largest_line(&matched.interleaved, 100.0, 15_000.0, 1000.0, 60.0);
        assert!(
            input_peak.abs_diff(output_peak) <= 1,
            "{input_peak} → {output_peak}"
        );
        let spacing = Spectrum::of(&noise, RATE).hertz_per_bin();
        assert!((output_peak as f64 * spacing - 1000.0).abs() <= spacing);
        assert!(input_line <= 3.0, "input {input_line:.2} dB");
        assert!(
            output_line <= input_line + 0.5,
            "output {output_line:.2} dB against input {input_line:.2}"
        );
        let (_, the_sine) = peak_and_largest_line(&matched.interleaved, 900.0, 1100.0, 0.0, 0.0);
        assert!(the_sine > 10.0, "the sine stands {the_sine:.2} dB out");
    }

    /// A reference with a strong chord over pink noise, `other` the same
    /// pink noise without it: the curve rises over the chord (its energy is
    /// colour as the ear hears it) but changes by at most 3.5 dB between
    /// points 1/12 octave apart, so no comb is cut at the notes. The bound:
    /// the smoothing window makes each smoothed spectrum move at most
    /// 10·log10(2) = 3.01 dB per 1/12 octave whatever it holds, plus pink's
    /// own 0.25 dB slope (measured 3.11 dB). The notes stand about 30 dB over
    /// the noise in their own Welch bins (measured 31 dB), so the unsmoothed
    /// ratio would cut a comb that deep; smoothed, the curve rises 16 dB over
    /// the chord as a broad hump.
    #[test]
    fn a_chord_in_the_reference_gives_a_smooth_curve() {
        let pink = Noise::new(7).pink(0.1, 6.0);
        let mut chorded = pink.clone();
        for frequency in [261.63, 329.63, 392.0, 523.25] {
            let tone = sine(frequency, 0.1, 6.0);
            chorded
                .iter_mut()
                .zip(&tone)
                .for_each(|(sample, tone)| *sample += tone);
        }
        let reference = LongTermSpectrum::of(&mono(&chorded, RATE));
        let other = LongTermSpectrum::of(&mono(&pink, RATE));
        let note_bin = reference
            .octaves
            .partition_point(|octave| *octave < 329.63f64.log2());
        let unsmoothed = (note_bin - 1..=note_bin)
            .map(|bin| {
                power_decibels(reference.densities[bin]) - power_decibels(other.densities[bin])
            })
            .fold(f64::MIN, f64::max);
        assert!(unsmoothed > 25.0, "{unsmoothed:.1} dB");
        let curve = GainCurve::between(&reference, &other, RATE as f64 / 2.0);
        let points: Vec<f64> = (0..=(12.0 * (16_000.0f64 / 31.5).log2()) as usize)
            .map(|index| curve.decibels_at(31.5 * 2f64.powf(index as f64 / 12.0)))
            .collect();
        let largest_step = points
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).abs())
            .fold(0.0, f64::max);
        assert!(largest_step <= 3.5, "{largest_step:.2} dB");
        // The chord is seen: the curve stands well up over it.
        assert!(
            curve.decibels_at(330.0) > 6.0,
            "{}",
            curve.decibels_at(330.0)
        );
        assert!(curve.decibels_at(4000.0).abs() < 0.5);
    }

    /// A 44.1 kHz pink reference and a 48 kHz white `other`: every third
    /// octave from 40 Hz to 12.5 kHz within 0.5 dB (measured 0.34 dB).
    #[test]
    fn different_sample_rates_match_in_hertz() {
        let reference_rate = 44_100;
        let pink = Noise::new(8).pink(0.1, 20.0 * reference_rate as f64 / RATE as f64);
        assert_eq!(pink.len(), 20 * reference_rate as usize);
        let white = Noise::new(9).white(0.05, 20.0);
        let matched = match_colour(&mono(&pink, reference_rate), &mono(&white, RATE));
        let difference = largest_band_difference(&matched.interleaved, RATE, &pink, reference_rate);
        assert!(difference <= 0.5, "{difference:.3} dB");
        // The summary stops at the lower Nyquist: no 20 kHz band at 44.1 kHz.
        assert_eq!(matched.gains.len(), 29);
    }

    /// A sound only in the left channel stays only there: the right comes
    /// out exactly silent.
    #[test]
    fn a_left_only_sound_stays_left() {
        let left = Noise::new(10).white(0.05, 3.0);
        let right = vec![0.0f32; left.len()];
        let samples = interleave(&[&left, &right]);
        let other = Signal {
            interleaved: &samples,
            channels: 2,
            sample_rate: RATE,
            channel_names: Vec::new(),
        };
        let pink = Noise::new(11).pink(0.1, 3.0);
        let matched = match_colour(&mono(&pink, RATE), &other);
        assert_eq!(matched.interleaved.len(), samples.len());
        let right_peak = matched
            .interleaved
            .iter()
            .skip(1)
            .step_by(2)
            .fold(0.0f32, |peak, sample| peak.max(sample.abs()));
        let left_peak = matched
            .interleaved
            .iter()
            .step_by(2)
            .fold(0.0f32, |peak, sample| peak.max(sample.abs()));
        assert_eq!(right_peak, 0.0);
        assert!(left_peak > 0.01);
    }

    /// Silence anywhere gives no NaN: a silent `other` stays silent (gains
    /// read +30, the clamp), a silent reference cuts by 30 dB everywhere,
    /// and two silent files give silence with no gain.
    #[test]
    fn silence_gives_finite_numbers() {
        let noise = Noise::new(12).white(0.05, 2.0);
        let silence = vec![0.0f32; noise.len()];

        let silent_other = match_colour(&mono(&noise, RATE), &mono(&silence, RATE));
        assert!(silent_other.interleaved.iter().all(|sample| *sample == 0.0));
        assert!(silent_other.gains.iter().all(|gain| gain.gain_db == 30.0));

        let silent_reference = match_colour(&mono(&silence, RATE), &mono(&noise, RATE));
        for gain in &silent_reference.gains {
            assert!((gain.gain_db + 30.0).abs() < 1e-9, "{gain:?}");
        }
        for (out, input) in silent_reference.interleaved.iter().zip(&noise) {
            assert!(out.is_finite());
            assert!((out - input * 10f32.powf(-1.5)).abs() < 1e-5);
        }

        let both = match_colour(&mono(&silence, RATE), &mono(&silence, RATE));
        assert!(both.interleaved.iter().all(|sample| *sample == 0.0));
        assert!(both.gains.iter().all(|gain| gain.gain_db == 0.0));

        let empty = match_colour(&mono(&[], RATE), &mono(&[], RATE));
        assert!(empty.interleaved.is_empty());
    }
}
