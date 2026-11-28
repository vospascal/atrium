//! Which of the scene's layer voices each placed layer holds, as the main
//! thread keeps it.
//!
//! A layer placed apart from its sound (`atrium_world::Layer::place`) sounds
//! from one of the scene's [`LAYER_VOICES`] layer voices, shared by all its
//! sounds. The audio thread only keeps what it is told
//! (`atrium_core::layer_place`), so the choice is made here: by a scene's
//! build, in scene order, and by an editor while the scene plays, against the
//! voices the playing scene already uses. One table, so the two never choose
//! from different ideas of what is free.

use atrium_core::layer_place::{lowest_free_layer_voice, LayerPlace, LayerVoiceOwner};
use atrium_core::telemetry::LAYER_VOICES;
use atrium_core::types::Vec3;

use super::description::{LayerDescription, SceneDescription};

// A voice given back is one bit of a `u16`.
const _: () = assert!(LAYER_VOICES <= u16::BITS as usize);

/// The scene's layer voices and the layer each is held by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LayerVoices {
    owners: [Option<LayerVoiceOwner>; LAYER_VOICES],
    /// The voices given back since [`Self::forget_given_back`], bit `n` for
    /// voice `n`: chosen only when no other is free, because a voice keeps
    /// playing the layer it held for its fade out (about 10 ms), which a new
    /// layer taking it at once would cut.
    given_back: u16,
}

/// A layer placed apart when every one of the scene's layer voices is held:
/// it is refused, not silently left with its sound.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoFreeLayerVoice {
    /// The sound's id and the layer's key, as the scene file writes them.
    pub sound: String,
    pub layer: String,
}

impl std::fmt::Display for NoFreeLayerVoice {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "sound `{}` layer `{}` cannot be placed apart: the scene's {LAYER_VOICES} placed \
             layers are all in use",
            self.sound, self.layer
        )
    }
}

impl std::error::Error for NoFreeLayerVoice {}

impl LayerVoices {
    /// The voices a built scene's sounds hold, as its description reports
    /// them.
    pub fn of(scene: &SceneDescription) -> Self {
        let mut voices = Self::default();
        for source in &scene.sources {
            voices.record(source.slot, &source.layers);
        }
        voices
    }

    /// Keep what the sound in `slot` holds now that it is built as
    /// `layers` describes: the voices of its placed layers, and none other.
    pub fn record(&mut self, slot: u16, layers: &[LayerDescription]) {
        self.give_back_sound(slot);
        for (index, layer) in layers.iter().enumerate() {
            if let Some(place) = layer.place {
                self.take(place.voice, slot, index);
            }
        }
    }

    /// The voice layer `layer` of the sound in `slot` holds, if it is placed.
    pub fn held(&self, slot: u16, layer: usize) -> Option<u8> {
        let wanted = owner(slot, layer);
        self.owners
            .iter()
            .position(|held| *held == Some(wanted))
            .map(|voice| voice as u8)
    }

    /// The voice to place layer `layer` of the sound in `slot` in: the one it
    /// holds, so it moves without switching voice, else the lowest free one
    /// not given back, else the lowest free one. `None` when all are held.
    pub fn choose(&self, slot: u16, layer: usize) -> Option<u8> {
        self.held(slot, layer).or_else(|| self.lowest_free())
    }

    /// Give `voice` to layer `layer` of the sound in `slot`, and any other
    /// voice that layer held back.
    pub fn take(&mut self, voice: u8, slot: u16, layer: usize) {
        self.take_for(voice, owner(slot, layer));
    }

    /// Give back the voice layer `layer` of the sound in `slot` holds, if it
    /// holds one, and say which.
    pub fn give_back(&mut self, slot: u16, layer: usize) -> Option<u8> {
        let voice = self.held(slot, layer)?;
        self.owners[voice as usize] = None;
        self.given_back |= 1 << voice;
        Some(voice)
    }

    /// Give back every voice the sound in `slot` holds: it was taken out.
    pub fn give_back_sound(&mut self, slot: u16) {
        for (voice, held) in self.owners.iter_mut().enumerate() {
            if held.is_some_and(|owner| owner.source == slot) {
                *held = None;
                self.given_back |= 1 << voice;
            }
        }
    }

    /// Forget which voices were given back: call it at the start of a step
    /// that may give some back and take others, so that only those given
    /// back within the step are chosen last.
    pub fn forget_given_back(&mut self) {
        self.given_back = 0;
    }

    /// The voice for each of `wanted`'s layers (by index, with its offset)
    /// when the sound in `slot` is built: each layer keeps the voice it
    /// holds, and a layer newly placed takes the lowest free one, a voice
    /// the sound gives up last. Fails with the index of the first layer
    /// that finds every voice held.
    pub fn places_for(
        &self,
        slot: u16,
        wanted: &[(usize, Vec3)],
    ) -> Result<Vec<(usize, LayerPlace)>, usize> {
        let mut voices = *self;
        voices.give_back_sound(slot);
        // The voices kept first, so a layer newly placed never takes one.
        for &(layer, _) in wanted {
            if let Some(voice) = self.held(slot, layer) {
                voices.take(voice, slot, layer);
            }
        }
        wanted
            .iter()
            .map(|&(layer, offset)| {
                let voice = match voices.held(slot, layer) {
                    Some(voice) => voice,
                    None => {
                        let voice = voices.lowest_free().ok_or(layer)?;
                        voices.take(voice, slot, layer);
                        voice
                    }
                };
                Ok((layer, LayerPlace { voice, offset }))
            })
            .collect()
    }

