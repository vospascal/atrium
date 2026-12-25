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
//! 7. `bars`: the sandbanks of a mouth that is wide for its depth, made islands in the lake's
//!    region before the height is taken;
//! 8. `height`: the surface, and the lakes and the bed they shape;
//! 9. `path`: the walking path the generator makes, over the heights (it costs more the steeper it
//!    climbs, and takes no stretch steeper than a person walks), and the ways a person drew, their
//!    gates and bridges; the heights do not read it;
//! 10. `scatter`: pools, trees, reeds, and drifts of heather and marram.

mod bars;
mod beds;
mod chains;
mod creeks;
mod curve;
mod fields;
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
mod props;
mod regions;
mod scatter;
mod sixths;
mod valleys;
mod warp;

use std::sync::{Arc, OnceLock};

use crate::api::TileMap;
use crate::hex::Hex;
use crate::kinds::TileKind;
use crate::lift::Lift;
use crate::point::Point;
use crate::steps::{Clock, StepTimes};

pub(crate) use beds::{across as bed_across, DIRECTIONS as BED_DIRECTIONS};
pub(crate) use chains::Chain;
pub(crate) use fields::ROW_DIRECTIONS;
pub(crate) use fields::TOLD as TRAMLINE_TOLD;
use height::Rises;
pub(crate) use height::{
    Circulation, Contour, Earlier, Relief, Samples, Surface, DEPTH_CAP, TRICKLE,
};
pub use height::{
    CurrentTides, SeaCurrent, ANGLED_TIDES, CURRENT_LEAST_STIRRING, CURRENT_WAVE_HEIGHT,
    UPSTREAM_AGES,
};
pub(crate) use index::{spot, PathIndex, Segment, SegmentIndex, SLACK};
pub(crate) use lakes::{Field as LakeField, Lakes};
use lakes::{Memo, Solves};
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
    /// What walking each hex costs, as the generated path's search measured it (none without one),
    /// for the layout after an edit (`path::Measured`).
    pub(crate) walking: path::Measured,
    pub(crate) trees: Vec<Tree>,
    /// Where the clumps of reeds are.
    pub(crate) reeds: Vec<Point>,
    /// Where the heather grows on the heaths and the marram on the dunes.
    pub(crate) drifts: Vec<crate::drift::Drift>,
    /// The height of every point of the map.
    pub(crate) surface: Surface,
    /// How the water of the lakes moves.
    pub(crate) lakes: Lakes,
    /// How many tiles of the map are raised and how many are lowered.
    raised_tiles: usize,
    lowered_tiles: usize,
    relief: OnceLock<Relief>,
    /// The fields of the crop and their tramlines, found when first asked for: they end at the paths too.
    fields: OnceLock<fields::Fields>,
    bulb_fields: OnceLock<beds::BulbFields>,
    /// The fences, gates, stiles, bridges and posts, found when first asked for: they follow the paths too.
    props: OnceLock<Vec<crate::prop::Prop>>,
    /// The current the waves drive along the beaches, solved on the relief when first asked for.
    currents: OnceLock<Option<Arc<height::Circulation>>>,
    /// Every solve of the lakes this layout was made with, for the layout after an edit (`lakes::Memo`).
    lake_solves: Solves,
    /// What the scatter and a drawn way are laid with, and every pool that may be made whatever
    /// the paths, kept for the next layout of the same ground with other ways (`Kept`).
    warp: warp::Warp,
    pool_candidates: Vec<scatter::Candidate>,
    /// How many of `drifts` each cell of each plant's grid has, for the layout after an edit
    /// (`scatter::Earlier`).
    drift_cells: Vec<scatter::DriftCells>,
    /// How many of the lakes' solves were taken from the layout before and not solved.
    #[cfg(test)]
    pub(crate) lake_solves_taken: usize,
    /// The map without its ways, and the seed: what the layout is of, but for the ways.
    ground: TileMap,
    seed: u64,
    /// A number for the ground this layout was laid out on, the same for every layout made on it
    /// from what was kept (`timed_after`) and another for every layout made whole: pieces cut of
    /// layouts with the same number have the same heights, grounds and water under the same drawing.
    ground_id: u64,
}

