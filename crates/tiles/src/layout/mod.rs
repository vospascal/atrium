//! The layout: what a map turns into. `Layout::new` runs the steps in order,
//! and each step has its own file:
//!
//! 1. `links`: which way a line goes through each of its hexes, and `ground`:
//!    the ground map, what every sixth of every hex counts as (a line splits
//!    its hex into sides, each with the land beside it); `sixths` is the
//!    combinatorics of the sixths and the segments between them;
//! 2. `lines` (a plan first: the raw polylines of the straight lines) and
//!    `chains` (a plan first: which borders are laid out and run straight),
//!    then `curve` and `warp`: the splines and the one displacement every
//!    interior line goes through, held still along the rim, the straight lines
//!    and the laid-out borders;
//! 3. `chains`: the lines where grounds meet: grown ones through the doors,
//!    smoothed, laid-out ones as straight stretches, and line-borne ones along
//!    the lines themselves;
//! 4. `patches`: connected sixths of one ground, and `regions`: those with
//!    their rings;
//! 5. (`crate::meet`: what stands on a border, what a path needs to cross it);
//! 6. `ponds`, the streams, ditches, canals, dikes and willow lanes (`lines`), and `creeks`:
//!    the tidal creeks a marsh grows;
//! 7. `path`: the walking path the generator makes and the ways a person drew, their gates and bridges;
//! 8. `bars`: the sandbanks of a mouth that is wide for its depth, made islands in the lake's
//!    region before the height is taken;
//! 9. `scatter`: pools, trees and reeds.

mod bars;
mod chains;
mod creeks;
mod curve;
mod flow;
mod ground;
mod height;
mod index;
mod lakes;
mod lifts;
mod lines;
mod links;
mod patches;
mod path;
mod ponds;
mod regions;
mod scatter;
mod sixths;
mod warp;

use std::sync::OnceLock;

use crate::api::TileMap;
use crate::hex::Hex;
use crate::kinds::TileKind;
use crate::lift::Lift;
use crate::point::Point;
use crate::steps::{Clock, StepTimes};

pub(crate) use chains::Chain;
use height::Rises;
pub(crate) use height::{Contour, Earlier, Relief, Samples, Surface, DEPTH_CAP};
pub(crate) use index::{spot, PathIndex, Segment, SegmentIndex, SLACK};
pub(crate) use lakes::Lakes;
pub(crate) use lines::{Flow, Line, Origin};
pub(crate) use path::{CrossingKind, Path};
pub(crate) use ponds::{Pool, PoolIndex};
pub(crate) use regions::Region;
pub(crate) use scatter::{Tree, TreeClass, REED_HEIGHT};

/// A map made into regions, borders, water, a path and trees.
#[derive(Debug)]
pub struct Layout {
    /// Every hex of the map and its kind, sorted by hex (the order of the map's own table):
    /// a hex is looked up in it by halving.
    pub(crate) hexes: Vec<(Hex, TileKind)>,
    /// The lowest and the highest corner of the map, in metres.
    pub(crate) bounds: (Point, Point),
    pub(crate) regions: Vec<Region>,
    pub(crate) chains: Vec<Chain>,
    /// The pools of the pond hexes.
    pub(crate) ponds: Vec<Pool>,
    /// The pools of bogs and the puddles of damp meadows.
    pub(crate) pools: Vec<Pool>,
    pub(crate) lines: Vec<Line>,
    /// The paths: the one the generator makes first (none when the map has it erased), then each way
    /// drawn on the map, in the map's order.
    pub(crate) paths: Vec<Path>,
    pub(crate) trees: Vec<Tree>,
    /// Where the clumps of reeds are.
    pub(crate) reeds: Vec<Point>,
    /// The height of every point of the map.
    pub(crate) surface: Surface,
    /// How the water of the lakes moves.
    pub(crate) lakes: Lakes,
    /// How many tiles of the map are raised and how many are lowered.
    raised_tiles: usize,
    lowered_tiles: usize,
    relief: OnceLock<Relief>,
}

/// What is kept of a layout for the next layout of nearly the same map (`Layout::kept`). It
/// holds the heights sampled every metre, 8 bytes a square metre of the map's box.
#[derive(Debug)]
pub struct Kept {
    relief: Option<Earlier>,
}