    fn take_for(&mut self, voice: u8, owner: LayerVoiceOwner) {
        for held in &mut self.owners {
            if *held == Some(owner) {
                *held = None;
            }
        }
        if let Some(held) = self.owners.get_mut(voice as usize) {
            *held = Some(owner);
            self.given_back &= !(1 << voice);
        }
    }

    fn in_use(&self) -> impl Iterator<Item = u8> + '_ {
        self.owners
            .iter()
            .enumerate()
            .filter(|(_, held)| held.is_some())
            .map(|(voice, _)| voice as u8)
    }

    fn lowest_free(&self) -> Option<u8> {
        let given_back =
            (0..LAYER_VOICES as u8).filter(|voice| self.given_back & (1 << voice) != 0);
        lowest_free_layer_voice(self.in_use().chain(given_back))
            .or_else(|| lowest_free_layer_voice(self.in_use()))
    }
}

fn owner(slot: u16, layer: usize) -> LayerVoiceOwner {
    LayerVoiceOwner {
        source: slot,
        layer: layer as u8,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AHEAD: Vec3 = Vec3 {
        x: 0.0,
        y: 2.0,
        z: 0.0,
    };

    /// Voices are taken lowest first in the order the sounds are built: the
    /// sound in slot 0 places layers 1 and 3 (voices 0 and 1), the sound in
    /// slot 1 places layer 0 (voice 2).
    #[test]
    fn voices_are_taken_lowest_first_in_scene_order() {
        let mut voices = LayerVoices::default();
        let first = voices
            .places_for(0, &[(1, AHEAD), (3, AHEAD)])
            .expect("free voices");
        assert_eq!(
            first
                .iter()
                .map(|(layer, place)| (*layer, place.voice))
                .collect::<Vec<_>>(),
            [(1, 0), (3, 1)]
        );
        for (layer, place) in &first {
            voices.take(place.voice, 0, *layer);
        }
        let second = voices.places_for(1, &[(0, AHEAD)]).expect("a free voice");
        assert_eq!(second[0].1.voice, 2);
        assert_eq!(second[0].1.offset, AHEAD);
    }

    /// Built again, a sound keeps the voice each placed layer holds; a layer
    /// newly placed takes the lowest free voice other than the one the sound
    /// gives up. Sound 0 holds voices 0 (layer 0) and 1 (layer 1), sound 1
    /// voice 2; rebuilt with layer 1 placed and layer 2 newly placed, layer 1
    /// keeps 1 and layer 2 takes 3, not 0, which layer 0 gives up.
    #[test]
    fn a_rebuilt_sound_keeps_its_voices() {
        let mut voices = LayerVoices::default();
        voices.take(0, 0, 0);
        voices.take(1, 0, 1);
        voices.take(2, 1, 0);
        let places = voices
            .places_for(0, &[(1, AHEAD), (2, AHEAD)])
            .expect("free voices");
        assert_eq!(
            places
                .iter()
                .map(|(layer, place)| (*layer, place.voice))
                .collect::<Vec<_>>(),
            [(1, 1), (2, 3)]
        );
    }

    /// Sixteen placed layers hold every voice: a seventeenth finds none and
    /// is named by its index, even listed before the four its sound keeps;
    /// a layer already placed still moves in its own.
    #[test]
    fn a_seventeenth_placed_layer_finds_no_voice() {
        let mut voices = LayerVoices::default();
        for slot in 0..4 {
            for layer in 0..4 {
                let voice = voices.choose(slot, layer).expect("a free voice");
                voices.take(voice, slot, layer);
            }
        }
        assert_eq!(voices.choose(4, 0), None);
        assert_eq!(voices.places_for(4, &[(0, AHEAD)]), Err(0));
        let all_kept_and_one_more = [5, 0, 1, 2, 3].map(|layer| (layer, AHEAD));
        assert_eq!(
            voices.places_for(3, &all_kept_and_one_more),
            Err(5),
            "a layer newly placed never takes the voice another keeps"
        );
        assert_eq!(voices.choose(3, 3), Some(15), "its own");
        assert_eq!(
            voices.places_for(3, &[(3, AHEAD)]).expect("its own")[0]
                .1
                .voice,
            15
        );
    }

    /// A voice given back is chosen last until the given-back list is
    /// forgotten: voices 0 to 2 taken, 1 given back, so the next is 3; once
    /// forgotten, 1 again. A sound taken out gives back all its voices.
    #[test]
    fn a_voice_given_back_is_chosen_last_within_a_step() {
        let mut voices = LayerVoices::default();
        for layer in 0..3 {
            voices.take(layer as u8, 0, layer);
        }
        assert_eq!(voices.give_back(0, 1), Some(1));
        assert_eq!(voices.give_back(0, 1), None, "it holds none now");
        assert_eq!(voices.choose(1, 0), Some(3));
        voices.forget_given_back();
        assert_eq!(voices.choose(1, 0), Some(1));
        voices.give_back_sound(0);
        assert_eq!(voices.held(0, 0), None);
        assert_eq!(voices.held(0, 2), None);
        assert_eq!(voices.choose(1, 0), Some(1), "only 0 and 2 were given back");
    }

    /// Taking a voice for a layer that holds another gives the other back: a
    /// layer sounds from one voice at most.
    #[test]
    fn a_layer_holds_one_voice_at_most() {
        let mut voices = LayerVoices::default();
        voices.take(4, 2, 1);
        voices.take(6, 2, 1);
        assert_eq!(voices.held(2, 1), Some(6));
        assert_eq!(voices.in_use().collect::<Vec<_>>(), [6]);
    }
}
