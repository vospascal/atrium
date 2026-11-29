//! A sound's layers, played: how each is mixed and where it is heard, and
//! how each is drawn.

use std::collections::BTreeMap;

use atrium::config::{layer_setting, turned_layer_color};
use atrium_core::commands::Command;
use atrium_core::layer_place::LayerPlace;
use atrium_world::{Entity, Layer, Place};

use super::{sound_in, Engine, Live};
use crate::api::{EngineError, Position, SourceDescription};

impl Engine {
    /// Mix layer `index` of the sound in `slot` as `layer`: heard at once,
    /// and reported by `scene()`.
    pub(crate) fn play_layer(
        &self,
        scene: &mut Live,
        slot: u16,
        index: usize,
        layer: &Layer,
    ) -> Result<(), EngineError> {
        let setting = layer_setting(layer);
        self.command(Command::SetSourceLayer {
            index: slot,
            layer: index as u8,
            setting,
        })?;
        if let Some(shown) =
            sound_in(&mut scene.description, slot).and_then(|source| source.layers.get_mut(index))
        {
            shown.level_db = setting.level_db;
            shown.solo = setting.solo;
            shown.mute = setting.mute;
        }
        Ok(())
    }

    /// Mix every layer of the sound in `slot` as `layers` has it, and one it
    /// leaves out as made: what undo puts back.
    pub(crate) fn play_layers(
        &self,
        scene: &mut Live,
        slot: u16,
        layers: &BTreeMap<String, Layer>,
    ) -> Result<(), EngineError> {
        for (index, key) in layer_keys(scene, slot).iter().enumerate() {
            let wanted = layers.get(key).cloned().unwrap_or_default();
            self.play_layer(scene, slot, index, &wanted)?;
        }
        Ok(())
    }

    /// Place layer `index` of the sound in `slot` `offset` from it, in the
    /// voice it holds or else the lowest free one, or take it back to the
    /// sound with `None`: heard at once, and reported by `scene()`.
    pub(crate) fn play_layer_place(
        &self,
        scene: &mut Live,
        slot: u16,
        index: usize,
        offset: Option<Position>,
    ) -> Result<(), EngineError> {
        if sound_in(&mut scene.description, slot).is_none() {
            return Ok(());
        }
        match offset {
            Some(offset) => {
                let voice = scene
                    .layer_voices
                    .choose(slot, index)
                    .ok_or(EngineError::NoFreeLayerVoice)?;
                let place = LayerPlace {
                    voice,
                    offset: offset.into(),
                };
                self.command(Command::layer_place(slot, index as u8, Some(place)))?;
                scene.layer_voices.take(voice, slot, index);
            }
            None => {
                if scene.layer_voices.held(slot, index).is_some() {
                    self.command(Command::layer_place(slot, index as u8, None))?;
                    scene.layer_voices.give_back(slot, index);
                }
            }
        }
        if let Some(shown) =
            sound_in(&mut scene.description, slot).and_then(|source| source.layers.get_mut(index))
        {
            shown.offset = offset;
        }
        Ok(())
    }

    /// Place each layer of the sound in `slot` that `places` names at its
    /// offset, and take every other back to the sound: what undo puts back.
    /// The ones taken back go first, so a voice given back here is chosen
    /// last by a layer placed here: it is still fading out of its layer.
    pub(crate) fn play_layer_places(
        &self,
        scene: &mut Live,
        slot: u16,
        places: &BTreeMap<String, Place>,
    ) -> Result<(), EngineError> {
        self.take_back_layers_not_in(scene, slot, places)?;
        for (index, key) in layer_keys(scene, slot).iter().enumerate() {
            if let Some(place) = places.get(key) {
                let offset = Position {
                    x: place.x,
                    y: place.y,
                    z: place.z,
                };
                self.play_layer_place(scene, slot, index, Some(offset))?;
            }
        }
        Ok(())
    }
}

impl Engine {
    /// Take every layer of the sound in `slot` that `places` does not name
    /// back to the sound. Undo does this for every sound before it places
    /// any layer, so a layer placed finds free the voice one of another
    /// sound gives back in the same step.
    pub(crate) fn take_back_layers_not_in(
        &self,
        scene: &mut Live,
        slot: u16,
        places: &BTreeMap<String, Place>,
    ) -> Result<(), EngineError> {
        for (index, key) in layer_keys(scene, slot).iter().enumerate() {
            if !places.contains_key(key) {
                self.play_layer_place(scene, slot, index, None)?;
            }
        }
        Ok(())
    }
}

/// Draw each layer of `source` in its colour: its own, as `entity` gives
/// it, else the sound's colour turned to a hue of its own.
pub(crate) fn color_layers(source: &mut SourceDescription, entity: &Entity) {
    let count = source.layers.len();
    for (index, layer) in source.layers.iter_mut().enumerate() {
        let own = entity
            .sound
            .layers
            .get(&layer.key)
            .and_then(|own| own.color.clone());
        layer.own_color = own.is_some();
        layer.color = own.unwrap_or_else(|| turned_layer_color(&source.color, index, count));
    }
}

/// The keys of the layers of the sound in `slot`, in its order.
fn layer_keys(scene: &mut Live, slot: u16) -> Vec<String> {
    sound_in(&mut scene.description, slot)
        .map(|source| {
            source
                .layers
                .iter()
                .map(|layer| layer.key.clone())
                .collect()
        })
        .unwrap_or_default()
}
