//! Smoothing a grown border: a river bank, a coast, a wood edge.
//!
//! A free chain runs through the doors of its hexes, and where it does not run
//! along one of the three hex axes it is a staircase: flat for a few tiles and
//! then a whole tile to the side. This takes the staircase out at the scale of
//! a few tiles, and leaves what is bigger than that, the bends of a river and
//! the outline of a lake.
//!
//! The chain is cut into points an even `STEP` apart, and each is moved to a
//! Gaussian mean of the points round it, taking the shrinking out of that mean
//! (see `average`). The chain's ends do not move: past an end the chain is
//! mirrored through the end point, so a straight chain stays straight and the
//! end is its own mean. How far a point may move is bounded (`BOUND`) and
//! grows from nothing at an end over `TAPER` metres, and likewise from nothing
//! at each *pin*, a point on the chain that something else ends on (the mouth
//! of a creek) and must keep touching.
//!
//! This only says where the points *want* to go; whether they may go there,
//! with other chains, lines and ponds about, is for `settle`.

use crate::point::{smoothstep, Point};

/// About how far apart the points are that the chain is cut into, in metres.
pub(super) const STEP: f64 = 3.0;

/// The standard deviation of the Gaussian mean, in metres: a step of one row
/// every three tiles has a period of 88 m, and the mean, less its shrinking,
/// keeps 19 % of that, 70 % of a wavelength of 150 m and 97 % of one of 300 m.
const SIGMA: f64 = 30.0;

/// A closed chain is smoothed with at most this part of its length as the
/// deviation, so that a ring of one hex is not shrunk to a point.
const CLOSED_FRACTION: f64 = 0.07;

/// The farthest a point moves, in metres: a step of one row is 25.5 m, so its
/// corners are 12.7 m off the slope through them, and 11 m turns that into a
/// ramp; it is less than the 14.7 m from a hex's edge to its centre, so a
/// smoothed border never leaves the band of the hex edges it ran along.
pub(super) const BOUND: f64 = 11.0;

/// How far from an end the smoothing grows from nothing to all of it, in metres.
const TAPER: f64 = 30.0;

/// A chain cut into even steps, and where each point wants to go.
#[derive(Debug)]
pub(super) struct Smoothed {
    /// The points of the chain, evenly spaced; an open chain starts and ends
    /// on the chain's ends, a closed one does not repeat its first point.
    pub(super) points: Vec<Point>,
    /// How far each point moves at full strength.
    pub(super) moves: Vec<Point>,
}

/// `dense`, a chain's points before the warp, cut into even steps with each
/// point's move. `pins` are distances along `dense` where the moves are nothing.
pub(super) fn smooth(dense: &[Point], closed: bool, pins: &[f64]) -> Smoothed {
    let points = evenly(dense, closed, STEP);
    let count = points.len();
    if count < 3 {
        return Smoothed {
            moves: vec![Point::default(); count],
            points,
        };
    }
    let length = length_of(&points, closed);
    let spacing = length / if closed { count } else { count - 1 } as f64;
    let sigma = if closed {
        SIGMA.min(CLOSED_FRACTION * length)
    } else {
        SIGMA
    };
    let mean = average(&points, closed, sigma, spacing);
    let moves = (0..count)
        .map(|index| {
            let wanted = mean[index] - points[index];
            let along = index as f64 * spacing;
            let from_pin = pins
                .iter()
                .map(|pin| (along - pin).abs())
                .fold(f64::INFINITY, f64::min);
            let from_end = if closed {
                f64::INFINITY
            } else {
                along.min(length - along)
            };
            let reach = smoothstep(0.0, TAPER, from_pin.min(from_end));
            bounded(wanted) * reach
        })
        .collect();
    Smoothed { points, moves }
}

/// The length of a polyline, a ring's last point joined to its first.
fn length_of(points: &[Point], closed: bool) -> f64 {
    let open: f64 = points
        .windows(2)
        .map(|pair| pair[0].distance(pair[1]))
        .sum();
    if closed && points.len() > 1 {
        open + points[points.len() - 1].distance(points[0])
    } else {
        open
    }
}

