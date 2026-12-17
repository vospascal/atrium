//! What is scattered over the regions: pools (the puddles of damp meadows, the
//! pools of bogs), trees, the rows of trees along planted lines, clumps of reeds, and drifts of heather and
//! marram.
//!
//! Pools and trees are fixed to the world: a grid of cells, each holding one
//! candidate at a place and with a size taken from the cell's hash and the seed.
//! Which cells a map covers does not change what is in a cell. Pools are placed
//! first and trees keep clear of them, and of every other water. Reeds follow the water.

mod drifts;
mod dune_grass;
mod grid;
mod heather;
mod marram;
mod nearby;
mod pools;
mod reeds;
mod row;
mod trees;
mod water;

use crate::drift::Drift;
use crate::layout::chains::Chain;
use crate::layout::height::Surface;
use crate::layout::lines::Line;
use crate::layout::path::Path;
use crate::layout::ponds::Pool;
use crate::layout::regions::Region;
use crate::layout::warp::Warp;
use crate::point::Point;
use crate::steps::Clock;

pub(crate) use pools::Candidate;
pub(crate) use reeds::REED_HEIGHT;
pub(crate) use trees::{Tree, TreeClass};

/// What the scatter looks at: the layout so far.
pub(crate) struct World<'a> {
    pub(crate) regions: &'a [Region],
    pub(crate) chains: &'a [Chain],
    pub(crate) lines: &'a [Line],
    pub(crate) ponds: &'a [Pool],
    /// Every path: the generated one and the drawn ways.
    pub(crate) paths: &'a [Path],
    pub(crate) warp: &'a Warp,
    pub(crate) surface: &'a Surface,
    pub(crate) seed: u64,
    /// The lowest and the highest corner of the map, in metres.
    pub(crate) bounds: (Point, Point),
}

#[derive(Debug)]
pub(crate) struct Scatter {
    /// Every pool that may be made, kept for a layout of the same ground with other ways.
    pub(crate) candidates: Vec<pools::Candidate>,
    pub(crate) pools: Vec<Pool>,
    pub(crate) trees: Vec<Tree>,
    /// Where the clumps of reeds are.
    pub(crate) reeds: Vec<Point>,
    /// Where the heather grows on the heaths, the marram on the dunes and the grey dune grass behind them: the
    /// heather's drifts, then the marram's, then the dune grass's.
    pub(crate) drifts: Vec<Drift>,
}

/// The pools, trees, reeds and drifts of plants of `world`. `of_the_ground` is what a scatter of this world's
/// ground with other paths found that the paths do not change, when there was one: every pool that may be made
/// (`Scatter::candidates`), of which the pools are made here, and the drifts (`Scatter::drifts`), which keep off
/// the water and the wrong ground and not off a path, and are taken as they are. Laying the drifts asks the
/// height of the ground at a dozen places of every lobe, and was 45 of the 54 ms the layout of a drawn way took
/// on a 70 by 70 map.
pub(crate) fn build(
    world: &World,
    of_the_ground: Option<(Vec<pools::Candidate>, Vec<Drift>)>,
    clock: &mut Clock,
) -> Scatter {
    let nearby = nearby::Nearby::new(world);
    let (candidates, drifts) = match of_the_ground {
        Some((candidates, drifts)) => (candidates, Some(drifts)),
        None => (pools::candidates(world, &nearby), None),
    };
    let pools = pools::build(&candidates, &nearby);
    clock.step("pools");
    let water = water::Water::new(world, &pools);
    let mut trees = trees::build(world, &nearby, &pools, &water);
    clock.step("trees");
    trees.extend(row::build(world, &water));
    clock.step("rows of trees");
    let reeds = reeds::build(world, &nearby);
    clock.step("reeds");
    let drifts = drifts.unwrap_or_else(|| {
        let mut drifts = heather::build(world, &nearby);
        clock.step("heather");
        drifts.extend(marram::build(world, &nearby));
        clock.step("marram");
        drifts.extend(dune_grass::build(world, &nearby));
        clock.step("dune grass");
        drifts
    });
    Scatter {
        candidates,
        pools,
        trees,
        reeds,
        drifts,
    }
}
