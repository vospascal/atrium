//! Building one sound of a scene: the single path a scene's own sounds and a
//! sound added while it plays both go through, so the two cannot differ.

use atrium_core::directivity::DirectivityPattern;
use atrium_core::layers::{LayerSetting, LAYER_LEVEL_RANGE_DB};
use atrium_core::source::{EmitterKind, SoundSource, Utterance};
use atrium_core::types::Vec3;
use atrium_world::{Entity, EntityId, Features, Moves, Place};

use super::built_source::{
    build_one_source, build_one_synth_source, source_color, BuiltSource, SourceMeta,
};
use super::description::{
    beam_half_angle, is_color_code, turned_layer_color, LayerDescription, SourceDescription,
    TakeDescription,
};
use super::layer_voices::{LayerVoices, NoFreeLayerVoice};
use super::parse::arr_to_vec3;
use super::perches::perching_of;
use super::scene::NormalizationConfig;
use super::source::{display_name, resolve, ResolvedSound, ResolvedSource};
use crate::audio::silence_node::SilenceNode;
use crate::audio::spectral_profile::BARK_BANDS;
use crate::plan::{Follow, Rests, Rhythm};

/// What it takes to build a sound for one scene: its loudness calibration,
/// its distance model, and where the scene sits in the world.
#[derive(Clone)]
pub struct SoundBuilder {
    normalization: NormalizationConfig,
    reference_distance: f32,
    max_distance: f32,
    spawn: Vec3,
    /// The scene's features, which a sound that perches hops between.
    features: Features,
    /// Where presets and recordings are found (`SceneConfig::assets`).
    assets: std::path::PathBuf,
}

/// A sound ready to be handed to the audio thread, and how a UI shows it.
pub struct BuiltSound {
    pub source: Box<dyn SoundSource>,
    /// Its takes and rests, for the session's plan; `None` for a sound that
    /// sounds all the time.
    pub rhythm: Option<Rhythm>,
    /// How it follows the place's conditions.
    pub follows: Vec<Follow>,
    /// 24 Bark-band spectral profile (dB relative to RMS).
    pub bands: [f32; BARK_BANDS],
    /// Base playback amplitude, before spatial attenuation.
    pub amplitude: f32,
    pub description: SourceDescription,
}

impl SoundBuilder {
    pub(super) fn new(
        normalization: NormalizationConfig,
        reference_distance: f32,
        max_distance: f32,
        spawn: Vec3,
        features: Features,
        assets: std::path::PathBuf,
    ) -> Self {
        Self {
            normalization,
            reference_distance,
            max_distance,
            spawn,
            features,
            assets,
        }
    }

    /// Build `entity` for the voice `slot`, heard outside the scene's own
    /// sounds: an audition or the lab. Its layers take none of the scene's
    /// layer voices, so one it places is refused; a scene's sound is built
    /// with [`Self::build_among`]. Decodes its recording or measures its
    /// generator, so it takes time and belongs off the audio thread.
    pub fn build(
        &self,
        id: &EntityId,
        entity: &Entity,
        slot: usize,
    ) -> Result<BuiltSound, Box<dyn std::error::Error>> {
        if let Some(key) = placed_layer(entity) {
            return Err(format!(
                "sound `{id}` layer `{key}`: a sound heard outside the scene places no layer"
            )
            .into());
        }
        self.build_with(id, entity, slot, &LayerVoices::default(), |_| Ok(()))
    }

    /// Build `entity` as one of the scene's sounds, for the voice `slot`,
    /// while the scene's sounds hold the layer voices `voices` has: each
    /// layer it places keeps the voice it holds (a sound built again in its
    /// slot), else takes the lowest free one. Every voice held fails with a
    /// [`NoFreeLayerVoice`]. What it holds then is in its description's
    /// layers, for [`LayerVoices::record`]. Takes time, like [`Self::build`].
    pub fn build_among(
        &self,
        id: &EntityId,
        entity: &Entity,
        slot: usize,
        voices: &LayerVoices,
    ) -> Result<BuiltSound, Box<dyn std::error::Error>> {
        self.build_with(id, entity, slot, voices, |_| Ok(()))
    }

