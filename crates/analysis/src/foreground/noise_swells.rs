//! Swells of noise in a band: a hush, a swoosh, a wave or a gust rising out
//! of the bed and fading back over seconds. Found per third octave, then
//! joined across neighbouring bands, so the band is read from the sound and
//! not written in.
//!
//! The definition. Hann frames of 0.25 s every 0.125 s; a frame's time is
//! its centre. Third octaves on base-ten centres from the 500 Hz band up to
//! the 16 kHz band, leaving out any whose upper edge is over 0.45 of the
//! sample rate. Per band the level of each frame (dB) is smoothed over 1 s
//! (8 frames, centred), and its baseline is the median of that smoothed
//! level over the 30 s around it (cut at the file's ends); `over` is the
//! smoothed level less the baseline. A band-swell is a maximal run of
//! frames over by more than 1.5 dB, at least once by 6 dB, lasting at least
//! 1 s, and touching neither the file's first frame nor its last (a swell
//! cut off is not counted). Band-swells in adjacent bands whose runs share a
//! frame are one swell, transitively. For each swell the level, smoothing,
//! baseline and `over` are taken again on the joined band (its bands'
//! powers summed); the peak is the largest `over` within the runs, and the
//! start and end are, walking out from the peak, the first frames no longer
//! over by more than 1.5 dB (or the file's ends). The spectral flatness in
//! the peak's own frame tells noise (about 0.56, see [`MINIMUM_FLATNESS`])
//! from a tone (near 0); only swells of noise are kept, swelling tones being
//! the movement measures' business. The flatness is taken in each of the
//! swell's third octaves on its own and the median reported: over the joined
//! band as one, noise with a tilted spectrum reads low (Astral Ambience
//! "Calm": swooshes from 1.4 to 17.8 kHz read 0.25 to 0.29, hard on the
//! gate), and so does noise filling only part of its outermost bands.
//!
//! Known gaps. A swell needs the 30 s around it to be mostly bed, as the
//! baseline is a median: noise that swells more than half the time raises
//! its own baseline and is not found. Bands under 500 Hz are left out: a
//! third octave there holds too few bins of a 0.25 s frame (4 Hz apart) to
//! tell noise from a tone. A swell of noise within one or two third octaves
//! that fills them only in part reads a lower flatness than noise filling
//! them, since the empty part holds only the bed.

use crate::bands::third_octaves;
use crate::report::{NoiseSwell, NoiseSwells, Spread};
use crate::short_time::{for_each_frame, frame_count};
use crate::statistics::{mean, power_decibels, quantile, SILENCE_POWER};

/// The frame's length (s): 4 Hz bins, fine enough for the 500 Hz band.
const FRAME_SECONDS: f64 = 0.25;
/// A file shorter than this (s) has no 30 s baseline worth the name and
/// gives no swells.
const SHORTEST_FILE_SECONDS: f64 = 10.0;
/// The nominal centre of the lowest band (Hz). See the known gaps.
const LOWEST_NOMINAL_HERTZ: f64 = 500.0;
/// The nominal centre of the highest band (Hz).
const HIGHEST_NOMINAL_HERTZ: f64 = 16_000.0;
/// No band's upper edge may lie over this share of the sample rate, clear
/// of the anti-alias filter's slope.
const HIGHEST_EDGE_SHARE_OF_RATE: f64 = 0.45;
/// Frames averaged for the smoothing: 1 s at 0.125 s steps, the frame
/// itself and the 4 before and 3 after.
const SMOOTHING_FRAMES: usize = 8;
/// Half the span of the baseline's median (s): 30 s around each frame.
const BASELINE_HALF_SECONDS: f64 = 15.0;
/// A swell's run is the frames over the baseline by more than this (dB).
const RUN_DECIBELS: f64 = 1.5;
/// A run counts when it is over by at least this somewhere (dB).
const PEAK_DECIBELS: f64 = 6.0;
/// A run counts when it lasts at least this long (s).
const SHORTEST_SWELL_SECONDS: f64 = 1.0;
/// Swells whose band is flatter than this are kept. One frame of Gaussian
/// noise reads exp(−γ) ≈ 0.561 (γ Euler's constant): each bin's power is
/// exponentially distributed, whose mean log lies γ under the log of its
/// mean. A tone reads nearly 0. Taken per third octave, noise reads 0.46 to
/// 0.56 whatever its colour (the four swooshes of Astral Ambience "Calm");
/// a band of a pad's upper harmonics swelling read 0.24, and is not noise.
const MINIMUM_FLATNESS: f64 = 0.3;
/// At most this many swells are listed; all are counted.
const LISTED_SWELLS: usize = 200;

