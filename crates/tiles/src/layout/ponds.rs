//! Pools: a warped circle of water. A hex of the pond kind gets one at its
//! centre; the pool scatter makes the same shape for the puddles of a damp
//! meadow and the pools of a bog, and a long thin one, an ellipse that is not
//! warped, for the pools of a swale. Whatever its shape, a pool is its outline,
//! its centre (the middle of the outline) and `radius`, how far the outline gets
//! from the centre: the drawing, the shading, the height of a pond and what
//! keeps clear of a pool all read those.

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
    /// How far the outline gets from the centre, before the warp: the radius of
    /// a round pool, half the length of a long one.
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

/// A long thin pool of `length` and `width` centred on `centre`, its length in the
/// direction `along` (a unit vector): an ellipse. It is not warped: a pool this
/// thin would be folded by the warp, and it is placed in a trough that is in its
/// final place already.
pub(crate) fn long(source: TileKind, centre: Point, length: f64, width: f64, along: Point) -> Pool {
    let across = Point::new(-along.y, along.x);
    let perimeter = std::f64::consts::PI
        * (3.0 * (length + width) / 2.0
            - ((3.0 * length / 2.0 + width / 2.0) * (length / 2.0 + 3.0 * width / 2.0)).sqrt());
    let count = ((perimeter / curve::SAMPLE_SPACING).ceil() as usize).max(FEWEST_POINTS);
    let outline = (0..count)
        .map(|index| {
            let angle = std::f64::consts::TAU * index as f64 / count as f64;
            centre + along * (angle.cos() * length / 2.0) + across * (angle.sin() * width / 2.0)
        })
        .collect();
    Pool {
        source,
        centre,
        radius: length / 2.0,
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
