//! The two rim hexes the path joins.

use std::cmp::Ordering;

use crate::hex::Hex;
use crate::layout::ground::Grounds;
use crate::random::Random;

use super::terrain::Terrain;

/// Of the hexes on the rim that the path can start from, the pair that can
/// reach each other and are farthest apart in hexes; the seed chooses between
/// pairs equally far apart. A water-line hex is never an end: the path would
/// have to come into it from outside the map, and the rule for crossing a water
/// line needs the door it came in by.
pub(super) fn choose(terrain: &Terrain, grounds: &Grounds, seed: u64) -> Option<(Hex, Hex)> {
    let on_rim: Vec<Hex> = grounds
        .kinds()
        .map(|(hex, _)| hex)
        .filter(|hex| {
            terrain.is_enterable(*hex)
                && !terrain.is_water_line(*hex)
                && (0..6).any(|direction| grounds.on_rim(*hex, direction))
        })
        .collect();
    let mut farthest = 0;
    let mut pairs: Vec<(Hex, Hex)> = Vec::new();
    for (index, first) in on_rim.iter().enumerate() {
        let reachable = terrain.reachable(*first);
        for second in &on_rim[index + 1..] {
            if !reachable.contains(second) {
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
