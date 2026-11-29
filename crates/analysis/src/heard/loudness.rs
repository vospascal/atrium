//! ISO 532-1:2017 loudness, the method for time-varying sounds (Zwicker),
//! free field.
//!
//! The chain is the standard's, block for block (section 6 and the
//! reference program the standard publishes with it, Annex A.4,
//! `ISO_532-1.c`, which this follows; no code is copied):
//!
//! 1. **Third-octave filter bank** (6.3, Tables A.1 and A.2): 28 bands, 25 Hz
//!    to 12.5 kHz, each three second-order sections given as coefficients at
//!    48 kHz. This is the one place the crate filters with a standard's own
//!    filters instead of putting a gain on one transform: the standard's
//!    reference values (Annex B) are defined with these filters and their
//!    time behaviour, and the loudness of a tone pulse depends on them.
//! 2. **Level every 0.5 ms**: the band signal squared and smoothed by three
//!    first-order lowpasses, τ = 2/(3·f_c) up to 1 kHz and 2/3 ms above,
//!    then 10·log10(I / (20 µPa)²), every 24th sample.
//! 3. **Core loudness** (Annex A.3, after Zwicker and Fastl's DIN 45631
//!    program): the eleven bands up to 250 Hz corrected by the
//!    equal-loudness contours (RAP, DLL) and summed into the first three
//!    critical bands; the ear's transmission (A0), the threshold in quiet
//!    (LTQ) and the third-octave to critical-band correction (DCB);
//!    N' = 0.0635·10^(0.025·LTQ)·((0.75 + 0.25·10^((L − LTQ)/10))^0.25 − 1)
//!    in 20 approximated critical bands; the lowest band corrected for the
//!    threshold's slope inside it.
//! 4. **Non-linear temporal decay** (6.4): the two-capacitor network with
//!    τ_short 5 ms, τ_long 15 ms, τ_var 75 ms, run 24 times per 0.5 ms step
//!    on a linearly interpolated input, as the reference program runs it.
//! 5. **Specific loudness** on 240 steps of 0.1 Bark, by attaching the upper
//!    slopes (ZUP, RNS, USL) towards higher critical-band rates, and the
//!    total loudness as its integral.
//! 6. **Temporal weighting** of the total (6.5): 0.47 × a 3.5 ms lowpass +
//!    0.53 × a 70 ms lowpass, again on a 24-times interpolated input.
//! 7. **Every 2 ms**: the total and the specific loudness are kept at every
//!    fourth 0.5 ms step, as the reference program writes them.
//!
//! The tables are the standard's, kept in single precision as the reference
//! program declares them (`0.9f` and the like), so the critical-band edges
//! fall on the same 0.1 Bark steps as the reference's.
//!
//! **Other sample rates are resampled to 48 kHz**, as the standard's helper
//! program does for 32 and 44.1 kHz (`f_resample_to_48kHz`, a Kaiser-windowed
//! sinc). The filters are only defined at 48 kHz: they are not a textbook
//! design that could be redone at another rate (a third-order Butterworth
//! band-pass with third-octave edges misses Table A.2 already in the second
//! digit), and moving them to another rate by a frequency transformation
//! keeps one frequency per band in place, not both edges: tried, the 12.5 kHz
//! band's upper edge moved 6 % at 96 kHz and pink noise read 1.1 % louder.
//! The resampler here is a polyphase Kaiser-windowed sinc, flat to 85 % of
//! the lower Nyquist frequency and 80 dB down from it.
//!
//! MoSQITo (Apache-2.0, `mosqito/sq_metrics/loudness/loudness_zwtv`) was read
//! alongside the reference program as a second reading of the same blocks.

use std::borrow::Cow;

/// Third-octave bands, 25 Hz to 12.5 kHz.
const BANDS: usize = 28;
/// Core loudness values: 20 approximated critical bands and a last one the
/// standard sets to zero.
const CORE_BANDS: usize = 21;
/// Specific loudness steps of 0.1 Bark, 0.1 to 24.0 Bark.
pub(super) const BARK_STEPS: usize = 240;
/// The level and core loudness sample rate, Hz (one value every 0.5 ms).
const LEVEL_RATE: u32 = 2000;
/// Total and specific loudness are kept at every fourth level step (2 ms).
const OUTPUT_DECIMATION: usize = 4;
/// Inner iterations of the non-linear decay and the temporal weighting.
const INNER_ITERATIONS: usize = 24;
/// The rate the filter coefficients are tabulated at, Hz.
const TABLE_RATE: f64 = 48_000.0;
/// Samples at 48 kHz per level step.
const SAMPLES_PER_STEP: usize = 24;
/// (20 µPa)², Pa².
const REFERENCE_INTENSITY: f64 = 4e-10;
/// Added to every band intensity before its level is taken, Pa², so silence
/// reads a finite level (−26 dB) as in the reference program.
const TINY_INTENSITY: f64 = 1e-12;

