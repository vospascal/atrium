//! Regions: connected sets of sixths of one ground, with their outlines.
//!
//! Two sixths are connected across a segment that is not a border: the next
//! sixth of the same hex across a spoke, and a sixth of the neighbouring hex
//! across a half-edge, when their grounds are the same. So the two sides of a
//! line hex that have the same ground are one region, and the line is drawn on
//! top as before.
//!
//! An outline is one or more rings, each walked with the region on its left.
//! The sides of the sixths in the region that border something else make up
//! the rings. Where a ring arrives at a node it turns through the region's own
//! sixths there, from side to side, until it comes to a side that is a border
//! or the rim. A node is therefore not enough to say which way a ring goes on:
//! a region can touch one node more than once, as when three ditches meet in a
//! hex with grounds A, B and A round it.
//!
//! Rim edges are straight, corner to corner, and never warped. A border is
//! replaced by its chain's points, the whole chain in the direction the ring
//! walks it, so the two regions a chain separates share it point for point and
//! nothing lies between them.

use std::collections::{BTreeMap, BTreeSet};

use crate::layout::chains::Chain;
use crate::layout::ground::{Ground, Grounds};
use crate::layout::sixths::{Node, Segment, Side, Sixth};
use crate::point::Point;

#[derive(Debug)]
pub(crate) struct Region {
    pub(crate) ground: Ground,
    /// How many sixths of hexes it is made of.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) sixth_count: usize,
    /// Counter-clockwise rings round the region, clockwise rings round holes in it.
    pub(crate) rings: Vec<Vec<Point>>,
}

/// A side of a sixth: the sixth and which of its four sides.
type Walked = (Sixth, usize);

/// What a ring does along one side.
enum Item {
    /// A half-edge on the rim, walked from this node.
    Rim { from: Node },
    /// A chain, walked forwards or backwards.
    Chain { index: usize, forward: bool },
}

pub(crate) fn build(grounds: &Grounds, chains: &[Chain]) -> Vec<Region> {
    let sixths: Vec<(Sixth, Ground)> = grounds.sixths().collect();
    let index_of: BTreeMap<Sixth, usize> = sixths
        .iter()
        .enumerate()
        .map(|(index, (sixth, _))| (*sixth, index))
        .collect();
    let mut parent: Vec<usize> = (0..sixths.len()).collect();
    for (index, (sixth, ground)) in sixths.iter().enumerate() {
        for side in sixth.sides() {
            let joined = index_of
                .get(&side.across)
                .filter(|other| sixths[**other].1 == *ground);
            if let Some(other) = joined {
                let (a, b) = (root(&mut parent, index), root(&mut parent, *other));
                // The earlier sixth is the root, so a region is found at its first sixth.
                parent[a.max(b)] = a.min(b);
            }
        }
    }

    let by_segment: BTreeMap<Segment, (usize, Node)> = chains
        .iter()
        .enumerate()
        .flat_map(|(chain_index, chain)| {
            chain
                .segments
                .iter()
                .map(move |(segment, from)| (*segment, (chain_index, *from)))
        })
        .collect();

    let mut members: BTreeMap<usize, BTreeSet<Sixth>> = BTreeMap::new();
    for (index, (sixth, _)) in sixths.iter().enumerate() {
        let region = root(&mut parent, index);
        members.entry(region).or_default().insert(*sixth);
    }
    members
        .into_iter()
        .map(|(first, sixths_of)| {
            let ground = sixths[first].1;
            Region {
                ground,
                sixth_count: sixths_of.len(),
                rings: rings(&sixths_of, grounds, chains, &by_segment),
            }
        })
        .collect()
}

fn root(parent: &mut [usize], mut index: usize) -> usize {
    while parent[index] != index {
        parent[index] = parent[parent[index]];
        index = parent[index];
    }
    index
}

