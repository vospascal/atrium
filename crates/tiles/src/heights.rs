//! The height of what is seen over a piece of ground, on a grid of metres: what
//! a consumer needs to lay the top view over ground that rises.
//!
//! The samples are those the contours are traced on and the slopes are shaded
//! from (`layout::height::Relief`), so the lines and the shading of the drawing
//! lie on the ground they were made for. The grid is whole metres of the world,
//! and a piece's sides are whole metres, so two pieces that share a side hold
//! the same samples along it and no crack opens between them.

use crate::layout::Samples;
use crate::piece::Piece;

/// The height of what is seen over a piece of ground: the ground, or the water
/// where the ground is under it. Metres above the water, which stands at 0
/// everywhere, so nothing is below 0. Real heights, never exaggerated.
///
/// There is a sample every metre, on the sides of the piece too: `ACROSS`
/// columns from its west side to its east side and as many rows from its north
/// side to its south side. The sample at (`column`, `row`) is over the point
/// `column` metres east and `row` metres south of `Piece::corner`.
#[derive(Debug, Clone, PartialEq)]
pub struct Heights {
    /// Row by row from the north side; NaN where there is no height.
    samples: Vec<f32>,
}

impl Heights {
    /// How many bytes the samples hold.
    pub(crate) fn held_bytes(&self) -> usize {
        std::mem::size_of_val(self.samples.as_slice())
    }

    /// How far apart the samples are, in metres.
    pub const STEP: f64 = 1.0;
    /// How many samples there are along a side: both ends are counted.
    pub const ACROSS: usize = (Piece::SIDE / Heights::STEP) as usize + 1;

    /// The height at the sample `column` from the west side and `row` from the
    /// north side, in metres, or `None` where there is none: outside the map,
    /// and beyond the last column or row.
    ///
    /// A sample just outside the map that touches one inside it has a height,
    /// the mean of those it touches, so that a square of four samples that the
    /// rim of the map crosses has all four when one of them is inside.
    pub fn at(&self, column: usize, row: usize) -> Option<f32> {
        if column >= Heights::ACROSS || row >= Heights::ACROSS {
            return None;
        }
        let height = self.samples[row * Heights::ACROSS + column];
        (!height.is_nan()).then_some(height)
    }

    /// The heights over `piece`, read from the samples of a layout.
    pub(crate) fn over(piece: Piece, samples: &Samples) -> Heights {
        let grid = grid_of(piece, samples);
        let mut heights = Vec::with_capacity(Heights::ACROSS * Heights::ACROSS);
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                let ground =
                    grid(column, row).map_or(f64::NAN, |(across, up)| samples.grown(across, up));
                // The bed of water is under the water, which is what is seen. `max` would
                // make a height of no height, so that is asked first.
                let height = if ground.is_nan() {
                    f32::NAN
                } else {
                    ground.max(0.0) as f32
                };
                heights.push(height);
            }
        }
        Heights { samples: heights }
    }

    /// `hash` with these heights mixed in, for a piece's fingerprint.
    pub(crate) fn mixed_into(&self, hash: u64) -> u64 {
        self.samples.iter().fold(hash, |hash, height| {
            (hash ^ u64::from(height.to_bits())).wrapping_mul(0x0000_0100_0000_01b3)
        })
    }
}