/// The loudness of one signal over time.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Loudness {
    /// Total loudness every 2 ms from the start, sone, temporally weighted.
    pub(super) over_time_sone: Vec<f64>,
    /// Specific loudness averaged over the 2 ms steps, sone per Bark, at
    /// 0.1, 0.2 … 24.0 Bark. Zeros for a signal shorter than one step.
    pub(super) specific_mean: Vec<f64>,
}

/// ISO 532-1 time-varying loudness of `pressure_pascal` (free field).
/// `each_pattern` sees the specific loudness of every 2 ms step, sone per
/// Bark at 0.1 … 24.0 Bark, in time order, so a measure on the pattern
/// (sharpness) needs no copy of all of them.
pub(super) fn loudness(
    pressure_pascal: &[f64],
    sample_rate: u32,
    mut each_pattern: impl FnMut(&[f64; BARK_STEPS]),
) -> Loudness {
    let levels = third_octave_levels(pressure_pascal, sample_rate);
    let mut decay = NonlinearDecay::new();
    let mut totals = Vec::with_capacity(levels.len());
    let mut specific_sum = [0.0; BARK_STEPS];
    let mut patterns = 0usize;
    let mut take = |core: &[f64; CORE_BANDS], totals: &mut Vec<f64>| {
        let (specific, total) = specific_loudness(core);
        if totals.len().is_multiple_of(OUTPUT_DECIMATION) {
            each_pattern(&specific);
            for (sum, value) in specific_sum.iter_mut().zip(specific) {
                *sum += value;
            }
            patterns += 1;
        }
        totals.push(total);
    };
    let mut previous: Option<[f64; CORE_BANDS]> = None;
    for band_levels in &levels {
        let core = core_loudness(band_levels);
        if let Some(current) = previous {
            let decayed = decay.advance(&current, &core);
            take(&decayed, &mut totals);
        }
        previous = Some(core);
    }
    if let Some(last) = previous {
        let decayed = decay.finish(&last);
        take(&decayed, &mut totals);
    }
    let weighted = temporal_weighting(&totals);
    Loudness {
        over_time_sone: weighted.into_iter().step_by(OUTPUT_DECIMATION).collect(),
        specific_mean: specific_sum
            .iter()
            .map(|sum| sum / patterns.max(1) as f64)
            .collect(),
    }
}

/// The 28 third-octave levels, dB re 20 µPa, every 0.5 ms from the start:
/// the band signals squared and smoothed (ISO 532-1 6.3).
pub(super) fn third_octave_levels(pressure_pascal: &[f64], sample_rate: u32) -> Vec<[f64; BANDS]> {
    let pressure = resampled_to_table_rate(pressure_pascal, sample_rate);
    let bank = FilterBank::new();
    let mut state = BankState::default();
    let level_of =
        |intensity: f64| 10.0 * ((intensity + TINY_INTENSITY) / REFERENCE_INTENSITY).log10();
    let mut levels = Vec::with_capacity(pressure.len() / SAMPLES_PER_STEP);
    for chunk in pressure.chunks_exact(SAMPLES_PER_STEP) {
        // The level is read at the first sample of each step.
        levels.push(bank.process(&mut state, chunk[0]).map(level_of));
        for sample in &chunk[1..] {
            bank.process(&mut state, *sample);
        }
    }
    levels
}

