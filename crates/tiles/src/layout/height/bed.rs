//! The bed of open water: it falls away from the shore at a slope until it is
//! as deep as it gets. The shore is the nearest chain of the water's ground,
//! not the rim of the map: the water runs on beyond the map.

use crate::kinds::{Bed, TileKind};
use crate::point::Point;

use super::Surface;

pub(super) fn height(surface: &Surface, point: Point, ground: TileKind, bed: Bed) -> f64 {
    let reach = bed.deepest / bed.slope;
    let from_shore = surface.distance_to_chain_of(point, ground, reach);
    -(from_shore * bed.slope).min(bed.deepest)
}
