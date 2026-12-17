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
use crate::layout::height::{Changed, Surface};
use crate::layout::lines::Line;
use crate::layout::path::Path;
use crate::layout::ponds::Pool;
use crate::layout::regions::Region;
use crate::layout::warp::Warp;
use crate::point::Point;
use crate::steps::Clock;

pub(crate) use drifts::Cells as DriftCells;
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
    /// How many of those each cell of each plant's grid has, the plants in that order (`drifts::Cells`).
    pub(crate) drift_cells: Vec<DriftCells>,
}

/// What an earlier scatter found that this one may take.
pub(crate) enum Earlier<'a> {
    /// Nothing.
    Nothing,
    /// Of this world's ground with other paths, what the paths do not change: every pool that may be made
    /// (`Scatter::candidates`), of which the pools are made here, and the drifts with their cells, which keep
    /// off the water and the wrong ground and not off a path, and are taken as they are.
    OfTheGround {
        candidates: Vec<pools::Candidate>,
        drifts: Vec<Drift>,
        drift_cells: Vec<DriftCells>,
    },
    /// Of another ground: its drifts with their cells, and where this world's surface may differ from that
    /// ground's. A cell's drifts are taken where it does not (`drifts::lay`).
    OfAnotherGround {
        drifts: &'a [Drift],
        drift_cells: &'a [DriftCells],
        changed: Changed,
    },
}

/// The pools, trees, reeds and drifts of plants of `world`, with what `earlier` has of them taken and not made.
/// Laying the drifts asks the height of the ground at a dozen places of every lobe, and was 45 of the 54 ms the
/// layout of a drawn way took on a 70 by 70 map, and 40 ms of every painted tile.
pub(crate) fn build(world: &World, earlier: Earlier, clock: &mut Clock) -> Scatter {
    let nearby = nearby::Nearby::new(world);
    let (candidates, drifts, before) = match earlier {
        Earlier::Nothing => (None, None, None),
        Earlier::OfTheGround {
            candidates,
            drifts,
            drift_cells,
        } => (Some(candidates), Some((drifts, drift_cells)), None),
        Earlier::OfAnotherGround {
            drifts,
            drift_cells,
            changed,
        } => (None, None, Some((drifts, drift_cells, changed))),
    };
    let candidates = candidates.unwrap_or_else(|| pools::candidates(world, &nearby));
    let pools = pools::build(&candidates, &nearby);
    clock.step("pools");
    let water = water::Water::new(world, &pools);
    let mut trees = trees::build(world, &nearby, &pools, &water);
    clock.step("trees");
    trees.extend(row::build(world, &water));
    clock.step("rows of trees");
    let reeds = reeds::build(world, &nearby);
    clock.step("reeds");
    let (drifts, drift_cells) = drifts.unwrap_or_else(|| {
        // each plant's drifts of the layout before are those after the plants before it
        let before = before.as_ref().filter(|(_, cells, _)| cells.len() == 3);
        let mut begin = 0;
        let mut before_of = |plant: usize| {
            before.map(|(drifts, cells, changed)| {
                let from = begin;
                begin += cells[plant].drifts();
                drifts::Before {
                    changed,
                    cells: &cells[plant],
                    drifts: &drifts[from..begin],
                }
            })
        };
        let (mut drifts, heather) = heather::build(world, &nearby, before_of(0));
        clock.step("heather");
        let (laid, marram) = marram::build(world, &nearby, before_of(1));
        drifts.extend(laid);
        clock.step("marram");
        let (laid, dune_grass) = dune_grass::build(world, &nearby, before_of(2));
        drifts.extend(laid);
        clock.step("dune grass");
        (drifts, vec![heather, marram, dune_grass])
    });
    Scatter {
        candidates,
        pools,
        trees,
        reeds,
        drifts,
        drift_cells,
    }
}
