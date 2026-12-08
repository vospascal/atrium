//! Calm land: each land kind is one compact patch wherever the board allows.
//!
//! The kinds are grown one after another, the largest first, instead of one
//! hex each in turn, so a kind is not cut up by the others growing through it.
//! The `clump` of a kind still says how ragged its patch is. Two more things
//! keep the free hexes in one piece, because what is left over when the last
//! kind comes is all that kind has:
//!
//! - a patch starts in the smallest free region that is big enough for it (the
//!   largest, if none is), on the hex of it with fewest free hexes beside it,
//!   a corner of the free ground and not its middle;
//! - a patch passes over a hex whose taking would cut the free hexes in two,
//!   when any other will do (`Board::would_cut`).
//!
//! A patch that fills the free region it is in carries on in another, so a
//! kind is two patches only where the board gives it no room for one.

use crate::hex::Hex;

use super::grow::Growth;
use super::Board;

/// Grows every kind of `kinds` to its count, the largest first; kinds of the
/// same count in the order they were given.
pub(super) fn grow(board: &mut Board, mut kinds: Vec<Growth>) {
    kinds.sort_by_key(|growth| std::cmp::Reverse(growth.count));
    for growth in &mut kinds {
        while growth.count > 0 {
            let next = if growth.tiles.is_empty() {
                None
            } else {
                board.next_to(growth, true)
            };
            let hex = next.unwrap_or_else(|| board.start_of_patch(growth.count));
            board.take(hex, growth.kind);
            growth.tiles.push(hex);
            growth.count -= 1;
        }
    }
}

impl Board {
    /// Where a patch of `count` more hexes starts. Which free region: the
    /// smallest that holds `count`, the largest if none does, the first of
    /// equals in hex order. Where in it: a hex with fewest free hexes beside
    /// it that does not cut the region, chosen by chance among equals.
    fn start_of_patch(&mut self, count: usize) -> Hex {
        let regions = self.free_regions();
        let region = regions
            .iter()
            .filter(|region| region.len() >= count)
            .min_by_key(|region| region.len())
            .or_else(|| {
                regions
                    .iter()
                    .fold(None, |best: Option<&Vec<Hex>>, region| match best {
                        Some(best) if best.len() >= region.len() => Some(best),
                        _ => Some(region),
                    })
            })
            .expect("there is a free hex");
        let free_beside = |hex: &Hex| {
            hex.neighbours()
                .iter()
                .filter(|beside| self.free.contains(beside))
                .count()
        };
        let whole: Vec<Hex> = region
            .iter()
            .copied()
            .filter(|hex| !self.would_cut(*hex))
            .collect();
        let pool = if whole.is_empty() {
            region.clone()
        } else {
            whole
        };
        let fewest = pool
            .iter()
            .map(free_beside)
            .min()
            .expect("a region has a hex");
        let corners: Vec<Hex> = pool
            .into_iter()
            .filter(|hex| free_beside(hex) == fewest)
            .collect();
        corners[self.random.below(corners.len())]
    }

    /// The connected regions of free hexes, each in hex order, in the order of their first hex.
    fn free_regions(&self) -> Vec<Vec<Hex>> {
        let mut seen = std::collections::BTreeSet::new();
        let mut regions = Vec::new();
        for start in &self.free {
            if !seen.insert(*start) {
                continue;
            }
            let mut region = vec![*start];
            let mut frontier = vec![*start];
            while let Some(hex) = frontier.pop() {
                for beside in hex.neighbours() {
                    if self.free.contains(&beside) && seen.insert(beside) {
                        region.push(beside);
                        frontier.push(beside);
                    }
                }
            }
            region.sort();
            regions.push(region);
        }
        regions
    }
}