/// `points` cut into pieces of an even length of about `step`: an open chain
/// starts and ends on its own ends, a closed one does not repeat its first
/// point.
pub(super) fn evenly(points: &[Point], closed: bool, step: f64) -> Vec<Point> {
    if points.len() < 2 {
        return points.to_vec();
    }
    let mut ring = points.to_vec();
    if closed {
        ring.push(points[0]);
    }
    let length = length_of(&ring, false);
    if length == 0.0 {
        return vec![points[0]];
    }
    let pieces = ((length / step).round() as usize).max(if closed { 3 } else { 1 });
    let mut cut = Vec::with_capacity(pieces + 1);
    let mut at = 0;
    let mut before = 0.0;
    for piece in 0..pieces {
        let wanted = length * piece as f64 / pieces as f64;
        loop {
            let segment = ring[at].distance(ring[at + 1]);
            if before + segment >= wanted || at + 2 >= ring.len() {
                let along = if segment == 0.0 {
                    0.0
                } else {
                    ((wanted - before) / segment).clamp(0.0, 1.0)
                };
                cut.push(ring[at] + (ring[at + 1] - ring[at]) * along);
                break;
            }
            before += segment;
            at += 1;
        }
    }
    if !closed {
        cut.push(points[points.len() - 1]);
    }
    cut
}

/// The point `index` of a series, which past either end of an open series is
/// mirrored through that end point (so that a straight series goes on
/// straight and an end is the mean of its own surroundings), and which a
/// closed series wraps round.
fn at(series: &[Point], index: isize, closed: bool) -> Point {
    let count = series.len() as isize;
    if closed {
        return series[index.rem_euclid(count) as usize];
    }
    if index < 0 {
        series[0] * 2.0 - at(series, -index, false)
    } else if index >= count {
        series[series.len() - 1] * 2.0 - at(series, 2 * (count - 1) - index, false)
    } else {
        series[index as usize]
    }
}

/// A Gaussian mean of every point's surroundings.
fn gaussian(series: &[Point], closed: bool, sigma: f64, spacing: f64) -> Vec<Point> {
    let radius = (3.0 * sigma / spacing).ceil() as isize;
    let weights: Vec<f64> = (-radius..=radius)
        .map(|offset| {
            let distance = offset as f64 * spacing;
            (-distance * distance / (2.0 * sigma * sigma)).exp()
        })
        .collect();
    let total: f64 = weights.iter().sum();
    (0..series.len() as isize)
        .map(|index| {
            let mut sum = Point::default();
            for (offset, weight) in (-radius..=radius).zip(&weights) {
                sum = sum + at(series, index + offset, closed) * *weight;
            }
            sum * (1.0 / total)
        })
        .collect()
}

/// The Gaussian mean, less its shrinking. The mean pulls a bend in, by about
/// `sigma^2 / 2` over the radius of the bend, and a mean of the mean does so
/// twice as hard, so twice the one less the other gives back that part and
/// leaves a wavelength of about 300 m or more as it was (97 %), where the mean
/// alone keeps 82 % of it.
fn average(series: &[Point], closed: bool, sigma: f64, spacing: f64) -> Vec<Point> {
    let once = gaussian(series, closed, sigma, spacing);
    let twice = gaussian(&once, closed, sigma, spacing);
    once.iter()
        .zip(&twice)
        .map(|(once, twice)| *once * 2.0 - *twice)
        .collect()
}

