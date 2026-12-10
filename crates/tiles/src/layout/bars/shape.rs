//! The outline of one bar: long along the flow, rounded where the water meets it and drawn out
//! to a point downstream.

use std::f64::consts::PI;

use crate::point::Point;

/// How many points each side of the outline has.
const STEPS: usize = 24;

/// How wide the bar is at `along` (0 at its upstream nose, 1 at its downstream tip), as a share of
/// its widest: a square root at the nose, which is round, and a fall to nothing at the tip, which is
/// drawn out. The widest is a little over a quarter of the way down.
fn breadth(along: f64) -> f64 {
    // x^0.5 (1 - x)^1.2 has its top at x = 0.5 / 1.7, of 0.357.
    let top = 0.357;
    along.sqrt() * (1.0 - along).powf(1.2) / top
}

/// The ring of a bar whose nose is at `nose`, going on `length` metres along the unit vector
/// `flow`, `width` metres across at its widest, with its middle line bent sideways by `bend` metres
/// at most (positive to the left of the flow). The ring is walked counter-clockwise.
pub(super) fn outline(nose: Point, flow: Point, length: f64, width: f64, bend: f64) -> Vec<Point> {
    let left = Point::new(-flow.y, flow.x);
    // Samples are closer together at both ends, where the outline turns.
    let at = |step: usize| {
        let along = (1.0 - (PI * step as f64 / STEPS as f64).cos()) / 2.0;
        let middle = bend * (PI * along).sin();
        let half = width / 2.0 * breadth(along);
        (nose + flow * (along * length), middle, half)
    };
    let mut ring = Vec::with_capacity(2 * STEPS);
    // Down the right side, nose to tip, then up the left side.
    for step in 0..=STEPS {
        let (centre, middle, half) = at(step);
        ring.push(centre + left * (middle - half));
    }
    for step in (1..STEPS).rev() {
        let (centre, middle, half) = at(step);
        ring.push(centre + left * (middle + half));
    }
    if signed_area(&ring) < 0.0 {
        ring.reverse();
    }
    ring
}

/// The area of `ring` with a sign: positive when it is walked counter-clockwise.
pub(super) fn signed_area(ring: &[Point]) -> f64 {
    let mut sum = 0.0;
    for (index, from) in ring.iter().enumerate() {
        let to = ring[(index + 1) % ring.len()];
        sum += from.x * to.y - to.x * from.y;
    }
    sum / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bar_is_long_and_narrow_round_at_the_nose_and_pointed_at_the_tip() {
        let ring = outline(Point::new(0.0, 0.0), Point::new(1.0, 0.0), 96.0, 16.0, 0.0);
        assert!(signed_area(&ring) > 0.0);
        let (low, high) = ring.iter().fold(
            (
                Point::new(f64::INFINITY, f64::INFINITY),
                Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
            ),
            |(low, high), point| {
                (
                    Point::new(low.x.min(point.x), low.y.min(point.y)),
                    Point::new(high.x.max(point.x), high.y.max(point.y)),
                )
            },
        );
        // Six times as long as it is wide, at its widest.
        assert!((high.x - low.x - 96.0).abs() < 1e-6);
        assert!((high.y - low.y - 16.0).abs() < 0.2, "{}", high.y - low.y);
        // Widest in the upstream third, and half as wide a little way from the tip as at the nose end
        // is not: the outline falls to nothing at the tip.
        let widest = ring.iter().max_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
        assert!(widest.x > 15.0 && widest.x < 35.0, "{}", widest.x);
        let tip = ring
            .iter()
            .map(|point| point.x)
            .fold(f64::NEG_INFINITY, f64::max);
        let near_tip: Vec<_> = ring.iter().filter(|point| point.x > tip - 3.0).collect();
        assert!(near_tip.iter().all(|point| point.y.abs() < 1.5));
        // Round at the nose: it comes in on a blunt end (its first points are wide of the axis).
        let near_nose: Vec<_> = ring.iter().filter(|point| point.x < 2.0).collect();
        assert!(near_nose.iter().any(|point| point.y.abs() > 2.0));
    }

    #[test]
    fn a_bend_moves_the_middle_of_the_bar_and_not_its_ends() {
        let straight = outline(Point::new(0.0, 0.0), Point::new(1.0, 0.0), 80.0, 12.0, 0.0);
        let bent = outline(Point::new(0.0, 0.0), Point::new(1.0, 0.0), 80.0, 12.0, 6.0);
        let mean =
            |ring: &[Point]| ring.iter().map(|point| point.y).sum::<f64>() / ring.len() as f64;
        assert!(mean(&bent) - mean(&straight) > 2.0);
        let end = |ring: &[Point]| {
            ring.iter()
                .map(|point| point.x)
                .fold(f64::NEG_INFINITY, f64::max)
        };
        assert!((end(&bent) - end(&straight)).abs() < 1e-9);
    }
}
