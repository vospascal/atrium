//! Spot heights: a dot and a number at the top of each hill.
//!
//! The highest sample of the 1 m grid inside an innermost ring that is a
//! hilltop (its ticks point outward), when the ring encloses at least
//! `MIN_AREA` and the top stands out of its surroundings. They are taken
//! highest first and one that is within `MIN_SEPARATION` of one already taken
//! is left out, so a rough dune field has a number on its summits and not on
//! every bump.
//!
//! A top stands out when it is at least a metre above the mean of the ground
//! 25 m away from it all round, and also a third of a metre above that 10 m
//! away (`SURROUNDINGS`, `is_prominent`). The first is a hill's prominence; the
//! second tells a hill from a plateau: a patch of flat heath stands a metre
//! over the pasture and the lake 25 m from it, and its 5 cm bump is no hill,
//! but the ground 10 m round it is as high as it is.

use crate::layout::Samples;
use crate::point::Point;

use super::line_walk::{area, bounds};

/// A ring smaller than this has no spot height, in square metres.
pub(super) const MIN_AREA: f64 = 40.0;
/// No two spot heights are closer than this, in metres.
pub(super) const MIN_SEPARATION: f64 = 45.0;

/// How far from the top the surface is sampled, in metres, and how much the
/// top must stand above the mean of it there, in metres: the first is the
/// prominence of a hill, the second tells a hill from a plateau.
pub(super) const SURROUNDINGS: [(f64, f64); 2] = [(25.0, 1.0), (10.0, 0.3)];
/// The directions the surface is sampled in, evenly round the compass.
pub(super) const DIRECTIONS: usize = 8;
/// Fewer than this many of those that are on the map and the top is not judged
/// prominent: a top by the rim has no surroundings to stand out of.
pub(super) const LEAST_AROUND: usize = 3;

/// The top of a hill: a grid point and its height in metres above the water.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Spot {
    pub(super) point: Point,
    pub(super) height: f64,
}

/// The surface `distance` metres from `point` in each of the `DIRECTIONS`
/// directions, starting east and going counter-clockwise, `None` where that is
/// off the map.
pub(super) fn heights_around(
    point: Point,
    distance: f64,
    height: impl Fn(Point) -> Option<f64>,
) -> [Option<f64>; DIRECTIONS] {
    std::array::from_fn(|direction| {
        let angle = direction as f64 / DIRECTIONS as f64 * std::f64::consts::TAU;
        height(point + Point::new(angle.cos(), angle.sin()) * distance)
    })
}

/// Whether a top of `top` metres stands `rise` above the mean of the heights
/// `around` it, those that are known. With fewer than `LEAST_AROUND` known
/// there is nothing to judge it by and it does not.
pub(super) fn stands_out(top: f64, around: &[Option<f64>], rise: f64) -> bool {
    let known: Vec<f64> = around.iter().flatten().copied().collect();
    if known.len() < LEAST_AROUND {
        return false;
    }
    let mean = known.iter().sum::<f64>() / known.len() as f64;
    top - mean >= rise
}

/// Whether the top at `point`, `top` metres high, is a hill: it stands out of
/// the surface round it at each of the `SURROUNDINGS`.
pub(super) fn is_prominent(top: f64, point: Point, height: impl Fn(Point) -> Option<f64>) -> bool {
    SURROUNDINGS
        .iter()
        .all(|(distance, rise)| stands_out(top, &heights_around(point, *distance, &height), *rise))
}

/// The highest sample inside `ring`, if it encloses `MIN_AREA` and has a
/// sample at all. Ties go to the one most south and west, so the answer does
/// not depend on how the grid is walked.
pub(super) fn top_of(ring: &[Point], samples: &Samples) -> Option<Spot> {
    if area(ring) < MIN_AREA {
        return None;
    }
    let (low, high) = bounds(ring);
    let enclosed = vec![ring.to_vec()];
    let mut best: Option<Spot> = None;
    for row in samples.rows_within(low.y, high.y) {
        for column in samples.columns_within(low.x, high.x) {
            if !samples.is_inside(column, row) {
                continue;
            }
            let point = samples.point(column, row);
            let height = samples.grown(column, row);
            if best.is_some_and(|spot| spot.height >= height) || !point.inside(&enclosed) {
                continue;
            }
            best = Some(Spot { point, height });
        }
    }
    best
}

