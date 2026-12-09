//! Growing the creeks: from each mouth a tree grows inland one hex at a time,
//! all the trees at once, until no hex can be added. A hex goes to the first
//! tree that reaches it, so the region's hexes are shared between the mouths as
//! drainage basins, each draining into one.
//!
//! What is added next is picked by chance, from every place the forest could
//! grow, with these weights:
//!
//! - a tip (a hex nothing drains into yet) grows on, straight ahead or turned
//!   a sixth to either side, equally likely, so a trunk wanders and does not
//!   run along a hex axis, and never turned further than that;
//! - a mouth hex's first step may also turn two sixths, to run along a shore
//!   that has no inland beside it, but is likelier to go inland;
//! - a hex that already has a child may fork, much less likely than a tip
//!   growing on, to either side of straight on, so the trunk is long and the
//!   forks come off it;
//! - a hex on the shore is a poor place for a creek that is not a mouth: a creek
//!   that runs along the shore drains nothing, so it grows inland instead;
//! - a tip never turns the same way twice running, so a creek does not curl
//!   round into a hairpin: after a bend to one side it goes straight on or
//!   bends back;
//! - a mouth hex has one child only, so the trunk starts as one creek;
//! - a hex has two children at most;
//! - nothing grows where it would make a run of creeks beside each other
//!   through three tiles, or bring a creek back beside itself (`Tree::would_crowd`):
//!   the first is what a comb is, the second a hairpin.
//!
//! A growth can paint itself into a corner (a creek that heads for the end of a
//! narrow strip of marsh), so the whole forest is grown `ATTEMPTS` times, each
//! from the same random source one after the other, and the best is kept: the one
//! with most hexes, each fork counting as `FORK_WORTH` hexes more, the first of
//! equals.
//!
//! The rule that a trunk may only bend a sixth at a time and the comb rule do the
//! shaping; nothing here looks at which way the shore faces.

use std::collections::BTreeSet;

use super::tree::Tree;
use crate::hex::Hex;
use crate::random::Random;

/// How likely a tip is to grow on, by how many sixths of a turn from the way
/// it came: straight, one, two, three.
const TIP_TURN: [f64; 4] = [1.0, 1.0, 0.0, 0.0];
/// The same for the first step out of a mouth hex.
const MOUTH_TURN: [f64; 4] = [1.0, 1.0, 0.1, 0.0];
/// How likely a hex that has a child is to fork, by the same turn, from the way
/// it came.
const FORK_TURN: [f64; 4] = [0.3, 0.6, 0.3, 0.0];
/// How likely a creek is to grow into a hex of the shore, against one inland.
const SHORE: f64 = 0.12;
/// The most children a hex has.
const MOST_CHILDREN: usize = 2;
/// How many times the forest is grown, of which the best is kept.
const ATTEMPTS: usize = 6;
/// How many hexes a fork is worth when the attempts are compared.
const FORK_WORTH: usize = 8;

/// A way the forest could grow: `hex` draining into `parent`.
struct Growth {
    hex: Hex,
    parent: Hex,
    weight: f64,
}

/// How many sixths of a turn `direction` is from `arrival`, to the left (1 to 3)
/// or the right (5 down to 3): 0 to 5.
fn bend(arrival: usize, direction: usize) -> usize {
    (direction + 6 - arrival) % 6
}

/// How many sixths of a turn `direction` is from `arrival`: 0 to 3.
fn turn(arrival: usize, direction: usize) -> usize {
    let apart = bend(arrival, direction);
    apart.min(6 - apart)
}

/// Every way `tree` could grow in `region` that has a chance.
fn growths(tree: &mut Tree, region: &BTreeSet<Hex>, shore: &BTreeSet<Hex>) -> Vec<Growth> {
    let mut found = Vec::new();
    let hexes: Vec<Hex> = tree.hexes().collect();
    for parent in hexes {
        let children = tree.children(parent).len();
        let is_mouth_hex = tree.mouth_door(parent).is_some();
        if children >= MOST_CHILDREN || (is_mouth_hex && children >= 1) {
            continue;
        }
        let arrival = tree.arrival(parent);
        // The way the creek bent into this hex, if it bent: 1 left, 5 right. Out
        // of a mouth hex it is free to leave any way, so it has not bent yet.
        let bent_into = tree
            .parent(parent)
            .filter(|above| tree.mouth_door(*above).is_none())
            .map_or(0, |above| bend(tree.arrival(above), arrival));
        let table = match (children, is_mouth_hex) {
            (0, true) => &MOUTH_TURN,
            (0, false) => &TIP_TURN,
            _ => &FORK_TURN,
        };
        for direction in 0..6 {
            let bends = bend(arrival, direction);
            if children == 0 && bends != 0 && bends == bent_into {
                continue;
            }
            let hex = parent.neighbour(direction);
            let weight =
                table[turn(arrival, direction)] * if shore.contains(&hex) { SHORE } else { 1.0 };
            if weight > 0.0
                && region.contains(&hex)
                && !tree.contains(hex)
                && !tree.would_crowd(hex, parent)
            {
                found.push(Growth {
                    hex,
                    parent,
                    weight,
                });
            }
        }
    }
    found
}

