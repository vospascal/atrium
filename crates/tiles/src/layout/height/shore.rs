//! Where the nearest shore is from a point, and what part of it the point is
//! across from: the two things the foredune and the swales are made of.
//!
//! A shore is a chain with open water on one side. The sea's shores and every
//! open water's are asked about separately: the foredune follows the sea, the
//! swales any open water. Neither looks at the ground under the point, so what
//! is asked of a point does not step where one ground meets another.

use crate::point::Point;

use super::Surface;

/// How the shore lies from a point.
#[derive(Debug, Clone, Copy)]
pub(super) struct Shore {
    /// The distance to the nearest shore, in metres.
    pub(super) distance: f64,
    /// The unit vector from the nearest point of the shore to the point: away from the shore.
    pub(super) away: Point,
}

/// The nearest point of the segment `start..end` to `point`.
fn closest_on(point: Point, start: Point, end: Point) -> Point {
    let along = end - start;
    let length_squared = along.x * along.x + along.y * along.y;
    if length_squared == 0.0 {
        return start;
    }
    let relative = point - start;
    let fraction = ((relative.x * along.x + relative.y * along.y) / length_squared).clamp(0.0, 1.0);
    start + along * fraction
}

/// The shore of the open water `shore` accepts, nearest to `point`, if one is
/// within `cap` metres.
pub(super) fn nearest(
    surface: &Surface,
    point: Point,
    cap: f64,
    shore: impl Fn(usize) -> bool,
) -> Option<Shore> {
    let distance = surface.chains.index.nearest(point, cap, &shore);
    if distance >= cap {
        return None;
    }
    // The segment that is the nearest, found again among the ones round it.
    let mut closest = (f64::INFINITY, point);
    surface
        .chains
        .index
        .near(point, distance + 1e-6, |segment| {
            if shore(segment.owner) {
                let foot = closest_on(point, segment.start, segment.end);
                let from = point.distance(foot);
                if from < closest.0 {
                    closest = (from, foot);
                }
            }
        });
    let (from, foot) = closest;
    let away = if from > 1e-9 {
        (point - foot) * (1.0 / from)
    } else {
        Point::new(1.0, 0.0)
    };
    Some(Shore { distance, away })
}

/// The mean of `values` at the nearest point of every shore segment that is no
/// more than `blend` metres farther than the nearest one, weighted so that a
/// segment that is just inside counts for nothing: a value that belongs to the
/// part of the shore a point is across from. It is continuous in the point
/// where the nearest part of the shore jumps (across the middle of a bay),
/// which a value read at the single nearest point would not be. `distance` is
/// the distance to the nearest shore, from `nearest`.
pub(super) fn across_from<const COUNT: usize>(
    surface: &Surface,
    point: Point,
    distance: f64,
    blend: f64,
    shore: impl Fn(usize) -> bool,
    values: impl Fn(Point) -> [f64; COUNT],
) -> [f64; COUNT] {
    let (mut weighted, mut weights) = ([0.0; COUNT], 0.0);
    // A segment is visited once for each bucket it is in, and how many of those
    // the query covers depends on where the point is: each counts once.
    let mut seen: Vec<(Point, Point)> = Vec::new();
    surface
        .chains
        .index
        .near(point, distance + blend, |segment| {
            if !shore(segment.owner) {
                return;
            }
            let foot = closest_on(point, segment.start, segment.end);
            let farther = point.distance(foot) - distance;
            if farther >= blend {
                return;
            }
            if seen.contains(&(segment.start, segment.end)) {
                return;
            }
            seen.push((segment.start, segment.end));
            let weight = (1.0 - farther / blend).powi(2);
            for (sum, value) in weighted.iter_mut().zip(values(foot)) {
                *sum += weight * value;
            }
            weights += weight;
        });
    if weights > 0.0 {
        weighted.map(|sum| sum / weights)
    } else {
        values(point)
    }
}
