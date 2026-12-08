//! Which way a line goes through its hex.
//!
//! A hex of a line kind has *links*: the doors through which the line goes on
//! into the next hex. They are found in four steps:
//!
//! 1. *Candidates*: every line links to every adjacent line of its own family
//!    and a water line links to every adjacent pond.
//! 2. *Thinning*: of three hexes that all touch each other, if all three pairs
//!    are linked, one link goes, so that no triangle of links survives and a
//!    ditch that runs up to a canal joins one canal tile and not both it
//!    touches. The one that goes is the link between two kinds, then one to a
//!    pond, then one between two of a kind; among equals the one that leaves
//!    more hexes running straight; among equals still the greatest pair.
//! 3. *Open water*: a water line with fewer than two links takes links to
//!    adjacent open water until it has two, the most opposite first. A line
//!    that runs along a lake is not joined to it tile after tile; it runs into
//!    open water at its end.
//! 4. *Tails*: a line always crosses its hex from door to door, so a hex with
//!    one link also has a *tail*, the opposite door (where the line ends, or
//!    runs off the map), and a hex with no link has two tails on one axis,
//!    chosen by the hash of the hex and the seed.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use crate::api::TileMap;
use crate::hex::{most_opposite, opposite, Hex};
use crate::kinds::{rules, LineRules, Role, TileKind};
use crate::random::cell_hash;

const SALT_AXIS: u64 = 0x6c69_6e65_0001;

/// A link between two adjacent hexes: the pair, the smaller hex first.
type Pair = (Hex, Hex);

/// The line directions of one hex.
#[derive(Clone, Debug)]
pub(crate) struct LineHex {
    pub(crate) kind: TileKind,
    pub(crate) rules: LineRules,
    /// The doors the line goes on through, in direction order.
    pub(crate) links: Vec<usize>,
    /// The doors where it ends: the opposite of the one link, or two on one
    /// axis when there is none; none when there are two or more links.
    pub(crate) tails: Vec<usize>,
}

impl LineHex {
    /// Every door the line uses, links and tails, in direction order.
    pub(crate) fn directions(&self) -> Vec<usize> {
        let mut directions: Vec<usize> = self.links.iter().chain(&self.tails).copied().collect();
        directions.sort_unstable();
        directions
    }

    /// A hex where three or more lines meet: no path goes through it.
    pub(crate) fn is_junction(&self) -> bool {
        self.links.len() >= 3
    }
}

#[derive(Debug)]
pub(crate) struct Links {
    hexes: BTreeMap<Hex, LineHex>,
}

impl Links {
    pub(crate) fn new(map: &TileMap, seed: u64) -> Links {
        let mut linked = candidates(map);
        thin(map, &mut linked);
        let mut hexes = BTreeMap::new();
        for (hex, kind) in map.hexes() {
            let Role::Line(line_rules) = rules(kind).role else {
                continue;
            };
            let mut links: Vec<usize> = (0..6)
                .filter(|direction| linked.contains(&pair(hex, hex.neighbour(*direction))))
                .collect();
            if line_rules.family.is_water() {
                take_open_water(map, hex, &mut links);
            }
            let tails = match links.as_slice() {
                [only] => vec![opposite(*only)],
                [] => {
                    let axis = (cell_hash(seed, i64::from(hex.q), i64::from(hex.r), SALT_AXIS) % 3)
                        as usize;
                    vec![axis, axis + 3]
                }
                _ => Vec::new(),
            };
            hexes.insert(
                hex,
                LineHex {
                    kind,
                    rules: line_rules,
                    links,
                    tails,
                },
            );
        }
        Links { hexes }
    }

    /// The line directions of `hex`, if it is a line hex.
    pub(crate) fn get(&self, hex: Hex) -> Option<&LineHex> {
        self.hexes.get(&hex)
    }

    /// Every line hex, in a fixed order.
    pub(crate) fn hexes(&self) -> impl Iterator<Item = (Hex, &LineHex)> + '_ {
        self.hexes.iter().map(|(hex, line_hex)| (*hex, line_hex))
    }
}