/// The spot heights to draw out of the tops of the hills: highest first, none
/// within `MIN_SEPARATION` of one taken. Equal heights go to the one more
/// south and west.
pub(super) fn choose(mut tops: Vec<Spot>) -> Vec<Spot> {
    tops.sort_by(|first, second| {
        second
            .height
            .total_cmp(&first.height)
            .then(first.point.x.total_cmp(&second.point.x))
            .then(first.point.y.total_cmp(&second.point.y))
    });
    let mut chosen: Vec<Spot> = Vec::new();
    for top in tops {
        if chosen
            .iter()
            .all(|taken| taken.point.distance(top.point) >= MIN_SEPARATION)
        {
            chosen.push(top);
        }
    }
    chosen
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_highest_are_taken_first_and_none_within_45_m_of_one_taken_and_a_tie_goes_south_west() {
        let spot = |x: f64, y: f64, height: f64| Spot {
            point: Point::new(x, y),
            height,
        };
        let chosen = choose(vec![
            spot(0.0, 0.0, 3.0),
            spot(30.0, 0.0, 9.0),
            spot(60.0, 0.0, 8.0),
            spot(100.0, 0.0, 8.0),
            spot(100.0, 40.0, 8.0),
            spot(75.0, 0.0, 1.0),
        ]);
        // 9 at x = 30 first; 8 at x = 60 is 30 m from it, out; 8 at x = 100 is
        // 70 m from it, in; 8 at (100, 40) is 40 m from that, out; 3 at x = 0
        // is 30 m from the first, out; 1 at x = 75 is 25 m from (100, 0), out.
        assert_eq!(
            chosen.iter().map(|taken| taken.point.x).collect::<Vec<_>>(),
            [30.0, 100.0]
        );
        assert_eq!(chosen[1].point.y, 0.0);
        // Exactly 45 m apart is allowed.
        assert_eq!(
            choose(vec![spot(0.0, 0.0, 2.0), spot(45.0, 0.0, 1.0)]).len(),
            2
        );
        assert!(choose(Vec::new()).is_empty());
    }

    #[test]
    fn the_surroundings_are_eight_heights_out_from_east_round_to_the_north_east() {
        // A surface that is its own x plus ten times its y: the direction is in the number.
        let around = heights_around(Point::new(100.0, 200.0), 25.0, |point| {
            Some(point.x + 10.0 * point.y)
        });
        let base = 100.0 + 2000.0;
        let diagonal = 25.0 * std::f64::consts::FRAC_1_SQRT_2;
        let wanted = [
            base + 25.0,
            base + diagonal + 10.0 * diagonal,
            base + 10.0 * 25.0,
            base - diagonal + 10.0 * diagonal,
            base - 25.0,
            base - diagonal - 10.0 * diagonal,
            base - 10.0 * 25.0,
            base + diagonal - 10.0 * diagonal,
        ];
        for (found, wanted) in around.iter().zip(wanted) {
            assert!((found.unwrap() - wanted).abs() < 1e-9);
        }
        // Off the map is left out.
        let east_only = heights_around(Point::new(0.0, 0.0), 25.0, |point| {
            (point.x > 20.0 && point.y.abs() < 1.0).then_some(3.0)
        });
        assert_eq!(east_only.iter().flatten().count(), 1);
        assert_eq!(east_only[0], Some(3.0));
    }

    #[test]
    fn a_top_needs_to_stand_a_metre_above_the_mean_of_what_is_round_it() {
        let ring = |heights: [f64; 8]| heights.map(Some);
        // Round it all 5 m: a top of 6 m is exactly 1 m up, and is prominent.
        assert!(stands_out(6.0, &ring([5.0; 8]), 1.0));
        assert!(!stands_out(5.99, &ring([5.0; 8]), 1.0));
        // The mean is what counts, not the highest or lowest: 4 at four and 6 at four makes 5.
        assert!(stands_out(
            6.0,
            &ring([4.0, 6.0, 4.0, 6.0, 4.0, 6.0, 4.0, 6.0]),
            1.0
        ));
        // A top below its surroundings is not one.
        assert!(!stands_out(1.0, &ring([5.0; 8]), 1.0));
    }

    #[test]
    fn directions_that_are_off_the_map_are_left_out_and_fewer_than_three_left_is_no_judgement() {
        let mut around = [Some(1.0); 8];
        // Three off the map: five left, the mean of those.
        for off in [0, 1, 2] {
            around[off] = None;
        }
        assert!(stands_out(2.0, &around, 1.0));
        // Six off: two left, which is too few even for a top far above them.
        for off in [3, 4, 5] {
            around[off] = None;
        }
        assert!(!stands_out(100.0, &around, 1.0));
        // Exactly three left is enough.
        around[3] = Some(1.0);
        assert!(stands_out(100.0, &around, 1.0));
        assert!(!stands_out(100.0, &[None; 8], 1.0));
        // A missing height is left out and not taken for 0: round it all 5 m but
        // one that is off the map, a top of 5.9 is not a metre up.
        let mut mostly = [Some(5.0); 8];
        mostly[3] = None;
        assert!(!stands_out(5.9, &mostly, 1.0));
    }

    #[test]
    fn a_cone_is_a_hill_and_a_bump_on_a_plateau_is_not_even_when_the_plateau_is_high() {
        // A cone 12 m high: 25 m out it is 0, 10 m out it is 6 m.
        let cone = |point: Point| Some((12.0 - 0.6 * point.length()).max(0.0));
        assert!(is_prominent(12.0, Point::new(0.0, 0.0), cone));
        // A patch of flat ground 25 m across that stands 2 m over what is round
        // it, with a 5 cm bump in the middle: 25 m out is low, 10 m out is as high.
        let plateau = |point: Point| {
            Some(if point.length() < 15.0 {
                2.0 + 0.05 * (1.0 - point.length() / 15.0)
            } else {
                0.5
            })
        };
        let top = plateau(Point::new(0.0, 0.0)).unwrap();
        assert!(stands_out(
            top,
            &heights_around(Point::new(0.0, 0.0), 25.0, plateau),
            1.0
        ));
        assert!(!is_prominent(top, Point::new(0.0, 0.0), plateau));
        // A flat summit 24 m across with a drop of 9 m round it is a plateau too: 10 m out it is as high as the top.
        assert!(!is_prominent(14.4, Point::new(0.0, 0.0), |point: Point| {
            Some(if point.length() < 12.0 { 14.3 } else { 5.0 })
        }));
    }
}
