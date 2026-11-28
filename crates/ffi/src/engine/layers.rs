//! A sound's layers: how each is mixed, where it is heard and how it is
//! drawn, set while it plays.

use std::collections::BTreeMap;

use atrium::config::{is_color_code, layer_setting, turned_layer_color};
use atrium_core::commands::Command;
use atrium_core::layer_place::LayerPlace;
use atrium_core::layers::LAYER_LEVEL_RANGE_DB;
use atrium_world::{Entity, Layer, Place};

use super::{finite, lock, rounded, sound_in, Engine, Live};
use crate::api::{EngineError, Position, SourceDescription};

#[uniffi::export]
impl Engine {
    /// Mix the layer `key` of the sound in `slot` (from its
    /// `SourceDescription::layers`): `level_db` against the layer as the
    /// generator makes it, from −60 to +12 dB, to a tenth of a dB; `solo` to
    /// hear it alone with any other soloed layer of the sound; `mute` to
    /// leave it out unless soloed. It glides there in about 10 ms, so it
    /// never clicks. `scene()` reports it, the scene file keeps it, and undo
    /// takes it back. Where it is placed and its colour stay as they are. A
    /// slot that holds no sound, or a level that is not a number, changes
    /// nothing; a key the sound has no layer for is an error.
    pub fn set_source_layer(
        &self,
        slot: u16,
        key: String,
        level_db: f32,
        solo: bool,
        mute: bool,
    ) -> Result<(), EngineError> {
        if !level_db.is_finite() {
            return Ok(());
        }
        let level = rounded(
            level_db.clamp(LAYER_LEVEL_RANGE_DB.0, LAYER_LEVEL_RANGE_DB.1),
            10.0,
        );
        let mut scene = lock(&self.scene);
        let Some(index) = layer_index(&mut scene, slot, &key)? else {
            return Ok(());
        };
        let layer = edit_layer(&mut scene, slot, key, |layer| {
            layer.level = level;
            layer.solo = solo;
            layer.mute = mute;
        })
        .unwrap_or(Layer {
            level,
            solo,
            mute,
            ..Layer::default()
        });
        self.play_layer(&mut scene, slot, index, &layer)
    }

    /// Place the layer `key` of the sound in `slot` apart from it, `offset`
    /// metres from the sound's position (x east, y north, z up), or move it
    /// there if it is placed already; or, with `None`, take it back to the
    /// sound. Placed, it is heard from there as a voice of its own and moves
    /// with its sound; `SoundLayer::offset` reports where, to the
    /// centimetre, the scene file keeps it as the layer's `place`, and undo
    /// takes it back.
    ///
    /// A layer placed holds one of the scene's 16 layer voices, shared by
    /// all its sounds: moving it keeps its voice, so it glides without a
    /// click; placing one takes the lowest free voice. With all 16 held it
    /// is refused with `EngineError::NoFreeLayerVoice` and nothing changes.
    /// A sound whose layers cannot be told apart
    /// (`SourceDescription::layers_separable` false) refuses a place with
    /// an error, and a key it has no layer for is an error. A slot that
    /// holds no sound, an offset that is not a number, or `None` for a layer
    /// not placed, changes nothing.
    pub fn set_source_layer_place(
        &self,
        slot: u16,
        key: String,
        offset: Option<Position>,
    ) -> Result<(), EngineError> {
        if offset.is_some_and(|offset| !finite(offset)) {
            return Ok(());
        }
        let offset = offset.map(|offset| Position {
            x: rounded(offset.x, 100.0),
            y: rounded(offset.y, 100.0),
            z: rounded(offset.z, 100.0),
        });
        let mut scene = lock(&self.scene);
        let Some(index) = layer_index(&mut scene, slot, &key)? else {
            return Ok(());
        };
        if let Some(source) = sound_in(&mut scene.description, slot) {
            if offset.is_some() && !source.layers_separable {
                return Err(EngineError::Scene(format!(
                    "the layers of {} cannot be placed apart yet",
                    source.name
                )));
            }
        }
        scene.layer_voices.forget_given_back();
        // Heard first: with no voice free, the scene file is left as it was.
        self.play_layer_place(&mut scene, slot, index, offset)?;
        edit_layer(&mut scene, slot, key, |layer| {
            layer.place = offset.map(|offset| Place {
                x: offset.x,
                y: offset.y,
                z: offset.z,
            });
        });
        Ok(())
    }

