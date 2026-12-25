//! The scene's sounds: adding, copying, naming, silencing and removing one.

use atrium::config::{name_and_color, read_preset, PresetSummary};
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
        let summary = self.preset_summary(preset)?;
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

    /// Whether `sound.add` can run: the preset has a name, the position is in
    /// the world and a voice is free.
    pub(super) fn check_add(
        &self,
        preset: &str,
        position: Option<Position>,
    ) -> Result<(), EngineError> {
        named("preset", preset, MOST_PATH_CHARS)?;
        if let Some(position) = position {
            point("position", position)?;
        }
        lock(&self.scene).free_voice().map(drop)
    }

    /// Whether `sound.duplicate` can run: the sound is the scene's, the
    /// position is in the world, a voice is free, and so are enough layer
    /// voices for the layers the sound has placed apart.
    pub(super) fn check_duplicate(
        &self,
        sound: &str,
        position: Option<Position>,
    ) -> Result<(), EngineError> {
        if let Some(position) = position {
            point("position", position)?;
        }
        lock(&self.scene).copy_fits(sound)
    }

    /// Whether `sound.identity` can run: the sound is the scene's, the texts
    /// are short and the colour is `#rrggbb`.
    pub(super) fn check_identity(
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
        self.check_sound(sound)
    }

    /// Whether a command that names `sound` can run: the scene has it.
    pub(super) fn check_sound(&self, sound: &str) -> Result<(), EngineError> {
        lock(&self.scene).slot_of(sound).map(drop)
    }

    /// The preset the scene names `preset`, read from the scene's asset
    /// root.
    pub(super) fn preset_summary(&self, preset: &str) -> Result<PresetSummary, EngineError> {
        let file = lock(&self.scene).document.asset_path(preset);
        read_preset(&file.to_string_lossy()).map_err(|error| EngineError::Scene(error.to_string()))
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

    /// The engine says which sounds are muted, in `scene()`, so a mute made
    /// by any client is seen by every other: it is there after a mute, gone
    /// after the next, kept through an undo that builds the sound again, and
    /// not in the scene file or its history.
    #[test]
    fn scene_reports_what_the_listener_muted() {
        let engine = stepped("scenes/frog.yaml");
        quiet(&engine);
        let muted = || engine.scene().sources[0].muted;
        assert!(!muted());
        let step = |muted| Command::SoundMute {
            sound: "frogs".into(),
            muted,
        };
        let outcome = run(&engine, step(true));
        assert!(muted());
        assert_eq!((outcome.changed, outcome.step), (false, None));
        assert!(!engine.unsaved(), "a mute is not in the file");
        assert!(engine.history(crate::Document::Scene).undoable.is_empty());
        run(&engine, step(false));
        assert!(!muted());
        run(&engine, step(true));
        run(
            &engine,
            Command::SoundLevel {
                sound: "frogs".into(),
                level_db: 50.0,
            },
        );
        run(
            &engine,
            Command::EditUndo {
                document: crate::Document::Scene,
            },
        );
        assert!(muted(), "an undo leaves the mute as it was");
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
        let muted = |id: &str| {
            let named = |source: &&crate::SourceTelemetry| source.sound.as_deref() == Some(id);
            crate::engine::test_support::telemetry_when(&engine, |telemetry| {
                telemetry.sources.iter().any(|source| named(&source))
            })
            .sources
            .iter()
            .find(named)
            .expect("telemetry")
            .muted
        };
        assert!(muted(&added), "the cricket comes back muted");
        assert!(muted("frogs"), "the frogs stayed muted");

        // A new place builds the scene again, and its sounds take voices
        // again: the mute goes with each by its id.
        run(&engine, Command::ScenePlace { place: None });
        play_for(&engine, BLOCK_SECONDS);
        assert!(muted("frogs"), "the frogs are muted in the new place");
        assert!(muted(&added), "and so is the cricket");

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
        assert!(!muted(&again), "a new sound sounds");
    }
}