/// `pressure_pascal` at 48 kHz: as it is at 48 kHz, else through a
/// polyphase Kaiser-windowed sinc lowpass, flat to 85 % of the lower of the
/// two Nyquist frequencies and at least 80 dB down from it (Kaiser's design
/// formulas: β = 0.1102·(A − 8.7), length (A − 8)/(2.285·Δω)).
fn resampled_to_table_rate(pressure_pascal: &[f64], sample_rate: u32) -> Cow<'_, [f64]> {
    let table_rate = TABLE_RATE as u32;
    if sample_rate == table_rate {
        return Cow::Borrowed(pressure_pascal);
    }
    let common = greatest_common_divisor(sample_rate, table_rate);
    let up = (table_rate / common) as usize;
    let down = (sample_rate / common) as usize;
    // The lowpass in input samples: cut-off midway through the transition,
    // half the taps either side of the output instant.
    let lower_nyquist = sample_rate.min(table_rate) as f64 / 2.0;
    let transition_hertz = 0.15 * lower_nyquist;
    let cutoff = (lower_nyquist - transition_hertz / 2.0) / sample_rate as f64;
    let attenuation_db = 80.0;
    let beta = 0.1102 * (attenuation_db - 8.7);
    let width = std::f64::consts::TAU * transition_hertz / sample_rate as f64;
    let half_taps = ((attenuation_db - 8.0) / (2.285 * width) / 2.0).ceil() as isize;
    let bessel_beta = bessel_zero(beta);
    // One set of taps per fractional position: up of them when that is few
    // enough, else the nearest of 4096 (a 1/8192-sample error at most).
    let phases = up.min(4096);
    let taps: Vec<Vec<f64>> = (0..phases)
        .map(|phase| {
            let fraction = phase as f64 / phases as f64;
            let mut set: Vec<f64> = (-half_taps + 1..=half_taps)
                .map(|offset| {
                    let time = offset as f64 - fraction;
                    let ratio = time / half_taps as f64;
                    let window = if ratio.abs() >= 1.0 {
                        0.0
                    } else {
                        bessel_zero(beta * (1.0 - ratio * ratio).sqrt()) / bessel_beta
                    };
                    let argument = std::f64::consts::PI * 2.0 * cutoff * time;
                    let sinc = if argument == 0.0 {
                        1.0
                    } else {
                        argument.sin() / argument
                    };
                    2.0 * cutoff * sinc * window
                })
                .collect();
            let sum: f64 = set.iter().sum();
            set.iter_mut().for_each(|tap| *tap /= sum);
            set
        })
        .collect();
    let length = pressure_pascal.len() * up / down;
    let resampled = (0..length)
        .map(|index| {
            let position = index * down;
            let whole = (position / up) as isize;
            let phase = ((position % up) * phases + up / 2) / up;
            let (whole, phase) = if phase == phases {
                (whole + 1, 0)
            } else {
                (whole, phase)
            };
            let first = whole - half_taps + 1;
            let set = &taps[phase];
            if first >= 0 && first as usize + set.len() <= pressure_pascal.len() {
                let source = &pressure_pascal[first as usize..first as usize + set.len()];
                return set
                    .iter()
                    .zip(source)
                    .map(|(tap, sample)| tap * sample)
                    .sum();
            }
            // Near the ends, the signal is taken as silent outside.
            set.iter()
                .zip(first..)
                .filter(|(_, source)| (0..pressure_pascal.len() as isize).contains(source))
                .map(|(tap, source)| tap * pressure_pascal[source as usize])
                .sum()
        })
        .collect();
    Cow::Owned(resampled)
}

fn greatest_common_divisor(first: u32, second: u32) -> u32 {
    if second == 0 {
        first
    } else {
        greatest_common_divisor(second, first % second)
    }
}

/// The modified Bessel function of the first kind, order zero, by its
/// series (the Kaiser window's).
fn bessel_zero(value: f64) -> f64 {
    let quarter_square = value * value / 4.0;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut order = 1.0;
    while term > 1e-14 * sum {
        term *= quarter_square / (order * order);
        sum += term;
        order += 1.0;
    }
    sum
}

/// Reference coefficients of the three sections (Table A.1), numerator
/// b0 b1 b2; every denominator's reference is 1 −2 1.
const SECTION_NUMERATORS: [[f64; 3]; 3] = [[1.0, 2.0, 1.0], [1.0, 0.0, -1.0], [1.0, -2.0, 1.0]];

