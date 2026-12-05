//! A sound's layers: how each is mixed, where it is heard and how it is
//! drawn, set while it plays.

use atrium_core::layers::LAYER_LEVEL_RANGE_DB;
use atrium_world::{Layer, Place};

use super::validate::{color, number, point};
use crate::api::{EngineError, Position};
use crate::engine::layers::color_layers;
use crate::engine::{lock, rounded, sound_in, Engine, Live};

impl Engine {
    /// Mix the layer `layer` of `sound` (from its `SourceDescription::layers`):
    /// `level_db` against the layer as the generator makes it, from −60 to
    /// +12 dB (a value beyond is brought to the nearest), to a tenth of a dB;
    /// `solo` to hear it alone with any other soloed layer of the sound;
    /// `mute` to leave it out unless soloed. It glides there in about 10 ms,
    /// so it never clicks. `scene()` reports it, the scene file keeps it, and
    /// undo takes it back. Where it is placed and its colour stay as they
    /// are. A layer the sound does not have is refused.
    pub(super) fn layer_mix(
        &self,
        sound: &str,
        layer: &str,
        level_db: f32,
        solo: bool,
        mute: bool,
    ) -> Result<(), EngineError> {
        let level = rounded(
            level_db.clamp(LAYER_LEVEL_RANGE_DB.0, LAYER_LEVEL_RANGE_DB.1),
            10.0,
        );
        let mut scene = lock(&self.scene);
        let slot = scene.slot_of(sound)?;
        let index = layer_index(&mut scene, slot, layer)?;
        let mixed = edit_layer(&mut scene, slot, layer.to_owned(), |layer| {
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
        self.play_layer(&mut scene, slot, index, &mixed)
    }

    /// Place the layer `layer` of `sound` apart from it, `place` metres from
    /// the sound's position (x east, y north, z up), or move it there if it
    /// is placed already; or, with `None`, take it back to the sound. Placed,
    /// it is heard from there as a voice of its own and moves with its sound;
    /// `SoundLayer::offset` reports where, to the centimetre, the scene file
    /// keeps it as the layer's `place`, and undo takes it back.
    ///
    /// A layer placed holds one of the scene's 16 layer voices, shared by
    /// all its sounds: moving it keeps its voice, so it glides without a
    /// click; placing one takes the lowest free voice. With all 16 held it
    /// is refused with `EngineError::NoFreeLayerVoice` and nothing changes.
    /// A sound whose layers cannot be told apart
    /// (`SourceDescription::layers_separable` false) refuses a place, and a
    /// layer it does not have is refused. `None` for a layer not placed
    /// changes nothing.
    pub(super) fn layer_place(
        &self,
        sound: &str,
        layer: &str,
        place: Option<Position>,
    ) -> Result<(), EngineError> {
        let offset = place.map(|offset| Position {
            x: rounded(offset.x, 100.0),
            y: rounded(offset.y, 100.0),
            z: rounded(offset.z, 100.0),
        });
        let mut scene = lock(&self.scene);
        let slot = scene.slot_of(sound)?;
        let index = layer_index(&mut scene, slot, layer)?;
        scene.layer_voices.forget_given_back();
        // Heard first: with no voice free, the scene file is left as it was.
        self.play_layer_place(&mut scene, slot, index, offset)?;
        edit_layer(&mut scene, slot, layer.to_owned(), |layer| {
            layer.place = offset.map(|offset| Place {
                x: offset.x,
                y: offset.y,
                z: offset.z,
            });
        });
        Ok(())
    }

    /// Draw the layer `layer` of `sound` in `color` (`#rrggbb`), or with
    /// `None` in the sound's colour turned to its own hue again.
    /// `SoundLayer::color` reports it, the scene file keeps it, and undo
    /// takes it back. Nothing heard changes. A colour that is not `#rrggbb`,
    /// or a layer the sound does not have, is refused.
    pub(super) fn layer_color(
        &self,
        sound: &str,
        layer: &str,
        color_code: Option<&str>,
    ) -> Result<(), EngineError> {
        let mut scene = lock(&self.scene);
        let slot = scene.slot_of(sound)?;
        layer_index(&mut scene, slot, layer)?;
        edit_layer(&mut scene, slot, layer.to_owned(), |layer| {
            layer.color = color_code.map(str::to_owned)
        });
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
    /// Whether `layer.mix` can run: the level is a number, and the sound has
    /// the layer.
    pub(super) fn check_layer_mix(
        &self,
        sound: &str,
        layer: &str,
        level_db: f32,
    ) -> Result<(), EngineError> {
        number("level_db", level_db)?;
        self.check_layer(sound, layer)
    }

    /// Whether `layer.place` can run: the offset is in the world, the sound
    /// has the layer, and to place it apart the sound's layers can be told
    /// apart and one of the scene's layer voices is free (or this layer
    /// holds one already, and moves).
    pub(super) fn check_layer_place(
        &self,
        sound: &str,
        layer: &str,
        place: Option<Position>,
    ) -> Result<(), EngineError> {
        if let Some(offset) = place {
            point("place", offset)?;
        }
        let mut scene = lock(&self.scene);
        let slot = scene.slot_of(sound)?;
        let index = layer_index(&mut scene, slot, layer)?;
        if place.is_none() {
            return Ok(());
        }
        if let Some(source) = sound_in(&mut scene.description, slot) {
            if !source.layers_separable {
                return Err(EngineError::Refused(format!(
                    "the layers of {} cannot be placed apart yet",
                    source.name
                )));
            }
        }
        scene
            .layer_voices
            .choose(slot, index)
            .map(drop)
            .ok_or(EngineError::NoFreeLayerVoice)
    }

    /// Whether `layer.color` can run: the colour is `#rrggbb`, and the sound
    /// has the layer.
    pub(super) fn check_layer_color(
        &self,
        sound: &str,
        layer: &str,
        color_code: Option<&str>,
    ) -> Result<(), EngineError> {
        if let Some(code) = color_code {
            color("color", code)?;
        }
        self.check_layer(sound, layer)
    }

    /// Whether a command that names `layer` of `sound` can run: the scene has
    /// the sound and it has the layer.
    fn check_layer(&self, sound: &str, layer: &str) -> Result<(), EngineError> {
        let mut scene = lock(&self.scene);
        let slot = scene.slot_of(sound)?;
        layer_index(&mut scene, slot, layer).map(drop)
    }
}

/// Where the layer `key` is among the layers of the sound in `slot`; a
/// refusal naming the sound's layers for a key it has none for.
fn layer_index(scene: &mut Live, slot: u16, key: &str) -> Result<usize, EngineError> {
    let Some(source) = sound_in(&mut scene.description, slot) else {
        return Err(EngineError::Refused(format!(
            "no sound plays from voice {slot}"
        )));
    };
    source
        .layers
        .iter()
        .position(|known| known.key == key)
        .ok_or_else(|| {
            let keys: Vec<&str> = source
                .layers
                .iter()
                .map(|known| known.key.as_str())
                .collect();
            EngineError::Refused(if keys.is_empty() {
                format!("{} has no layers", source.name)
            } else {
                format!(
                    "{} has no layer `{key}`; its layers are {}",
                    source.name,
                    keys.join(", ")
                )
            })
        })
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

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::api::SoundLayer;
    use crate::engine::test_support::{
        play_for, quiet, redo, refused_alike, run, stepped, undo, BLOCK_SECONDS,
    };
    use crate::Command;

    fn at(x: f32, y: f32, z: f32) -> Position {
        Position { x, y, z }
    }

    fn place(sound: &str, layer: &str, place: Option<Position>) -> Command {
        Command::LayerPlace {
            sound: sound.into(),
            layer: layer.into(),
            place,
        }
    }

    /// The layers of the sound `sound` as `scene()` reports them.
    fn layers_of(engine: &Engine, sound: &str) -> Vec<SoundLayer> {
        engine
            .scene()
            .sources
            .into_iter()
            .find(|source| source.id == sound)
            .expect("the sound")
            .layers
    }

    /// Each layer's offset, as `scene()` reports it.
    fn offsets(engine: &Engine, sound: &str) -> Vec<Option<Position>> {
        layers_of(engine, sound)
            .into_iter()
            .map(|layer| layer.offset)
            .collect()
    }

    /// The layer voice each layer of `sound` holds.
    fn voices(engine: &Engine, sound: &str) -> Vec<Option<u8>> {
        let scene = lock(&engine.scene);
        let slot = scene
            .description
            .sources
            .iter()
            .find(|source| source.id == sound);
        (0..4)
            .map(|layer| slot.and_then(|source| scene.layer_voices.held(source.slot, layer)))
            .collect()
    }

    /// The layer `key` of `sound` as the scene file keeps it.
    fn kept_layer(engine: &Engine, sound: &str, key: &str) -> Option<Layer> {
        let mut scene = lock(&engine.scene);
        let slot = scene.slot_of(sound).ok()?;
        scene.entity_in(slot)?.sound.layers.get(key).cloned()
    }

    /// Calm 2's pings (layer 2) placed at (−2.004, −0.5, 0) are reported and
    /// kept at (−2.0, −0.5, 0), to the centimetre, from layer voice 0, the
    /// lowest; moved to (−1, 0, 0.5) they keep voice 0; the swoosh placed
    /// next takes voice 1; the pings taken back give theirs up and leave the
    /// file. Each step undoes to the one before and redoes, the pings taking
    /// voice 0 again; a key the recipe has no layer for is refused; an
    /// offset that is not a number is refused and changes nothing.
    #[test]
    fn a_layer_is_placed_moved_and_taken_back_undone_and_redone() {
        let engine = stepped("scenes/recipe-calm-2.yaml");
        quiet(&engine);
        let pad = engine.scene().sources[0].clone();
        assert!(pad.layers_separable);
        let keys: Vec<String> = pad.layers.iter().map(|layer| layer.key.clone()).collect();
        assert_eq!(keys, ["chords", "colour", "pings", "swoosh"]);
        assert_eq!(offsets(&engine, &pad.id), [None, None, None, None]);
        let sound = pad.id.as_str();

        let mut seen = vec![engine.scene()];
        let outcome = run(&engine, place(sound, "pings", Some(at(-2.004, -0.5, 0.0))));
        assert_eq!(
            outcome.step.as_deref(),
            Some("Layer place · Calm 2 · pings")
        );
        assert_eq!(
            offsets(&engine, sound),
            [None, None, Some(at(-2.0, -0.5, 0.0)), None]
        );
        assert_eq!(voices(&engine, sound), [None, None, Some(0), None]);
        assert_eq!(
            kept_layer(&engine, sound, "pings").and_then(|layer| layer.place),
            Some(Place {
                x: -2.0,
                y: -0.5,
                z: 0.0
            })
        );
        seen.push(engine.scene());

        run(&engine, place(sound, "pings", Some(at(-1.0, 0.0, 0.5))));
        assert_eq!(offsets(&engine, sound)[2], Some(at(-1.0, 0.0, 0.5)));
        assert_eq!(voices(&engine, sound)[2], Some(0), "it keeps its voice");
        seen.push(engine.scene());

        run(&engine, place(sound, "swoosh", Some(at(1.2, -2.6, 0.6))));
        assert_eq!(voices(&engine, sound), [None, None, Some(0), Some(1)]);
        seen.push(engine.scene());

        run(&engine, place(sound, "pings", None));
        assert_eq!(
            offsets(&engine, sound),
            [None, None, None, Some(at(1.2, -2.6, 0.6))]
        );
        assert_eq!(voices(&engine, sound), [None, None, None, Some(1)]);
        assert_eq!(kept_layer(&engine, sound, "pings"), None, "as made again");
        seen.push(engine.scene());

        assert!(matches!(
            engine.execute(place(sound, "bells", Some(at(1.0, 0.0, 0.0)))),
            Err(EngineError::Refused(reason)) if reason.contains("its layers are chords")
        ));
        assert!(matches!(
            engine.execute(place(sound, "chords", Some(at(f32::NAN, 0.0, 0.0)))),
            Err(EngineError::Refused(_))
        ));
        assert_eq!(engine.scene(), seen[4], "nothing changed");

        for expected in seen.iter().rev().skip(1) {
            assert!(undo(&engine));
            assert_eq!(&engine.scene(), expected);
        }
        assert_eq!(voices(&engine, sound), [None; 4], "every voice given back");
        for expected in seen.iter().skip(1) {
            assert!(redo(&engine));
            assert_eq!(&engine.scene(), expected);
        }
        assert_eq!(voices(&engine, sound), [None, None, None, Some(1)]);
        undo(&engine);
        assert_eq!(
            voices(&engine, sound),
            [None, None, Some(0), Some(1)],
            "the pings take voice 0 again"
        );
    }

    /// Calm 2's four layers placed take voices 0 to 3, and three copies of
    /// it take 4 to 15, each placed as the original. A fourth copy, and a
    /// layer of a fifth recipe, find all sixteen held and are refused with
    /// nothing changed. Rain v2's layers cannot be told apart, and a place
    /// for one is refused. The second copy removed gives its four back (8 to
    /// 11), so the fifth recipe's chords take 8, the lowest. Built again as
    /// a point (a recipe is ambient as made), the pad keeps its places in
    /// voices 0 to 3. With the chords taken back, undoing the removal brings
    /// the copy back with its places in the four voices free, 8 to 11, and
    /// the pad, built again ambient, keeps 0 to 3.
    #[test]
    fn layer_voices_are_shared_copied_freed_and_kept() {
        let engine = stepped("scenes/recipe-calm-2.yaml");
        quiet(&engine);
        let pad = engine.scene().sources[0].id.clone();
        let pad = pad.as_str();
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
            run(&engine, place(pad, key, Some(offset)));
        }
        assert_eq!(voices(&engine, pad), [Some(0), Some(1), Some(2), Some(3)]);

        // Time moves between edits, as between a person's: the audio thread
        // takes what was sent before the next is.
        let duplicate = |sound: &str| Command::SoundDuplicate {
            sound: sound.into(),
            position: None,
        };
        let copies: Vec<String> = (0..3)
            .map(|_| {
                let copy = run(&engine, duplicate(pad)).created.expect("a copy");
                play_for(&engine, BLOCK_SECONDS);
                copy
            })
            .collect();
        for (number, copy) in copies.iter().enumerate() {
            let first = 4 + 4 * number as u8;
            assert_eq!(
                voices(&engine, copy),
                [
                    Some(first),
                    Some(first + 1),
                    Some(first + 2),
                    Some(first + 3)
                ]
            );
            assert_eq!(
                offsets(&engine, copy),
                offsets_placed.map(Some),
                "placed as the original"
            );
        }

        let full = engine.scene();
        let full_file = lock(&engine.scene).document.sounds.clone();
        let none_free = "the scene's 16 placed layers are all in use";
        assert_eq!(refused_alike(&engine, duplicate(pad)), none_free);
        assert_eq!(engine.scene(), full, "no copy added");
        assert_eq!(lock(&engine.scene).document.sounds, full_file);

        let fifth = run(
            &engine,
            Command::SoundAdd {
                preset: "sources/recipes/calm-2.yaml".into(),
                position: None,
            },
        )
        .created
        .expect("a recipe placing nothing");
        play_for(&engine, BLOCK_SECONDS);
        let with_fifth = engine.scene();
        let file_with_fifth = lock(&engine.scene).document.sounds.clone();
        assert_eq!(
            refused_alike(&engine, place(&fifth, "chords", Some(at(0.0, 0.0, 1.0)))),
            none_free
        );
        // A layer that holds a voice moves, and one taken back is not placed:
        // neither needs a free voice.
        assert!(
            engine
                .check(&place(pad, "pings", Some(at(0.0, 0.0, 1.0))))
                .enabled
        );
        assert!(engine.check(&place(&fifth, "chords", None)).enabled);
        assert_eq!(engine.scene(), with_fifth, "nothing changed");
        assert_eq!(lock(&engine.scene).document.sounds, file_with_fifth);

        let rain = run(
            &engine,
            Command::SoundAdd {
                preset: "sources/weather/synth-rain-v2.yaml".into(),
                position: None,
            },
        )
        .created
        .expect("a rain");
        play_for(&engine, BLOCK_SECONDS);
        assert!(
            !engine
                .scene()
                .sources
                .iter()
                .find(|source| source.id == rain)
                .expect("the rain")
                .layers_separable
        );
        assert!(
            refused_alike(&engine, place(&rain, "drops", Some(at(1.0, 0.0, 0.0))))
                .contains("cannot be placed apart")
        );

        let removed = copies[1].clone();
        run(
            &engine,
            Command::SoundRemove {
                sound: removed.clone(),
            },
        );
        play_for(&engine, BLOCK_SECONDS);
        assert_eq!(voices(&engine, &removed), [None; 4]);
        run(&engine, place(&fifth, "chords", Some(at(0.0, 0.0, 1.0))));
        assert_eq!(voices(&engine, &fifth)[0], Some(8), "the lowest given back");

        assert_eq!(
            engine.scene().sources[0].emitter_kind,
            crate::api::EmitterKind::Field
        );
        run(
            &engine,
            Command::SoundAmbient {
                sound: pad.into(),
                ambient: false,
            },
        );
        assert_eq!(
            engine.scene().sources[0].emitter_kind,
            crate::api::EmitterKind::Object
        );
        assert_eq!(voices(&engine, pad), [Some(0), Some(1), Some(2), Some(3)]);
        assert_eq!(offsets(&engine, pad), offsets_placed.map(Some));

        run(&engine, place(&fifth, "chords", None));
        play_for(&engine, BLOCK_SECONDS);
        // The ambient flag, the chords taken back and the placing of the
        // fifth are steps after the removal: undo each, then the removal.
        for _ in 0..4 {
            assert!(undo(&engine));
            play_for(&engine, BLOCK_SECONDS);
        }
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
        let mut held: Vec<u8> = voices(&engine, &back.id).into_iter().flatten().collect();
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
    /// `#ff6b35`: `#35c9ff`); a colour that is not `#rrggbb` is refused;
    /// undo and redo put each back. A new colour for the sound turns the
    /// layers without their own from it: `#336699` (H = 210°, S = 0.5,
    /// L = 0.4) gives the pings H = 30°, so C = 0.4, m = 0.2,
    /// X = 0.4 · (1 − |0.5 − 1|) = 0.2 and (C, X, 0) + m = (0.6, 0.4, 0.2):
    /// `#996633`.
    #[test]
    fn a_layers_colour_is_set_cleared_and_undone() {
        let engine = stepped("scenes/recipe-calm-2.yaml");
        quiet(&engine);
        let pad = engine.scene().sources[0].clone();
        let sound = pad.id.as_str();
        let colors = |engine: &Engine| -> Vec<String> {
            layers_of(engine, sound)
                .into_iter()
                .map(|layer| layer.color)
                .collect()
        };
        let color = |color: Option<&str>| Command::LayerColor {
            sound: sound.into(),
            layer: "pings".into(),
            color: color.map(str::to_owned),
        };
        assert_eq!(pad.color, "#ff6b35");
        assert_eq!(
            colors(&engine),
            ["#ff6b35", "#64ff35", "#35c9ff", "#d035ff"]
        );
        let pings_own = |engine: &Engine| layers_of(engine, sound)[2].own_color;
        assert!(layers_of(&engine, sound)
            .iter()
            .all(|layer| !layer.own_color));

        run(&engine, color(Some("#4fc3f7")));
        assert_eq!(colors(&engine)[2], "#4fc3f7");
        assert!(pings_own(&engine));
        assert_eq!(
            kept_layer(&engine, sound, "pings").and_then(|layer| layer.color),
            Some("#4fc3f7".into())
        );
        assert!(matches!(
            engine.execute(color(Some("blue"))),
            Err(EngineError::Refused(_))
        ));
        assert_eq!(colors(&engine)[2], "#4fc3f7");

        run(&engine, color(None));
        assert_eq!(colors(&engine)[2], "#35c9ff");
        assert!(!pings_own(&engine));
        assert_eq!(kept_layer(&engine, sound, "pings"), None);

        assert!(undo(&engine));
        assert_eq!(colors(&engine)[2], "#4fc3f7");
        assert!(pings_own(&engine));
        assert!(undo(&engine));
        assert_eq!(colors(&engine)[2], "#35c9ff");
        assert!(!pings_own(&engine));
        assert!(redo(&engine));
        assert_eq!(colors(&engine)[2], "#4fc3f7");

        run(
            &engine,
            Command::SoundIdentity {
                sound: sound.into(),
                name: "Calm 2".into(),
                color: Some("#336699".into()),
                group: None,
            },
        );
        assert_eq!(colors(&engine)[0], "#336699");
        assert_eq!(colors(&engine)[2], "#4fc3f7", "its own colour stays");
        run(&engine, color(None));
        assert_eq!(colors(&engine)[2], "#996633");
    }

    /// The layers the scene file keeps for its first sound.
    fn kept_layers(engine: &Engine) -> BTreeMap<String, Layer> {
        let scene = lock(&engine.scene);
        let (_, beat) = scene.document.sounds.iter().next().expect("the beat");
        beat.sound.layers.clone()
    }

    /// A layer set while it plays is reported, kept in the scene file, and
    /// undone and redone; an unknown key is refused; a level is clamped
    /// and rounded to a tenth of a dB.
    #[test]
    fn a_layer_change_is_kept_undone_and_redone() {
        let engine = stepped("scenes/binaural-beat-test.yaml");
        quiet(&engine);
        let beat = engine.scene().sources[0].clone();
        let mix = |layer: &str, level_db: f32, solo: bool, mute: bool| Command::LayerMix {
            sound: beat.id.clone(),
            layer: layer.into(),
            level_db,
            solo,
            mute,
        };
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
        assert!(matches!(
            engine.execute(mix("middle", 0.0, false, false)),
            Err(EngineError::Refused(_))
        ));
        assert!(matches!(
            engine.execute(mix("left", f32::NAN, false, false)),
            Err(EngineError::Refused(_))
        ));

        run(&engine, mix("right", 0.0, false, true));
        run(&engine, mix("left", -6.04, false, false));
        let after = shown(&engine);
        assert_eq!(after[0].1, -6.0, "a tenth of a dB");
        assert!(after[1].3, "muted");
        let kept = kept_layers(&engine);
        assert_eq!(kept.len(), 2, "both kept: {kept:?}");

        assert!(undo(&engine));
        assert_eq!(shown(&engine)[0].1, 0.0);
        assert!(shown(&engine)[1].3);
        assert!(undo(&engine));
        assert!(!shown(&engine)[1].3, "as made again");
        assert!(redo(&engine));
        assert!(redo(&engine));
        assert_eq!(shown(&engine), after);

        // Brought back to as made, it leaves the file.
        run(&engine, mix("left", 0.0, false, false));
        let kept = kept_layers(&engine);
        assert_eq!(kept.keys().collect::<Vec<_>>(), ["right"]);
    }
}
