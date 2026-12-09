//! What is scattered over the regions: pools (the puddles of damp meadows, the
//! pools of bogs), trees, the rows of trees along planted lines, and clumps of reeds.
//!
//! Pools and trees are fixed to the world: a grid of cells, each holding one
//! candidate at a place and with a size taken from the cell's hash and the seed.
//! Which cells a map covers does not change what is in a cell. Pools are placed
//! first and trees keep clear of them, and of every other water. Reeds follow the water.

mod grid;
mod pools;
mod reeds;
mod row;
mod trees;
mod water;

use crate::layout::chains::Chain;
use crate::layout::height::Surface;
use crate::layout::lines::Line;
use crate::layout::path::Path;
use crate::layout::ponds::Pool;
use crate::layout::regions::Region;
use crate::layout::warp::Warp;
use crate::point::Point;

pub(crate) use reeds::REED_HEIGHT;
pub(crate) use trees::{Tree, TreeClass};

/// What the scatter looks at: the layout so far.
pub(crate) struct World<'a> {
    pub(crate) regions: &'a [Region],
    pub(crate) chains: &'a [Chain],
    pub(crate) lines: &'a [Line],
    pub(crate) ponds: &'a [Pool],
    pub(crate) path: Option<&'a Path>,
    pub(crate) warp: &'a Warp,
    pub(crate) surface: &'a Surface,
    pub(crate) seed: u64,
    /// The lowest and the highest corner of the map, in metres.
    pub(crate) bounds: (Point, Point),
}

#[derive(Debug)]
pub(crate) struct Scatter {
    pub(crate) pools: Vec<Pool>,
    pub(crate) trees: Vec<Tree>,
    /// Where the clumps of reeds are.
    pub(crate) reeds: Vec<Point>,
}

pub(crate) fn build(world: &World) -> Scatter {
    let pools = pools::build(world);
    let water = water::Water::new(world, &pools);
    let mut trees = trees::build(world, &pools, &water);
    trees.extend(row::build(world, &water));
    let reeds = reeds::build(world);
    Scatter {
        pools,
        trees,
        reeds,
    }
}