impl Kept {
    /// How many bytes are kept. For a program that says where its memory is.
    pub fn held_bytes(&self) -> u64 {
        self.relief.as_ref().map_or(0, Earlier::held_bytes) as u64
    }
}

impl Layout {
    /// The layout of `map` for `seed`. The same map and seed always give
    /// the same layout.
    pub fn new(map: &TileMap, seed: u64) -> Layout {
        Layout::timed(map, seed).0
    }

    /// The layout of `map` for `seed`, as `new` makes it, and how long each of its steps took.
    pub fn timed(map: &TileMap, seed: u64) -> (Layout, StepTimes) {
        let mut clock = Clock::new();
        let links = links::Links::new(map, seed);
        clock.step("links");
        let grounds = ground::Grounds::new(map, &links);
        clock.step("ground");
        let plan = lines::Plan::new(&grounds, &links);
        clock.step("line plan");
        let patches = patches::Patches::new(&grounds);
        clock.step("patches");
        let borders = chains::Plan::new(&grounds, &patches, &links);
        clock.step("border plan");
        let mut held = plan.held_segments();
        held.extend(borders.held_segments());
        let warp = warp::Warp::new(map, seed, &held);
        clock.step("warp");

        let hexes: Vec<(Hex, TileKind)> = map.hexes().collect();
        let corners: Vec<Point> = hexes
            .iter()
            .flat_map(|(hex, _)| hex.corner_points())
            .collect();
        let bounds = (
            Point::new(
                corners
                    .iter()
                    .map(|corner| corner.x)
                    .fold(f64::INFINITY, f64::min),
                corners
                    .iter()
                    .map(|corner| corner.y)
                    .fold(f64::INFINITY, f64::min),
            ),
            Point::new(
                corners
                    .iter()
                    .map(|corner| corner.x)
                    .fold(f64::NEG_INFINITY, f64::max),
                corners
                    .iter()
                    .map(|corner| corner.y)
                    .fold(f64::NEG_INFINITY, f64::max),
            ),
        );

        clock.step("bounds");
        let mut lines = plan.into_lines(&warp);
        clock.step("lines");
        let ponds = ponds::build(&grounds, &warp);
        clock.step("ponds");
        lines.extend(creeks::build(&grounds, &warp, seed));
        clock.step("creeks");
        let mut chains = borders.build(&lines, &ponds, bounds, &warp);
        clock.step("chains");
        let mut regions = regions::build(&grounds, &patches, &chains);
        clock.step("regions");
        let hex_list: Vec<Hex> = map.hexes().map(|(hex, _)| hex).collect();
        flow::decide(&mut lines, &regions, &chains, &ponds, &hex_list, seed);
        clock.step("flow");
        let generated = if map.has_generated_path() {
            path::build(&grounds, &links, &lines, &chains, &warp, seed)
        } else {
            None
        };
        let paths: Vec<Path> = generated
            .into_iter()
            .chain(
                map.ways()
                    .iter()
                    .map(|way| path::drawn(way, &lines, &chains)),
            )
            .collect();
        clock.step("path");

        // The sandbanks of a wide mouth come last: the flow of the lines and the path are decided
        // as if they were not there, as they are in the water where neither goes.
        let bars = bars::build(&regions, &chains, &lines, seed);
        bars::attach(&bars, &mut regions, &mut chains);
        clock.step("bars");

        let hills = lifts::build(map, &grounds, seed);
        clock.step("hills");
        let surface = Surface::new(
            &regions,
            &chains,
            &lines,
            &ponds,
            bounds,
            seed,
            Rises { hills, bars },
        );
        clock.step("surface");
        let lakes = Lakes::new(&regions, &lines, &surface, &hex_list, seed);
        clock.step("lakes");
        let scattered = scatter::build(
            &scatter::World {
                regions: &regions,
                chains: &chains,
                lines: &lines,
                ponds: &ponds,
                paths: &paths,
                warp: &warp,
                surface: &surface,
                seed,
                bounds,
            },
            &mut clock,
        );
        let layout = Layout {
            hexes,
            bounds,
            regions,
            chains,
            ponds,
            pools: scattered.pools,
            lines,
            paths,
            trees: scattered.trees,
            reeds: scattered.reeds,
            surface,
            lakes,
            raised_tiles: map
                .lifted()
                .filter(|(_, lift)| *lift == Lift::Raised)
                .count(),
            lowered_tiles: map
                .lifted()
                .filter(|(_, lift)| *lift == Lift::Lowered)
                .count(),
            relief: OnceLock::new(),
        };
        (layout, clock.done())
    }

