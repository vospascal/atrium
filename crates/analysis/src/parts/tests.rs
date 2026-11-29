//! The parts of signals whose parts are known by construction: a sine in
//! noise, a chorus chord, band noise like our hum, clicks, silence.

use super::*;
use crate::bands::third_octaves;
use crate::spectrum::Spectrum;
use crate::statistics::power_decibels;
use crate::test_signals::{interleave, sine, Noise, RATE};

const SECONDS: f64 = 4.0;

fn mono(samples: &[f32], sample_rate: u32) -> Vec<Part> {
    let signal = Signal {
        interleaved: samples,
        channels: 1,
        sample_rate,
        channel_names: Vec::new(),
    };
    split(&signal, &SplitSettings::default())
}

fn part(parts: &[Part], name: PartName) -> &[f32] {
    &parts
        .iter()
        .find(|part| part.name == name)
        .expect("every part is there")
        .interleaved
}

/// The mean square of `samples` between `low` and `high` Hz.
fn band_power(samples: &[f32], low: f64, high: f64) -> f64 {
    Spectrum::of(samples, RATE).mean_square(low, high, |_| 1.0)
}

fn mean_square(samples: &[f32]) -> f64 {
    samples
        .iter()
        .map(|sample| (*sample as f64).powi(2))
        .sum::<f64>()
        / samples.len() as f64
}

/// The share of `component`'s power a part holds: the part's projection on
/// the component, squared. Noise in the part that is not the component does
/// not count for it.
fn share(part: &[f32], component: &[f32]) -> f64 {
    let inner: f64 = part
        .iter()
        .zip(component)
        .map(|(part, component)| *part as f64 * *component as f64)
        .sum();
    let own: f64 = component.iter().map(|value| (*value as f64).powi(2)).sum();
    (inner / own).powi(2)
}

fn add(first: &[f32], second: &[f32]) -> Vec<f32> {
    first.iter().zip(second).map(|(a, b)| a + b).collect()
}

fn scaled_to(samples: Vec<f32>, rms: f64) -> Vec<f32> {
    let scale = rms / mean_square(&samples).sqrt();
    samples
        .into_iter()
        .map(|sample| (sample as f64 * scale) as f32)
        .collect()
}

/// `samples` faded in and out over 0.1 s (raised cosine). A sine cut off
/// abruptly has whole-file sidelobes falling only as 1/Δf: 0.25 % of its
/// power lies more than 20 Hz from it in 4 s, as much as a quarter of the
/// −30 dBFS noise there, and a measure on the whole file would count that
/// as noise in Tones.
fn faded(mut samples: Vec<f32>) -> Vec<f32> {
    let ramp = (0.1 * RATE as f64) as usize;
    let length = samples.len();
    for index in 0..ramp.min(length / 2) {
        let gain = (0.5 - 0.5 * (std::f64::consts::PI * index as f64 / ramp as f64).cos()) as f32;
        samples[index] *= gain;
        samples[length - 1 - index] *= gain;
    }
    samples
}

/// White noise through a fourth-order Butterworth band-pass's magnitude
/// (24 dB an octave skirts), as the recipe's noise layers are made.
fn band_noise(low: f64, high: f64, rms: f64, seconds: f64, seed: u64) -> Vec<f32> {
    let white = Noise::new(seed).white(1.0, seconds);
    let filtered = Spectrum::of(&white, RATE).filtered(|frequency| {
        if frequency <= 0.0 {
            return 0.0;
        }
        let low_pass = 1.0 / (1.0 + (frequency / high).powi(8)).sqrt();
        let high_pass = 1.0 / (1.0 + (low / frequency).powi(8)).sqrt();
        low_pass * high_pass
    });
    scaled_to(filtered, rms)
}

