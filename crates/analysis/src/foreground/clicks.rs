//! Crackle: the clicks of a record player over its hiss. Found per channel
//! (ears are independent in a crackle, so the mean would hide what is the
//! point), on the signal above 3 kHz, where music sits 45 dB and more under
//! the whole.
//!
//! The definition, from the throwaway sketch that measured "everything you
//! know will fade" (docs/living-recipes-plan.md, "A fourth reference").
//!
//! - The detection signal is the channel through a zero-phase fourth-order
//!   Butterworth high-pass at 3 kHz (−3 dB there, −24 dB an octave below).
//! - Its envelope is the RMS over 0.5 ms, one value every 0.25 ms. Each
//!   value is compared with the median of the 200 values (50 ms) around it
//!   (fewer at the file's ends). That median stands for the hiss: clicks are
//!   too few to move it.
//! - A click is a local maximum of the envelope at least 6 dB over its
//!   median. Clicks within 2 ms of a larger one are dropped (non-maximum
//!   suppression, so a chain of small ones does not drag a larger away). Its
//!   height is `20·log10(envelope / median)`, the median not under 10⁻⁶ (−120
//!   dBFS) so the rounding noise of a clean render is not a hiss to rise over.
//! - Rates: clicks a second at least 6, 10, 15, 20 and 25 dB high, per channel,
//!   then the mean of the channels' rates.
//! - Gap variation: the standard deviation over the mean of the gaps between
//!   consecutive clicks of 10 dB or more, the channels' gaps pooled (a gap
//!   never spans two channels). 1 for a Poisson process, 0 for a rhythm.
//! - Steadiness: clicks of 10 dB or more in each whole window of 10 s from
//!   the file's start (the mean over the channels), the least and the most.
//! - Colour: for clicks of 15 dB or more, the Hann-windowed spectrum of 5 ms
//!   of the channel as it is, centred on the click; the power of the octaves
//!   2-4, 4-8 and 8-16 kHz over that of 1-2 kHz, in dB. The power is *summed
//!   over the clicks* before the ratio, as a Welch average is: the spectrum
//!   of the average click, not the average of each click's own shape, whose
//!   bins (one 5 ms window each) scatter by chance. The cost is that the
//!   loudest clicks count most, which is also how they are heard.
//! - Ears (two channels only): over the strong clicks of both channels (two
//!   within 2 ms are one), Pearson's correlation of the two channels' high-passed
//!   samples in ±2.5 ms around the click, and the level difference of the
//!   same windows; the median of each over the clicks, the correlation signed
//!   (an inverted copy reads −1).
//! - Hiss: the RMS of the high-passed channel outside ±2 ms of every click
//!   of 6 dB or more, under the RMS of the whole channel unfiltered, in dB
//!   (the mean over the channels). The RMS and not the median envelope: the
//!   median of a 24-sample RMS of noise reads 0.12 dB under its power.
//!
//! Known gaps. The faintest ticks, under 6 dB, are the hiss itself here; a
//! recording whose crackle is all under 6 dB reads no clicks. Two clicks within
//! 2 ms read as one. A click in the middle of a loud passage above 3 kHz (a
//! cymbal) rises less over its median and is lost: the measure is for pieces
//! where the high end is the crackle and the hiss.

use realfft::RealFftPlanner;

use crate::report::{ClickBand, ClickColour, ClickEars, ClickRate, ClickSteadiness, Clicks};
use crate::spectrum::Spectrum;
use crate::statistics::{
    correlation, mean, mean_square, power_decibels, quantile, standard_deviation, SILENCE_POWER,
};

/// The detection signal's corner (Hz) and the Butterworth order.
const HIGH_PASS_HERTZ: f64 = 3000.0;
const HIGH_PASS_ORDER: i32 = 4;
/// The envelope: a value every hop, over two hops (0.5 ms).
const ENVELOPE_HOP_SECONDS: f64 = 0.00025;
/// The median that is the hiss, over this many seconds (centred).
const MEDIAN_SECONDS: f64 = 0.05;
/// Clicks closer than this (s) are one.
const MERGE_SECONDS: f64 = 0.002;
/// The envelope never stands over a median lower than this (amplitude).
const MEDIAN_FLOOR: f32 = 1e-6;
/// The heights the rates are counted at (dB); the first is also the least
/// that is a click at all.
const RISES: [f64; 5] = [6.0, 10.0, 15.0, 20.0, 25.0];
/// The clicks the gaps and steadiness are about.
const GAP_RISE: f64 = 10.0;
/// The strong clicks the colour and the ears are about.
const STRONG_RISE: f64 = 15.0;
/// A steadiness window (s).
const WINDOW_SECONDS: f64 = 10.0;
/// The window the colour is read from (s), centred on the click.
const COLOUR_SECONDS: f64 = 0.005;
/// The window of the ears (s each side of the click).
const EARS_HALF_SECONDS: f64 = 0.0025;
/// Fewest gaps for a variation, strong clicks for a colour or ears.
const FEWEST_GAPS: usize = 10;
const FEWEST_STRONG_CLICKS: usize = 5;
/// A file under this (s) has no 50 ms median worth the name: no clicks.
const SHORTEST_FILE_SECONDS: f64 = 1.0;
/// The octaves of the colour (Hz): the first is what the rest are against.
const COLOUR_OCTAVES: [(f64, f64); 4] = [
    (1000.0, 2000.0),
    (2000.0, 4000.0),
    (4000.0, 8000.0),
    (8000.0, 16000.0),
];

