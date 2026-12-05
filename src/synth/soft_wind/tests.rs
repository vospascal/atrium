use super::*;

#[test]
fn soft_wind_is_a_field_and_produces_audio() {
    let mut wind = SoftWindSource::new(Vec3::ZERO, 1.0, 5.0, 42);
    assert_eq!(wind.emitter_kind(), EmitterKind::Field);
    let energy: f32 = (0..48_000)
        .map(|_| wind.next_sample(48_000.0).powi(2))
        .sum();
    assert!(energy > 0.0);
}

#[test]
fn tuned_defaults_preserve_the_reference_derived_driver_layers() {
    let wind = SoftWindSource::new(Vec3::ZERO, 1.0, 5.0, 42);
    assert_eq!(wind.change_time_range(), (10.0, 24.0));
    assert_eq!(wind.gust_duration_range(), (0.8, 4.0));
    assert_eq!(wind.turbulence_time_range(), (0.05, 0.40));
    assert_eq!(wind.gust_strength, 0.25);
    assert_eq!(wind.turbulence_depth, 0.35);
    assert_eq!(wind.gust_brightness, 0.18);
    assert_eq!(wind.turbulence_brightness, 0.10);
}

#[test]
fn soft_wind_is_substantially_brighter_than_field_wind() {
    fn high_frequency_fraction(source: &mut dyn SoundSource) -> f32 {
        let sample_rate = 48_000.0;
        let mut highpass = OnePoleHP::new(2_000.0, sample_rate);
        let (mut total, mut high) = (0.0_f32, 0.0_f32);
        for _ in 0..192_000 {
            let sample = source.next_sample(sample_rate);
            total += sample * sample;
            let bright = highpass.process(sample);
            high += bright * bright;
        }
        high / total.max(f32::EPSILON)
    }

    let mut soft = SoftWindSource::new(Vec3::ZERO, 1.0, 5.0, 46);
    let mut field = super::super::field_wind::FieldWindSource::new(Vec3::ZERO, 1.0, 5.0, 46);
    let soft_bright = high_frequency_fraction(&mut soft);
    let field_bright = high_frequency_fraction(&mut field);
    assert!(
        soft_bright > field_bright * 4.0,
        "soft reference response should be much brighter: {soft_bright} vs {field_bright}"
    );
}

#[test]
fn zero_speed_range_is_true_calm() {
    let mut wind = SoftWindSource::new(Vec3::ZERO, 0.0, 0.0, 43);
    for _ in 0..48_000 {
        assert_eq!(wind.next_sample(48_000.0), 0.0);
    }
}

#[test]
fn graphics_tick_and_callback_chunking_do_not_change_audio() {
    fn render(chunk_size: usize) -> Vec<f32> {
        let sample_rate = 48_000.0;
        let mut wind = SoftWindSource::new(Vec3::ZERO, 1.0, 5.0, 99);
        let mut output = Vec::with_capacity(96_000);
        while output.len() < 96_000 {
            let frames = chunk_size.min(96_000 - output.len());
            wind.tick(frames as f32 / sample_rate);
            output.extend((0..frames).map(|_| wind.next_sample(sample_rate)));
        }
        output
    }

    assert_eq!(render(64), render(1024));
}

use crate::synth::test_support::{
    averaged_power_spectrum, band_density_db, band_power, mean, peak, render, root_mean_square,
};

/// "Relatively modest level movement". The explicit level term is the sum
/// of weather (+-0.9 dB), gust (0 to +3.4 dB) and eddy (+-0.58 dB at
/// default depth), but gusts also open the presence and air layers
/// (brightness scales them 5x), so half-second RMS windows swing about
/// 7.4 dB with the weather and gusts sped up 20x to fit a short test.
#[test]
fn level_movement_stays_within_a_few_decibels() {
    let mut wind = SoftWindSource::new(Vec3::ZERO, 2.0, 5.0, 12);
    wind.set_change_time_range(0.5, 1.0);
    wind.set_gust_duration_range(0.2, 0.6);
    let sample_rate = 16_000.0;
    let samples = render(60.0, sample_rate, |rate| wind.next_sample(rate));
    let window = sample_rate as usize / 2;
    let levels: Vec<f64> = samples
        .chunks_exact(window)
        .map(|chunk| 20.0 * root_mean_square(chunk).log10())
        .collect();
    let highest = levels.iter().cloned().fold(f64::MIN, f64::max);
    let lowest = levels.iter().cloned().fold(f64::MAX, f64::min);
    assert!(
        highest - lowest < 9.0,
        "level swing {:.1} dB",
        highest - lowest
    );
    assert!(
        highest - lowest > 1.0,
        "no movement at all: {:.1} dB",
        highest - lowest
    );
}

