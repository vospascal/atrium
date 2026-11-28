//! What changed between two versions of a scene's sounds.
//!
//! Undo restores an earlier version of a scene, and the engine has to turn
//! the version playing into that one without stopping. This says, sound by
//! sound, the smallest thing that does it: a sound to add or take out, a
//! move, a new level, layer mix, layer place, beam, size or arc, a new name or
//! layer colour, or, when nothing smaller fits, building the sound again. Working it out needs no engine, so it is tested
//! on its own.

use std::collections::BTreeMap;

use crate::{Entities, Entity, EntityId, Layer, Place};

/// An ambient sound's arc when the scene leaves it out: all round.
const ALL_ROUND_DEGREES: f32 = 360.0;

/// One thing to do to the playing scene.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// A sound to take out.
    Removed { id: EntityId },
    /// A sound to add.
    Added { id: EntityId, entity: Entity },
    /// Only its place differs.
    Moved { id: EntityId, place: Place },
    /// Its level differs, and the scene sets one.
    Level { id: EntityId, level: f32 },
    /// How its layers are mixed (level, solo, mute) differs: every layer is
    /// mixed as `layers` has it, and one left out as made. Their places and
    /// colours are [`Change::LayerPlaces`] and [`Change::LayerColors`].
    Layers {
        id: EntityId,
        layers: BTreeMap<String, Layer>,
    },
    /// Where its layers are heard differs: each layer in `places` is placed
    /// apart, at that offset from the sound, and every other layer sounds
    /// where the sound is. Played as moves, without building the sound again.
    LayerPlaces {
        id: EntityId,
        places: BTreeMap<String, Place>,
    },
    /// The colours its layers are drawn in differ: each layer in `colors` in
    /// that `#rrggbb`, every other in its default shade. Nothing heard.
    LayerColors {
        id: EntityId,
        colors: BTreeMap<String, String>,
    },
    /// Its beam differs, and the scene sets both its width and what is heard
    /// behind it.
    Beam {
        id: EntityId,
        width: f32,
        behind: f32,
    },
    /// Which way it faces differs, and the scene sets it (compass degrees).
    Facing { id: EntityId, facing: f32 },
    /// How wide it sounds differs, and the scene sets it (0 a point, 1 all
    /// around).
    Size { id: EntityId, size: f32 },
    /// The arc an ambient sound arrives from differs (degrees); left out it
    /// is all round, 360, so it never needs a new build.
    Arc { id: EntityId, degrees: f32 },
    /// What a list shows for it: its name, colour or group. Nothing heard.
    Identity {
        id: EntityId,
        name: Option<String>,
        color: Option<String>,
        group: Option<String>,
    },
    /// Anything else, or a part going back to its preset's own value: the
    /// sound is built again as `entity`.
    Rebuilt { id: EntityId, entity: Entity },
}

/// The changes that turn the sounds of `from` into those of `to`: first the
/// sounds taken out, so their voices are free, then the ones added, in `to`'s
/// order, then the ones that differ.
pub fn changes(from: &Entities, to: &Entities) -> Vec<Change> {
    let mut found = Vec::new();
    for (id, _) in from.iter() {
        if to.get(id).is_none() {
            found.push(Change::Removed { id: id.clone() });
        }
    }
    for (id, entity) in to.iter() {
        if from.get(id).is_none() {
            found.push(Change::Added {
                id: id.clone(),
                entity: entity.clone(),
            });
        }
    }
    for (id, wanted) in to.iter() {
        if let Some(now) = from.get(id) {
            found.extend(changes_of_one(id, now, wanted));
        }
    }
    found
}

