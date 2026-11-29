//! Each model against the values its standard gives: ISO 532-1's Annex B
//! test cases (the third-octave spectrum of B.2, the stationary signals of
//! B.3, the tone pulses of B.4) and its 1 kHz anchors, DIN 45692's reference
//! sound, and Zwicker's critical-band table.

use super::loudness::{self, core_loudness, specific_loudness, third_octave_levels, BARK_STEPS};
use super::sharpness::sharpness_acum;
use super::{bark_to_hertz, heard, Heard};
use crate::signal::{Settings, Signal};
use crate::test_signals::Noise;
use realfft::num_complex::Complex;
use realfft::RealFftPlanner;

const RATE: u32 = 48_000;
/// The calibration of the `heard` tests: an RMS of 1.0 is 100 dB SPL.
const FULL_SCALE_DB_SPL: f64 = 100.0;

/// The RMS pressure of `level_db_spl`, Pa.
fn pascal(level_db_spl: f64) -> f64 {
    20e-6 * 10f64.powf(level_db_spl / 20.0)
}

/// `seconds` of a sine at `frequency` Hz whose RMS is `level_db_spl`, Pa.
fn sine(frequency: f64, level_db_spl: f64, seconds: f64, sample_rate: u32) -> Vec<f64> {
    let amplitude = pascal(level_db_spl) * std::f64::consts::SQRT_2;
    (0..(seconds * sample_rate as f64).round() as usize)
        .map(|index| {
            amplitude
                * (std::f64::consts::TAU * frequency * index as f64 / sample_rate as f64).sin()
        })
        .collect()
}

/// `seconds` of Gaussian noise whose spectrum's amplitude is `shape(frequency)`,
/// built bin by bin (so it is periodic in its length) and not yet scaled.
fn shaped_noise(seconds: f64, sample_rate: u32, seed: u64, shape: impl Fn(f64) -> f64) -> Vec<f64> {
    let length = (seconds * sample_rate as f64).round() as usize;
    let mut noise = Noise::new(seed);
    let mut planner = RealFftPlanner::<f64>::new();
    let inverse = planner.plan_fft_inverse(length);
    let mut bins = inverse.make_input_vec();
    let spacing = sample_rate as f64 / length as f64;
    for (index, bin) in bins.iter_mut().enumerate().skip(1) {
        *bin = Complex::new(noise.gaussian(), noise.gaussian()) * shape(index as f64 * spacing);
    }
    let last = bins.len() - 1;
    bins[last].im = 0.0;
    let mut samples = inverse.make_output_vec();
    inverse.process(&mut bins, &mut samples).expect("real ends");
    samples
}

/// The mean square of `samples` between `low` and `high` Hz, Pa².
fn power_between(samples: &[f64], sample_rate: u32, low: f64, high: f64) -> f64 {
    let mut planner = RealFftPlanner::<f64>::new();
    let forward = planner.plan_fft_forward(samples.len());
    let mut input = samples.to_vec();
    let mut bins = forward.make_output_vec();
    forward.process(&mut input, &mut bins).expect("own buffers");
    let spacing = sample_rate as f64 / samples.len() as f64;
    let sum: f64 = bins
        .iter()
        .enumerate()
        .filter(|(index, _)| (low..high).contains(&(*index as f64 * spacing)))
        .map(|(_, bin)| 2.0 * bin.norm_sqr())
        .sum();
    sum / (samples.len() as f64).powi(2)
}

/// `samples` scaled so their power between `low` and `high` Hz is
/// `level_db_spl`.
fn scaled_to(
    samples: Vec<f64>,
    sample_rate: u32,
    low: f64,
    high: f64,
    level_db_spl: f64,
) -> Vec<f64> {
    let scale = pascal(level_db_spl) / power_between(&samples, sample_rate, low, high).sqrt();
    samples.into_iter().map(|sample| sample * scale).collect()
}

/// Noise flat from `low` to `high` Hz and nothing outside, `level_db_spl`.
fn band_noise(low: f64, high: f64, level_db_spl: f64, seconds: f64, sample_rate: u32) -> Vec<f64> {
    let noise = shaped_noise(seconds, sample_rate, 7, |frequency| {
        if (low..high).contains(&frequency) {
            1.0
        } else {
            0.0
        }
    });
    scaled_to(noise, sample_rate, low, high, level_db_spl)
}

/// ISO 532-1 Annex B.3's pink noise (test signal 5): 1/f from 0.15 Hz to
/// the 24 kHz its 48 kHz file ends at, 60 dB SPL in all, of which
/// 55.77 dB SPL lies between 100 Hz and 10 kHz (measured from the
/// standard's file). This one is scaled to the same 55.77 dB there, which
/// fixes every band's level that loudness hears, and also ends at 24 kHz at
/// any rate, so 96 kHz hears the same sound.
fn annex_pink_noise(seconds: f64, sample_rate: u32) -> Vec<f64> {
    let noise = shaped_noise(seconds, sample_rate, 11, |frequency| {
        if frequency < 24_000.0 {
            1.0 / frequency.sqrt()
        } else {
            0.0
        }
    });
    scaled_to(noise, sample_rate, 100.0, 10_000.0, 55.77)
}

