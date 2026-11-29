//! The scene's sounds: adding, copying, naming, silencing and removing one.

use atrium::config::{name_and_color, read_preset};
use atrium_core::commands::Command as AudioCommand;
use atrium_world::{Entity, EntityId};

use super::validate::{color, named, point, short, MOST_NAME_CHARS, MOST_PATH_CHARS};
use crate::api::{EngineError, Position};
use crate::engine::layers::color_layers;
use crate::engine::{lock, sound_in, Engine};

/// How far east of its original a copy stands (m).
const COPY_OFFSET: f32 = 1.0;

impl Engine {
    /// Add a sound made from `preset` to the scene: at `position`, where it
    /// was dropped, or else just ahead of the listener. It takes the lowest
    /// free voice and an id made from the preset's name, which it returns.
    /// An audition in progress is stopped. Like an audition, this takes a
    /// moment.
    pub(super) fn sound_add(
        &self,
        preset: &str,
        position: Option<Position>,
    ) -> Result<String, EngineError> {
        named("preset", preset, MOST_PATH_CHARS)?;
        let position = position
            .map(|position| point("position", position))
            .transpose()?;
        let summary = read_preset(preset).map_err(|error| EngineError::Scene(error.to_string()))?;
        let mut entity =
            self.sound_ahead(preset.to_owned(), Some(summary.name.clone()), summary.group);
        if let Some(position) = position {
            entity.place = self.place_rounded(position);
        }
        self.add_entity(&summary.name, entity)
    }

    /// Add a copy of `sound`, named as a copy: at `position`, where it was
    /// dropped, or else a metre east of the original, and return its id.
    /// Everything else about it is the same: its kind, level, shape, rests,
    /// weather and layers, each placed layer at the same offset from it, in a
    /// layer voice of its own. With too few layer voices free for its placed
    /// layers it is refused (`EngineError::NoFreeLayerVoice`) and nothing is
    /// added. Like `sound_add`, this takes a moment.
    pub(super) fn sound_duplicate(
        &self,
        sound: &str,
        position: Option<Position>,
    ) -> Result<String, EngineError> {
        let position = position
            .map(|position| point("position", position))
            .transpose()?;
        let (id, mut entity) = {
            let mut scene = lock(&self.scene);
            let slot = scene.slot_of(sound)?;
            let name = sound_in(&mut scene.description, slot)
                .map(|source| source.name.clone())
                .unwrap_or_default();
            let entity = scene.entity_in(slot).cloned();
            match entity {
                Some(entity) => ((sound.to_owned(), name), entity),
                None => {
                    return Err(EngineError::Scene(format!(
                        "the scene file has no sound `{sound}`"
                    )))
                }
            }
        };
        let (id, name) = id;
        entity.name = Some(format!("{name} copy"));
        match position {
            Some(position) => entity.place = self.place_rounded(position),
            None => entity.place.x += COPY_OFFSET,
        }
        self.add_entity(&id, entity)
    }

    /// Show `sound` as `name`, in `color` (`#rrggbb`) and under `group` in a
    /// list. An empty name goes back to its id, no colour to its voice's own,
    /// and no group to none. Its layers without a colour of their own are
    /// turned from the new colour. Nothing heard changes. A colour that is
    /// not `#rrggbb` is refused.
    pub(super) fn sound_identity(
        &self,
        sound: &str,
        name: &str,
        color_code: Option<&str>,
        group: Option<&str>,
    ) -> Result<(), EngineError> {
        short("name", name, MOST_NAME_CHARS)?;
        if let Some(group) = group {
            short("group", group, MOST_NAME_CHARS)?;
        }
        if let Some(code) = color_code {
            color("color", code)?;
        }
        let wanted = |text: Option<&str>| {
            text.map(|text| text.trim().to_owned())
                .filter(|text| !text.is_empty())
        };
        let mut scene = lock(&self.scene);
        let slot = scene.slot_of(sound)?;
        let Some(entity) = scene.entity_in(slot) else {
            return Ok(());
        };
        entity.name = wanted(Some(name));
        entity.color = wanted(color_code);
        entity.group = wanted(group);
        let entity = entity.clone();
        let id = EntityId::new(sound).map_err(|error| EngineError::Scene(error.to_string()))?;
        let (shown_name, shown_color) = name_and_color(&id, &entity, slot as usize);
        if let Some(source) = sound_in(&mut scene.description, slot) {
            source.name = shown_name;
            source.color = shown_color;
            source.group = entity.group.clone();
            color_layers(source, &entity);
        }
        Ok(())
    }

    /// Take `sound` out of the scene. Its voice falls silent and is free for
    /// the next sound added, and so are the layer voices of its placed
    /// layers; `scene()` no longer lists it, and the listener's mute of it
    /// is forgotten.
    pub(super) fn sound_remove(&self, sound: &str) -> Result<(), EngineError> {
        let mut edits = lock(&self.edits);
        let mut scene = lock(&self.scene);
        let slot = scene.slot_of(sound)?;
        self.play_removed(&mut edits, &mut scene, slot)?;
        if let Ok(id) = EntityId::new(sound) {
            scene.document.sounds.remove(&id);
        }
        scene.muted.remove(sound);
        Ok(())
    }

