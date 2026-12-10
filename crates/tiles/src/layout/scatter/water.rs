//! Where the water is, for the trees: a crown may not reach over it.
//!
//! The water is every water line (streams, ditches, canals, creeks) by its
//! width, every pond and every pool by its outline, and open water by its shore
//! (a chain with a lake or the sea on one side). The question is one: is the
//! edge of any water within a distance of a point, or is the point in it?
//! It is a function of the point and the distance alone and knows nothing of
//! trees, so a test can ask it what the trees were asked.

use crate::kinds::{rules, Role};
use crate::layout::index::{segments_of, Discs, SegmentIndex};
use crate::layout::ponds::Pool;
use crate::point::Point;

use super::World;

pub(super) struct Water<'a> {
    /// The centre lines of water lines and the shores and outlines, each with its half width.
    index: SegmentIndex,
    half_widths: Vec<f64>,
    widest_half: f64,
    /// Every pond and pool, and each as a disc as wide as its outline gets from its centre.
    pools: Vec<&'a Pool>,
    reaches: Discs,
}

impl<'a> Water<'a> {
    /// The water of `world`, with the scattered `pools` that are not in it yet.
    pub(super) fn new(world: &'a World, pools: &'a [Pool]) -> Water<'a> {
        let mut segments = Vec::new();
        let mut half_widths = Vec::new();
        let mut add = |points: &[Point], closed: bool, half_width: f64| {
            segments.extend(segments_of(points, closed, half_widths.len()));
            half_widths.push(half_width);
        };
        for line in world.lines.iter().filter(|line| line.family.is_water()) {
            add(&line.points, line.closed, line.width / 2.0);
        }
        let is_open_water = |ground| matches!(rules(ground).role, Role::OpenWater(_));
        for chain in world
            .chains
            .iter()
            .filter(|chain| is_open_water(chain.grounds.0) || is_open_water(chain.grounds.1))
        {
            add(&chain.line, chain.closed, 0.0);
        }
        let pools: Vec<(&Pool, f64)> = world
            .ponds
            .iter()
            .chain(pools)
            .map(|pool| {
                let reach = pool
                    .outline
                    .iter()
                    .map(|point| point.distance(pool.centre))
                    .fold(0.0, f64::max);
                (pool, reach)
            })
            .collect();
        for (pool, _) in &pools {
            add(&pool.outline, true, 0.0);
        }
        let widest_half = half_widths.iter().copied().fold(0.0, f64::max);
        Water {
            index: SegmentIndex::new(world.bounds, segments),
            half_widths,
            widest_half,
            reaches: Discs::new(
                world.bounds,
                pools.iter().map(|(pool, reach)| (pool.centre, *reach)),
            ),
            pools: pools.into_iter().map(|(pool, _)| pool).collect(),
        }
    }

    /// Whether `point` is in water, or the edge of some water is within `clearance` of it.
    pub(super) fn comes_within(&self, point: Point, clearance: f64) -> bool {
        let mut near = false;
        self.index
            .near(point, clearance + self.widest_half, |segment| {
                let edge = segment.distance(point) - self.half_widths[segment.owner];
                near |= edge <= clearance;
            });
        if near {
            return true;
        }
        let mut in_a_pool = false;
        self.reaches.near(point, 0.0, |pool, distance, reach| {
            in_a_pool = in_a_pool
                || (distance <= reach
                    && point.inside(std::slice::from_ref(&self.pools[pool].outline)));
        });
        in_a_pool
    }
}
