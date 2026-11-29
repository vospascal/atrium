//! How loud the scene is across the ground.

use atrium::audio::loudness::{level_map, Emitter, Grid};
use atrium::config::radiation_of;
use atrium_core::types::Vec3;

use super::{finite, lock, Engine};
use crate::api::{EmitterKind, EngineError, LoudnessMap, Position};

/// The most points a loudness map has along one side.
const MAX_MAP_SIDE: u32 = 160;

#[uniffi::export]
impl Engine {
    /// How loud the scene is over the ground between `from` and `to`, at
    /// `from`'s height, on `columns` by `rows` points: all its sounds that
    /// are not silenced, or only the one in `only`. Each point adds up the
    /// direct sound of every source, from its level as `scene()` reports it,
    /// the scene's distance law and the source's beam. A sound `only` names
    /// that the scene does not have is refused.
    pub fn loudness(
        &self,
        from: Position,
        to: Position,
        columns: u32,
        rows: u32,
        only: Option<String>,
    ) -> Result<LoudnessMap, EngineError> {
        let columns = columns.clamp(1, MAX_MAP_SIDE);
        let rows = rows.clamp(1, MAX_MAP_SIDE);
        let (west, east) = (from.x.min(to.x), from.x.max(to.x));
        let (south, north) = (from.y.min(to.y), from.y.max(to.y));
        let corner = Position {
            x: west,
            y: south,
            z: from.z,
        };
        if !(finite(from) && finite(to)) {
            return Ok(LoudnessMap {
                corner,
                cell: 0.0,
                columns: 0,
                rows: 0,
                levels_db: Vec::new(),
            });
        }
        // Square cells that cover the wider side.
        let cell = ((east - west) / columns as f32).max((north - south) / rows as f32);
        let grid = Grid {
            // Each point stands in the middle of its cell.
            corner: Vec3::new(west + cell / 2.0, south + cell / 2.0, from.z),
            cell,
            columns: columns as usize,
            rows: rows as usize,
        };
        let scene = lock(&self.scene);
        if let Some(sound) = &only {
            scene.slot_of(sound)?;
        }
        let emitters: Vec<Emitter> = scene
            .description
            .sources
            .iter()
            .filter(|source| match &only {
                Some(sound) => source.id == *sound,
                None => !scene.muted.contains(&source.id),
            })
            .map(|source| Emitter {
                position: source.position.into(),
                level_db: source.spl,
                reference_distance: source.reference_distance,
                pattern: radiation_of(source.width, source.behind).0,
                facing: source.facing.into(),
                ambient: source.emitter_kind == EmitterKind::Field,
            })
            .collect();
        Ok(LoudnessMap {
            corner,
            cell,
            columns,
            rows,
            levels_db: level_map(&emitters, &self.distance, &grid),
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::engine::test_support::{quiet, run, stepped};
    use crate::{Command, EngineError, Position};

    /// A map of one sound, named by its id, is that sound alone; a sound the
    /// scene does not have is refused, naming the ones it has. Two sounds
    /// together are louder than either.
    #[test]
    fn a_map_of_one_sound_is_named_by_its_id() {
        let engine = stepped("scenes/frog.yaml");
        quiet(&engine);
        let around = |only: Option<&str>| {
            engine.loudness(
                Position {
                    x: 25.0,
                    y: 25.0,
                    z: 1.5,
                },
                Position {
                    x: 35.0,
                    y: 35.0,
                    z: 1.5,
                },
                8,
                8,
                only.map(str::to_owned),
            )
        };
        let all = around(None).expect("a map");
        let frogs = around(Some("frogs")).expect("a map");
        assert_eq!(all.levels_db, frogs.levels_db, "the scene has one sound");

        let second = run(
            &engine,
            Command::SoundAdd {
                preset: "sources/creatures/frog.yaml".into(),
                position: Some(Position {
                    x: 30.0,
                    y: 30.0,
                    z: 1.5,
                }),
            },
        )
        .created
        .expect("a sound is created");
        let both = around(None).expect("a map");
        let alone = around(Some(&second)).expect("a map");
        assert_ne!(
            both.levels_db, frogs.levels_db,
            "the second frog is heard too"
        );
        assert_ne!(alone.levels_db, frogs.levels_db, "and is not the first");
        match around(Some("no-such-sound")) {
            Err(EngineError::Refused(reason)) => {
                assert!(reason.contains("no sound `no-such-sound`") && reason.contains("frogs"))
            }
            other => panic!("an unknown sound is refused, got {other:?}"),
        }
    }
}
