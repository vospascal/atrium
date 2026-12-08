//! Lines are laid as chains: a walk over the free hexes, a tile at a time.
//!
//! A walk starts at a random free hex that touches no line hex and goes on
//! from its head to a free neighbour that touches no line of the same family
//! but the head, so that lines make no triangles and do not merge. A straight
//! kind keeps its heading with chance 0.85 and otherwise turns one step; a
//! winding one takes straight on, a step left and a step right alike. When
//! the head cannot go on the walk carries on from its other end, and when
//! neither can, a new walk starts. When no hex is left that touches no line,
//! the condition is relaxed rather than the walk failed.

use std::collections::VecDeque;

use crate::hex::Hex;
use crate::kinds::{rules, LineFamily, Role, TileKind};

use super::Board;

/// The chance that a straight kind keeps its heading at a step.
const KEEP_HEADING: f64 = 0.85;

/// A line kind to lay.
pub(super) struct Line {
    pub(super) kind: TileKind,
    pub(super) count: usize,
    pub(super) family: LineFamily,
    pub(super) straight: bool,
}

/// The hexes of one walk, from one end to the other.
struct Walk {
    tiles: VecDeque<Hex>,
}

impl Walk {
    /// The hex at an end and the direction the walk runs there, outward; `None`
    /// for the heading of a walk of one hex.
    fn end(&self, back: bool) -> (Hex, Option<usize>) {
        let (head, inner) = if back {
            (
                self.tiles[self.tiles.len() - 1],
                self.tiles.len().checked_sub(2),
            )
        } else {
            (self.tiles[0], (self.tiles.len() > 1).then_some(1))
        };
        let heading = inner.and_then(|index| direction_between(self.tiles[index], head));
        (head, heading)
    }
}

fn direction_between(from: Hex, to: Hex) -> Option<usize> {
    (0..6).find(|direction| from.neighbour(*direction) == to)
}

/// Lays the tiles of `line` on the board, walk by walk.
pub(super) fn lay(board: &mut Board, line: &Line) {
    let mut placed = 0;
    while placed < line.count {
        let first = board.pick_start();
        board.take(first, line.kind);
        placed += 1;
        let mut walk = Walk {
            tiles: VecDeque::from([first]),
        };
        let mut at_back = true;
        let mut stuck = 0;
        while placed < line.count && stuck < 2 {
            let (head, heading) = walk.end(at_back);
            match board.next_tile(line, head, heading) {
                Some(next) => {
                    board.take(next, line.kind);
                    if at_back {
                        walk.tiles.push_back(next);
                    } else {
                        walk.tiles.push_front(next);
                    }
                    placed += 1;
                    stuck = 0;
                }
                None => {
                    stuck += 1;
                    at_back = !at_back;
                }
            }
        }
    }
}

impl Board {
    /// A random free hex that touches no line hex; any free hex when there is none.
    fn pick_start(&mut self) -> Hex {
        let apart: Vec<Hex> = self
            .free
            .iter()
            .copied()
            .filter(|hex| !hex.neighbours().iter().any(|beside| self.is_line(*beside)))
            .collect();
        if apart.is_empty() {
            self.any_free()
        } else {
            apart[self.random.below(apart.len())]
        }
    }

    fn is_line(&self, hex: Hex) -> bool {
        self.owned
            .get(&hex)
            .is_some_and(|kind| matches!(rules(*kind).role, Role::Line(_)))
    }

    /// Whether `hex` is a line of `family`.
    fn is_line_of(&self, hex: Hex, family: LineFamily) -> bool {
        self.owned.get(&hex).is_some_and(
            |kind| matches!(rules(*kind).role, Role::Line(other) if other.family.joins(family)),
        )
    }

    /// The free neighbour of `head` the walk goes on to, if there is one that
    /// touches no line of the same family but the head.
    fn next_tile(&mut self, line: &Line, head: Hex, heading: Option<usize>) -> Option<Hex> {
        let possible: Vec<usize> = (0..6)
            .filter(|direction| {
                let hex = head.neighbour(*direction);
                self.free.contains(&hex)
                    && !hex
                        .neighbours()
                        .iter()
                        .any(|beside| *beside != head && self.is_line_of(*beside, line.family))
            })
            .collect();
        if possible.is_empty() {
            return None;
        }
        let wanted = match heading {
            None => possible[self.random.below(possible.len())],
            Some(heading) => {
                let roll = self.random.unit();
                let (left, right) = ((heading + 1) % 6, (heading + 5) % 6);
                if line.straight {
                    if roll < KEEP_HEADING {
                        heading
                    } else if roll < KEEP_HEADING + (1.0 - KEEP_HEADING) / 2.0 {
                        left
                    } else {
                        right
                    }
                } else if roll < 1.0 / 3.0 {
                    heading
                } else if roll < 2.0 / 3.0 {
                    left
                } else {
                    right
                }
            }
        };
        // The possible direction nearest the wanted one; a tie is settled by chance.
        let turn = |direction: usize| {
            let difference = (direction + 6 - wanted) % 6;
            difference.min(6 - difference)
        };
        let nearest = possible.iter().map(|direction| turn(*direction)).min()?;
        let tied: Vec<usize> = possible
            .into_iter()
            .filter(|direction| turn(*direction) == nearest)
            .collect();
        Some(head.neighbour(tied[self.random.below(tied.len())]))
    }
}