/// The smallest changes from `now` to `wanted` for one sound.
fn changes_of_one(id: &EntityId, now: &Entity, wanted: &Entity) -> Vec<Change> {
    if now == wanted {
        return Vec::new();
    }
    let rebuilt = || {
        vec![Change::Rebuilt {
            id: id.clone(),
            entity: wanted.clone(),
        }]
    };
    // Parts only a new build can change.
    let same_sound =
        now.sound.preset == wanted.sound.preset && now.sound.audio == wanted.sound.audio;
    let same_build = same_sound
        && now.shape.ambient == wanted.shape.ambient
        && now.when == wanted.when
        && now.follows == wanted.follows
        && now.moves == wanted.moves;
    if !same_build {
        return rebuilt();
    }
    let mut found = Vec::new();
    if now.sound.level != wanted.sound.level {
        let Some(level) = wanted.sound.level else {
            return rebuilt();
        };
        found.push(Change::Level {
            id: id.clone(),
            level,
        });
    }
    if mixes(&now.sound.layers) != mixes(&wanted.sound.layers) {
        found.push(Change::Layers {
            id: id.clone(),
            layers: wanted.sound.layers.clone(),
        });
    }
    let wanted_places = places(&wanted.sound.layers);
    if places(&now.sound.layers) != wanted_places {
        found.push(Change::LayerPlaces {
            id: id.clone(),
            places: wanted_places,
        });
    }
    let wanted_colors = colors(&wanted.sound.layers);
    if colors(&now.sound.layers) != wanted_colors {
        found.push(Change::LayerColors {
            id: id.clone(),
            colors: wanted_colors,
        });
    }
    if (now.shape.width, now.shape.behind) != (wanted.shape.width, wanted.shape.behind) {
        let (Some(width), Some(behind)) = (wanted.shape.width, wanted.shape.behind) else {
            return rebuilt();
        };
        found.push(Change::Beam {
            id: id.clone(),
            width,
            behind,
        });
    }
    if now.shape.facing != wanted.shape.facing {
        let Some(facing) = wanted.shape.facing else {
            return rebuilt();
        };
        found.push(Change::Facing {
            id: id.clone(),
            facing,
        });
    }
    if now.shape.size != wanted.shape.size {
        let Some(size) = wanted.shape.size else {
            return rebuilt();
        };
        found.push(Change::Size {
            id: id.clone(),
            size,
        });
    }
    if now.shape.arc != wanted.shape.arc {
        found.push(Change::Arc {
            id: id.clone(),
            degrees: wanted.shape.arc.unwrap_or(ALL_ROUND_DEGREES),
        });
    }
    if now.place != wanted.place {
        found.push(Change::Moved {
            id: id.clone(),
            place: wanted.place,
        });
    }
    if (&now.name, &now.color, &now.group) != (&wanted.name, &wanted.color, &wanted.group) {
        found.push(Change::Identity {
            id: id.clone(),
            name: wanted.name.clone(),
            color: wanted.color.clone(),
            group: wanted.group.clone(),
        });
    }
    found
}

/// How each layer mixed otherwise than as made is mixed: level, solo, mute.
fn mixes(layers: &BTreeMap<String, Layer>) -> Vec<(&str, f32, bool, bool)> {
    layers
        .iter()
        .filter(|(_, layer)| !layer.is_mixed_as_made())
        .map(|(key, layer)| (key.as_str(), layer.level, layer.solo, layer.mute))
        .collect()
}

/// Each layer placed apart from its sound, and where.
fn places(layers: &BTreeMap<String, Layer>) -> BTreeMap<String, Place> {
    layers
        .iter()
        .filter_map(|(key, layer)| Some((key.clone(), layer.place?)))
        .collect()
}

