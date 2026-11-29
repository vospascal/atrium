//! The short-time transform both passes read, and the way back from it.
//!
//! Hann frames a quarter of a frame apart, the signal padded with a whole
//! frame of silence at each end so every sample is covered by four frames.
//! Resynthesis windows each inverse frame with the same Hann taper and adds
//! them up (weighted overlap-add); with a periodic Hann and a hop of a quarter
//! frame the squared tapers sum to exactly 3/2 at every sample, so a gain of
//! one everywhere gives the signal back to rounding.

use realfft::RealFftPlanner;

/// The squared periodic Hann tapers, a quarter frame apart, sum to this.
const SQUARED_TAPER_SUM: f64 = 1.5;

/// How one channel is cut into frames.
pub(super) struct Framing {
    window: usize,
    hop: usize,
    /// The channel's length in samples.
    length: usize,
    frames: usize,
    taper: Vec<f64>,
}

impl Framing {
    /// Frames of the power of two nearest `seconds` at `sample_rate` (at
    /// least 16 samples), for a channel of `length` samples.
    pub(super) fn new(seconds: f64, sample_rate: u32, length: usize) -> Self {
        let samples = (seconds * sample_rate as f64).max(16.0);
        let window = 1usize << samples.log2().round() as u32;
        let hop = window / 4;
        let frames = (length + window) / hop + 1;
        let taper = (0..window)
            .map(|index| 0.5 - 0.5 * (std::f64::consts::TAU * index as f64 / window as f64).cos())
            .collect();
        Self {
            window,
            hop,
            length,
            frames,
            taper,
        }
    }

    /// Bins per frame, DC to Nyquist.
    pub(super) fn bins(&self) -> usize {
        self.window / 2 + 1
    }

    pub(super) fn hop_seconds(&self, sample_rate: u32) -> f64 {
        self.hop as f64 / sample_rate as f64
    }

    pub(super) fn hertz_per_bin(&self, sample_rate: u32) -> f64 {
        sample_rate as f64 / self.window as f64
    }

    /// The frames the decisions are made on: those lying wholly inside the
    /// signal, or, for a signal shorter than a frame, those whose centre
    /// does. A frame hanging over an end holds the silence of the padding
    /// and the step into it, and takes the decision of the nearest of these.
    pub(super) fn inside(&self) -> std::ops::Range<usize> {
        // Frame `t` covers signal samples [t·hop − window, t·hop).
        let first = self.window / self.hop;
        let end = self.length / self.hop + 1;
        if end > first {
            return first..end;
        }
        let first = (self.window / 2).div_ceil(self.hop);
        let end = (self.length + self.window / 2).saturating_sub(1) / self.hop + 1;
        first..end.max(first + 1)
    }

    /// The tapered samples of frame `frame` into `input`.
    fn fill(&self, signal: &[f64], frame: usize, input: &mut [f64]) {
        let start = frame * self.hop;
        for (offset, (slot, weight)) in input.iter_mut().zip(&self.taper).enumerate() {
            let padded = start + offset;
            *slot = if padded >= self.window && padded - self.window < self.length {
                signal[padded - self.window] * weight
            } else {
                0.0
            };
        }
    }

    /// |X|² of every frame, frame after frame, `bins()` values each.
    pub(super) fn power(&self, signal: &[f64]) -> Vec<f32> {
        let mut planner = RealFftPlanner::<f64>::new();
        let forward = planner.plan_fft_forward(self.window);
        let mut input = forward.make_input_vec();
        let mut output = forward.make_output_vec();
        let mut power = Vec::with_capacity(self.frames * self.bins());
        for frame in 0..self.frames {
            self.fill(signal, frame, &mut input);
            forward
                .process(&mut input, &mut output)
                .expect("buffers are the planner's own");
            power.extend(output.iter().map(|bin| bin.norm_sqr() as f32));
        }
        power
    }

    /// The signal with each frame's bins multiplied by gains. The frames are
    /// shared among `super::worker_count()` threads; each calls `make_gain`
    /// once for a gain function of its own (its own scratch), which is then
    /// called with each of its frames, in order, and a row of `bins()` gains
    /// to fill.
    pub(super) fn resynthesise<Gain>(
        &self,
        signal: &[f64],
        make_gain: impl Fn() -> Gain + Sync,
    ) -> Vec<f64>
    where
        Gain: FnMut(usize, &mut [f32]),
    {
        let chunk = self.frames.div_ceil(super::worker_count());
        let pieces: Vec<(usize, Vec<f64>)> = std::thread::scope(|scope| {
            let workers: Vec<_> = (0..self.frames)
                .step_by(chunk)
                .map(|first| {
                    let frames = first..(first + chunk).min(self.frames);
                    let make_gain = &make_gain;
                    scope.spawn(move || {
                        (
                            first * self.hop,
                            self.resynthesise_frames(signal, frames, make_gain()),
                        )
                    })
                })
                .collect();
            workers
                .into_iter()
                .map(|worker| worker.join().expect("a frame's resynthesis does not panic"))
                .collect()
        });
        let mut padded = vec![0.0f64; self.frames * self.hop + self.window];
        for (start, piece) in pieces {
            for (slot, sample) in padded[start..start + piece.len()].iter_mut().zip(&piece) {
                *slot += sample;
            }
        }
        // realfft's inverse is unscaled: a factor `window` besides the tapers.
        let scale = 1.0 / (self.window as f64 * SQUARED_TAPER_SUM);
        padded[self.window..self.window + self.length]
            .iter()
            .map(|sample| sample * scale)
            .collect()
    }

    /// The overlap-added frames `frames`, from padded sample
    /// `frames.start · hop` on, before scaling.
    fn resynthesise_frames(
        &self,
        signal: &[f64],
        frames: std::ops::Range<usize>,
        mut gain: impl FnMut(usize, &mut [f32]),
    ) -> Vec<f64> {
        let mut planner = RealFftPlanner::<f64>::new();
        let forward = planner.plan_fft_forward(self.window);
        let inverse = planner.plan_fft_inverse(self.window);
        let mut input = forward.make_input_vec();
        let mut spectrum = forward.make_output_vec();
        let mut gains = vec![0.0f32; self.bins()];
        let origin = frames.start * self.hop;
        let mut piece = vec![0.0f64; frames.len().saturating_sub(1) * self.hop + self.window];
        for frame in frames {
            gain(frame, &mut gains);
            self.fill(signal, frame, &mut input);
            forward
                .process(&mut input, &mut spectrum)
                .expect("buffers are the planner's own");
            for (bin, weight) in spectrum.iter_mut().zip(&gains) {
                *bin *= *weight as f64;
            }
            spectrum[0].im = 0.0;
            let last = spectrum.len() - 1;
            spectrum[last].im = 0.0;
            inverse
                .process(&mut spectrum, &mut input)
                .expect("DC and Nyquist are real");
            let start = frame * self.hop - origin;
            for ((slot, sample), weight) in piece[start..start + self.window]
                .iter_mut()
                .zip(&input)
                .zip(&self.taper)
            {
                *slot += sample * weight;
            }
        }
        piece
    }
}