/// The steady loudness of a stationary sound: the median of the second
/// half of the 2 ms values, sone.
fn steady_sone(pressure_pascal: &[f64], sample_rate: u32) -> f64 {
    let loudness = loudness::loudness(pressure_pascal, sample_rate, |_| {});
    let values = &loudness.over_time_sone;
    crate::statistics::quantile(&values[values.len() / 2..], 0.5).expect("a steady part")
}

/// ISO 532-1's stationary method on a signal, as the time-varying chain's
/// filters see it: each band's intensity averaged after the first 0.2 s,
/// then core loudness and slopes without the temporal blocks.
fn stationary_sone(pressure_pascal: &[f64], sample_rate: u32) -> f64 {
    let levels = third_octave_levels(pressure_pascal, sample_rate);
    let skip = 400; // 0.2 s of 0.5 ms steps
    let mut mean_levels = [0.0; 28];
    for (band, mean_level) in mean_levels.iter_mut().enumerate() {
        let intensity = levels[skip..]
            .iter()
            .map(|step| 10f64.powf(step[band] / 10.0))
            .sum::<f64>()
            / (levels.len() - skip) as f64;
        *mean_level = 10.0 * intensity.log10();
    }
    specific_loudness(&core_loudness(&mean_levels)).1
}

fn within(measured: f64, expected: f64, tolerance: f64) -> bool {
    (measured / expected - 1.0).abs() <= tolerance
}

/// ISO 532-1's anchor: 1 kHz at 40 dB is 1 sone (measured 1.0005, the
/// steady part of the time-varying result).
#[test]
fn one_kilohertz_at_40_db_is_one_sone_within_5_percent() {
    let loudness = steady_sone(&sine(1000.0, 40.0, 2.0, RATE), RATE);
    assert!(within(loudness, 1.0, 0.05), "{loudness} sone");
}

/// Near 1 kHz loudness doubles every 10 dB (measured 4.019 and 16.27).
#[test]
fn one_kilohertz_doubles_every_10_db_four_sone_at_60_sixteen_at_80() {
    let at_60 = steady_sone(&sine(1000.0, 60.0, 2.0, RATE), RATE);
    let at_80 = steady_sone(&sine(1000.0, 80.0, 2.0, RATE), RATE);
    assert!(within(at_60, 4.0, 0.05), "{at_60} sone at 60 dB");
    assert!(within(at_80, 16.0, 0.05), "{at_80} sone at 80 dB");
}

/// Annex B.2, test signal 1: 28 third-octave levels, stationary, free
/// field. The standard's result: 83.2957 sone, and the specific loudness
/// pattern tabulated in 0.1 Bark steps (a sample of it here).
#[test]
fn annex_b2_third_octave_spectrum_is_83_3_sone_with_the_published_pattern() {
    let levels = [
        -60.0, -60.0, 78.0, 79.0, 89.0, 72.0, 80.0, 89.0, 75.0, 87.0, 85.0, 79.0, 86.0, 80.0, 71.0,
        70.0, 72.0, 71.0, 72.0, 74.0, 69.0, 65.0, 67.0, 77.0, 68.0, 58.0, 45.0, 30.0,
    ];
    let (specific, total) = specific_loudness(&core_loudness(&levels));
    assert!((total - 83.2957).abs() < 0.001, "{total} sone");
    let published = [
        (0.1, 5.3272),
        (1.0, 7.3877),
        (2.9, 7.2802),
        (3.5, 5.7251),
        (4.5, 6.2129),
        (6.6, 2.9915),
        (9.3, 2.4134),
        (13.9, 2.9570),
        (15.5, 2.2810),
        (19.4, 4.2334),
        (21.2, 2.0920),
        (23.0, 0.8047),
        (24.0, 0.4015),
    ];
    for (bark, expected) in published {
        let index = (bark * 10.0f64).round() as usize - 1;
        assert!(
            (specific[index] - expected).abs() < 0.0001,
            "{} sone/Bark at {bark} Bark, published {expected}",
            specific[index]
        );
    }
}