/// Differences from the reference denominator (Table A.2), a1d and a2d of
/// each section of each band at 48 kHz: a1 = −2 − a1d, a2 = 1 − a2d.
#[rustfmt::skip]
const DENOMINATOR_DIFFERENCES: [[[f64; 2]; 3]; BANDS] = [
    [[-6.70260e-4, 6.59453e-4], [-3.75071e-4, 3.61926e-4], [-3.06523e-4, 2.97634e-4]],
    [[-8.47258e-4, 8.30131e-4], [-4.76448e-4, 4.55616e-4], [-3.88773e-4, 3.74685e-4]],
    [[-1.07210e-3, 1.04496e-3], [-6.06567e-4, 5.73553e-4], [-4.94004e-4, 4.71677e-4]],
    [[-1.35836e-3, 1.31535e-3], [-7.74327e-4, 7.22007e-4], [-6.29154e-4, 5.93771e-4]],
    [[-1.72380e-3, 1.65564e-3], [-9.91780e-4, 9.08866e-4], [-8.03529e-4, 7.47455e-4]],
    [[-2.19188e-3, 2.08388e-3], [-1.27545e-3, 1.14406e-3], [-1.02976e-3, 9.40900e-4]],
    [[-2.79386e-3, 2.62274e-3], [-1.64828e-3, 1.44006e-3], [-1.32520e-3, 1.18438e-3]],
    [[-3.57182e-3, 3.30071e-3], [-2.14252e-3, 1.81258e-3], [-1.71397e-3, 1.49082e-3]],
    [[-4.58305e-3, 4.15355e-3], [-2.80413e-3, 2.28135e-3], [-2.23006e-3, 1.87646e-3]],
    [[-5.90655e-3, 5.22622e-3], [-3.69947e-3, 2.87118e-3], [-2.92205e-3, 2.36178e-3]],
    [[-7.65243e-3, 6.57493e-3], [-4.92540e-3, 3.61318e-3], [-3.86007e-3, 2.97240e-3]],
    [[-1.00023e-2, 8.29610e-3], [-6.63788e-3, 4.55999e-3], [-5.15982e-3, 3.75306e-3]],
    [[-1.31230e-2, 1.04220e-2], [-9.02274e-3, 5.73132e-3], [-6.94543e-3, 4.71734e-3]],
    [[-1.73693e-2, 1.30947e-2], [-1.24176e-2, 7.20526e-3], [-9.46002e-3, 5.93145e-3]],
    [[-2.31934e-2, 1.64308e-2], [-1.73009e-2, 9.04761e-3], [-1.30358e-2, 7.44926e-3]],
    [[-3.13292e-2, 2.06370e-2], [-2.44342e-2, 1.13731e-2], [-1.82108e-2, 9.36778e-3]],
    [[-4.28261e-2, 2.59325e-2], [-3.49619e-2, 1.43046e-2], [-2.57855e-2, 1.17912e-2]],
    [[-5.91733e-2, 3.25054e-2], [-5.06072e-2, 1.79513e-2], [-3.69401e-2, 1.48094e-2]],
    [[-8.26348e-2, 4.05894e-2], [-7.40348e-2, 2.24476e-2], [-5.34977e-2, 1.85371e-2]],
    [[-1.17018e-1, 5.08116e-2], [-1.09516e-1, 2.81387e-2], [-7.85097e-2, 2.32872e-2]],
    [[-1.67714e-1, 6.37872e-2], [-1.63378e-1, 3.53729e-2], [-1.16419e-1, 2.93723e-2]],
    [[-2.42528e-1, 7.98576e-2], [-2.45161e-1, 4.43370e-2], [-1.73972e-1, 3.70015e-2]],
    [[-3.53142e-1, 9.96330e-2], [-3.69163e-1, 5.53535e-2], [-2.61399e-1, 4.65428e-2]],
    [[-5.16316e-1, 1.24177e-1], [-5.55473e-1, 6.89403e-2], [-3.93998e-1, 5.86715e-2]],
    [[-7.56635e-1, 1.55023e-1], [-8.34281e-1, 8.58123e-2], [-5.94547e-1, 7.43960e-2]],
    [[-1.10165e0, 1.91713e-1], [-1.23939e0, 1.05243e-1], [-8.91666e-1, 9.40354e-2]],
    [[-1.58477e0, 2.39049e-1], [-1.80505e0, 1.28794e-1], [-1.32500e0, 1.21333e-1]],
    [[-2.50630e0, 1.42308e-1], [-2.19464e0, 2.76470e-1], [-1.90231e0, 1.47304e-1]],
];

/// Gain of each band's first section at 48 kHz (Table A.2); the other two
/// sections' gains are 1.
#[rustfmt::skip]
const BAND_GAINS: [f64; BANDS] = [
    4.30764e-11, 8.59340e-11, 1.71424e-10, 3.41944e-10, 6.82035e-10, 1.36026e-9, 2.71261e-9,
    5.40870e-9, 1.07826e-8, 2.14910e-8, 4.28228e-8, 8.54316e-8, 1.70009e-7, 3.38215e-7,
    6.71990e-7, 1.33531e-6, 2.65172e-6, 5.25477e-6, 1.03780e-5, 2.04870e-5, 4.05198e-5,
    7.97914e-5, 1.56511e-4, 3.04954e-4, 5.99157e-4, 1.16544e-3, 2.27488e-3, 3.91006e-3,
];

/// The exact centre frequency of band `band`, Hz: 1000·10^((band − 16)/10).
fn centre_hertz(band: usize) -> f64 {
    1000.0 * 10f64.powf((band as f64 - 16.0) / 10.0)
}