    /// Draw the layer `key` of the sound in `slot` in `color` (`#rrggbb`),
    /// or with `None` in the sound's colour turned to its own hue again.
    /// `SoundLayer::color` reports it, the scene file keeps it, and undo
    /// takes it back. Nothing heard changes. A colour that is not `#rrggbb`,
    /// or a slot that holds no sound, changes nothing; a key the sound has no
    /// layer for is an error.
    pub fn set_source_layer_color(
        &self,
        slot: u16,
        key: String,
        color: Option<String>,
    ) -> Result<(), EngineError> {
        if color.as_deref().is_some_and(|color| !is_color_code(color)) {
            return Ok(());
        }
        let mut scene = lock(&self.scene);
        if layer_index(&mut scene, slot, &key)?.is_none() {
            return Ok(());
        }
        edit_layer(&mut scene, slot, key, |layer| layer.color = color);
        let Some(entity) = scene.entity_in(slot).cloned() else {
            return Ok(());
        };
        if let Some(source) = sound_in(&mut scene.description, slot) {
            color_layers(source, &entity);
        }
        Ok(())
    }
}

impl Engine {
    /// Mix layer `index` of the sound in `slot` as `layer`: heard at once,
    /// and reported by `scene()`.
    fn play_layer(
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
    pub(super) fn play_layers(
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
    fn play_layer_place(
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
    pub(super) fn play_layer_places(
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
    pub(super) fn take_back_layers_not_in(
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
pub(super) fn color_layers(source: &mut SourceDescription, entity: &Entity) {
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

/// Where the layer `key` is among the layers of the sound in `slot`: `None`
/// for a slot that holds no sound, an error for a key it has no layer for.
fn layer_index(scene: &mut Live, slot: u16, key: &str) -> Result<Option<usize>, EngineError> {
    let Some(source) = sound_in(&mut scene.description, slot) else {
        return Ok(None);
    };
    match source.layers.iter().position(|known| known.key == key) {
        Some(index) => Ok(Some(index)),
        None => Err(EngineError::Scene(format!(
            "{} has no layer `{key}`",
            source.name
        ))),
    }
}

/// Change the layer `key` of the sound in `slot` in the scene file, which
/// leaves it out once it is as made again, and give what it is now.
fn edit_layer(
    scene: &mut Live,
    slot: u16,
    key: String,
    change: impl FnOnce(&mut Layer),
) -> Option<Layer> {
    let entity = scene.entity_in(slot)?;
    let layer = entity.sound.layers.entry(key.clone()).or_default();
    change(layer);
    let now = layer.clone();
    if now.is_as_made() {
        entity.sound.layers.remove(&key);
    }
    Some(now)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::SoundLayer;

    fn at_the_repository_root() {
        std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
            .expect("repository root");
    }

    fn at(x: f32, y: f32, z: f32) -> Position {
        Position { x, y, z }
    }

    /// The layers of the sound in `slot` as `scene()` reports them.
    fn layers_of(engine: &Engine, slot: u16) -> Vec<SoundLayer> {
        engine
            .scene()
            .sources
            .into_iter()
            .find(|source| source.slot == slot)
            .expect("the sound")
            .layers
    }

    /// Each layer's offset, as `scene()` reports it.
    fn offsets(engine: &Engine, slot: u16) -> Vec<Option<Position>> {
        layers_of(engine, slot)
            .into_iter()
            .map(|layer| layer.offset)
            .collect()
    }

    /// The layer voice each layer of the sound in `slot` holds.
    fn voices(engine: &Engine, slot: u16) -> Vec<Option<u8>> {
        let scene = lock(&engine.scene);
        (0..4)
            .map(|layer| scene.layer_voices.held(slot, layer))
            .collect()
    }

    /// The layer `key` of the sound in `slot` as the scene file keeps it.
    fn kept_layer(engine: &Engine, slot: u16, key: &str) -> Option<Layer> {
        let mut scene = lock(&engine.scene);
        scene.entity_in(slot)?.sound.layers.get(key).cloned()
    }

    /// Calm 2's pings (layer 2) placed at (−2.004, −0.5, 0) are reported and
    /// kept at (−2.0, −0.5, 0), to the centimetre, from layer voice 0, the
    /// lowest; moved to (−1, 0, 0.5) they keep voice 0; the swoosh placed
    /// next takes voice 1; the pings taken back give theirs up and leave the
    /// file. Each step undoes to the one before and redoes, the pings taking
    /// voice 0 again; a key the recipe has no layer for is an error; an
    /// offset that is not a number changes nothing.
    #[test]
    fn a_layer_is_placed_moved_and_taken_back_undone_and_redone() {
        at_the_repository_root();
        let engine = Engine::new("scenes/recipe-calm-2.yaml".into()).expect("scene should play");
        engine.set_volume(0.0).expect("volume");
        let pad = engine.scene().sources[0].clone();
        assert!(pad.layers_separable);
        let keys: Vec<String> = pad.layers.iter().map(|layer| layer.key.clone()).collect();
        assert_eq!(keys, ["chords", "colour", "pings", "swoosh"]);
        assert_eq!(offsets(&engine, pad.slot), [None, None, None, None]);
        let slot = pad.slot;

        let mut seen = vec![engine.scene()];
        engine.remember("Place pings".into());
        engine
            .set_source_layer_place(slot, "pings".into(), Some(at(-2.004, -0.5, 0.0)))
            .expect("placed");
        assert_eq!(
            offsets(&engine, slot),
            [None, None, Some(at(-2.0, -0.5, 0.0)), None]
        );
        assert_eq!(voices(&engine, slot), [None, None, Some(0), None]);
        assert_eq!(
            kept_layer(&engine, slot, "pings").and_then(|layer| layer.place),
            Some(Place {
                x: -2.0,
                y: -0.5,
                z: 0.0
            })
        );
        seen.push(engine.scene());

        engine.remember("Move pings".into());
        engine
            .set_source_layer_place(slot, "pings".into(), Some(at(-1.0, 0.0, 0.5)))
            .expect("moved");
        assert_eq!(offsets(&engine, slot)[2], Some(at(-1.0, 0.0, 0.5)));
        assert_eq!(voices(&engine, slot)[2], Some(0), "it keeps its voice");
        seen.push(engine.scene());

        engine.remember("Place swoosh".into());
        engine
            .set_source_layer_place(slot, "swoosh".into(), Some(at(1.2, -2.6, 0.6)))
            .expect("placed");
        assert_eq!(voices(&engine, slot), [None, None, Some(0), Some(1)]);
        seen.push(engine.scene());

        engine.remember("Pings back".into());
        engine
            .set_source_layer_place(slot, "pings".into(), None)
            .expect("taken back");
        assert_eq!(
            offsets(&engine, slot),
            [None, None, None, Some(at(1.2, -2.6, 0.6))]
        );
        assert_eq!(voices(&engine, slot), [None, None, None, Some(1)]);
        assert_eq!(kept_layer(&engine, slot, "pings"), None, "as made again");
        seen.push(engine.scene());

        assert!(engine
            .set_source_layer_place(slot, "bells".into(), Some(at(1.0, 0.0, 0.0)))
            .is_err());
        engine
            .set_source_layer_place(slot, "chords".into(), Some(at(f32::NAN, 0.0, 0.0)))
            .expect("nothing");
        assert_eq!(engine.scene(), seen[4], "nothing changed");

        for expected in seen.iter().rev().skip(1) {
            assert!(engine.undo().expect("undo"));
            assert_eq!(&engine.scene(), expected);
        }
        assert_eq!(voices(&engine, slot), [None; 4], "every voice given back");
        for expected in seen.iter().skip(1) {
            assert!(engine.redo().expect("redo"));
            assert_eq!(&engine.scene(), expected);
        }
        assert_eq!(voices(&engine, slot), [None, None, None, Some(1)]);
        engine.undo().expect("undo");
        assert_eq!(
            voices(&engine, slot),
            [None, None, Some(0), Some(1)],
            "the pings take voice 0 again"
        );
    }

    /// Calm 2's four layers placed take voices 0 to 3, and three copies of
    /// it take 4 to 15, each placed as the original. A fourth copy, and a
    /// layer of a fifth recipe, find all sixteen held and are refused with
    /// nothing changed. The river's layers cannot be told apart, and a place
    /// for one is refused. The second copy removed gives its four back (8 to
    /// 11), so the fifth recipe's chords take 8, the lowest. Built again as
    /// a point (a recipe is ambient as made), the pad keeps its places in
    /// voices 0 to 3. With the chords taken back, undoing the removal brings
    /// the copy back with its places in the four voices free, 8 to 11, and
    /// the pad, built again ambient, keeps 0 to 3.
    #[test]
    fn layer_voices_are_shared_copied_freed_and_kept() {
        at_the_repository_root();
        let engine = Engine::new("scenes/recipe-calm-2.yaml".into()).expect("scene should play");
        engine.set_volume(0.0).expect("volume");
        let pad = engine.scene().sources[0].slot;
        let offsets_placed = [
            at(0.0, 0.0, 1.5),
            at(1.0, 0.0, 0.0),
            at(-2.0, -0.5, 0.0),
            at(1.2, -2.6, 0.6),
        ];
        for (key, offset) in ["chords", "colour", "pings", "swoosh"]
            .into_iter()
            .zip(offsets_placed)
        {
            engine
                .set_source_layer_place(pad, key.into(), Some(offset))
                .expect("placed");
        }
        assert_eq!(voices(&engine, pad), [Some(0), Some(1), Some(2), Some(3)]);

        let copies: Vec<u16> = (0..3)
            .map(|_| engine.duplicate_sound(pad, None).expect("a copy").slot)
            .collect();
        for (number, copy) in copies.iter().enumerate() {
            let first = 4 + 4 * number as u8;
            assert_eq!(
                voices(&engine, *copy),
                [
                    Some(first),
                    Some(first + 1),
                    Some(first + 2),
                    Some(first + 3)
                ]
            );
            assert_eq!(
                offsets(&engine, *copy),
                offsets_placed.map(Some),
                "placed as the original"
            );
        }

        let full = engine.scene();
        let full_file = lock(&engine.scene).document.sounds.clone();
        assert!(matches!(
            engine.duplicate_sound(pad, None),
            Err(EngineError::NoFreeLayerVoice)
        ));
        assert_eq!(engine.scene(), full, "no copy added");
        assert_eq!(lock(&engine.scene).document.sounds, full_file);

        let fifth = engine
            .add_sound("sources/recipes/calm-2.yaml".into(), None)
            .expect("a recipe placing nothing")
            .slot;
        let with_fifth = engine.scene();
        let file_with_fifth = lock(&engine.scene).document.sounds.clone();
        assert!(matches!(
            engine.set_source_layer_place(fifth, "chords".into(), Some(at(0.0, 0.0, 1.0))),
            Err(EngineError::NoFreeLayerVoice)
        ));
        assert_eq!(engine.scene(), with_fifth, "nothing changed");
        assert_eq!(lock(&engine.scene).document.sounds, file_with_fifth);

        let river = engine
            .add_sound("sources/water/river.yaml".into(), None)
            .expect("a river");
        assert!(!river.layers_separable);
        assert!(matches!(
            engine.set_source_layer_place(river.slot, "spray".into(), Some(at(1.0, 0.0, 0.0))),
            Err(EngineError::Scene(_))
        ));

        let removed = engine
            .scene()
            .sources
            .into_iter()
            .find(|source| source.slot == copies[1])
            .expect("the second copy")
            .id;
        engine.remember("Remove".into());
        engine.remove_sound(copies[1]).expect("removed");
        assert_eq!(voices(&engine, copies[1]), [None; 4]);
        engine
            .set_source_layer_place(fifth, "chords".into(), Some(at(0.0, 0.0, 1.0)))
            .expect("a voice is free now");
        assert_eq!(voices(&engine, fifth)[0], Some(8), "the lowest given back");

        assert_eq!(
            engine.scene().sources[0].emitter_kind,
            crate::api::EmitterKind::Field
        );
        engine.set_source_ambient(pad, false).expect("a point");
        assert_eq!(
            engine.scene().sources[0].emitter_kind,
            crate::api::EmitterKind::Object
        );
        assert_eq!(voices(&engine, pad), [Some(0), Some(1), Some(2), Some(3)]);
        assert_eq!(offsets(&engine, pad), offsets_placed.map(Some));

        engine
            .set_source_layer_place(fifth, "chords".into(), None)
            .expect("taken back");
        assert!(engine.undo().expect("undo the removal"));
        let back = engine
            .scene()
            .sources
            .into_iter()
            .find(|source| source.id == removed)
            .expect("the copy is back");
        assert_eq!(
            back.layers
                .iter()
                .map(|layer| layer.offset)
                .collect::<Vec<_>>(),
            offsets_placed.map(Some)
        );
        let mut held: Vec<u8> = voices(&engine, back.slot).into_iter().flatten().collect();
        held.sort_unstable();
        assert_eq!(held, [8, 9, 10, 11]);
        assert_eq!(voices(&engine, pad), [Some(0), Some(1), Some(2), Some(3)]);
        assert_eq!(
            engine.scene().sources[0].emitter_kind,
            crate::api::EmitterKind::Field
        );
    }

    /// A layer given `#4fc3f7` is drawn in it and the file keeps it; cleared,
    /// it is drawn in the sound's colour turned to its own hue again (the
    /// pings, the third of Calm 2's four layers, half a turn from slot 0's
    /// `#ff6b35`: `#35c9ff`); a colour that is not `#rrggbb` changes nothing;
    /// undo and redo put each back. A new colour for the sound turns the
    /// layers without their own from it: `#336699` (H = 210°, S = 0.5,
    /// L = 0.4) gives the pings H = 30°, so C = 0.4, m = 0.2,
    /// X = 0.4 · (1 − |0.5 − 1|) = 0.2 and (C, X, 0) + m = (0.6, 0.4, 0.2):
    /// `#996633`.
    #[test]
    fn a_layers_colour_is_set_cleared_and_undone() {
        at_the_repository_root();
        let engine = Engine::new("scenes/recipe-calm-2.yaml".into()).expect("scene should play");
        engine.set_volume(0.0).expect("volume");
        let pad = engine.scene().sources[0].clone();
        let colors = |engine: &Engine| -> Vec<String> {
            layers_of(engine, pad.slot)
                .into_iter()
                .map(|layer| layer.color)
                .collect()
        };
        assert_eq!(pad.color, "#ff6b35");
        assert_eq!(
            colors(&engine),
            ["#ff6b35", "#64ff35", "#35c9ff", "#d035ff"]
        );
        let pings_own = |engine: &Engine| layers_of(engine, pad.slot)[2].own_color;
        assert!(layers_of(&engine, pad.slot)
            .iter()
            .all(|layer| !layer.own_color));

        engine.remember("Colour".into());
        engine
            .set_source_layer_color(pad.slot, "pings".into(), Some("#4fc3f7".into()))
            .expect("coloured");
        assert_eq!(colors(&engine)[2], "#4fc3f7");
        assert!(pings_own(&engine));
        assert_eq!(
            kept_layer(&engine, pad.slot, "pings").and_then(|layer| layer.color),
            Some("#4fc3f7".into())
        );
        engine
            .set_source_layer_color(pad.slot, "pings".into(), Some("blue".into()))
            .expect("nothing");
        assert_eq!(colors(&engine)[2], "#4fc3f7");

        engine.remember("Clear".into());
        engine
            .set_source_layer_color(pad.slot, "pings".into(), None)
            .expect("cleared");
        assert_eq!(colors(&engine)[2], "#35c9ff");
        assert!(!pings_own(&engine));
        assert_eq!(kept_layer(&engine, pad.slot, "pings"), None);

        assert!(engine.undo().expect("undo"));
        assert_eq!(colors(&engine)[2], "#4fc3f7");
        assert!(pings_own(&engine));
        assert!(engine.undo().expect("undo"));
        assert_eq!(colors(&engine)[2], "#35c9ff");
        assert!(!pings_own(&engine));
        assert!(engine.redo().expect("redo"));
        assert_eq!(colors(&engine)[2], "#4fc3f7");

        engine
            .set_source_identity(pad.slot, "Calm 2".into(), Some("#336699".into()), None)
            .expect("identity");
        assert_eq!(colors(&engine)[0], "#336699");
        assert_eq!(colors(&engine)[2], "#4fc3f7", "its own colour stays");
        engine
            .set_source_layer_color(pad.slot, "pings".into(), None)
            .expect("cleared");
        assert_eq!(colors(&engine)[2], "#996633");
    }

    /// The layers the scene file keeps for its first sound.
    fn kept_layers(engine: &Engine) -> BTreeMap<String, Layer> {
        let scene = lock(&engine.scene);
        let (_, beat) = scene.document.sounds.iter().next().expect("the beat");
        beat.sound.layers.clone()
    }

    /// A layer set while it plays is reported, kept in the scene file, and
    /// undone and redone; an unknown key is an error; a level is clamped
    /// and rounded to a tenth of a dB.
    #[test]
    fn a_layer_change_is_kept_undone_and_redone() {
        std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
            .expect("repository root");
        let engine =
            Engine::new("scenes/binaural-beat-test.yaml".into()).expect("scene should play");
        engine.set_volume(0.0).expect("volume");
        let beat = engine.scene().sources[0].clone();
        let shown = |engine: &Engine| {
            engine.scene().sources[0]
                .layers
                .iter()
                .map(|layer| (layer.name.clone(), layer.level_db, layer.solo, layer.mute))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            shown(&engine),
            [
                ("left ear 108 Hz".to_string(), 0.0, false, false),
                ("right ear 118 Hz".to_string(), 0.0, false, false),
            ]
        );
        assert!(engine
            .set_source_layer(beat.slot, "middle".into(), 0.0, false, false)
            .is_err());

        engine.remember("Mute right".into());
        engine
            .set_source_layer(beat.slot, "right".into(), 0.0, false, true)
            .expect("mute");
        engine.remember("Left".into());
        engine
            .set_source_layer(beat.slot, "left".into(), -6.04, false, false)
            .expect("level");
        let after = shown(&engine);
        assert_eq!(after[0].1, -6.0, "a tenth of a dB");
        assert!(after[1].3, "muted");
        let kept = kept_layers(&engine);
        assert_eq!(kept.len(), 2, "both kept: {kept:?}");

        assert!(engine.undo().expect("undo"));
        assert_eq!(shown(&engine)[0].1, 0.0);
        assert!(shown(&engine)[1].3);
        assert!(engine.undo().expect("undo"));
        assert!(!shown(&engine)[1].3, "as made again");
        assert!(engine.redo().expect("redo"));
        assert!(engine.redo().expect("redo"));
        assert_eq!(shown(&engine), after);

        // Brought back to as made, it leaves the file.
        engine
            .set_source_layer(beat.slot, "left".into(), 0.0, false, false)
            .expect("as made");
        let kept = kept_layers(&engine);
        assert_eq!(kept.keys().collect::<Vec<_>>(), ["right"]);
    }
}