/// Annex B.3, test signals 2 to 5, stationary method: 250 Hz at 80 dB
/// 14.6545 sone, 1 kHz at 60 dB 4.0192, 4 kHz at 40 dB 1.5494, pink noise
/// at 60 dB 10.4978. The standard allows 5 %; measured 14.654, 4.019,
/// 1.556 and 10.506, all within 0.5 %, so 1 % is asserted.
#[test]
fn annex_b3_stationary_signals_give_the_published_loudness() {
    let cases = [
        ("250 Hz, 80 dB", sine(250.0, 80.0, 1.0, RATE), 14.6545),
        ("1 kHz, 60 dB", sine(1000.0, 60.0, 1.0, RATE), 4.0192),
        ("4 kHz, 40 dB", sine(4000.0, 40.0, 1.0, RATE), 1.5494),
        ("pink noise, 60 dB", annex_pink_noise(2.0, RATE), 10.4978),
    ];
    for (name, pressure, expected) in cases {
        let loudness = stationary_sone(&pressure, RATE);
        assert!(
            within(loudness, expected, 0.01),
            "{name}: {loudness} sone, published {expected}"
        );
    }
}

/// A 1 kHz tone pulse at 70 dB as Annex B.4 builds it: Gaussian edges
/// (σ = 1.19 ms, measured from the standard's files) around a flat top
/// 1.65 ms shorter than the nominal duration, 10 ms of silence before and
/// 300 ms after.
fn tone_pulse(nominal_seconds: f64) -> Vec<f64> {
    let deviation = 1.19e-3;
    let edge = 4.3e-3;
    let flat = nominal_seconds - 1.65e-3;
    let start = 10e-3 + edge;
    let amplitude = pascal(70.0) * std::f64::consts::SQRT_2;
    let total = start + flat + edge + 0.3;
    (0..(total * RATE as f64) as usize)
        .map(|index| {
            let time = index as f64 / RATE as f64;
            let outside = if time < start {
                start - time
            } else {
                (time - start - flat).max(0.0)
            };
            let envelope = if outside > edge {
                0.0
            } else {
                (-0.5 * (outside / deviation).powi(2)).exp()
            };
            amplitude * envelope * (std::f64::consts::TAU * 1000.0 * (time - start)).sin()
        })
        .collect()
}

/// Annex B.4, test signals 10 to 12: the maximum loudness of 1 kHz tone
/// pulses at 70 dB, 10 ms 4.2998 sone, 50 ms 5.9746, 500 ms 8.0772. These
/// test the temporal blocks: a 10 ms pulse is heard at half the loudness
/// of a long one. The standard allows 5 %; measured 4.328, 5.992 and 8.080,
/// within 0.7 % (the pulses are rebuilt, not the standard's files), so 1 %
/// is asserted.
#[test]
fn annex_b4_tone_pulses_reach_the_published_maxima() {
    for (seconds, expected) in [(0.010, 4.2998), (0.050, 5.9746), (0.500, 8.0772)] {
        let loudness = loudness::loudness(&tone_pulse(seconds), RATE, |_| {});
        let maximum = loudness.over_time_sone.iter().cloned().fold(0.0, f64::max);
        assert!(
            within(maximum, expected, 0.01),
            "{} ms: {maximum} sone, published {expected}",
            seconds * 1000.0
        );
    }
}

/// The median sharpness of a steady sound's patterns, acum.
fn sharpness_of(pressure_pascal: &[f64]) -> f64 {
    let mut values = Vec::new();
    loudness::loudness(pressure_pascal, RATE, |pattern| {
        values.extend(sharpness_acum(pattern));
    });
    crate::statistics::quantile(&values[values.len() / 2..], 0.5).expect("loud enough")
}

/// DIN 45692's reference: narrow-band noise at 1 kHz, narrower than a
/// critical band (here 920–1080 Hz), 60 dB, is 1.00 acum (measured 1.024).
#[test]
fn din_reference_narrow_noise_at_1_khz_60_db_is_one_acum_within_5_percent() {
    let sharpness = sharpness_of(&band_noise(920.0, 1080.0, 60.0, 2.0, RATE));
    assert!(within(sharpness, 1.0, 0.05), "{sharpness} acum");
}

/// One critical band of noise at 60 dB centred on 250 Hz, 1 kHz and 4 kHz:
/// the higher, the sharper (measured 0.375, 1.024 and 2.849 acum).
#[test]
fn sharpness_rises_with_centre_frequency_250_1000_4000_hz() {
    let low = sharpness_of(&band_noise(200.0, 300.0, 60.0, 1.5, RATE));
    let middle = sharpness_of(&band_noise(920.0, 1080.0, 60.0, 1.5, RATE));
    let high = sharpness_of(&band_noise(3700.0, 4400.0, 60.0, 1.5, RATE));
    assert!(
        low < middle && middle < high,
        "{low}, {middle}, {high} acum"
    );
}