    /// Build only take `take` of `entity`, to hear it on its own: it is
    /// uttered once, at once, and then the voice stays silent. It has no
    /// rhythm, so no plan picks it up. A sound
    /// without that take is refused.
    pub fn build_take(
        &self,
        id: &EntityId,
        entity: &Entity,
        take: usize,
        slot: usize,
    ) -> Result<BuiltSound, Box<dyn std::error::Error>> {
        self.build_with(id, entity, slot, &LayerVoices::default(), |resolved| {
            let ResolvedSound::Sample { takes, rests } = &mut resolved.sound else {
                return Err(format!("sound `{id}` has no takes").into());
            };
            if take >= takes.len() {
                return Err(format!("sound `{id}` has no take {take}").into());
            }
            *takes = vec![takes.swap_remove(take)];
            // Rests make it a voice that keeps appointments; it is given one.
            *rests = Some(Rests::plain(0.0, 0.0));
            Ok(())
        })
        .map(|mut built| {
            built.source.schedule(Utterance {
                take: 0,
                at_sample: 0,
                gain: 1.0,
                rate: 1.0,
                skip_seconds: 0.0,
            });
            built.rhythm = None;
            built
        })
    }

    fn build_with(
        &self,
        id: &EntityId,
        entity: &Entity,
        slot: usize,
        voices: &LayerVoices,
        adjust: impl FnOnce(&mut ResolvedSource) -> Result<(), Box<dyn std::error::Error>>,
    ) -> Result<BuiltSound, Box<dyn std::error::Error>> {
        let (built, meta) = self.build_parts(id, entity, slot, voices, adjust)?;
        let description = SourceDescription {
            id: meta.id,
            slot: slot as u16,
            width: meta.width,
            behind: meta.behind,
            takes: meta.takes,
            gap: meta.gap,
            bout: meta.bout,
            follows: meta.follows,
            name: meta.name,
            group: meta.group,
            color: meta.color,
            position: arr_to_vec3(meta.position) + self.spawn,
            spl: meta.spl,
            reference_distance: meta.ref_dist,
            emitter_kind: meta.emitter_kind,
            beam_half_angle: beam_half_angle(meta.emitter_kind, built.source.directivity()),
            size: meta.spread,
            arc: meta.arc,
            facing: built.source.orientation(),
            layers: meta.layers,
            layers_separable: meta.layers_separable,
        };
        Ok(BuiltSound {
            source: built.source,
            rhythm: built.rhythm,
            follows: built.follows,
            bands: built.bands,
            amplitude: built.amplitude,
            description,
        })
    }

    /// Where a point of the world is in the scene's own coordinates, the ones
    /// an entity's place is written in.
    pub fn place_at(&self, world: Vec3) -> Place {
        let local = world - self.spawn;
        Place {
            x: local.x,
            y: local.y,
            z: local.z,
        }
    }

    /// Where an entity's `place` is in the world: the inverse of `place_at`.
    pub fn world_at(&self, place: Place) -> Vec3 {
        self.spawn + Vec3::new(place.x, place.y, place.z)
    }

    /// The placeholder that fills a voice when its sound is taken out.
    pub fn silence() -> Box<dyn SoundSource> {
        Box::new(SilenceNode)
    }