/// Acceptance 1. A 440 Hz sine at −20 dBFS in white noise at −30 dBFS:
/// Tones holds 99.9 % of the sine (≥ 95 % asked); Noise within ±3 Hz of
/// 440 Hz is 52 dB under the sine (≥ 20 dB); Noise's third octaves from
/// 100 Hz to 16 kHz away from 440 Hz are within −0.07 and −0.01 dB of the
/// input noise's (±1 dB); Tones holds 0.02 % of the noise away from 440 Hz
/// (≤ 5 %).
#[test]
fn a_sine_in_white_noise_is_a_tone_and_the_noise_keeps_its_colour() {
    let tone = faded(sine(440.0, 0.1 * 2f64.sqrt(), SECONDS));
    let noise = Noise::new(1).white(10f64.powf(-1.5), SECONDS);
    let parts = mono(&add(&tone, &noise), RATE);
    let tones = part(&parts, PartName::Tones);
    let rest = part(&parts, PartName::Noise);

    let held = band_power(tones, 437.0, 443.0) / band_power(&tone, 437.0, 443.0);
    assert!(held >= 0.95, "Tones holds {held:.4} of the sine");

    let under = power_decibels(mean_square(&tone)) - power_decibels(band_power(rest, 437.0, 443.0));
    assert!(
        under >= 20.0,
        "Noise at 440 Hz is {under:.1} dB under the sine"
    );

    let mut deviations = Vec::new();
    for band in third_octaves(RATE as f64 / 2.0) {
        if band.nominal < 100.0
            || band.nominal > 16_000.0
            || (band.low < 528.0 && band.high > 367.0)
        {
            continue;
        }
        deviations.push(
            power_decibels(band_power(rest, band.low, band.high))
                - power_decibels(band_power(&noise, band.low, band.high)),
        );
    }
    let lowest = deviations.iter().cloned().fold(f64::INFINITY, f64::min);
    let highest = deviations.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    assert!(
        lowest >= -1.0 && highest <= 1.0,
        "third octaves off by {lowest:.2} to {highest:.2} dB"
    );

    let away =
        |samples: &[f32]| band_power(samples, 0.0, 420.0) + band_power(samples, 460.0, 24_000.0);
    let leaked = away(tones) / away(&noise);
    assert!(leaked <= 0.05, "Tones holds {leaked:.5} of the noise");
}

/// Acceptance 2. E3, F♯3, G♯3 and A3 (164.81, 185.0, 207.65, 220.0 Hz),
/// each three equal voices at 0 and ±14 cents (1.35 Hz apart at E3), with
/// pink noise 20 dB under: Tones holds 98.1 % of the chord (≥ 90 % asked).
#[test]
fn a_chord_of_detuned_voices_is_tones() {
    let mut chord = vec![0.0f32; (SECONDS * RATE as f64) as usize];
    for note in [164.81, 185.0, 207.65, 220.0] {
        for cents in [0.0, 14.0, -14.0] {
            let voice = sine(note * 2f64.powf(cents / 1200.0), 0.05, SECONDS);
            chord = add(&chord, &voice);
        }
    }
    let pink = Noise::new(2).pink(mean_square(&chord).sqrt() * 0.1, SECONDS);
    let parts = mono(&add(&chord, &pink), RATE);
    let held = share(part(&parts, PartName::Tones), &chord);
    assert!(held >= 0.90, "Tones holds {held:.4} of the chord");
}

/// Acceptance 3. White noise band-passed 150–213 Hz with 24 dB an octave
/// skirts, our hum layer: Noise holds 98.0 % of its power (≥ 90 % asked).
#[test]
fn band_noise_like_the_hum_is_noise() {
    let hum = band_noise(150.0, 213.0, 0.05, SECONDS, 3);
    let parts = mono(&hum, RATE);
    let held = mean_square(part(&parts, PartName::Noise)) / mean_square(&hum);
    assert!(held >= 0.90, "Noise holds {held:.4} of the hum");
}

/// Acceptance 4. Single-sample clicks every 0.5 s over pink noise 40 dB
/// under them: Transients holds 98.7 % of the clicks (≥ 80 % asked).
#[test]
fn clicks_are_transients() {
    let mut clicks = vec![0.0f32; (SECONDS * RATE as f64) as usize];
    for index in (RATE as usize / 4..clicks.len()).step_by(RATE as usize / 2) {
        clicks[index] = 0.5;
    }
    let pink = Noise::new(4).pink(0.003, SECONDS);
    let parts = mono(&add(&clicks, &pink), RATE);
    let held = share(part(&parts, PartName::Transients), &clicks);
    assert!(held >= 0.80, "Transients holds {held:.4} of the clicks");
}