/// Where the samples of a piece are in the grid of `samples`: the column and
/// row of the grid of the sample `column` metres east and `row` metres south of
/// the corner of `piece`, or `None` when the grid does not reach there. What
/// every grid of a piece (heights, water) is read through, so that they all lie
/// on the same samples.
pub(crate) fn grid_of(
    piece: Piece,
    samples: &Samples,
) -> impl Fn(usize, usize) -> Option<(usize, usize)> {
    let (east, north) = piece.corner();
    // The grid of the samples is whole metres of the world, like the corner.
    let origin = samples.point(0, 0);
    let (first_column, top_row) = (
        (east - origin.x).round() as i64,
        (north - origin.y).round() as i64,
    );
    let (columns, rows) = (samples.columns() as i64, samples.rows() as i64);
    move |column, row| {
        let (across, up) = (first_column + column as i64, top_row - row as i64);
        ((0..columns).contains(&across) && (0..rows).contains(&up))
            .then_some((across as usize, up as usize))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::laid_out;
    use crate::kinds::{rules, Role};
    use crate::point::Point;

    /// A lake, land beside it, a raised heath and a dune, laid out at seed 3.
    const MAP: &str =
        "la la pa pa he+ sa+\n la la pa pa he+ sa+\nla pa pa di pa pa\n pa pa pa di pa pa\n";

    /// Every piece the map reaches, with its heights.
    fn pieces() -> Vec<(Piece, Heights)> {
        let layout = laid_out(MAP, 3);
        let samples = &layout.relief().samples;
        let (low, high) = (
            samples.point(0, 0),
            samples.point(samples.columns() - 1, samples.rows() - 1),
        );
        let (first, last) = (Piece::at(low.x, high.y), Piece::at(high.x, low.y));
        (first.row()..=last.row())
            .flat_map(|row| {
                (first.column()..=last.column()).map(move |column| Piece::new(column, row))
            })
            .map(|piece| (piece, Heights::over(piece, samples)))
            .collect()
    }

    /// The point of the world a sample is over.
    fn point_of(piece: Piece, column: usize, row: usize) -> Point {
        let (east, north) = piece.corner();
        Point::new(east + column as f64, north - row as f64)
    }

    #[test]
    fn a_sample_inside_the_map_is_the_ground_there_or_the_water_over_it() {
        let layout = laid_out(MAP, 3);
        let (mut land, mut water, mut highest) = (0, 0, 0.0_f32);
        for (piece, heights) in pieces() {
            for row in 0..Heights::ACROSS {
                for column in 0..Heights::ACROSS {
                    let point = point_of(piece, column, row);
                    let Some(ground) = layout.surface.height(point) else {
                        continue;
                    };
                    let seen = heights.at(column, row).expect("a sample inside the map");
                    assert!(
                        (f64::from(seen) - ground.max(0.0)).abs() < 1e-4,
                        "at {point:?}: {seen} for a ground of {ground}"
                    );
                    assert!(seen >= 0.0);
                    highest = highest.max(seen);
                    let kind = layout.surface.ground(point).unwrap();
                    if matches!(rules(kind).role, Role::OpenWater(_)) {
                        // The lake's bed is under its water everywhere.
                        assert_eq!(seen, 0.0, "the lake at {point:?}");
                        water += 1;
                    } else {
                        land += 1;
                    }
                }
            }
        }
        assert!(
            land > 3000 && water > 1500,
            "{land} on land, {water} on water"
        );
        // The raised dune stands metres over the water, at its real height.
        assert!((4.0..12.0).contains(&highest), "the highest is {highest} m");
    }

    #[test]
    fn two_pieces_that_share_a_side_hold_the_same_samples_along_it() {
        let layout = laid_out(MAP, 3);
        let samples = &layout.relief().samples;
        // The map lies across the origin's column of pieces or it does not: take the piece of
        // the middle of the map and those east and south of it.
        let middle = samples.point(samples.columns() / 2, samples.rows() / 2);
        let piece = Piece::at(middle.x, middle.y);
        let here = Heights::over(piece, samples);
        let east = Heights::over(Piece::new(piece.column() + 1, piece.row()), samples);
        let south = Heights::over(Piece::new(piece.column(), piece.row() + 1), samples);
        let last = Heights::ACROSS - 1;
        let mut shared = 0;
        for along in 0..Heights::ACROSS {
            assert_eq!(here.at(last, along), east.at(0, along));
            assert_eq!(here.at(along, last), south.at(along, 0));
            shared += usize::from(here.at(last, along).is_some());
            shared += usize::from(here.at(along, last).is_some());
        }
        // With the map on one side of the piece only, nothing would have been compared.
        assert!(
            shared > 50,
            "{shared} samples with a height on the two sides"
        );
        assert_eq!(Heights::ACROSS, 129);
    }

    #[test]
    fn outside_the_map_there_is_no_height_but_one_step_past_the_rim_there_is() {
        let layout = laid_out(MAP, 3);
        let (mut outside, mut on_the_rim, mut far) = (0, 0, 0);
        for (piece, heights) in pieces() {
            for row in 0..Heights::ACROSS {
                for column in 0..Heights::ACROSS {
                    let point = point_of(piece, column, row);
                    if layout.surface.height(point).is_some() {
                        continue;
                    }
                    outside += 1;
                    let touches = (-1..=1).any(|east| {
                        (-1..=1).any(|north| {
                            let beside = point + Point::new(f64::from(east), f64::from(north));
                            layout.surface.height(beside).is_some()
                        })
                    });
                    match heights.at(column, row) {
                        Some(_) => {
                            assert!(
                                touches,
                                "a height at {point:?}, which touches no sample inside"
                            );
                            on_the_rim += 1;
                        }
                        None => {
                            assert!(!touches, "no height at {point:?}, beside the map");
                            far += 1;
                        }
                    }
                }
            }
        }
        assert!(
            outside > 0 && on_the_rim > 100 && far > 0,
            "{outside} {on_the_rim} {far}"
        );
        // Beyond the last column and row there is nothing to read.
        let (_, heights) = &pieces()[0];
        assert_eq!(heights.at(Heights::ACROSS, 0), None);
        assert_eq!(heights.at(0, Heights::ACROSS), None);
    }

    #[test]
    fn heights_that_differ_give_another_fingerprint() {
        let samples = &laid_out(MAP, 3).relief().samples;
        let level = &laid_out(
            "la la pa pa he sa\n la la pa pa he sa\nla pa pa di pa pa\n pa pa pa di pa pa\n",
            3,
        )
        .relief()
        .samples;
        let middle = samples.point(samples.columns() / 2, samples.rows() / 2);
        let piece = Piece::at(middle.x, middle.y);
        let (raised, flat) = (Heights::over(piece, samples), Heights::over(piece, level));
        assert_ne!(raised, flat);
        assert_ne!(raised.mixed_into(7), flat.mixed_into(7));
        assert_eq!(raised.mixed_into(7), raised.clone().mixed_into(7));
    }
}
