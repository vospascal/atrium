//! The kind of ground under each sample of a piece: what a consumer needs to
//! know what grows where (grass on a pasture, heather on a heath), on the same
//! grid of metres as the heights.
//!
//! It is the layout's own answer (`Surface::ground`), the one the heights and
//! the fills of the drawing are made from, so a plant a consumer puts on a
//! pasture stands on what the drawing shows as pasture.

use crate::heights::Heights;
use crate::kinds::TileKind;
use crate::layout::Layout;
use crate::piece::Piece;
use crate::point::Point;

/// The kind of ground under a piece, a sample every metre, on the sides of the
/// piece too: the sample at (`column`, `row`) is the ground at the point
/// `column` metres east and `row` metres south of `Piece::corner`, as
/// `Heights` has them. Water is a ground too (a lake, the sea), and a line of
/// water or a pond has the ground of its banks.
#[derive(Debug, Clone, PartialEq)]
pub struct Grounds {
    /// Row by row from the north side; `None` outside the map.
    kinds: Vec<Option<TileKind>>,
}

impl Grounds {
    /// How many samples there are along a side: both ends are counted.
    pub const ACROSS: usize = Heights::ACROSS;

    /// The ground at the sample `column` from the west side and `row` from the
    /// north side, or `None` outside the map and beyond the last column or row.
    pub fn at(&self, column: usize, row: usize) -> Option<TileKind> {
        if column >= Grounds::ACROSS || row >= Grounds::ACROSS {
            return None;
        }
        self.kinds[row * Grounds::ACROSS + column]
    }

    /// The grounds under `piece` of a layout.
    pub(crate) fn over(piece: Piece, layout: &Layout) -> Grounds {
        let (east, north) = piece.corner();
        let mut kinds = Vec::with_capacity(Grounds::ACROSS * Grounds::ACROSS);
        for row in 0..Grounds::ACROSS {
            for column in 0..Grounds::ACROSS {
                let point = Point::new(
                    east + column as f64 * Heights::STEP,
                    north - row as f64 * Heights::STEP,
                );
                kinds.push(layout.surface.ground(point));
            }
        }
        Grounds { kinds }
    }

    /// How many bytes the samples hold.
    pub(crate) fn held_bytes(&self) -> usize {
        std::mem::size_of_val(self.kinds.as_slice())
    }

    /// `hash` with these grounds mixed in, for a piece's fingerprint.
    pub(crate) fn mixed_into(&self, hash: u64) -> u64 {
        self.kinds.iter().fold(hash, |hash, kind| {
            let number = kind.map_or(0, |kind| kind as u64 + 1);
            (hash ^ number).wrapping_mul(0x0000_0100_0000_01b3)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::laid_out;

    /// A lake, land beside it, a raised heath and a dune, laid out at seed 3.
    const MAP: &str =
        "la la pa pa he+ sa+\n la la pa pa he+ sa+\nla pa pa di pa pa\n pa pa pa di pa pa\n";

    #[test]
    fn a_sample_has_the_ground_the_layout_has_at_its_point_and_none_outside_the_map() {
        let layout = laid_out(MAP, 3);
        let piece = Piece::at(60.0, -30.0);
        let grounds = Grounds::over(piece, layout);
        let (east, north) = piece.corner();
        let mut kinds = std::collections::BTreeSet::new();
        let mut outside = 0;
        for row in (0..Grounds::ACROSS).step_by(7) {
            for column in (0..Grounds::ACROSS).step_by(7) {
                let point = Point::new(east + column as f64, north - row as f64);
                assert_eq!(grounds.at(column, row), layout.surface.ground(point));
                match grounds.at(column, row) {
                    Some(kind) => {
                        kinds.insert(kind);
                    }
                    None => outside += 1,
                }
            }
        }
        assert!(kinds.contains(&TileKind::Pasture), "{kinds:?}");
        assert!(kinds.len() > 1, "more than one ground: {kinds:?}");
        assert!(outside > 0, "the piece reaches past the map");
        assert_eq!(grounds.at(Grounds::ACROSS, 0), None);
    }

    #[test]
    fn two_pieces_that_share_a_side_hold_the_same_grounds_along_it_and_a_changed_ground_a_changed_hash(
    ) {
        let layout = laid_out(MAP, 3);
        let west = Piece::at(60.0, -30.0);
        let east = Piece::new(west.column() + 1, west.row());
        let (first, second) = (Grounds::over(west, layout), Grounds::over(east, layout));
        for row in 0..Grounds::ACROSS {
            assert_eq!(first.at(Grounds::ACROSS - 1, row), second.at(0, row));
        }
        let mut other = first.clone();
        let changed = other
            .kinds
            .iter_mut()
            .find(|kind| **kind == Some(TileKind::Pasture))
            .expect("the piece has pasture");
        *changed = Some(TileKind::Heath);
        assert_ne!(first.mixed_into(7), other.mixed_into(7));
        assert_eq!(first.mixed_into(7), first.clone().mixed_into(7));
    }
}