/// What a layout made whole takes of the layout of another ground, the one before an edit: the
/// lakes' solves, of which those of the same basins are taken (`lakes::Memo`), and the drifts of
/// plants with their cells and the prints of the surface they were laid on, of which those are
/// taken that stand where the surface is what it was (`scatter::Earlier`), and what walking each hex was
/// measured to cost, of which a hex's is taken where its warped line and the surface are what they were
/// (`path::Measured`).
#[derive(Debug)]
struct OfAnotherGround {
    solves: Solves,
    prints: height::Prints,
    drifts: Vec<crate::drift::Drift>,
    drift_cells: Vec<scatter::DriftCells>,
    walking: path::Measured,
}

/// What a layout hands on to the layout of the next map before its own pieces are cut (`Layout::timed_ahead`):
/// what a layout made whole takes of the one before, and the ground it was laid on, by which a next map that
/// differs only in its ways is told.
#[derive(Debug)]
pub struct Ahead(Box<HandedOn>);

#[derive(Debug)]
struct HandedOn {
    ground: TileMap,
    seed: u64,
    before: OfAnotherGround,
}

/// A layout made ahead (`Layout::timed_ahead`): made before the pieces of the layout before it were cut. It
/// is a layout to cut pieces of only once what was kept of that one is there (`after`).
#[derive(Debug)]
pub struct LaidAhead {
    layout: Layout,
}

impl LaidAhead {
    /// What the layout of the next map takes of this one.
    pub fn ahead(&self) -> Ahead {
        self.layout.ahead()
    }

    /// The layout, now that the pieces of the one before it are cut and `kept` is what was kept of that one
    /// (`None` for the first): `kept` is left as `timed_after` leaves it, to hand to this layout's
    /// `pieces_timed_after`.
    pub fn after(self, kept: Option<&mut Kept>) -> Layout {
        if let Some(kept) = kept {
            if let Some(ground) = kept.ground.take() {
                kept.currents = ground.of_another().1;
            }
        }
        self.layout
    }
}

/// The number of the next ground laid out whole (`Layout::ground_id`).
static NEXT_GROUND: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// What is kept of a layout for the next layout of nearly the same map (`Layout::kept`). It
/// holds the heights sampled every metre twice, 16 bytes a square metre of the map's box: as the
/// samples a next layout takes again only where its surface differs, and whole, with the layout
/// but for its paths and what keeps clear of them, for a next map that differs only in its ways.
#[derive(Debug)]
pub struct Kept {
    relief: Option<Earlier>,
    ground: Option<Ground>,
    /// The sea's current of the layout before, once its ground was found not to be the next map's:
    /// the next layout takes it when it is solved from the same (`Layout::currents_after`).
    currents: Option<Arc<height::Circulation>>,
}

impl Kept {
    /// How many bytes are kept of the heights, both times, and of the lakes' solves. For a program that
    /// says where its memory is.
    pub fn held_bytes(&self) -> u64 {
        let earlier = self.relief.as_ref().map_or(0, Earlier::held_bytes)
            + self
                .ground
                .as_ref()
                .map_or(0, |ground| ground.lake_solves.held_bytes());
        let whole = self
            .ground
            .as_ref()
            .and_then(|ground| ground.relief.get())
            .map_or(0, |relief| {
                relief.samples.columns() * relief.samples.rows() * std::mem::size_of::<f64>()
            });
        (earlier + whole) as u64
    }
}

/// A layout without its paths, trees, reeds and pools: what a drawn way does not change, since a
/// way is laid on the water and the ground and only the scatter keeps clear of it.
#[derive(Debug)]
struct Ground {
    map: TileMap,
    seed: u64,
    hexes: Vec<(Hex, TileKind)>,
    bounds: (Point, Point),
    regions: Vec<Region>,
    chains: Vec<Chain>,
    ponds: Vec<Pool>,
    lines: Vec<Line>,
    generated: Option<Path>,
    walking: path::Measured,
    surface: Surface,
    lakes: Lakes,
    lake_solves: Solves,
    raised_tiles: usize,
    lowered_tiles: usize,
    warp: warp::Warp,
    candidates: Vec<scatter::Candidate>,
    /// The drifts of heather, marram and dune grass, and how many each cell of each plant's grid
    /// has: they keep off the water and not off a path.
    drifts: Vec<crate::drift::Drift>,
    drift_cells: Vec<scatter::DriftCells>,
    /// The heights sampled every metre, when they were taken: the same for the same ground.
    relief: OnceLock<Relief>,
    /// The sea's current, when it was solved: the same for the same ground.
    currents: OnceLock<Option<Arc<height::Circulation>>>,
    id: u64,
}

