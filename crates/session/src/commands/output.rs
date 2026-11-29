//! The listener's output: which speakers play, how loud, and which parts of
//! the render are heard.

use atrium_core::commands::Command as AudioCommand;

use super::validate::number;
use crate::api::{EngineError, Probe};
use crate::engine::device::output_commands;
use crate::engine::{lock, Engine};
use crate::output::Output;

impl Engine {
    /// Switch to `output` while playing. Both halves take effect in the same
    /// audio callback, so no buffer is rendered with a mismatched pair. An
    /// output that is not one of `Engine::outputs` is refused with
    /// `EngineError::UnplayableOutput`.
    pub(super) fn output_select(&self, output: Output) -> Result<(), EngineError> {
        if !lock(&self.outputs).contains(&output) {
            return Err(EngineError::UnplayableOutput);
        }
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
        number("volume", volume)?;
        let gain = volume.clamp(0.0, 1.0);
        let mut scene = lock(&self.scene);
        self.command(AudioCommand::SetMasterGain { gain })?;
        scene.volume = Some(gain);
        Ok(())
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