/// `wanted` held to `BOUND`: as long as it is while it is much shorter, and
/// leaning smoothly on the bound when it is longer, with no corner.
fn bounded(wanted: Point) -> Point {
    let size = wanted.length();
    if size == 0.0 {
        return wanted;
    }
    let fourth = |value: f64| value * value * value * value;
    wanted * (BOUND / (fourth(size) + fourth(BOUND)).powf(0.25))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(points: &[(f64, f64)]) -> Vec<Point> {
        points.iter().map(|(x, y)| Point::new(*x, *y)).collect()
    }

    #[test]
    fn a_chain_is_cut_into_even_steps_that_start_and_end_on_its_ends() {
        let cut = evenly(&line(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)]), false, 3.0);
        assert_eq!(cut[0], Point::new(0.0, 0.0));
        assert_eq!(*cut.last().unwrap(), Point::new(10.0, 10.0));
        let steps: Vec<f64> = cut
            .windows(2)
            .map(|pair| pair[0].distance(pair[1]))
            .collect();
        assert!(
            steps.iter().all(|step| *step > 2.0 && *step < 3.6),
            "{steps:?}"
        );
    }

    #[test]
    fn a_closed_chain_is_cut_without_repeating_its_first_point() {
        let square = line(&[(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)]);
        let cut = evenly(&square, true, 3.0);
        assert_eq!(cut[0], square[0]);
        assert_eq!(cut.iter().filter(|point| **point == square[0]).count(), 1);
        assert_eq!(cut.len(), 27);
    }

    #[test]
    fn a_straight_chain_does_not_move_wherever_its_ends_are() {
        let straight: Vec<Point> = (0..40)
            .map(|index| Point::new(f64::from(index) * 2.5, f64::from(index) * 1.3))
            .collect();
        let smoothed = smooth(&straight, false, &[]);
        for movement in &smoothed.moves {
            assert!(movement.length() < 1e-9, "{movement:?}");
        }
    }

    #[test]
    fn the_ends_of_a_chain_do_not_move_and_the_move_grows_over_the_taper() {
        let steps: Vec<Point> = (0..30)
            .flat_map(|index| {
                let x = f64::from(index) * 25.0;
                let y = f64::from(index / 3) * 25.5;
                [Point::new(x, y), Point::new(x + 12.0, y)]
            })
            .collect();
        let smoothed = smooth(&steps, false, &[]);
        assert_eq!(smoothed.moves[0], Point::default());
        assert!(smoothed.moves.last().unwrap().length() < 1e-9);
        let at = |distance: f64| smoothed.moves[(distance / STEP) as usize].length();
        assert!(at(6.0) < at(30.0) + 1e-9 || at(6.0) < 1.0);
        assert!(smoothed
            .moves
            .iter()
            .all(|movement| movement.length() < BOUND));
    }

    #[test]
    fn a_staircase_becomes_a_slope() {
        // One row (25.5 m) every three tiles (88.3 m), doors on its steps.
        let mut stairs = Vec::new();
        for step in 0..12 {
            let x = f64::from(step) * 88.3;
            let y = f64::from(step) * 25.5;
            stairs.push(Point::new(x, y));
            stairs.push(Point::new(x + 88.3, y));
        }
        let smoothed = smooth(&stairs, false, &[]);
        // The steps hang below the slope through their upper corners by half a row.
        let slope = 25.5 / 88.3;
        let off =
            |point: Point| (point.y - point.x * slope + 12.75).abs() / (1.0 + slope * slope).sqrt();
        let middle = smoothed.points.len() / 2;
        let moved = |index: usize| smoothed.points[index] + smoothed.moves[index];
        let worst = (middle - 20..middle + 20)
            .map(|index| off(moved(index)))
            .fold(0.0, f64::max);
        let before = (middle - 20..middle + 20)
            .map(|index| off(smoothed.points[index]))
            .fold(0.0, f64::max);
        assert!(before > 10.0, "{before}");
        assert!(worst < 5.0, "{worst}");
    }

    #[test]
    fn a_closed_ring_of_one_hex_keeps_its_size() {
        let ring: Vec<Point> = (0..6)
            .map(|index| {
                let angle = std::f64::consts::TAU * f64::from(index) / 6.0;
                Point::new(angle.cos(), angle.sin()) * 14.7
            })
            .collect();
        let smoothed = smooth(&ring, true, &[]);
        for (point, movement) in smoothed.points.iter().zip(&smoothed.moves) {
            let radius = (*point + *movement).length();
            assert!(radius > 13.0, "{radius}");
        }
    }

    #[test]
    fn a_move_is_never_more_than_the_bound_and_is_not_cut_short_when_small() {
        assert!(bounded(Point::new(300.0, 0.0)).length() < BOUND);
        assert!(bounded(Point::new(300.0, 0.0)).length() > 0.99 * BOUND);
        assert!(bounded(Point::new(3.0, 4.0)).length() > 4.9);
    }
}
