//! How one sound is heard: its level, where it stands, which way it faces,
//! its beam, its size, whether it is a point or ambient, and the arc an
//! ambient sound arrives from.

use atrium::config::bearing_for_heading;
use atrium_core::directivity::SILENT_BEHIND_DB;
use atrium_core::source::{ALL_ROUND_DEGREES, NARROWEST_ARC_DEGREES};

use super::validate::{direction, number, number_within, point};
use crate::api::{EngineError, Position};
use crate::engine::shape::ALL_ROUND;
use crate::engine::{lock, rounded, Engine};

/// The softest and loudest a sound can be set to (dB SPL at its reference
/// distance): from far below hearing to beyond pain, so that no level a
/// recording or a person has asked for is refused and none overflows.
const LEVEL_RANGE_DB: (f32, f32) = (-60.0, 140.0);
/// The narrowest beam a sound can be given (degrees).
const MIN_WIDTH: f32 = 10.0;

impl Engine {
    /// Set the level of `sound`, in dB SPL at its reference distance, from
    /// −60 to 140, to a tenth of a dB. `scene()` reports the new level from
    /// then on.
    pub(super) fn sound_level(&self, sound: &str, level_db: f32) -> Result<(), EngineError> {
        let mut scene = lock(&self.scene);
        let slot = scene.slot_of(sound)?;
        let level = rounded(level_db, 10.0);
        if let Some(entity) = scene.entity_in(slot) {
            entity.sound.level = Some(level);
        }
        self.play_level(&mut scene, slot, level)
    }

    /// Move `sound` to `position`. `scene()` reports it there from then on,
    /// as where the source was placed; telemetry has where it is, which
    /// differs for a source that moves by itself.
    pub(super) fn sound_position(
        &self,
        sound: &str,
        position: Position,
    ) -> Result<(), EngineError> {
        let mut scene = lock(&self.scene);
        let slot = scene.slot_of(sound)?;
        self.play_position(&mut scene, slot, position)?;
        let place = self.place_rounded(position);
        if let Some(entity) = scene.entity_in(slot) {
            entity.place = place;
        }
        Ok(())
    }

    /// Change how `sound` radiates: `width` degrees wide, from a narrow beam
    /// (10) up to 360 (all round), with the sound straight behind it `behind`
    /// dB below the front, −60 or lower for nothing; a value beyond is
    /// brought to the nearest. `scene()` reports both and the beam they give
    /// from then on. A field has no beam, whatever its width.
    pub(super) fn sound_beam(
        &self,
        sound: &str,
        width: f32,
        behind: f32,
    ) -> Result<(), EngineError> {
        let width = rounded(width.clamp(MIN_WIDTH, ALL_ROUND), 1.0);
        let behind = rounded(behind.clamp(SILENT_BEHIND_DB, 0.0), 1.0);
        let mut scene = lock(&self.scene);
        let slot = scene.slot_of(sound)?;
        if let Some(entity) = scene.entity_in(slot) {
            entity.shape.width = Some(width);
            entity.shape.behind = Some(behind);
        }
        self.play_beam(&mut scene, slot, width, behind)
    }

    /// Make `sound` sound `size` wide, from 0 (a point) to 1 (all around); a
    /// value beyond is brought to the nearest. A wider sound spreads over
    /// more loudspeakers and feeds less of the room's reverb; from 0.75 it
    /// feeds none. `scene()` reports it from then on. A field ignores its
    /// size.
    pub(super) fn sound_size(&self, sound: &str, size: f32) -> Result<(), EngineError> {
        let size = rounded(size.clamp(0.0, 1.0), 100.0);
        let mut scene = lock(&self.scene);
        let slot = scene.slot_of(sound)?;
        if let Some(entity) = scene.entity_in(slot) {
            entity.shape.size = Some(size);
        }
        self.play_size(&mut scene, slot, size)
    }