/// Acceptance 5. The three parts add up to the input and each register set
/// to its part, to rounding (3·10⁻⁸ on a peak of 0.33); every part keeps the length and the channels;
/// a sine in the left channel only leaves the right channel of Tones at
/// the level of the right channel's noise leaking in, 61 dB under the sine.
#[test]
fn the_parts_add_up_and_keep_the_channels() {
    let seconds = 3.0;
    let left = add(
        &sine(523.25, 0.3, seconds),
        &Noise::new(5).white(0.01, seconds),
    );
    let right = Noise::new(6).white(0.01, seconds);
    let input = interleave(&[&left, &right]);
    let signal = Signal {
        interleaved: &input,
        channels: 2,
        sample_rate: RATE,
        channel_names: Vec::new(),
    };
    let parts = split(&signal, &SplitSettings::default());
    assert_eq!(
        parts.iter().map(|part| part.name).collect::<Vec<_>>(),
        PartName::ALL
    );
    for part in &parts {
        assert_eq!(part.interleaved.len(), input.len(), "{:?}", part.name);
    }
    let peak = input
        .iter()
        .fold(0.0f32, |peak, sample| peak.max(sample.abs()));
    let largest_error = |whole: &[f32], pieces: &[PartName]| -> f32 {
        (0..whole.len())
            .map(|index| {
                let sum: f32 = pieces.iter().map(|name| part(&parts, *name)[index]).sum();
                (sum - whole[index]).abs()
            })
            .fold(0.0, f32::max)
    };
    let error = largest_error(
        &input,
        &[PartName::Tones, PartName::Transients, PartName::Noise],
    );
    assert!(error <= 1e-6 * peak, "the parts miss the input by {error}");
    let tones = part(&parts, PartName::Tones).to_vec();
    let error = largest_error(
        &tones,
        &[
            PartName::TonesLow,
            PartName::TonesMiddle,
            PartName::TonesHigh,
        ],
    );
    assert!(error <= 1e-6 * peak, "the tones' registers miss by {error}");
    let noise = part(&parts, PartName::Noise).to_vec();
    let error = largest_error(
        &noise,
        &[
            PartName::NoiseLow,
            PartName::NoiseMiddle,
            PartName::NoiseHigh,
        ],
    );
    assert!(
        error <= 1e-6 * peak,
        "the noise's registers miss by {error}"
    );

    let tones_left: Vec<f32> = tones.iter().step_by(2).copied().collect();
    let tones_right: Vec<f32> = tones.iter().skip(1).step_by(2).copied().collect();
    let apart =
        power_decibels(mean_square(&tones_left)) - power_decibels(mean_square(&tones_right));
    assert!(
        apart >= 60.0,
        "the right ear's tones are {apart:.1} dB under the left's"
    );
}

/// A sine at 1 kHz lands in the middle register, at 100 Hz in the low and at
/// 5 kHz in the high, each 99.8 % (the rest is the sine's abrupt start and
/// end, which is broadband; the crossovers are a third of an octave
/// wide about 300 Hz and 2.5 kHz).
#[test]
fn registers_take_their_frequencies() {
    let seconds = 2.0;
    for (frequency, register) in [
        (100.0, PartName::TonesLow),
        (1000.0, PartName::TonesMiddle),
        (5000.0, PartName::TonesHigh),
    ] {
        let tone = sine(frequency, 0.5, seconds);
        let parts = mono(&tone, RATE);
        let held = mean_square(part(&parts, register)) / mean_square(&tone);
        assert!(held > 0.99, "{frequency} Hz: {register:?} holds {held:.4}");
    }
}

/// Acceptance 6. Silence gives silence; a full-scale input gives no NaN.
#[test]
fn silence_gives_silence_and_full_scale_stays_finite() {
    let silence = vec![0.0f32; RATE as usize];
    for part in mono(&silence, RATE) {
        assert!(
            part.interleaved.iter().all(|sample| *sample == 0.0),
            "{:?}",
            part.name
        );
    }
    let loud: Vec<f32> = sine(440.0, 1.0, 1.0)
        .iter()
        .zip(Noise::new(7).white(1.0, 1.0))
        .map(|(tone, noise)| (tone + noise).clamp(-1.0, 1.0))
        .collect();
    for part in mono(&loud, RATE) {
        assert!(
            part.interleaved.iter().all(|sample| sample.is_finite()),
            "{:?}",
            part.name
        );
    }
    assert!(mono(&[], RATE)
        .iter()
        .all(|part| part.interleaved.is_empty()));
}

/// Steady noise of other colours stays noise: pink 99.7 % and brown 95.6 %,
/// and a band of noise swelling by ±90 % in amplitude every 4 s 99.5 %. The steady
/// spectrum is compared with its own floor, not with the frame's, so the
/// swell's quiet frames are not mistaken for a tone standing out of them.
#[test]
fn coloured_and_swelling_noise_stays_noise() {
    let pink = Noise::new(8).pink(0.05, SECONDS);
    let parts = mono(&pink, RATE);
    let held = mean_square(part(&parts, PartName::Noise)) / mean_square(&pink);
    assert!(held >= 0.95, "Noise holds {held:.4} of pink noise");

    let white = Noise::new(9).white(1.0, SECONDS);
    // 1/f in amplitude under a second-order (12 dB an octave) high-pass at
    // 40 Hz, as a microphone's rumble filter leaves wind.
    let brown = Spectrum::of(&white, RATE).filtered(|frequency| {
        if frequency <= 0.0 {
            return 0.0;
        }
        20.0 / frequency / (1.0 + (40.0 / frequency).powi(4)).sqrt()
    });
    let brown = scaled_to(brown, 0.05);
    let parts = mono(&brown, RATE);
    let held = mean_square(part(&parts, PartName::Noise)) / mean_square(&brown);
    assert!(held >= 0.95, "Noise holds {held:.4} of brown noise");

    let band = band_noise(500.0, 2000.0, 0.05, SECONDS, 10);
    let swell: Vec<f32> = band
        .iter()
        .enumerate()
        .map(|(index, sample)| {
            let time = index as f64 / RATE as f64;
            (*sample as f64 * (1.0 + 0.9 * (std::f64::consts::TAU * 0.25 * time).sin())) as f32
        })
        .collect();
    let parts = mono(&swell, RATE);
    let held = mean_square(part(&parts, PartName::Noise)) / mean_square(&swell);
    assert!(held >= 0.95, "Noise holds {held:.4} of the swell");
}