/// Each layer given a colour of its own, and which.
fn colors(layers: &BTreeMap<String, Layer>) -> BTreeMap<String, String> {
    layers
        .iter()
        .filter_map(|(key, layer)| Some((key.clone(), layer.color.clone()?)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Moves, Shape, Sound, When};

    fn sound(preset: &str, x: f32) -> Entity {
        Entity {
            name: None,
            color: None,
            group: None,
            sound: Sound {
                preset: Some(preset.into()),
                audio: None,
                level: None,
                layers: BTreeMap::new(),
            },
            shape: Shape::default(),
            place: Place { x, y: 0.0, z: 0.0 },
            when: When::default(),
            follows: None,
            moves: Moves::Still,
        }
    }

    fn id(name: &str) -> EntityId {
        EntityId::new(name).expect("usable")
    }

    fn scene(sounds: Vec<(&str, Entity)>) -> Entities {
        Entities::new(
            sounds
                .into_iter()
                .map(|(name, entity)| (id(name), entity))
                .collect(),
        )
        .expect("a scene")
    }

    #[test]
    fn the_same_scene_needs_nothing() {
        let meadow = scene(vec![(
            "robin",
            sound("sources/creatures/birds/robin.yaml", 1.0),
        )]);
        assert!(changes(&meadow, &meadow).is_empty());
    }

    /// Taken out first, so a voice is free; then added in the wanted order.
    #[test]
    fn sounds_come_and_go_with_removals_first() {
        let before = scene(vec![
            ("robin", sound("sources/creatures/birds/robin.yaml", 1.0)),
            ("frog", sound("sources/creatures/frog.yaml", 2.0)),
        ]);
        let after = scene(vec![
            ("robin", sound("sources/creatures/birds/robin.yaml", 1.0)),
            ("bell", sound("sources/bell.yaml", 3.0)),
        ]);
        assert_eq!(
            changes(&before, &after),
            vec![
                Change::Removed { id: id("frog") },
                Change::Added {
                    id: id("bell"),
                    entity: sound("sources/bell.yaml", 3.0)
                },
            ]
        );
    }

    /// A drag, a level, a layer's mix, a beam, a turn, a size, an arc and a new name are
    /// each done as they are, without building the sound again.
    #[test]
    fn small_changes_stay_small() {
        let before = scene(vec![(
            "robin",
            sound("sources/creatures/birds/robin.yaml", 1.0),
        )]);
        let mut changed = sound("sources/creatures/birds/robin.yaml", 4.0);
        changed.sound.level = Some(60.0);
        changed.shape.width = Some(120.0);
        changed.shape.behind = Some(-12.0);
        changed.shape.facing = Some(90.0);
        changed.shape.size = Some(0.4);
        changed.shape.arc = Some(90.0);
        changed.name = Some("Robin in the hedge".into());
        let muted_right = BTreeMap::from([(
            "right".to_string(),
            Layer {
                mute: true,
                ..Layer::default()
            },
        )]);
        changed.sound.layers = muted_right.clone();
        let after = scene(vec![("robin", changed)]);
        assert_eq!(
            changes(&before, &after),
            vec![
                Change::Level {
                    id: id("robin"),
                    level: 60.0
                },
                Change::Layers {
                    id: id("robin"),
                    layers: muted_right
                },
                Change::Beam {
                    id: id("robin"),
                    width: 120.0,
                    behind: -12.0
                },
                Change::Facing {
                    id: id("robin"),
                    facing: 90.0
                },
                Change::Size {
                    id: id("robin"),
                    size: 0.4
                },
                Change::Arc {
                    id: id("robin"),
                    degrees: 90.0
                },
                Change::Moved {
                    id: id("robin"),
                    place: Place {
                        x: 4.0,
                        y: 0.0,
                        z: 0.0
                    }
                },
                Change::Identity {
                    id: id("robin"),
                    name: Some("Robin in the hedge".into()),
                    color: None,
                    group: None
                },
            ]
        );
    }

    /// A layer placed apart, moved, given a colour or taken back to its
    /// sound is each a change of its own, played without building the sound
    /// again: the mix is not re-sent for a place, nor a place for a colour.
    /// `pings` placed at (−2, −0.5, 0) and coloured `#4fc3f7`, then moved to
    /// (−1, 0, 0) with its colour cleared, then taken back with its mix
    /// changed to −6 dB.
    #[test]
    fn a_layers_place_and_colour_change_live() {
        let recipe = "sources/recipes/calm-2.yaml";
        let before = scene(vec![("pad", sound(recipe, 0.0))]);
        let mut placed = sound(recipe, 0.0);
        let at = |x, y| Place { x, y, z: 0.0 };
        placed.sound.layers.insert(
            "pings".into(),
            Layer {
                place: Some(at(-2.0, -0.5)),
                color: Some("#4fc3f7".into()),
                ..Layer::default()
            },
        );
        let placed_scene = scene(vec![("pad", placed.clone())]);
        assert_eq!(
            changes(&before, &placed_scene),
            vec![
                Change::LayerPlaces {
                    id: id("pad"),
                    places: BTreeMap::from([("pings".to_string(), at(-2.0, -0.5))])
                },
                Change::LayerColors {
                    id: id("pad"),
                    colors: BTreeMap::from([("pings".to_string(), "#4fc3f7".to_string())])
                },
            ]
        );

        let mut moved = placed.clone();
        let pings = moved.sound.layers.get_mut("pings").expect("pings");
        pings.place = Some(at(-1.0, 0.0));
        pings.color = None;
        assert_eq!(
            changes(&placed_scene, &scene(vec![("pad", moved)])),
            vec![
                Change::LayerPlaces {
                    id: id("pad"),
                    places: BTreeMap::from([("pings".to_string(), at(-1.0, 0.0))])
                },
                Change::LayerColors {
                    id: id("pad"),
                    colors: BTreeMap::new()
                },
            ]
        );

        let mut back = sound(recipe, 0.0);
        let quieter = Layer {
            level: -6.0,
            color: Some("#4fc3f7".into()),
            ..Layer::default()
        };
        back.sound.layers.insert("pings".into(), quieter.clone());
        assert_eq!(
            changes(&placed_scene, &scene(vec![("pad", back)])),
            vec![
                Change::Layers {
                    id: id("pad"),
                    layers: BTreeMap::from([("pings".to_string(), quieter)])
                },
                Change::LayerPlaces {
                    id: id("pad"),
                    places: BTreeMap::new()
                },
            ]
        );
    }

    /// An arc left out is all round, so taking it out sets 360 and builds
    /// nothing: an ambient sound has no preset arc to go back to.
    #[test]
    fn an_arc_taken_out_goes_back_to_all_round() {
        let mut narrowed = sound("sources/weather/wind/field-wind.yaml", 1.0);
        narrowed.shape.ambient = Some(true);
        narrowed.shape.arc = Some(60.0);
        let mut all_round = narrowed.clone();
        all_round.shape.arc = None;
        assert_eq!(
            changes(
                &scene(vec![("wind", narrowed)]),
                &scene(vec![("wind", all_round)])
            ),
            vec![Change::Arc {
                id: id("wind"),
                degrees: 360.0
            }]
        );
    }

    /// What only a build can change, or a part going back to its preset's
    /// own value, builds the sound again as wanted.
    #[test]
    fn the_rest_builds_the_sound_again() {
        let mut leveled = sound("sources/creatures/birds/robin.yaml", 1.0);
        leveled.sound.level = Some(60.0);
        let plain = sound("sources/creatures/birds/robin.yaml", 1.0);
        let mut resting = sound("sources/creatures/birds/robin.yaml", 1.0);
        resting.when.gap = Some([2.0, 4.0]);
        for (before, after) in [
            (leveled.clone(), plain.clone()),
            (plain.clone(), resting.clone()),
            (plain.clone(), sound("sources/creatures/frog.yaml", 1.0)),
        ] {
            let found = changes(
                &scene(vec![("robin", before)]),
                &scene(vec![("robin", after.clone())]),
            );
            assert_eq!(
                found,
                vec![Change::Rebuilt {
                    id: id("robin"),
                    entity: after
                }]
            );
        }
    }
}
