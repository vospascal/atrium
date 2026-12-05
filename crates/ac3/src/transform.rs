//! The forward transform (A/52 §8.2.3): each block of 256 new samples and
//! the 256 before it, windowed, become 256 frequency coefficients.
//!
//! Done as the definition, a 256 × 512 matrix with the window folded in,
//! rather than through an FFT: 131 072 multiply-adds a block is a few
//! percent of one core at 5.1, and the definition is what the tests check
//! against the decoder's inverse transform (§7.9.4).

/// New samples a block takes; a block transforms twice as many.
pub(crate) const BLOCK_SAMPLES: usize = 256;
const TRANSFORM: usize = 2 * BLOCK_SAMPLES;

/// The window's first half (Table 7.33): the Kaiser–Bessel-derived window
/// with α = 5, which the table prints to five places.
fn window_half() -> [f64; BLOCK_SAMPLES] {
    // The zeroth-order modified Bessel function of the first kind.
    let bessel = |x: f64| {
        let (mut sum, mut term) = (1.0, 1.0);
        for k in 1..50 {
            term *= (x / 2.0 / k as f64).powi(2);
            sum += term;
        }
        sum
    };
    let alpha = 5.0;
    let half = BLOCK_SAMPLES as f64 / 2.0;
    let kaiser: Vec<f64> = (0..=BLOCK_SAMPLES)
        .map(|index| {
            let ratio = (index as f64 - half) / half;
            bessel(std::f64::consts::PI * alpha * (1.0 - ratio * ratio).sqrt())
        })
        .collect();
    let total: f64 = kaiser.iter().sum();
    let mut window = [0.0; BLOCK_SAMPLES];
    let mut running = 0.0;
    for (index, value) in window.iter_mut().enumerate() {
        running += kaiser[index];
        *value = (running / total).sqrt();
    }
    window
}

/// The transform, its window folded into each basis row.
pub(crate) struct Transform {
    /// Row k holds −2/N · w[n] · cos(2π/4N · (2n+1)(2k+1) + π/4 · (2k+1)).
    basis: Vec<f32>,
}

impl Transform {
    pub(crate) fn new() -> Self {
        let half = window_half();
        let window = |index: usize| {
            if index < BLOCK_SAMPLES {
                half[index]
            } else {
                half[TRANSFORM - 1 - index]
            }
        };
        let size = TRANSFORM as f64;
        let mut basis = Vec::with_capacity(BLOCK_SAMPLES * TRANSFORM);
        for bin in 0..BLOCK_SAMPLES {
            let odd_bin = (2 * bin + 1) as f64;
            for index in 0..TRANSFORM {
                let angle =
                    2.0 * std::f64::consts::PI / (4.0 * size) * (2 * index + 1) as f64 * odd_bin
                        + std::f64::consts::FRAC_PI_4 * odd_bin;
                basis.push((-2.0 / size * window(index) * angle.cos()) as f32);
            }
        }
        Self { basis }
    }