/// One click: where its envelope peaks (sample) and how far over its median.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Click {
    position: usize,
    height_decibels: f64,
}

/// The crackle of `channels` (each the same length): the ears or L and R
/// where `pair` names them, otherwise the first channel.
pub(crate) fn clicks(
    channels: &[Vec<f32>],
    sample_rate: u32,
    pair: Option<(usize, usize)>,
) -> Clicks {
    let measured: Vec<&[f32]> = match pair {
        Some((first, second)) => vec![&channels[first], &channels[second]],
        None => channels.iter().take(1).map(Vec::as_slice).collect(),
    };
    let frames = measured.first().map_or(0, |samples| samples.len());
    let seconds = frames as f64 / sample_rate as f64;
    if seconds < SHORTEST_FILE_SECONDS {
        return Clicks {
            channels: measured.len(),
            rates: Vec::new(),
            gap_variation: None,
            steadiness: None,
            colour: None,
            ears: None,
            hiss_decibels_under: None,
        };
    }

    let found: Vec<Channel> = std::thread::scope(|scope| {
        let handles: Vec<_> = measured
            .iter()
            .map(|samples| scope.spawn(|| Channel::of(samples, sample_rate)))
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().expect("a channel's clicks"))
            .collect()
    });

    let rates = RISES
        .iter()
        .map(|&rise| ClickRate {
            rise_decibels: rise,
            per_second: mean(
                &found
                    .iter()
                    .map(|channel| channel.at_least(rise).count() as f64 / seconds)
                    .collect::<Vec<_>>(),
            ),
        })
        .collect();

    let strong: Vec<Vec<Click>> = found
        .iter()
        .map(|channel| channel.at_least(STRONG_RISE).copied().collect())
        .collect();
    let ears = match found.as_slice() {
        [left, right] => ears(&left.highpassed, &right.highpassed, &strong, sample_rate),
        _ => None,
    };
    let colour_inputs: Vec<(&[f32], &[Click])> = measured
        .iter()
        .copied()
        .zip(strong.iter().map(Vec::as_slice))
        .collect();

    let hiss: Vec<f64> = found
        .iter()
        .filter_map(|channel| channel.hiss_under)
        .collect();
    Clicks {
        channels: measured.len(),
        rates,
        gap_variation: gap_variation(&found, sample_rate),
        steadiness: steadiness(&found, sample_rate, frames),
        colour: colour(&colour_inputs, sample_rate),
        ears,
        hiss_decibels_under: (!hiss.is_empty()).then(|| mean(&hiss)),
    }
}

/// One channel's detection signal, clicks and hiss.
struct Channel {
    highpassed: Vec<f32>,
    /// All clicks of 6 dB or more, in order of position.
    clicks: Vec<Click>,
    /// The hiss under the whole (dB); None for a silent channel.
    hiss_under: Option<f64>,
}

impl Channel {
    fn of(samples: &[f32], sample_rate: u32) -> Self {
        let highpassed = Spectrum::of(samples, sample_rate).filtered(high_pass_gain);
        let clicks = detect(&highpassed, sample_rate);
        let whole = mean_square(samples);
        let hiss_under = (whole > SILENCE_POWER).then(|| {
            power_decibels(whole) - power_decibels(hiss_power(&highpassed, &clicks, sample_rate))
        });
        Self {
            highpassed,
            clicks,
            hiss_under,
        }
    }

    fn at_least(&self, rise: f64) -> impl Iterator<Item = &Click> {
        self.clicks
            .iter()
            .filter(move |click| click.height_decibels >= rise)
    }
}

/// The Butterworth high-pass's amplitude gain at `frequency`.
fn high_pass_gain(frequency: f64) -> f64 {
    if frequency <= 0.0 {
        return 0.0;
    }
    1.0 / (1.0 + (HIGH_PASS_HERTZ / frequency).powi(2 * HIGH_PASS_ORDER)).sqrt()
}

/// Samples in `seconds`, at least 1.
fn samples_in(seconds: f64, sample_rate: u32) -> usize {
    ((seconds * sample_rate as f64).round() as usize).max(1)
}

