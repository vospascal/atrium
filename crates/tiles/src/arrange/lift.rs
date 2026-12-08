//! Raised and lowered tiles, put on after the kinds are arranged.
//!
//! Only land (role `Ground`) carries a mark, never a line or water, and a tile
//! one at most. Marks come as groups, so hills are ridges and not scattered
//! bumps: the first tile of a kind of mark is a random land tile, and each
//! later one, with chance `JOIN`, is a land neighbour of a tile that already
//! has that mark, and otherwise a new start. Every choice is weighted: raised
//! tiles by the `rise` of the kind (so hills land mostly on heath, sand and
//! wood), lowered tiles by its `level` (so hollows land where there is ground
//! high enough to have one, and not on a wet dip that is already low).

use std::collections::{BTreeMap, BTreeSet};

use crate::hex::Hex;
use crate::kinds::{rules, Land, Role};
use crate::lift::Lift;
use crate::random::Random;

use super::Board;

/// The chance that a tile after the first of its mark goes beside one that has it.
const JOIN: f64 = 0.75;

/// The marks `raised` and `lowered` tiles of the board's land get, by hex.
/// There must be at least `raised + lowered` land tiles.
pub(super) fn put_on(board: &mut Board, raised: usize, lowered: usize) -> BTreeMap<Hex, Lift> {
    let land: BTreeMap<Hex, Land> = board
        .owned
        .iter()
        .filter_map(|(hex, kind)| match rules(*kind).role {
            Role::Ground(land) => Some((*hex, land)),
            Role::OpenWater(_) | Role::Pool(_) | Role::Line(_) => None,
        })
        .collect();
    let mut marks = BTreeMap::new();
    mark(
        &mut board.random,
        &land,
        &mut marks,
        (Lift::Raised, raised),
        |land| land.rise,
    );
    mark(
        &mut board.random,
        &land,
        &mut marks,
        (Lift::Lowered, lowered),
        |land| land.level,
    );
    marks
}

/// Gives `lift.1` more land tiles the mark `lift.0`, weighted by `weight`.
fn mark(
    random: &mut Random,
    land: &BTreeMap<Hex, Land>,
    marks: &mut BTreeMap<Hex, Lift>,
    lift: (Lift, usize),
    weight: impl Fn(&Land) -> f64,
) {
    let (lift, count) = lift;
    let mut chosen: Vec<Hex> = Vec::new();
    for _ in 0..count {
        let beside: BTreeSet<Hex> = chosen
            .iter()
            .flat_map(|hex| hex.neighbours())
            .filter(|hex| land.contains_key(hex) && !marks.contains_key(hex))
            .collect();
        let joins = !chosen.is_empty() && random.unit() < JOIN && !beside.is_empty();
        let choices: Vec<(Hex, f64)> = if joins {
            beside
                .into_iter()
                .map(|hex| (hex, weight(&land[&hex])))
                .collect()
        } else {
            land.iter()
                .filter(|(hex, _)| !marks.contains_key(*hex))
                .map(|(hex, land)| (*hex, weight(land)))
                .collect()
        };
        let hex = weighted(random, &choices);
        marks.insert(hex, lift);
        chosen.push(hex);
    }
}

/// One of `choices`, by chance in proportion to its weight. There must be one.
fn weighted(random: &mut Random, choices: &[(Hex, f64)]) -> Hex {
    let total: f64 = choices.iter().map(|(_, weight)| *weight).sum();
    let mut left = random.unit() * total;
    for (hex, weight) in choices {
        if left < *weight {
            return *hex;
        }
        left -= weight;
    }
    choices[choices.len() - 1].0
}