    /// Make the ambient `sound` arrive from an arc `degrees` wide, centred on
    /// the side its place lies on: from 10 (narrow) to 360 (all round), in
    /// whole degrees; a value beyond is brought to the nearest. A shoreline
    /// or a tree line is heard from one side; moving the sound's place moves
    /// the arc, and its level stays its level. `scene()` reports it from then
    /// on, and the scene file keeps it (all round is left out). A point
    /// ignores it. On headphones a new width is heard once its filters are
    /// designed, a fraction of a second later.
    pub(super) fn sound_arc(&self, sound: &str, degrees: f32) -> Result<(), EngineError> {
        let degrees = degrees
            .clamp(NARROWEST_ARC_DEGREES, ALL_ROUND_DEGREES)
            .round();
        let mut scene = lock(&self.scene);
        let slot = scene.slot_of(sound)?;
        if let Some(entity) = scene.entity_in(slot) {
            entity.shape.arc = (degrees < ALL_ROUND_DEGREES).then_some(degrees);
        }
        self.play_arc(&mut scene, slot, degrees)
    }

    /// Make `sound` ambient, heard everywhere as the air of the place, or a
    /// point again. An ambient sound has no distance, direction, beam or
    /// echo: its level is what is heard wherever the listener stands, so one
    /// that stood far off becomes much louder. This builds the sound again
    /// in its voice, which takes a moment, like adding one, and a recording
    /// starts over.
    pub(super) fn sound_ambient(&self, sound: &str, ambient: bool) -> Result<(), EngineError> {
        let mut edits = lock(&self.edits);
        let mut scene = lock(&self.scene);
        let slot = scene.slot_of(sound)?;
        let Some(entity) = scene.entity_in(slot) else {
            return Ok(());
        };
        let before = entity.shape.ambient;
        entity.shape.ambient = Some(ambient);
        let rebuilt = self.rebuild(&mut edits, &mut scene, slot);
        if rebuilt.is_err() {
            if let Some(entity) = scene.entity_in(slot) {
                entity.shape.ambient = before;
            }
        }
        rebuilt
    }

    /// Turn `sound` to face along `facing`, a direction over the ground; its
    /// length and height are ignored. A direction with no length over the
    /// ground is refused.
    pub(super) fn sound_facing(&self, sound: &str, facing: Position) -> Result<(), EngineError> {
        let mut scene = lock(&self.scene);
        let slot = scene.slot_of(sound)?;
        let yaw = facing.y.atan2(facing.x);
        if let Some(entity) = scene.entity_in(slot) {
            entity.shape.facing = Some(rounded(bearing_for_heading(yaw), 1.0) % 360.0);
        }
        self.play_facing(&mut scene, slot, yaw)
    }

    /// Whether `sound.level` can run: the sound is the scene's and the level
    /// is a number a sound can be set to.
    pub(super) fn check_level(&self, sound: &str, level_db: f32) -> Result<(), EngineError> {
        number_within("level_db", level_db, LEVEL_RANGE_DB.0, LEVEL_RANGE_DB.1)?;
        self.check_sound(sound)
    }

    /// Whether `sound.position` can run: the sound is the scene's and the
    /// position is in the world.
    pub(super) fn check_position(
        &self,
        sound: &str,
        position: Position,
    ) -> Result<(), EngineError> {
        point("position", position)?;
        self.check_sound(sound)
    }

    /// Whether `sound.beam` can run: the sound is the scene's and both
    /// numbers are numbers.
    pub(super) fn check_beam(
        &self,
        sound: &str,
        width: f32,
        behind: f32,
    ) -> Result<(), EngineError> {
        number("width", width)?;
        number("behind", behind)?;
        self.check_sound(sound)
    }

    /// Whether `sound.size` can run: the sound is the scene's and the size is
    /// a number.
    pub(super) fn check_size(&self, sound: &str, size: f32) -> Result<(), EngineError> {
        number("size", size)?;
        self.check_sound(sound)
    }

    /// Whether `sound.arc` can run: the sound is the scene's and the arc is a
    /// number.
    pub(super) fn check_arc(&self, sound: &str, degrees: f32) -> Result<(), EngineError> {
        number("degrees", degrees)?;
        self.check_sound(sound)
    }