/// The 28 band filters and smoothers at 48 kHz, laid out band by band in
/// arrays so one sample updates all bands in one pass.
struct FilterBank {
    /// a1 and a2 of each section of each band.
    first: [[f64; BANDS]; 3],
    second: [[f64; BANDS]; 3],
    /// The smoothing lowpasses' feedback coefficient, exp(−1/(48 kHz·τ)).
    smoothing: [f64; BANDS],
}

/// The filters' and smoothers' memory.
#[derive(Default)]
struct BankState {
    /// Direct form II state of each section: w[n−1], w[n−2].
    delayed_once: [[f64; BANDS]; 3],
    delayed_twice: [[f64; BANDS]; 3],
    smoothed: [[f64; BANDS]; 3],
}

impl FilterBank {
    fn new() -> Self {
        let mut bank = Self {
            first: [[0.0; BANDS]; 3],
            second: [[0.0; BANDS]; 3],
            smoothing: [0.0; BANDS],
        };
        for (band, sections) in DENOMINATOR_DIFFERENCES.iter().enumerate() {
            for (section, [first, second]) in sections.iter().enumerate() {
                bank.first[section][band] = -2.0 - first;
                bank.second[section][band] = 1.0 - second;
            }
            let centre = centre_hertz(band);
            let time_constant = if centre <= 1000.0 {
                2.0 / (3.0 * centre)
            } else {
                2.0 / 3000.0
            };
            bank.smoothing[band] = (-1.0 / (TABLE_RATE * time_constant)).exp();
        }
        bank
    }

    /// One sample through every band: the smoothed squares, Pa².
    #[inline]
    fn process(&self, state: &mut BankState, sample: f64) -> [f64; BANDS] {
        let mut output = [0.0; BANDS];
        for band in 0..BANDS {
            let mut value = sample * BAND_GAINS[band];
            for (section, numerator) in SECTION_NUMERATORS.iter().enumerate() {
                let once = state.delayed_once[section][band];
                let twice = state.delayed_twice[section][band];
                let current =
                    value - self.first[section][band] * once - self.second[section][band] * twice;
                value = numerator[0] * current + numerator[1] * once + numerator[2] * twice;
                state.delayed_twice[section][band] = once;
                state.delayed_once[section][band] = current;
            }
            let feedback = self.smoothing[band];
            let mut smoothed = value * value;
            for stage in 0..3 {
                smoothed = (1.0 - feedback) * smoothed + feedback * state.smoothed[stage][band];
                state.smoothed[stage][band] = smoothed;
            }
            output[band] = smoothed;
        }
        output
    }
}

/// Upper limits of the third-octave level ranges for the equal-loudness
/// correction below 300 Hz, dB (RAP).
const LEVEL_RANGES: [f32; 8] = [45.0, 55.0, 65.0, 71.0, 80.0, 90.0, 100.0, 120.0];

/// Level reductions of the eleven bands 25–250 Hz within those ranges, dB
/// (DLL).
const LOW_REDUCTIONS: [[f32; 11]; 8] = [
    [
        -32.0, -24.0, -16.0, -10.0, -5.0, 0.0, -7.0, -3.0, 0.0, -2.0, 0.0,
    ],
    [
        -29.0, -22.0, -15.0, -10.0, -4.0, 0.0, -7.0, -2.0, 0.0, -2.0, 0.0,
    ],
    [
        -27.0, -19.0, -14.0, -9.0, -4.0, 0.0, -6.0, -2.0, 0.0, -2.0, 0.0,
    ],
    [
        -25.0, -17.0, -12.0, -9.0, -3.0, 0.0, -5.0, -2.0, 0.0, -2.0, 0.0,
    ],
    [
        -23.0, -16.0, -11.0, -7.0, -3.0, 0.0, -4.0, -1.0, 0.0, -1.0, 0.0,
    ],
    [
        -20.0, -14.0, -10.0, -6.0, -3.0, 0.0, -4.0, -1.0, 0.0, -1.0, 0.0,
    ],
    [
        -18.0, -12.0, -9.0, -6.0, -2.0, 0.0, -3.0, -1.0, 0.0, -1.0, 0.0,
    ],
    [
        -15.0, -10.0, -8.0, -4.0, -2.0, 0.0, -3.0, -1.0, 0.0, -1.0, 0.0,
    ],
];

/// Critical-band level at the threshold in quiet, without the ear's
/// transmission, dB (LTQ).
const THRESHOLD: [f32; 20] = [
    30.0, 18.0, 12.0, 8.0, 7.0, 6.0, 5.0, 4.0, 3.0, 3.0, 3.0, 3.0, 3.0, 3.0, 3.0, 3.0, 3.0, 3.0,
    3.0, 3.0,
];

