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

use crate::pipeline::renderers::binaural::bass_extension::extend_bass;
use crate::pipeline::renderers::binaural::minimum_phase::{minimum_phase_spectrum, to_time};

pub(super) struct MinimumPhase {
    size: usize,
    bin_hz: f64,
    forward: Arc<dyn RealToComplex<f64>>,
    inverse: Arc<dyn ComplexToReal<f64>>,
    time: Vec<f64>,
    spectrum: Vec<Complex<f64>>,
}

impl MinimumPhase {
    /// Tools for responses up to `response_length` samples long. The
    /// transform is many times the response so that the cepstrum, which is
    /// longer than the response, does not wrap round onto itself. Responses
    /// are at `sample_rate`.
    pub(super) fn new(response_length: usize, sample_rate: f32) -> Self {
        let size = (16 * response_length).next_power_of_two();
        let mut planner = RealFftPlanner::<f64>::new();
        let forward = planner.plan_fft_forward(size);
        let inverse = planner.plan_fft_inverse(size);
        Self {
            size,
            bin_hz: sample_rate as f64 / size as f64,
            time: forward.make_input_vec(),
            spectrum: forward.make_output_vec(),
            forward,
            inverse,
        }
    }

    /// `response`'s minimum-phase version, its bass extended
    /// (`bass_extension`), starting at its first sample, into `minimum` (as
    /// long as `response`), and the delay in samples at which it lines up
    /// with `response`.
    pub(super) fn split(&mut self, response: &[f32], minimum: &mut [f32]) -> f32 {
        self.time.fill(0.0);
        for (slot, value) in self.time.iter_mut().zip(response) {
            *slot = *value as f64;
        }
        self.forward
            .process(&mut self.time, &mut self.spectrum)
            .expect("forward transform of an HRIR");
        let mut power: Vec<f64> = self.spectrum.iter().map(|bin| bin.norm_sqr()).collect();
        extend_bass(&mut power, self.bin_hz);
        let minimum_spectrum = minimum_phase_spectrum(&power, self.size);

        // Their cross-correlation, from the two spectra: the lag at which
        // the measured response is most like the minimum-phase one.
        for (bin, minimum) in self.spectrum.iter_mut().zip(&minimum_spectrum) {
            *bin *= minimum.conj();
        }
        self.spectrum[0].im = 0.0;
        let last = self.spectrum.len() - 1;
        self.spectrum[last].im = 0.0;
        self.inverse
            .process(&mut self.spectrum, &mut self.time)
            .expect("inverse transform of a cross-spectrum");

        for (sample, value) in minimum.iter_mut().zip(to_time(minimum_spectrum, self.size)) {
            *sample = value as f32;
        }

        let latest_lag = response.len();
        let correlation = &self.time[..latest_lag];
        let peak = (0..latest_lag)
            .max_by(|a, b| correlation[*a].total_cmp(&correlation[*b]))
            .unwrap_or(0);
        // Between samples, by the parabola through the peak and its
        // neighbours.
        if peak == 0 || peak + 1 >= latest_lag {
            return peak as f32;
        }
        let (before, at, after) = (
            correlation[peak - 1],
            correlation[peak],
            correlation[peak + 1],
        );
        let curvature = before - 2.0 * at + after;
        let offset = if curvature < 0.0 {
            (0.5 * (before - after) / curvature).clamp(-0.5, 0.5)
        } else {
            0.0
        };
        (peak as f64 + offset) as f32
    }
}
