//! The scene's sounds as the audio thread plays them: building one again in
//! its voice, starting one in the lowest free voice, taking one out.

use atrium::config::SoundBuilder;
use atrium::engine::edit::SceneEdit;
use atrium_core::telemetry::MAX_SOURCES;
use atrium_world::{Entity, EntityId, Moves, Shape, Sound, When};

use super::edits::Edits;
use super::{build_failed, sound_in, Engine, Live};
use crate::api::{EngineError, SourceDescription};

impl Engine {
    /// Build the sound in `slot` again from the scene file and put it in its
    /// voice in place of the one playing, keeping it muted if it was.
    pub(crate) fn rebuild(
        &self,
        edits: &mut Edits,
        scene: &mut Live,
        slot: u16,
    ) -> Result<(), EngineError> {
        let Some(source) = sound_in(&mut scene.description, slot) else {
            return Ok(());
        };
        let id =
            EntityId::new(&source.id).map_err(|error| EngineError::Scene(error.to_string()))?;
        let Some(entity) = scene
            .document
            .sounds
            .iter()
            .find(|(own, _)| **own == id)
            .map(|(_, entity)| entity.clone())
        else {
            return Ok(());
        };
        // Its placed layers keep the voices they hold.
        let mut built = self
            .sounds()
            .build_among(&id, &entity, slot as usize, &scene.layer_voices)
            .map_err(build_failed)?;
        if scene.muted.contains(id.as_str()) {
            built.source.set_muted(true);
        }
        let rhythm = built.rhythm.take();
        let follows = std::mem::take(&mut built.follows);
        edits.send(SceneEdit::AddSource {
            slot,
            source: built.source,
            bands: built.bands,
            amplitude: built.amplitude,
        })?;
        // After the new voice is on its way, so no utterance reaches the old one.
        self.planner()
            .add_voice(slot as usize, id.as_str(), rhythm, follows);
        scene.layer_voices.record(slot, &built.description.layers);
        if let Some(source) = sound_in(&mut scene.description, slot) {
            *source = built.description.into();
        }
        Ok(())
    }

    /// Build `entity` as `id` in the lowest free voice and start it, its
    /// placed layers in the lowest free layer voices, silent if the listener
    /// silenced a sound of that id.
    pub(crate) fn play_added(
        &self,
        edits: &mut Edits,
        scene: &mut Live,
        id: &EntityId,
        entity: &Entity,
    ) -> Result<SourceDescription, EngineError> {
        let slot = (0..MAX_SOURCES)
            .find(|slot| {
                scene
                    .description
                    .sources
                    .iter()
                    .all(|source| source.slot as usize != *slot)
            })
            .ok_or(EngineError::NoFreeVoice)?;
        let mut built = self
            .sounds()
            .build_among(id, entity, slot, &scene.layer_voices)
            .map_err(build_failed)?;
        // A sound the listener silenced comes back silent when an undo puts
        // it back.
        if scene.muted.contains(id.as_str()) {
            built.source.set_muted(true);
        }
        edits.send(SceneEdit::AddSource {
            slot: slot as u16,
            source: built.source,
            bands: built.bands,
            amplitude: built.amplitude,
        })?;
        self.planner()
            .add_voice(slot, id.as_str(), built.rhythm, built.follows);
        scene
            .layer_voices
            .record(slot as u16, &built.description.layers);
        let added: SourceDescription = built.description.into();
        scene.description.sources.push(added.clone());
        Ok(added)
    }

    /// Silence the voice in `slot` and free it. The listener's mute of the
    /// sound stays, for an undo that brings it back.
    pub(crate) fn play_removed(
        &self,
        edits: &mut Edits,
        scene: &mut Live,
        slot: u16,
    ) -> Result<(), EngineError> {
        edits.send(SceneEdit::RemoveSource {
            slot,
            filler: SoundBuilder::silence(),
        })?;
        self.planner().remove_voice(slot as usize);
        scene
            .description
            .sources
            .retain(|source| source.slot != slot);
        scene.layer_voices.give_back_sound(slot);
        Ok(())
    }

    /// A sound made from `preset`, standing a short way ahead of where the
    /// scene puts the listener, at ear height.
    pub(crate) fn sound_ahead(
        &self,
        preset: String,
        name: Option<String>,
        group: Option<String>,
    ) -> Entity {
        Entity {
            name,
            color: None,
            group,
            sound: Sound {
                preset: Some(preset),
                audio: None,
                level: None,
                layers: Default::default(),
            },
            shape: Shape::default(),
            place: self.place_ahead(),
            when: When::default(),
            follows: None,
            moves: Moves::Still,
        }
    }
}
