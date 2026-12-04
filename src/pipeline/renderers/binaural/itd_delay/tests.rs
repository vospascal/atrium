use super::*;

/// The output of a line delaying by `delay_samples` for a unit impulse, as
/// many samples as `length`.
fn impulse_response(delay_samples: f32, length: usize) -> Vec<f32> {
    let mut line = ItdDelay::new(delay_samples);
    (0..length)
        .map(|index| line.process(if index == 0 { 1.0 } else { 0.0 }))
        .collect()
}

/// A whole-sample delay is a plain delay: the kernel for fraction zero is
/// a single one.
#[test]
fn a_whole_delay_moves_an_impulse_exactly() {
    let output = impulse_response(10.0, 32);
    for (index, value) in output.iter().enumerate() {
        let expected = if index == 10 { 1.0 } else { 0.0 };
        assert!((value - expected).abs() < 1e-6, "sample {index}: {value}");
    }
}

/// The level of `response` at `frequency` Hz, and how far its phase is
/// from that of a delay of `delay` samples, as a delay in samples (so
/// that a delay longer than a period is not a wrapped phase), by direct
/// transform.
fn at_frequency(response: &[f32], frequency: f32, sample_rate: f32, delay: f32) -> (f32, f32) {
    let omega = std::f64::consts::TAU * frequency as f64 / sample_rate as f64;
    let (mut real, mut imaginary) = (0.0f64, 0.0f64);
    for (index, value) in response.iter().enumerate() {
        real += *value as f64 * (omega * index as f64).cos();
        imaginary -= *value as f64 * (omega * index as f64).sin();
    }
    let level_db = 10.0 * (real * real + imaginary * imaginary).log10();
    // The transform times the inverse of the wanted delay: a real number if
    // the delay is the one given.
    let (cos, sin) = ((omega * delay as f64).cos(), (omega * delay as f64).sin());
    let residual = (imaginary * cos + real * sin).atan2(real * cos - imaginary * sin);
    (level_db as f32, (-residual / omega) as f32)
}

/// Half a sample off a whole number is the worst case for an interpolator,
/// and the case a two-sample average spoils: it would take 1.25 dB from 8 kHz
/// and 6 dB from 16 kHz at 48 kHz (|cos(ω/2)|). The windowed sinc stays within
/// 0.05 dB to 16 kHz, whatever the fraction, and delays every frequency by
/// the delay asked for.
#[test]
fn a_fractional_delay_keeps_the_treble_and_the_delay() {
    let sample_rate = 48_000.0;
    for delay in [20.5, 20.25, 33.8, 61.1] {
        let response = impulse_response(delay, 128);
        for frequency in [500.0, 2000.0, 4000.0, 8000.0, 12_500.0, 16_000.0] {
            let (level_db, delay_error) = at_frequency(&response, frequency, sample_rate, delay);
            assert!(
                level_db.abs() < 0.05,
                "delay {delay}, {frequency} Hz: {level_db:.3} dB"
            );
            assert!(
                delay_error.abs() < 0.01,
                "delay {delay}, {frequency} Hz: off by {delay_error:.4} samples"
            );
        }
    }
}

/// A sinusoid delayed by a fractional delay is the sinusoid at the later
/// time.
#[test]
fn a_sinusoid_is_delayed_by_the_fractional_delay() {
    let delay = 12.37f32;
    let omega = std::f32::consts::TAU * 3000.0 / 48_000.0;
    let mut line = ItdDelay::new(delay);
    for index in 0..400 {
        let output = line.process((omega * index as f32).sin());
        if index > 40 {
            let expected = (omega * (index as f32 - delay)).sin();
            assert!(
                (output - expected).abs() < 3e-3,
                "sample {index}: {output} against {expected}"
            );
        }
    }
}

/// A step of the target is a one-pole of coefficient 0.01 per sample: after
/// 100 samples it has covered 1 − 0.99¹⁰⁰ = 63.4 %, a time constant of about
/// 100 samples (2.1 ms at 48 kHz).
#[test]
fn the_delay_glides_with_a_hundred_sample_time_constant() {
    let mut line = ItdDelay::new(MINIMUM_DELAY_SAMPLES);
    line.set_target(MINIMUM_DELAY_SAMPLES + 10.0);
    for _ in 0..100 {
        line.process(0.0);
    }
    let expected = MINIMUM_DELAY_SAMPLES + 10.0 * (1.0 - 0.99f32.powi(100));
    assert!((line.delay_samples - expected).abs() < 1e-3);
}

/// What the line cannot give is not asked of it: a delay beyond either end
/// of its range is the end, and the impulse comes out there, never earlier
/// (a read ahead of the newest sample would be silence or a wrapped old
/// sample) and never wrapped past the ring.
#[test]
fn delays_beyond_the_range_are_held_at_its_ends() {
    let too_long = impulse_response(10_000.0, DELAY_BUF_SIZE + 8);
    let peak = too_long
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
        .unwrap()
        .0;
    assert_eq!(peak as f32, MAXIMUM_DELAY_SAMPLES);
    assert!((too_long[peak] - 1.0).abs() < 1e-6);

    let too_short = impulse_response(0.0, 32);
    assert_eq!(too_short[MINIMUM_DELAY_SAMPLES as usize], 1.0);
    assert!(too_short[..MINIMUM_DELAY_SAMPLES as usize]
        .iter()
        .all(|value| value.abs() < 1e-6));
}

/// The ears' time difference at 96 kHz is 70 samples at most; with the
/// onsets' spread above the earliest it must fit the ring.
#[test]
fn the_ring_holds_the_largest_interaural_delay_at_96_khz() {
    let largest_interaural_delay_samples = 0.00073 * 96_000.0;
    assert!(MINIMUM_DELAY_SAMPLES + largest_interaural_delay_samples + 8.0 < MAXIMUM_DELAY_SAMPLES);
}
