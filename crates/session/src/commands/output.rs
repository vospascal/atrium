//! The listener's output: its listening setup (speakers in a room or
//! headphones) and where it plays (this computer or a receiver), which
//! speakers play, how loud, which parts of the render are
//! heard, and a test sound from one speaker alone.

use atrium_core::commands::Command as AudioCommand;

use super::validate::{number, number_within};
use crate::api::{EngineError, Probe};
use crate::engine::device::output_commands;
use crate::engine::{lock, Engine};
use crate::listening_setup::{ListeningSetup, SpeakerChannel};
use crate::output::Output;

/// Whether `output.volume` can run: the volume is a number.
pub(super) fn check_volume(volume: f32) -> Result<(), EngineError> {
    number("volume", volume).map(drop)
}

/// The quietest and loudest full scale a device can be said to play (dB
/// SPL): a whisper at full scale is no device, and past 140 dB SPL no ear.
pub(crate) const DEVICE_FULL_SCALE_RANGE: (f32, f32) = (40.0, 140.0);

/// Whether `output.calibration` can run: no calibration, or a full scale
/// within [`DEVICE_FULL_SCALE_RANGE`].
pub(super) fn check_calibration(full_scale_db_spl: Option<f32>) -> Result<(), EngineError> {
    let (quietest, loudest) = DEVICE_FULL_SCALE_RANGE;
    full_scale_db_spl.map_or(Ok(()), |level| {
        number_within("full_scale_db_spl", level, quietest, loudest).map(drop)
    })
}

/// The gain that makes a scene whose full scale is `scene_full_scale_db_spl`
/// heard at its level from a device that plays full scale at
/// `device_full_scale_db_spl`: 114 on 80 is +34 dB, 50.1 times.
pub(crate) fn device_gain(
    scene_full_scale_db_spl: f64,
    device_full_scale_db_spl: Option<f32>,
) -> f32 {
    device_full_scale_db_spl.map_or(1.0, |device| {
        10f64.powf((scene_full_scale_db_spl - f64::from(device)) / 20.0) as f32
    })
}

impl Engine {
    /// Switch to `output` while playing. Both halves take effect in the same
    /// audio callback, so no buffer is rendered with a mismatched pair. An
    /// output that is not one of `Engine::outputs` is refused with
    /// `EngineError::UnplayableOutput`.
    pub(super) fn output_select(&self, output: Output) -> Result<(), EngineError> {
        let mut scene = lock(&self.scene);
        let mut commands = lock(&self.commands);
        if commands.slots() < 2 {
            return Err(EngineError::CommandQueueFull);
        }
        for command in output_commands(output) {
            let _ = commands.push(command);
        }
        scene.output = Some(output);
        Ok(())
    }

    /// Set the master gain; `volume` is from 0 to 1, and one beyond is
    /// brought to the nearest.
    pub(super) fn output_volume(&self, volume: f32) -> Result<(), EngineError> {
        let gain = volume.clamp(0.0, 1.0);
        let mut scene = lock(&self.scene);
        self.command(AudioCommand::SetMasterGain { gain })?;
        scene.volume = Some(gain);
        Ok(())
    }

    /// Raise the output so the scene is heard at its calibrated level from a
    /// device that plays full scale at `full_scale_db_spl` dB SPL, or with
    /// `None` leave it as the scene's own.
    pub(super) fn output_calibration(
        &self,
        full_scale_db_spl: Option<f32>,
    ) -> Result<(), EngineError> {
        let scene = lock(&self.scene);
        let gain = device_gain(
            scene.document.normalization.full_scale_db_spl(),
            full_scale_db_spl,
        );
        self.command(AudioCommand::SetDeviceGain { gain })
    }

    /// Whether `output.select` can run: the output is one of the scene's
    /// `Engine::outputs`.
    pub(super) fn check_output(&self, output: Output) -> Result<(), EngineError> {
        if lock(&self.outputs).contains(&output) {
            Ok(())
        } else {
            Err(EngineError::UnplayableOutput)
        }
    }

    /// Play every scene on `setup` (none: the scene file's own speakers),
    /// sent to the receiver `play_on` names (none: this computer): the scene
    /// is built again for it, as for a new place, and plays on from the same
    /// moment. An output chosen by hand (`output.select`) gives way to the
    /// setup's. A receiver that cannot be found or does not take the stream
    /// is refused, and what played before plays on.
    pub(super) fn output_listen(
        &self,
        setup: Option<ListeningSetup>,
        play_on: Option<String>,
    ) -> Result<(), EngineError> {
        let chosen = play_on
            .as_deref()
            .map(crate::receivers::find)
            .transpose()
            .map_err(EngineError::Audio)?;
        let mut edits = lock(&self.edits);
        let mut scene = lock(&self.scene);
        let earlier_receiver = std::mem::replace(&mut *lock(&self.receiver), chosen);
        let earlier_setup = std::mem::replace(&mut *lock(&self.setup), setup);
        let earlier_output = scene.output.take();
        let document = scene.document.clone();
        self.play_place(&mut edits, &mut scene, document)
            .inspect_err(|_| {
                *lock(&self.receiver) = earlier_receiver;
                *lock(&self.setup) = earlier_setup;
                scene.output = earlier_output;
            })
    }

