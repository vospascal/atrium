//! A test sound from one loudspeaker alone, so a listener can tell each one
//! is where the setup says: a short bird call from a full-range speaker, a
//! soft low pulse from the subwoofer. The scene is ducked while it plays, and
//! it plays while the scene is paused too.
//!
//! It is mixed after the device's gain: a calibration that raises a quiet
//! scene by 30 dB must not raise the test sound with it. It is gentle on
//! purpose: a call peaking at [`CALL_PEAK`], a pulse at [`PULSE_PEAK`].
//!
//! The call is prepared once, off the audio thread ([`SpeakerTest::new`]);
//! playing it reads it at the scene's rate with linear interpolation, so
//! nothing is allocated or resampled per test.

use std::sync::Arc;

/// The call's loudest sample: −20 dBFS.
pub const CALL_PEAK: f32 = 0.1;

/// The longest call kept (s): long enough to recognise, short enough to
/// click through the speakers one after another.
pub const CALL_SECONDS: f32 = 1.2;

/// The pulse's loudest sample: −20 dBFS, as the call.
pub const PULSE_PEAK: f32 = 0.1;

/// The pulse's frequency (Hz): in every subwoofer's band, under the
/// crossover, and low enough not to be heard as a tone from the mains.
pub const PULSE_HZ: f32 = 55.0;

/// How long the pulse lasts (s), on a Hann envelope.
pub const PULSE_SECONDS: f32 = 0.8;

/// The scene's level while a test plays: −14 dB, so the test stands out
/// without the scene vanishing.
pub const DUCKED: f32 = 0.2;

/// How long the duck takes to go down and come back (s).
const DUCK_SECONDS: f32 = 0.15;

/// The fade at each end of the call (s), so it never clicks.
const CALL_FADE_SECONDS: f32 = 0.02;

/// What plays now.
#[derive(Clone, Copy, Debug)]
enum Sounding {
    /// The call from `channel`, `at` samples of the call in.
    Call { channel: usize, at: f64 },
    /// The pulse from `channel`, `at` seconds in.
    Pulse { channel: usize, at: f32 },
}

/// The prepared call and what plays now.
pub struct SpeakerTest {
    /// The call, mono, at `call_rate`, faded at both ends and at
    /// [`CALL_PEAK`]. Empty when there is none: then full-range speakers
    /// get the pulse an octave up instead.
    call: Arc<[f32]>,
    call_rate: f32,
    sounding: Option<Sounding>,
    /// The scene's gain now, gliding between 1 and [`DUCKED`].
    duck: f32,
}

impl Default for SpeakerTest {
    fn default() -> Self {
        Self::new(Arc::from(Vec::new()), 48_000.0)
    }
}

impl SpeakerTest {
    /// A test that plays `call` (prepared by [`prepare_call`]), recorded at
    /// `call_rate` Hz.
    pub fn new(call: Arc<[f32]>, call_rate: f32) -> Self {
        Self {
            call,
            call_rate,
            sounding: None,
            duck: 1.0,
        }
    }

    /// Play the test from output channel `channel`: the pulse when it is the
    /// subwoofer's (`lfe`), the call otherwise. A test already playing stops.
    pub fn start(&mut self, channel: usize, lfe: bool) {
        self.sounding = Some(if lfe || self.call.is_empty() {
            Sounding::Pulse { channel, at: 0.0 }
        } else {
            Sounding::Call { channel, at: 0.0 }
        });
    }

    /// Whether a test plays or the scene is still coming back from one.
    pub fn is_active(&self) -> bool {
        self.sounding.is_some() || self.duck < 1.0
    }

