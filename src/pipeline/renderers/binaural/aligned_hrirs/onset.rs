//! When an impulse response starts, and moving it in time by a fraction of
//! a sample.
//!
//! The onset is where the response's envelope first reaches a fixed share of
//! its own peak, found between samples. The envelope is the analytic
//! signal's magnitude, sqrt(h² + H(h)²) with H the Hilbert transform, which
//! is smooth where |h| swings through zero: a threshold crossing of the
//! rectified response lands anywhere within a fraction of a sample depending
//! on where the samples fall on the oscillation, and a band-limited impulse
//! delayed by a fraction of a sample is exactly its envelope delayed by that
//! fraction. Between samples the envelope is evaluated from the response's
//! spectrum itself (exact for a band-limited response), the peak by a
//! golden-section search and the crossing by bisection; linear interpolation
//! of the sampled envelope was tried first and was off by up to 0.07 sample. Moving a response
//! is a phase ramp in the frequency domain, exact for band-limited signals.
//! Both are for load time: they allocate and take FFTs.

use std::sync::Arc;

use realfft::num_complex::Complex;
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex};

/// The envelope level taken as the response having started, as a share of
/// its peak. 10 % (−20 dB) is on the leading flank, above the measurement's
/// noise floor and below the pinna reflections that shape the peak
/// differently from one direction to the next.
pub(super) const ONSET_SHARE_OF_PEAK: f32 = 0.1;

pub(super) struct OnsetTools {
    size: usize,
    forward: Arc<dyn RealToComplex<f32>>,
    inverse: Arc<dyn ComplexToReal<f32>>,
    time: Vec<f32>,
    spectrum: Vec<Complex<f32>>,
    /// The spectrum turned a quarter turn, for the Hilbert transform.
    quadrature: Vec<Complex<f32>>,
    envelope: Vec<f32>,
}

impl OnsetTools {
    /// Tools for responses up to `response_length` samples long, moved by up
    /// to as many samples either way: the transform has room for both
    /// without the end wrapping round to the start.
    pub(super) fn new(response_length: usize) -> Self {
        let size = (2 * response_length).next_power_of_two();
        let mut planner = RealFftPlanner::<f32>::new();
        let forward = planner.plan_fft_forward(size);
        let inverse = planner.plan_fft_inverse(size);
        Self {
            size,
            time: forward.make_input_vec(),
            spectrum: forward.make_output_vec(),
            quadrature: forward.make_output_vec(),
            envelope: vec![0.0; size],
            forward,
            inverse,
        }
    }

    fn transform(&mut self, response: &[f32]) {
        self.time.fill(0.0);
        self.time[..response.len()].copy_from_slice(response);
        self.forward
            .process(&mut self.time, &mut self.spectrum)
            .expect("forward transform of an HRIR");
    }

    /// Back to the time domain from `self.spectrum` into `self.time`.
    fn back(&mut self) {
        // A real signal's spectrum is real at 0 Hz and at half the rate.
        self.spectrum[0].im = 0.0;
        let last = self.spectrum.len() - 1;
        self.spectrum[last].im = 0.0;
        self.inverse
            .process(&mut self.spectrum, &mut self.time)
            .expect("inverse transform of an HRIR");
        let scale = 1.0 / self.size as f32;
        for sample in &mut self.time {
            *sample *= scale;
        }
    }

    /// The envelope of the transformed response at sample position `at`,
    /// between samples too: the analytic signal h + jH(h) is the spectrum
    /// doubled over positive frequencies, summed with the phases of `at`.
    fn envelope_at(&self, at: f64) -> f64 {
        let last = self.spectrum.len() - 1;
        let step = Complex::from_polar(1.0, std::f64::consts::TAU * at / self.size as f64);
        let mut phase = Complex::new(1.0, 0.0);
        let mut sum = Complex::new(self.spectrum[0].re as f64, 0.0);
        for bin in 1..last {
            phase *= step;
            let value = self.spectrum[bin];
            sum += Complex::new(2.0 * value.re as f64, 2.0 * value.im as f64) * phase;
        }
        phase *= step;
        sum += phase * self.spectrum[last].re as f64;
        sum.norm() / self.size as f64
    }

    /// The sample position, fractional, where `response` first reaches
    /// [`ONSET_SHARE_OF_PEAK`] of its peak envelope. A response silent
    /// throughout starts at 0.
    pub(super) fn onset(&mut self, response: &[f32]) -> f32 {
        self.transform(response);
        let last = self.spectrum.len() - 1;
        // The Hilbert transform turns every positive frequency a quarter
        // turn back: ×(−j); it leaves nothing at 0 Hz and at half the rate.
        for (bin, value) in self.spectrum.iter().enumerate() {
            self.quadrature[bin] = if bin == 0 || bin == last {
                Complex::new(0.0, 0.0)
            } else {
                Complex::new(value.im, -value.re)
            };
        }
        let original = std::mem::replace(&mut self.spectrum, std::mem::take(&mut self.quadrature));
        self.back();
        self.quadrature = std::mem::replace(&mut self.spectrum, original);
        for (index, sample) in response.iter().enumerate() {
            self.envelope[index] = sample.hypot(self.time[index]);
        }
        let envelope = &self.envelope[..response.len()];
        let (peak_index, grid_peak) =
            envelope
                .iter()
                .copied()
                .enumerate()
                .fold(
                    (0, 0.0),
                    |best, (index, level)| {
                        if level > best.1 {
                            (index, level)
                        } else {
                            best
                        }
                    },
                );
        if grid_peak <= 0.0 {
            return 0.0;
        }

        // The peak between samples: a golden-section search of the
        // envelope, which is smooth, one sample either side of the largest.
        let golden = (5f64.sqrt() - 1.0) / 2.0;
        let (mut low, mut high) = (peak_index as f64 - 1.0, peak_index as f64 + 1.0);
        for _ in 0..24 {
            let (first, second) = (high - golden * (high - low), low + golden * (high - low));
            if self.envelope_at(first) < self.envelope_at(second) {
                low = first;
            } else {
                high = second;
            }
        }
        let peak = self.envelope_at((low + high) / 2.0).max(grid_peak as f64);
        let threshold = ONSET_SHARE_OF_PEAK as f64 * peak;

        let Some(first) = self.envelope[..response.len()]
            .iter()
            .position(|&level| level as f64 >= threshold)
        else {
            return 0.0;
        };
        if first == 0 {
            return 0.0;
        }
        // The crossing is between the last sample under and the first over;
        // bisect the smooth envelope there.
        let (mut under, mut over) = ((first - 1) as f64, first as f64);
        for _ in 0..16 {
            let middle = (under + over) / 2.0;
            if self.envelope_at(middle) < threshold {
                under = middle;
            } else {
                over = middle;
            }
        }
        ((under + over) / 2.0) as f32
    }

    /// `response` delayed by `delay_samples` (advanced when negative), into
    /// `shifted`, the same length. What is moved past either end is dropped.
    pub(super) fn delayed(&mut self, response: &[f32], delay_samples: f32, shifted: &mut [f32]) {
        self.transform(response);
        let turn_per_bin = -std::f64::consts::TAU * delay_samples as f64 / self.size as f64;
        for (bin, value) in self.spectrum.iter_mut().enumerate() {
            *value *= Complex::from_polar(1.0, (turn_per_bin * bin as f64) as f32);
        }
        self.back();
        shifted.copy_from_slice(&self.time[..response.len()]);
    }
}
