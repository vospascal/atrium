//! A response as its minimum-phase version and a delay.
//!
//! A head-related response is, to the ear, its minimum-phase version
//! started some time later (Kulkarni, Isabelle and Colburn 1999). The
//! minimum-phase version has the measured magnitude and puts its energy as
//! early as that magnitude allows, so two of them for neighbouring
//! directions sum much as their magnitudes do. Two measured responses do
//! not: even with their onsets aligned, the pinna's reflections inside them
//! are at different delays and cancel each other where they meet out of
//! phase, digging notches that neither direction has. Measured by leaving
//! a row of the shipped set out and answering for it from the rows either
//! side (`tests.rs`, `minimum_phase_blends_come_closer_to_a_left_out_row`).
//!
//! The delay is where the minimum-phase version lines up best with the
//! measured response: the peak of their cross-correlation (Nam, Abel and
//! Smith 2008). The first onset would be too early for the ear in shadow,
//! whose low frequencies arrive later than its first sound; the measured
//! waveform carries that lateness and the minimum-phase version does not,
//! so the delay has to.
//!
//! Load time only: it allocates and takes FFTs in double precision.

use std::sync::Arc;

use realfft::num_complex::Complex;
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex};

pub(super) struct MinimumPhase {
    size: usize,
    forward: Arc<dyn RealToComplex<f64>>,
    inverse: Arc<dyn ComplexToReal<f64>>,
    time: Vec<f64>,
    spectrum: Vec<Complex<f64>>,
    measured_spectrum: Vec<Complex<f64>>,
}

/// The magnitude a spectrum's logarithm is floored at, far below anything
/// the measurement resolves: the cepstrum of a zero is not defined.
const SMALLEST_MAGNITUDE: f64 = 1e-9;

impl MinimumPhase {
    /// Tools for responses up to `response_length` samples long. The
    /// transform is many times the response so that the cepstrum, which is
    /// longer than the response, does not wrap round onto itself.
    pub(super) fn new(response_length: usize) -> Self {
        let size = (16 * response_length).next_power_of_two();
        let mut planner = RealFftPlanner::<f64>::new();
        let forward = planner.plan_fft_forward(size);
        let inverse = planner.plan_fft_inverse(size);
        Self {
            size,
            time: forward.make_input_vec(),
            spectrum: forward.make_output_vec(),
            measured_spectrum: forward.make_output_vec(),
            forward,
            inverse,
        }
    }

    /// `response`'s minimum-phase version, starting at its first sample, into
    /// `minimum` (as long as `response`), and the delay in samples at which it
    /// lines up with `response`.
    pub(super) fn split(&mut self, response: &[f32], minimum: &mut [f32]) -> f32 {
        let size = self.size;
        self.load(response);
        self.forward
            .process(&mut self.time, &mut self.spectrum)
            .expect("forward transform of an HRIR");
        self.measured_spectrum.copy_from_slice(&self.spectrum);

        // The real cepstrum: the inverse transform of the log magnitude.
        for bin in &mut self.spectrum {
            *bin = Complex::new(bin.norm().max(SMALLEST_MAGNITUDE).ln(), 0.0);
        }
        self.back();
        // Folded onto its causal half, it is the cepstrum of the
        // minimum-phase response with that magnitude (Oppenheim and Schafer,
        // "Discrete-Time Signal Processing", 3rd ed., section 13.5).
        for (index, value) in self.time.iter_mut().enumerate() {
            if index > 0 && index < size / 2 {
                *value *= 2.0;
            } else if index > size / 2 {
                *value = 0.0;
            }
        }
        self.forward
            .process(&mut self.time, &mut self.spectrum)
            .expect("forward transform of a cepstrum");
        for bin in &mut self.spectrum {
            *bin = bin.exp();
        }
        let minimum_spectrum = self.spectrum.clone();
        self.back();
        for (sample, value) in minimum.iter_mut().zip(&self.time) {
            *sample = *value as f32;
        }

        // Their cross-correlation, from the two spectra: the lag at which
        // the measured response is most like the minimum-phase one.
        for ((bin, measured), minimum) in self
            .spectrum
            .iter_mut()
            .zip(&self.measured_spectrum)
            .zip(&minimum_spectrum)
        {
            *bin = measured * minimum.conj();
        }
        self.back();
        let latest_lag = response.len();
        let (peak, _) = self.time[..latest_lag].iter().enumerate().fold(
            (0, f64::NEG_INFINITY),
            |best, (lag, value)| {
                if *value > best.1 {
                    (lag, *value)
                } else {
                    best
                }
            },
        );
        // Between samples, by the parabola through the peak and its
        // neighbours.
        if peak == 0 || peak + 1 >= latest_lag {
            return peak as f32;
        }
        let (before, at, after) = (self.time[peak - 1], self.time[peak], self.time[peak + 1]);
        let curvature = before - 2.0 * at + after;
        let offset = if curvature < 0.0 {
            (0.5 * (before - after) / curvature).clamp(-0.5, 0.5)
        } else {
            0.0
        };
        (peak as f64 + offset) as f32
    }

    fn load(&mut self, response: &[f32]) {
        self.time.fill(0.0);
        for (slot, value) in self.time.iter_mut().zip(response) {
            *slot = *value as f64;
        }
    }

    /// Back to the time domain from `self.spectrum` into `self.time`.
    fn back(&mut self) {
        self.spectrum[0].im = 0.0;
        let last = self.spectrum.len() - 1;
        self.spectrum[last].im = 0.0;
        self.inverse
            .process(&mut self.spectrum, &mut self.time)
            .expect("inverse transform of an HRIR");
        let scale = 1.0 / self.size as f64;
        for value in &mut self.time {
            *value *= scale;
        }
    }
}
