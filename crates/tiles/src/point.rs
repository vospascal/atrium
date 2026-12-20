//! A point in metres, x east and y north, and the distances the layout asks of it.

use std::ops::{Add, Mul, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Point {
    pub(crate) x: f64,
    pub(crate) y: f64,
}

impl Point {
    pub(crate) const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub(crate) fn length(self) -> f64 {
        self.x.hypot(self.y)
    }

    pub(crate) fn distance(self, other: Point) -> f64 {
        (self - other).length()
    }

    /// The distance from this point to the segment `start`..`end`. At either
    /// end the closest point is that end itself, exactly, not a computed
    /// point near it: the warp relies on a rim corner being at distance 0.
    pub(crate) fn distance_to_segment(self, start: Point, end: Point) -> f64 {
        let along = end - start;
        let length_squared = along.x * along.x + along.y * along.y;
        if length_squared == 0.0 {
            return self.distance(start);
        }
        let relative = self - start;
        let fraction = (relative.x * along.x + relative.y * along.y) / length_squared;
        let closest = if fraction <= 0.0 {
            start
        } else if fraction >= 1.0 {
            end
        } else {
            start + along * fraction
        };
        self.distance(closest)
    }

    /// Whether the point is inside `rings`, by the even-odd rule: a ray to the
    /// east crosses an odd number of edges. A ring inside another is a hole.
    pub(crate) fn inside(self, rings: &[Vec<Point>]) -> bool {
        let mut crossings = 0;
        for ring in rings {
            for (index, from) in ring.iter().enumerate() {
                let to = ring[(index + 1) % ring.len()];
                if self.ray_east_crosses(*from, to) {
                    crossings += 1;
                }
            }
        }
        crossings % 2 == 1
    }

    /// Whether a ray from the point to the east crosses the edge from `from` to `to`: the one test
    /// of `inside`, for whoever counts the crossings of a ring's edges in another order or of a part
    /// of them (`svg::ticks::Ring`).
    pub(crate) fn ray_east_crosses(self, from: Point, to: Point) -> bool {
        (from.y > self.y) != (to.y > self.y)
            && from.x + (self.y - from.y) / (to.y - from.y) * (to.x - from.x) > self.x
    }

    /// The distance to a line of points; a closed line also has its last
    /// point joined to its first.
    pub(crate) fn distance_to_line(self, points: &[Point], closed: bool) -> f64 {
        let mut nearest = f64::INFINITY;
        for pair in points.windows(2) {
            nearest = nearest.min(self.distance_to_segment(pair[0], pair[1]));
        }
        if closed && points.len() > 1 {
            nearest = nearest.min(self.distance_to_segment(points[points.len() - 1], points[0]));
        }
        if points.len() == 1 {
            nearest = self.distance(points[0]);
        }
        nearest
    }
}

/// 0 up to `from`, 1 from `to` on, and between them a curve with no corner at either end.
pub(crate) fn smoothstep(from: f64, to: f64, value: f64) -> f64 {
    let along = ((value - from) / (to - from)).clamp(0.0, 1.0);
    along * along * (3.0 - 2.0 * along)
}

/// The smaller of `first` and `second` with the corner where they cross rounded over `round` (the polynomial
/// smooth minimum): exactly the smaller where they are `round` or more apart, at most `round / 4` under it
/// where they are equal, and with no crease. `round` of 0 or less is the plain minimum.
pub(crate) fn smooth_min(first: f64, second: f64, round: f64) -> f64 {
    if round <= 0.0 {
        return first.min(second);
    }
    let near = (round - (first - second).abs()).max(0.0) / round;
    first.min(second) - near * near * round / 4.0
}

impl Add for Point {
    type Output = Point;
    fn add(self, other: Point) -> Point {
        Point::new(self.x + other.x, self.y + other.y)
    }
}

impl Sub for Point {
    type Output = Point;
    fn sub(self, other: Point) -> Point {
        Point::new(self.x - other.x, self.y - other.y)
    }
}

impl Mul<f64> for Point {
    type Output = Point;
    fn mul(self, factor: f64) -> Point {
        Point::new(self.x * factor, self.y * factor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distance_to_a_segment_is_exact_at_its_ends() {
        let start = Point::new(1.3, 2.7);
        let end = Point::new(9.1, -4.2);
        assert_eq!(start.distance_to_segment(start, end), 0.0);
        assert_eq!(end.distance_to_segment(start, end), 0.0);
        let beside = Point::new(5.0, 10.0);
        assert!(beside.distance_to_segment(start, end) > 0.0);
        assert!(
            (Point::new(0.0, 3.0).distance_to_segment(Point::new(-5.0, 0.0), Point::new(5.0, 0.0))
                - 3.0)
                .abs()
                < 1e-12
        );
    }

    #[test]
    fn a_smoothstep_is_flat_at_both_ends_and_a_half_in_the_middle() {
        assert_eq!(smoothstep(2.0, 6.0, 1.0), 0.0);
        assert_eq!(smoothstep(2.0, 6.0, 9.0), 1.0);
        assert!((smoothstep(2.0, 6.0, 4.0) - 0.5).abs() < 1e-12);
    }

    #[test]
    fn the_even_odd_rule_leaves_a_hole_out() {
        let square = |size: f64| {
            vec![
                Point::new(-size, -size),
                Point::new(size, -size),
                Point::new(size, size),
                Point::new(-size, size),
            ]
        };
        let rings = [square(10.0), square(4.0)];
        assert!(Point::new(7.0, 0.0).inside(&rings));
        assert!(!Point::new(0.0, 0.0).inside(&rings));
        assert!(!Point::new(11.0, 0.0).inside(&rings));
    }

    #[test]
    fn a_closed_line_joins_its_ends() {
        let square = [
            Point::new(0.0, 0.0),
            Point::new(10.0, 0.0),
            Point::new(10.0, 10.0),
            Point::new(0.0, 10.0),
        ];
        let probe = Point::new(0.5, 5.0);
        assert!((probe.distance_to_line(&square, true) - 0.5).abs() < 1e-12);
        assert!((probe.distance_to_line(&square, false) - 5.0).abs() < 1e-12);
    }
}
