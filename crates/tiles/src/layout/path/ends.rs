//! The two rim hexes the path joins.

use std::collections::BTreeMap;

use crate::hex::Hex;
use crate::layout::ground::Grounds;
use crate::random::Random;

use super::terrain::{Reached, Terrain};

/// Whether the path may leave the map from `hex`: by a door on the rim it may walk to.
pub(super) fn leaves_the_map(terrain: &Terrain, grounds: &Grounds, hex: Hex) -> bool {
    (0..6).any(|direction| grounds.on_rim(hex, direction) && terrain.walks_to(hex, direction))
}

/// Of the hexes on the rim that the path can start from (by a door on the rim it may walk to), the pair that can
/// reach each other and are farthest apart in hexes; the seed chooses between
/// pairs equally far apart. A water-line hex is never an end: the path would
/// have to come into it from outside the map, and the rule for crossing a water
/// line needs the door it came in by.
///
/// The pairs are tried from the farthest apart inwards and a hex's reach is
/// worked out only when a pair of it is asked about, so a map whose far corners
/// can reach each other (nearly all) floods a handful of hexes and not every hex of
/// the rim. The answer is the one that asking every pair gives
/// (`tests::the_farthest_pair_is_the_one_that_asking_every_pair_finds`).
pub(super) fn choose(terrain: &Terrain, grounds: &Grounds, seed: u64) -> Option<(Hex, Hex)> {
    let on_rim: Vec<Hex> = grounds
        .kinds()
        .map(|(hex, _)| hex)
        .filter(|hex| {
            terrain.is_enterable(*hex)
                && !terrain.is_water_line(*hex)
                && leaves_the_map(terrain, grounds, *hex)
        })
        .collect();
    // Every pair, by how far apart, in the order a search of them all would meet them.
    let mut by_distance: BTreeMap<i32, Vec<(usize, usize)>> = BTreeMap::new();
    for (first, from) in on_rim.iter().enumerate() {
        for (second, to) in on_rim.iter().enumerate().skip(first + 1) {
            by_distance
                .entry(from.distance(*to))
                .or_default()
                .push((first, second));
        }
    }
    let mut reaches: Vec<Option<Reached>> = (0..on_rim.len()).map(|_| None).collect();
    for pairs in by_distance.values().rev() {
        let reachable: Vec<(Hex, Hex)> = pairs
            .iter()
            .filter(|(first, second)| {
                reaches[*first]
                    .get_or_insert_with(|| terrain.reachable(on_rim[*first]))
                    .contains(on_rim[*second])
            })
            .map(|(first, second)| (on_rim[*first], on_rim[*second]))
            .collect();
        if !reachable.is_empty() {
            let mut random = Random::new(seed ^ 0x5041_5448);
            return Some(reachable[random.below(reachable.len())]);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use std::cmp::Ordering;

    use super::super::measure::Ground;
    use super::*;
    use crate::layout::links::Links;
    use crate::TileMap;

    /// The pair asking every pair, as the search was before it was ordered by distance.
    fn every_pair(terrain: &Terrain, grounds: &Grounds, seed: u64) -> Option<(Hex, Hex)> {
        let on_rim: Vec<Hex> = grounds
            .kinds()
            .map(|(hex, _)| hex)
            .filter(|hex| {
                terrain.is_enterable(*hex)
                    && !terrain.is_water_line(*hex)
                    && (0..6).any(|direction| {
                        grounds.on_rim(*hex, direction) && terrain.walks_to(*hex, direction)
                    })
            })
            .collect();
        let mut farthest = 0;
        let mut pairs: Vec<(Hex, Hex)> = Vec::new();
        for (index, first) in on_rim.iter().enumerate() {
            let reachable = terrain.reachable(*first);
            for second in &on_rim[index + 1..] {
                if !reachable.contains(*second) {
                    continue;
                }
                let distance = first.distance(*second);
                match distance.cmp(&farthest) {
                    Ordering::Greater => {
                        farthest = distance;
                        pairs = vec![(*first, *second)];
                    }
                    Ordering::Equal => pairs.push((*first, *second)),
                    Ordering::Less => {}
                }
            }
        }
        if pairs.is_empty() {
            return None;
        }
        let mut random = Random::new(seed ^ 0x5041_5448);
        Some(pairs[random.below(pairs.len())])
    }

    #[test]
    fn the_farthest_pair_is_the_one_that_asking_every_pair_finds() {
        // Maps where the rim is cut in pieces that cannot reach each other (water across the
        // map, a marsh, two islands), where a line crosses, and arranged ones of every kind.
        let mut maps: Vec<TileMap> = [
            "pa pa pa\n la la la\n pa pa pa\n",
            "pa pa .. pa pa\n pa pa .. pa pa\n",
            "pa di pa\n pa di pa\n pa di pa\n",
            "pa ma pa\n ma ma ma\n pa ma pa\n",
            "wo wo wo wo\n wi wi wi wi\n pa pa pa pa\n",
            "pa\n",
            "la\n",
        ]
        .iter()
        .map(|text| TileMap::parse(text).unwrap())
        .collect();
        for seed in 1..=12 {
            maps.push(crate::layout::tests::every_kind(seed));
        }
        for (index, map) in maps.iter().enumerate() {
            for seed in [1, 2, 3] {
                let links = Links::new(map, seed);
                let grounds = Grounds::new(map, &links);
                let warp = crate::layout::warp::Warp::new(map, seed, &[]);
                let ground = Ground {
                    height: &|_| 0.0,
                    warp: &warp,
                    earlier: None,
                };
                let (terrain, _) = Terrain::new(&grounds, &links, &[], &ground);
                assert_eq!(
                    choose(&terrain, &grounds, seed),
                    every_pair(&terrain, &grounds, seed),
                    "map {index}, seed {seed}:\n{map}"
                );
            }
        }
    }
}
