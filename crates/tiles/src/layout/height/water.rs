//! How far a point is from the water a hill makes way for: open water, the
//! edge of a water line and the outline of a pond.
//!
//! It does not look at the ground under the point. A hill's `keep` is made of
//! this distance, and it must be a function of the point alone: filtered by the
//! ground, it would step where one land meets another near a shore.

use crate::point::Point;

use super::Surface;

/// The distance from `point` to the nearest water, or `cap` if none is nearer:
///
/// - any chain that has open water on either side, whatever the ground under
///   the point (a shore, the foot of a sea dike); the sea's shores only if
///   `sea_counts`, as the foredune that stands on them is what asks without;
/// - the edge of any water line, tile lines and creeks: the distance to its
///   centre line less its half width, at least 0;
/// - the outline of any pond, and 0 inside it.
pub(super) fn distance(surface: &Surface, point: Point, cap: f64, sea_counts: bool) -> f64 {
    let mut nearest = surface.chains.index.nearest(point, cap, |chain| {
        surface.chains.borders_open_water(chain)
            && (sea_counts || !surface.chains.borders_sea(chain))
    });
    let lines = &surface.water_lines;
    lines
        .index
        .near(point, nearest + lines.widest_half, |segment| {
            let (half, _) = lines.sections[segment.owner];
            nearest = nearest.min((segment.distance(point) - half).max(0.0));
        });
    for pond in &surface.ponds {
        if point.distance(pond.centre) > pond.reach + nearest {
            continue;
        }
        let from_outline = if point.inside(std::slice::from_ref(&pond.outline)) {
            0.0
        } else {
            point.distance_to_line(&pond.outline, true)
        };
        nearest = nearest.min(from_outline);
    }
    nearest
}
