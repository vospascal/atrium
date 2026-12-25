//! Undo and redo for the playing scene.
//!
//! `Engine::execute` keeps the scene's version before each command that
//! changes it, under the command's name (`crate::commands`). Going back puts an
//! earlier version in place while it plays:
//! the world crate says, sound by sound, the smallest changes that get there
//! ([`atrium_world::changes`]), and each is played the way the edit that made
//! it was. A step that changed the place builds the scene again there
//! instead, as `Command::ScenePlace` does. Only what the scene file holds and the
//! editor changes is kept: the scene's kind and place, the sounds and their
//! layers, the weather, the air and where the listener stands. Mutes,
//! volume, output and head tracking belong to the listener, and stay as they
//! are.

use atrium::config::{
    name_and_color, yaw_for_bearing, Atmosphere, ListenerConfig, SceneKind, WeatherConfig,
};
use atrium::head_tracking::Pose;
use atrium_world::{changes, Change, Entities};

use super::edits::Edits;
use super::layers::color_layers;
use super::{lock, sound_in, Engine, Live};
use crate::api::EngineError;
use crate::history::History;

/// What undo puts back.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Version {
    kind: SceneKind,
    /// The environment file it plays in; none for the dry space.
    space: Option<String>,
    sounds: Entities,
    weather: Option<WeatherConfig>,
    listener: ListenerConfig,
    /// The air as the scene file names it.
    atmosphere: Option<Atmosphere>,
}

impl Version {
    pub(crate) fn of(scene: &Live) -> Self {
        Self {
            kind: scene.document.kind,
            space: scene.document.environment.clone(),
            sounds: scene.document.sounds.clone(),
            weather: scene.document.weather.clone(),
            listener: scene.document.listener.clone(),
            atmosphere: scene.document.atmosphere.clone(),
        }
    }
}

/// The scene's undo and redo, and the version its file holds.
pub(crate) struct SceneTrack {
    pub(crate) history: History<Version>,
    /// The version last written to the scene's file, or loaded from it;
    /// none for a scene that has no file yet.
    pub(crate) saved: Option<Version>,
}

impl SceneTrack {
    pub(crate) fn new(saved: Option<Version>) -> Self {
        Self {
            history: History::default(),
            saved,
        }
    }
}

impl Engine {
    /// Make `version` the scene, changing only what differs.
    pub(crate) fn restore(&self, version: Version) -> Result<(), EngineError> {
        let mut edits = lock(&self.edits);
        self.end_audition(&mut edits)?;
        let mut scene = lock(&self.scene);
        if scene.document.environment != version.space {
            let mut document = scene.document.clone();
            document.kind = version.kind;
            document.environment = version.space;
            document.sounds = version.sounds;
            document.weather = version.weather;
            document.atmosphere = version.atmosphere;
            document.listener = version.listener;
            return self.play_place(&mut edits, &mut scene, document);
        }
        let found = changes(&scene.document.sounds, &version.sounds);
        scene.layer_voices.forget_given_back();
        // First, so a sound built again is built as it was.
        scene.document.sounds = version.sounds;
        let new_kind = scene.document.kind != version.kind;
        let new_weather = scene.document.weather != version.weather;
        let new_air = scene.document.atmosphere != version.atmosphere;
        scene.document.weather = version.weather;
        scene.document.atmosphere = version.atmosphere;
        if new_kind {
            self.play_kind(&mut scene, version.kind)?;
        } else {
            if new_weather {
                self.play_weather(&scene.document)?;
            }
            if new_air {
                let air = scene
                    .document
                    .air()
                    .map_err(|error| EngineError::Scene(error.to_string()))?;
                self.play_air(&mut scene, air.temperature_c, air.humidity_pct)?;
            }
        }
        if scene.document.listener != version.listener {
            let place = atrium_world::Place {
                x: version.listener.position[0],
                y: version.listener.position[1],
                z: version.listener.position[2],
            };
            let pose = Pose {
                position: self.sounds().world_at(place),
                yaw: version.listener.yaw_degrees.to_radians(),
            };
            self.play_listener(&mut scene, pose)?;
            scene.document.listener = version.listener;
        }
        // Layers taken back before any is placed, so the voices a version
        // gives back are free for the layers it places.
        for change in &found {
            if let Change::LayerPlaces { id, places } = change {
                let slot = scene
                    .description
                    .sources
                    .iter()
                    .find(|source| source.id == id.as_str())
                    .map(|source| source.slot);
                if let Some(slot) = slot {
                    self.take_back_layers_not_in(&mut scene, slot, places)?;
                }
            }
        }
        for change in found {
            self.play_change(&mut edits, &mut scene, change)?;
        }
        let order: Vec<String> = scene
            .document
            .sounds
            .iter()
            .map(|(id, _)| id.to_string())
            .collect();
        scene
            .description
            .sources
            .sort_by_key(|source| order.iter().position(|id| *id == source.id));
        Ok(())
    }

