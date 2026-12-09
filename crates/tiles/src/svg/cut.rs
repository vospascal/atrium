//! Cutting a shape to a box of ground: pure geometry on points, no drawing in it.
//!
//! A polygon is cut with the Sutherland-Hodgman walk, side by side of the box;
//! a line is cut into the stretches of it that lie inside, each segment cut
//! with Liang-Barsky. Both give back what was cut, in the order it lies along
//! the shape, so that what is written of it keeps the order of the whole.

use crate::point::Point;

/// An upright box on the ground: the lowest and the highest corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Window {
    pub(super) low: Point,
    pub(super) high: Point,
}

impl Window {
    pub(super) fn new(low: Point, high: Point) -> Window {
        Window { low, high }
    }

    /// The box with `by` metres more on every side.
    pub(super) fn grown(self, by: f64) -> Window {
        Window::new(
            Point::new(self.low.x - by, self.low.y - by),
            Point::new(self.high.x + by, self.high.y + by),
        )
    }

    /// The same box with north and south swapped: the frame of the page, where y runs down.
    pub(super) fn flipped(self) -> Window {
        Window::new(
            Point::new(self.low.x, -self.high.y),
            Point::new(self.high.x, -self.low.y),
        )
    }

    /// Whether the box from `low` to `high` shares any ground with this one (a touch counts).
    pub(super) fn touches(&self, low: Point, high: Point) -> bool {
        low.x <= self.high.x && high.x >= self.low.x && low.y <= self.high.y && high.y >= self.low.y
    }

    /// Whether the box from `low` to `high` is wholly inside this one.
    pub(super) fn holds(&self, low: Point, high: Point) -> bool {
        low.x >= self.low.x && high.x <= self.high.x && low.y >= self.low.y && high.y <= self.high.y
    }
}

/// What is left of the polygon `points` inside `window`, as a polygon: the
/// points that are inside, and where each side that leaves it crosses the box.
/// Empty when none of it is inside. A concave polygon that the box splits in
/// two comes back as one polygon whose two halves are joined along a side of the
/// box, which lies outside what anyone looks at once the box is a piece grown by
/// its margin.
pub(super) fn polygon_in(points: &[Point], window: &Window) -> Vec<Point> {
    let mut polygon = points.to_vec();
    // Each side of the box: the axis, the limit, and whether what is kept is above it.
    let sides = [
        (Axis::East, window.low.x, true),
        (Axis::East, window.high.x, false),
        (Axis::North, window.low.y, true),
        (Axis::North, window.high.y, false),
    ];
    for (axis, limit, keep_above) in sides {
        let along = |point: &Point| match axis {
            Axis::East => point.x,
            Axis::North => point.y,
        };
        let inside = |point: &Point| {
            if keep_above {
                along(point) >= limit
            } else {
                along(point) <= limit
            }
        };
        let mut kept = Vec::with_capacity(polygon.len() + 4);
        for (index, current) in polygon.iter().enumerate() {
            let previous = &polygon[(index + polygon.len() - 1) % polygon.len()];
            if inside(current) != inside(previous) {
                let share = (limit - along(previous)) / (along(current) - along(previous));
                let crossing = *previous + (*current - *previous) * share;
                kept.push(match axis {
                    Axis::East => Point::new(limit, crossing.y),
                    Axis::North => Point::new(crossing.x, limit),
                });
            }
            if inside(current) {
                kept.push(*current);
            }
        }
        polygon = kept;
        if polygon.is_empty() {
            break;
        }
    }
    polygon
}

#[derive(Clone, Copy)]
enum Axis {
    East,
    North,
}

