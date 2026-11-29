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

/// Frames per block of a stepped engine, as a device's callback buffer.
const STEPPED_BLOCK_FRAMES: usize = 512;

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

    /// The newest telemetry since the last call, or nothing if no frame has
    /// arrived since.
    pub fn latest_telemetry(&self) -> Option<Telemetry> {
        let mut telemetry = lock(&self.telemetry);
        let mut latest = None;
        while let Ok(frame) = telemetry.pop() {
            latest = Some(frame);
        }
        let mut report = Telemetry::from(latest.as_ref()?);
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
    /// channels, as the offline renderer assumes.
    Stepped { sample_rate: u32 },
}

/// What produces the sound of the scene that plays now.
pub(crate) enum RunningOutput {
    /// Held so the stream plays; dropping it stops the audio.
    Device { _stream: OutputThread },
    Stepped {
        /// Boxed: a scene is large next to the device's handle.
        output: Box<SteppedOutput>,
        sample_rate: u32,
    },
}

impl Driving {
    /// Build `document` for this way of driving: the planner on its own thread
    /// beside the device, or held for the stepped output to hand over.
    pub(crate) fn build(self, document: SceneConfig) -> Result<BuildResult, EngineError> {
        match self {
            Self::Device => document.build(),
            Self::Stepped { .. } => document.build_stepped(),
        }
        .map_err(|error| EngineError::Scene(error.to_string()))
    }
}

impl Engine {
    /// Render `seconds` of the scene that plays, from where it stands, and
    /// return the frames, interleaved, with the scene layout's channels. Time
    /// stands still between calls: edits made meanwhile are heard in the next
    /// call's first block, as in the first block after an audio callback. Rust
    /// only: nothing in the app asks for samples, so Kotlin does not carry it.
    ///
    /// Rendered in blocks of 512 frames, as a device asks for them, the last
    /// one partial; the same calls always give the same samples.
    ///
    /// # Panics
    ///
    /// On an engine that plays on the sound device, which produces its own
    /// samples in real time and has none to hand back.
    pub fn advance(&self, seconds: f64) -> Vec<f32> {
        let mut running = lock(&self.output);
        let RunningOutput::Stepped {
            output,
            sample_rate,
        } = &mut *running
        else {
            panic!("only a stepped engine can be advanced: the device plays by itself");
        };
        // A negative or NaN duration is no frames.
        let total_frames = (seconds * *sample_rate as f64).round() as usize;
        let channels = output.channels();
        let mut frames = vec![0.0f32; total_frames * channels];
        for block in frames.chunks_mut(STEPPED_BLOCK_FRAMES * channels) {
            output.render(block);
        }
        frames
    }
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
    stop: Option<mpsc::Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl OutputThread {
    pub(crate) fn start(
        scene: AudioScene,
        commands: rtrb::Consumer<Command>,
    ) -> Result<Self, EngineError> {
        let (stop, stopped) = mpsc::channel::<()>();
        let (started, start_result) = mpsc::channel::<Result<(usize, u32), String>>();
        let thread = std::thread::Builder::new()
            .name("atrium-output".into())
            .spawn(move || match CpalOutput.start(scene, commands) {
                Ok(stream) => {
                    let _ = started.send(Ok((stream.channels() as usize, stream.sample_rate())));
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
            Ok(Ok((device_channels, sample_rate))) => Ok(Self {
                device_channels,
                sample_rate,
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

    /// Plays under a second of sound at a quarter volume on the default
    /// output device: `cargo test -p atrium-session -- --ignored`.
    #[test]
    #[ignore = "plays audio on the default output device"]
    fn output_and_volume_change_while_playing() {
        std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
            .expect("repository root");
        let engine = Engine::new("scenes/frog.yaml".into()).expect("scene should play");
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
