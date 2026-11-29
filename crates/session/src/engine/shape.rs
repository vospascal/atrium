//! How one sound is heard, played: its level, where it stands, which way it
//! faces, its beam, its size and the arc an ambient sound arrives from.

use atrium::config::radiation_of;
use atrium_core::commands::Command;

use super::{sound_in, Engine, Live};
use crate::api::{EmitterKind, EngineError, Position};

/// Beam widths: all round (degrees).
pub(crate) const ALL_ROUND: f32 = 360.0;

impl Engine {
    /// Set the level of the sound in `slot`.
    pub(crate) fn play_level(
        &self,
        scene: &mut Live,
        slot: u16,
        level: f32,
    ) -> Result<(), EngineError> {
        let Some(source) = sound_in(&mut scene.description, slot) else {
            return Ok(());
        };
        self.command(Command::SetSourceSpl {
            index: slot,
            spl: level,
        })?;
        source.spl = level;
        Ok(())
    }

    /// Move the sound in `slot` to `position`, in the world.
    pub(crate) fn play_position(
        &self,
        scene: &mut Live,
        slot: u16,
        position: Position,
    ) -> Result<(), EngineError> {
        let Some(source) = sound_in(&mut scene.description, slot) else {
            return Ok(());
        };
        self.command(Command::SetSourcePosition {
            index: slot,
            position: position.into(),
        })?;
        source.position = position;
        Ok(())
    }

    /// Give the sound in `slot` a beam `width` degrees wide, `behind` dB
    /// down straight behind it.
    pub(crate) fn play_beam(
        &self,
        scene: &mut Live,
        slot: u16,
        width: f32,
        behind: f32,
    ) -> Result<(), EngineError> {
        let Some(source) = sound_in(&mut scene.description, slot) else {
            return Ok(());
        };
        let (radiation, beam_half_angle) = radiation_of(width, behind);
        self.command(Command::SetSourceDirectivity {
            index: slot,
            pattern: radiation,
        })?;
        source.width = width;
        source.behind = behind;
        source.beam_half_angle = match source.emitter_kind {
            EmitterKind::Object => beam_half_angle,
            EmitterKind::Field => None,
        };
        Ok(())
    }

    /// Make the sound in `slot` sound `size` wide.
    pub(crate) fn play_size(
        &self,
        scene: &mut Live,
        slot: u16,
        size: f32,
    ) -> Result<(), EngineError> {
        let Some(source) = sound_in(&mut scene.description, slot) else {
            return Ok(());
        };
        self.command(Command::SetSourceSpread {
            index: slot,
            spread: size,
        })?;
        source.size = size;
        Ok(())
    }

    /// Make the sound in `slot` arrive from an arc `degrees` wide.
    pub(crate) fn play_arc(
        &self,
        scene: &mut Live,
        slot: u16,
        degrees: f32,
    ) -> Result<(), EngineError> {
        let Some(source) = sound_in(&mut scene.description, slot) else {
            return Ok(());
        };
        self.command(Command::SetSourceArc {
            index: slot,
            degrees,
        })?;
        source.arc = degrees;
        Ok(())
    }

    /// Turn the sound in `slot` to the heading `yaw` (radians from +x).
    pub(crate) fn play_facing(
        &self,
        scene: &mut Live,
        slot: u16,
        yaw: f32,
    ) -> Result<(), EngineError> {
        let Some(source) = sound_in(&mut scene.description, slot) else {
            return Ok(());
        };
        self.command(Command::SetSourceFacing { index: slot, yaw })?;
        source.facing = Position {
            x: yaw.cos(),
            y: yaw.sin(),
            z: 0.0,
        };
        Ok(())
    }
}