impl Ground {
    /// What a layout made whole on another ground takes of this one, and the sea's current solved on it, if
    /// it was: the pieces of that layout take it when it is solved from the same.
    fn of_another(self) -> (OfAnotherGround, Option<Arc<height::Circulation>>) {
        (
            OfAnotherGround {
                solves: self.lake_solves,
                prints: self.surface.prints().clone(),
                drifts: self.drifts,
                drift_cells: self.drift_cells,
                walking: self.walking,
            },
            self.currents.into_inner().flatten(),
        )
    }
}

impl Layout {
    /// The layout of `map` for `seed`. The same map and seed always give
    /// the same layout.
    pub fn new(map: &TileMap, seed: u64) -> Layout {
        Layout::timed(map, seed).0
    }

    /// The layout of `map` for `seed` with no rock at any cliff's foot (`height/reefs.rs`).
    #[cfg(test)]
    pub(crate) fn bare_of_reefs(map: &TileMap, seed: u64) -> Layout {
        let mut layout = Layout::new(map, seed);
        layout.surface.clear_reefs();
        layout
    }

    /// The layout of `map` for `seed`, as `new` makes it, and how long each of its steps took.
    pub fn timed(map: &TileMap, seed: u64) -> (Layout, StepTimes) {
        Layout::timed_after(map, seed, None)
    }

    /// The layout of `map` for `seed`, as `timed` makes it, with what was `kept` of the layout
    /// before: when the map differs from that one only in its ways, its water, ground and heights
    /// are taken from it and only the paths and the scatter (the pools, trees and reeds, which keep
    /// clear of the paths) are made again (Pascal 2026-12-13: a drawn path took 190 ms to the
    /// screen, 88 of them the layout made whole again). The layout is the same either way.
    ///
    /// Of any other map the layout is made whole, and takes of the one before what is solved from the
    /// same: a lake whose basin is what it was (`lakes::Memo`), here, and the sea's current when the
    /// pieces are cut (`currents_after`).
    pub fn timed_after(map: &TileMap, seed: u64, kept: Option<&mut Kept>) -> (Layout, StepTimes) {
        let ground_map = map.with_ways(Vec::new());
        let mut kept = kept;
        let earlier = kept.as_mut().and_then(|kept| kept.ground.take());
        match earlier {
            Some(ground) if ground.seed == seed && ground.map == ground_map => {
                Layout::with_ways_on(map, ground)
            }
            other => {
                let before = other.map(|ground| {
                    let (before, currents) = ground.of_another();
                    if let Some(kept) = kept {
                        kept.currents = currents;
                    }
                    before
                });
                Layout::made_whole(map, seed, ground_map, before)
            }
        }
    }

    /// What the layout of the next map takes of this one, as it is before its pieces are cut: copies, since the
    /// pieces are cut of this layout while that one is made (the lakes' solves, the surface's prints and the
    /// drifts with their cells: a few megabytes of a 70x70 map).
    pub(crate) fn ahead(&self) -> Ahead {
        Ahead(Box::new(HandedOn {
            ground: self.ground.clone(),
            seed: self.seed,
            before: OfAnotherGround {
                solves: self.lake_solves.clone(),
                prints: self.surface.prints().clone(),
                drifts: self.drifts.clone(),
                drift_cells: self.drift_cells.clone(),
                walking: self.walking.clone(),
            },
        }))
    }