/// The clicks of a high-passed signal: see the header.
fn detect(highpassed: &[f32], sample_rate: u32) -> Vec<Click> {
    let hop = samples_in(ENVELOPE_HOP_SECONDS, sample_rate);
    let window = 2 * hop;
    if highpassed.len() < window + hop {
        return Vec::new();
    }
    let count = (highpassed.len() - window) / hop + 1;
    let envelope: Vec<f32> = (0..count)
        .map(|index| {
            let start = index * hop;
            let power: f64 = highpassed[start..start + window]
                .iter()
                .map(|sample| (*sample as f64).powi(2))
                .sum();
            (power / window as f64).sqrt() as f32
        })
        .collect();
    let medians = running_median(&envelope, samples_in(MEDIAN_SECONDS, sample_rate) / hop);

    let mut candidates = Vec::new();
    for index in 1..count.saturating_sub(1) {
        let value = envelope[index];
        if value > envelope[index - 1] && value >= envelope[index + 1] {
            let height = 20.0 * (value / medians[index].max(MEDIAN_FLOOR)).log10() as f64;
            if height >= RISES[0] {
                candidates.push(Click {
                    // The envelope value's window is centred here.
                    position: index * hop + hop,
                    height_decibels: height,
                });
            }
        }
    }
    merge(candidates, samples_in(MERGE_SECONDS, sample_rate))
}

/// The median of the `span` values centred on each (fewer at the ends).
/// The window is kept sorted, a value in and a value out per step, which at
/// 200 values costs a move of a few hundred bytes.
fn running_median(values: &[f32], span: usize) -> Vec<f32> {
    let half = (span / 2).max(1);
    let mut sorted: Vec<f32> = Vec::with_capacity(2 * half + 1);
    let (mut added, mut removed) = (0usize, 0usize);
    let mut medians = Vec::with_capacity(values.len());
    for index in 0..values.len() {
        let end = (index + half).min(values.len());
        let start = index.saturating_sub(half);
        while added < end {
            let at = sorted.partition_point(|other| other.total_cmp(&values[added]).is_lt());
            sorted.insert(at, values[added]);
            added += 1;
        }
        while removed < start {
            let at = sorted.partition_point(|other| other.total_cmp(&values[removed]).is_lt());
            sorted.remove(at);
            removed += 1;
        }
        medians.push(0.5 * (sorted[(sorted.len() - 1) / 2] + sorted[sorted.len() / 2]));
    }
    medians
}

/// Clicks (in order of position) with every click within `distance` samples
/// of a larger one dropped, the larger first: ties go to the earlier.
fn merge(candidates: Vec<Click>, distance: usize) -> Vec<Click> {
    let mut by_height: Vec<usize> = (0..candidates.len()).collect();
    by_height.sort_by(|&one, &other| {
        candidates[other]
            .height_decibels
            .total_cmp(&candidates[one].height_decibels)
            .then(one.cmp(&other))
    });
    let mut dropped = vec![false; candidates.len()];
    let mut kept = Vec::new();
    for index in by_height {
        if dropped[index] {
            continue;
        }
        kept.push(index);
        let position = candidates[index].position;
        for neighbour in (0..index).rev() {
            if position - candidates[neighbour].position > distance {
                break;
            }
            dropped[neighbour] = true;
        }
        for neighbour in index + 1..candidates.len() {
            if candidates[neighbour].position - position > distance {
                break;
            }
            dropped[neighbour] = true;
        }
    }
    kept.sort_unstable();
    kept.into_iter().map(|index| candidates[index]).collect()
}

/// The mean square of the high-passed signal outside `MERGE_SECONDS` of
/// every click.
fn hiss_power(highpassed: &[f32], clicks: &[Click], sample_rate: u32) -> f64 {
    let margin = samples_in(MERGE_SECONDS, sample_rate);
    let (mut sum, mut kept) = (0.0f64, 0usize);
    let mut from = 0usize;
    let mut add = |start: usize, end: usize| {
        if end > start {
            sum += highpassed[start..end]
                .iter()
                .map(|sample| (*sample as f64).powi(2))
                .sum::<f64>();
            kept += end - start;
        }
    };
    for click in clicks {
        add(from, click.position.saturating_sub(margin));
        from = (click.position + margin).min(highpassed.len()).max(from);
    }
    add(from, highpassed.len());
    if kept == 0 {
        0.0
    } else {
        sum / kept as f64
    }
}

/// The variation of the gaps (s) between consecutive clicks of `GAP_RISE`.
fn gap_variation(channels: &[Channel], sample_rate: u32) -> Option<f64> {
    let gaps: Vec<f64> = channels
        .iter()
        .flat_map(|channel| {
            let positions: Vec<usize> = channel
                .at_least(GAP_RISE)
                .map(|click| click.position)
                .collect();
            positions
                .windows(2)
                .map(|pair| (pair[1] - pair[0]) as f64 / sample_rate as f64)
                .collect::<Vec<_>>()
        })
        .collect();
    if gaps.len() < FEWEST_GAPS {
        return None;
    }
    let average = mean(&gaps);
    (average > 0.0).then(|| standard_deviation(&gaps) / average)
}