    /// Silence `sound`, or let it sound again. It keeps running while muted,
    /// so it comes back where it would have been. The mute is the listener's:
    /// it is kept by id, so it outlives a new place, an undo that builds the
    /// sound again and a change of its voice; it is never saved.
    pub(super) fn sound_mute(&self, sound: &str, muted: bool) -> Result<(), EngineError> {
        let mut scene = lock(&self.scene);
        let slot = scene.slot_of(sound)?;
        self.command(AudioCommand::SetSourceMuted { index: slot, muted })?;
        if muted {
            scene.muted.insert(sound.to_owned());
        } else {
            scene.muted.remove(sound);
        }
        Ok(())
    }

    /// Add `entity` to the scene under an id like `wanted`, in the lowest
    /// free voice, stopping any audition first, and return the id.
    fn add_entity(&self, wanted: &str, entity: Entity) -> Result<String, EngineError> {
        let mut edits = lock(&self.edits);
        self.end_audition(&mut edits)?;
        let mut scene = lock(&self.scene);
        scene.layer_voices.forget_given_back();
        let id = EntityId::unused(
            wanted,
            scene
                .description
                .sources
                .iter()
                .map(|source| source.id.as_str()),
        );
        // A new sound sounds, whatever an earlier one of that id was given.
        scene.muted.remove(id.as_str());
        self.play_added(&mut edits, &mut scene, &id, &entity)?;
        let created = id.to_string();
        scene
            .document
            .sounds
            .push(id, entity)
            .map_err(|error| EngineError::Scene(error.to_string()))?;
        Ok(created)
    }
}

#[cfg(test)]
mod tests {
    use crate::engine::test_support::{play_for, quiet, run, stepped, BLOCK_SECONDS};
    use crate::{Command, EngineError, Position};

    /// An identity needs a real colour and a sound the scene has; an empty
    /// name goes back to the id.
    #[test]
    fn an_identity_is_checked_and_an_empty_name_goes_back_to_the_id() {
        let engine = stepped("scenes/frog.yaml");
        quiet(&engine);
        let identity = |name: &str, color: Option<&str>| Command::SoundIdentity {
            sound: "frogs".into(),
            name: name.into(),
            color: color.map(str::to_owned),
            group: None,
        };
        run(&engine, identity("Pond", Some("#336699")));
        assert_eq!(engine.scene().sources[0].name, "Pond");
        assert!(matches!(
            engine.execute(identity("Pond", Some("blue"))),
            Err(EngineError::Refused(reason)) if reason.contains("#rrggbb")
        ));
        run(&engine, identity("  ", None));
        assert_eq!(engine.scene().sources[0].name, "frogs");
        assert!(matches!(
            engine.execute(Command::SoundRemove {
                sound: "toads".into()
            }),
            Err(EngineError::Refused(reason)) if reason.contains("no sound `toads`")
        ));
    }

    /// A mute is by id: it stays through the sound being taken out and put
    /// back by an undo, which builds it again in another voice; removing it
    /// by command forgets it, and a new sound of that id sounds.
    #[test]
    fn a_mute_follows_the_sound_through_undo_and_is_forgotten_on_removal() {
        let engine = stepped("scenes/frog.yaml");
        quiet(&engine);
        run(
            &engine,
            Command::SoundMute {
                sound: "frogs".into(),
                muted: true,
            },
        );
        play_for(&engine, BLOCK_SECONDS);
        let added = run(
            &engine,
            Command::SoundAdd {
                preset: "sources/creatures/cricket.yaml".into(),
                position: None,
            },
        )
        .created
        .expect("created");
        play_for(&engine, BLOCK_SECONDS);
        // Undoing the add and redoing it builds the cricket again.
        run(
            &engine,
            Command::SoundMute {
                sound: added.clone(),
                muted: true,
            },
        );
        run(
            &engine,
            Command::EditUndo {
                document: crate::Document::Scene,
            },
        );
        play_for(&engine, BLOCK_SECONDS);
        run(
            &engine,
            Command::EditRedo {
                document: crate::Document::Scene,
            },
        );
        play_for(&engine, BLOCK_SECONDS);
        let slot = |id: &str| {
            engine
                .scene()
                .sources
                .iter()
                .find(|source| source.id == id)
                .map(|source| source.slot)
                .expect("the sound")
        };
        let muted = |slot: u16| {
            crate::engine::test_support::telemetry_when(&engine, |telemetry| {
                telemetry.sources.iter().any(|source| source.slot == slot)
            })
            .sources
            .iter()
            .find(|source| source.slot == slot)
            .expect("telemetry")
            .muted
        };
        assert!(muted(slot(&added)), "the cricket comes back muted");
        assert!(muted(slot("frogs")), "the frogs stayed muted");

        // A new place builds the scene again, and its sounds take voices
        // again: the mute goes with each by its id.
        run(&engine, Command::ScenePlace { place: None });
        play_for(&engine, BLOCK_SECONDS);
        assert!(muted(slot("frogs")), "the frogs are muted in the new place");
        assert!(muted(slot(&added)), "and so is the cricket");

        run(
            &engine,
            Command::SoundRemove {
                sound: added.clone(),
            },
        );
        play_for(&engine, BLOCK_SECONDS);
        let again = run(
            &engine,
            Command::SoundAdd {
                preset: "sources/creatures/cricket.yaml".into(),
                position: Some(Position {
                    x: 1.0,
                    y: 1.0,
                    z: 1.0,
                }),
            },
        )
        .created
        .expect("created");
        assert_eq!(again, added, "the id is free again");
        play_for(&engine, BLOCK_SECONDS);
        assert!(!muted(slot(&again)), "a new sound sounds");
    }
}