    /// Whether `output.listen` can run: the setup can be played, and a
    /// session the caller steps has no output to hand to a receiver.
    pub(super) fn check_output_listen(
        &self,
        setup: Option<&ListeningSetup>,
        play_on: Option<&str>,
    ) -> Result<(), EngineError> {
        if let Some(setup) = setup {
            setup.check().map_err(EngineError::Audio)?;
        }
        match play_on {
            Some(_) if self.is_stepped() => Err(EngineError::Audio(
                "a stepped session plays on no device, so not on a receiver either".into(),
            )),
            Some(name) if name.trim().is_empty() => {
                Err(EngineError::Audio("name the receiver to play on".into()))
            }
            _ => Ok(()),
        }
    }

    /// Play the test sound from `channel`'s speaker alone.
    pub(super) fn output_test_speaker(&self, channel: SpeakerChannel) -> Result<(), EngineError> {
        self.command(AudioCommand::TestSpeaker {
            channel: channel.output_channel(),
        })
    }

    /// Whether `output.test_speaker` can run: the scene plays that speaker.
    pub(super) fn check_test_speaker(&self, channel: SpeakerChannel) -> Result<(), EngineError> {
        let output_channel = u16::from(channel.output_channel());
        let plays = lock(&self.scene)
            .description
            .speakers
            .iter()
            .any(|speaker| speaker.channel == output_channel)
            || (channel == SpeakerChannel::Subwoofer
                && lock(&self.device)
                    .channel_labels
                    .iter()
                    .any(|label| label == "LFE"));
        if plays && usize::from(channel.output_channel()) < lock(&self.device).channels {
            Ok(())
        } else {
            Err(EngineError::Audio(format!(
                "the output plays no {} speaker",
                channel.label()
            )))
        }
    }

