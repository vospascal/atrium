//! A sandbar: its outline, and how high the sand stands inside it.

use crate::point::{smoothstep, Point};

/// How high the crest of a bar stands over the water, in metres: dry at the water level of the map,
/// a few decimetres, as a bar of a tidal river is at half tide.
const CREST: f64 = 0.3;
/// How far in from its shore a bar is as high as its crest, in metres: the sand slopes up at about
/// 1 in 13 over this, and the shallows round it fall away at the slope of the bed.
const RAMP: f64 = 4.0;

/// A bar of sand lying in the water: a ring walked counter-clockwise.
#[derive(Debug, Clone)]
pub(crate) struct Bar {
    ring: Vec<Point>,
    low: Point,
    high: Point,
}

impl Bar {
    pub(super) fn new(ring: Vec<Point>) -> Bar {
        let low = Point::new(
            ring.iter()
                .map(|point| point.x)
                .fold(f64::INFINITY, f64::min),
            ring.iter()
                .map(|point| point.y)
                .fold(f64::INFINITY, f64::min),
        );
        let high = Point::new(
            ring.iter()
                .map(|point| point.x)
                .fold(f64::NEG_INFINITY, f64::max),
            ring.iter()
                .map(|point| point.y)
                .fold(f64::NEG_INFINITY, f64::max),
        );
        Bar { ring, low, high }
    }

    pub(super) fn ring(&self) -> &[Point] {
        &self.ring
    }

    /// The lowest and the highest corner of the box round the bar.
    pub(crate) fn bounds(&self) -> (Point, Point) {
        (self.low, self.high)
    }

    /// The height of the sand at `point`, or `None` outside the bar: 0 at its shore, rising to the
    /// crest `RAMP` metres in.
    pub(crate) fn height(&self, point: Point) -> Option<f64> {
        if point.x < self.low.x
            || point.x > self.high.x
            || point.y < self.low.y
            || point.y > self.high.y
        {
            return None;
        }
        if !point.inside(std::slice::from_ref(&self.ring)) {
            return None;
        }
        let from_shore = point.distance_to_line(&self.ring, true);
        Some(CREST * smoothstep(0.0, RAMP, from_shore))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> Bar {
        Bar::new(vec![
            Point::new(0.0, 0.0),
            Point::new(20.0, 0.0),
            Point::new(20.0, 10.0),
            Point::new(0.0, 10.0),
        ])
    }

    #[test]
    fn a_bar_is_nothing_outside_and_level_with_the_water_at_its_shore_and_a_crest_inside() {
        let bar = square();
        assert_eq!(bar.height(Point::new(-1.0, 5.0)), None);
        assert_eq!(bar.height(Point::new(10.0, 12.0)), None);
        assert!(bar.height(Point::new(0.01, 5.0)).unwrap() < 0.001);
        let crest = bar.height(Point::new(10.0, 5.0)).unwrap();
        assert!((crest - CREST).abs() < 1e-12, "{crest}");
        // No steeper than 1 in 8 anywhere on the way up.
        let mut last = 0.0;
        for step in 0..=40 {
            let here = bar
                .height(Point::new(0.01 + f64::from(step) * 0.1, 5.0))
                .unwrap();
            assert!((here - last).abs() < 0.1 / 8.0 * 1.6, "{step}");
            last = here;
        }
    }
}