#[test]
fn silence_is_no_loudness_and_no_sharpness() {
    let mut patterns = 0;
    let loudness = loudness::loudness(&vec![0.0; RATE as usize / 2], RATE, |pattern| {
        patterns += 1;
        assert_eq!(sharpness_acum(pattern), None);
    });
    assert_eq!(patterns, 250);
    assert_eq!(loudness.over_time_sone.len(), 250);
    assert!(loudness.over_time_sone.iter().all(|value| *value == 0.0));
    assert_eq!(loudness.specific_mean.len(), BARK_STEPS);
}

/// The same tone and pink noise at 44.1 and 96 kHz, resampled to 48 kHz,
/// read within 0.1 % of 48 kHz (measured: within 0.002 %).
#[test]
fn other_rates_agree_with_48_khz_within_a_tenth_of_a_percent() {
    let tone_48 = steady_sone(&sine(1000.0, 60.0, 1.5, RATE), RATE);
    let pink_48 = stationary_sone(&annex_pink_noise(1.5, RATE), RATE);
    for rate in [44_100, 96_000] {
        let tone = steady_sone(&sine(1000.0, 60.0, 1.5, rate), rate);
        let pink = stationary_sone(&annex_pink_noise(1.5, rate), rate);
        assert!(
            within(tone, tone_48, 0.001),
            "{rate} Hz: tone {tone} sone, {tone_48} at 48 kHz"
        );
        assert!(
            within(pink, pink_48, 0.001),
            "{rate} Hz: pink {pink} sone, {pink_48} at 48 kHz"
        );
    }
}

fn mono(samples: &[f32]) -> Signal<'_> {
    Signal {
        interleaved: samples,
        channels: 1,
        sample_rate: RATE,
        channel_names: Vec::new(),
    }
}

fn calibrated() -> Settings {
    Settings {
        full_scale_db_spl: Some(FULL_SCALE_DB_SPL),
    }
}

/// `pressure_pascal` as samples under [`calibrated`].
fn samples(pressure_pascal: &[f64]) -> Vec<f32> {
    let scale = pascal(FULL_SCALE_DB_SPL);
    pressure_pascal
        .iter()
        .map(|pressure| (pressure / scale) as f32)
        .collect()
}

#[test]
fn unknown_calibration_and_speaker_feeds_give_nothing() {
    let tone = samples(&sine(1000.0, 60.0, 0.5, RATE));
    assert_eq!(heard(&mono(&tone), &Settings::default()), None);
    let six = vec![0.0f32; 6 * 4800];
    let feeds = Signal {
        interleaved: &six,
        channels: 6,
        sample_rate: RATE,
        channel_names: Vec::new(),
    };
    assert_eq!(heard(&feeds, &calibrated()), None);
}

#[test]
fn two_identical_ears_are_the_one_channel_result() {
    let tone = samples(&sine(1000.0, 60.0, 1.0, RATE));
    let single = heard(&mono(&tone), &calibrated()).expect("calibrated mono");
    let both = crate::test_signals::interleave(&[&tone, &tone]);
    let ears = heard(
        &Signal {
            interleaved: &both,
            channels: 2,
            sample_rate: RATE,
            channel_names: Vec::new(),
        },
        &calibrated(),
    )
    .expect("calibrated ears");
    assert_eq!(single.combination, "single");
    assert_eq!(ears.combination, "ears_mean");
    assert_eq!(
        Heard {
            combination: "single".into(),
            ..ears
        },
        single
    );
    assert!(within(single.loudness_n50_sone, 4.0, 0.05));
    assert_eq!(single.specific_loudness.len(), BARK_STEPS);
}

/// Zwicker's table: the band edges at whole Bark and centres at half Bark
/// come back exactly, 1 kHz is 8.5 Bark, and the scale stays within
/// a quarter Bark of Zwicker and Terhardt's (1980) formula for it,
/// z = 13·atan(0.76·f/kHz) + 3.5·atan((f/7.5 kHz)²).
#[test]
fn bark_to_hertz_follows_zwickers_critical_band_table() {
    for (bark, hertz) in [
        (0.0, 0.0),
        (1.0, 100.0),
        (5.0, 510.0),
        (8.5, 1000.0),
        (9.0, 1080.0),
    ] {
        assert_eq!(bark_to_hertz(bark), hertz);
    }
    assert_eq!(bark_to_hertz(15.0), 2700.0);
    assert_eq!(bark_to_hertz(24.0), 15500.0);
    assert_eq!(bark_to_hertz(30.0), 15500.0);
    let formula =
        |hertz: f64| 13.0 * (0.76 * hertz / 1000.0).atan() + 3.5 * (hertz / 7500.0).powi(2).atan();
    for tenth in 1..=235 {
        let bark = tenth as f64 / 10.0;
        let error = formula(bark_to_hertz(bark)) - bark;
        assert!(
            error.abs() < 0.25,
            "{bark} Bark: formula gives {}",
            bark + error
        );
    }
}