/// Most of the energy is above 2 kHz (reference: substantial 2-16 kHz
/// energy with a high, stable noise floor).
#[test]
fn energy_sits_in_the_upper_spectrum() {
    let mut wind = SoftWindSource::new(Vec3::ZERO, 3.0, 3.0, 5);
    let samples = render(12.0, 48_000.0, |rate| wind.next_sample(rate));
    let spectrum = averaged_power_spectrum(&samples);
    let above = band_power(&spectrum, 48_000.0, 2_000.0, 24_000.0);
    let total = band_power(&spectrum, 48_000.0, 20.0, 24_000.0);
    assert!(
        above / total > 0.5,
        "above 2 kHz holds only {:.2}",
        above / total
    );
    // The bright body is louder per Hz than the deliberately thin low
    // layer (low_gain 0.02).
    assert!(
        band_density_db(&spectrum, 48_000.0, 3_000.0, 6_000.0)
            > band_density_db(&spectrum, 48_000.0, 80.0, 160.0) + 1.0
    );
}

/// Faster airflow opens the high bands: brightness = 0.52 + 0.18
/// speed_norm + ..., so the HF-to-mid balance rises with speed.
#[test]
fn faster_wind_is_brighter() {
    let balance = |speed: f32| {
        let mut wind = SoftWindSource::new(Vec3::ZERO, speed, speed, 6);
        let samples = render(12.0, 48_000.0, |rate| wind.next_sample(rate));
        let spectrum = averaged_power_spectrum(&samples);
        band_density_db(&spectrum, 48_000.0, 5_000.0, 9_000.0)
            - band_density_db(&spectrum, 48_000.0, 500.0, 900.0)
    };
    assert!(balance(8.0) > balance(1.0) + 0.5);
}

#[test]
fn output_is_finite_zero_mean_and_inside_unity() {
    for (minimum, maximum) in [(1.0_f32, 5.0_f32), (5.0, 25.0)] {
        let mut wind = SoftWindSource::new(Vec3::ZERO, minimum, maximum, 7);
        let samples = render(20.0, 48_000.0, |rate| wind.next_sample(rate));
        assert!(samples.iter().all(|value| value.is_finite()));
        assert!(peak(&samples) < 1.0, "peak {}", peak(&samples));
        assert!(mean(&samples).abs() < 0.002, "DC {}", mean(&samples));
    }
}

/// Unlike field wind there is no speed-squared pressure law: the level is
/// flat-ish in airflow speed (a high, stable floor).
#[test]
fn level_is_nearly_independent_of_airflow_speed() {
    let level = |speed: f32| {
        let mut wind = SoftWindSource::new(Vec3::ZERO, speed, speed, 8);
        root_mean_square(&render(10.0, 24_000.0, |rate| wind.next_sample(rate)))
    };
    let ratio = level(10.0) / level(1.0);
    assert!(
        (0.8..2.0).contains(&ratio),
        "RMS ratio 10 vs 1 m/s is {ratio}"
    );
}

#[test]
fn mid_band_density_is_sample_rate_independent() {
    let density = |sample_rate: f32| {
        let mut wind = SoftWindSource::new(Vec3::ZERO, 3.0, 3.0, 73);
        let samples = render(10.0, sample_rate, |rate| wind.next_sample(rate));
        let spectrum = averaged_power_spectrum(&samples);
        (
            band_density_db(&spectrum, sample_rate, 300.0, 500.0),
            band_density_db(&spectrum, sample_rate, 700.0, 1_000.0),
        )
    };
    let reference = density(48_000.0);
    for sample_rate in [44_100.0, 96_000.0] {
        let (low, mid) = density(sample_rate);
        assert!(
            (low - reference.0).abs() < 1.0,
            "{sample_rate}: {low} vs {}",
            reference.0
        );
        assert!(
            (mid - reference.1).abs() < 1.0,
            "{sample_rate}: {mid} vs {}",
            reference.1
        );
    }
}

