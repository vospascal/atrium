//! The output: which outputs it can play, its volume, what the audio thread
//! reports back, and what produces the sound, the sound device (the thread
//! that holds its stream) or the caller, stepping time.

use std::sync::mpsc;
use std::thread::JoinHandle;

use atrium::audio::output::{AudioOutput, CpalOutput};
use atrium::audio::stepped_output::SteppedOutput;
use atrium::config::{BuildResult, SceneConfig};
use atrium::engine::scene::AudioScene;
use atrium_core::commands::Command;

use super::{lock, Engine};
use crate::api::{EngineError, Probe, Telemetry};
use crate::head_tracking::HeadTrackingStatus;
use crate::output::Output;

/// What the output is: the device, or a stepped session's stand-in for one.
/// Rust only; `output.device` is the query that gives it as JSON.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct OutputDevice {
    /// The sound device's name, or `stepped (no sound device)`.
    pub name: String,
    /// The rate the output renders at (Hz).
    pub sample_rate: u32,
    /// Channels in each frame the output plays, which the scene's layout
    /// and the device decide.
    pub channels: usize,
    /// Whether the caller moves time on (`Engine::stepped`) and no device
    /// plays: such a session can be advanced, and a device one cannot.
    pub stepped: bool,
    /// A name for each channel, in order, as a meter is labelled.
    pub channel_labels: Vec<String>,
    /// The names of the stages after the render mode, in the order the sound
    /// passes through them.
    pub stages: Vec<String>,
}

#[uniffi::export]
impl Engine {
    /// The outputs this scene can play on the opened device.
    pub fn outputs(&self) -> Vec<Output> {
        lock(&self.outputs).clone()
    }

    /// Which parts of the render reach the output now.
    pub fn probe(&self) -> Probe {
        lock(&self.scene).probe.into()
    }

    /// The newest telemetry: the audio thread's latest frame, whenever it is
    /// asked and however long since it was last, or nothing before the first
    /// frame has been rendered. Asked twice with no sound rendered between, it
    /// gives the same frame.
    pub fn latest_telemetry(&self) -> Option<Telemetry> {
        let frame = lock(&self.telemetry).newest()?;
        let clock_seconds = frame.clock_samples as f64 / lock(&self.device).sample_rate as f64;
        let mut report = {
            let scene = lock(&self.scene);
            Telemetry::of(&frame, |slot| {
                scene
                    .description
                    .sources
                    .iter()
                    .find(|sound| sound.slot == slot)
                    .map(|sound| sound.id.clone())
            })
        };
        {
            let scene = lock(&self.scene);
            lock(&self.level_meters).update(
                &mut report.sources,
                |sound| {
                    scene
                        .description
                        .sources
                        .iter()
                        .find(|described| described.id == sound)
                        .map(|described| described.spl)
                },
                self.paused.load(std::sync::atomic::Ordering::Relaxed),
                clock_seconds,
            );
        }
        report.scene_seconds = self.planner().scene_seconds_at(frame.clock_samples);
        report.head_tracking = match lock(&self.head_tracking).as_ref() {
            None => HeadTrackingStatus::Off,
            Some(tracking) if tracking.is_receiving() => HeadTrackingStatus::Receiving,
            Some(_) => HeadTrackingStatus::Waiting,
        };
        Some(report)
    }
}

/// The two commands that switch the audio thread to `output`, in the order
/// they must arrive.
pub(crate) fn output_commands(output: Output) -> [Command; 2] {
    [
        Command::SetChannelMode {
            mode: output.channel_mode.into(),
        },
        Command::SetRenderMode {
            mode: output.render_mode.into(),
        },
    ]
}

/// How the engine's sound is produced. Chosen when the engine is made and
/// kept for its lifetime, so a scene built again (a new place) is driven as the
/// first was.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Driving {
    /// The default sound device, in real time.
    Device,
    /// The caller, who advances time with [`Engine::advance`] and receives the
    /// samples: no device is opened. The output has the scene layout's
    /// channels, as the offline renderer assumes, and is rendered in blocks of
    /// `block_frames`, as a device's callback buffer.
    Stepped {
        sample_rate: u32,
        block_frames: usize,
    },
}