    fn play_change(
        &self,
        edits: &mut Edits,
        scene: &mut Live,
        change: Change,
    ) -> Result<(), EngineError> {
        let slot_of = |scene: &Live, id: &atrium_world::EntityId| {
            scene
                .description
                .sources
                .iter()
                .find(|source| source.id == id.as_str())
                .map(|source| source.slot)
        };
        match change {
            Change::Added { id, entity } => {
                self.play_added(edits, scene, &id, &entity)?;
            }
            Change::Removed { id } => {
                if let Some(slot) = slot_of(scene, &id) {
                    self.play_removed(edits, scene, slot)?;
                }
            }
            Change::Rebuilt { id, .. } => {
                if let Some(slot) = slot_of(scene, &id) {
                    self.rebuild(edits, scene, slot)?;
                }
            }
            Change::Moved { id, place } => {
                if let Some(slot) = slot_of(scene, &id) {
                    let position = self.sounds().world_at(place).into();
                    self.play_position(scene, slot, position)?;
                }
            }
            Change::Level { id, level } => {
                if let Some(slot) = slot_of(scene, &id) {
                    self.play_level(scene, slot, level)?;
                }
            }
            Change::Layers { id, layers } => {
                if let Some(slot) = slot_of(scene, &id) {
                    self.play_layers(scene, slot, &layers)?;
                }
            }
            Change::LayerPlaces { id, places } => {
                if let Some(slot) = slot_of(scene, &id) {
                    self.play_layer_places(scene, slot, &places)?;
                }
            }
            // The scene file already holds the wanted colours; they are only
            // shown.
            Change::LayerColors { id, .. } => {
                let (Some(slot), Some(entity)) =
                    (slot_of(scene, &id), scene.document.sounds.get(&id).cloned())
                else {
                    return Ok(());
                };
                if let Some(source) = sound_in(&mut scene.description, slot) {
                    color_layers(source, &entity);
                }
            }
            Change::Beam { id, width, behind } => {
                if let Some(slot) = slot_of(scene, &id) {
                    self.play_beam(scene, slot, width, behind)?;
                }
            }
            Change::Size { id, size } => {
                if let Some(slot) = slot_of(scene, &id) {
                    self.play_size(scene, slot, size)?;
                }
            }
            Change::Arc { id, degrees } => {
                if let Some(slot) = slot_of(scene, &id) {
                    self.play_arc(scene, slot, degrees)?;
                }
            }
            Change::Facing { id, facing } => {
                if let Some(slot) = slot_of(scene, &id) {
                    self.play_facing(scene, slot, yaw_for_bearing(facing))?;
                }
            }
            // The scene file already holds the wanted name; it is only shown.
            Change::Identity { id, .. } => {
                let (Some(slot), Some(entity)) =
                    (slot_of(scene, &id), scene.document.sounds.get(&id))
                else {
                    return Ok(());
                };
                let entity = entity.clone();
                let (name, color) = name_and_color(&id, &entity, slot as usize);
                if let Some(source) = sound_in(&mut scene.description, slot) {
                    source.name = name;
                    source.color = color;
                    source.group = entity.group.clone();
                    color_layers(source, &entity);
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::{
        play_for, quiet, redo, run, stepped, stepped_scene, undo, BLOCK_SECONDS,
    };
    use super::*;
    use crate::api::{Band, Position, SceneKind, Story, Weather};
    use crate::{Command, Document};

    /// Every kind of edit, undone one by one back to the scene as loaded and
    /// redone to the end, leaves the scene exactly as it was at each step.
    #[test]
    fn every_edit_undoes_and_redoes() {
        let engine = stepped("scenes/frog.yaml");
        quiet(&engine);
        let loaded = engine.scene();
        let frogs = loaded.sources[0].id.clone();
        let mut seen = vec![(engine.scene(), engine.weather())];
        // Time moves between edits, as between a person's: the audio thread
        // takes what was sent before the next is.
        let mut step = |edit: &dyn Fn(&Engine)| {
            edit(&engine);
            play_for(&engine, BLOCK_SECONDS);
            seen.push((engine.scene(), engine.weather()));
        };
        let position = |x, y, z| Position { x, y, z };
        step(&|engine| {
            run(
                engine,
                Command::SoundPosition {
                    sound: frogs.clone(),
                    position: position(3.0, 4.0, 0.0),
                },
            );
        });
        step(&|engine| {
            run(
                engine,
                Command::SoundLevel {
                    sound: frogs.clone(),
                    level_db: 71.5,
                },
            );
        });
        step(&|engine| {
            run(
                engine,
                Command::SoundBeam {
                    sound: frogs.clone(),
                    width: 90.0,
                    behind: -20.0,
                },
            );
        });
        step(&|engine| {
            run(
                engine,
                Command::SoundFacing {
                    sound: frogs.clone(),
                    facing: position(1.0, 0.0, 0.0),
                },
            );
        });
        step(&|engine| {
            run(
                engine,
                Command::SoundSize {
                    sound: frogs.clone(),
                    size: 0.4,
                },
            );
        });
        step(&|engine| {
            run(
                engine,
                Command::SceneAtmosphere {
                    temperature_c: 8.0,
                    humidity_pct: 85.0,
                },
            );
            assert_eq!(engine.scene().temperature_c, 8.0);
            assert_eq!(engine.scene().humidity_pct, 85.0);
        });
        step(&|engine| {
            run(
                engine,
                Command::SoundAmbient {
                    sound: frogs.clone(),
                    ambient: true,
                },
            );
            let frog = engine.scene().sources[0].clone();
            assert_eq!(frog.emitter_kind, crate::api::EmitterKind::Field);
            assert_eq!(frog.beam_half_angle, None);
            assert_eq!(frog.size, 0.4, "it keeps what was set before");
            assert_eq!(frog.arc, 360.0, "all round until narrowed");
        });
        step(&|engine| {
            run(
                engine,
                Command::SoundArc {
                    sound: frogs.clone(),
                    degrees: 89.6,
                },
            );
            assert_eq!(engine.scene().sources[0].arc, 90.0, "whole degrees");
        });
        step(&|engine| {
            run(
                engine,
                Command::SoundAdd {
                    preset: "sources/creatures/cricket.yaml".into(),
                    position: None,
                },
            );
        });
        step(&|engine| {
            run(
                engine,
                Command::SoundIdentity {
                    sound: frogs.clone(),
                    name: "Pond".into(),
                    color: Some("#336699".into()),
                    group: None,
                },
            );
        });
        step(&|engine| {
            let copy = run(
                engine,
                Command::SoundDuplicate {
                    sound: frogs.clone(),
                    position: None,
                },
            )
            .created
            .expect("a copy");
            let copy = engine
                .scene()
                .sources
                .into_iter()
                .find(|source| source.id == copy)
                .expect("the copy");
            assert_eq!(copy.name, "Pond copy");
            assert_eq!(copy.color, "#336699");
            assert_eq!(copy.spl, 71.5);
            let original = engine.scene().sources[0].clone();
            assert!((copy.position.x - original.position.x - 1.0).abs() < 1e-3);
        });
        step(&|engine| {
            let dropped = run(
                engine,
                Command::SoundAdd {
                    preset: "sources/creatures/frog.yaml".into(),
                    position: Some(position(-5.0, 6.0, 1.2)),
                },
            )
            .created
            .expect("a frog");
            let dropped = engine
                .scene()
                .sources
                .into_iter()
                .find(|source| source.id == dropped)
                .expect("the dropped frog");
            assert_eq!((dropped.position.x, dropped.position.y), (-5.0, 6.0));
        });
        step(&|engine| {
            run(
                engine,
                Command::SoundRemove {
                    sound: frogs.clone(),
                },
            );
        });
        step(&|engine| {
            // One drag is one step: both calls share a gesture.
            engine
                .execute_merged(
                    Command::ListenerPosition {
                        position: position(2.0, -3.0, 1.6),
                    },
                    "listener".into(),
                )
                .expect("listener moves");
            engine
                .execute_merged(
                    Command::ListenerFacing {
                        facing: position(0.0, -1.0, 0.0),
                    },
                    "listener".into(),
                )
                .expect("listener turns");
        });
        step(&|engine| {
            let band = |low, high| Band { low, high };
            run(
                engine,
                Command::SceneWeather {
                    weather: Weather {
                        story: Story::PassingStorm,
                        wind: band(0.1, 0.6),
                        rain: band(0.0, 0.8),
                        storm: band(0.0, 1.0),
                        daylight: band(0.5, 0.5),
                        wind_from: 300.0,
                    },
                },
            );
        });
        // Telemetry shows facings and slots; what a UI shows is compared
        // through `scene()`, by id, since a sound put back may take another
        // voice.
        let by_id = |scene: &crate::api::SceneDescription| {
            let mut sources = scene.sources.clone();
            for source in &mut sources {
                source.slot = 0;
                source.color = String::new();
            }
            sources
        };
        assert_eq!(
            engine.history(Document::Scene).undoable.len(),
            seen.len() - 1
        );
        for expected in seen.iter().rev().skip(1) {
            assert!(undo(&engine));
            play_for(&engine, BLOCK_SECONDS);
            assert_eq!(by_id(&engine.scene()), by_id(&expected.0));
            assert_eq!(engine.scene().listener, expected.0.listener);
            assert_eq!(
                (engine.scene().temperature_c, engine.scene().humidity_pct),
                (expected.0.temperature_c, expected.0.humidity_pct)
            );
            assert_eq!(engine.weather(), expected.1);
        }
        assert!(!undo(&engine), "nothing more");
        assert!(!engine.unsaved(), "undone to the scene as loaded");
        for expected in seen.iter().skip(1) {
            assert!(redo(&engine));
            play_for(&engine, BLOCK_SECONDS);
            assert_eq!(by_id(&engine.scene()), by_id(&expected.0));
            assert_eq!(engine.scene().listener, expected.0.listener);
            assert_eq!(engine.weather(), expected.1);
        }
        assert!(!redo(&engine), "nothing more");
        assert!(engine.unsaved());
    }

    /// What a program that moves things many times a second does: every move
    /// is a step of one gesture, so the history does not grow.
    #[test]
    fn a_thousand_moves_of_one_gesture_are_one_step() {
        let engine = stepped_scene(SceneKind::Nature);
        for step in 0..1_000 {
            engine
                .execute_merged(
                    Command::ListenerPosition {
                        position: Position {
                            x: step as f32 * 0.5,
                            y: 0.0,
                            z: 1.9,
                        },
                    },
                    "walk".into(),
                )
                .expect("the listener moves");
            // the audio side takes what was sent, as a device would
            if step % 16 == 15 {
                engine.advance(BLOCK_SECONDS);
            }
        }
        assert_eq!(engine.history(Document::Scene).undoable.len(), 1);
    }
}