/// Clicks of `GAP_RISE` in each whole window of 10 s, the mean over the
/// channels, the least and the most.
fn steadiness(channels: &[Channel], sample_rate: u32, frames: usize) -> Option<ClickSteadiness> {
    let window = samples_in(WINDOW_SECONDS, sample_rate);
    let windows = frames / window;
    if windows == 0 {
        return None;
    }
    let mut counts = vec![0.0f64; windows];
    for channel in channels {
        for click in channel.at_least(GAP_RISE) {
            if let Some(count) = counts.get_mut(click.position / window) {
                *count += 1.0 / channels.len() as f64;
            }
        }
    }
    Some(ClickSteadiness {
        windows,
        min_per_ten_seconds: counts.iter().copied().fold(f64::INFINITY, f64::min),
        max_per_ten_seconds: counts.iter().copied().fold(f64::NEG_INFINITY, f64::max),
    })
}

/// The octaves' power over that of 1-2 kHz, in the 5 ms around the strong
/// clicks of each channel's own samples.
fn colour(inputs: &[(&[f32], &[Click])], sample_rate: u32) -> Option<ClickColour> {
    let length = samples_in(COLOUR_SECONDS, sample_rate);
    let half = length / 2;
    let taper: Vec<f64> = (0..length)
        .map(|index| 0.5 - 0.5 * (std::f64::consts::TAU * index as f64 / length as f64).cos())
        .collect();
    let mut planner = RealFftPlanner::<f64>::new();
    let forward = planner.plan_fft_forward(length);
    let mut input = forward.make_input_vec();
    let mut output = forward.make_output_vec();
    let nyquist = sample_rate as f64 / 2.0;
    let octaves: Vec<(f64, f64)> = COLOUR_OCTAVES
        .iter()
        .copied()
        .filter(|&(_, high)| high <= nyquist)
        .collect();
    if octaves.len() < 2 {
        return None;
    }
    let mut power = vec![0.0f64; octaves.len()];
    let mut used = 0usize;
    for (samples, clicks) in inputs {
        for click in *clicks {
            let Some(start) = click.position.checked_sub(half) else {
                continue;
            };
            if start + length > samples.len() {
                continue;
            }
            for ((slot, sample), weight) in input.iter_mut().zip(&samples[start..]).zip(&taper) {
                *slot = *sample as f64 * weight;
            }
            forward
                .process(&mut input, &mut output)
                .expect("buffers are the planner's own");
            for (bin, value) in output.iter().enumerate() {
                let frequency = bin as f64 * sample_rate as f64 / length as f64;
                if let Some(octave) = octaves
                    .iter()
                    .position(|&(low, high)| frequency >= low && frequency < high)
                {
                    power[octave] += value.norm_sqr();
                }
            }
            used += 1;
        }
    }
    if used < FEWEST_STRONG_CLICKS || power[0] <= 0.0 {
        return None;
    }
    let bands = octaves
        .iter()
        .zip(&power)
        .skip(1)
        .map(|(&(low, high), &octave_power)| ClickBand {
            low_hertz: low,
            high_hertz: high,
            relative_decibels: power_decibels(octave_power) - power_decibels(power[0]),
        })
        .collect();
    Some(ClickColour {
        clicks: used,
        bands,
    })
}