/// The stretches of the open line `points` that lie inside `window`, each
/// with at least two points; where the line leaves and comes back, two.
pub(super) fn line_in(points: &[Point], window: &Window) -> Vec<Vec<Point>> {
    let mut runs: Vec<Vec<Point>> = Vec::new();
    let mut open: Vec<Point> = Vec::new();
    let close = |open: &mut Vec<Point>, runs: &mut Vec<Vec<Point>>| {
        if open.len() > 1 {
            runs.push(std::mem::take(open));
        } else {
            open.clear();
        }
    };
    for pair in points.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        let step = to - from;
        // The part of the segment inside, as shares of it from `enter` to `leave`.
        let (mut enter, mut leave) = (0.0_f64, 1.0_f64);
        let mut outside = false;
        for (step, low, high, at) in [
            (step.x, window.low.x, window.high.x, from.x),
            (step.y, window.low.y, window.high.y, from.y),
        ] {
            if step == 0.0 {
                if at < low || at > high {
                    outside = true;
                }
                continue;
            }
            let (first, second) = ((low - at) / step, (high - at) / step);
            enter = enter.max(first.min(second));
            leave = leave.min(first.max(second));
        }
        if outside || enter > leave {
            close(&mut open, &mut runs);
            continue;
        }
        let start = from + step * enter;
        let end = from + step * leave;
        // A segment that starts outside begins a run of its own.
        if enter > 0.0 || open.is_empty() {
            close(&mut open, &mut runs);
            open.push(start);
        }
        open.push(end);
        if leave < 1.0 {
            close(&mut open, &mut runs);
        }
    }
    close(&mut open, &mut runs);
    runs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> Window {
        Window::new(Point::new(0.0, 0.0), Point::new(10.0, 10.0))
    }

    fn rectangle(low: (f64, f64), high: (f64, f64)) -> Vec<Point> {
        vec![
            Point::new(low.0, low.1),
            Point::new(high.0, low.1),
            Point::new(high.0, high.1),
            Point::new(low.0, high.1),
        ]
    }

    /// The area of a polygon, by the shoelace formula, positive for either way round.
    fn area(polygon: &[Point]) -> f64 {
        let twice: f64 = polygon
            .iter()
            .enumerate()
            .map(|(index, point)| {
                let next = polygon[(index + 1) % polygon.len()];
                point.x * next.y - next.x * point.y
            })
            .sum();
        twice.abs() / 2.0
    }

    #[test]
    fn a_polygon_wholly_inside_is_left_as_it_is_and_one_wholly_outside_is_nothing() {
        let inside = rectangle((2.0, 3.0), (6.0, 7.0));
        assert_eq!(polygon_in(&inside, &square()), inside);
        assert!(polygon_in(&rectangle((11.0, 0.0), (15.0, 4.0)), &square()).is_empty());
        // Beside the box on one axis and across it on the other is still outside.
        assert!(polygon_in(&rectangle((-5.0, 12.0), (15.0, 14.0)), &square()).is_empty());
    }

    #[test]
    fn a_polygon_that_crosses_one_side_ends_on_that_side() {
        let cut = polygon_in(&rectangle((6.0, 2.0), (14.0, 8.0)), &square());
        assert!((area(&cut) - 4.0 * 6.0).abs() < 1e-9, "{cut:?}");
        assert!(cut.iter().all(|point| point.x <= 10.0 + 1e-12));
        assert!(cut.iter().any(|point| (point.x - 10.0).abs() < 1e-12));
    }

    #[test]
    fn a_polygon_that_crosses_a_corner_is_cut_on_both_sides_that_meet_there() {
        let cut = polygon_in(&rectangle((7.0, 7.0), (14.0, 14.0)), &square());
        assert!((area(&cut) - 9.0).abs() < 1e-9, "{cut:?}");
        assert!(cut
            .iter()
            .all(|point| point.x <= 10.0 + 1e-12 && point.y <= 10.0 + 1e-12));
        assert!(cut.contains(&Point::new(10.0, 10.0)));
        // A box inside the polygon: the polygon is all round it, so the cut is the box.
        let round = polygon_in(&rectangle((-5.0, -5.0), (15.0, 15.0)), &square());
        assert!((area(&round) - 100.0).abs() < 1e-9, "{round:?}");
    }

    #[test]
    fn a_ring_with_a_hole_keeps_its_hole_when_each_ring_is_cut_alone() {
        // The hole's own ring is cut like any other, and the two stay apart.
        let outer = rectangle((-10.0, -10.0), (20.0, 20.0));
        let hole = rectangle((4.0, 4.0), (6.0, 6.0));
        let (outer_cut, hole_cut) = (polygon_in(&outer, &square()), polygon_in(&hole, &square()));
        assert!((area(&outer_cut) - 100.0).abs() < 1e-9);
        assert_eq!(hole_cut, hole);
        // The hole that the box cuts through is cut to what is inside.
        let edge_hole = polygon_in(&rectangle((8.0, 4.0), (12.0, 6.0)), &square());
        assert!((area(&edge_hole) - 4.0).abs() < 1e-9);
        // Under the even-odd rule the two rings together are the box less the hole.
        assert!((area(&outer_cut) - area(&hole_cut) - 96.0).abs() < 1e-9);
    }

    #[test]
    fn a_line_inside_is_one_stretch_and_a_line_outside_is_none() {
        let line = [
            Point::new(1.0, 1.0),
            Point::new(5.0, 2.0),
            Point::new(9.0, 9.0),
        ];
        assert_eq!(line_in(&line, &square()), vec![line.to_vec()]);
        assert!(line_in(&[Point::new(11.0, 0.0), Point::new(20.0, 5.0)], &square()).is_empty());
        assert!(line_in(&[Point::new(5.0, 5.0)], &square()).is_empty());
    }

    #[test]
    fn a_line_that_leaves_and_comes_back_is_two_stretches_that_end_on_the_box() {
        let line = [
            Point::new(5.0, 5.0),
            Point::new(15.0, 5.0),
            Point::new(15.0, 7.0),
            Point::new(5.0, 7.0),
        ];
        let runs = line_in(&line, &square());
        assert_eq!(runs.len(), 2, "{runs:?}");
        assert_eq!(runs[0], vec![Point::new(5.0, 5.0), Point::new(10.0, 5.0)]);
        assert_eq!(runs[1], vec![Point::new(10.0, 7.0), Point::new(5.0, 7.0)]);
        // A line that goes straight through the box has both its ends on the box.
        let through = line_in(&[Point::new(-5.0, 4.0), Point::new(15.0, 4.0)], &square());
        assert_eq!(
            through,
            vec![vec![Point::new(0.0, 4.0), Point::new(10.0, 4.0)]]
        );
    }

    #[test]
    fn a_line_along_the_side_of_the_box_counts_as_inside() {
        let along = [Point::new(0.0, 2.0), Point::new(0.0, 8.0)];
        assert_eq!(line_in(&along, &square()), vec![along.to_vec()]);
    }

    #[test]
    fn a_window_grows_flips_and_says_what_it_touches_and_holds() {
        let window = square();
        let grown = window.grown(2.0);
        assert_eq!(grown.low, Point::new(-2.0, -2.0));
        assert_eq!(grown.high, Point::new(12.0, 12.0));
        let flipped = Window::new(Point::new(0.0, 2.0), Point::new(10.0, 8.0)).flipped();
        assert_eq!((flipped.low.y, flipped.high.y), (-8.0, -2.0));
        assert!(window.touches(Point::new(10.0, 10.0), Point::new(12.0, 12.0)));
        assert!(!window.touches(Point::new(10.1, 0.0), Point::new(12.0, 5.0)));
        assert!(window.holds(Point::new(0.0, 0.0), Point::new(10.0, 10.0)));
        assert!(!window.holds(Point::new(-0.1, 0.0), Point::new(5.0, 5.0)));
    }
}