/// The ear's transmission, dB (A0).
const TRANSMISSION: [f32; 20] = [
    0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -0.5, -1.6, -3.2, -5.4, -5.6, -4.0, -1.5,
    2.0, 5.0, 12.0,
];

/// Third-octave to critical-band level correction for their different
/// widths, dB (DCB).
const BANDWIDTH_CORRECTION: [f32; 20] = [
    -0.25, -0.6, -0.8, -0.8, -0.5, 0.0, 0.5, 1.1, 1.5, 1.7, 1.8, 1.8, 1.7, 1.6, 1.4, 1.2, 0.8, 0.5,
    0.0, -0.5,
];

/// Upper limits of the approximated critical bands, Bark (ZUP).
const BAND_TOPS: [f32; CORE_BANDS] = [
    0.9, 1.8, 2.8, 3.5, 4.4, 5.4, 6.6, 7.9, 9.2, 10.6, 12.3, 13.8, 15.2, 16.7, 18.1, 19.3, 20.6,
    21.8, 22.7, 23.6, 24.0,
];

/// Ranges of specific loudness that set the upper slopes' steepness, sone
/// per Bark (RNS).
const SLOPE_RANGES: [f32; 18] = [
    21.5, 18.0, 15.1, 11.5, 9.0, 6.1, 4.4, 3.1, 2.13, 1.36, 0.82, 0.42, 0.30, 0.22, 0.15, 0.10,
    0.035, 0.0,
];

/// Steepness of the upper slopes for those ranges and the critical band
/// they start from, sone per Bark per Bark (USL).
const SLOPES: [[f32; 8]; 18] = [
    [13.00, 8.20, 6.30, 5.50, 5.50, 5.50, 5.50, 5.50],
    [9.00, 7.50, 6.00, 5.10, 4.50, 4.50, 4.50, 4.50],
    [7.80, 6.70, 5.60, 4.90, 4.40, 3.90, 3.90, 3.90],
    [6.20, 5.40, 4.60, 4.00, 3.50, 3.20, 3.20, 3.20],
    [4.50, 3.80, 3.60, 3.20, 2.90, 2.70, 2.70, 2.70],
    [3.70, 3.00, 2.80, 2.35, 2.20, 2.20, 2.20, 2.20],
    [2.90, 2.30, 2.10, 1.90, 1.80, 1.70, 1.70, 1.70],
    [2.40, 1.70, 1.50, 1.35, 1.30, 1.30, 1.30, 1.30],
    [1.95, 1.45, 1.30, 1.15, 1.10, 1.10, 1.10, 1.10],
    [1.50, 1.20, 0.94, 0.86, 0.82, 0.82, 0.82, 0.82],
    [0.72, 0.67, 0.64, 0.63, 0.62, 0.62, 0.62, 0.62],
    [0.59, 0.53, 0.51, 0.50, 0.42, 0.42, 0.42, 0.42],
    [0.40, 0.33, 0.26, 0.24, 0.22, 0.22, 0.22, 0.22],
    [0.27, 0.21, 0.20, 0.18, 0.17, 0.17, 0.17, 0.17],
    [0.16, 0.15, 0.14, 0.12, 0.11, 0.11, 0.11, 0.11],
    [0.12, 0.11, 0.10, 0.08, 0.08, 0.08, 0.08, 0.08],
    [0.09, 0.08, 0.07, 0.06, 0.06, 0.06, 0.06, 0.05],
    [0.06, 0.05, 0.03, 0.02, 0.02, 0.02, 0.02, 0.02],
];

