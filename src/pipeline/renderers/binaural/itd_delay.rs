//! Per-ear delay line: gives each ear's blended HRIR onset back.
//!
//! The HRIRs the convolver gets are aligned, all starting at one sample
//! (`aligned_hrirs`); this line delays each ear's by the onset the
//! measured responses had there, so the time difference between the ears is
//! the measured one, to a fraction of a sample.
//!
//! The delay is read by a windowed-sinc interpolator, not by blending two
//! neighbouring samples. A linear interpolation of a delay half a sample off
//! a whole number is a two-sample average: it takes 1.3 dB from 8 kHz and 6
//! dB from 16 kHz at 48 kHz, which is the treble the aligned blend exists to
//! keep. The 16-tap Kaiser (β = 5) sinc here is flat within 0.02 dB to 16 kHz
//! at any fraction, 0.4 dB down at 20 kHz.

use std::sync::OnceLock;

/// Ring buffer length for the delay line, a power of two. The delay it can
/// give runs from [`MINIMUM_DELAY_SAMPLES`] to [`MAXIMUM_DELAY_SAMPLES`]:
/// the shipped head's ears differ by 0.73 ms at most (35 samples at 48 kHz,
/// 70 at 96 kHz) and the onsets sit a little past the earliest.
const DELAY_BUF_SIZE: usize = 128;
const DELAY_BUF_MASK: usize = DELAY_BUF_SIZE - 1;

const KERNEL_TAPS: usize = 16;
/// The kernel reaches `KERNEL_HALF - 1` samples ahead of the position it
/// reads and `KERNEL_HALF` behind it. A sample ahead of the newest does not
/// exist yet, so the line cannot delay by less than the reach ahead.
const KERNEL_HALF: usize = KERNEL_TAPS / 2;
/// The least delay the line can give, in samples.
pub(super) const MINIMUM_DELAY_SAMPLES: f32 = (KERNEL_HALF - 1) as f32;
/// The most delay the line can give, in samples.
pub(super) const MAXIMUM_DELAY_SAMPLES: f32 = (DELAY_BUF_SIZE - KERNEL_HALF - 1) as f32;

/// Fractions of a sample the kernel is tabulated at.
const PHASES: usize = 128;
const KAISER_BETA: f64 = 5.0;

/// Modified Bessel function of the first kind, order zero, by its series.
fn bessel_i0(x: f64) -> f64 {
    let mut sum = 1.0;
    let mut term = 1.0;
    for order in 1..40 {
        term *= (x / (2.0 * order as f64)).powi(2);
        sum += term;
    }
    sum
}

/// The interpolation kernel for each of the [`PHASES`] fractions, each
/// scaled to sum to one so that no fraction changes the level at 0 Hz.
fn kernels() -> &'static [[f32; KERNEL_TAPS]] {
    static KERNELS: OnceLock<Vec<[f32; KERNEL_TAPS]>> = OnceLock::new();
    KERNELS.get_or_init(|| {
        (0..PHASES)
            .map(|phase| {
                let fraction = phase as f64 / PHASES as f64;
                let mut kernel = [0.0f64; KERNEL_TAPS];
                for (tap, value) in kernel.iter_mut().enumerate() {
                    // Tap `tap` is the sample `tap + 1 - KERNEL_HALF` ahead of
                    // the one at the whole-sample delay.
                    let offset = tap as f64 + 1.0 - KERNEL_HALF as f64 - fraction;
                    let window_argument = (offset / KERNEL_HALF as f64).powi(2);
                    let window = bessel_i0(KAISER_BETA * (1.0 - window_argument).max(0.0).sqrt())
                        / bessel_i0(KAISER_BETA);
                    let sinc = if offset == 0.0 {
                        1.0
                    } else {
                        (std::f64::consts::PI * offset).sin() / (std::f64::consts::PI * offset)
                    };
                    *value = sinc * window;
                }
                let sum: f64 = kernel.iter().sum();
                kernel.map(|value| (value / sum) as f32)
            })
            .collect()
    })
}

/// Per-ear fractional delay line for ITD rendering.
pub(super) struct ItdDelay {
    buf: [f32; DELAY_BUF_SIZE],
    write_pos: usize,
    /// Current delay in fractional samples, smoothed toward target.
    delay_samples: f32,
    /// Target delay in fractional samples (the blended HRIR onset).
    target_delay_samples: f32,
    kernels: &'static [[f32; KERNEL_TAPS]],
}

impl ItdDelay {
    /// A line delaying by `delay_samples` from the start, as far as the line
    /// can.
    pub(super) fn new(delay_samples: f32) -> Self {
        let delay_samples = delay_samples.clamp(MINIMUM_DELAY_SAMPLES, MAXIMUM_DELAY_SAMPLES);
        Self {
            buf: [0.0; DELAY_BUF_SIZE],
            write_pos: 0,
            delay_samples,
            target_delay_samples: delay_samples,
            kernels: kernels(),
        }
    }

    /// Glide to `delay_samples`, clamped to what the line can give.
    pub(super) fn set_target(&mut self, delay_samples: f32) {
        self.target_delay_samples =
            delay_samples.clamp(MINIMUM_DELAY_SAMPLES, MAXIMUM_DELAY_SAMPLES);
    }

    /// Delay by `delay_samples` from now on, without a glide: for a line
    /// that has carried nothing yet.
    pub(super) fn start_at(&mut self, delay_samples: f32) {
        self.set_target(delay_samples);
        self.delay_samples = self.target_delay_samples;
    }

    /// Write a sample and read it back, delayed.
    #[inline]
    pub(super) fn process(&mut self, input: f32) -> f32 {
        self.buf[self.write_pos] = input;
        self.write_pos = (self.write_pos + 1) & DELAY_BUF_MASK;

        // Smooth delay changes to avoid clicks
        self.delay_samples += (self.target_delay_samples - self.delay_samples) * 0.01;

        // The delay in whole fractions of a sample, rounded to the nearest.
        let scaled = (self.delay_samples * PHASES as f32 + 0.5) as usize;
        let whole = scaled / PHASES;
        let kernel = &self.kernels[scaled % PHASES];

        // The newest sample is at `write_pos - 1`; the tap that is a sample
        // ahead of the centre reads one newer than the centre.
        let centre = self.write_pos + DELAY_BUF_SIZE - 1 - whole;
        let mut output = 0.0;
        for (tap, weight) in kernel.iter().enumerate() {
            output += weight * self.buf[(centre + KERNEL_HALF - 1 - tap) & DELAY_BUF_MASK];
        }
        output
    }

    pub(super) fn reset(&mut self) {
        self.buf.fill(0.0);
        self.write_pos = 0;
        self.delay_samples = self.target_delay_samples;
    }
}

#[cfg(test)]
mod tests;