    /// The layout of `map` for `seed` made ahead: with what the layout before handed on (`LaidAhead::ahead`;
    /// `None` for the first), so before the pieces of that one are cut, which `timed_after` has to wait for
    /// (Pascal 2026-12-17: a tile painted while the one before was still being made waited for all of it). The
    /// layout is the same either way. A map that differs from the one before only in its ways is not made
    /// here: its layout is the ground of that one, heights and all, so it is `timed_after`'s, and `before` is
    /// given back, as good for the layout after as it was.
    pub fn timed_ahead(
        map: &TileMap,
        seed: u64,
        before: Option<Ahead>,
    ) -> Result<(LaidAhead, StepTimes), Ahead> {
        let ground_map = map.with_ways(Vec::new());
        let before = match before {
            Some(ahead) if ahead.0.seed == seed && ahead.0.ground == ground_map => {
                return Err(ahead)
            }
            other => other.map(|ahead| ahead.0.before),
        };
        let (layout, steps) = Layout::made_whole(map, seed, ground_map, before);
        Ok((LaidAhead { layout }, steps))
    }

    /// The layout of `map` on `ground`, the layout of the same map without ways: its paths and
    /// what keeps clear of them made again.
    fn with_ways_on(map: &TileMap, ground: Ground) -> (Layout, StepTimes) {
        let mut clock = Clock::new();
        let Ground {
            map: ground_map,
            seed,
            hexes,
            bounds,
            regions,
            chains,
            ponds,
            lines,
            generated,
            walking,
            surface,
            lakes,
            lake_solves,
            raised_tiles,
            lowered_tiles,
            warp,
            candidates,
            drifts,
            drift_cells,
            relief,
            currents,
            id,
        } = ground;
        // the heights are the ground's: taken over whole, nothing sampled for this layout
        let mut relief = relief;
        if let Some(taken) = relief.get_mut() {
            taken.taken_over(id);
        }
        let paths: Vec<Path> = generated
            .into_iter()
            .chain(
                map.ways()
                    .iter()
                    .map(|way| path::drawn(way, &lines, &chains)),
            )
            .collect();
        clock.step("path");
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
            scatter::Earlier::OfTheGround {
                candidates,
                drifts,
                drift_cells,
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
            walking,
            trees: scattered.trees,
            reeds: scattered.reeds,
            drifts: scattered.drifts,
            surface,
            lakes,
            raised_tiles,
            lowered_tiles,
            relief,
            fields: OnceLock::new(),
            bulb_fields: OnceLock::new(),
            props: OnceLock::new(),
            currents,
            lake_solves,
            #[cfg(test)]
            lake_solves_taken: 0,
            warp,
            pool_candidates: scattered.candidates,
            drift_cells: scattered.drift_cells,
            ground: ground_map,
            seed,
            ground_id: id,
        };
        (layout, clock.done())
    }