/// A run of frames, first and last included.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Run {
    first: usize,
    last: usize,
}

impl Run {
    fn overlaps(&self, other: &Run) -> bool {
        self.first <= other.last && other.first <= self.last
    }
}

/// A band-swell: a run in band number `band` (counting from the lowest).
#[derive(Clone, Copy, Debug, PartialEq)]
struct BandRun {
    band: usize,
    run: Run,
}

/// Band-swells joined into one swell: the bands from `lowest_band` to
/// `highest_band` and the runs found in them.
#[derive(Clone, Debug, PartialEq)]
struct Joined {
    lowest_band: usize,
    highest_band: usize,
    runs: Vec<Run>,
}

/// One band's three numbers per frame, kept for every frame.
struct BandFrames {
    low_hertz: f64,
    high_hertz: f64,
    /// The bins from `first_bin` up to, not including, `end_bin`: those at
    /// or above the lower edge and under the upper.
    first_bin: usize,
    end_bin: usize,
    /// Σ power per frame.
    power: Vec<f64>,
    /// Σ ln(power + [`SILENCE_POWER`]) per frame.
    log_power: Vec<f64>,
}

/// The swells of noise in `samples`.
pub(crate) fn noise_swells(samples: &[f32], sample_rate: u32) -> NoiseSwells {
    let rate = sample_rate as f64;
    if sample_rate == 0 || (samples.len() as f64) < SHORTEST_FILE_SECONDS * rate {
        return summarise(Vec::new());
    }
    let window = (rate * FRAME_SECONDS) as usize;
    let hop = window / 2;
    let hop_seconds = hop as f64 / rate;
    let frames = frame_count(samples.len(), window, hop);
    let frame_seconds = |frame: usize| (frame * hop) as f64 / rate + window as f64 / 2.0 / rate;

    let mut bands: Vec<BandFrames> = third_octaves(HIGHEST_EDGE_SHARE_OF_RATE * rate)
        .into_iter()
        .filter(|band| {
            band.nominal >= LOWEST_NOMINAL_HERTZ && band.nominal <= HIGHEST_NOMINAL_HERTZ
        })
        .map(|band| BandFrames {
            low_hertz: band.low,
            high_hertz: band.high,
            first_bin: (band.low * window as f64 / rate).ceil() as usize,
            end_bin: (band.high * window as f64 / rate).ceil() as usize,
            power: Vec::with_capacity(frames),
            log_power: Vec::with_capacity(frames),
        })
        .collect();
    for_each_frame(samples, window, hop, |_, power| {
        for band in &mut bands {
            let bins = &power[band.first_bin.min(power.len())..band.end_bin.min(power.len())];
            band.power.push(bins.iter().sum());
            band.log_power
                .push(bins.iter().map(|bin| (bin + SILENCE_POWER).ln()).sum());
        }
    });

    let baseline_half_frames = (BASELINE_HALF_SECONDS / hop_seconds).round() as usize;
    let shortest_frames = (SHORTEST_SWELL_SECONDS / hop_seconds).round() as usize;
    let band_runs: Vec<BandRun> = bands
        .iter()
        .enumerate()
        .flat_map(|(band_number, band)| {
            let levels: Vec<f64> = band.power.iter().copied().map(power_decibels).collect();
            runs(&over_bed(&levels, baseline_half_frames), shortest_frames)
                .into_iter()
                .map(move |run| BandRun {
                    band: band_number,
                    run,
                })
        })
        .collect();

    let mut swells: Vec<NoiseSwell> = join(&band_runs)
        .into_iter()
        .filter_map(|joined| {
            let members = &bands[joined.lowest_band..=joined.highest_band];
            let levels: Vec<f64> = (0..frames)
                .map(|frame| power_decibels(members.iter().map(|band| band.power[frame]).sum()))
                .collect();
            let over = over_bed(&levels, baseline_half_frames);
            let peak = joined
                .runs
                .iter()
                .flat_map(|run| run.first..=run.last)
                .max_by(|a, b| over[*a].total_cmp(&over[*b]))?;
            let start = (0..peak)
                .rev()
                .find(|frame| over[*frame] <= RUN_DECIBELS)
                .unwrap_or(0);
            let end = (peak + 1..frames)
                .find(|frame| over[*frame] <= RUN_DECIBELS)
                .unwrap_or(frames - 1);
            let flatness = flatness(members, peak);
            (flatness >= MINIMUM_FLATNESS).then(|| NoiseSwell {
                start_seconds: frame_seconds(start),
                peak_seconds: frame_seconds(peak),
                end_seconds: frame_seconds(end),
                low_hertz: members[0].low_hertz,
                high_hertz: members[members.len() - 1].high_hertz,
                height_decibels: over[peak],
                flatness,
            })
        })
        .collect();
    swells.sort_by(|a, b| a.peak_seconds.total_cmp(&b.peak_seconds));
    summarise(swells)
}

