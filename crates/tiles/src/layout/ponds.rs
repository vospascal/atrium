//! Pools: a warped circle of water. A hex of the pond kind gets one at its
//! centre; the pool scatter makes the same shape for the puddles of a damp
//! meadow and the pools of a bog.

use crate::kinds::{rules, Role, TileKind};
use crate::layout::curve;
use crate::layout::ground::Grounds;
use crate::layout::warp::Warp;
use crate::point::Point;

/// The radius of a pond, in metres.
pub(crate) const POND_RADIUS: f64 = 9.0;
/// The fewest points on the outline of a pool, so that a puddle still looks round.
const FEWEST_POINTS: usize = 10;

#[derive(Debug)]
pub(crate) struct Pool {
    /// The kind that made it: a pond, or the bog or damp ground it lies in.
    pub(crate) source: TileKind,
    /// Where the pool's middle is after the warp.
    pub(crate) centre: Point,
    pub(crate) radius: f64,
    pub(crate) outline: Vec<Point>,
}

/// A pool of `radius` round `centre`, centre and outline warped.
pub(crate) fn circle(source: TileKind, centre: Point, radius: f64, warp: &Warp) -> Pool {
    let count = ((std::f64::consts::TAU * radius / curve::SAMPLE_SPACING).ceil() as usize)
        .max(FEWEST_POINTS);
    let outline = (0..count)
        .map(|index| {
            let angle = std::f64::consts::TAU * index as f64 / count as f64;
            warp.apply(centre + Point::new(angle.cos(), angle.sin()) * radius)
        })
        .collect();
    Pool {
        source,
        centre: warp.apply(centre),
        radius,
        outline,
    }
}

/// One pool for each hex of a pool kind.
pub(crate) fn build(grounds: &Grounds, warp: &Warp) -> Vec<Pool> {
    grounds
        .kinds()
        .filter(|(_, kind)| matches!(rules(*kind).role, Role::Pool(_)))
        .map(|(hex, kind)| circle(kind, hex.centre(), POND_RADIUS, warp))
        .collect()
}