/// What produces the sound of the scene that plays now.
pub(crate) enum RunningOutput {
    /// Held so the stream plays; dropping it stops the audio.
    Device { _stream: OutputThread },
    /// Held so the receiver plays; dropping it ends the stream.
    Receiver {
        _stream: super::receiver::ReceiverThread,
    },
    Stepped {
        /// Boxed: a scene is large next to the device's handle.
        output: Box<SteppedOutput>,
        sample_rate: u32,
        block_frames: usize,
    },
}

impl Driving {
    /// Build `document` for this way of driving: the planner on its own thread
    /// beside the device, or held for the output to hand over when the caller
    /// or a `receiver`'s thread renders it: a music input takes two
    /// channels, a video input the scene's own layout.
    pub(crate) fn build(
        self,
        mut document: SceneConfig,
        receiver: Option<&atrium_stream::Receiver>,
    ) -> Result<BuildResult, EngineError> {
        match (self, receiver) {
            (Self::Device, None) => document.build(),
            (Self::Device, Some(receiver)) => {
                if !super::receiver::takes_surround(receiver) {
                    crate::receivers::fit_to_stereo(&mut document);
                }
                document.build_stepped()
            }
            (Self::Stepped { .. }, _) => document.build_stepped(),
        }
        .map_err(|error| EngineError::Scene(error.to_string()))
    }
}

impl Engine {
    /// What the output is now: its device, rate and channels. Rust only.
    pub fn output_device(&self) -> OutputDevice {
        lock(&self.device).clone()
    }

    /// Whether the caller moves time on and no sound device plays.
    pub(crate) fn is_stepped(&self) -> bool {
        matches!(self.driving, Driving::Stepped { .. })
    }

    /// The frames of one block a stepped engine renders at a time, or none for
    /// a device, whose callback decides.
    pub(crate) fn stepped_block_frames(&self) -> Option<usize> {
        match self.driving {
            Driving::Stepped { block_frames, .. } => Some(block_frames),
            Driving::Device => None,
        }
    }

    /// Render `seconds` of the scene that plays, from where it stands, and
    /// return the frames, interleaved, with the scene layout's channels: the
    /// frames of [`Engine::advance_frames`] that `seconds` come to at the
    /// output's rate, rounded to a whole frame. A negative or NaN duration is
    /// no frames.
    ///
    /// # Panics
    ///
    /// On an engine that plays on the sound device, which produces its own
    /// samples in real time and has none to hand back.
    pub fn advance(&self, seconds: f64) -> Vec<f32> {
        let sample_rate = match &*lock(&self.output) {
            RunningOutput::Stepped { sample_rate, .. } => *sample_rate,
            RunningOutput::Device { .. } | RunningOutput::Receiver { .. } => only_stepped(),
        };
        self.advance_frames((seconds * sample_rate as f64).round() as usize)
    }

    /// How many channels each frame of [`Engine::advance`] has: the scene
    /// layout's, 2 for headphones and stereo, 6 for quad and 5.1. Rust only.
    ///
    /// # Panics
    ///
    /// On an engine that plays on the sound device.
    pub fn frame_channels(&self) -> usize {
        match &*lock(&self.output) {
            RunningOutput::Stepped { output, .. } => output.channels(),
            RunningOutput::Device { .. } | RunningOutput::Receiver { .. } => only_stepped(),
        }
    }

    /// Render the next `frames` frames of the scene that plays, from where it
    /// stands, and return them interleaved, with the scene layout's channels.
    /// Time stands still between calls: edits made meanwhile are heard in the
    /// next call's first block, as in the first block after an audio
    /// callback. Rust only: nothing in the app asks for samples, so Kotlin
    /// does not carry it.
    ///
    /// Rendered in blocks of the size the engine was made with, the last one
    /// partial; the same calls always give the same samples.
    ///
    /// # Panics
    ///
    /// On an engine that plays on the sound device, which produces its own
    /// samples in real time and has none to hand back.
    pub fn advance_frames(&self, frames: usize) -> Vec<f32> {
        let mut running = lock(&self.output);
        let RunningOutput::Stepped {
            output,
            block_frames,
            ..
        } = &mut *running
        else {
            only_stepped()
        };
        let channels = output.channels();
        let mut rendered = vec![0.0f32; frames * channels];
        for block in rendered.chunks_mut(*block_frames * channels) {
            output.render(block);
        }
        rendered
    }
}