    /// Duck `output` (interleaved, `channels` wide) and add the test sound
    /// to its channel. Does nothing when no test plays and none just ended.
    pub fn mix(&mut self, output: &mut [f32], channels: usize, sample_rate: f32) {
        if !self.is_active() || channels == 0 {
            return;
        }
        let duck_step = (1.0 - DUCKED) / (DUCK_SECONDS * sample_rate.max(1.0));
        let call_step = f64::from(self.call_rate / sample_rate.max(1.0));
        for frame in output.chunks_exact_mut(channels) {
            let target = if self.sounding.is_some() { DUCKED } else { 1.0 };
            self.duck = if target < self.duck {
                (self.duck - duck_step).max(target)
            } else {
                (self.duck + duck_step).min(target)
            };
            for sample in frame.iter_mut() {
                *sample *= self.duck;
            }
            let Some(sounding) = self.sounding else {
                continue;
            };
            let (channel, value, next) = match sounding {
                Sounding::Call { channel, at } => {
                    let value = read(&self.call, at);
                    let next = at + call_step;
                    let more = next < (self.call.len() - 1) as f64;
                    (
                        channel,
                        value,
                        more.then_some(Sounding::Call { channel, at: next }),
                    )
                }
                Sounding::Pulse { channel, at } => {
                    let frequency = if self.call.is_empty() {
                        2.0 * PULSE_HZ
                    } else {
                        PULSE_HZ
                    };
                    let value = pulse(at, frequency);
                    let next = at + 1.0 / sample_rate.max(1.0);
                    (
                        channel,
                        value,
                        (next < PULSE_SECONDS).then_some(Sounding::Pulse { channel, at: next }),
                    )
                }
            };
            if let Some(sample) = frame.get_mut(channel) {
                *sample += value;
            }
            self.sounding = next;
        }
    }
}

/// `samples` at fractional position `at`, linearly interpolated.
fn read(samples: &[f32], at: f64) -> f32 {
    let index = at as usize;
    let fraction = (at - index as f64) as f32;
    let here = samples.get(index).copied().unwrap_or(0.0);
    let after = samples.get(index + 1).copied().unwrap_or(0.0);
    here + (after - here) * fraction
}

/// The pulse `at` seconds in: a sine at `frequency` under a Hann window
/// [`PULSE_SECONDS`] long, starting and ending at zero.
fn pulse(at: f32, frequency: f32) -> f32 {
    let window = 0.5 - 0.5 * (std::f32::consts::TAU * at / PULSE_SECONDS).cos();
    PULSE_PEAK * window * (std::f32::consts::TAU * frequency * at).sin()
}