/// The rings of a region: every side of its sixths whose other side is not in it.
fn rings(
    members: &BTreeSet<Sixth>,
    grounds: &Grounds,
    chains: &[Chain],
    by_segment: &BTreeMap<Segment, (usize, Node)>,
) -> Vec<Vec<Point>> {
    let boundary: Vec<Walked> = members
        .iter()
        .flat_map(|sixth| (0..4).map(move |side| (*sixth, side)))
        .filter(|(sixth, side)| !members.contains(&sixth.sides()[*side].across))
        .collect();
    let mut used: BTreeSet<Walked> = BTreeSet::new();
    let mut rings = Vec::new();
    for first in boundary {
        if used.contains(&first) {
            continue;
        }
        let ring = walk(members, first, &mut used);
        rings.push(ring_points(&ring, grounds, chains, by_segment));
    }
    rings
}

/// The sides of one ring, from `first` round to where it began.
fn walk(members: &BTreeSet<Sixth>, first: Walked, used: &mut BTreeSet<Walked>) -> Vec<Walked> {
    let mut ring = Vec::new();
    let mut current = first;
    loop {
        used.insert(current);
        ring.push(current);
        // On from the node this side ends at: the next side of the same sixth;
        // if the sixth across it is also in the region, turn into that one and
        // take the side after the one that is the same segment, and so round.
        let mut next = (current.0, (current.1 + 1) % 4);
        for _ in 0..12 {
            let side = next.0.sides()[next.1];
            if !members.contains(&side.across) {
                break;
            }
            let across_sides = side.across.sides();
            let same = across_sides
                .iter()
                .position(|other| other.segment == side.segment)
                .expect("the sixth across a segment has that segment");
            next = (side.across, (same + 1) % 4);
        }
        if next == first {
            return ring;
        }
        assert!(
            !used.contains(&next),
            "a ring of a region does not cross itself"
        );
        current = next;
    }
}

/// The points of a ring: a rim half-edge contributes its corner, a chain
/// contributes all its points.
fn ring_points(
    ring: &[Walked],
    grounds: &Grounds,
    chains: &[Chain],
    by_segment: &BTreeMap<Segment, (usize, Node)>,
) -> Vec<Point> {
    let sides: Vec<Side> = ring
        .iter()
        .map(|(sixth, side)| sixth.sides()[*side])
        .collect();
    let items_of = |side: &Side| -> Item {
        let beyond = grounds.ground(side.across.hex, side.across.corner);
        match (by_segment.get(&side.segment), beyond) {
            (Some(&(index, entered)), _) => Item::Chain {
                index,
                forward: side.from == entered,
            },
            (None, None) => Item::Rim { from: side.from },
            (None, Some(_)) => unreachable!("a border segment is in a chain"),
        }
    };
    let items: Vec<Item> = sides.iter().map(items_of).collect();

    // Start where a chain starts, or at a rim edge, so a chain is never cut in two.
    let same_chain = |left: &Item, right: &Item| match (left, right) {
        (Item::Chain { index: a, .. }, Item::Chain { index: b, .. }) => a == b,
        _ => false,
    };
    let count = items.len();
    let first = (0..count)
        .find(|index| !same_chain(&items[(index + count - 1) % count], &items[*index]))
        .unwrap_or(0);

    // The items of the ring, a chain once however many of its sides there are.
    let mut walked: Vec<&Item> = Vec::new();
    for offset in 0..count {
        let item = &items[(first + offset) % count];
        let continues = walked
            .last()
            .is_some_and(|previous| same_chain(previous, item));
        if !continues {
            walked.push(item);
        }
    }

    let mut points = Vec::new();
    for (index, item) in walked.iter().enumerate() {
        let after_chain = matches!(
            walked[(index + walked.len() - 1) % walked.len()],
            Item::Chain { .. }
        );
        match item {
            Item::Rim { from } => {
                // A corner is a vertex of the ring; a door on a rim edge only
                // is where a chain that ran to the rim stopped.
                if matches!(from, Node::Corner(_)) || after_chain {
                    points.push(from.point());
                }
            }
            Item::Chain { index, forward } => {
                let chain = &chains[*index];
                let mut line = chain.line.clone();
                if !forward {
                    line.reverse();
                }
                // The end of an open chain is where the next item starts.
                if !chain.closed {
                    line.pop();
                }
                points.extend(line);
            }
        }
    }
    points
}
