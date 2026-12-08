//! Kinds that grow by clumping: ponds, open water and the patches of land. A
//! patch starts at a free hex and then takes a free hex next to its own; a
//! kind with a high `clump` mostly takes the one with most of its own kind
//! around it and a low one the one with least. The patches of a group grow at
//! once, one hex each in turn (`grow`); `calm.rs` grows land a kind at a time.
//!
//! Ponds and open water come before land and start differently: the first
//! tile of each goes on a free hex that touches an end of a water line, if
//! there is one, so that a lake lies where a stream runs into it.

use std::collections::BTreeSet;

use crate::hex::Hex;
use crate::kinds::{rules, Role, TileKind};

use super::Board;

/// A patch to grow: `count` more hexes of `kind`, and the hexes it has so far.
pub(super) struct Growth {
    pub(super) kind: TileKind,
    pub(super) count: usize,
    pub(super) clump: f64,
    pub(super) tiles: Vec<Hex>,
}

impl Growth {
    pub(super) fn new(kind: TileKind, count: usize, clump: f64) -> Growth {
        Growth {
            kind,
            count,
            clump,
            tiles: Vec::new(),
        }
    }
}

/// Where the first hex of a patch goes.
#[derive(Clone, Copy)]
pub(super) enum Start {
    /// Beside an end of a water line that no kind has started at, if there is
    /// one, and otherwise anywhere free.
    BesideWaterEnd,
    /// On a free hex that touches none of its own kind, if there is one, and
    /// otherwise anywhere free.
    ApartFromOwnKind,
}

/// Grows every patch of `group` on the board, one hex each in turn.
pub(super) fn grow(board: &mut Board, mut group: Vec<Growth>, start: Start) {
    let ends = match start {
        Start::BesideWaterEnd => board.water_line_ends(),
        Start::ApartFromOwnKind => Vec::new(),
    };
    let mut used_ends: BTreeSet<Hex> = BTreeSet::new();
    while group.iter().any(|growth| growth.count > 0) {
        for growth in &mut group {
            if growth.count == 0 {
                continue;
            }
            let hex = if growth.tiles.is_empty() {
                match start {
                    Start::BesideWaterEnd => board
                        .beside_unused_end(&ends, &mut used_ends)
                        .unwrap_or_else(|| board.any_free()),
                    Start::ApartFromOwnKind => board.free_apart_from(growth.kind),
                }
            } else {
                board
                    .next_to(growth, false)
                    .unwrap_or_else(|| board.any_free())
            };
            board.take(hex, growth.kind);
            growth.tiles.push(hex);
            growth.count -= 1;
        }
    }
}

impl Board {
    /// The hexes at the end of a water line, in hex order: a water-line hex
    /// with at most one water-line neighbour.
    fn water_line_ends(&self) -> Vec<Hex> {
        let is_water_line = |hex: Hex| {
            self.owned.get(&hex).is_some_and(
                |kind| matches!(rules(*kind).role, Role::Line(line) if line.family.is_water()),
            )
        };
        self.owned
            .keys()
            .copied()
            .filter(|hex| is_water_line(*hex))
            .filter(|hex| {
                hex.neighbours()
                    .into_iter()
                    .filter(|beside| is_water_line(*beside))
                    .count()
                    <= 1
            })
            .collect()
    }

    /// A free hex beside the first end that no kind has started at and that has
    /// one; the end is marked used.
    fn beside_unused_end(&mut self, ends: &[Hex], used: &mut BTreeSet<Hex>) -> Option<Hex> {
        for end in ends {
            if used.contains(end) {
                continue;
            }
            let beside: Vec<Hex> = end
                .neighbours()
                .into_iter()
                .filter(|hex| self.free.contains(hex))
                .collect();
            if beside.is_empty() {
                continue;
            }
            used.insert(*end);
            return Some(beside[self.random.below(beside.len())]);
        }
        None
    }

    /// A random free hex that touches no hex of `kind`; any free hex when there is none.
    fn free_apart_from(&mut self, kind: TileKind) -> Hex {
        let apart: Vec<Hex> = self
            .free
            .iter()
            .copied()
            .filter(|hex| {
                !hex.neighbours()
                    .iter()
                    .any(|beside| self.owned.get(beside) == Some(&kind))
            })
            .collect();
        if apart.is_empty() {
            self.any_free()
        } else {
            apart[self.random.below(apart.len())]
        }
    }

    /// The free hex the next hex of `growth` goes on: one next to its own
    /// hexes, the one with most of its own kind around it when the clump says
    /// so and with least otherwise. With `keep_whole`, a hex that would cut
    /// the free hexes in two is passed over when any other will do. `None`
    /// when the patch has no free hex beside it.
    pub(super) fn next_to(&mut self, growth: &Growth, keep_whole: bool) -> Option<Hex> {
        let own_neighbours = |hex: Hex| {
            hex.neighbours()
                .into_iter()
                .filter(|neighbour| self.owned.get(neighbour) == Some(&growth.kind))
                .count()
        };
        let mut candidates: BTreeSet<Hex> = growth
            .tiles
            .iter()
            .flat_map(|hex| hex.neighbours())
            .filter(|neighbour| self.free.contains(neighbour))
            .collect();
        if keep_whole {
            let whole: BTreeSet<Hex> = candidates
                .iter()
                .copied()
                .filter(|hex| !self.would_cut(*hex))
                .collect();
            if !whole.is_empty() {
                candidates = whole;
            }
        }
        if candidates.is_empty() {
            return None;
        }
        let scored: Vec<(Hex, usize)> = candidates
            .into_iter()
            .map(|hex| (hex, own_neighbours(hex)))
            .collect();
        let most = self.random.unit() < growth.clump;
        let wanted = if most {
            scored.iter().map(|(_, score)| *score).max()
        } else {
            scored.iter().map(|(_, score)| *score).min()
        }
        .expect("there are candidates");
        let tied: Vec<Hex> = scored
            .iter()
            .filter(|(_, score)| *score == wanted)
            .map(|(hex, _)| *hex)
            .collect();
        Some(tied[self.random.below(tied.len())])
    }

    /// Whether taking the free hex `hex` could cut the free hexes round it in
    /// two: they do not make one run of the six round it. It can say yes
    /// when they are joined by a way round, never no when they are not.
    pub(super) fn would_cut(&self, hex: Hex) -> bool {
        let beside: [bool; 6] =
            std::array::from_fn(|direction| self.free.contains(&hex.neighbour(direction)));
        let runs = (0..6)
            .filter(|direction| beside[*direction] && !beside[(*direction + 5) % 6])
            .count();
        runs >= 2
    }
}
