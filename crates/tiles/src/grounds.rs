//! The kind of ground under each sample of a piece: what a consumer needs to
//! know what grows where (grass on a pasture, heather on a heath), on the same
//! grid of metres as the heights.
//!
//! It is the layout's own answer (`Surface::ground`), the one the heights and
//! the fills of the drawing are made from, so a plant a consumer puts on a
//! pasture stands on what the drawing shows as pasture. With it, on a crop,
//! how far each sample is from the nearest tramline of its field
//! (`layout/fields.rs`), so a consumer leaves the wheel tracks bare.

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
    /// How far each sample is from the middle of the nearest tramline, signed, in steps of `TRAMLINE_STEP`
    /// metres from `-TRAMLINE_TOLD` (0 to 250), `NO_FIELD` for a sample in no field; empty for a piece with
    /// no crop.
    tramlines: Vec<u8>,
    /// Whether each sample is in a harvested field; empty for a piece with no crop.
    harvested: Vec<bool>,
    /// Whether each sample is in a pool of a bog or damp ground (water the generator gives no depth); empty for a
    /// piece no pool reaches.
    pooled: Vec<bool>,
}

/// The step a sample's distance to a tramline is held in, in metres: from `-TRAMLINE_TOLD` to `TRAMLINE_TOLD`
/// in 250 steps.
const TRAMLINE_STEP: f64 = 2.0 * Grounds::TRAMLINE_TOLD / 250.0;
const NO_FIELD: u8 = u8::MAX;

impl Grounds {
    /// How many samples there are along a side: both ends are counted.
    pub const ACROSS: usize = Heights::ACROSS;
    /// How far from a tramline's middle a distance is told, in metres: past it, only that it is far.
    pub const TRAMLINE_TOLD: f64 = crate::layout::TRAMLINE_TOLD;

    /// How far the sample `column` from the west side and `row` from the north side is from the middle of
    /// the nearest tramline of its field, in metres, signed (below 0 on one side of it) and up to
    /// `TRAMLINE_TOLD` either way; `None` where it is in no field of a crop (a corner too small for
    /// tramlines is in none). Signed so that it runs straight through the middle, and a consumer can
    /// interpolate it between samples without rounding off the wheel tracks.
    pub fn tramline(&self, column: usize, row: usize) -> Option<f64> {
        if column >= Grounds::ACROSS || row >= Grounds::ACROSS {
            return None;
        }
        let step = *self.tramlines.get(row * Grounds::ACROSS + column)?;
        (step != NO_FIELD).then(|| f64::from(step) * TRAMLINE_STEP - Grounds::TRAMLINE_TOLD)
    }

    /// Whether the sample `column` from the west side and `row` from the north side is in a harvested field
    /// of a crop: stubble, its straw rolled into bales (`LandmarkKind::RoundBale`). Only a field with
    /// tramlines is harvested, as only a field a track reaches is worked.
    pub fn harvested(&self, column: usize, row: usize) -> bool {
        column < Grounds::ACROSS
            && row < Grounds::ACROSS
            && self
                .harvested
                .get(row * Grounds::ACROSS + column)
                .copied()
                .unwrap_or(false)
    }

    /// Whether the sample `column` from the west side and `row` from the north side is in a pool of a bog or of
    /// damp ground: the drawing's water, which the water's field does not hold (it has no depth), so a consumer
    /// that grows plants where there is no water asks here too.
    pub fn in_a_pool(&self, column: usize, row: usize) -> bool {
        column < Grounds::ACROSS
            && row < Grounds::ACROSS
            && self
                .pooled
                .get(row * Grounds::ACROSS + column)
                .copied()
                .unwrap_or(false)
    }

    /// The ground at the sample `column` from the west side and `row` from the
    /// north side, or `None` outside the map and beyond the last column or row.
    pub fn at(&self, column: usize, row: usize) -> Option<TileKind> {
        if column >= Grounds::ACROSS || row >= Grounds::ACROSS {
            return None;
        }
        self.kinds[row * Grounds::ACROSS + column]
    }

    /// Whether a crop grows under any sample: then the tramlines are noted, which are of the field
    /// as its paths cut it.
    pub(crate) fn has_crop(&self) -> bool {
        self.kinds.contains(&Some(TileKind::Crop))
    }

    /// Whether the ground under every sample is what it is in `other`.
    pub(crate) fn same_kinds(&self, other: &Grounds) -> bool {
        self.kinds == other.kinds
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
        let (tramlines, harvested) = if kinds.contains(&Some(TileKind::Crop)) {
            let fields = layout.fields();
            kinds
                .iter()
                .enumerate()
                .map(|(sample, kind)| {
                    let (column, row) = (sample % Grounds::ACROSS, sample / Grounds::ACROSS);
                    let point = Point::new(
                        east + column as f64 * Heights::STEP,
                        north - row as f64 * Heights::STEP,
                    );
                    let distance = (*kind == Some(TileKind::Crop))
                        .then(|| fields.tramline(point))
                        .flatten();
                    let step = distance.map_or(NO_FIELD, |distance| {
                        ((distance + Grounds::TRAMLINE_TOLD) / TRAMLINE_STEP)
                            .round()
                            .clamp(0.0, 250.0) as u8
                    });
                    (step, distance.is_some() && fields.harvested(point))
                })
                .unzip()
        } else {
            (Vec::new(), Vec::new())
        };
        let side = (Grounds::ACROSS - 1) as f64 * Heights::STEP;
        let near: Vec<_> = layout
            .pools
            .iter()
            .filter(|pool| {
                let reach = pool.reach();
                pool.centre.x + reach >= east
                    && pool.centre.x - reach <= east + side
                    && pool.centre.y - reach <= north
                    && pool.centre.y + reach >= north - side
            })
            .collect();
        let pooled = if near.is_empty() {
            Vec::new()
        } else {
            (0..Grounds::ACROSS * Grounds::ACROSS)
                .map(|sample| {
                    let (column, row) = (sample % Grounds::ACROSS, sample / Grounds::ACROSS);
                    let point = Point::new(
                        east + column as f64 * Heights::STEP,
                        north - row as f64 * Heights::STEP,
                    );
                    near.iter().any(|pool| pool.contains(point))
                })
                .collect()
        };
        Grounds {
            kinds,
            tramlines,
            harvested,
            pooled,
        }
    }

    /// How many bytes the samples hold.
    pub(crate) fn held_bytes(&self) -> usize {
        std::mem::size_of_val(self.kinds.as_slice())
            + self.tramlines.len()
            + self.harvested.len()
            + self.pooled.len()
    }

    /// `hash` with these grounds mixed in, for a piece's fingerprint.
    pub(crate) fn mixed_into(&self, hash: u64) -> u64 {
        let hash = self.kinds.iter().fold(hash, |hash, kind| {
            let number = kind.map_or(0, |kind| kind as u64 + 1);
            (hash ^ number).wrapping_mul(0x0000_0100_0000_01b3)
        });
        let hash = self.tramlines.iter().fold(hash, |hash, step| {
            (hash ^ u64::from(*step)).wrapping_mul(0x0000_0100_0000_01b3)
        });
        let hash = self.harvested.iter().fold(hash, |hash, harvested| {
            (hash ^ u64::from(*harvested)).wrapping_mul(0x0000_0100_0000_01b3)
        });
        self.pooled.iter().fold(hash, |hash, pooled| {
            (hash ^ u64::from(*pooled)).wrapping_mul(0x0000_0100_0000_01b3)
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