    /// The layout of `map` made from the start; `ground` is the map without its ways, and `before`
    /// what is taken of the layout before, of another ground (`OfAnotherGround`).
    fn made_whole(
        map: &TileMap,
        seed: u64,
        ground: TileMap,
        before: Option<OfAnotherGround>,
    ) -> (Layout, StepTimes) {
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
        let (hills, valleys) = lifts::build(map, &grounds, seed);
        clock.step("hills");
        // the borders behind the sand beaches are moved before anything is made of the chains
        let walls = height::BackWalls::cut(&mut chains, &hills, seed, bounds);
        let mut regions = regions::build(&grounds, &patches, &chains);
        clock.step("regions");
        let hex_list: Vec<Hex> = map.hexes().map(|(hex, _)| hex).collect();
        flow::decide(&mut lines, &regions, &chains, &ponds, &hex_list, seed);
        clock.step("flow");
        // The sandbanks of a wide mouth come after the flow of the lines, which is decided as if they
        // were not there, as they are in the water where it does not go.
        let bars = bars::build(&regions, &chains, &lines, seed);
        bars::attach(&bars, &mut regions, &mut chains);
        clock.step("bars");

        let surface = Surface::new(
            &regions,
            &chains,
            &lines,
            &ponds,
            bounds,
            height::Setting {
                seed,
                days_since_storm: map.days_since_storm(),
            },
            Rises {
                hills,
                bars,
                valleys,
                walls,
            },
        );
        clock.step("surface");
        // the lakes' flow, and through a river's mouth the bed it shapes in rounds, solved again each
        // round (`height/scour.rs`)
        let (solves, before) = match before {
            Some(OfAnotherGround {
                solves,
                prints,
                drifts,
                drift_cells,
                walking,
            }) => (Some(solves), Some((prints, drifts, drift_cells, walking))),
            None => (None, None),
        };
        let memo = Memo::after(solves);
        let (surface, lakes) = surface.shaped(
            bounds,
            &lines,
            |surface, low_water| {
                Lakes::new(&regions, &lines, surface, &hex_list, seed, low_water, &memo)
            },
            Lakes::velocity,
        );
        #[cfg(test)]
        let lake_solves_taken = memo.taken();
        let lake_solves = memo.done();
        clock.step("lakes and the bed they shape");
        // where the surface may differ from the layout's before, which what was made of it is taken by
        let changed = before
            .as_ref()
            .map(|(prints, ..)| surface.prints().changed_since(prints, bounds));
        // the path after the heights, which it walks over; they do not read it
        let (generated, walking) = if map.has_generated_path() {
            path::build(
                &grounds,
                &links,
                &lines,
                &chains,
                &path::Ground {
                    height: &|point| surface.height_near(point),
                    warp: &warp,
                    earlier: before.as_ref().zip(changed.as_ref()).map(
                        |((_, _, _, walking), changed)| path::Earlier {
                            measured: walking,
                            changed,
                        },
                    ),
                },
                seed,
            )
        } else {
            (None, path::Measured::default())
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
            match (&before, changed) {
                (Some((_, drifts, drift_cells, _)), Some(changed)) => {
                    scatter::Earlier::OfAnotherGround {
                        drifts,
                        drift_cells,
                        changed,
                    }
                }
                _ => scatter::Earlier::Nothing,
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
            walking,
            trees: scattered.trees,
            reeds: scattered.reeds,
            drifts: scattered.drifts,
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
            fields: OnceLock::new(),
            bulb_fields: OnceLock::new(),
            props: OnceLock::new(),
            currents: OnceLock::new(),
            lake_solves,
            #[cfg(test)]
            lake_solves_taken,
            warp,
            pool_candidates: scattered.candidates,
            drift_cells: scattered.drift_cells,
            ground,
            seed,
            ground_id: NEXT_GROUND.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        };
        (layout, clock.done())
    }

    /// The number of the ground this layout was laid out on (`ground_id`).
    pub(crate) fn ground_id(&self) -> u64 {
        self.ground_id
    }

    /// The fields of the crop, cut by its water and paths, and the tramlines in them (`fields.rs`), found
    /// when first asked for.
    pub(crate) fn fields(&self) -> &fields::Fields {
        self.fields
            .get_or_init(|| fields::Fields::new(&self.regions, &self.lines, &self.paths, self.seed))
    }

    /// The fields of bulbs, cut by their water, paths and dikes, and the beds in them (`beds.rs`), found when
    /// first asked for.
    pub(crate) fn bulb_fields(&self) -> &beds::BulbFields {
        self.bulb_fields
            .get_or_init(|| beds::BulbFields::new(&self.regions, &self.lines, &self.paths))
    }

    /// The fences, gates, stiles, bridges and posts of the layout (`crate::prop`), found when first asked
    /// for.
    pub(crate) fn props(&self) -> &[crate::prop::Prop] {
        self.props.get_or_init(|| props::build(self))
    }

    /// What sampling the height on a 1 m grid shows. It is taken when first
    /// asked for, by the drawing or the summary, and not when the layout is
    /// made: a layout nobody draws never pays for it.
    pub(crate) fn relief(&self) -> &Relief {
        self.relief_after(None)
    }

    /// How fast the sea runs at `point`, east and north in metres a second: the current the waves drive
    /// along a sandy beach, along its trough to its muis and out through them (`height/circulation.rs`);
    /// still everywhere else.
    pub(crate) fn sea_flow(&self, point: Point) -> [f64; 2] {
        self.currents()
            .map_or([0.0, 0.0], |currents| currents.flow(point))
    }

    /// What the sea's current at `point` is made of, for a consumer's tide and sea (`SeaCurrent`): nothing
    /// where the waves of no sandy beach drive it.
    pub(crate) fn sea_current(&self, point: Point) -> SeaCurrent {
        self.currents()
            .map_or_else(SeaCurrent::default, |currents| currents.parts(point))
    }

    /// How shallow the bed was that the sea's water at `point` went over, between each two of
    /// `UPSTREAM_AGES` seconds ago, as `height::Circulation::upstream` says.
    pub(crate) fn sea_upstream(&self, point: Point) -> [Option<f64>; 2] {
        self.currents()
            .map_or([None; 2], |currents| currents.upstream(point))
    }

    pub(crate) fn currents(&self) -> Option<&height::Circulation> {
        self.currents_after(None)
    }

    /// The sea's current, as `currents` gives it, taken with what was `kept` of an earlier layout: its
    /// current is this layout's when both are solved from the same (`Circulation::solve`). Only the
    /// first asking takes it, so this is asked before anything else asks for the current.
    pub(crate) fn currents_after(&self, kept: Option<&Kept>) -> Option<&height::Circulation> {
        self.currents
            .get_or_init(|| {
                self.surface.circulation(
                    &self.relief().samples,
                    kept.and_then(|kept| kept.currents.as_ref()),
                )
            })
            .as_deref()
    }

    /// The sea's current, as `currents` gives it, to hold on to: a later layout's current is this one
    /// when it is the same `Arc` (`Circulation::solve`).
    pub(crate) fn currents_shared(&self) -> Option<Arc<height::Circulation>> {
        self.currents();
        self.currents.get().cloned().flatten()
    }

    /// Whether the sea's current was taken from `kept` and not solved: for the tests of what is kept.
    #[cfg(test)]
    pub(crate) fn currents_taken_from(&self, kept: &Kept) -> bool {
        match (self.currents.get(), &kept.currents) {
            (Some(Some(mine)), Some(theirs)) => Arc::ptr_eq(mine, theirs),
            _ => false,
        }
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

    /// What is kept of this layout for the next one of nearly the same map, after an edit: hand
    /// it to `timed_after` and then to `pieces_timed_after` of that layout, which then make again
    /// only what the edit reaches: the heights sampled every metre where the surface changed (none
    /// are kept of a layout whose pieces were never cut), and of a map that differs only in its
    /// ways, nothing but the paths and the scatter that keeps off them (the pools, the trees and
    /// the reeds; not the drifts), the heights taken over whole.
    pub fn kept(self) -> Kept {
        let Layout {
            hexes,
            bounds,
            regions,
            chains,
            ponds,
            lines,
            paths,
            walking,
            surface,
            lakes,
            lake_solves,
            raised_tiles,
            lowered_tiles,
            relief,
            currents,
            warp,
            pool_candidates,
            drifts,
            drift_cells,
            ground,
            seed,
            ground_id,
            ..
        } = self;
        let earlier = relief
            .get()
            .map(|relief| relief.kept(surface.prints().clone(), ground_id));
        let generated = ground
            .has_generated_path()
            .then(|| paths.into_iter().next())
            .flatten();
        Kept {
            relief: earlier,
            currents: None,
            ground: Some(Ground {
                map: ground,
                seed,
                hexes,
                bounds,
                regions,
                chains,
                ponds,
                lines,
                generated,
                walking,
                surface,
                lakes,
                lake_solves,
                raised_tiles,
                lowered_tiles,
                warp,
                candidates: pool_candidates,
                drifts,
                drift_cells,
                relief,
                currents,
                id: ground_id,
            }),
        }
    }

    /// A line saying what the layout holds: hexes, how many are raised and
    /// lowered (when any are), regions, lines counted per
    /// kind present, ponds, the pools of bogs and damp meadows, tidal creeks,
    /// whether there is a path (and how many, when there are several), how many drawn ways have a stretch steeper
    /// than a person walks (when any have), the lowest and highest height, and how deep the deepest patches are.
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
        // a drawn way stays where it was drawn, also over ground steeper than a person walks: said here
        let too_steep = self
            .paths
            .iter()
            .filter(|way| way.drawn)
            .filter(|way| {
                path::steepest(&way.line, |point| self.surface.height_near(point))
                    .is_some_and(|(gradient, _)| gradient > path::STEEPEST)
            })
            .count();
        let steep = match too_steep {
            0 => String::new(),
            1 => ", 1 drawn way steeper than a person walks".to_owned(),
            count => format!(", {count} drawn ways steeper than a person walks"),
        };
        format!(
            "{} hexes{marked}, {} regions, {lines}, {} ponds, {} pools, {creeks} creeks, path: {}{steep}, height {:.1} to {:.1} m{deepest}",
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