    /// Whether `sound.facing` can run: the sound is the scene's and the
    /// direction points somewhere over the ground.
    pub(super) fn check_facing(&self, sound: &str, facing: Position) -> Result<(), EngineError> {
        direction("facing", facing)?;
        self.check_sound(sound)
    }

    /// Changes the level of `sound` the way `sound_level` does and then
    /// panics, to show that a panic leaves the scene and what is heard as
    /// they were.
    #[cfg(test)]
    pub(super) fn test_panic(&self, sound: &str, level_db: f32) -> Result<(), EngineError> {
        self.sound_level(sound, level_db)?;
        panic!("the probe panics after changing a level");
    }
}

#[cfg(test)]
mod tests {
    use crate::engine::test_support::{
        play_for, quiet, run, stepped, telemetry_when, BLOCK_SECONDS,
    };
    use crate::{Command, EngineError, Position};

    /// A shape and a direction: a half circle's beam is 90° to each side, and
    /// a sound turned north faces +Y on the audio thread too; a facing with
    /// no length over the ground is refused.
    #[test]
    fn a_beam_and_a_facing_are_heard_and_reported() {
        let engine = stepped("scenes/frog.yaml");
        quiet(&engine);
        assert_eq!(engine.scene().sources[0].width, 360.0);
        assert_eq!(engine.scene().sources[0].beam_half_angle, None);
        run(
            &engine,
            Command::SoundBeam {
                sound: "frogs".into(),
                width: 180.0,
                behind: -60.0,
            },
        );
        let shaped = engine.scene().sources[0].clone();
        assert_eq!((shaped.width, shaped.behind), (180.0, -60.0));
        let beam = shaped.beam_half_angle.expect("a half circle has a beam");
        assert!((beam - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
        run(
            &engine,
            Command::SoundFacing {
                sound: "frogs".into(),
                facing: Position {
                    x: 0.0,
                    y: 3.0,
                    z: 9.0,
                },
            },
        );
        let turned = engine.scene().sources[0].facing;
        assert!(turned.x.abs() < 1e-6 && (turned.y - 1.0).abs() < 1e-6 && turned.z == 0.0);
        telemetry_when(&engine, |telemetry| {
            telemetry.sources.iter().any(|source| {
                source.sound.as_deref() == Some("frogs")
                    && source.facing.x.abs() < 1e-3
                    && source.facing.y > 0.999
            })
        });
        assert!(matches!(
            engine.execute(Command::SoundFacing {
                sound: "frogs".into(),
                facing: Position {
                    x: 0.0,
                    y: 0.0,
                    z: 1.0
                }
            }),
            Err(EngineError::Refused(_))
        ));
    }

    /// Levels are kept to a tenth of a dB and refused when not a number or
    /// out of any range a sound plays in; the scene reports the new level.
    #[test]
    fn a_level_is_kept_to_a_tenth_and_checked() {
        let engine = stepped("scenes/frog.yaml");
        quiet(&engine);
        let level = |sound: &str, level_db: f32| Command::SoundLevel {
            sound: sound.into(),
            level_db,
        };
        run(&engine, level("frogs", 71.54));
        assert_eq!(engine.scene().sources[0].spl, 71.5);
        for hostile in [f32::NAN, f32::INFINITY, 1e30, -1e30] {
            assert!(
                matches!(
                    engine.execute(level("frogs", hostile)),
                    Err(EngineError::Refused(_))
                ),
                "{hostile}"
            );
        }
        assert!(matches!(
            engine.execute(level("nobody", 50.0)),
            Err(EngineError::Refused(_))
        ));
        assert_eq!(engine.scene().sources[0].spl, 71.5);
        let outcome = run(&engine, level("frogs", 71.5));
        assert!(!outcome.changed, "the same level changes nothing");
        play_for(&engine, BLOCK_SECONDS);
    }
}