/// The core loudness of one step's 28 third-octave levels, sone per Bark in
/// the 21 approximated critical bands (Annex A.3, free field), with the
/// lowest band's correction for the threshold inside it.
pub(super) fn core_loudness(levels: &[f64; BANDS]) -> [f64; CORE_BANDS] {
    // The eleven bands up to 250 Hz, corrected by the equal-loudness
    // contours, as intensities.
    let mut intensities = [0.0; 11];
    for (band, intensity) in intensities.iter_mut().enumerate() {
        let level = levels[band];
        let mut range = 0;
        while range < LEVEL_RANGES.len() - 1
            && level > LEVEL_RANGES[range] as f64 - LOW_REDUCTIONS[range][band] as f64
        {
            range += 1;
        }
        *intensity = 10f64.powf((level + LOW_REDUCTIONS[range][band] as f64) / 10.0);
    }
    // Summed into the first three critical bands: 25–80, 100–160, 200–250 Hz.
    let lowest = [0..6, 6..9, 9..11].map(|bands| {
        let sum: f64 = intensities[bands].iter().sum();
        if sum > 0.0 {
            10.0 * sum.log10()
        } else {
            sum
        }
    });
    let mut core = [0.0; CORE_BANDS];
    for band in 0..CORE_BANDS - 1 {
        let threshold = THRESHOLD[band] as f64;
        let level = if band < 3 {
            lowest[band]
        } else {
            levels[band + 8]
        } - TRANSMISSION[band] as f64;
        if level > threshold {
            let level = level - BANDWIDTH_CORRECTION[band] as f64;
            let scale = 0.0635f32 as f64 * 10f64.powf(0.025 * threshold);
            let excitation = (0.75 + 0.25 * 10f64.powf(0.1 * (level - threshold))).powf(0.25) - 1.0;
            core[band] = (scale * excitation).max(0.0);
        }
    }
    let correction = 0.4f32 as f64 + 0.32f32 as f64 * core[0].powf(0.2);
    if correction < 1.0 {
        core[0] *= correction;
    }
    core
}

/// The specific loudness pattern of one step's core loudness, sone per Bark
/// at 0.1 … 24.0 Bark, and its integral, the total loudness in sone: each
/// band's core loudness flat across the band, and above a band louder than
/// the next, the upper slope falling at the tabulated steepness until it
/// meets the next band's core loudness (Annex A.3).
pub(super) fn specific_loudness(core: &[f64; CORE_BANDS]) -> ([f64; BARK_STEPS], f64) {
    // The reference program steps in single-precision tenths; stepping the
    // same way puts each band edge on the same 0.1 Bark point.
    let step = 0.1f32 as f64;
    let mut specific = [0.0; BARK_STEPS];
    let mut written = 0usize;
    let mut write = |value: f64| {
        if written < BARK_STEPS {
            specific[written] = value;
        }
        written += 1;
    };
    let mut total = 0.0;
    let mut slope_start = 0.0; // N1
    let mut bark = step; // Z, the next 0.1 Bark point to write
    let mut bark_start = 0.0; // Z1
    let mut range = 0usize;
    for (band, core_value) in core.iter().copied().enumerate() {
        let top = BAND_TOPS[band] as f64 + 0.0001f32 as f64;
        let column = band.saturating_sub(1).min(SLOPES[0].len() - 1);
        loop {
            let (slope_end, bark_end, band_done);
            if slope_start > core_value {
                // The slope from the band below, still above this band.
                let steepness = SLOPES[range][column] as f64;
                let mut end = (SLOPE_RANGES[range] as f64).max(core_value);
                let mut width = (slope_start - end) / steepness;
                let mut reached = bark_start + width;
                band_done = reached > top;
                if band_done {
                    reached = top;
                    width = reached - bark_start;
                    end = slope_start - width * steepness;
                }
                total += width * (slope_start + end) / 2.0;
                let mut point = bark;
                while point <= reached {
                    write(slope_start - (point - bark_start) * steepness);
                    point += step;
                }
                bark = point;
                slope_end = end;
                bark_end = reached;
            } else {
                // This band's own loudness, not masked by a slope.
                if slope_start < core_value {
                    range = 0;
                    while range < SLOPE_RANGES.len() && SLOPE_RANGES[range] as f64 >= core_value {
                        range += 1;
                    }
                }
                band_done = true;
                total += core_value * (top - bark_start);
                let mut point = bark;
                while point <= top {
                    write(core_value);
                    point += step;
                }
                bark = point;
                slope_end = core_value;
                bark_end = top;
            }
            while range < SLOPE_RANGES.len() - 1 && slope_end <= SLOPE_RANGES[range] as f64 {
                range += 1;
            }
            range = range.min(SLOPE_RANGES.len() - 1);
            bark_start = bark_end;
            slope_start = slope_end;
            if band_done {
                break;
            }
        }
        total = total.max(0.0);
    }
    (specific, total)
}

/// The non-linear temporal decay (ISO 532-1 6.4): a network of two
/// capacitors that charges at once and discharges slowly after a long sound
/// and quickly after a short one. Every core loudness band runs its own.
struct NonlinearDecay {
    coefficients: [f64; 6],
    output_last: [f64; CORE_BANDS],
    second_last: [f64; CORE_BANDS],
}