    pub(super) fn build_parts(
        &self,
        id: &EntityId,
        entity: &Entity,
        slot: usize,
        voices: &LayerVoices,
        adjust: impl FnOnce(&mut ResolvedSource) -> Result<(), Box<dyn std::error::Error>>,
    ) -> Result<(BuiltSource, SourceMeta), Box<dyn std::error::Error>> {
        // Merge the preset (if any) with what the entity changes.
        let mut resolved = resolve(entity, &self.assets)?;
        adjust(&mut resolved)?;
        // A bird that hops between perches starts on the spot nearest its
        // place, and its plan holds the spots. Refused before the costly part
        // of the build: what it can perch on, and that it rests between takes.
        let perching = match &entity.moves {
            Moves::Perches { among, stay, speed } => {
                match &resolved.sound {
                    ResolvedSound::Sample { rests: None, .. } => {
                        return Err(format!(
                            "sound `{id}`: a recording that loops cannot perch; only a voice that rests between takes can"
                        )
                        .into())
                    }
                    ResolvedSound::Synth { .. } => {
                        return Err(format!("sound `{id}`: a generator cannot perch yet").into())
                    }
                    ResolvedSound::Sample { rests: Some(_), .. } => {}
                }
                Some(perching_of(
                    id,
                    among,
                    *stay,
                    *speed,
                    &self.features,
                    self.spawn,
                    entity.place,
                )?)
            }
            Moves::Still | Moves::Orbit { .. } => None,
        };
        let place: [f32; 3] = match &perching {
            Some(perching) => {
                let start = perching.spots[perching.start].position - self.spawn;
                [start.x, start.y, start.z]
            }
            None => entity.place.into(),
        };
        let position = arr_to_vec3(place) + self.spawn;
        // Its layers, and a layer the scene names that it does not have
        // refused rather than ignored.
        let layer_names = match &resolved.sound {
            ResolvedSound::Synth { spec } => spec.layers(),
            ResolvedSound::Sample { .. } => Vec::new(),
        };
        if let Some(unknown) = entity
            .sound
            .layers
            .keys()
            .find(|key| layer_names.iter().all(|(known, _)| known != *key))
        {
            let known: Vec<&str> = layer_names.iter().map(|(key, _)| key.as_str()).collect();
            return Err(if known.is_empty() {
                format!("sound `{id}` has no layer `{unknown}`: it is one stream")
            } else {
                format!(
                    "sound `{id}` has no layer `{unknown}`; its layers are {}",
                    known.join(", ")
                )
            }
            .into());
        }
        if let Some((key, color)) = entity.sound.layers.iter().find_map(|(key, layer)| {
            layer
                .color
                .as_deref()
                .filter(|color| !is_color_code(color))
                .map(|color| (key, color))
        }) {
            return Err(
                format!("sound `{id}` layer `{key}`: colour `{color}` is not #rrggbb").into(),
            );
        }
        // The layers it places apart, each in one of the scene's layer
        // voices, chosen before the costly part of the build.
        let wanted_places: Vec<(usize, Vec3)> = layer_names
            .iter()
            .enumerate()
            .filter_map(|(index, (key, _))| {
                let place = entity.sound.layers.get(key)?.place?;
                Some((index, Vec3::new(place.x, place.y, place.z)))
            })
            .collect();
        let places = voices
            .places_for(slot as u16, &wanted_places)
            .map_err(|layer| NoFreeLayerVoice {
                sound: id.to_string(),
                layer: layer_names[layer].0.clone(),
            })?;
        let (orbit_radius, orbit_speed) = match entity.moves {
            Moves::Still | Moves::Perches { .. } => (0.0, 0.0),
            Moves::Orbit { radius, speed } => (radius, speed),
        };
        let built = match &resolved.sound {
            ResolvedSound::Sample { takes, rests } => {
                if rests.is_some() && matches!(entity.moves, Moves::Orbit { .. }) {
                    return Err(format!(
                        "sound `{id}`: a voice that rests between takes cannot orbit yet"
                    )
                    .into());
                }
                build_one_source(
                    &self.assets,
                    takes,
                    *rests,
                    resolved.reference_spl,
                    DirectivityPattern::beam(resolved.width, resolved.behind),
                    resolved.spread,
                    position,
                    orbit_radius,
                    orbit_speed,
                    &self.normalization,
                    self.reference_distance,
                    self.max_distance,
                )?
            }
            ResolvedSound::Synth { spec } => {
                if matches!(entity.moves, Moves::Orbit { .. }) {
                    return Err(format!("sound `{id}`: a generator cannot orbit yet").into());
                }
                let layer_settings = layer_names
                    .iter()
                    .enumerate()
                    .filter_map(|(index, (key, _))| {
                        entity
                            .sound
                            .layers
                            .get(key)
                            .map(|layer| (index, layer_setting(layer)))
                    })
                    .collect::<Vec<_>>();
                build_one_synth_source(
                    spec,
                    resolved.reference_spl,
                    DirectivityPattern::beam(resolved.width, resolved.behind),
                    resolved.spread,
                    position,
                    // Slot-stable default seed: reloading the scene sounds
                    // statistically identical, multiple synths decorrelate.
                    1000 + slot as u64,
                    &layer_settings,
                    &places,
                    &self.normalization,
                    self.reference_distance,
                    self.max_distance,
                )?
            }
        };

        let mut built = built;
        if let (Some(rhythm), Some(perching)) = (&mut built.rhythm, perching) {
            rhythm.perching = Some(perching);
        }
        let layers_separable = built.source.layers_separable();
        if let (false, Some(&(layer, _))) = (layers_separable, places.first()) {
            return Err(format!(
                "sound `{id}` layer `{}` has a place, but its layers cannot be placed apart yet",
                layer_names[layer].0
            )
            .into());
        }
        // Takes to follow with activity or level: a recording, or a generator
        // the plan tells when to sound. Settings: any generator.
        let has_takes =
            built.rhythm.is_some() || matches!(resolved.sound, ResolvedSound::Sample { .. });
        let has_settings = matches!(resolved.sound, ResolvedSound::Synth { .. });
        built.follows = resolved
            .follows
            .iter()
            .map(|follow| {
                Follow::named(
                    &follow.condition,
                    &follow.setting,
                    follow.from,
                    follow.to,
                    has_takes,
                    has_settings,
                )
                .and_then(|link| match follow.over {
                    Some([low, high]) => link.over(low, high),
                    None => Ok(link),
                })
                .map_err(|reason| format!("sound `{id}`: {reason}"))
            })
            .collect::<Result<_, _>>()?;
        if let Some(bearing) = entity.shape.facing {
            built.source.set_facing(yaw_for_bearing(bearing));
        }
        built.source.set_arc_degrees(resolved.arc);
        if let Some(ambient) = resolved.ambient {
            let wanted = if ambient {
                EmitterKind::Field
            } else {
                EmitterKind::Object
            };
            built.source.set_emitter_kind(wanted);
            if built.source.emitter_kind() != wanted {
                return Err(
                    format!("sound `{id}`: `shape.ambient` cannot change this sound").into(),
                );
            }
        }

        let color = source_color(entity, slot);
        let layer_count = layer_names.len();
        let meta = SourceMeta {
            id: id.to_string(),
            takes: match &resolved.sound {
                ResolvedSound::Sample { takes, .. } => takes
                    .iter()
                    .map(|take| TakeDescription {
                        name: take.name.clone(),
                        chance: take.chance,
                    })
                    .collect(),
                ResolvedSound::Synth { .. } => Vec::new(),
            },
            gap: match &resolved.sound {
                ResolvedSound::Sample {
                    rests: Some(rests), ..
                } => Some([rests.gap_seconds.0, rests.gap_seconds.1]),
                _ => None,
            },
            follows: resolved.follows.clone(),
            bout: match &resolved.sound {
                ResolvedSound::Sample {
                    rests: Some(rests), ..
                } => [rests.bout.0, rests.bout.1],
                _ => [1, 1],
            },
            group: entity.group.clone(),
            name: display_name(id, entity),
            color: color.clone(),
            spl: resolved.reference_spl,
            ref_dist: built.ref_dist,
            width: resolved.width,
            behind: resolved.behind,
            spread: resolved.spread,
            arc: resolved.arc,
            position: place,
            orbit_radius,
            orbit_speed,
            emitter_kind: built.source.emitter_kind(),
            layers: layer_names
                .into_iter()
                .enumerate()
                .map(|(index, (key, name))| {
                    let layer = entity.sound.layers.get(&key);
                    LayerDescription {
                        setting: layer.map_or(LayerSetting::UNTOUCHED, layer_setting),
                        place: places
                            .iter()
                            .find(|(placed, _)| *placed == index)
                            .map(|(_, place)| *place),
                        color: layer
                            .and_then(|layer| layer.color.clone())
                            .unwrap_or_else(|| turned_layer_color(&color, index, layer_count)),
                        own_color: layer.is_some_and(|layer| layer.color.is_some()),
                        key,
                        name,
                    }
                })
                .collect(),
            layers_separable,
        };
        Ok((built, meta))
    }
}