/// `tree` grown as far as it goes in `region`.
fn grow_once(
    region: &BTreeSet<Hex>,
    shore: &BTreeSet<Hex>,
    mut tree: Tree,
    random: &mut Random,
) -> Tree {
    loop {
        let found = growths(&mut tree, region, shore);
        if found.is_empty() {
            return tree;
        }
        let total: f64 = found.iter().map(|growth| growth.weight).sum();
        let mut pick = random.unit() * total;
        let chosen = found
            .iter()
            .find(|growth| {
                pick -= growth.weight;
                pick < 0.0
            })
            .unwrap_or(&found[found.len() - 1]);
        tree.add(chosen.hex, chosen.parent);
    }
}

/// The forest of `mouths`, grown as far as it goes in `region`.
pub(super) fn grow(
    region: &BTreeSet<Hex>,
    shore: &BTreeSet<Hex>,
    mouths: &Tree,
    random: &mut Random,
) -> Tree {
    let worth = |tree: &Tree| tree.len() + FORK_WORTH * tree.forks();
    let mut best = grow_once(region, shore, mouths.clone(), random);
    for _ in 1..ATTEMPTS {
        let attempt = grow_once(region, shore, mouths.clone(), random);
        if worth(&attempt) > worth(&best) {
            best = attempt;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    /// A block of `columns` by `rows` hexes, as a region.
    fn block(columns: i32, rows: i32) -> BTreeSet<Hex> {
        (0..rows)
            .flat_map(|row| {
                (0..columns).map(move |column| Hex::new(column - (row - (row & 1)) / 2, row))
            })
            .collect()
    }

    #[test]
    fn a_turn_is_counted_in_sixths_the_short_way_round() {
        assert_eq!(turn(0, 0), 0);
        assert_eq!(turn(0, 1), 1);
        assert_eq!(turn(0, 5), 1);
        assert_eq!(turn(0, 2), 2);
        assert_eq!(turn(0, 4), 2);
        assert_eq!(turn(1, 4), 3);
    }

    #[test]
    fn the_forest_grows_inside_the_region_and_never_makes_a_comb() {
        let region = block(7, 6);
        let mouth = Hex::new(3, 0);
        for seed in 1..=30 {
            let mut random = Random::new(seed);
            let tree = grow(
                &region,
                &BTreeSet::from([mouth]),
                &Tree::new(BTreeMap::from([(mouth, 1)])),
                &mut random,
            );
            assert!(tree.hexes().all(|hex| region.contains(&hex)), "seed {seed}");
            assert!(tree.longest_run() < 3, "seed {seed}");
            assert!(tree.len() > 4, "seed {seed}: {} hexes", tree.len());
            assert_eq!(tree.children(mouth).len(), 1, "seed {seed}");
            for hex in tree.hexes() {
                assert!(tree.children(hex).len() <= MOST_CHILDREN);
            }
        }
    }

    #[test]
    fn a_creek_never_turns_the_same_way_twice_running() {
        let region = block(9, 8);
        let mouth = Hex::new(4, 0);
        for seed in 1..=30 {
            let mut random = Random::new(seed);
            let tree = grow(
                &region,
                &BTreeSet::from([mouth]),
                &Tree::new(BTreeMap::from([(mouth, 1)])),
                &mut random,
            );
            for hex in tree.hexes() {
                let Some(above) = tree.parent(hex) else {
                    continue;
                };
                // Where the creek into `hex` is a tip's growth (the only child
                // of its parent), it did not turn as the parent did before it.
                let Some(grandparent) = tree.parent(above) else {
                    continue;
                };
                if tree.children(above).len() == 1 && tree.mouth_door(grandparent).is_none() {
                    let before = bend(tree.arrival(grandparent), tree.arrival(above));
                    let now = bend(tree.arrival(above), tree.arrival(hex));
                    assert!(before == 0 || before != now, "seed {seed} at {hex:?}");
                }
            }
        }
    }
}
