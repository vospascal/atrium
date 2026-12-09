//! Mouths: where the creeks of a region leave it. Not every tile of shore is
//! one: a real marsh drains by a few creeks, so a region takes about one mouth
//! for every `tiles_per_mouth` tiles of shore, at least one, spread along the
//! shore and never beside each other.
//!
//! The shore is the region's hexes that touch open water. A region with none
//! beside it drains off the map instead, and its shore is its hexes on the rim.

use std::collections::{BTreeMap, BTreeSet};

use crate::hex::Hex;
use crate::kinds::{rules, Role};
use crate::layout::ground::Grounds;
use crate::random::Random;

/// Two mouths are never nearer than this many tiles.
const LEAST_APART: i32 = 2;
/// The nearest a mouth may lie to another, as a share of the tiles of shore
/// there are to each mouth.
const SPACING_SHARE: f64 = 1.0;

/// A hex that may be a mouth, and the doors it could leave by.
#[derive(Debug, PartialEq)]
struct Shore {
    hex: Hex,
    doors: Vec<usize>,
}

/// The hexes of `region` that touch open water, each with the doors that face
/// it; failing any, those on the rim of the map, with their rim doors.
fn shore(grounds: &Grounds, region: &BTreeSet<Hex>) -> Vec<Shore> {
    let facing = |faces: &dyn Fn(Hex, usize) -> bool| -> Vec<Shore> {
        region
            .iter()
            .filter_map(|hex| {
                let doors: Vec<usize> =
                    (0..6).filter(|direction| faces(*hex, *direction)).collect();
                (!doors.is_empty()).then_some(Shore { hex: *hex, doors })
            })
            .collect()
    };
    let by_water = facing(&|hex, direction| {
        grounds
            .kind(hex.neighbour(direction))
            .is_some_and(|kind| matches!(rules(kind).role, Role::OpenWater(_)))
    });
    if by_water.is_empty() {
        facing(&|hex, direction| grounds.on_rim(hex, direction))
    } else {
        by_water
    }
}

/// How many mouths `shore_tiles` tiles of shore have, by the seed: from the
/// number of tiles there are to a mouth, rounded up or down by chance, and
/// never fewer than one.
fn count(shore_tiles: usize, tiles_per_mouth: f64, random: &mut Random) -> usize {
    let wanted = shore_tiles as f64 / tiles_per_mouth + random.unit();
    (wanted.floor() as usize).clamp(1, shore_tiles.max(1))
}

/// The hexes of `region` that are its shore.
pub(super) fn shore_hexes(grounds: &Grounds, region: &BTreeSet<Hex>) -> BTreeSet<Hex> {
    shore(grounds, region)
        .into_iter()
        .map(|tile| tile.hex)
        .collect()
}

/// The mouths of `region`, each a hex and the door its creek leaves by; none
/// when the region has no open water and no rim beside it.
pub(super) fn choose(
    grounds: &Grounds,
    region: &BTreeSet<Hex>,
    tiles_per_mouth: f64,
    random: &mut Random,
) -> BTreeMap<Hex, usize> {
    let shore = shore(grounds, region);
    if shore.is_empty() {
        return BTreeMap::new();
    }
    let wanted = count(shore.len(), tiles_per_mouth, random);
    let spacing = shore.len() as f64 / wanted as f64;
    let least = ((spacing * SPACING_SHARE).floor() as i32).max(LEAST_APART);

    let mut chosen: Vec<&Shore> = vec![&shore[random.below(shore.len())]];
    while chosen.len() < wanted {
        let apart = |candidate: &Shore| -> i32 {
            chosen
                .iter()
                .map(|mouth| mouth.hex.distance(candidate.hex))
                .min()
                .unwrap_or(i32::MAX)
        };
        // Spread out: of the tiles far enough from every mouth so far, any;
        // when none is, the furthest, as long as it is not beside one.
        let far_enough: Vec<&Shore> = shore
            .iter()
            .filter(|candidate| apart(candidate) >= least)
            .collect();
        let next = if far_enough.is_empty() {
            let furthest = shore.iter().max_by_key(|candidate| apart(candidate));
            match furthest.filter(|candidate| apart(candidate) >= LEAST_APART) {
                Some(candidate) => candidate,
                None => break,
            }
        } else {
            far_enough[random.below(far_enough.len())]
        };
        chosen.push(next);
    }
    chosen
        .into_iter()
        .map(|mouth| (mouth.hex, mouth.doors[random.below(mouth.doors.len())]))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shore_of_one_to_six_tiles_has_one_or_two_mouths_and_of_twenty_five_to_seven() {
        let mut random = Random::new(7);
        let mut seen = BTreeSet::new();
        for _ in 0..200 {
            for tiles in 1..=6 {
                let mouths = count(tiles, 4.5, &mut random);
                assert!((1..=2).contains(&mouths), "{tiles} tiles, {mouths} mouths");
            }
            seen.insert(count(25, 4.5, &mut random));
        }
        assert!(
            seen.iter().all(|mouths| (5..=6).contains(mouths)),
            "{seen:?}"
        );
        assert_eq!(count(0, 4.5, &mut random), 1);
    }
}
