//! What the listener's device needs on top of the scene: the gain that makes
//! the scene's calibrated levels the levels heard from this device, and a
//! limiter for what is louder than the device can play.
//!
//! A scene is calibrated in dB SPL against its own full scale (often 114 dB
//! SPL: a source at 94 dB SPL plays at RMS 0.1). A laptop's speakers reach
//! about 80 dB SPL at full scale, so without this gain a 45 dB SPL meadow
//! comes out near 10 dB SPL: not heard. The session works the gain out from
//! the device's full scale (`output.calibration`); here it is applied.
//!
//! Raised that far, a loud scene goes past full scale. The limiter looks
//! [`LOOKAHEAD_SECONDS`] ahead, so its gain is already down when a peak
//! arrives, and lets it back up over [`RELEASE_SECONDS`]; the soft clip after
//! it catches what the one-pole attack leaves over. At a gain of exactly 1
//! (no calibration, every offline render) the stage is skipped: no delay, no
//! limiter, the samples untouched. Turning it on or off therefore drops or
//! inserts the look-ahead's 1.5 ms once; a setting changed by hand, not a
//! gain moved while it plays, so the tick that can leave is accepted.

use atrium_core::telemetry::MAX_CHANNELS;

use crate::pipeline::stages::soft_clip;

/// How far ahead the limiter looks (s).
pub(super) const LOOKAHEAD_SECONDS: f32 = 0.0015;

/// How long the limiter takes to let a held-down gain back up, as a time
/// constant (s): long enough not to pump at a low note's rate.
pub(super) const RELEASE_SECONDS: f32 = 0.2;

/// The peak the limiter holds the output under: −1 dBFS, under the soft
/// clip's knee (0.9), so a limited signal is not also bent.
pub(super) const LIMIT: f32 = 0.891_250_9;

/// The longest look-ahead in frames, at 192 kHz.
const MOST_LOOKAHEAD_FRAMES: usize = 289;

/// The device's gain and its limiter, allocated once.
pub struct DeviceLevel {
    /// The gain asked for.
    wanted: f32,
    /// The gain applied at the end of the last block: a change glides over
    /// one block, so it does not click.
    applied: f32,
    /// The limiter's gain, 0 to 1.
    limiter_gain: f32,
    /// The last frames, `MOST_LOOKAHEAD_FRAMES` of `MAX_CHANNELS` samples.
    delayed: Box<[f32]>,
    /// The loudest sample of each of those frames.
    peaks: Box<[f32]>,
    /// Where the next frame is written.
    write: usize,
    /// The channel count the delay line holds; another clears it.
    channels: usize,
}

impl Default for DeviceLevel {
    fn default() -> Self {
        Self {
            wanted: 1.0,
            applied: 1.0,
            limiter_gain: 1.0,
            delayed: vec![0.0; MOST_LOOKAHEAD_FRAMES * MAX_CHANNELS].into_boxed_slice(),
            peaks: vec![0.0; MOST_LOOKAHEAD_FRAMES].into_boxed_slice(),
            write: 0,
            channels: 0,
        }
    }
}

impl DeviceLevel {
    /// Raise (or lower) everything by `gain` from the next block on.
    pub fn set_gain(&mut self, gain: f32) {
        self.wanted = if gain.is_finite() && gain > 0.0 {
            gain
        } else {
            1.0
        };
    }

    /// The gain asked for.
    pub fn gain(&self) -> f32 {
        self.wanted
    }

    /// Apply the gain and the limiter to `output`, `channels` interleaved.
    pub fn process(&mut self, output: &mut [f32], channels: usize, sample_rate: f32) {
        if self.wanted == 1.0 && self.applied == 1.0 {
            // Uncalibrated: start clean the next time it is calibrated.
            if self.channels != 0 {
                self.clear(0);
            }
            return;
        }
        if channels == 0 || channels > MAX_CHANNELS {
            return;
        }
        if channels != self.channels {
            self.clear(channels);
        }
        let lookahead =
            ((LOOKAHEAD_SECONDS * sample_rate).round() as usize).clamp(1, MOST_LOOKAHEAD_FRAMES);
        // One pole that closes 99.9 % of a step within the look-ahead: at
        // 99 % a scene held down 16 dB still overshot −1 dBFS by 0.4 dB.
        let attack = 1.0 - (-6.9 / lookahead as f32).exp();
        let release = 1.0 - (-1.0 / (RELEASE_SECONDS * sample_rate.max(1.0))).exp();
        let frames = output.len() / channels;
        let glide = (self.wanted - self.applied) / frames.max(1) as f32;
        for frame in output.chunks_exact_mut(channels) {
            self.applied += glide;
            let mut loudest = 0.0f32;
            for sample in frame.iter_mut() {
                *sample *= self.applied;
                loudest = loudest.max(sample.abs());
            }
            // Hold the frame back by the look-ahead and keep its peak.
            let slot = self.write * MAX_CHANNELS;
            self.peaks[self.write] = loudest;
            let read = (self.write + MOST_LOOKAHEAD_FRAMES - lookahead) % MOST_LOOKAHEAD_FRAMES;
            for (channel, sample) in frame.iter_mut().enumerate() {
                let incoming = *sample;
                *sample = self.delayed[read * MAX_CHANNELS + channel];
                self.delayed[slot + channel] = incoming;
            }
            // The loudest frame between the one leaving and the one arriving.
            let mut held = 0.0f32;
            for back in 0..=lookahead {
                let index = (self.write + MOST_LOOKAHEAD_FRAMES - back) % MOST_LOOKAHEAD_FRAMES;
                held = held.max(self.peaks[index]);
            }
            self.write = (self.write + 1) % MOST_LOOKAHEAD_FRAMES;
            let target = if held > LIMIT { LIMIT / held } else { 1.0 };
            let coefficient = if target < self.limiter_gain {
                attack
            } else {
                release
            };
            self.limiter_gain += (target - self.limiter_gain) * coefficient;
            for sample in frame.iter_mut() {
                *sample = soft_clip(*sample * self.limiter_gain);
            }
        }
        self.applied = self.wanted;
    }