fn only_stepped() -> ! {
    panic!("only a stepped engine can be advanced: the device plays by itself");
}

/// The thread that owns the audio stream.
///
/// `cpal::Stream` is not `Send` on Apple platforms, so it cannot live in the
/// `Send + Sync` engine object. It is created, held and dropped on this
/// thread, which waits for the engine to let go of `stop`.
pub(crate) struct OutputThread {
    /// Channels the stream opened with.
    pub(crate) device_channels: usize,
    /// The rate the stream opened at (Hz).
    pub(crate) sample_rate: u32,
    /// The device's name.
    pub(crate) device_name: String,
    stop: Option<mpsc::Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl OutputThread {
    pub(crate) fn start(
        scene: AudioScene,
        commands: rtrb::Consumer<Command>,
    ) -> Result<Self, EngineError> {
        let (stop, stopped) = mpsc::channel::<()>();
        let (started, start_result) = mpsc::channel::<Result<(usize, u32, String), String>>();
        let thread = std::thread::Builder::new()
            .name("atrium-output".into())
            .spawn(move || match CpalOutput.start(scene, commands) {
                Ok(stream) => {
                    let _ = started.send(Ok((
                        stream.channels() as usize,
                        stream.sample_rate(),
                        stream.device_name().to_owned(),
                    )));
                    // Returns when the engine drops `stop`.
                    let _ = stopped.recv();
                    drop(stream);
                }
                Err(error) => {
                    let _ = started.send(Err(error.to_string()));
                }
            })
            .map_err(|error| EngineError::Audio(error.to_string()))?;

        match start_result.recv() {
            Ok(Ok((device_channels, sample_rate, device_name))) => Ok(Self {
                device_channels,
                sample_rate,
                device_name,
                stop: Some(stop),
                thread: Some(thread),
            }),
            Ok(Err(reason)) => {
                let _ = thread.join();
                Err(EngineError::Audio(reason))
            }
            Err(_) => {
                let _ = thread.join();
                Err(EngineError::Audio(
                    "output thread exited while starting".into(),
                ))
            }
        }
    }
}

impl Drop for OutputThread {
    fn drop(&mut self) {
        drop(self.stop.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::{quiet, run, stepped, undo};
    use super::*;
    use crate::output::{ChannelMode, RenderMode};
    use crate::Command;
    use std::time::{Duration, Instant};

    /// A stepped engine is made with a rate and a block it can render at,
    /// and advanced by frames or by seconds: the same frames, on the scene
    /// layout's channels, a block at a time.
    #[test]
    fn a_stepped_engine_has_the_rate_and_block_it_was_given() {
        let load = || atrium::config::SceneConfig::load("scenes/frog.yaml").expect("reads");
        std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
            .expect("repository root");
        for (sample_rate, block_frames) in
            [(7_999, 512), (384_001, 512), (48_000, 0), (48_000, 8_193)]
        {
            assert!(
                matches!(
                    Engine::stepped(load(), sample_rate, block_frames),
                    Err(EngineError::Audio(_))
                ),
                "{sample_rate} Hz in blocks of {block_frames}"
            );
        }
        let engine = Engine::stepped(load(), 16_000, 100).expect("a rate and a block");
        let channels = engine.frame_channels();
        assert_eq!(channels, 2, "the frog scene is on headphones");
        assert_eq!(engine.advance_frames(250).len(), 250 * channels);
        assert_eq!(engine.advance(0.5).len(), 8_000 * channels);
        assert_eq!(engine.advance(-1.0).len(), 0);
        assert_eq!(engine.advance_frames(0).len(), 0);
    }

    /// A probe is the listener's, like a mute: a scene starts whole, the
    /// probe set is the probe read, and undo leaves it alone. At zero volume.
    #[test]
    fn a_probe_is_the_listeners_and_outlives_undo() {
        let engine = stepped("scenes/frog.yaml");
        quiet(&engine);
        let whole: Probe = atrium_core::probe::Probe::WHOLE.into();
        assert_eq!(engine.probe(), whole);

        let reverb_from_one_ear = Probe {
            direct: false,
            reflections: false,
            ambient: false,
            moving_air: false,
            only_channel: Some(1),
            ..whole
        };
        let outcome = run(
            &engine,
            Command::SoundLevel {
                sound: engine.scene().sources[0].id.clone(),
                level_db: 71.0,
            },
        );
        assert!(outcome.changed);
        let outcome = run(
            &engine,
            Command::OutputProbe {
                probe: reverb_from_one_ear,
            },
        );
        assert!(!outcome.changed, "a probe is not in the scene");
        assert_eq!(engine.probe(), reverb_from_one_ear);
        assert!(undo(&engine));
        assert_eq!(
            engine.probe(),
            reverb_from_one_ear,
            "undo left the probe alone"
        );
        run(&engine, Command::OutputProbe { probe: whole });
        assert_eq!(engine.probe(), whole);
    }

    fn rms_db(samples: &[f32]) -> f64 {
        let power = samples
            .iter()
            .map(|&sample| f64::from(sample).powi(2))
            .sum::<f64>()
            / samples.len() as f64;
        10.0 * power.log10()
    }

    /// The soft wind is calibrated to a full scale of 114 dB SPL and plays
    /// near −70 dBFS: on a laptop that plays full scale at 80 dB SPL it is
    /// raised 34 dB, so it is heard at its 41 dB SPL; taken away, it is the
    /// scene's own level again. Two engines of one scene play the same
    /// samples, so the difference is the gain alone (and the limiter's
    /// look-ahead, 72 frames, under the half second skipped).
    #[test]
    fn a_calibrated_output_is_raised_by_the_scenes_full_scale_less_the_devices() {
        let plain = stepped("scenes/soft-wind-only.yaml");
        let calibrated = stepped("scenes/soft-wind-only.yaml");
        run(
            &calibrated,
            Command::OutputCalibration {
                full_scale_db_spl: Some(80.0),
            },
        );
        let skipped = 48_000; // a second of two channels
        let heard = rms_db(&plain.advance(3.0)[skipped..]);
        let raised = rms_db(&calibrated.advance(3.0)[skipped..]);
        assert!(heard < -60.0, "the wind plays at {heard:.1} dBFS");
        assert!(
            (raised - heard - 34.0).abs() < 0.05,
            "raised {:.2} dB",
            raised - heard
        );
        run(
            &calibrated,
            Command::OutputCalibration {
                full_scale_db_spl: None,
            },
        );
        let back = rms_db(&calibrated.advance(3.0)[skipped..]);
        let plain_again = rms_db(&plain.advance(3.0)[skipped..]);
        assert!(
            (back - plain_again).abs() < 0.05,
            "{back:.2} against {plain_again:.2}"
        );
    }

    #[test]
    fn a_device_is_said_to_play_full_scale_between_40_and_140_db_spl() {
        let engine = stepped("scenes/soft-wind-only.yaml");
        for level in [39.0, 141.0, f32::NAN] {
            assert!(engine
                .execute(Command::OutputCalibration {
                    full_scale_db_spl: Some(level),
                })
                .is_err());
        }
        let outcome = run(
            &engine,
            Command::OutputCalibration {
                full_scale_db_spl: Some(100.0),
            },
        );
        assert!(
            !outcome.changed,
            "the device's calibration is not in the scene"
        );
        assert_eq!(outcome.step, None);
    }

    /// Plays under a second of sound at a quarter volume on the default
    /// output device: `cargo test -p atrium-session -- --ignored`.
    #[test]
    #[ignore = "plays audio on the default output device"]
    fn output_and_volume_change_while_playing() {
        std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
            .expect("repository root");
        let engine = Engine::new("scenes/frog.yaml".into(), None, None).expect("scene should play");
        let outputs = engine.outputs();
        let target = *outputs
            .last()
            .expect("every device plays at least one output");
        run(&engine, Command::OutputVolume { volume: 0.25 });
        run(&engine, Command::OutputSelect { output: target });

        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            if let Some(telemetry) = engine.latest_telemetry() {
                if telemetry.output == target && telemetry.volume == 0.25 {
                    break;
                }
            }
            assert!(
                Instant::now() < deadline,
                "engine never reported {target:?} at 0.25"
            );
            std::thread::sleep(Duration::from_millis(20));
        }

        let surround = Output {
            render_mode: RenderMode::Vbap,
            channel_mode: ChannelMode::Surround51,
        };
        if !outputs.contains(&surround) {
            assert!(matches!(
                engine.execute(Command::OutputSelect { output: surround }),
                Err(EngineError::UnplayableOutput)
            ));
        }
    }
}
