//! Where the water is, for the trees: a crown may not reach over it.
//!
//! The water is every water line (streams, ditches, canals, creeks) by its
//! width, every pond and every pool by its outline, and open water by its shore
//! (a chain with a lake or the sea on one side). The question is one: is the
//! edge of any water within a distance of a point, or is the point in it?
//! It is a function of the point and the distance alone and knows nothing of
//! trees, so a test can ask it what the trees were asked. A sheltered shore of
//! the sea (a ria's creek, `height/tidal.rs`) may be asked at a distance of its
//! own: a wood's crowns hang over its still water.

use crate::kinds::{rules, Role};
use crate::layout::index::{segments_of, Discs, SegmentIndex};
use crate::layout::ponds::Pool;
use crate::point::Point;

use super::World;

/// How near a point is to a shore to be on it, in metres: rounding only.
const ON_THE_SHORE: f64 = 1e-6;

pub(super) struct Water<'a> {
    /// The centre lines of water lines and the shores and outlines, each with its half width and whether it is a
    /// sheltered shore of the sea with a wood on it (`Surface::distance_to_a_wood_s_sheltered_shore`).
    index: SegmentIndex,
    half_widths: Vec<f64>,
    tidal: Vec<bool>,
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
        let mut tidal = Vec::new();
        let mut add = |points: &[Point], closed: bool, half_width: f64, sheltered_shore: bool| {
            segments.extend(segments_of(points, closed, half_widths.len()));
            half_widths.push(half_width);
            tidal.push(sheltered_shore);
        };
        for line in world.lines.iter().filter(|line| line.family.is_water()) {
            add(&line.points, line.closed, line.width / 2.0, false);
        }
        let is_open_water = |ground| matches!(rules(ground).role, Role::OpenWater(_));
        for (place, chain) in
            world.chains.iter().enumerate().filter(|(_, chain)| {
                is_open_water(chain.grounds.0) || is_open_water(chain.grounds.1)
            })
        {
            if !world.surface.is_a_salt_shore(place) {
                add(&chain.line, chain.closed, 0.0, false);
                continue;
            }
            // a shore of the sea segment by segment: only its sheltered stretches with a wood on them may be hung over
            for segment in segments_of(&chain.line, chain.closed, place) {
                let middle = (segment.start + segment.end) * 0.5;
                let sheltered = world
                    .surface
                    .distance_to_a_wood_s_sheltered_shore(middle, ON_THE_SHORE)
                    < ON_THE_SHORE;
                add(&[segment.start, segment.end], false, 0.0, sheltered);
            }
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
            add(&pool.outline, true, 0.0, false);
        }
        let widest_half = half_widths.iter().copied().fold(0.0, f64::max);
        Water {
            index: SegmentIndex::new(world.bounds, segments),
            half_widths,
            tidal,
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
        self.comes_within_past_the_tide(point, clearance, clearance)
    }

    /// The same, with a creek's shore asked only within `tidal_clearance` of `point`: what a tree that may
    /// hang over the tide is asked.
    pub(super) fn comes_within_past_the_tide(
        &self,
        point: Point,
        clearance: f64,
        tidal_clearance: f64,
    ) -> bool {
        let mut near = false;
        self.index.near(
            point,
            clearance.max(tidal_clearance) + self.widest_half,
            |segment| {
                let edge = segment.distance(point) - self.half_widths[segment.owner];
                let asked = if self.tidal[segment.owner] {
                    tidal_clearance
                } else {
                    clearance
                };
                near |= edge <= asked;
            },
        );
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