/// A bell's partials ringing out (523 Hz and three inharmonic partials
/// decaying in 0.4–1.5 s, struck twice) are tones, 99.1 %; a sine gliding
/// 20 Hz a second still is, 98.5 %.
#[test]
fn ringing_partials_and_slow_glides_are_tones() {
    let length = (SECONDS * RATE as f64) as usize;
    let mut bell = vec![0.0f32; length];
    for strike in [0.5, 2.5] {
        for (frequency, amplitude, decay) in [
            (523.0, 0.1, 1.5),
            (1048.1, 0.05, 1.0),
            (1564.3, 0.03, 0.7),
            (2800.0, 0.02, 0.4),
        ] {
            for (index, sample) in bell.iter_mut().enumerate() {
                let time = index as f64 / RATE as f64 - strike;
                if time >= 0.0 {
                    *sample += (amplitude
                        * (-time / decay).exp()
                        * (std::f64::consts::TAU * frequency * time).sin())
                        as f32;
                }
            }
        }
    }
    let parts = mono(&bell, RATE);
    let held = share(part(&parts, PartName::Tones), &bell);
    assert!(held >= 0.95, "Tones holds {held:.4} of the bell");

    let mut phase = 0.0f64;
    let glide: Vec<f32> = (0..length)
        .map(|index| {
            let time = index as f64 / RATE as f64;
            phase += std::f64::consts::TAU * (300.0 + 20.0 * time) / RATE as f64;
            (0.1 * phase.sin()) as f32
        })
        .collect();
    let glide = add(&glide, &Noise::new(11).white(0.003, SECONDS));
    let parts = mono(&glide, RATE);
    let held = mean_square(part(&parts, PartName::Tones)) / mean_square(&glide);
    assert!(held >= 0.90, "Tones holds {held:.4} of the glide");
}

/// The frames are set in seconds: at 44.1 and 96 kHz a sine in white noise
/// is still a tone and the noise still noise: 98.8 % and 99.4 % at
/// 44.1 kHz, 99.1 % and 99.5 % at 96 kHz.
#[test]
fn other_sample_rates_split_the_same() {
    for sample_rate in [44_100u32, 96_000] {
        let length = (3.0 * sample_rate as f64) as usize;
        let mut noise_source = Noise::new(12);
        let tone: Vec<f32> = (0..length)
            .map(|index| {
                (0.1414 * (std::f64::consts::TAU * 440.0 * index as f64 / sample_rate as f64).sin())
                    as f32
            })
            .collect();
        let noise: Vec<f32> = (0..length)
            .map(|_| (0.0316 * noise_source.gaussian()) as f32)
            .collect();
        let parts = mono(&add(&tone, &noise), sample_rate);
        let tones_held = share(part(&parts, PartName::Tones), &tone);
        let noise_held = share(part(&parts, PartName::Noise), &noise);
        assert!(
            tones_held >= 0.95 && noise_held >= 0.95,
            "{sample_rate} Hz: tones {tones_held:.4}, noise {noise_held:.4}"
        );
    }
}

/// Three minutes of stereo at 48 kHz; run with
/// `cargo test --release -p atrium-analysis three_minutes -- --ignored --nocapture`.
#[test]
#[ignore]
fn three_minutes_of_stereo_split_in_seconds() {
    let seconds = 180.0;
    let left = add(
        &sine(220.0, 0.1, seconds),
        &Noise::new(13).pink(0.05, seconds),
    );
    let right = add(
        &sine(330.0, 0.1, seconds),
        &Noise::new(14).pink(0.05, seconds),
    );
    let input = interleave(&[&left, &right]);
    let signal = Signal {
        interleaved: &input,
        channels: 2,
        sample_rate: RATE,
        channel_names: Vec::new(),
    };
    let start = std::time::Instant::now();
    let parts = split(&signal, &SplitSettings::default());
    let elapsed = start.elapsed().as_secs_f64();
    println!("three minutes of stereo split in {elapsed:.2} s");
    assert_eq!(parts.len(), 9);
}