#[test]
fn same_seed_is_bit_identical_and_other_seeds_differ() {
    let run = |seed: u64| {
        let mut wind = SoftWindSource::new(Vec3::ZERO, 1.0, 6.0, seed);
        render(0.5, 48_000.0, |rate| wind.next_sample(rate))
    };
    assert_eq!(run(5), run(5));
    assert_ne!(run(5), run(6));
}

#[test]
fn parameters_are_clamped_and_routed() {
    let mut wind = SoftWindSource::new(Vec3::ZERO, -1.0, 80.0, 1);
    assert_eq!((wind.min_speed, wind.max_speed), (0.0, 25.0));
    wind.set_speed_range(9.0, 3.0);
    assert_eq!((wind.min_speed, wind.max_speed), (3.0, 9.0));
    wind.set_synth_param(SynthParam::GustBrightness, 3.0);
    assert_eq!(wind.gust_brightness, 1.0);
    wind.set_synth_param(SynthParam::TurbulenceDepth, -3.0);
    assert_eq!(wind.turbulence_depth, 0.0);
    wind.set_synth_param(SynthParam::PresenceGain, 0.5);
    assert_eq!(wind.presence_gain, 0.5);
    wind.set_synth_param(SynthParam::MasterGain, 5.0);
    assert_eq!(wind.master_gain, 2.0);
}

/// `seconds` of the six stems of a soft wind at `sample_rate`, one vector
/// per layer, as the engine reads them.
fn render_stems(wind: &mut SoftWindSource, seconds: f32, sample_rate: f32) -> Vec<Vec<f32>> {
    let mut mix = LayerMix::untouched();
    let mut stems = [0.0_f32; MOST_LAYERS];
    let mut layers = vec![Vec::new(); LAYERS];
    for _ in 0..(seconds * sample_rate) as usize {
        assert!(wind.next_stems(sample_rate, &mut mix, &mut stems));
        for (layer, samples) in layers.iter_mut().enumerate() {
            samples.push(stems[layer]);
        }
    }
    layers
}

/// The mean square of each 50 ms window, after the first five seconds (the
/// filters start from silence and the weather from an arbitrary point).
fn window_powers(samples: &[f32], sample_rate: f32) -> Vec<f64> {
    samples[(5.0 * sample_rate) as usize..]
        .chunks_exact((0.05 * sample_rate) as usize)
        .map(|window| {
            window
                .iter()
                .map(|&value| (value as f64).powi(2))
                .sum::<f64>()
                / window.len() as f64
        })
        .collect()
}

fn correlation(first: &[f64], second: &[f64]) -> f64 {
    let count = first.len() as f64;
    let mean_first = first.iter().sum::<f64>() / count;
    let mean_second = second.iter().sum::<f64>() / count;
    let covariance: f64 = first
        .iter()
        .zip(second)
        .map(|(a, b)| (a - mean_first) * (b - mean_second))
        .sum();
    let variance_first: f64 = first.iter().map(|a| (a - mean_first).powi(2)).sum();
    let variance_second: f64 = second.iter().map(|b| (b - mean_second).powi(2)).sum();
    covariance / (variance_first * variance_second).sqrt()
}