/// The key of the first layer `entity` places apart from it, if any.
fn placed_layer(entity: &Entity) -> Option<&str> {
    entity
        .sound
        .layers
        .iter()
        .find(|(_, layer)| layer.place.is_some())
        .map(|(key, _)| key.as_str())
}

/// How the engine mixes a layer the scene file sets as `layer`: its level
/// kept in the range the mix allows.
pub fn layer_setting(layer: &atrium_world::Layer) -> LayerSetting {
    LayerSetting {
        level_db: layer
            .level
            .clamp(LAYER_LEVEL_RANGE_DB.0, LAYER_LEVEL_RANGE_DB.1),
        solo: layer.solo,
        mute: layer.mute,
    }
}

/// What a list shows for `entity` playing from `slot`: its name and colour,
/// or, where the scene gives none, its id and the slot's colour.
pub fn name_and_color(id: &EntityId, entity: &Entity, slot: usize) -> (String, String) {
    (
        super::source::display_name(id, entity),
        super::built_source::source_color(entity, slot),
    )
}

/// The engine's heading for a compass bearing: a bearing is degrees clockwise
/// from north (+Y), a heading is radians counter-clockwise from +X.
pub fn yaw_for_bearing(bearing_degrees: f32) -> f32 {
    (90.0 - bearing_degrees).to_radians()
}

