//! The creeks of a map: for each region of a kind that has creeks, its mouths,
//! the forest grown from them, pruned, cut at its forks and drawn as lines.

use std::collections::BTreeSet;

use super::tree::Tree;
use super::{course, grow, mouths, prune, reaches, regions};
use crate::hex::Hex;
use crate::kinds::{rules, CreekRules, LineFamily, TileKind};
use crate::layout::curve;
use crate::layout::ground::Grounds;
use crate::layout::lines::{Line, Origin};
use crate::layout::warp::Warp;
use crate::random::{cell_hash, Random};

const SALT_REGION: u64 = 0x6372_6b72_0001;

pub(in crate::layout) fn build(grounds: &Grounds, warp: &Warp, seed: u64) -> Vec<Line> {
    let mut lines = Vec::new();
    for kind in TileKind::ALL {
        let Some(creek_rules) = rules(kind).creeks else {
            continue;
        };
        for region in regions::of_kind(grounds, kind) {
            lines.extend(creeks_of(grounds, warp, seed, kind, creek_rules, &region));
        }
    }
    lines
}

/// The hexes that carry a creek in `region`: grown from its mouths and pruned.
fn tree_of(
    grounds: &Grounds,
    creek_rules: CreekRules,
    region: &BTreeSet<Hex>,
    random: &mut Random,
) -> Option<Tree> {
    let doors = mouths::choose(grounds, region, creek_rules.tiles_per_mouth, random);
    if doors.is_empty() {
        return None;
    }
    let shore = mouths::shore_hexes(grounds, region);
    let mut tree = grow::grow(region, &shore, &Tree::new(doors), random);
    let (least, most) = creek_rules.carrying;
    let share = least + (most - least) * random.unit();
    let keep = ((region.len() as f64 * share).round() as usize).max(1);
    prune::prune(&mut tree, keep, random);
    Some(tree)
}

/// The creeks of one region, as lines.
fn creeks_of(
    grounds: &Grounds,
    warp: &Warp,
    seed: u64,
    kind: TileKind,
    creek_rules: CreekRules,
    region: &BTreeSet<Hex>,
) -> Vec<Line> {
    let first = region.iter().next().expect("a region has a hex");
    let mut random = Random::new(cell_hash(
        seed,
        i64::from(first.q),
        i64::from(first.r),
        SALT_REGION,
    ));
    let Some(tree) = tree_of(grounds, creek_rules, region, &mut random) else {
        return Vec::new();
    };
    reaches::cut(&tree)
        .into_iter()
        .map(|reach| {
            let control = course::control(&tree, &reach, creek_rules.meander, seed);
            let points = curve::sample(&control, false)
                .points
                .into_iter()
                .map(|point| warp.apply(point))
                .collect();
            Line {
                origin: Origin::Creek,
                kind,
                family: LineFamily::Water(creek_rules.channel),
                straight: false,
                width: reach.width.metres(&creek_rules),
                closed: false,
                control,
                points,
                stretches: Vec::new(),
                flow: None,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::TileMap;
    use crate::layout::links::Links;

    /// A marsh of five by four hexes with the sea along its north side.
    const SHORE: &str = "se se se se se se se\n ma ma ma ma ma pa pa\npa ma ma ma ma ma pa\n ma ma ma ma ma pa pa\npa ma ma ma ma ma pa\n pa pa pa pa pa pa pa\n";

    fn trees(text: &str, seeds: std::ops::RangeInclusive<u64>) -> Vec<(usize, Tree)> {
        let map = TileMap::parse(text).unwrap();
        let creek_rules = rules(TileKind::Marsh).creeks.unwrap();
        let mut trees = Vec::new();
        for seed in seeds {
            let grounds = Grounds::new(&map, &Links::new(&map, seed));
            for region in regions::of_kind(&grounds, TileKind::Marsh) {
                let mut random = Random::new(seed);
                let tree = tree_of(&grounds, creek_rules, &region, &mut random)
                    .expect("this marsh has a shore");
                trees.push((region.len(), tree));
            }
        }
        trees
    }

    #[test]
    fn the_creek_hexes_of_a_region_are_half_to_two_thirds_of_it_and_no_two_creeks_run_beside_each_other_for_three_tiles(
    ) {
        for (size, tree) in trees(SHORE, 1..=40) {
            let share = tree.len() as f64 / size as f64;
            assert!((0.5..=0.65 + 1e-9).contains(&share), "{share}");
            assert!(tree.longest_run() < 3);
        }
    }

    #[test]
    fn every_creek_hex_drains_by_its_parents_to_a_mouth_hex() {
        for (_, tree) in trees(SHORE, 1..=20) {
            for hex in tree.hexes() {
                let mut current = hex;
                while let Some(parent) = tree.parent(current) {
                    assert!(tree.contains(parent));
                    current = parent;
                }
                assert!(tree.mouth_door(current).is_some());
            }
        }
    }
}
