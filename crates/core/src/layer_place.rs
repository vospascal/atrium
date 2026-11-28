//! A layer of a sound given a place of its own.
//!
//! A generator whose layers can be told apart (`SoundSource::layers_separable`)
//! may have any of them heard from somewhere else than the sound itself: the
//! pings of a recipe to the left while its chords stay ahead. Such a layer is
//! rendered as a voice of its own, at its sound's position plus an offset, so
//! moving the sound moves it, and moving it moves only it.
//!
//! The voices for placed layers are the scene's, [`LAYER_VOICES`] of them
//! shared by all its sources. Which one a layer takes is decided on the main
//! thread ([`lowest_free_layer_voice`]); the audio thread only keeps what it
//! is told, so nothing here allocates.

use crate::telemetry::LAYER_VOICES;
use crate::types::Vec3;

/// Where one layer is heard when it is placed apart from its sound: from the
/// scene's layer voice `voice` (below [`LAYER_VOICES`]), `offset` metres from
/// the sound's own position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayerPlace {
    pub voice: u8,
    pub offset: Vec3,
}

/// The `voice` a `Command::SetSourceLayerPlace` gives to take a layer back to
/// its sound. A command has no room for an `Option` around a place (its tag
/// would push it past the size every command is held to), so "no place" is
/// a voice no scene has.
pub const BACK_TO_THE_SOUND: u8 = u8::MAX;

impl LayerPlace {
    /// What a command's `voice` and `offset` ask for: `Some(None)` to take
    /// the layer back to its sound, `Some(Some(place))` to give it one, and
    /// `None` for nothing at all: a voice the scene does not have, or an
    /// offset that is not a number.
    pub fn requested(voice: u8, offset: Vec3) -> Option<Option<LayerPlace>> {
        if voice == BACK_TO_THE_SOUND {
            return Some(None);
        }
        let finite = offset.x.is_finite() && offset.y.is_finite() && offset.z.is_finite();
        ((voice as usize) < LAYER_VOICES && finite).then_some(Some(LayerPlace { voice, offset }))
    }
}

/// Which layer of which source one of the scene's layer voices plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayerVoiceOwner {
    /// The source's slot in the scene.
    pub source: u16,
    pub layer: u8,
}

/// The lowest of the scene's layer voices not among `in_use`, or `None` when
/// all [`LAYER_VOICES`] are taken: a layer placed then has to be refused,
/// not silently cut. Voices beyond the scene's are ignored.
pub fn lowest_free_layer_voice(in_use: impl IntoIterator<Item = u8>) -> Option<u8> {
    let mut taken = [false; LAYER_VOICES];
    for voice in in_use {
        if let Some(slot) = taken.get_mut(voice as usize) {
            *slot = true;
        }
    }
    taken
        .iter()
        .position(|taken| !taken)
        .map(|voice| voice as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// None taken: voice 0. 0, 1 and 3 taken: 2, the lowest gap. All sixteen
    /// taken: none, so a seventeenth placed layer finds no voice; a voice
    /// beyond the scene's (16, or the sentinel) takes nothing.
    #[test]
    fn the_lowest_free_voice_is_chosen_and_a_seventeenth_finds_none() {
        assert_eq!(lowest_free_layer_voice([]), Some(0));
        assert_eq!(lowest_free_layer_voice([0, 1, 3]), Some(2));
        assert_eq!(lowest_free_layer_voice([3, 1, 0, 2]), Some(4));
        let all = 0..LAYER_VOICES as u8;
        assert_eq!(lowest_free_layer_voice(all.clone()), None);
        assert_eq!(
            lowest_free_layer_voice(all.skip(1).chain([16, BACK_TO_THE_SOUND])),
            Some(0)
        );
    }

    /// The sentinel takes a layer back; a voice the scene has places it; a
    /// voice beyond the sixteen, or an offset that is not a number, asks
    /// nothing.
    #[test]
    fn a_command_asks_for_a_place_back_or_nothing() {
        let offset = Vec3::new(-2.0, 0.0, 0.5);
        assert_eq!(LayerPlace::requested(BACK_TO_THE_SOUND, offset), Some(None));
        assert_eq!(
            LayerPlace::requested(15, offset),
            Some(Some(LayerPlace { voice: 15, offset }))
        );
        assert_eq!(LayerPlace::requested(16, offset), None);
        assert_eq!(
            LayerPlace::requested(0, Vec3::new(f32::NAN, 0.0, 0.0)),
            None
        );
    }
}