/// The compass bearing a scene file writes for the engine's heading `yaw`:
/// degrees clockwise from north, from 0 up to 360.
pub fn bearing_for_heading(yaw: f32) -> f32 {
    (90.0 - yaw.to_degrees()).rem_euclid(360.0)
}

/// How the engine radiates a sound `width_degrees` wide with `behind_db`
/// behind it, and how wide its beam is drawn: `None` for one that goes out
/// all round.
pub fn radiation_of(width_degrees: f32, behind_db: f32) -> (DirectivityPattern, Option<f32>) {
    let radiation = DirectivityPattern::beam(width_degrees, behind_db);
    (radiation, beam_half_angle(EmitterKind::Object, radiation))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// North is +Y, which is a heading of π/2; east is +X, heading 0; and a
    /// bearing turns clockwise while a heading turns the other way.
    #[test]
    fn a_compass_bearing_becomes_the_engines_heading() {
        use std::f32::consts::{FRAC_PI_2, PI};
        assert!((yaw_for_bearing(0.0) - FRAC_PI_2).abs() < 1e-6);
        assert!(yaw_for_bearing(90.0).abs() < 1e-6);
        assert!(
            (yaw_for_bearing(270.0).cos() - PI.cos()).abs() < 1e-6,
            "west"
        );
        assert!(
            (yaw_for_bearing(180.0).sin() + 1.0).abs() < 1e-6,
            "south is −Y"
        );
        for bearing in [0.0, 45.0, 90.0, 180.0, 270.0, 359.0] {
            let back = bearing_for_heading(yaw_for_bearing(bearing));
            assert!(
                (back - bearing).abs() < 1e-3,
                "{bearing} came back as {back}"
            );
        }
    }

    /// A beam is drawn as wide as it was given; all round has no beam to draw.
    #[test]
    fn a_width_gives_the_beam_a_map_draws() {
        assert_eq!(radiation_of(360.0, -60.0).1, None);
        let (_, half) = radiation_of(180.0, -60.0);
        assert!((half.expect("a beam") - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
        let (_, narrow) = radiation_of(60.0, -12.0);
        assert!((narrow.expect("a beam") - 30f32.to_radians()).abs() < 1e-5);
    }
}
