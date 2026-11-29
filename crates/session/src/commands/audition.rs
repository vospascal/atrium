//! Hearing a kind before it is placed, or one take of a sound on its own,
//! from the audition voice.

use atrium::config::read_preset;
use atrium::engine::edit::SceneEdit;
use atrium_world::{EntityId, Moves};

use super::rhythm::take_index;
use super::validate::{named, MOST_PATH_CHARS};
use crate::api::EngineError;
use crate::engine::shape::ALL_ROUND;
use crate::engine::{lock, Engine, AUDITION_SLOT};

/// The loudest a preview of a kind plays (dB SPL at 1 m), however loud the
/// kind itself is.
const PREVIEW_LEVEL_LIMIT: f32 = 80.0;

impl Engine {
    /// Play `preset` just ahead of the listener, to hear it before placing
    /// it, or stop with `None`. One preset is auditioned at a time, and it is
    /// not part of the scene: `scene()` does not list it.
    ///
    /// Building the sound decodes its recording or measures its generator, so
    /// this takes a moment. Keep it off a UI thread.
    pub(super) fn audition_preset(&self, preset: Option<&str>) -> Result<(), EngineError> {
        let mut edits = lock(&self.edits);
        self.end_audition(&mut edits)?;
        let Some(preset) = preset else {
            return Ok(());
        };
        self.require_audition_voice()?;
        let id = EntityId::unused("audition", []);
        // Heard two metres away, a kind as loud as thunder would hurt: a
        // preview is never louder than a raised voice.
        let level = read_preset(preset)
            .map_err(|error| EngineError::Scene(error.to_string()))?
            .level;
        let mut previewed = self.sound_ahead(preset.to_owned(), None, None);
        previewed.sound.level = Some(level.min(PREVIEW_LEVEL_LIMIT));
        let built = self
            .sounds()
            .build(&id, &previewed, AUDITION_SLOT)
            .map_err(|error| EngineError::Scene(error.to_string()))?;
        edits.send(SceneEdit::AddSource {
            slot: AUDITION_SLOT as u16,
            source: built.source,
            bands: built.bands,
            amplitude: built.amplitude,
        })?;
        // A kind that rests is told by the plan when to speak; heard on its
        // own it speaks at once.
        self.planner().preview_voice(AUDITION_SLOT, built.rhythm);
        edits.auditioned = true;
        Ok(())
    }

    /// Play the take named `take` of `sound` once, just ahead of the listener
    /// and all round, to hear it on its own; or stop with `None`. It plays
    /// from the audition voice, like `audition_preset`, and stops any
    /// audition in progress. Telemetry reports the audition voice's take while
    /// it sounds and nothing once it has ended. In a scene whose sounds take
    /// every voice there is none to hear it from, and it is refused. A take
    /// the sound does not have is refused.
    ///
    /// Building it decodes the recording, so this takes a moment. Keep it off
    /// a UI thread.
    pub(super) fn audition_take(&self, sound: &str, take: Option<&str>) -> Result<(), EngineError> {
        let mut edits = lock(&self.edits);
        self.end_audition(&mut edits)?;
        let Some(take) = take else {
            return Ok(());
        };
        self.require_audition_voice()?;
        let scene = lock(&self.scene);
        let slot = scene.slot_of(sound)?;
        let Some(source) = scene
            .description
            .sources
            .iter()
            .find(|source| source.slot == slot)
        else {
            return Ok(());
        };
        let index = take_index(source, take)?;
        let id =
            EntityId::new(&source.id).map_err(|error| EngineError::Scene(error.to_string()))?;
        let Some(mut entity) = scene
            .document
            .sounds
            .iter()
            .find(|(own, _)| **own == id)
            .map(|(_, entity)| entity.clone())
        else {
            return Ok(());
        };
        drop(scene);
        entity.place = self.place_ahead();
        entity.shape.width = Some(ALL_ROUND);
        entity.moves = Moves::Still;
        let built = self
            .sounds()
            .build_take(&id, &entity, index, AUDITION_SLOT)
            .map_err(|error| EngineError::Scene(error.to_string()))?;
        edits.send(SceneEdit::AddSource {
            slot: AUDITION_SLOT as u16,
            source: built.source,
            bands: built.bands,
            amplitude: built.amplitude,
        })?;
        edits.auditioned = true;
        Ok(())
    }
}

impl Engine {
    /// Whether `audition.preset` can run: the preset has a name, and to play
    /// it the audition voice is free.
    pub(super) fn check_audition_preset(&self, preset: Option<&str>) -> Result<(), EngineError> {
        let Some(preset) = preset else {
            return Ok(());
        };
        named("preset", preset, MOST_PATH_CHARS)?;
        self.require_audition_voice()
    }

    /// Whether `audition.take` can run: to play a take the audition voice is
    /// free, the scene has the sound, and the sound has the take.
    pub(super) fn check_audition_take(
        &self,
        sound: &str,
        take: Option<&str>,
    ) -> Result<(), EngineError> {
        let Some(take) = take else {
            return Ok(());
        };
        self.require_audition_voice()?;
        self.with_sound(sound, |source| take_index(source, take).map(drop))
    }
}