/// How far each frame of `levels` (dB) stands over the bed: the level
/// smoothed over [`SMOOTHING_FRAMES`], less the median of that smoothed
/// level over the `baseline_half_frames` either side. Both are cut at the
/// series' ends.
fn over_bed(levels: &[f64], baseline_half_frames: usize) -> Vec<f64> {
    let before = SMOOTHING_FRAMES / 2;
    let after = SMOOTHING_FRAMES - before - 1;
    let smooth: Vec<f64> = (0..levels.len())
        .map(|frame| {
            mean(&levels[frame.saturating_sub(before)..(frame + after + 1).min(levels.len())])
        })
        .collect();
    let mut scratch = Vec::with_capacity(2 * baseline_half_frames + 1);
    (0..smooth.len())
        .map(|frame| {
            scratch.clear();
            scratch.extend_from_slice(
                &smooth[frame.saturating_sub(baseline_half_frames)
                    ..(frame + baseline_half_frames + 1).min(smooth.len())],
            );
            smooth[frame] - median(&mut scratch)
        })
        .collect()
}

/// The median of `values` (reordered), the mean of the middle two for an
/// even count; 0 for none.
fn median(values: &mut [f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let odd = values.len() % 2 == 1;
    let middle = values.len() / 2;
    let (below, upper, _) = values.select_nth_unstable_by(middle, f64::total_cmp);
    let upper = *upper;
    if odd {
        upper
    } else {
        let lower = below.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        (lower + upper) / 2.0
    }
}

/// The band-swells of one band's `over` (dB): maximal runs over by more
/// than [`RUN_DECIBELS`], at least once by [`PEAK_DECIBELS`], at least
/// `shortest_frames` long, and not touching the first or last frame.
fn runs(over: &[f64], shortest_frames: usize) -> Vec<Run> {
    let mut found = Vec::new();
    let mut frame = 0;
    while frame < over.len() {
        if over[frame] <= RUN_DECIBELS {
            frame += 1;
            continue;
        }
        let first = frame;
        while frame < over.len() && over[frame] > RUN_DECIBELS {
            frame += 1;
        }
        let last = frame - 1;
        let highest = over[first..=last]
            .iter()
            .copied()
            .fold(f64::NEG_INFINITY, f64::max);
        let cut_off = first == 0 || last == over.len() - 1;
        if highest >= PEAK_DECIBELS && last + 1 - first >= shortest_frames && !cut_off {
            found.push(Run { first, last });
        }
    }
    found
}

/// Band-swells joined into swells: two are one when their bands are
/// adjacent and their runs share a frame, and so on transitively. As each
/// link steps one band, a swell's bands are always consecutive. In order of
/// the first band-swell each holds.
fn join(band_runs: &[BandRun]) -> Vec<Joined> {
    let mut group: Vec<usize> = (0..band_runs.len()).collect();
    fn root(group: &mut [usize], mut member: usize) -> usize {
        while group[member] != member {
            group[member] = group[group[member]];
            member = group[member];
        }
        member
    }
    for first in 0..band_runs.len() {
        for second in first + 1..band_runs.len() {
            let (a, b) = (band_runs[first], band_runs[second]);
            if a.band.abs_diff(b.band) == 1 && a.run.overlaps(&b.run) {
                let (first_root, second_root) = (root(&mut group, first), root(&mut group, second));
                group[second_root] = first_root;
            }
        }
    }
    let mut joined: Vec<(usize, Joined)> = Vec::new();
    for (member, band_run) in band_runs.iter().enumerate() {
        let leader = root(&mut group, member);
        match joined.iter_mut().find(|(existing, _)| *existing == leader) {
            Some((_, swell)) => {
                swell.lowest_band = swell.lowest_band.min(band_run.band);
                swell.highest_band = swell.highest_band.max(band_run.band);
                swell.runs.push(band_run.run);
            }
            None => joined.push((
                leader,
                Joined {
                    lowest_band: band_run.band,
                    highest_band: band_run.band,
                    runs: vec![band_run.run],
                },
            )),
        }
    }
    joined.into_iter().map(|(_, swell)| swell).collect()
}

/// The spectral flatness of `bands` in frame `frame`: the median of each
/// band's own, the geometric over the arithmetic mean of its bins' power
/// (0 for a silent band).
fn flatness(bands: &[BandFrames], frame: usize) -> f64 {
    let each: Vec<f64> = bands
        .iter()
        .map(|band| {
            let bins = (band.end_bin - band.first_bin) as f64;
            let power = band.power[frame];
            if bins == 0.0 || power <= 0.0 {
                0.0
            } else {
                (band.log_power[frame] / bins).exp() / (power / bins)
            }
        })
        .collect();
    crate::statistics::quantile(&each, 0.5).unwrap_or(0.0)
}

/// The count, the first [`LISTED_SWELLS`] and the spreads of `swells` (in
/// order of time).
fn summarise(swells: Vec<NoiseSwell>) -> NoiseSwells {
    let rises: Vec<f64> = swells
        .iter()
        .map(|swell| swell.peak_seconds - swell.start_seconds)
        .collect();
    let falls: Vec<f64> = swells
        .iter()
        .map(|swell| swell.end_seconds - swell.peak_seconds)
        .collect();
    let heights: Vec<f64> = swells.iter().map(|swell| swell.height_decibels).collect();
    let gaps: Vec<f64> = swells
        .windows(2)
        .map(|pair| pair[1].peak_seconds - pair[0].peak_seconds)
        .collect();
    let count = swells.len();
    let mut listed = swells;
    listed.truncate(LISTED_SWELLS);
    NoiseSwells {
        count,
        swells: listed,
        rise_seconds: spread(&rises),
        fall_seconds: spread(&falls),
        height_decibels: spread(&heights),
        gap_seconds: spread(&gaps),
    }
}

/// The median, 10th and 90th percentiles of `values`; None for none.
fn spread(values: &[f64]) -> Option<Spread> {
    Some(Spread {
        median: quantile(values, 0.5)?,
        p10: quantile(values, 0.1)?,
        p90: quantile(values, 0.9)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_signals::{sine, Noise, RATE};
    use realfft::RealFftPlanner;

    /// Seconds of each test file.
    const SECONDS: f64 = 60.0;
    /// The bed's RMS.
    const BED_RMS: f64 = 0.01;
    /// The swelling noise fills this band (Hz).
    const BAND_LOW_HERTZ: f64 = 1500.0;
    const BAND_HIGH_HERTZ: f64 = 4000.0;

    /// The bed's power in 1500–4000 Hz. The pink bed has a mean power ∝ 1/k
    /// in bin k = 1 … 1 440 000 of its 60 s (bins 1/60 Hz apart), so a band
    /// holds the share Σ1/k over its bins ÷ H, H = Σ1/k over all bins =
    /// ln(1 440 000) + γ = 14.757; 1500–4000 Hz holds ln(4000/1500) = 0.9808
    /// of it, 0.06646: 1e-4 × 0.06646 = 6.646e-6.
    fn bed_power_in_band() -> f64 {
        let harmonic = (SECONDS * RATE as f64 / 2.0).ln() + 0.577_215_664_901_532_9;
        BED_RMS * BED_RMS * (BAND_HIGH_HERTZ / BAND_LOW_HERTZ).ln() / harmonic
    }

    fn bed() -> Vec<f32> {
        Noise::new(11).pink(BED_RMS, SECONDS)
    }

    /// White Gaussian noise of RMS `rms` holding only the bins from 1500 Hz
    /// up to (not including) 4000 Hz: forward transform, the other bins
    /// zeroed, back.
    fn band_noise(rms: f64) -> Vec<f32> {
        let white = Noise::new(23).white(1.0, SECONDS);
        let length = white.len();
        let mut planner = RealFftPlanner::<f64>::new();
        let forward = planner.plan_fft_forward(length);
        let inverse = planner.plan_fft_inverse(length);
        let mut input: Vec<f64> = white.iter().map(|sample| *sample as f64).collect();
        let mut bins = forward.make_output_vec();
        forward.process(&mut input, &mut bins).expect("own buffers");
        let bin_hertz = RATE as f64 / length as f64;
        for (index, bin) in bins.iter_mut().enumerate() {
            let hertz = index as f64 * bin_hertz;
            if !(BAND_LOW_HERTZ..BAND_HIGH_HERTZ).contains(&hertz) {
                *bin = Default::default();
            }
        }
        let mut output = inverse.make_output_vec();
        inverse
            .process(&mut bins, &mut output)
            .expect("own buffers");
        let power = output.iter().map(|sample| sample * sample).sum::<f64>() / length as f64;
        let scale = rms / power.sqrt();
        output
            .into_iter()
            .map(|sample| (sample * scale) as f32)
            .collect()
    }

    /// The swell's amplitude envelope at `time` (s) for a peak at `peak`: a
    /// raised cosine rising from 0 over 2 s and falling back over 3 s.
    fn envelope(time: f64, peak: f64) -> f64 {
        let offset = time - peak;
        if (-2.0..=0.0).contains(&offset) {
            (1.0 + (std::f64::consts::PI * offset / 2.0).cos()) / 2.0
        } else if offset > 0.0 && offset <= 3.0 {
            (1.0 + (std::f64::consts::PI * offset / 3.0).cos()) / 2.0
        } else {
            0.0
        }
    }

    /// `bed` plus `layer` shaped by the swell envelope around each of
    /// `peaks`.
    fn with_swells(bed: &[f32], layer: &[f32], peaks: &[f64]) -> Vec<f32> {
        bed.iter()
            .zip(layer)
            .enumerate()
            .map(|(index, (bed_sample, layer_sample))| {
                let time = index as f64 / RATE as f64;
                let gain: f64 = peaks.iter().map(|peak| envelope(time, *peak)).sum();
                bed_sample + (gain * *layer_sample as f64) as f32
            })
            .collect()
    }

    const PEAKS: [f64; 3] = [12.0, 30.0, 48.0];

    /// Three swells of noise in 1500–4000 Hz over a pink bed, peaking 12 dB
    /// over the bed in that band: power 10^1.2 × 6.646e-6 = 1.0534e-4, RMS
    /// 0.010263.
    ///
    /// Band. Per third octave the swell's white noise holds 1.0534e-4 × the
    /// band's filled width ÷ 2500 Hz, the bed 1e-4 × ln(high/low) ÷ 14.757,
    /// so at the peak the bands stand over the bed by: 1.6 kHz (1413–1778,
    /// filled from 1500 only) 9.3 dB, 2 kHz 11.3, 2.5 kHz 12.2, 3.15 kHz
    /// 13.2, 4 kHz (3548–4467, filled up to 4000 only) 11.2; 1.25 and 5 kHz
    /// none. Both part-filled bands still clear 6 dB, so all five join:
    /// 1413 to 4467 Hz.
    ///
    /// Height. In 1413–4467 Hz the bed holds 1e-4 × ln(10^0.5) ÷ 14.757 =
    /// 7.80e-6, so the swell's power is r = 13.50 times the bed and the
    /// unsmoothed peak 10·log10(1 + r) = 11.61 dB over. The frame level near
    /// the peak falls as 4.343·r/(1+r)·(e² − 1) with e ≈ 1 − π²τ²/16 on the
    /// 2 s rise and 1 − π²τ²/36 on the 3 s fall (τ from the peak): −4.99τ²
    /// and −2.22τ² dB. The 1 s mean that loses least spans frames −3 … +4
    /// of the peak: (4.99 × (0.125² + 0.25² + 0.375²) + 2.22 × (0.125² +
    /// 0.25² + 0.375² + 0.5²)) ÷ 8 = 0.27 dB, so 11.34 dB, read 0.125 s
    /// after the envelope's peak (the frame whose window is −3 … +4).
    ///
    /// Rise and fall. Unsmoothed, 10·log10(1 + r·e²) = 1.5 dB at e = 0.1749,
    /// 1.45 s before the peak (cos(πτ/2) = −0.650) and 2.18 s after
    /// (cos(πτ/3) = −0.650): shorter than the envelope's 2 and 3 s, as the
    /// first 0.55 s and last 0.82 s are under 1.5 dB. The smoothed level,
    /// stepped frame by frame from the envelope and taking the frame where
    /// it is first no longer over 1.5 dB, crosses at −1.625 s and +2.375 s of
    /// the envelope's peak; with the peak read at +0.125 s that is a rise of
    /// 1.75 s and a fall of 2.25 s.
    ///
    /// Flatness. Of the swell's five third octaves, three (2, 2.5 and
    /// 3.15 kHz) are filled throughout and read exp(−γ) = 0.561 each, with a
    /// scatter of about 0.05 (0.561·√((π²/6 − 1)/N) for N = 115 to 182
    /// bins, a little more as Hann bins are correlated); the outer two are
    /// filled in part and read lower. The median of the five is then the
    /// lowest of the three full ones, about 0.52; taken within 0.1.
    ///
    /// Gaps 18 s.
    #[test]
    fn swells_of_band_noise_are_found_with_their_band_and_shape() {
        let swell_power = 10f64.powf(1.2) * bed_power_in_band();
        assert!((swell_power - 1.0534e-4).abs() < 1e-8, "{swell_power}");
        let signal = with_swells(&bed(), &band_noise(swell_power.sqrt()), &PEAKS);
        let reading = noise_swells(&signal, RATE);
        assert_eq!(reading.count, 3, "{reading:#?}");
        for (swell, peak) in reading.swells.iter().zip(PEAKS) {
            assert!((swell.peak_seconds - peak).abs() <= 0.5, "{swell:?}");
            assert!((swell.low_hertz - 1412.5).abs() < 1.0, "{swell:?}");
            assert!((swell.high_hertz - 4466.8).abs() < 1.0, "{swell:?}");
            let rise = swell.peak_seconds - swell.start_seconds;
            let fall = swell.end_seconds - swell.peak_seconds;
            assert!((rise - 1.75).abs() <= 0.5, "rise {rise}: {swell:?}");
            assert!((fall - 2.25).abs() <= 0.5, "fall {fall}: {swell:?}");
            assert!((swell.height_decibels - 11.34).abs() <= 2.0, "{swell:?}");
            assert!((swell.flatness - 0.52).abs() <= 0.1, "{swell:?}");
        }
        let gap = reading.gap_seconds.expect("three swells");
        assert!((gap.median - 18.0).abs() <= 0.5, "{gap:?}");
        assert!(reading.rise_seconds.is_some() && reading.fall_seconds.is_some());
        assert!(reading.height_decibels.is_some());
    }

    /// A 2500 Hz sine swelling the same way, at the same peak power: its
    /// band (2.5 kHz, 145 bins) rises 18 dB, but at the peak one bin holds
    /// the tone, two hold a quarter of it and 142 hold the bed some 38 dB
    /// lower, so flatness ≈ 0.01: a tone, not reported.
    #[test]
    fn a_swelling_tone_is_not_a_swell_of_noise() {
        let swell_power = 10f64.powf(1.2) * bed_power_in_band();
        let tone = sine(2500.0, (2.0 * swell_power).sqrt(), SECONDS);
        let signal = with_swells(&bed(), &tone, &PEAKS);
        let reading = noise_swells(&signal, RATE);
        assert_eq!(reading.count, 0, "{reading:#?}");
        assert!(reading.rise_seconds.is_none() && reading.gap_seconds.is_none());
    }

    /// The bed alone: its 500 Hz band, the narrowest, varies by about 1 dB
    /// frame to frame and under 0.5 dB smoothed, nowhere near 6 dB.
    #[test]
    fn a_steady_bed_has_no_swells() {
        let reading = noise_swells(&bed(), RATE);
        assert_eq!(reading.count, 0, "{reading:#?}");
        assert!(reading.swells.is_empty() && reading.height_decibels.is_none());
    }

    /// Bursts of the band noise 0.2 s long, 10 dB over the bed in 1500–4000
    /// Hz, every 5 s, each centred on a frame's centre. In the 3.15 kHz
    /// band (2818–3548 Hz), where they stand highest, a burst holds 730 ÷
    /// 2500 of 10 × 6.646e-6 against the bed's 1e-4 × 0.2303 ÷ 14.757: 12.4
    /// times the bed. The frame centred on it takes all of it (the Hann²
    /// weight over the middle 0.2 of 0.25 s is 0.3747 of 0.375): 11.3 dB
    /// over. The frames 0.125 s either side take a quarter (the Hann² weight
    /// over the last 0.4 of the window, 0.0938 of 0.375), 3.1 times the bed:
    /// 6.1 dB. Those 0.25 s further take none. The 1 s mean is at most
    /// (6.1 + 11.3 + 6.1) ÷ 8 = 2.9 dB, under 6: no swell. (These noises
    /// read 3.5 dB at most: one burst's 0.2 s and the bed's own ±0.4 dB in
    /// that band vary around the mean worked out here.)
    #[test]
    fn short_bursts_are_not_swells() {
        let burst_power = 10.0 * bed_power_in_band();
        let layer = band_noise(burst_power.sqrt());
        let signal: Vec<f32> = bed()
            .iter()
            .zip(&layer)
            .enumerate()
            .map(|(index, (bed_sample, layer_sample))| {
                let time = index as f64 / RATE as f64;
                let nearest = (time / 5.0).round() * 5.0;
                let inside = nearest > 0.0 && (time - nearest).abs() < 0.1;
                bed_sample + if inside { *layer_sample } else { 0.0 }
            })
            .collect();
        let reading = noise_swells(&signal, RATE);
        assert_eq!(reading.count, 0, "{reading:#?}");
    }

    /// A file under 10 s gives nothing, whatever it holds.
    #[test]
    fn a_short_file_has_no_swells() {
        let reading = noise_swells(&Noise::new(5).white(0.1, 9.0), RATE);
        assert_eq!(reading.count, 0);
        assert!(reading.swells.is_empty());
    }

    /// Runs over a hand-made `over`: frames 2–11 rise to 7 dB (10 frames,
    /// kept); frames 14–16 reach 9 dB but last 3 frames (too short); frames
    /// 19–28 last 10 frames but peak at 5 dB (too low); frames 31–40 reach 8
    /// dB again (kept); frames 43–end reach 8 dB but run into the last frame
    /// (cut off). A frame at exactly 1.5 dB ends a run.
    #[test]
    fn runs_need_height_length_and_both_ends() {
        let mut over = vec![0.0; 50];
        for (frame, value) in over.iter_mut().enumerate() {
            *value = match frame {
                2..=11 => {
                    if frame == 6 {
                        7.0
                    } else {
                        2.0
                    }
                }
                14..=16 => 9.0,
                19..=28 => 5.0,
                30 => 1.5,
                31..=40 => 8.0,
                43.. => 8.0,
                _ => 0.0,
            };
        }
        assert_eq!(
            runs(&over, 8),
            vec![
                Run { first: 2, last: 11 },
                Run {
                    first: 31,
                    last: 40
                }
            ]
        );
        // From the first frame: cut off.
        let mut from_start = vec![0.0; 20];
        from_start[..10].fill(8.0);
        assert!(runs(&from_start, 8).is_empty());
    }

    /// Band-swells joined by hand: bands 3 and 4 overlap in time and band 5
    /// overlaps band 4, so 3–5 is one swell, though 3 and 5 never touch;
    /// band 7 overlaps band 5's run in time but is not adjacent (6 is
    /// missing), so it stands alone; band 4's later run overlaps nothing.
    #[test]
    fn adjacent_overlapping_band_swells_join_transitively() {
        let band_run = |band, first, last| BandRun {
            band,
            run: Run { first, last },
        };
        let band_runs = [
            band_run(3, 10, 20),
            band_run(4, 18, 30),
            band_run(5, 28, 40),
            band_run(7, 30, 35),
            band_run(4, 60, 70),
        ];
        assert_eq!(
            join(&band_runs),
            vec![
                Joined {
                    lowest_band: 3,
                    highest_band: 5,
                    runs: vec![
                        Run {
                            first: 10,
                            last: 20
                        },
                        Run {
                            first: 18,
                            last: 30
                        },
                        Run {
                            first: 28,
                            last: 40
                        },
                    ],
                },
                Joined {
                    lowest_band: 7,
                    highest_band: 7,
                    runs: vec![Run {
                        first: 30,
                        last: 35
                    }],
                },
                Joined {
                    lowest_band: 4,
                    highest_band: 4,
                    runs: vec![Run {
                        first: 60,
                        last: 70
                    }],
                },
            ]
        );
        // Adjacent but apart in time: two swells.
        assert_eq!(join(&[band_run(2, 0, 9), band_run(3, 10, 19)]).len(), 2);
    }

    /// Over the bed by hand: a level of −40 dB with 12 frames at −30 dB in
    /// the middle of 400. The 8-frame mean (frame −4 … +3) reads the full
    /// 10 dB where all 8 lie inside the step, and ramps over 7 frames either
    /// side; the median of the 241 frames around stays at −40 dB, as under
    /// half of them are raised. So `over` is 10 dB in the step's middle
    /// frames and 0 far from it.
    #[test]
    fn over_bed_is_the_smoothed_level_over_its_median() {
        let mut levels = vec![-40.0; 400];
        levels[200..212].fill(-30.0);
        let over = over_bed(&levels, 120);
        // All 8 inside for frames 204 … 208 (window 200 … 211).
        for value in &over[204..=208] {
            assert!((value - 10.0).abs() < 1e-9, "{value}");
        }
        // None inside at frame 196 (window 192 … 199); one of 8 at frame 197
        // (window 193 … 200): 1.25 dB.
        assert!(over[196].abs() < 1e-9 && (over[197] - 1.25).abs() < 1e-9);
        assert!(over[0].abs() < 1e-9 && over[399].abs() < 1e-9);
    }

    /// The median of odd and even counts.
    #[test]
    fn median_of_odd_and_even_counts() {
        assert_eq!(median(&mut [3.0, 1.0, 2.0]), 2.0);
        assert_eq!(median(&mut [4.0, 1.0, 3.0, 2.0]), 2.5);
        assert_eq!(median(&mut []), 0.0);
    }
}