impl NonlinearDecay {
    fn new() -> Self {
        let short: f64 = 0.005;
        let long = 0.015;
        let variable = 0.075;
        let delta = 1.0 / (LEVEL_RATE as f64 * INNER_ITERATIONS as f64);
        let p = (variable + long) / (variable * short);
        let q = 1.0 / (short * variable);
        let lambda_first = -p / 2.0 + (p * p / 4.0 - q).sqrt();
        let lambda_second = -p / 2.0 - (p * p / 4.0 - q).sqrt();
        let denominator = variable * (lambda_first - lambda_second);
        let first_exponential = (lambda_first * delta).exp();
        let second_exponential = (lambda_second * delta).exp();
        let difference = first_exponential - second_exponential;
        Self {
            coefficients: [
                difference / denominator,
                ((variable * lambda_second + 1.0) * first_exponential
                    - (variable * lambda_first + 1.0) * second_exponential)
                    / denominator,
                ((variable * lambda_first + 1.0) * first_exponential
                    - (variable * lambda_second + 1.0) * second_exponential)
                    / denominator,
                (variable * lambda_first + 1.0) * (variable * lambda_second + 1.0) * difference
                    / denominator,
                (-delta / long).exp(),
                (-delta / variable).exp(),
            ],
            output_last: [0.0; CORE_BANDS],
            second_last: [0.0; CORE_BANDS],
        }
    }

    /// One step of the network for one band.
    fn step(&mut self, band: usize, input: f64) -> f64 {
        let coefficients = &self.coefficients;
        let output_last = self.output_last[band];
        let second_last = self.second_last[band];
        let (output, second);
        if input < output_last {
            if output_last > second_last {
                let mut charged = output_last * coefficients[0] - second_last * coefficients[1];
                let falling =
                    (output_last * coefficients[2] - second_last * coefficients[3]).max(input);
                if charged > falling {
                    charged = falling;
                }
                output = falling;
                second = charged;
            } else {
                output = (output_last * coefficients[4]).max(input);
                second = output;
            }
        } else if (input - output_last).abs() < 1e-5 {
            output = input;
            second = if output > second_last {
                (second_last - input) * coefficients[5] + input
            } else {
                input
            };
        } else {
            output = input;
            second = (second_last - input) * coefficients[5] + input;
        }
        self.output_last[band] = output;
        self.second_last[band] = second;
        output
    }

    /// The decayed core loudness at `current`, running the network on the
    /// line from `current` to `next` in 24 inner steps.
    fn advance(
        &mut self,
        current: &[f64; CORE_BANDS],
        next: &[f64; CORE_BANDS],
    ) -> [f64; CORE_BANDS] {
        let mut output = [0.0; CORE_BANDS];
        for band in 0..CORE_BANDS {
            let delta = (next[band] - current[band]) / INNER_ITERATIONS as f64;
            let mut input = current[band];
            output[band] = self.step(band, input);
            for _ in 1..INNER_ITERATIONS {
                input += delta;
                self.step(band, input);
            }
        }
        output
    }

    /// The decayed core loudness at the last step, which has no next one.
    fn finish(&mut self, last: &[f64; CORE_BANDS]) -> [f64; CORE_BANDS] {
        let mut output = [0.0; CORE_BANDS];
        for band in 0..CORE_BANDS {
            output[band] = self.step(band, last[band]);
        }
        output
    }
}

/// Temporal weighting of the total loudness (ISO 532-1 6.5), at 2 kHz:
/// 0.47 × a 3.5 ms lowpass + 0.53 × a 70 ms lowpass, for how the loudness of
/// a short sound grows with its duration.
fn temporal_weighting(total_sone: &[f64]) -> Vec<f64> {
    let fast = interpolated_lowpass(total_sone, 3.5e-3);
    let slow = interpolated_lowpass(total_sone, 70e-3);
    fast.iter()
        .zip(&slow)
        .map(|(fast, slow)| 0.47 * fast + 0.53 * slow)
        .collect()
}

/// A first-order lowpass of time constant `time_constant_seconds` run 24
/// times per step on the line between steps, read at each step.
fn interpolated_lowpass(input: &[f64], time_constant_seconds: f64) -> Vec<f64> {
    let feedback =
        (-1.0 / (LEVEL_RATE as f64 * INNER_ITERATIONS as f64 * time_constant_seconds)).exp();
    let mut output = Vec::with_capacity(input.len());
    let mut state = 0.0;
    for (index, value) in input.iter().copied().enumerate() {
        state = (1.0 - feedback) * value + feedback * state;
        output.push(state);
        if let Some(next) = input.get(index + 1) {
            let delta = (next - value) / INNER_ITERATIONS as f64;
            let mut between = value;
            for _ in 1..INNER_ITERATIONS {
                between += delta;
                state = (1.0 - feedback) * between + feedback * state;
            }
        }
    }
    output
}