    /// The coefficients of `samples` (the 256 before and the 256 new).
    pub(crate) fn forward(
        &self,
        samples: &[f32; TRANSFORM],
        coefficients: &mut [f32; BLOCK_SAMPLES],
    ) {
        for (coefficient, row) in coefficients
            .iter_mut()
            .zip(self.basis.chunks_exact(TRANSFORM))
        {
            *coefficient = row
                .iter()
                .zip(samples)
                .map(|(basis, sample)| basis * sample)
                .sum();
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Values printed in Table 7.33.
    #[test]
    fn the_window_matches_the_printed_table() {
        let window = window_half();
        for (index, printed) in [
            (0, 0.00014),
            (9, 0.00187),
            (100, 0.44030),
            (150, 0.87160),
            (200, 0.99558),
            (255, 1.0),
        ] {
            assert!(
                (window[index] - printed).abs() < 0.000_006,
                "w[{index}] = {}",
                window[index]
            );
        }
    }

    /// The decoder's inverse transform, step by step as §7.9.4.1 writes it,
    /// with the IFFT done as its sum: windowed output, 512 samples.
    pub(crate) fn decoder_inverse(coefficients: &[f32; BLOCK_SAMPLES]) -> [f64; TRANSFORM] {
        use std::f64::consts::PI;
        let n = TRANSFORM;
        let x = |k: usize| f64::from(coefficients[k]);
        let cos1 = |k: usize| -(2.0 * PI * (8 * k + 1) as f64 / (8 * n) as f64).cos();
        let sin1 = |k: usize| -(2.0 * PI * (8 * k + 1) as f64 / (8 * n) as f64).sin();
        let z: Vec<(f64, f64)> = (0..n / 4)
            .map(|k| {
                let (a, b) = (x(n / 2 - 2 * k - 1), x(2 * k));
                (a * cos1(k) - b * sin1(k), b * cos1(k) + a * sin1(k))
            })
            .collect();
        let small: Vec<(f64, f64)> = (0..n / 4)
            .map(|index| {
                z.iter()
                    .enumerate()
                    .fold((0.0, 0.0), |(real, imaginary), (k, &(zr, zi))| {
                        let angle = 8.0 * PI * (k * index) as f64 / n as f64;
                        (
                            real + zr * angle.cos() - zi * angle.sin(),
                            imaginary + zi * angle.cos() + zr * angle.sin(),
                        )
                    })
            })
            .collect();
        let y: Vec<(f64, f64)> = small
            .iter()
            .enumerate()
            .map(|(index, &(zr, zi))| {
                (
                    zr * cos1(index) - zi * sin1(index),
                    zi * cos1(index) + zr * sin1(index),
                )
            })
            .collect();
        let half = window_half();
        let w = |index: usize| {
            if index < BLOCK_SAMPLES {
                half[index]
            } else {
                half[n - 1 - index]
            }
        };
        let (yr, yi) = (|index: usize| y[index].0, |index: usize| y[index].1);
        let mut out = [0.0; TRANSFORM];
        for i in 0..n / 8 {
            out[2 * i] = -yi(n / 8 + i) * w(2 * i);
            out[2 * i + 1] = yr(n / 8 - i - 1) * w(2 * i + 1);
            out[n / 4 + 2 * i] = -yr(i) * w(n / 4 + 2 * i);
            out[n / 4 + 2 * i + 1] = yi(n / 4 - i - 1) * w(n / 4 + 2 * i + 1);
            out[n / 2 + 2 * i] = -yr(n / 8 + i) * w(n / 2 - 2 * i - 1);
            out[n / 2 + 2 * i + 1] = yi(n / 8 - i - 1) * w(n / 2 - 2 * i - 2);
            out[3 * n / 4 + 2 * i] = yi(i) * w(n / 4 - 2 * i - 1);
            out[3 * n / 4 + 2 * i + 1] = -yr(n / 4 - i - 1) * w(n / 4 - 2 * i - 2);
        }
        out
    }

    /// Our forward transform, then the decoder's inverse with its overlap-add
    /// (pcm = 2 · (x + delay)), gives the input back 256 samples late.
    #[test]
    fn the_decoders_inverse_gives_the_input_back() {
        let transform = Transform::new();
        let input: Vec<f32> = (0..BLOCK_SAMPLES * 8)
            .map(|index| {
                ((index as f32 * 0.37).sin() * 0.6 + (index as f32 * 0.051).cos() * 0.3) * 0.9
            })
            .collect();
        let mut previous = [0.0f32; BLOCK_SAMPLES];
        let mut delay = [0.0f64; BLOCK_SAMPLES];
        let mut output = Vec::new();
        for block in input.chunks_exact(BLOCK_SAMPLES) {
            let mut samples = [0.0f32; TRANSFORM];
            samples[..BLOCK_SAMPLES].copy_from_slice(&previous);
            samples[BLOCK_SAMPLES..].copy_from_slice(block);
            previous.copy_from_slice(block);
            let mut coefficients = [0.0f32; BLOCK_SAMPLES];
            transform.forward(&samples, &mut coefficients);
            assert!(coefficients.iter().all(|value| value.abs() < 1.0));
            let windowed = decoder_inverse(&coefficients);
            for index in 0..BLOCK_SAMPLES {
                output.push(2.0 * (windowed[index] + delay[index]));
                delay[index] = windowed[BLOCK_SAMPLES + index];
            }
        }
        for index in BLOCK_SAMPLES..output.len() {
            let expected = f64::from(input[index - BLOCK_SAMPLES]);
            assert!(
                (output[index] - expected).abs() < 1e-4,
                "sample {index}: {} vs {expected}",
                output[index]
            );
        }
    }
}
