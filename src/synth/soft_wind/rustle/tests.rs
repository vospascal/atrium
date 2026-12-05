use super::*;
use crate::synth::soft_wind::{rustle_rate, rustle_strength};
use crate::synth::test_support::{averaged_power_spectrum, band_density_db, band_power, render};

/// Count the grains that start while `seconds` of rustle play at
/// `grains_per_second`: a grain is a jump of the summed envelope above its
/// decay.
fn count_grains(seed: u64, grains_per_second: f32, seconds: f32) -> usize {
    let sample_rate = 48_000.0;
    let mut rustle = Rustle::new(seed);
    rustle.retune(sample_rate);
    let mut grains = 0;
    for _ in 0..(seconds * sample_rate) as usize {
        let decayed = rustle.envelope * rustle.decay;
        rustle.next(grains_per_second, 1.0);
        if rustle.envelope > decayed + 1e-6 {
            grains += 1;
        }
    }
    grains
}

/// Grains arrive as a Poisson process at the rate asked for: 100 a second
/// for 20 s is 2,000 +- 45 (one standard deviation), 5 a second is 100 +- 10.
#[test]
fn grains_arrive_at_the_rate_asked_for() {
    let dense = count_grains(1, 100.0, 20.0);
    assert!((1_850..=2_150).contains(&dense), "{dense} grains of 2000");
    let sparse = count_grains(2, 5.0, 20.0);
    assert!((60..=140).contains(&sparse), "{sparse} grains of 100");
}

/// The soft wind's own rate law: in a strong gust (0.9) grains come at
/// 4 + 146 * 0.9^3 = 110 a second, in a weak one (0.2) at
/// 4 + 146 * 0.2^3 = 5.2 a second: twenty-one times as many.
#[test]
fn rustle_grains_are_many_in_a_strong_gust_and_few_in_a_weak_one() {
    assert!((rustle_rate(0.9) - 110.4).abs() < 0.1);
    assert!((rustle_rate(0.2) - 5.168).abs() < 0.01);
    let strong = count_grains(3, rustle_rate(0.9), 20.0);
    let weak = count_grains(3, rustle_rate(0.2), 20.0);
    assert!(
        strong > 15 * weak,
        "{strong} grains in a strong gust against {weak} in a weak one"
    );
    // Louder as well: the average grain is 0.25 + 0.75 g^2 as strong.
    assert!((rustle_strength(0.0) - 0.25).abs() < 1e-6);
    assert!((rustle_strength(1.0) - 1.0).abs() < 1e-6);
}

/// The grains are noise from 3 to about 7 kHz (one-pole edges, so skirts):
/// next to nothing under 1 kHz, most of the energy between 3 and 10 kHz.
#[test]
fn grains_are_a_band_of_noise_above_3_khz() {
    let mut rustle = Rustle::new(4);
    rustle.retune(48_000.0);
    let samples = render(20.0, 48_000.0, |_| rustle.next(100.0, 1.0));
    let spectrum = averaged_power_spectrum(&samples);
    let total = band_power(&spectrum, 48_000.0, 20.0, 24_000.0);
    let below = band_power(&spectrum, 48_000.0, 20.0, 1_000.0);
    let inside = band_power(&spectrum, 48_000.0, 3_000.0, 10_000.0);
    assert!(below / total < 0.02, "{:.3} under 1 kHz", below / total);
    assert!(inside / total > 0.55, "{:.2} in 3-10 kHz", inside / total);
}

/// Sparse grains are kurtotic: at 5 a second the samples are far from
/// Gaussian (kurtosis 3), and at 3,000 a second, some 18 grains overlapping
/// at any moment, they approach it.
#[test]
fn sparse_grains_are_kurtotic_and_dense_ones_are_not() {
    let kurtosis = |grains_per_second: f32| {
        let mut rustle = Rustle::new(5);
        rustle.retune(48_000.0);
        let samples = render(20.0, 48_000.0, |_| rustle.next(grains_per_second, 1.0));
        let count = samples.len() as f64;
        let mean = samples.iter().map(|&value| value as f64).sum::<f64>() / count;
        let variance = samples
            .iter()
            .map(|&value| (value as f64 - mean).powi(2))
            .sum::<f64>()
            / count;
        let fourth = samples
            .iter()
            .map(|&value| (value as f64 - mean).powi(4))
            .sum::<f64>()
            / count;
        fourth / variance.powi(2)
    };
    assert!(kurtosis(5.0) > 8.0, "sparse: {}", kurtosis(5.0));
    assert!(kurtosis(3_000.0) < 4.5, "dense: {}", kurtosis(3_000.0));
}

/// Grain density per Hz is the same at every host rate (grains per second,
/// decay and attack in seconds, noise scaled for its density).
#[test]
fn grain_band_density_is_sample_rate_independent() {
    let density = |sample_rate: f32| {
        let mut rustle = Rustle::new(6);
        rustle.retune(sample_rate);
        let samples = render(30.0, sample_rate, |_| rustle.next(100.0, 1.0));
        let spectrum = averaged_power_spectrum(&samples);
        band_density_db(&spectrum, sample_rate, 4_000.0, 6_000.0)
    };
    let reference = density(48_000.0);
    for sample_rate in [44_100.0, 96_000.0] {
        let measured = density(sample_rate);
        assert!(
            (measured - reference).abs() < 1.0,
            "{sample_rate}: {measured} dB against {reference} dB"
        );
    }
}

#[test]
fn same_seed_same_grains_and_a_clone_plays_on_identically() {
    let play = |rustle: &mut Rustle, samples: usize| -> Vec<f32> {
        (0..samples).map(|_| rustle.next(60.0, 0.5)).collect()
    };
    let mut first = Rustle::new(7);
    let mut second = Rustle::new(7);
    first.retune(48_000.0);
    second.retune(48_000.0);
    assert_eq!(play(&mut first, 20_000), play(&mut second, 20_000));
    let mut clone = first.clone();
    assert_eq!(play(&mut first, 20_000), play(&mut clone, 20_000));
    let mut other = Rustle::new(8);
    other.retune(48_000.0);
    assert_ne!(play(&mut second, 2_000), play(&mut other, 2_000));
}