/// The ears' agreement around the strong clicks of either channel.
fn ears(left: &[f32], right: &[f32], strong: &[Vec<Click>], sample_rate: u32) -> Option<ClickEars> {
    let union: Vec<Click> = {
        let mut all: Vec<Click> = strong.iter().flatten().copied().collect();
        all.sort_by_key(|click| click.position);
        merge(all, samples_in(MERGE_SECONDS, sample_rate))
    };
    let half = samples_in(EARS_HALF_SECONDS, sample_rate);
    let (mut correlations, mut differences) = (Vec::new(), Vec::new());
    for click in &union {
        let Some(start) = click.position.checked_sub(half) else {
            continue;
        };
        let end = click.position + half;
        if end > left.len() || end > right.len() {
            continue;
        }
        let (one, other) = (&left[start..end], &right[start..end]);
        let as_numbers = |window: &[f32]| window.iter().map(|s| *s as f64).collect::<Vec<_>>();
        let Some(together) = correlation(&as_numbers(one), &as_numbers(other)) else {
            continue;
        };
        correlations.push(together);
        differences
            .push((power_decibels(mean_square(one)) - power_decibels(mean_square(other))).abs());
    }
    if correlations.len() < FEWEST_STRONG_CLICKS {
        return None;
    }
    Some(ClickEars {
        clicks: correlations.len(),
        correlation_median: quantile(&correlations, 0.5)?,
        level_difference_median_decibels: quantile(&differences, 0.5)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_signals::{Noise, RATE};

    /// The hiss's RMS in the tests.
    const HISS: f64 = 0.01;
    /// The share of white noise's power above the high-pass: the integral of
    /// the fourth-order Butterworth's power gain over 0-24 kHz, 3 kHz ·
    /// (π/8)/sin(π/8) = 3.08 kHz cut from 24 kHz, 0.872 left, and a little
    /// more for the filter's own skirt under 3 kHz that the integral to
    /// infinity counts (0.878 measured).
    const PASSED_SHARE: f64 = 0.878;
    /// The median of a mean square over 24 samples of noise, over its mean:
    /// (1 − 2/(9·24))³ for a chi-squared variable of 24 degrees of freedom.
    const MEDIAN_SHARE: f64 = 0.972;
    /// The share of the burst's energy the high-pass keeps: its 8 kHz sine's
    /// spread, 4-12 kHz, stands at gains 0.95 to 1.
    const BURST_PASSED: f64 = 0.97;

    /// A burst of twelve samples (0.25 ms): an 8 kHz sine under a Hann
    /// window. Whole inside one 0.5 ms envelope window wherever it falls, and
    /// its energy known by hand: A² · Σ hann² · ½ = A² · 4.5 · ½ = 2.25 A².
    fn burst(amplitude: f64) -> [f32; 12] {
        let mut shape = [0.0f32; 12];
        for (index, sample) in shape.iter_mut().enumerate() {
            let hann = 0.5 - 0.5 * (std::f64::consts::TAU * (index as f64 + 0.5) / 12.0).cos();
            let sine = (std::f64::consts::TAU * 8000.0 * index as f64 / RATE as f64).sin();
            *sample = (amplitude * hann * sine) as f32;
        }
        shape
    }

    fn add_burst(signal: &mut [f32], position: usize, amplitude: f64) {
        for (sample, add) in signal[position..].iter_mut().zip(burst(amplitude)) {
            *sample += add;
        }
    }

    /// The amplitude of a burst that stands `height` dB over the median of
    /// the envelope of hiss of RMS `hiss`: its mean square over the 24-sample
    /// window plus the hiss's, over the hiss's median.
    fn amplitude_for(height_decibels: f64, hiss: f64) -> f64 {
        let hiss_power = PASSED_SHARE * hiss * hiss;
        let window_power = 10f64.powf(height_decibels / 10.0) * MEDIAN_SHARE * hiss_power;
        let energy = BURST_PASSED * 2.25;
        ((window_power - hiss_power) * 24.0 / energy).sqrt()
    }

    /// Poisson arrival times at `rate` a second over `seconds`, as samples,
    /// leaving 0.1 s clear at each end (so no click is cut off by the file).
    fn poisson(noise: &mut Noise, rate: f64, seconds: f64) -> Vec<usize> {
        let mut positions = Vec::new();
        let mut time = 0.1;
        loop {
            time += -noise.uniform().ln() / rate;
            if time > seconds - 0.1 {
                return positions;
            }
            positions.push((time * RATE as f64) as usize);
        }
    }

    /// Hiss with a Poisson train of bursts for each `(rate, height)` class.
    fn crackle(seed: u64, seconds: f64, classes: &[(f64, f64)]) -> Vec<f32> {
        let mut noise = Noise::new(seed);
        let mut signal = noise.white(HISS, seconds);
        for &(rate, height) in classes {
            for position in poisson(&mut noise, rate, seconds) {
                add_burst(&mut signal, position, amplitude_for(height, HISS));
            }
        }
        signal
    }

    fn measure(channels: &[Vec<f32>]) -> Clicks {
        let pair = (channels.len() == 2).then_some((0, 1));
        clicks(channels, RATE, pair)
    }

    fn rate_at(found: &Clicks, rise: f64) -> f64 {
        found
            .rates
            .iter()
            .find(|rate| rate.rise_decibels == rise)
            .expect("a rate for each rise")
            .per_second
    }

    /// By hand: 1/√2 at the corner, (1 + 2⁸)^−½ = 0.0624 an octave under it
    /// (−24.1 dB), nothing at DC, 1 well above.
    #[test]
    fn the_high_pass_is_fourth_order_at_three_kilohertz() {
        assert!((high_pass_gain(3000.0) - 0.5f64.sqrt()).abs() < 1e-12);
        assert!((high_pass_gain(1500.0) - 257f64.recip().sqrt()).abs() < 1e-12);
        assert_eq!(high_pass_gain(0.0), 0.0);
        assert!((high_pass_gain(12_000.0) - 1.0).abs() < 1e-3);
    }

    /// The window is the value and the `span` before it and after it, the
    /// 3 before and 2 after for a span of 4, and fewer at the ends:
    /// [1 5 2 8 3 9 4] gives {1 5} → 3, {1 5 2} → 2, {1 5 2 8} → 3.5,
    /// {5 2 8 3} → 4, {2 8 3 9} → 5.5, {8 3 9 4} → 6, {3 9 4} → 4.
    #[test]
    fn the_running_median_is_the_median_of_the_window() {
        let medians = running_median(&[1.0, 5.0, 2.0, 8.0, 3.0, 9.0, 4.0], 4);
        assert_eq!(medians, vec![3.0, 2.0, 3.5, 4.0, 5.5, 6.0, 4.0]);
    }

    /// 50 and 300 stay: 0 and 100 are 50 samples from the 12 dB click, and
    /// 8 and 7 dB are smaller. A chain does not drag: 90 is dropped by 0,
    /// and 180, 180 from 0, stays.
    #[test]
    fn clicks_within_two_milliseconds_merge_keeping_the_largest() {
        let click = |position, height_decibels| Click {
            position,
            height_decibels,
        };
        let kept = merge(
            vec![
                click(0, 8.0),
                click(50, 12.0),
                click(100, 7.0),
                click(300, 9.0),
            ],
            96,
        );
        assert_eq!(
            kept.iter().map(|click| click.position).collect::<Vec<_>>(),
            vec![50, 300]
        );
        let kept = merge(vec![click(0, 10.0), click(90, 9.0), click(180, 8.0)], 96);
        assert_eq!(
            kept.iter().map(|click| click.position).collect::<Vec<_>>(),
            vec![0, 180]
        );
    }

    /// A burst built to stand 12 dB over the hiss's median reads 12 dB, every
    /// one within 2 dB (the hiss in its window scatters it) and the mean
    /// within 0.7.
    #[test]
    fn a_click_reads_the_height_it_was_built_to_have() {
        let mut noise = Noise::new(5);
        let mut signal = noise.white(HISS, 40.0);
        let positions: Vec<usize> = (1..=100).map(|n| n * 19_000 + 7 * (n % 13)).collect();
        for &position in &positions {
            add_burst(&mut signal, position, amplitude_for(12.0, HISS));
        }
        let highpassed = Spectrum::of(&signal, RATE).filtered(high_pass_gain);
        let found = detect(&highpassed, RATE);
        assert_eq!(found.len(), 100);
        for (click, position) in found.iter().zip(&positions) {
            assert!(click.position.abs_diff(*position + 6) <= 12, "{click:?}");
            assert!((click.height_decibels - 12.0).abs() < 2.0, "{click:?}");
        }
        let heights: Vec<f64> = found.iter().map(|click| click.height_decibels).collect();
        assert!((mean(&heights) - 12.0).abs() < 0.7, "{}", mean(&heights));
    }

    /// Four independent Poisson trains over the hiss, 6, 4, 3 and 1.5 a
    /// second at 8, 12.5, 17.5 and 22.5 dB, so the rates at 6, 10, 15, 20 and
    /// 25 dB are 14.5, 8.5, 4.5, 1.5 and 0 a second, each less what the
    /// merging of clicks within 2 ms takes (up to 5 %), within 3 standard
    /// deviations of the count over 120 s (2 %, 3 %, 4 %, 7 %). The gaps
    /// between the clicks of 10 dB or more are exponential: variation 1.
    #[test]
    fn a_poisson_train_reads_its_rates_and_a_variation_of_one() {
        let signal = crackle(
            11,
            120.0,
            &[(6.0, 8.0), (4.0, 12.5), (3.0, 17.5), (1.5, 22.5)],
        );
        let found = measure(&[signal]);
        for (rise, expected, tolerance) in [
            (6.0, 14.5, 0.12),
            (10.0, 8.5, 0.10),
            (15.0, 4.5, 0.14),
            (20.0, 1.5, 0.25),
        ] {
            let rate = rate_at(&found, rise);
            assert!(
                (rate / expected - 1.0).abs() < tolerance && rate <= expected * 1.02,
                "{rise} dB: {rate} a second, expected {expected}"
            );
        }
        assert!(rate_at(&found, 25.0) < 0.05, "{:?}", found.rates);
        let variation = found.gap_variation.expect("hundreds of gaps");
        assert!((variation - 1.0).abs() < 0.15, "{variation}");
        let steadiness = found.steadiness.expect("12 whole windows");
        assert_eq!(steadiness.windows, 12);
        // 85 expected a window, Poisson: 3 standard deviations are 28.
        assert!(steadiness.min_per_ten_seconds > 55.0, "{steadiness:?}");
        assert!(steadiness.max_per_ten_seconds < 115.0, "{steadiness:?}");
        assert_eq!(found.channels, 1);
        assert!(found.ears.is_none());
    }

    /// Bursts of 20 dB every half second for a minute: a rhythm (gaps equal
    /// to the 0.25 ms of the envelope's step), twenty in each of six windows.
    #[test]
    fn an_even_train_has_no_variation_and_a_steady_count() {
        let mut noise = Noise::new(12);
        let mut signal = noise.white(HISS, 60.0);
        for index in 1..120 {
            add_burst(
                &mut signal,
                index * RATE as usize / 2 + 1000,
                amplitude_for(20.0, HISS),
            );
        }
        let found = measure(&[signal]);
        let variation = found.gap_variation.expect("119 gaps");
        assert!(variation < 0.01, "{variation}");
        assert!(
            (rate_at(&found, 10.0) - 2.0).abs() < 0.05,
            "{:?}",
            found.rates
        );
        let steadiness = found.steadiness.expect("six windows");
        assert_eq!(steadiness.windows, 6);
        assert!(steadiness.min_per_ten_seconds >= 19.0, "{steadiness:?}");
        assert!(steadiness.max_per_ten_seconds <= 20.0, "{steadiness:?}");
    }

    /// Clicks only in the first half of a minute: the last whole windows
    /// have none and the first, 20 a second's worth.
    #[test]
    fn a_crackle_that_stops_is_not_steady() {
        let mut noise = Noise::new(13);
        let mut signal = noise.white(HISS, 60.0);
        for index in 1..60 {
            add_burst(
                &mut signal,
                index * RATE as usize / 2 + 1000,
                amplitude_for(20.0, HISS),
            );
        }
        let steadiness = measure(&[signal]).steadiness.expect("six windows");
        assert_eq!(steadiness.min_per_ten_seconds, 0.0, "{steadiness:?}");
        assert!(steadiness.max_per_ten_seconds >= 19.0, "{steadiness:?}");
    }

    /// The same clicks in both ears, over each ear's own hiss, 30 dB over it:
    /// the burst's energy is 20 000 hiss samples' against 210 for the hiss in
    /// 240 samples, so the correlation is 0.99 and the levels equal. An
    /// inverted copy reads −0.99. Clicks of each ear alone: the other ear has
    /// only hiss, whose correlation with a click's few large samples is zero
    /// by chance (±0.5 for one click, ±0.05 for the median of 100), and the
    /// level differs by 10·log10(1 + 20 000/210) = 19.8 dB.
    #[test]
    fn the_ears_correlate_for_the_same_clicks_and_not_for_their_own() {
        let seconds = 60.0;
        let mut noise = Noise::new(14);
        let positions = poisson(&mut noise, 3.0, seconds);
        let amplitude = amplitude_for(30.0, HISS);
        let build = |seed: u64, own: &[usize], sign: f64| {
            let mut signal = Noise::new(seed).white(HISS, seconds);
            for &position in own {
                add_burst(&mut signal, position, sign * amplitude);
            }
            signal
        };
        let same = measure(&[build(15, &positions, 1.0), build(16, &positions, 1.0)]);
        let ears = same.ears.expect("180 strong clicks");
        assert!(ears.clicks >= 150, "{ears:?}");
        assert!(ears.correlation_median > 0.97, "{ears:?}");
        assert!(ears.level_difference_median_decibels < 0.5, "{ears:?}");

        let inverted = measure(&[build(15, &positions, 1.0), build(16, &positions, -1.0)]);
        assert!(inverted.ears.unwrap().correlation_median < -0.97);

        let others = poisson(&mut noise, 3.0, seconds);
        let apart = measure(&[build(15, &positions, 1.0), build(16, &others, 1.0)]);
        let ears = apart.ears.expect("360 strong clicks");
        assert!(ears.clicks >= 300, "{ears:?}");
        assert!(ears.correlation_median.abs() < 0.15, "{ears:?}");
        assert!(
            (ears.level_difference_median_decibels - 19.8).abs() < 1.5,
            "{ears:?}"
        );
        // Each ear's rate is 3 a second; the mean over the two is the same.
        assert!(
            (rate_at(&apart, 25.0) - 3.0).abs() < 0.6,
            "{:?}",
            apart.rates
        );
    }

    /// A single sample is flat in frequency, and its Hann-windowed spectrum
    /// is its weight at every bin. In 5 ms at 48 kHz the bins are 200 Hz
    /// apart: 5 in 1-2 kHz, then 10, 20, 40, so the octaves read 2, 4 and 8
    /// times its power, +3.01, +6.02 and +9.03 dB.
    #[test]
    fn a_flat_click_has_a_flat_colour() {
        let mut signal = Noise::new(17).white(1e-4, 20.0);
        for index in 1..40 {
            signal[index * 23_000 + 5 * index] += 0.5;
        }
        let found = measure(&[signal]);
        let colour = found.colour.expect("39 strong clicks");
        assert_eq!(colour.clicks, 39);
        let levels: Vec<f64> = colour.bands.iter().map(|b| b.relative_decibels).collect();
        for (level, expected) in levels.iter().zip([3.0103, 6.0206, 9.0309]) {
            assert!((level - expected).abs() < 0.05, "{levels:?}");
        }
        let edges: Vec<f64> = colour.bands.iter().map(|band| band.low_hertz).collect();
        assert_eq!(edges, vec![2000.0, 4000.0, 8000.0]);
    }

    /// An impulse through a one-pole low-pass, y = a·y₋₁ + (1 − a)·x, whose
    /// power gain is (1 − a)² / (1 − 2a·cos ω + a²): the octaves' power over
    /// 1-2 kHz is that summed over the 200 Hz bins each holds, to within the
    /// window's shaping of the decaying tail.
    #[test]
    fn a_click_with_a_known_slope_reads_it() {
        let a = 0.9f64;
        let mut signal = Noise::new(18).white(1e-5, 20.0);
        for index in 1..40 {
            let start = index * 23_000 + 11 * index;
            let mut state = 0.0f64;
            for (step, sample) in signal[start..start + 400].iter_mut().enumerate() {
                state = a * state + (1.0 - a) * if step == 0 { 1.0 } else { 0.0 };
                *sample += state as f32;
            }
        }
        let gain = |hertz: f64| {
            let omega = std::f64::consts::TAU * hertz / RATE as f64;
            (1.0 - a).powi(2) / (1.0 - 2.0 * a * omega.cos() + a * a)
        };
        let band_power = |low: f64, high: f64| -> f64 {
            (0..120)
                .map(|bin| bin as f64 * 200.0)
                .filter(|hertz| *hertz >= low && *hertz < high)
                .map(gain)
                .sum()
        };
        let found = measure(&[signal]);
        let colour = found.colour.expect("39 strong clicks");
        for band in &colour.bands {
            let expected = 10.0
                * (band_power(band.low_hertz, band.high_hertz) / band_power(1000.0, 2000.0))
                    .log10();
            assert!(
                (band.relative_decibels - expected).abs() < 0.7,
                "{band:?} expected {expected}"
            );
        }
        // And it is dull: each octave under the one below it (by the formula
        // −2.2, −4.9 and −7.3 dB), the top one by more than 6 dB.
        let levels: Vec<f64> = colour
            .bands
            .iter()
            .map(|band| band.relative_decibels)
            .collect();
        assert!(levels[0] > levels[1] && levels[1] > levels[2], "{levels:?}");
        assert!(levels[2] < -6.0, "{levels:?}");
    }

    /// A 440 Hz sine of amplitude 0.5 (power 0.125) over hiss of RMS 0.001
    /// (power 10⁻⁶, 0.878 · 10⁻⁶ above 3 kHz) and a few clicks, which the
    /// hiss leaves out: 10·log10(0.125 / 0.878e-6) = 51.5 dB under the whole.
    #[test]
    fn the_hiss_is_read_between_the_clicks_under_the_whole() {
        let seconds = 20.0;
        let mut noise = Noise::new(19);
        let hiss = noise.white(0.001, seconds);
        let tone = crate::test_signals::sine(440.0, 0.5, seconds);
        let mut signal: Vec<f32> = hiss.iter().zip(&tone).map(|(h, t)| h + t).collect();
        for position in poisson(&mut noise, 3.0, seconds) {
            add_burst(&mut signal, position, amplitude_for(20.0, 0.001));
        }
        let found = measure(&[signal]);
        let under = found.hiss_decibels_under.expect("not silent");
        assert!((under - 51.5).abs() < 1.0, "{under}");
        assert!(rate_at(&found, 15.0) > 2.0, "{:?}", found.rates);
    }

    /// Silence has no clicks, no hiss and no colour, and does not panic;
    /// half a second is too short for a 50 ms median over a file; a mono file
    /// has no ears.
    #[test]
    fn silence_and_short_files_give_nothing() {
        let silent = measure(&[vec![0.0; 5 * RATE as usize], vec![0.0; 5 * RATE as usize]]);
        assert_eq!(silent.channels, 2);
        assert_eq!(silent.rates.len(), 5);
        assert!(silent.rates.iter().all(|rate| rate.per_second == 0.0));
        assert!(silent.gap_variation.is_none());
        assert!(silent.steadiness.is_none());
        assert!(silent.colour.is_none());
        assert!(silent.ears.is_none());
        assert!(silent.hiss_decibels_under.is_none());

        let short = measure(&[Noise::new(20).white(HISS, 0.5)]);
        assert!(short.rates.is_empty());
        assert!(short.hiss_decibels_under.is_none());

        let mono = measure(&[Noise::new(21).white(HISS, 12.0)]);
        assert_eq!(mono.channels, 1);
        assert!(mono.ears.is_none());
        assert!(mono.steadiness.expect("one window").windows == 1);
        assert!(rate_at(&mono, 6.0) < 0.1);
        assert!(mono.hiss_decibels_under.expect("not silent") > 0.5);
        assert!(mono.hiss_decibels_under.unwrap() < 0.7);
    }
}