/// One gust moves everything: the 50 ms envelopes of the body and the
/// presence layers, two independent noises, rise and fall together. With the
/// shared gust off, and the weather driver's own gusts, eddies and brightness
/// off too (they move every layer together as well), only the slow weather
/// level is left, and the comparison is of how the levels change from one
/// window to the next, which that slow level does not touch.
#[test]
fn layer_envelopes_correlate_under_the_shared_gust() {
    let sample_rate = 16_000.0;
    let correlate = |depth: f32| {
        let mut wind = SoftWindSource::new(Vec3::ZERO, 3.0, 3.0, 21);
        wind.shared_gust_depth = depth;
        wind.set_behaviour(crate::synth::wind_behaviour::WindBehaviour {
            rest: (1.0e6, 1.0e6),
            events: Vec::new(),
        });
        wind.turbulence_depth = 0.0;
        wind.gust_brightness = 0.0;
        wind.turbulence_brightness = 0.0;
        let layers = render_stems(&mut wind, 120.0, sample_rate);
        // Compare the changes from one window to the next: the slow weather
        // moves every layer's level together and would hide the rest.
        let changes = |samples: &[f32]| -> Vec<f64> {
            let powers = window_powers(samples, sample_rate);
            powers.windows(2).map(|pair| pair[1] - pair[0]).collect()
        };
        correlation(&changes(&layers[1]), &changes(&layers[3]))
    };
    let shared = correlate(1.0);
    let alone = correlate(0.0);
    assert!(
        shared > 0.4,
        "correlation under the shared gust {shared:.2}"
    );
    assert!(
        alone.abs() < 0.15,
        "independent noises correlate {alone:.2}"
    );
}

/// The low rumble is skewed positive: it spends most of the time low and the
/// gust pushes it up (the reference's 35-87 Hz envelopes measure +0.2 to
/// +0.25). The 50 ms level of a noise band 75 Hz wide is skewed a little by
/// itself (skewness 0.84 measured); the gust adds to that (1.17).
#[test]
fn the_rumble_is_skewed_positive_under_the_gust() {
    let skew = |depth: f32| {
        let sample_rate = 8_000.0;
        let mut wind = SoftWindSource::new(Vec3::ZERO, 3.0, 3.0, 22);
        wind.shared_gust_depth = depth;
        let layers = render_stems(&mut wind, 240.0, sample_rate);
        let powers: Vec<f64> = window_powers(&layers[0], sample_rate)
            .iter()
            .map(|power| power.sqrt())
            .collect();
        let count = powers.len() as f64;
        let mean = powers.iter().sum::<f64>() / count;
        let variance = powers.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / count;
        let third = powers.iter().map(|v| (v - mean).powi(3)).sum::<f64>() / count;
        third / variance.powf(1.5)
    };
    let gusty = skew(1.0);
    let steady = skew(0.0);
    assert!(gusty > 0.3, "gusty skewness {gusty:.2}");
    assert!(gusty > steady + 0.2, "gusty {gusty:.2}, steady {steady:.2}");
}

/// The sixth layer is the rustle, and the stems sum to the whole: one source
/// read as stems, the other as a mix, make the same samples.
#[test]
fn six_layers_and_their_stems_sum_to_the_whole() {
    let mut whole = SoftWindSource::new(Vec3::ZERO, 1.0, 6.0, 31);
    let mut stemmed = whole.clone();
    assert_eq!(whole.layer_count(), 6);
    assert!(whole.layers_separable());
    let mut mix = LayerMix::untouched();
    let mut stems = [0.0_f32; MOST_LAYERS];
    let mut rustle_heard = false;
    for _ in 0..96_000 {
        let expected = whole.next_sample(48_000.0);
        assert!(stemmed.next_stems(48_000.0, &mut mix, &mut stems));
        let sum: f32 = stems[..LAYERS].iter().sum();
        assert!(
            (sum - expected).abs() <= 1e-6 + 1e-5 * expected.abs(),
            "{sum} against {expected}"
        );
        rustle_heard |= stems[5] != 0.0;
    }
    assert!(rustle_heard, "the rustle layer is silent");
}

/// A clone is the whole state: played on, it makes the samples the original
/// makes, rustle grains and gust included.
#[test]
fn a_clone_plays_on_identically() {
    let mut wind = SoftWindSource::new(Vec3::ZERO, 1.0, 6.0, 32);
    for _ in 0..30_000 {
        wind.next_sample(48_000.0);
    }
    let mut clone = wind.clone();
    for _ in 0..96_000 {
        assert_eq!(wind.next_sample(48_000.0), clone.next_sample(48_000.0));
    }
}