fn pair(first: Hex, second: Hex) -> Pair {
    if first <= second {
        (first, second)
    } else {
        (second, first)
    }
}

/// Every pair of adjacent hexes that could be linked: two lines of one family,
/// and a water line and a pond.
fn candidates(map: &TileMap) -> BTreeSet<Pair> {
    let mut linked = BTreeSet::new();
    for (hex, kind) in map.hexes() {
        let Role::Line(line_rules) = rules(kind).role else {
            continue;
        };
        for neighbour in hex.neighbours() {
            let Some(beside) = map.kind_at(neighbour) else {
                continue;
            };
            let joins = match rules(beside).role {
                Role::Line(other) => line_rules.family.joins(other.family),
                Role::Pool(_) => line_rules.family.is_water(),
                Role::Ground(_) | Role::OpenWater(_) => false,
            };
            if joins {
                linked.insert(pair(hex, neighbour));
            }
        }
    }
    linked
}

/// How poor a link is to keep: 0 between two kinds of line, 1 between a line
/// and a pond, 2 between two lines of one kind. The poorest goes first.
fn keep_rank(map: &TileMap, (first, second): Pair) -> u8 {
    let kinds = (map.kind_at(first), map.kind_at(second));
    let is_pond =
        |kind: Option<TileKind>| kind.is_some_and(|kind| matches!(rules(kind).role, Role::Pool(_)));
    if is_pond(kinds.0) || is_pond(kinds.1) {
        1
    } else if kinds.0 == kinds.1 {
        2
    } else {
        0
    }
}

/// How many of the two hexes of `removed` would have exactly two links that
/// are opposite doors if `removed` were not linked. A pond has no doors and
/// does not count.
fn straight_without(map: &TileMap, linked: &BTreeSet<Pair>, removed: Pair) -> usize {
    [removed.0, removed.1]
        .into_iter()
        .filter(|hex| {
            let is_line = map
                .kind_at(*hex)
                .is_some_and(|kind| matches!(rules(kind).role, Role::Line(_)));
            let remaining: Vec<usize> = (0..6)
                .filter(|direction| {
                    let other = pair(*hex, hex.neighbour(*direction));
                    other != removed && linked.contains(&other)
                })
                .collect();
            is_line
                && matches!(remaining.as_slice(), [first, second] if *second == opposite(*first))
        })
        .count()
}

/// Drops one link of every triangle of linked hexes, in hex order and, for each
/// hex, in direction order: the hex and its neighbours in directions `d` and `d + 1`.
fn thin(map: &TileMap, linked: &mut BTreeSet<Pair>) {
    for (hex, _) in map.hexes() {
        for direction in 0..6 {
            let (second, third) = (hex.neighbour(direction), hex.neighbour(direction + 1));
            let sides = [pair(hex, second), pair(second, third), pair(hex, third)];
            if !sides.iter().all(|side| linked.contains(side)) {
                continue;
            }
            let dropped = sides
                .into_iter()
                .min_by_key(|side| {
                    (
                        keep_rank(map, *side),
                        Reverse(straight_without(map, linked, *side)),
                        Reverse(*side),
                    )
                })
                .expect("a triangle has three sides");
            linked.remove(&dropped);
        }
    }
}

/// Gives a water line with fewer than two links links to the open water beside
/// it until it has two, the direction most opposite to the link it has first
/// (the first in direction order when it has none).
fn take_open_water(map: &TileMap, hex: Hex, links: &mut Vec<usize>) {
    let mut open: Vec<usize> = (0..6)
        .filter(|direction| {
            map.kind_at(hex.neighbour(*direction))
                .is_some_and(|kind| matches!(rules(kind).role, Role::OpenWater(_)))
        })
        .collect();
    while links.len() < 2 {
        let chosen = match links.first() {
            Some(existing) => most_opposite(&open, *existing),
            None => open.first().copied(),
        };
        let Some(chosen) = chosen else { break };
        open.retain(|direction| *direction != chosen);
        links.push(chosen);
        links.sort_unstable();
    }
}
