//! The ground a camera sees, as a convex polygon, and what to ask of it: which
//! squares of ground it covers, and which part of one. Pure geometry, so that
//! which pieces are on screen is decided and tested without a window.

use crate::geometry::MetreRect;

type Point = (f64, f64);

/// An edge of a clipping polygon shorter than this is a point written twice (`clip_convex`); a
/// micrometre, far under anything drawn and far over the rounding of thousands of metres.
const SHORTEST_EDGE_METRES: f64 = 1.0e-6;

/// A convex polygon of ground (metres east, north) and the point the camera
/// looks at, which is where "nearest the middle" is measured from.
#[derive(Debug, Clone, PartialEq)]
pub struct Sight {
    polygon: Vec<Point>,
    centre: Point,
}

impl Sight {
    pub fn new(polygon: Vec<Point>, centre: Point) -> Sight {
        Sight { polygon, centre }
    }

    /// All the ground of a rectangle, as the top view sees it.
    pub fn of_rect(rect: MetreRect) -> Sight {
        Sight {
            polygon: square_corners(rect),
            centre: rect.centre(),
        }
    }

    pub fn centre(&self) -> Point {
        self.centre
    }

    #[cfg(test)]
    pub fn polygon(&self) -> &[Point] {
        &self.polygon
    }

    /// The part of a square of ground that is in sight: empty if none of it is.
    pub fn clipped(&self, square: MetreRect) -> Vec<Point> {
        let clipped = clip_convex(&square_corners(square), &self.polygon);
        if area(&clipped) > 1e-9 {
            clipped
        } else {
            Vec::new()
        }
    }

    /// Whether any of the square is in sight (touching along an edge is not). Two convex polygons overlap unless
    /// a line along an edge of one of them has the other wholly on its far side (separating axes): with nothing
    /// clipped or held, as a frame asks it of every block of grass in sight, about seventeen thousand.
    pub fn sees(&self, square: MetreRect) -> bool {
        if area(&self.polygon) <= 1e-9 {
            return false;
        }
        let corners = [
            (square.west, square.north),
            (square.east, square.north),
            (square.east, square.south),
            (square.west, square.south),
        ];
        let spread = |points: &mut dyn Iterator<Item = Point>, axis: Point| {
            points.fold(
                (f64::INFINITY, f64::NEG_INFINITY),
                |(least, most), point| {
                    let along = point.0 * axis.0 + point.1 * axis.1;
                    (least.min(along), most.max(along))
                },
            )
        };
        let apart = |axis: Point| {
            let (square_least, square_most) = spread(&mut corners.iter().copied(), axis);
            let (sight_least, sight_most) = spread(&mut self.polygon.iter().copied(), axis);
            let scale = axis.0.hypot(axis.1).max(1e-300);
            // overlapping by less than the area test's sliver is touching
            (square_most.min(sight_most) - square_least.max(sight_least)) / scale <= 1e-9
        };
        let edges = self.polygon.iter().zip(self.polygon.iter().cycle().skip(1));
        !(apart((1.0, 0.0))
            || apart((0.0, 1.0))
            || edges
                .filter(|(from, to)| (to.0 - from.0).hypot(to.1 - from.1) > SHORTEST_EDGE_METRES)
                .any(|(from, to)| apart((to.1 - from.1, from.0 - to.0))))
    }
}

fn square_corners(rect: MetreRect) -> Vec<Point> {
    vec![
        (rect.west, rect.north),
        (rect.east, rect.north),
        (rect.east, rect.south),
        (rect.west, rect.south),
    ]
}