    /// What sampling the height on a 1 m grid shows. It is taken when first
    /// asked for, by the drawing or the summary, and not when the layout is
    /// made: a layout nobody draws never pays for it.
    pub(crate) fn relief(&self) -> &Relief {
        self.relief_after(None)
    }

    /// The relief, as `relief` gives it, taken with what was `kept` of an earlier layout: where
    /// the surface is what it was then, the heights are not sampled again. Only the first asking
    /// takes it, so this is asked before anything else asks for the relief.
    pub(crate) fn relief_after(&self, kept: Option<&Kept>) -> &Relief {
        self.relief.get_or_init(|| {
            Relief::take(
                &self.surface,
                self.bounds,
                kept.and_then(|kept| kept.relief.as_ref()),
            )
        })
    }

    /// What is kept of this layout for the next one of nearly the same map, after an edit:
    /// hand it to `pieces_timed_after` of that layout, which then makes again only what the
    /// edit reaches (today: the heights sampled every metre; the rest is made whole). Nothing is
    /// kept of a layout whose pieces were never cut.
    pub fn kept(self) -> Kept {
        let Layout {
            relief, surface, ..
        } = self;
        Kept {
            relief: relief
                .into_inner()
                .map(|relief| relief.kept(surface.into_prints())),
        }
    }

    /// A line saying what the layout holds: hexes, how many are raised and
    /// lowered (when any are), regions, lines counted per
    /// kind present, ponds, the pools of bogs and damp meadows, tidal creeks,
    /// whether there is a path (and how many, when there are several), the lowest and highest height, and how deep the
    /// deepest patches are.
    pub fn summary(&self) -> String {
        let laid = |line: &&Line| line.origin == Origin::Tiles;
        let per_kind: Vec<String> = TileKind::ALL
            .into_iter()
            .filter_map(|kind| {
                let count = self
                    .lines
                    .iter()
                    .filter(laid)
                    .filter(|line| line.kind == kind)
                    .count();
                (count > 0).then(|| format!("{count} {}", kind.name()))
            })
            .collect();
        let lines = if per_kind.is_empty() {
            "0 lines".to_owned()
        } else {
            let total = self.lines.iter().filter(laid).count();
            format!("{total} lines ({})", per_kind.join(", "))
        };
        let creeks = self.lines.len() - self.lines.iter().filter(laid).count();
        let relief = self.relief();
        let deepest = if relief.deepest.is_empty() {
            String::new()
        } else {
            let patches: Vec<String> = relief
                .deepest
                .iter()
                .map(|(kind, depth)| {
                    if *depth >= DEPTH_CAP {
                        format!("{} {DEPTH_CAP:.0}+ m", kind.name())
                    } else {
                        format!("{} {depth:.0} m", kind.name())
                    }
                })
                .collect();
            format!(", deepest: {}", patches.join(", "))
        };
        let marked: String = [
            (self.raised_tiles, "raised"),
            (self.lowered_tiles, "lowered"),
        ]
        .into_iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, name)| format!(", {count} {name}"))
        .collect();
        format!(
            "{} hexes{marked}, {} regions, {lines}, {} ponds, {} pools, {creeks} creeks, path: {}, height {:.1} to {:.1} m{deepest}",
            self.hexes.len(),
            self.regions.len(),
            self.ponds.len(),
            self.pools.len(),
            match self.paths.len() {
                0 => "no".to_owned(),
                1 => "yes".to_owned(),
                count => format!("yes, {count} of them"),
            },
            relief.lowest,
            relief.highest
        )
    }
}

#[cfg(test)]
mod tests;