    /// Empty the delay line for `channels` channels.
    fn clear(&mut self, channels: usize) {
        self.delayed.fill(0.0);
        self.peaks.fill(0.0);
        self.write = 0;
        self.limiter_gain = 1.0;
        self.channels = channels;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;

    fn sine(frames: usize, amplitude: f32, frequency: f32) -> Vec<f32> {
        (0..frames)
            .flat_map(|frame| {
                let value =
                    amplitude * (std::f32::consts::TAU * frequency * frame as f32 / RATE).sin();
                [value, value]
            })
            .collect()
    }

    fn rms(samples: &[f32]) -> f32 {
        (samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len() as f32).sqrt()
    }

    /// Run `input` through in blocks of 512 frames.
    fn processed(level: &mut DeviceLevel, mut input: Vec<f32>) -> Vec<f32> {
        for block in input.chunks_mut(1024) {
            level.process(block, 2, RATE);
        }
        input
    }

    #[test]
    fn at_a_gain_of_one_the_samples_are_untouched() {
        let input = sine(4800, 0.99, 440.0);
        let output = processed(&mut DeviceLevel::default(), input.clone());
        assert_eq!(output, input);
    }

    /// A quiet scene raised 34 dB (114 dB SPL full scale on an 80 dB SPL
    /// laptop) comes out 34 dB louder, only delayed by the look-ahead.
    #[test]
    fn a_quiet_scene_is_raised_by_the_gain() {
        let gain = 10f32.powf(34.0 / 20.0);
        let mut level = DeviceLevel::default();
        level.set_gain(gain);
        // −70 dBFS RMS, as the soft wind plays.
        let input = sine(48_000, 10f32.powf(-67.0 / 20.0), 440.0);
        let output = processed(&mut level, input.clone());
        let settled = 4800 * 2;
        let raised = 20.0 * (rms(&output[settled..]) / rms(&input[settled..])).log10();
        assert!((raised - 34.0).abs() < 0.01, "raised {raised:.3} dB");
        let delay = (LOOKAHEAD_SECONDS * RATE).round() as usize;
        let after = output[(settled + delay * 2)..].iter().step_by(2);
        let before = input[settled..].iter().step_by(2);
        for (heard, played) in after.zip(before).take(1000) {
            assert!((heard - played * gain).abs() < 1e-6);
        }
    }

    /// Raised past full scale, a loud scene is held at −1 dBFS: no sample
    /// beyond it once the limiter has settled, and never beyond 1.
    #[test]
    fn a_loud_scene_is_held_under_full_scale() {
        let mut level = DeviceLevel::default();
        level.set_gain(10f32.powf(34.0 / 20.0));
        // −9 dBFS peaks, as the default scene's, raised to +25 dBFS.
        let output = processed(&mut level, sine(48_000, 0.35, 110.0));
        assert!(output.iter().all(|sample| sample.abs() <= 1.0));
        let settled = &output[4800 * 2..];
        let peak = settled
            .iter()
            .fold(0.0f32, |most, sample| most.max(sample.abs()));
        assert!(peak <= LIMIT * 1.001, "peak {peak}");
        assert!(
            peak > LIMIT * 0.97,
            "peak {peak}: held down more than it needs"
        );
    }

    /// A sudden loud burst after quiet: the look-ahead has the gain down
    /// before it arrives, so the soft clip barely bends it.
    #[test]
    fn a_sudden_burst_is_caught_by_the_lookahead() {
        let mut level = DeviceLevel::default();
        level.set_gain(10.0);
        let mut input = sine(4800, 0.001, 440.0);
        input.extend(sine(4800, 0.5, 440.0));
        let output = processed(&mut level, input);
        let peak = output
            .iter()
            .fold(0.0f32, |most, sample| most.max(sample.abs()));
        assert!(peak < 0.9 * 1.02, "peak {peak}");
    }

    /// The gain glides over a block: turning calibration on does not jump.
    #[test]
    fn a_change_of_gain_glides_over_a_block() {
        let mut level = DeviceLevel::default();
        level.set_gain(2.0);
        let mut block = vec![0.1f32; 1024];
        level.process(&mut block, 2, RATE);
        let delay = (LOOKAHEAD_SECONDS * RATE).round() as usize;
        let steps = block[delay * 2..]
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).abs());
        assert!(steps.fold(0.0f32, f32::max) < 0.001);
    }

    #[test]
    fn a_gain_that_is_not_a_number_is_one() {
        let mut level = DeviceLevel::default();
        level.set_gain(f32::NAN);
        assert_eq!(level.gain(), 1.0);
        level.set_gain(-2.0);
        assert_eq!(level.gain(), 1.0);
    }
}
