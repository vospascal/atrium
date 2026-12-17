//! Pools: a warped circle of water. A hex of the pond kind gets one at its
//! centre; the pool scatter makes the same shape for the puddles of a damp
//! meadow and the pools of a bog, and a long thin one, an ellipse moved a little by the
//! same warp, for the pools of a swale. Whatever its shape, a pool is its outline,
//! its centre (the middle of the outline) and `radius`, how far the outline gets
//! from the centre: the drawing, the shading, the height of a pond and what
//! keeps clear of a pool all read those.

use crate::kinds::{rules, Role, TileKind};
use crate::layout::curve;
use crate::layout::ground::Grounds;
use crate::layout::index::Discs;
use crate::layout::warp::Warp;
use crate::point::Point;

/// The radius of a pond, in metres.
pub(crate) const POND_RADIUS: f64 = 9.0;
/// The fewest points on the outline of a pool, so that a puddle still looks round.
const FEWEST_POINTS: usize = 10;

#[derive(Debug, Clone)]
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

/// How far from the middle of a pool a point may be and still be inside its
/// outline: the warp moves the outline by at most 3.8 m.
const SLACK: f64 = 6.0;

impl Pool {
    /// How far from its centre the pool's outline may be.
    pub(crate) fn reach(&self) -> f64 {
        self.radius + SLACK
    }

    /// A print of all `contains` reads, and of the kind that made the pool.
    pub(crate) fn print(&self) -> u64 {
        let mix = |print: u64, bits: u64| (print ^ bits).wrapping_mul(0x0000_0100_0000_01b3);
        let start = mix(
            mix(0xcbf2_9ce4_8422_2325, self.source as u64),
            self.radius.to_bits(),
        );
        std::iter::once(&self.centre)
            .chain(&self.outline)
            .fold(start, |print, point| {
                mix(mix(print, point.x.to_bits()), point.y.to_bits())
            })
    }

    /// Whether `point` is inside the outline of the pool.
    pub(crate) fn contains(&self, point: Point) -> bool {
        point.distance(self.centre) <= self.reach()
            && point.inside(std::slice::from_ref(&self.outline))
    }
}

/// Where the pools of a list are, in a grid of buckets, so that a point is asked about the pools
/// near it and not about every pool of the map.
pub(crate) struct PoolIndex {
    reaches: Discs,
}

impl PoolIndex {
    /// The index of `pools`, on a map inside `bounds`.
    pub(crate) fn new(bounds: (Point, Point), pools: &[Pool]) -> PoolIndex {
        PoolIndex {
            reaches: Discs::new(bounds, pools.iter().map(|pool| (pool.centre, pool.reach()))),
        }
    }

    /// The first of `pools`, the list the index was made of, that `point` is inside.
    pub(crate) fn holding<'a>(&self, pools: &'a [Pool], point: Point) -> Option<&'a Pool> {
        let mut first: Option<usize> = None;
        self.reaches.near(point, 0.0, |number, _, _| {
            if first.is_none_or(|first| number < first) && pools[number].contains(point) {
                first = Some(number);
            }
        });
        first.map(|number| &pools[number])
    }
}

/// A pool of `radius` round `centre`, centre and outline warped.
pub(crate) fn circle(source: TileKind, centre: Point, radius: f64, warp: &Warp) -> Pool {
    lobed(source, centre, radius, None, warp)
}

/// The waves of a lobed outline, to a turn, and their weights: mostly an oval with a bulge or two more.
const LOBE_WAVES: [f64; 3] = [2.0, 3.0, 5.0];
const LOBE_WEIGHTS: [f64; 3] = [0.5, 0.3, 0.2];

/// A pool of `radius` round `centre` whose outline, with `lobes` of a depth and its waves' turns, bulges and bays
/// before the warp: towards an angle it reaches `(1 + depth * waves) / (1 + depth)` of the radius, so never past it.
pub(crate) fn lobed(
    source: TileKind,
    centre: Point,
    radius: f64,
    lobes: Option<(f64, [f64; 3])>,
    warp: &Warp,
) -> Pool {
    let count = ((std::f64::consts::TAU * radius / curve::SAMPLE_SPACING).ceil() as usize)
        .max(FEWEST_POINTS);
    let reach = |angle: f64| {
        lobes.map_or(1.0, |(depth, turns)| {
            let waves: f64 = (0..3)
                .map(|wave| LOBE_WEIGHTS[wave] * (LOBE_WAVES[wave] * angle + turns[wave]).cos())
                .sum();
            (1.0 + depth * waves) / (1.0 + depth)
        })
    };
    let outline = (0..count)
        .map(|index| {
            let angle = std::f64::consts::TAU * index as f64 / count as f64;
            warp.apply(centre + Point::new(angle.cos(), angle.sin()) * (radius * reach(angle)))
        })
        .collect();
    Pool {
        source,
        centre: warp.apply(centre),
        radius,
        outline,
    }
}

/// How far the warp moves a point at the most, in metres: the two amplitudes of `Warp`'s octaves
/// added (`layout/warp.rs`).
const WARP_REACH: f64 = 3.8;
/// How far the outline of a long pool is moved across it at the most, as a fraction of its width.
const IRREGULARITY: f64 = 0.2;

/// A long thin pool of `length` and `width` centred on `centre`, its length in the
/// direction `along` (a unit vector): an ellipse whose outline is moved sideways by the
/// warp, as a pond's is, but only by `IRREGULARITY` of its width where the warp moves a
/// point by up to `WARP_REACH`: a pool this thin would be folded by the warp whole. The
/// outline bends and swells a little, by at most 0.2 of the width, and the middle stays
/// where it was put, in the trough.
pub(crate) fn long(
    source: TileKind,
    centre: Point,
    length: f64,
    width: f64,
    along: Point,
    warp: &Warp,
) -> Pool {
    let across = Point::new(-along.y, along.x);
    let perimeter = std::f64::consts::PI
        * (3.0 * (length + width) / 2.0
            - ((3.0 * length / 2.0 + width / 2.0) * (length / 2.0 + 3.0 * width / 2.0)).sqrt());
    let count = ((perimeter / curve::SAMPLE_SPACING).ceil() as usize).max(FEWEST_POINTS);
    let most = IRREGULARITY * width;
    let outline = (0..count)
        .map(|index| {
            let angle = std::f64::consts::TAU * index as f64 / count as f64;
            let point = centre
                + along * (angle.cos() * length / 2.0)
                + across * (angle.sin() * width / 2.0);
            let moved = warp.apply(point) - point;
            let sideways = (moved.x * across.x + moved.y * across.y) * (most / WARP_REACH);
            point + across * sideways.clamp(-most, most)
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