    /// Let only the parts of the render `probe` names reach the output, to
    /// listen to one at a time: the direct sound, the reflections, the late
    /// reverb or the ambient sounds, with single effects of the air and the
    /// ground on or off, from every output channel or one alone. Nothing
    /// else about the scene changes, so the parts heard alone add up to the
    /// whole. A hidden part fades out and back in within one audio callback.
    pub(super) fn output_probe(&self, probe: Probe) -> Result<(), EngineError> {
        let mut scene = lock(&self.scene);
        let probe: atrium_core::probe::Probe = probe.into();
        self.command(AudioCommand::SetProbe { probe })?;
        scene.probe = probe;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::device_gain;
    use crate::engine::test_support::{quiet, run, stepped};
    use crate::listening_setup::{
        setup_for_headphones, setup_for_speakers, OutputMode, Renderer, SpeakerPlacement,
        LIVING_ROOM,
    };
    use crate::{ChannelMode, Command, RenderMode, SpeakerChannel};

    fn listen(setup: Option<crate::ListeningSetup>) -> Command {
        Command::OutputListen {
            setup,
            play_on: None,
        }
    }

    /// The loudest sample of each channel in `samples`, `channels` wide.
    fn channel_peaks(samples: &[f32], channels: usize) -> Vec<f32> {
        let mut peaks = vec![0.0f32; channels];
        for frame in samples.chunks_exact(channels) {
            for (peak, sample) in peaks.iter_mut().zip(frame) {
                *peak = peak.max(sample.abs());
            }
        }
        peaks
    }

    /// A stereo scene played on a 5.1 setup is built for its six speakers,
    /// where the setup puts them, rendered by panning round the listener; a
    /// centre moved by hand is where the scene says it is. Headphones make
    /// it binaural, and no setup gives the file's own speakers back.
    #[test]
    fn a_setup_builds_every_scene_for_its_speakers() {
        let engine = stepped("scenes/meadow-birds.yaml");
        quiet(&engine);
        let mut setup =
            setup_for_speakers("Living room".into(), OutputMode::Surround51, LIVING_ROOM);
        let seat = setup.seat;
        let mut speakers = setup.speakers(ChannelMode::Surround51);
        for speaker in &mut speakers {
            if speaker.channel == SpeakerChannel::Centre {
                speaker.position.x = seat.x + 0.4;
            }
        }
        setup.placements.push(SpeakerPlacement {
            layout: ChannelMode::Surround51,
            speakers,
        });
        run(&engine, listen(Some(setup.clone())));
        assert_eq!(engine.output_device().channels, 6);
        let scene = engine.scene();
        let centre = scene
            .speakers
            .iter()
            .find(|speaker| speaker.channel == 2)
            .unwrap();
        assert!(
            (centre.position.x - scene.listener.x - 0.4).abs() < 1e-3,
            "{centre:?}"
        );
        let telemetry = crate::engine::test_support::telemetry_when(&engine, |_| true);
        assert_eq!(telemetry.output.render_mode, RenderMode::Vbap);
        assert_eq!(telemetry.output.channel_mode, ChannelMode::Surround51);

        // The renderer chosen by hand, not Automatic's.
        setup.renderer = Renderer::Dbap;
        run(&engine, listen(Some(setup)));
        let telemetry = crate::engine::test_support::telemetry_when(&engine, |telemetry| {
            telemetry.output.render_mode == RenderMode::Dbap
        });
        assert_eq!(telemetry.output.channel_mode, ChannelMode::Surround51);

        run(&engine, listen(Some(setup_for_headphones("Ears".into()))));
        assert_eq!(engine.output_device().channels, 2);
        let telemetry = crate::engine::test_support::telemetry_when(&engine, |telemetry| {
            telemetry.output.render_mode == RenderMode::Hrtf
        });
        assert_eq!(telemetry.output.channel_mode, ChannelMode::Stereo);
        run(&engine, listen(None));
        assert!(engine.scene().speakers.len() >= 2);
    }

    /// 2.1 is the pair and the subwoofer: six channels, no centre, the
    /// subwoofer's test sounding from channel 3 alone (the scene is quiet).
    #[test]
    fn two_one_plays_a_pair_and_a_subwoofer() {
        let engine = stepped("scenes/meadow-birds.yaml");
        quiet(&engine);
        run(
            &engine,
            listen(Some(setup_for_speakers(
                "Desk".into(),
                OutputMode::Stereo21,
                LIVING_ROOM,
            ))),
        );
        assert_eq!(engine.output_device().channels, 6);
        let telemetry = crate::engine::test_support::telemetry_when(&engine, |_| true);
        assert_eq!(telemetry.output.channel_mode, ChannelMode::Stereo21);
        assert_eq!(telemetry.output.render_mode, RenderMode::Dbap);
        assert!(engine
            .execute(Command::OutputTestSpeaker {
                channel: SpeakerChannel::Centre
            })
            .is_err());
        run(&engine, Command::TransportPause { paused: true });
        engine.advance(0.2);
        run(
            &engine,
            Command::OutputTestSpeaker {
                channel: SpeakerChannel::Subwoofer,
            },
        );
        let peaks = channel_peaks(&engine.advance(1.5), 6);
        assert!(peaks[3] > 0.05, "{peaks:?}");
        assert_eq!([peaks[0], peaks[1], peaks[2]], [0.0; 3], "{peaks:?}");
    }

    /// A renderer that cannot draw the layout is refused with its reason.
    #[test]
    fn a_renderer_the_layout_cannot_take_is_refused() {
        let engine = stepped("scenes/meadow-birds.yaml");
        let mut desk = setup_for_speakers("Desk".into(), OutputMode::Stereo, LIVING_ROOM);
        desk.renderer = Renderer::Vbap;
        let refusal = engine.execute(listen(Some(desk))).unwrap_err().to_string();
        assert!(refusal.contains("three or more"), "{refusal}");
    }

    /// Clicking a speaker sounds from it alone, after the volume (here
    /// nothing) and while paused; a speaker the setup lacks is refused.
    #[test]
    fn a_speaker_test_sounds_from_that_speaker_alone() {
        let engine = stepped("scenes/meadow-birds.yaml");
        quiet(&engine);
        run(
            &engine,
            listen(Some(setup_for_speakers(
                "Living room".into(),
                OutputMode::Surround51,
                LIVING_ROOM,
            ))),
        );
        run(&engine, Command::TransportPause { paused: true });
        engine.advance(0.2);
        for (channel, index) in [
            (SpeakerChannel::Centre, 2),
            (SpeakerChannel::Subwoofer, 3),
            (SpeakerChannel::RightSurround, 5),
        ] {
            run(&engine, Command::OutputTestSpeaker { channel });
            let peaks = channel_peaks(&engine.advance(1.5), 6);
            println!("{channel:?}: {peaks:?}");
            for (other, peak) in peaks.iter().enumerate() {
                if other == index {
                    assert!(*peak > 0.05 && *peak <= 0.1001, "{channel:?}: {peak}");
                } else {
                    assert_eq!(*peak, 0.0, "{channel:?} leaks into {other}");
                }
            }
        }
        run(
            &engine,
            listen(Some(setup_for_speakers(
                "Desk".into(),
                OutputMode::Stereo,
                LIVING_ROOM,
            ))),
        );
        assert!(engine
            .execute(Command::OutputTestSpeaker {
                channel: SpeakerChannel::Centre
            })
            .is_err());
        run(
            &engine,
            Command::OutputTestSpeaker {
                channel: SpeakerChannel::Right,
            },
        );
    }

    /// 114 dB SPL on a laptop's 80 is +34 dB; on headphones' 100, +14; no
    /// calibration, nothing.
    #[test]
    fn the_device_gain_is_the_scenes_full_scale_less_the_devices() {
        let decibels = |gain: f32| 20.0 * gain.log10();
        assert!((decibels(device_gain(114.0, Some(80.0))) - 34.0).abs() < 1e-4);
        assert!((decibels(device_gain(114.0, Some(100.0))) - 14.0).abs() < 1e-4);
        assert!((decibels(device_gain(100.0, Some(110.0))) + 10.0).abs() < 1e-4);
        assert_eq!(device_gain(114.0, None), 1.0);
    }
}
