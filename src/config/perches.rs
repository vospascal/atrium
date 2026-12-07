//! A sound that hops between perches, checked against the scene's features:
//! the spots it can sit on and the one it starts on.

use atrium_core::types::Vec3;
use atrium_world::{EntityId, Features, Place};

use crate::plan::{Perching, Spot, SPEED_LIMITS, STAY_LIMITS_SECONDS};

/// The perching of the sound `sound` that perches `among` the features of a
/// scene whose own place is `spawn` in the world, with its `stay` and
/// `speed`, set at `place`: every spot of those features in the world, and
/// the start the spot nearest `place`. Refused, naming the sound, when it
/// names no feature, one the scene lacks or one nothing can sit on, or asks
/// for a stay or a speed out of range.
pub(super) fn perching_of(
    sound: &EntityId,
    among: &[EntityId],
    stay: [f32; 2],
    speed: f32,
    features: &Features,
    spawn: Vec3,
    place: Place,
) -> Result<Perching, Box<dyn std::error::Error>> {
    if among.is_empty() {
        return Err(format!("sound `{sound}`: `perches.among` names no feature").into());
    }
    let (shortest, longest) = STAY_LIMITS_SECONDS;
    if !(stay[0].is_finite()
        && stay[1].is_finite()
        && stay[0] >= shortest
        && stay[0] <= stay[1]
        && stay[1] <= longest)
    {
        return Err(format!(
            "sound `{sound}`: `perches.stay` must be [shortest, longest] seconds from {shortest} to {longest}, not [{}, {}]",
            stay[0], stay[1]
        )
        .into());
    }
    let (slowest, fastest) = SPEED_LIMITS;
    if !(speed.is_finite() && (slowest..=fastest).contains(&speed)) {
        return Err(format!(
            "sound `{sound}`: `perches.speed` must be from {slowest} to {fastest} m/s, not {speed}"
        )
        .into());
    }

    let mut spots = Vec::new();
    for (index, feature_id) in among.iter().enumerate() {
        if among[..index].contains(feature_id) {
            return Err(format!(
                "sound `{sound}`: `perches.among` names feature `{feature_id}` twice"
            )
            .into());
        }
        let feature = features.get(feature_id).ok_or_else(|| {
            format!("sound `{sound}`: `perches.among` names `{feature_id}`, which is not among the scene's features")
        })?;
        if !feature.kind().offers_perches() {
            return Err(format!(
                "sound `{sound}`: feature `{feature_id}` is a {} and cannot be perched on",
                feature.kind()
            )
            .into());
        }
        spots.extend(
            feature
                .perches(feature_id.stable_seed())
                .into_iter()
                .map(|spot| Spot {
                    feature: index,
                    position: spawn + Vec3::new(spot.x, spot.y, spot.z),
                }),
        );
    }
    if spots.len() < 2 {
        return Err(format!(
            "sound `{sound}`: the features it perches among offer one spot, and it needs two to hop between"
        )
        .into());
    }
    let here = spawn + Vec3::new(place.x, place.y, place.z);
    let start = spots
        .iter()
        .enumerate()
        .min_by(|(_, left), (_, right)| {
            here.distance_to(left.position)
                .total_cmp(&here.distance_to(right.position))
        })
        .map_or(0, |(index, _)| index);
    Ok(Perching {
        spots,
        start,
        stay_seconds: (stay[0], stay[1]),
        speed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FEATURES: &str = "\
oak: { kind: tree, at: [9.0, 11.0], crown: 5.0, height: 12.0 }
ash: { kind: tree, at: [-6.0, 9.0], crown: 4.0, height: 10.0 }
pond: { kind: pond, area: [[3.0, -12.0], [8.0, -12.0], [8.0, -8.0]] }
";

    fn features() -> Features {
        serde_yaml::from_str(FEATURES).expect("features")
    }

    fn id(text: &str) -> EntityId {
        EntityId::new(text).expect("id")
    }

    fn perch(among: &[&str], stay: [f32; 2], speed: f32, place: Place) -> Result<Perching, String> {
        let among: Vec<EntityId> = among.iter().map(|text| id(text)).collect();
        perching_of(
            &id("blackbird"),
            &among,
            stay,
            speed,
            &features(),
            Vec3::new(30.0, 30.0, 0.0),
            place,
        )
        .map_err(|error| error.to_string())
    }

    fn at(x: f32, y: f32, z: f32) -> Place {
        Place { x, y, z }
    }

    /// Spots are those of the named features, in the world, and a bird
    /// starts on the one nearest its place.
    #[test]
    fn a_bird_holds_the_spots_of_its_features_and_starts_nearest_its_place() {
        let perching = perch(&["oak", "ash"], [20.0, 60.0], 8.0, at(9.0, 11.0, 7.0)).expect("ok");
        assert_eq!(perching.spots.len(), 8, "four a tree");
        assert!(perching.spots[..4].iter().all(|spot| spot.feature == 0));
        assert!(perching.spots[4..].iter().all(|spot| spot.feature == 1));
        let oak_spot = perching.spots[0].position;
        assert!(
            (oak_spot.x - 39.0).abs() <= 4.0 && (oak_spot.y - 41.0).abs() <= 4.0,
            "in the world: the scene's place plus the spawn: {oak_spot:?}"
        );
        let here = Vec3::new(39.0, 41.0, 7.0);
        let start = perching.spots[perching.start].position;
        assert!(perching
            .spots
            .iter()
            .all(|spot| here.distance_to(start) <= here.distance_to(spot.position)));
        assert_eq!(perching.spots[perching.start].feature, 0, "an oak bird");

        let near_ash = perch(&["oak", "ash"], [20.0, 60.0], 8.0, at(-6.0, 9.0, 6.0)).expect("ok");
        assert_eq!(near_ash.spots[near_ash.start].feature, 1);
    }

    #[test]
    fn a_refusal_names_the_sound() {
        let place = at(0.0, 0.0, 2.0);
        for (among, stay, speed, wanted) in [
            (&[][..], [20.0, 60.0], 8.0, "names no feature"),
            (&["elm"][..], [20.0, 60.0], 8.0, "`elm`, which is not among"),
            (&["oak", "oak"][..], [20.0, 60.0], 8.0, "twice"),
            (
                &["pond"][..],
                [20.0, 60.0],
                8.0,
                "a pond and cannot be perched on",
            ),
            (&["oak"][..], [60.0, 20.0], 8.0, "perches.stay"),
            (&["oak"][..], [1.0, 20.0], 8.0, "perches.stay"),
            (&["oak"][..], [20.0, f32::NAN], 8.0, "perches.stay"),
            (&["oak"][..], [20.0, 60.0], 0.0, "perches.speed"),
            (&["oak"][..], [20.0, 60.0], 100.0, "perches.speed"),
        ] {
            let message = perch(among, stay, speed, place).expect_err("refused");
            assert!(
                message.contains("sound `blackbird`") && message.contains(wanted),
                "{message}"
            );
        }
    }
}