/// The smallest convex polygon holding the points, counter-clockwise (Andrew's
/// monotone chain). Fewer than three points that are not in a line give what there is.
pub fn convex_hull(mut points: Vec<Point>) -> Vec<Point> {
    points.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    points.dedup();
    if points.len() < 3 {
        return points;
    }
    let turn = |a: Point, b: Point, c: Point| (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
    let mut hull: Vec<Point> = Vec::new();
    for pass in 0..2 {
        let start = hull.len();
        for point in points.iter().copied() {
            while hull.len() >= start + 2
                && turn(hull[hull.len() - 2], hull[hull.len() - 1], point) <= 0.0
            {
                hull.pop();
            }
            hull.push(point);
        }
        hull.pop();
        if pass == 0 {
            points.reverse();
        }
    }
    hull
}

/// Twice the signed area: positive when the corners run counter-clockwise.
fn twice_signed_area(polygon: &[Point]) -> f64 {
    (0..polygon.len())
        .map(|at| {
            let (x0, y0) = polygon[at];
            let (x1, y1) = polygon[(at + 1) % polygon.len()];
            x0 * y1 - x1 * y0
        })
        .sum()
}

pub fn area(polygon: &[Point]) -> f64 {
    twice_signed_area(polygon).abs() / 2.0
}

/// The part of `subject` that lies inside the convex polygon `clip`, whichever
/// way round either is written (Sutherland-Hodgman).
pub fn clip_convex(subject: &[Point], clip: &[Point]) -> Vec<Point> {
    if clip.len() < 3 {
        return Vec::new();
    }
    let side = if twice_signed_area(clip) >= 0.0 {
        1.0
    } else {
        -1.0
    };
    let mut result = subject.to_vec();
    for at in 0..clip.len() {
        let (from, to) = (clip[at], clip[(at + 1) % clip.len()]);
        // An edge between two corners that are one point but for rounding has no way of its own: the rounding may
        // turn it backwards, and its half plane then cuts all away. Clipping a camera's sight at the far distance
        // makes such twins, and walking drew nothing for a frame now and then (2026-12-16: "flickering").
        if (to.0 - from.0).hypot(to.1 - from.1) < SHORTEST_EDGE_METRES {
            continue;
        }
        // positive: inside this edge's half plane
        let inside = |point: Point| {
            side * ((to.0 - from.0) * (point.1 - from.1) - (to.1 - from.1) * (point.0 - from.0))
        };
        result = clip_half_plane(&result, inside);
    }
    result
}

/// The part of `subject` where `inside` is not negative; `inside` is linear.
pub fn clip_half_plane(subject: &[Point], inside: impl Fn(Point) -> f64) -> Vec<Point> {
    let mut kept = Vec::with_capacity(subject.len() + 2);
    for at in 0..subject.len() {
        let (current, next) = (subject[at], subject[(at + 1) % subject.len()]);
        let (here, there) = (inside(current), inside(next));
        if here >= 0.0 {
            kept.push(current);
        }
        if (here >= 0.0) != (there >= 0.0) {
            let along = here / (here - there);
            kept.push((
                current.0 + (next.0 - current.0) * along,
                current.1 + (next.1 - current.1) * along,
            ));
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(west: f64, south: f64, east: f64, north: f64) -> MetreRect {
        MetreRect {
            west,
            south,
            east,
            north,
        }
    }

    #[test]
    fn a_square_inside_the_sight_is_seen_whole() {
        let sight = Sight::of_rect(rect(0.0, 0.0, 100.0, 100.0));
        let square = rect(10.0, 10.0, 30.0, 40.0);
        assert!((area(&sight.clipped(square)) - 600.0).abs() < 1e-9);
    }

    #[test]
    fn a_square_that_only_touches_the_sight_or_lies_outside_is_not_seen() {
        let sight = Sight::of_rect(rect(0.0, 0.0, 100.0, 100.0));
        assert!(!sight.sees(rect(100.0, 0.0, 150.0, 100.0)));
        assert!(!sight.sees(rect(200.0, 200.0, 250.0, 250.0)));
        assert!(sight.sees(rect(99.0, 0.0, 150.0, 100.0)));
    }

    #[test]
    fn a_slanted_sight_sees_the_squares_it_crosses_and_no_others() {
        // a wedge widening to the north: the camera looks north from the south
        let sight = Sight::new(
            vec![(40.0, 0.0), (60.0, 0.0), (200.0, 300.0), (-100.0, 300.0)],
            (50.0, 100.0),
        );
        assert!(sight.sees(rect(40.0, 0.0, 60.0, 20.0)));
        assert!(sight.sees(rect(-90.0, 280.0, -80.0, 290.0)));
        // beside the narrow end, outside the wedge
        assert!(!sight.sees(rect(-90.0, 0.0, -50.0, 20.0)));
        assert!(!sight.sees(rect(-90.0, 60.0, -80.0, 70.0)));
    }

    #[test]
    fn the_way_round_the_polygon_is_written_does_not_matter() {
        let corners = vec![(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0)];
        let mut reversed = corners.clone();
        reversed.reverse();
        let square = rect(50.0, 50.0, 150.0, 150.0);
        let one = Sight::new(corners, (50.0, 50.0)).clipped(square);
        let other = Sight::new(reversed, (50.0, 50.0)).clipped(square);
        assert!((area(&one) - 2500.0).abs() < 1e-9);
        assert!((area(&other) - 2500.0).abs() < 1e-9);
    }

    #[test]
    fn a_square_is_seen_exactly_when_some_of_it_is_clipped_into_sight() {
        // a slanted sight and squares of every size laid over and round it, on and off its corners
        let sight = Sight::new(
            vec![(3.0, 1.0), (11.0, 4.0), (9.5, 12.0), (1.5, 8.0)],
            (6.0, 6.0),
        );
        let mut seen = 0;
        for west in -4..16 {
            for north in -4..16 {
                for side in [0.5, 1.0, 3.0, 7.0] {
                    let (west, north) = (f64::from(west) * 0.75, f64::from(north) * 0.75);
                    let square = MetreRect {
                        west,
                        south: north - side,
                        east: west + side,
                        north,
                    };
                    let clipped = !sight.clipped(square).is_empty();
                    assert_eq!(sight.sees(square), clipped, "{square:?}");
                    seen += usize::from(clipped);
                }
            }
        }
        assert!(seen > 100);
    }

    #[test]
    fn a_degenerate_sight_sees_nothing() {
        let sight = Sight::new(vec![(0.0, 0.0), (10.0, 10.0)], (0.0, 0.0));
        assert!(!sight.sees(rect(0.0, 0.0, 100.0, 100.0)));
    }

    #[test]
    fn the_hull_of_eight_corners_of_two_nested_quadrilaterals_is_the_outer_one() {
        // the paper's four corners on the screen and the highest ground's, nearer and larger
        let outer = vec![(-60.0, -80.0), (70.0, -90.0), (40.0, 120.0), (-30.0, 100.0)];
        let inner = vec![(-20.0, -10.0), (30.0, -5.0), (20.0, 50.0), (-10.0, 40.0)];
        let mut both = inner.clone();
        both.extend(outer.clone());
        let hull = convex_hull(both);
        assert_eq!(hull.len(), 4);
        for corner in &outer {
            assert!(hull.contains(corner));
        }
        assert!(twice_signed_area(&hull) > 0.0, "counter-clockwise");
    }

    #[test]
    fn the_hull_keeps_a_corner_of_the_inner_quadrilateral_that_sticks_out() {
        let outer = vec![(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0)];
        let sticking_out = vec![(50.0, -20.0), (60.0, 10.0), (40.0, 10.0)];
        let mut all = outer;
        all.extend(sticking_out);
        let hull = convex_hull(all);
        assert_eq!(hull.len(), 5);
        assert!(hull.contains(&(50.0, -20.0)));
    }

    #[test]
    fn a_hull_of_points_in_a_line_or_of_fewer_than_three_is_what_there_is() {
        assert_eq!(convex_hull(vec![(1.0, 1.0), (1.0, 1.0)]), vec![(1.0, 1.0)]);
        assert_eq!(convex_hull(vec![(0.0, 0.0), (3.0, 3.0)]).len(), 2);
        let line = convex_hull(vec![(0.0, 0.0), (1.0, 1.0), (2.0, 2.0), (3.0, 3.0)]);
        assert!(line.len() <= 2, "{line:?}");
    }
}
