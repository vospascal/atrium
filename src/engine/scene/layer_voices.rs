//! The scene's layer voices: which layer of which source each plays.
//!
//! A layer given a place of its own (`atrium_core::layer_place`) is rendered
//! by one of the scene's `LAYER_VOICES` voices. The main thread chooses
//! which; the audio thread keeps the choice in a fixed table, so nothing here
//! allocates. A layer taken back to its sound keeps its voice until it has
//! faded out of it, so the fade is heard.

use atrium_core::layer_place::{LayerPlace, LayerVoiceOwner};
use atrium_core::types::Vec3;

use super::AudioScene;

impl AudioScene {
    /// What `Command::SetSourceLayerPlace` asks: give layer `layer` of source
    /// `index` the voice `voice` at `offset` from its sound, or take it back
    /// with `atrium_core::layer_place::BACK_TO_THE_SOUND`. Ignored for a
    /// source that cannot tell its layers apart, a layer it does not have, a
    /// voice the scene does not have, or an offset that is not a number.
    pub(super) fn place_layer(&mut self, index: usize, layer: usize, voice: u8, offset: Vec3) {
        let Some(asked) = LayerPlace::requested(voice, offset) else {
            return;
        };
        let Some(source) = self.sources.get_mut(index) else {
            return;
        };
        if !source.layers_separable() || layer >= source.layer_count() {
            return;
        }
        source.set_layer_place(layer, asked);
        if let Some(place) = asked {
            let owner = LayerVoiceOwner {
                source: index as u16,
                layer: layer as u8,
            };
            self.claim_layer_voice(place.voice as usize, owner);
        }
    }

    /// Give voice `voice` to `owner`. A layer still placed in it goes back to
    /// its sound (the main thread chose a voice in use; that layer's fade out
    /// of it is not heard), and any other voice `owner` held is given up: a
    /// layer sounds from one voice at most. A placed layer moved to another
    /// voice switches over at once, without a cross-fade (its new voice's
    /// renderer starts from whatever it last held); the main thread keeps a
    /// layer's voice while it moves it, so only a new choice of voice does
    /// this.
    fn claim_layer_voice(&mut self, voice: usize, owner: LayerVoiceOwner) {
        if let Some(previous) = self.layer_voices[voice].filter(|previous| *previous != owner) {
            if let Some(source) = self.sources.get_mut(previous.source as usize) {
                let layer = previous.layer as usize;
                if source
                    .layer_place(layer)
                    .is_some_and(|place| place.voice as usize == voice)
                {
                    source.set_layer_place(layer, None);
                }
            }
        }
        for held in &mut self.layer_voices {
            if *held == Some(owner) {
                *held = None;
            }
        }
        self.layer_voices[voice] = Some(owner);
    }

    /// Free every layer voice source `index` held: its sound was swapped out
    /// of its slot.
    pub(super) fn free_layer_voices_of(&mut self, index: usize) {
        for held in &mut self.layer_voices {
            if held.is_some_and(|owner| owner.source as usize == index) {
                *held = None;
            }
        }
    }

    /// Give source `index` the voices its layers were placed in when it was
    /// built: a sound swapped into its slot, or a scene being built.
    pub(super) fn claim_layer_voices_of(&mut self, index: usize) {
        let Some(source) = self.sources.get(index) else {
            return;
        };
        let mut placed = [None; atrium_core::layers::MOST_LAYERS];
        for (layer, place) in placed.iter_mut().enumerate().take(source.layer_count()) {
            *place = source.layer_place(layer);
        }
        for (layer, place) in placed.into_iter().enumerate() {
            if let Some(place) = place {
                let owner = LayerVoiceOwner {
                    source: index as u16,
                    layer: layer as u8,
                };
                self.claim_layer_voice(place.voice as usize, owner);
            }
        }
    }

    /// Keep the voices of every layer the scene was built with placed, and
    /// remember them for `ResetScene`. Called once the scene is built.
    pub(crate) fn keep_built_layer_places(&mut self) {
        for index in 0..self.sources.len() {
            self.claim_layer_voices_of(index);
        }
        for (built, held) in self.built_layer_places.iter_mut().zip(&self.layer_voices) {
            *built = held.and_then(|owner| {
                let place =
                    self.sources[owner.source as usize].layer_place(owner.layer as usize)?;
                Some((owner, place.offset))
            });
        }
    }

    /// Back to the layer places the scene was built with: every layer placed
    /// now goes back to its sound, fading out of its voice, and every layer
    /// built with a place is given it again (one placed in it still is, so
    /// it stays without a fade).
    pub(super) fn restore_built_layer_places(&mut self) {
        for owner in self.layer_voices.iter().flatten() {
            if let Some(source) = self.sources.get_mut(owner.source as usize) {
                if source.layer_place(owner.layer as usize).is_some() {
                    source.set_layer_place(owner.layer as usize, None);
                }
            }
        }
        for (voice, built) in self.built_layer_places.into_iter().enumerate() {
            let Some((owner, offset)) = built else {
                continue;
            };
            let Some(source) = self.sources.get_mut(owner.source as usize) else {
                continue;
            };
            source.set_layer_place(
                owner.layer as usize,
                Some(LayerPlace {
                    voice: voice as u8,
                    offset,
                }),
            );
            self.claim_layer_voice(voice, owner);
        }
    }

    /// Free the layer voices whose layer no longer sounds from them: taken
    /// back to its sound, and faded out of its voice in a block already
    /// rendered.
    pub(super) fn release_silent_layer_voices(&mut self) {
        for held in &mut self.layer_voices {
            let Some(owner) = *held else {
                continue;
            };
            let sounding = self
                .sources
                .get_mut(owner.source as usize)
                .is_some_and(|source| source.layer_voice(owner.layer as usize).is_some());
            if !sounding {
                *held = None;
            }
        }
    }

    /// The voices in use, as the main thread would list them.
    #[cfg(test)]
    pub(crate) fn layer_voices_in_use(&self) -> Vec<(u8, LayerVoiceOwner)> {
        (0..atrium_core::telemetry::LAYER_VOICES)
            .filter_map(|voice| Some((voice as u8, self.layer_voices[voice]?)))
            .collect()
    }
}

#[cfg(test)]
mod tests;