/// A short call cut from a bird `recording` (mono, at `sample_rate`): from
/// where it first gets loud, at most [`CALL_SECONDS`], faded at both ends
/// and scaled to peak at [`CALL_PEAK`]. Silence gives nothing.
pub fn prepare_call(recording: &[f32], sample_rate: f32) -> Vec<f32> {
    let loudest = recording.iter().fold(0.0f32, |most, s| most.max(s.abs()));
    if loudest <= 0.0 || !loudest.is_finite() {
        return Vec::new();
    }
    // The onset: the first sample at a quarter of the loudest, less a little
    // so the call's own attack is kept.
    let lead = (0.03 * sample_rate) as usize;
    let onset = recording
        .iter()
        .position(|sample| sample.abs() >= 0.25 * loudest)
        .unwrap_or(0)
        .saturating_sub(lead);
    let length = ((CALL_SECONDS * sample_rate) as usize).min(recording.len() - onset);
    let mut call: Vec<f32> = recording[onset..onset + length].to_vec();
    let peak = call.iter().fold(0.0f32, |most, s| most.max(s.abs()));
    let fade = ((CALL_FADE_SECONDS * sample_rate) as usize).clamp(1, length.max(2) / 2);
    let count = call.len();
    for (index, sample) in call.iter_mut().enumerate() {
        let from_edge = index.min(count - 1 - index);
        let edge = if from_edge < fade {
            from_edge as f32 / fade as f32
        } else {
            1.0
        };
        *sample *= edge * CALL_PEAK / peak;
    }
    call
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;

    /// A tone burst after a second of silence, standing in for a bird.
    fn recording() -> Vec<f32> {
        (0..(3.0 * RATE) as usize)
            .map(|index| {
                let time = index as f32 / RATE;
                if time >= 1.0 {
                    0.8 * (std::f32::consts::TAU * 3000.0 * time).sin()
                } else {
                    0.0
                }
            })
            .collect()
    }

    fn largest_step(samples: &[f32]) -> f32 {
        samples
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).abs())
            .fold(0.0, f32::max)
    }

    #[test]
    fn the_call_starts_at_the_onset_peaks_gently_and_fades() {
        let call = prepare_call(&recording(), RATE);
        assert_eq!(call.len(), (CALL_SECONDS * RATE) as usize);
        let peak = call.iter().fold(0.0f32, |most, s| most.max(s.abs()));
        assert!((peak - CALL_PEAK).abs() < 1e-3, "{peak}");
        // 30 ms of lead before the burst: silence, then the call.
        assert!(call[..(0.025 * RATE) as usize].iter().all(|s| *s == 0.0));
        assert!(call[0] == 0.0 && call[call.len() - 1].abs() < 1e-3);
        assert!(prepare_call(&[0.0; 100], RATE).is_empty());
    }

    /// One channel plays the test and the others only the ducked scene;
    /// the scene comes back once it ends.
    fn run(lfe: bool, scene: f32) -> Vec<Vec<f32>> {
        let call: Arc<[f32]> = Arc::from(prepare_call(&recording(), RATE));
        let mut test = SpeakerTest::new(call, RATE);
        test.start(2, lfe);
        let channels = 6;
        let mut out = vec![Vec::new(); channels];
        for _ in 0..(2.0 * RATE) as usize / 480 {
            let mut block = vec![scene; 480 * channels];
            test.mix(&mut block, channels, RATE);
            for frame in block.chunks_exact(channels) {
                for (channel, sample) in frame.iter().enumerate() {
                    out[channel].push(*sample);
                }
            }
        }
        assert!(!test.is_active(), "done within two seconds");
        out
    }

    #[test]
    fn the_call_plays_from_its_channel_alone_and_the_scene_ducks() {
        let out = run(false, 0.5);
        let tail = (1.9 * RATE) as usize;
        for (channel, samples) in out.iter().enumerate() {
            assert!(largest_step(samples) < 0.05, "channel {channel} clicks");
            // The scene (0.5 everywhere) ducks to 0.1 and comes back.
            let least = samples.iter().fold(1.0f32, |least, s| least.min(*s));
            if channel != 2 {
                assert!((least - 0.5 * DUCKED).abs() < 1e-4, "{channel}: {least}");
            }
            assert!((samples[tail] - 0.5).abs() < 1e-4, "{channel} came back");
        }
        let moving = |samples: &[f32]| largest_step(samples) > 0.01;
        assert!(moving(&out[2]));
        assert!(out.iter().enumerate().all(|(c, s)| c == 2 || !moving(s)));
    }

    #[test]
    fn the_subwoofer_gets_a_soft_low_pulse() {
        let out = run(true, 0.0);
        let pulse = &out[2];
        assert!(out
            .iter()
            .enumerate()
            .all(|(c, s)| c == 2 || s.iter().all(|x| *x == 0.0)));
        let peak = pulse[..(PULSE_SECONDS * RATE) as usize]
            .iter()
            .fold(0.0f32, |most, s| most.max(s.abs()));
        assert!(peak <= PULSE_PEAK && peak > 0.9 * PULSE_PEAK, "{peak}");
        // Zero crossings over the pulse: 2 × 55 Hz × 0.8 s, give or take.
        let crossings = pulse[100..(PULSE_SECONDS * RATE) as usize - 100]
            .windows(2)
            .filter(|pair| (pair[0] < 0.0) != (pair[1] < 0.0))
            .count();
        assert!((80..=96).contains(&crossings), "{crossings}");
    }
}
