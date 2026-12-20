//! Shading: what the height looks like from above. A layer over the regions
//! and their patterns, under the contours, the borders, the lines, the path
//! and the trees.
//!
//! The height is read from the 1 m grid the relief takes (`Relief::samples`),
//! one square of the grid at a time, a *cell*:
//!
//! - On land the slope of a cell is not the slope of its four corners alone:
//!   it is the mean of the slopes of the nine cells round it, the middle one
//!   counted most (`smoothed_slope`), so that one rough cell does not make a
//!   block of its own. That gives the surface normal. The light comes from the
//!   north-west, 45 degrees above the horizon. A cell that faces it more than
//!   flat ground does is overlaid with white, one that faces away with black,
//!   flat ground with nothing. The strength grows from nothing at
//!   `DEAD_BRIGHTNESS` to all of it at `FULL_SHADE`, and is cut into
//!   `LAND_STEPS` steps each way, at most `MAX_LAND_OPACITY`: so many that
//!   the jump from one tone to the next is too small to see as an edge, and
//!   few enough that on a smooth hill no two neighbouring cells are more
//!   than one step apart.
//! - On open water and in ponds the cell is overlaid with a dark tint that
//!   grows with how far the bed is below the water, from nothing at the shore
//!   to `MAX_WATER_OPACITY` at the deepest bed that kind has (its rules). The
//!   water lines are too narrow for cells and have none.
//!
//! Neighbouring cells of one row with the same overlay are one strip, and all
//! the strips of one overlay are one path, so a hillside is a few hundred bytes
//! of path data and a flat field none at all. A cell that the rim of the map
//! cuts is cut to the map, hex by hex, the way the contours are cut to it.
//!
//! Each layer is blurred by half a metre (`SOFTEN`) and clipped to the map, so
//! that the corners of the 1 m strips do not show as stairs along a slope or a
//! shore and nothing of a layer reaches over the rim.
//!
//! What a cell is, and how strong, is decided by `hill_overlay` and
//! `water_overlay`, which read numbers and nothing else.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::sync::Arc;

use crate::hex::Hex;
use crate::kinds::{rules, Role, TileKind};
use crate::layout::{Layout, PoolIndex, Samples};
use crate::parallel::{in_parallel, runs};
use crate::point::{smoothstep, Point};

use super::cut::Window;
use super::drawing::Drawing;
use super::format::number;
use super::palette::{SHADE_DARK, SHADE_LIGHT, WATER_TINT};
use super::sheet::{Group, Paint, Part, PathShape, Shape};
use super::view::View;

/// How many rows of cells one job shades (see `parallel::runs`).
const ROWS_PER_JOB: usize = 8;

/// How many steps of strength the shading of land has, each way, and the tint
/// of water. A land step is `MAX_LAND_OPACITY / LAND_STEPS`, 0.025, which is
/// three levels of grey over a mid tone; the tint of water was five steps
/// and still is, a lake being a smooth bed that shows no squares.
const LAND_STEPS: u8 = 12;
const WATER_STEPS: u8 = 5;
/// How many steps a slufter's sand and its sea lavender have from the salt meadow to all sand or a whole drift:
/// as many as the land's shading, as with five the steps showed as rings round the mouth.
const SAND_STEPS: u8 = 12;
/// Sea lavender's flowers, a lilac, and how much of the meadow's green they cover in a whole drift: by eye from
/// Pascal's photograph of De Slufter in flower, where the drifts are purple with the green through (a paler
/// lilac over the green came out grey-brown).
const SEA_LAVENDER: &str = "#8f62c4";
const MAX_LAVENDER_OPACITY: f64 = 0.55;
/// Bare ground, where a kind that has a slope it is bare from (`TileKind::bare`, chalk's and slate's cliffs) is
/// steeper than that, in the kind's own tone. It shows from `BARE_FROM` times that slope and is whole from
/// `BARE_WHOLE` times it, in as many steps as the slufter's sand. Both are over the slope it is bare from, so no
/// turf is drawn pale: the map app paints a face itself from that slope with a crisp edge (its `rock.rs`), and a
/// tone that began under it showed as a white blur over the turf at chalk's brow and as a faint white on the
/// steepest turf between the downs' rings (0.95), seen through the picture's texels a metre wide.
const BARE_FROM: f64 = 1.3;
const BARE_WHOLE: f64 = 1.6;
/// The most opaque an overlay of land is, and of water.
const MAX_LAND_OPACITY: f64 = 0.30;
const MAX_WATER_OPACITY: f64 = 0.25;
/// How much brighter or darker than flat ground a surface is when it takes the
/// last step, as a fraction of the light. 0.5 is what a slope of 0.5 m per
/// metre facing away from the light has, so a dune's lee (0.7 at the steepest)
/// is all of it and a dike's bank (0.4) a little over half; at the 0.25 it was
/// calibrated to for the bank, everything over 0.17 m per metre on the dark
/// side was the one tone and a dune was a block.
const FULL_SHADE: f64 = 0.5;
/// What is brighter or darker than this has a tone at all, as a fraction of
/// the light: below it the ground is flat. The tone grows from nothing here, so
/// that there is no edge where the shading starts.
const DEAD_BRIGHTNESS: f64 = 0.02;
/// The direction towards the light: from the north-west, 45 degrees above the
/// horizon. x is east and y north.
const LIGHT: [f64; 3] = [-0.5, 0.5, std::f64::consts::FRAC_1_SQRT_2];
/// The standard deviation of the blur laid over the shading and the tints, in
/// metres: half a cell, enough to take the corners off the strips and no more.
pub(super) const SOFTEN: f64 = 0.5;
/// The identity of that blur in the document.
pub(super) const SOFTEN_ID: &str = "soften";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Tone {
    /// The sea's own fill, whole, over a slufter's floor where it lies under high water (`slufter.rs`): the
    /// sea comes in over it, though its ground is a marsh's. First, so the tints go over it.
    Sea,
    /// The sea's sand over a slufter's floor where it is dry, as much of it as is sand (`slufter.rs`): its
    /// plain by the mouth, over the marsh's fill. Before the shading of the land, which it takes the place of
    /// in its cells: the floor is all but flat.
    Sand,
    /// Sea lavender in flower over a slufter's salt meadow where it is dry, as far as it is in a drift
    /// (`slufter.rs`): purple over the green, as Pascal's photograph of De Slufter has it.
    Lavender,
    /// The bare ground of a kind where it is too steep for turf (`TileKind::bare`): the face of a cliff, in
    /// the kind's tone. It takes the place of the shading in its cells, as the slufter's sand does. The drawing
    /// has the face one colour, a top view; the map app paints a kind with a rock as a face over the picture
    /// (its `rock.rs`).
    Bare(TileKind),
    Light,
    Dark,
    Deep,
}

/// A tone and how strong it is, from 1 to `STEPS`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Overlay {
    tone: Tone,
    step: u8,
}

impl Overlay {
    fn fill(self) -> &'static str {
        match self.tone {
            Tone::Sea => rules(TileKind::Sea).fill,
            Tone::Sand => rules(TileKind::Sand).fill,
            Tone::Lavender => SEA_LAVENDER,
            Tone::Bare(kind) => {
                kind.bare()
                    .expect("a bare tone is of a kind that is bare")
                    .tone
            }
            Tone::Light => SHADE_LIGHT,
            Tone::Dark => SHADE_DARK,
            Tone::Deep => WATER_TINT,
        }
    }

    fn opacity(self) -> f64 {
        let (most, steps) = match self.tone {
            Tone::Sea => return 1.0,
            Tone::Sand | Tone::Bare(_) => (1.0, SAND_STEPS),
            Tone::Lavender => (MAX_LAVENDER_OPACITY, SAND_STEPS),
            Tone::Light | Tone::Dark => (MAX_LAND_OPACITY, LAND_STEPS),
            Tone::Deep => (MAX_WATER_OPACITY, WATER_STEPS),
        };
        f64::from(self.step) / f64::from(steps) * most
    }
}

/// What a cell is on: land, open water, or a pond. Each is its own layer of
/// the drawing, because the water lies over things that land does not.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Domain {
    Land,
    OpenWater,
    Pond,
}

impl Domain {
    /// Which of the three layers it is.
    fn layer(self) -> usize {
        match self {
            Domain::Land => 0,
            Domain::OpenWater => 1,
            Domain::Pond => 2,
        }
    }
}

/// A strip of cells, or a cell cut to the map: a polygon, already a part of the sheet (with its
/// box, found on the core that shaded the row), with an overlay. Its corners are where
/// the view puts them on the page, each at the height of the ground there, or of the water over
/// it: the sheet takes them as they are and they are held once. (As points of the map with a
/// height each, placed again for the sheet, the shading was held twice, and it is most of what
/// a drawing is made of.)
#[derive(Debug)]
struct Strip {
    overlay: Overlay,
    part: Part,
}

/// The shading's three layers as groups of the sheet: the land, the open water and the ponds.
pub(super) type Layers = [Option<Arc<Group>>; 3];

/// The shading of a layout, in its three layers.
#[derive(Debug, Default)]
pub(super) struct Shading {
    land: Vec<Strip>,
    open_water: Vec<Strip>,
    ponds: Vec<Strip>,
}

/// Where the ponds and the pools of a layout are: a cell in one is shaded as water, or not at all.
/// (Asking every pond and every pool for each of the 75 million cells of a map of a hundred
/// thousand tiles was most of the 52 s its shading took.)
struct Wet {
    ponds: PoolIndex,
    pools: PoolIndex,
}

impl Wet {
    fn of(layout: &Layout) -> Wet {
        Wet {
            ponds: PoolIndex::new(layout.bounds, &layout.ponds),
            pools: PoolIndex::new(layout.bounds, &layout.pools),
        }
    }
}

/// What reading one cell says.
struct Shaded {
    domain: Domain,
    overlay: Overlay,
    /// Whether all four corners are inside the map.
    whole: bool,
}

/// A run of whole cells in one row that have the same overlay.
struct Run {
    domain: Domain,
    overlay: Overlay,
    first: usize,
    last: usize,
}

/// The shading's layers as the pieces carry them to the next cut, with what says which run of
/// rows gave which of their parts: after an edit a run of rows whose ground is what it was takes
/// its strips from these layers and is not shaded again (`Kept::of`). Nothing of the shading is
/// held twice for it: a run's strips are found in the layers by counting.
#[derive(Debug, Clone)]
pub(super) struct Kept {
    pub(super) layers: Layers,
    /// The columns and the rows of the samples' grid the runs are of.
    grid: (usize, usize),
    /// The overlays of each layer's paths, in the order of the paths (weakest first, `paths`).
    overlays: [Vec<Overlay>; 3],
    /// Every run of `ROWS_PER_JOB` rows, from the first row on.
    runs: Vec<RunKept>,
    /// How many of the runs took their strips from the shading before.
    #[cfg(test)]
    pub(super) runs_taken: usize,
}

/// What is kept of one run of rows.
#[derive(Debug, Clone)]
struct RunKept {
    /// A print of the pools that reach the run's rows, in their order: a cell in a pool is not shaded.
    pools: u64,
    /// How many strips the run gave each overlay of each layer. A path's parts are the strips of
    /// its overlay run after run, so a run's are those after the ones of the runs before it.
    gave: Vec<((Domain, Overlay), usize)>,
}

impl Kept {
    /// The shading of the layout of `drawing`, placed as its view sees it. `earlier` is the
    /// shading of the pieces cut before, in the same view, and the number of the ground they were
    /// cut of.
    ///
    /// A run of rows is taken from `earlier` when all its strips are made of is what it was: the
    /// height, the ground, the ponds and the deepest bed at every cell of its rows and of the row
    /// each side that the slope is smoothed over, which the relief says of whole rows
    /// (`AsBefore::rows_as_on`: the heights are sampled again only where the surface differs, and
    /// this rests on the same prints), and the pools over it. Shading is 33 ns a cell and a 70 by
    /// 70 map has 18 million, 48 ms on 14 cores after every painted tile, though a tile changes
    /// the ground under a few hundred rows of 4,000.
    pub(super) fn of(drawing: &Drawing, earlier: Option<(&Kept, u64)>) -> Kept {
        let (layout, view) = (drawing.layout, drawing.view);
        let relief = layout.relief();
        let samples = &relief.samples;
        let wet = &Wet::of(layout);
        let grid = (samples.columns(), samples.rows());
        let jobs = runs(samples.rows().saturating_sub(1), ROWS_PER_JOB);
        let pools = pools_over(layout, samples, jobs.len());
        let earlier = earlier
            .filter(|(kept, _)| kept.grid == grid && kept.runs.len() == jobs.len())
            .zip(relief.as_before.as_ref())
            .map(|((kept, ground), as_before)| (kept, kept.starts(), ground, as_before));
        let numbered: Vec<(usize, &Range<usize>)> = jobs.iter().enumerate().collect();
        // A row is shaded on its own, from what each of its cells is to the runs and the corners
        // of its strips, on every core, a run of rows per job; the strips are then put into
        // their layers run by run, in order.
        #[cfg(test)]
        let runs_taken = std::sync::atomic::AtomicUsize::new(0);
        let shaded = in_parallel(&numbered, |(run, rows)| {
            if let Some((kept, starts, ground, as_before)) = &earlier {
                // a cell reads its own row of samples and the next, the slope those of the cells
                // of the row each side, and a sample just outside the map is the mean of those
                // round it, a row each side again
                let read = rows.start.saturating_sub(2)..rows.end + 3;
                if kept.runs[*run].pools == pools[*run] && as_before.rows_as_on(*ground, read) {
                    #[cfg(test)]
                    runs_taken.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    return kept.strips_of(*run, &starts[*run]);
                }
            }
            (*rows)
                .clone()
                .flat_map(|row| shade_row(layout, wet, samples, row, view))
                .collect::<Vec<(Domain, Strip)>>()
        });
        let mut shading = Shading::default();
        let mut kept_runs = Vec::with_capacity(shaded.len());
        let mut overlays: [BTreeSet<Overlay>; 3] = Default::default();
        for (strips, pools) in shaded.into_iter().zip(pools) {
            let mut gave: BTreeMap<(Domain, Overlay), usize> = BTreeMap::new();
            for (domain, strip) in strips {
                *gave.entry((domain, strip.overlay)).or_default() += 1;
                overlays[domain.layer()].insert(strip.overlay);
                shading.strips(domain).push(strip);
            }
            kept_runs.push(RunKept {
                pools,
                gave: gave.into_iter().collect(),
            });
        }
        Kept {
            layers: shading.layers(drawing),
            grid,
            overlays: overlays.map(|overlays| overlays.into_iter().collect()),
            runs: kept_runs,
            #[cfg(test)]
            runs_taken: runs_taken.into_inner(),
        }
    }

    /// This shading for pieces of the same ground with the same pools: all of it, as it is.
    pub(super) fn taken_whole(&self) -> Kept {
        Kept {
            #[cfg(test)]
            runs_taken: self.runs.len(),
            ..self.clone()
        }
    }

    /// How many runs of rows there are.
    #[cfg(test)]
    pub(super) fn runs(&self) -> usize {
        self.runs.len()
    }

    /// For each run, where its strips of each overlay it gave any to begin among the parts of
    /// that overlay's path: after those of the runs before it.
    fn starts(&self) -> Vec<Vec<usize>> {
        let mut given: BTreeMap<(Domain, Overlay), usize> = BTreeMap::new();
        self.runs
            .iter()
            .map(|run| {
                run.gave
                    .iter()
                    .map(|(of, count)| {
                        let given = given.entry(*of).or_default();
                        let start = *given;
                        *given += count;
                        start
                    })
                    .collect()
            })
            .collect()
    }

    /// The strips of run `run`, copied out of the layers; `starts` is where each of its overlays'
    /// begin (`starts`). They come overlay after overlay and not in the order the rows gave them,
    /// which is the same to the paths: each takes its own overlay's strips in the order they come.
    fn strips_of(&self, run: usize, starts: &[usize]) -> Vec<(Domain, Strip)> {
        let mut strips = Vec::new();
        for (((domain, overlay), count), start) in self.runs[run].gave.iter().zip(starts) {
            let layer = domain.layer();
            let path = self.overlays[layer]
                .binary_search(overlay)
                .expect("an overlay a run gave strips to is one of its layer's");
            let Some(Shape::Path(path)) = self.layers[layer]
                .as_ref()
                .and_then(|group| group.shapes.get(path))
            else {
                unreachable!("a layer has a path for each of its overlays")
            };
            strips.extend(path.parts[*start..start + count].iter().map(|part| {
                (
                    *domain,
                    Strip {
                        overlay: *overlay,
                        part: part.clone(),
                    },
                )
            }));
        }
        strips
    }
}

/// For each of `count` runs of `ROWS_PER_JOB` rows of cells, a print of the pools that may hold
/// the place a cell of the run is read at (its middle, or a corner where the rim cuts it), in the
/// order of the pools.
fn pools_over(layout: &Layout, samples: &Samples, count: usize) -> Vec<u64> {
    let mut prints = vec![0xcbf2_9ce4_8422_2325_u64; count];
    if count == 0 {
        return prints;
    }
    let bottom = samples.point(0, 0).y;
    let step = samples.point(0, 1).y - bottom;
    for pool in &layout.pools {
        // the rows of cells within its reach, and one more each side
        let row_of = |north: f64| ((north - bottom) / step).floor();
        let first = (row_of(pool.centre.y - pool.reach()) - 1.0).max(0.0) as usize / ROWS_PER_JOB;
        let last = (row_of(pool.centre.y + pool.reach()) + 1.0).max(0.0) as usize / ROWS_PER_JOB;
        let print = pool.print();
        for run in prints.iter_mut().take(last + 1).skip(first) {
            *run = (*run ^ print).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    prints
}

impl Shading {
    /// The shading of the layout of `drawing`, placed as its view sees it.
    pub(super) fn new(drawing: &Drawing) -> Shading {
        let (layout, view) = (drawing.layout, drawing.view);
        let samples = &layout.relief().samples;
        let wet = &Wet::of(layout);
        // A row is shaded on its own, from what each of its cells is to the runs and the corners
        // of its strips, on every core, a run of rows per job; the strips are then put into
        // their layers row by row, in order, as before.
        let shaded_rows = in_parallel(
            &runs(samples.rows().saturating_sub(1), ROWS_PER_JOB),
            |rows| {
                rows.clone()
                    .flat_map(|row| shade_row(layout, wet, samples, row, view))
                    .collect::<Vec<(Domain, Strip)>>()
            },
        );
        let mut shading = Shading::default();
        for (domain, strip) in shaded_rows.into_iter().flatten() {
            shading.strips(domain).push(strip);
        }
        shading
    }

    fn strips(&mut self, domain: Domain) -> &mut Vec<Strip> {
        match domain {
            Domain::Land => &mut self.land,
            Domain::OpenWater => &mut self.open_water,
            Domain::Pond => &mut self.ponds,
        }
    }

    /// The step a land cell is shaded with, as a signed number: positive where
    /// it is light, negative where it is dark, 0 where it has no tone (flat
    /// ground, or not land). The tests read a hill cell by cell with it.
    #[cfg(test)]
    pub(super) fn step_of_cell(
        layout: &Layout,
        samples: &Samples,
        column: usize,
        row: usize,
    ) -> i32 {
        match shade_cell(layout, &Wet::of(layout), samples, column, row) {
            Some(Shaded {
                domain: Domain::Land,
                overlay,
                ..
            }) => match overlay.tone {
                Tone::Light => i32::from(overlay.step),
                Tone::Dark | Tone::Deep => -i32::from(overlay.step),
                Tone::Sea | Tone::Sand | Tone::Lavender | Tone::Bare(_) => 0,
            },
            _ => 0,
        }
    }

    /// The three layers, which take the strips: the shading of the land, to lie over the land
    /// regions, the tint of the open water, to lie over its regions, and the tint of the ponds,
    /// to lie over their fills.
    pub(super) fn layers(self, drawing: &Drawing) -> Layers {
        [self.land, self.open_water, self.ponds]
            .map(|strips| softened(strips, drawing).map(Arc::new))
    }

    /// The definition of the blur the layers use, or nothing when there is
    /// nothing to blur.
    pub(super) fn definitions(&self) -> String {
        if self.land.is_empty() && self.open_water.is_empty() && self.ponds.is_empty() {
            return String::new();
        }
        format!(
            "<filter id=\"{SOFTEN_ID}\"><feGaussianBlur stdDeviation=\"{}\"/></filter>\n",
            number(SOFTEN)
        )
    }
}

/// The blur for a drawing of its own ground: over `region` and nothing but,
/// where the usual one is over the box of what it blurs. A piece has only some
/// of a layer, and a blur that stopped at the edge of what is left of it would
/// show a seam where the next piece begins.
pub(super) fn definition_over(region: &Window) -> String {
    format!(
        "<filter id=\"{SOFTEN_ID}\" filterUnits=\"userSpaceOnUse\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"><feGaussianBlur stdDeviation=\"{}\"/></filter>\n",
        number(region.low.x),
        number(region.low.y),
        number(region.high.x - region.low.x),
        number(region.high.y - region.low.y),
        number(SOFTEN)
    )
}

/// The hexes of the map that can reach into a cell of a metre with these corners: each hex
/// that holds a corner, and the hexes beside it. They come in the order the layout has its
/// hexes in, which is sorted, so that the pieces of a cut cell are written in the order they
/// were when every hex of the map was tried (that was 137 ms of a 780-tile drawing; this is 2).
fn hexes_near<'a>(layout: &'a Layout, square: &[Point]) -> impl Iterator<Item = Hex> + 'a {
    let near: BTreeSet<Hex> = square
        .iter()
        .map(|corner| Hex::containing(*corner))
        .flat_map(|hex| std::iter::once(hex).chain(hex.neighbours()))
        .collect();
    near.into_iter().filter(|hex| {
        layout
            .hexes
            .binary_search_by_key(hex, |(present, _)| *present)
            .is_ok()
    })
}

/// The pieces of a layer as paths, in a group that is blurred by `SOFTEN` and
/// then clipped to the map, so that the 1 m cells do not show as steps and
/// nothing of the layer reaches over the rim. Nothing for no pieces.
fn softened(strips: Vec<Strip>, drawing: &Drawing) -> Option<Group> {
    Group::softened(paths(strips, drawing))
}

/// How high a corner of the shading lies: on the ground for land, at the water
/// level for water, whatever the ground under it does.
fn level(domain: Domain, ground: f64) -> f64 {
    match domain {
        Domain::Land => ground,
        Domain::OpenWater | Domain::Pond => 0.0,
    }
}

/// The strips of one row of cells, in the order the cells come: runs of whole cells with the
/// same overlay are one strip, a cell the rim cuts is cut to each hex it touches.
fn shade_row(
    layout: &Layout,
    wet: &Wet,
    samples: &Samples,
    row: usize,
    view: View,
) -> Vec<(Domain, Strip)> {
    let mut strips = Vec::new();
    let mut run: Option<Run> = None;
    for column in 0..samples.columns().saturating_sub(1) {
        let Some(shaded) = shade_cell(layout, wet, samples, column, row) else {
            finish(&mut strips, run.take(), samples, row, view);
            continue;
        };
        if !shaded.whole {
            finish(&mut strips, run.take(), samples, row, view);
            cut(&mut strips, layout, samples, column, row, &shaded, view);
            continue;
        }
        match &mut run {
            Some(open)
                if open.domain == shaded.domain
                    && open.overlay == shaded.overlay
                    && open.last + 1 == column =>
            {
                open.last = column;
            }
            _ => {
                finish(&mut strips, run.take(), samples, row, view);
                run = Some(Run {
                    domain: shaded.domain,
                    overlay: shaded.overlay,
                    first: column,
                    last: column,
                });
            }
        }
    }
    finish(&mut strips, run.take(), samples, row, view);
    strips
}

/// Ends a run: its cells are one strip. Its corners follow the ground along
/// both long sides, so that it lies on a slope in a view that shows height;
/// water is tinted at the water level.
fn finish(
    strips: &mut Vec<(Domain, Strip)>,
    run: Option<Run>,
    samples: &Samples,
    row: usize,
    view: View,
) {
    let Some(run) = run else { return };
    let corner = |column: usize, row: usize| {
        view.project(
            samples.point(column, row),
            level(run.domain, samples.grown(column, row)),
        )
    };
    let across = run.first..=run.last + 1;
    let outline = across
        .clone()
        .map(|column| corner(column, row))
        .chain(across.rev().map(|column| corner(column, row + 1)))
        .collect();
    strips.push((
        run.domain,
        Strip {
            overlay: run.overlay,
            part: Part::relative(outline),
        },
    ));
}

/// A cell that the rim cuts: what is left of it inside each hex it touches.
fn cut(
    strips: &mut Vec<(Domain, Strip)>,
    layout: &Layout,
    samples: &Samples,
    column: usize,
    row: usize,
    shaded: &Shaded,
    view: View,
) {
    let low = samples.point(column, row);
    let high = samples.point(column + 1, row + 1);
    let square = vec![
        low,
        Point::new(high.x, low.y),
        high,
        Point::new(low.x, high.y),
    ];
    let [low_left, low_right, high_left, high_right] = [
        samples.grown(column, row),
        samples.grown(column + 1, row),
        samples.grown(column, row + 1),
        samples.grown(column + 1, row + 1),
    ];
    // The height in the cell is bilinear in its corners.
    let height_at = |point: Point| {
        let (across, up) = (
            ((point.x - low.x) / (high.x - low.x)).clamp(0.0, 1.0),
            ((point.y - low.y) / (high.y - low.y)).clamp(0.0, 1.0),
        );
        let below = low_left + (low_right - low_left) * across;
        let above = high_left + (high_right - high_left) * across;
        level(shaded.domain, below + (above - below) * up)
    };
    for hex in hexes_near(layout, &square) {
        let outline = clip_to_convex(&square, &hex.corner_points());
        if outline.len() >= 3 {
            strips.push((
                shaded.domain,
                Strip {
                    overlay: shaded.overlay,
                    part: Part::relative(
                        outline
                            .into_iter()
                            .map(|point| view.project(point, height_at(point)))
                            .collect(),
                    ),
                },
            ));
        }
    }
}

/// What the cell with its lower-left corner at (`column`, `row`) is shaded
/// with, or `None` when it is outside the map or has nothing to show.
fn shade_cell(
    layout: &Layout,
    wet: &Wet,
    samples: &Samples,
    column: usize,
    row: usize,
) -> Option<Shaded> {
    let heights = [
        samples.grown(column, row),
        samples.grown(column + 1, row),
        samples.grown(column, row + 1),
        samples.grown(column + 1, row + 1),
    ];
    if heights.iter().any(|height| height.is_nan()) {
        return None;
    }
    let corners = [
        (column, row),
        (column + 1, row),
        (column, row + 1),
        (column + 1, row + 1),
    ];
    let inside = corners.map(|(across, up)| samples.is_inside(across, up));
    let low = samples.point(column, row);
    let high = samples.point(column + 1, row + 1);
    // What the cell is on is read at its middle, or at a corner inside the map
    // when the rim cuts the middle off.
    let middle = (low + high) * 0.5;
    let (anchor, ground) = std::iter::once(middle)
        .chain(
            corners
                .iter()
                .zip(inside)
                .filter(|(_, inside)| *inside)
                .map(|((across, up), _)| samples.point(*across, *up)),
        )
        .find_map(|point| layout.surface.ground(point).map(|ground| (point, ground)))?;

    let pond = wet.ponds.holding(&layout.ponds, anchor);
    let (domain, overlay) = if let Some(pond) = pond {
        let Role::Pool(basin) = rules(pond.source).role else {
            return None;
        };
        (
            Domain::Pond,
            water_overlay(depth_of(&heights), basin.depth)?,
        )
    } else {
        match rules(ground).role {
            Role::Ground(_) => {
                if wet.pools.holding(&layout.pools, anchor).is_some() {
                    return None;
                }
                if let Some((sand, sea_lavender)) = layout.surface.salt_marsh_floor(anchor) {
                    let whole = inside.iter().all(|inside| *inside);
                    // a slufter's floor under high water is the sea's (`WaterKind::Slufter`)
                    if depth_of(&heights) > 0.0 && layout.surface.in_a_slufter(anchor) {
                        return Some(Shaded {
                            domain: Domain::OpenWater,
                            overlay: Overlay {
                                tone: Tone::Sea,
                                step: 1,
                            },
                            whole,
                        });
                    }
                    // the sand plain by the mouth, and the drifts of sea lavender on the meadow beyond it
                    let (tone, share) = if sand > 0.0 {
                        (Tone::Sand, sand)
                    } else {
                        (Tone::Lavender, sea_lavender)
                    };
                    let step = (share * f64::from(SAND_STEPS)).round() as u8;
                    if step > 0 {
                        return Some(Shaded {
                            domain: Domain::Land,
                            overlay: Overlay { tone, step },
                            whole,
                        });
                    }
                }
                let slope = smoothed_slope(samples, column, row);
                // ground too steep for turf to hold shows bare, where its kind says
                if let Some(bare) = ground.bare_from() {
                    let share = smoothstep(
                        bare * BARE_FROM,
                        bare * BARE_WHOLE,
                        slope.across.hypot(slope.up),
                    );
                    let step = (share * f64::from(SAND_STEPS)).round() as u8;
                    if step > 0 {
                        return Some(Shaded {
                            domain: Domain::Land,
                            overlay: Overlay {
                                tone: Tone::Bare(ground),
                                step,
                            },
                            whole: inside.iter().all(|inside| *inside),
                        });
                    }
                }
                (Domain::Land, hill_overlay(slope)?)
            }
            Role::OpenWater(bed) => (
                Domain::OpenWater,
                // Across a mouth the deepest bed is the mix of the lake's and the sea's,
                // as the bed is, so the tint does not step at the border.
                water_overlay(
                    depth_of(&heights),
                    layout.surface.deepest_at(anchor).unwrap_or(bed.deepest),
                )?,
            ),
            // A region's ground is land or open water.
            Role::Pool(_) | Role::Line(_) => return None,
        }
    };
    Some(Shaded {
        domain,
        overlay,
        whole: inside.iter().all(|inside| *inside),
    })
}

/// How far below the water the bed of a cell is, in metres: the mean of its
/// corners, or 0 on dry ground.
fn depth_of(heights: &[f64; 4]) -> f64 {
    (-heights.iter().sum::<f64>() / 4.0).max(0.0)
}

/// The step of a brightness (how far from flat ground it is, either way):
/// nothing up to `DEAD_BRIGHTNESS`, then rounded to the nearest of `LAND_STEPS`,
/// the last at `FULL_SHADE` and beyond.
fn quantise(brightness: f64) -> u8 {
    let strength = (brightness.abs() - DEAD_BRIGHTNESS) / (FULL_SHADE - DEAD_BRIGHTNESS);
    (strength.clamp(0.0, 1.0) * f64::from(LAND_STEPS)).round() as u8
}

/// How steep a surface is: how much it rises per metre going east and going north.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Slope {
    across: f64,
    up: f64,
}

/// The slope of a cell of side `side` that has `heights` at its corners, in
/// the order lower-left, lower-right, upper-left, upper-right.
fn slope_of(heights: &[f64; 4], side: f64) -> Slope {
    let [low_left, low_right, high_left, high_right] = *heights;
    Slope {
        across: ((low_right + high_right) - (low_left + high_left)) / (2.0 * side),
        up: ((high_left + high_right) - (low_left + low_right)) / (2.0 * side),
    }
}

/// The weights of the nine cells round a cell, in rows from the south: the
/// middle one counts four times a corner, the sides twice.
const STENCIL: [[f64; 3]; 3] = [[1.0, 2.0, 1.0], [2.0, 4.0, 2.0], [1.0, 2.0, 1.0]];

/// The slope at a cell as the weighted mean of the slopes of the cell and the
/// eight round it. A cell whose neighbours are off the grid or outside the map
/// counts the cell's own slope for them.
fn smoothed_slope(samples: &Samples, column: usize, row: usize) -> Slope {
    let own = |across: usize, up: usize| -> Option<[f64; 4]> {
        let heights = [
            samples.grown(across, up),
            samples.grown(across + 1, up),
            samples.grown(across, up + 1),
            samples.grown(across + 1, up + 1),
        ];
        heights
            .iter()
            .all(|height| !height.is_nan())
            .then_some(heights)
    };
    let side = samples.point(column + 1, row).x - samples.point(column, row).x;
    let middle = own(column, row).map_or(
        Slope {
            across: 0.0,
            up: 0.0,
        },
        |heights| slope_of(&heights, side),
    );
    let (mut across, mut up, mut total) = (0.0, 0.0, 0.0);
    for (step_up, weights) in STENCIL.iter().enumerate() {
        for (step_across, weight) in weights.iter().enumerate() {
            let neighbour = (
                (column + step_across).checked_sub(1),
                (row + step_up).checked_sub(1),
            );
            let slope = match neighbour {
                (Some(neighbour_column), Some(neighbour_row))
                    if neighbour_column + 1 < samples.columns()
                        && neighbour_row + 1 < samples.rows() =>
                {
                    own(neighbour_column, neighbour_row)
                        .map_or(middle, |heights| slope_of(&heights, side))
                }
                _ => middle,
            };
            across += weight * slope.across;
            up += weight * slope.up;
            total += weight;
        }
    }
    Slope {
        across: across / total,
        up: up / total,
    }
}

/// How much brighter than flat ground a surface of this slope is. Positive
/// when it faces the light more than flat ground does.
fn brightness(slope: Slope) -> f64 {
    let normal_length = (1.0 + slope.across * slope.across + slope.up * slope.up).sqrt();
    (-slope.across * LIGHT[0] - slope.up * LIGHT[1] + LIGHT[2]) / normal_length - LIGHT[2]
}

/// The overlay of a land cell, or `None` when it is flat enough to have none.
fn hill_overlay(slope: Slope) -> Option<Overlay> {
    let brightness = brightness(slope);
    let step = quantise(brightness);
    (step > 0).then_some(Overlay {
        tone: if brightness > 0.0 {
            Tone::Light
        } else {
            Tone::Dark
        },
        step,
    })
}

/// The overlay of a cell of water whose bed is `depth` below it, where the
/// deepest bed of its kind is `deepest`: a step for each fifth of the way down.
fn water_overlay(depth: f64, deepest: f64) -> Option<Overlay> {
    // Rounded and not cut off like the land's, so that the deepest bed has the
    // last step and not the one before it: a cell is the mean of four corners
    // and is never quite as deep as the deepest point.
    let step = (depth / deepest).clamp(0.0, 1.0) * f64::from(WATER_STEPS);
    let step = step.round() as u8;
    (step > 0).then_some(Overlay {
        tone: Tone::Deep,
        step,
    })
}

/// What is left of `subject` inside `clip`, a convex polygon walked counter-clockwise.
fn clip_to_convex(subject: &[Point], clip: &[Point]) -> Vec<Point> {
    let mut outline = subject.to_vec();
    for index in 0..clip.len() {
        let (from, to) = (clip[index], clip[(index + 1) % clip.len()]);
        let side = |point: Point| {
            (to.x - from.x) * (point.y - from.y) - (to.y - from.y) * (point.x - from.x)
        };
        let mut kept = Vec::new();
        for (position, current) in outline.iter().enumerate() {
            let previous = outline[(position + outline.len() - 1) % outline.len()];
            let (before, now) = (side(previous), side(*current));
            if (now >= 0.0) != (before >= 0.0) {
                let along = before / (before - now);
                kept.push(previous + (*current - previous) * along);
            }
            if now >= 0.0 {
                kept.push(*current);
            }
        }
        outline = kept;
        if outline.is_empty() {
            break;
        }
    }
    outline
}

/// One path for each overlay in use, weakest first. A strip's corners become the part's points
/// as they are, and what the parts reach up the page is noted from their boxes, which is what
/// placing their corners one by one through `Drawing::at` would note.
fn paths(strips: Vec<Strip>, drawing: &Drawing) -> Vec<Shape> {
    let mut overlays: Vec<Overlay> = strips.iter().map(|strip| strip.overlay).collect();
    overlays.sort();
    overlays.dedup();
    let mut parts_of: Vec<Vec<Part>> = overlays.iter().map(|_| Vec::new()).collect();
    for strip in strips {
        let overlay = overlays
            .binary_search(&strip.overlay)
            .expect("the overlay of a strip is one of the overlays in use");
        let part = strip.part;
        if !part.points.is_empty() {
            drawing.reach_to(part.low.y);
            drawing.reach_to(part.high.y);
        }
        parts_of[overlay].push(part);
    }
    overlays
        .into_iter()
        .zip(parts_of)
        .map(|(overlay, parts)| {
            PathShape::shape(
                format!(
                    "fill=\"{}\" fill-opacity=\"{}\"",
                    overlay.fill(),
                    number(overlay.opacity())
                ),
                Paint::Filled,
                parts,
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kinds::TileKind;
    use crate::{Layout, TileMap};

    /// The shading as the top view has it: a corner is where it is on the map.
    fn shading_of(layout: &Layout) -> Shading {
        Shading::new(&Drawing::new(layout, View::Top))
    }

    /// The overlay of the piece that holds `point`, if one does. A piece is a
    /// rectangle unless the rim cut it, and the tests ask about points well inside.
    fn overlay_at(pieces: &[Strip], point: Point) -> Option<Overlay> {
        pieces
            .iter()
            .find(|piece| {
                let xs = piece.part.points.iter().map(|corner| corner.x);
                let ys = piece.part.points.iter().map(|corner| corner.y);
                let (low_x, high_x) = (
                    xs.clone().fold(f64::INFINITY, f64::min),
                    xs.fold(f64::NEG_INFINITY, f64::max),
                );
                let (low_y, high_y) = (
                    ys.clone().fold(f64::INFINITY, f64::min),
                    ys.fold(f64::NEG_INFINITY, f64::max),
                );
                (low_x..high_x).contains(&point.x) && (low_y..high_y).contains(&point.y)
            })
            .map(|piece| piece.overlay)
    }

    /// The middle of the box round a piece.
    fn middle_of(piece: &Strip) -> Point {
        let xs = piece.part.points.iter().map(|corner| corner.x);
        let ys = piece.part.points.iter().map(|corner| corner.y);
        Point::new(
            (xs.clone().fold(f64::INFINITY, f64::min) + xs.fold(f64::NEG_INFINITY, f64::max)) / 2.0,
            (ys.clone().fold(f64::INFINITY, f64::min) + ys.fold(f64::NEG_INFINITY, f64::max)) / 2.0,
        )
    }

    fn lake_in_pasture() -> Layout {
        let map = TileMap::parse(
            "pa pa pa pa pa\n pa la la la pa\npa la la la pa\n pa la la la pa\npa pa pa pa pa\n",
        )
        .unwrap();
        Layout::new(&map, 3)
    }

    #[test]
    fn a_cut_cell_tries_the_hexes_beside_it_and_misses_none_that_reaches_into_it() {
        // A map with a hole and a ragged rim, so that cells are cut on every side of a hex.
        let map = TileMap::parse("pa pa .. pa\n pa la pa\n.. pa pa pa\n pa\n").unwrap();
        let layout = Layout::new(&map, 3);
        assert!(layout.hexes.windows(2).all(|pair| pair[0].0 < pair[1].0));
        let (low, high) = layout.bounds;
        let (mut cells, mut cut) = (0, 0);
        // Cells of a metre off the grid of whole metres too, so that corners fall anywhere.
        let mut east = low.x - 2.0;
        while east < high.x + 2.0 {
            let mut north = low.y - 2.0;
            while north < high.y + 2.0 {
                let square = [
                    Point::new(east, north),
                    Point::new(east + 1.0, north),
                    Point::new(east + 1.0, north + 1.0),
                    Point::new(east, north + 1.0),
                ];
                let reaches = |hex: &Hex| clip_to_convex(&square, &hex.corner_points()).len() >= 3;
                let every: Vec<Hex> = layout
                    .hexes
                    .iter()
                    .map(|(hex, _)| *hex)
                    .filter(reaches)
                    .collect();
                let near: Vec<Hex> = hexes_near(&layout, &square).filter(reaches).collect();
                assert_eq!(near, every, "the cell at {east}, {north}");
                cells += 1;
                cut += usize::from(every.len() > 1);
                north += 0.83;
            }
            east += 0.83;
        }
        assert!(
            cells > 10_000 && cut > 300,
            "{cells} cells, {cut} over an edge"
        );
    }

    /// The slope of a cell of side 1 m with these heights at its corners
    /// (lower-left, lower-right, upper-left, upper-right).
    fn slope(heights: [f64; 4]) -> Slope {
        slope_of(&heights, 1.0)
    }

    #[test]
    fn flat_ground_has_no_shade_and_a_slope_to_the_north_west_is_light() {
        assert_eq!(brightness(slope([0.5; 4])), 0.0);
        assert!(hill_overlay(slope([0.5; 4])).is_none());
        // Rising to the south-east, so falling away to the north-west: it faces the light.
        let facing = slope([0.0, 0.4, -0.4, 0.0]);
        let away = slope([0.0, -0.4, 0.4, 0.0]);
        assert_eq!(hill_overlay(facing).unwrap().tone, Tone::Light);
        assert_eq!(hill_overlay(away).unwrap().tone, Tone::Dark);
        // A slope across the light, rising to the north-east, is as bright as flat
        // ground but for the small loss of a tilted surface; one facing it is brighter.
        assert!(brightness(slope([0.0, 0.05, 0.05, 0.1])).abs() < 0.005);
        assert!(brightness(slope([0.0, 0.05, -0.05, 0.0])) > 0.03);
        // Nothing up to the dead zone, then the tone grows from nothing and rounds
        // to the nearest step; it never goes past the last step.
        assert_eq!(quantise(0.0), 0);
        assert_eq!(quantise(DEAD_BRIGHTNESS), 0);
        assert_eq!(quantise(DEAD_BRIGHTNESS * 1.5), 0);
        let one_step = (FULL_SHADE - DEAD_BRIGHTNESS) / f64::from(LAND_STEPS);
        assert_eq!(quantise(DEAD_BRIGHTNESS + one_step * 0.6), 1);
        assert_eq!(quantise(DEAD_BRIGHTNESS + one_step * 7.4), 7);
        assert_eq!(quantise(FULL_SHADE), LAND_STEPS);
        assert_eq!(quantise(7.0), LAND_STEPS);
        assert_eq!(quantise(-3.0), LAND_STEPS);
        assert_eq!(quantise(-0.01), 0);
    }

    #[test]
    fn the_steps_are_fine_enough_that_one_is_not_an_edge_and_a_dune_is_not_all_one_tone() {
        // A step is 0.025 of opacity: about three levels of grey over a mid tone.
        const {
            assert!(LAND_STEPS >= 12);
        }
        let step = Overlay {
            tone: Tone::Dark,
            step: 1,
        }
        .opacity();
        assert!(step * 128.0 < 3.5, "{step}");
        // The steepest lee of a dune, 0.7 m per metre, is the last step and a
        // dike's bank at 0.4 is not: they are told apart.
        let lee = |slope_of_ground: f64| {
            let along = slope_of_ground / std::f64::consts::SQRT_2;
            hill_overlay(Slope {
                across: -along,
                up: along,
            })
            .map_or(0, |overlay| overlay.step)
        };
        assert_eq!(lee(0.7), LAND_STEPS);
        assert!(lee(0.4) < LAND_STEPS - 2 && lee(0.4) > lee(0.2));
        // A strength is one number: more slope, never a lower step.
        let steps: Vec<u8> = (1..=14).map(|tenth| lee(f64::from(tenth) * 0.05)).collect();
        assert!(steps.windows(2).all(|pair| pair[0] <= pair[1]), "{steps:?}");
    }

    #[test]
    fn the_slope_of_a_cell_is_the_mean_of_the_nine_round_it_and_one_rough_cell_is_not_a_block() {
        let layout = Layout::new(
            &TileMap::parse("he he he\n he he he\nhe he he\n").unwrap(),
            2,
        );
        let samples = &layout.relief().samples;
        // On a plane the smoothed slope is the plane's, wherever the cell is: the
        // stencil weights add to one. Checked against the cell's own slope, which
        // is a plane's slope exactly, on a flat part of the real map.
        let (column, row) = (samples.columns() / 2, samples.rows() / 2);
        let own = slope_of(
            &[
                samples.grown(column, row),
                samples.grown(column + 1, row),
                samples.grown(column, row + 1),
                samples.grown(column + 1, row + 1),
            ],
            1.0,
        );
        let smoothed = smoothed_slope(samples, column, row);
        // Heath has relief of a few tenths of a metre over metres: the two are close,
        // and the smoothed one is the steadier.
        assert!((smoothed.across - own.across).abs() < 0.3);
        assert!((smoothed.up - own.up).abs() < 0.3);
        assert!(STENCIL.iter().flatten().sum::<f64>() == 16.0);
    }

    #[test]
    fn the_overlays_never_get_more_opaque_than_their_caps_and_are_weakest_at_step_one() {
        let strongest = |tone| {
            let step = if tone == Tone::Deep {
                WATER_STEPS
            } else {
                LAND_STEPS
            };
            Overlay { tone, step }.opacity()
        };
        assert!((strongest(Tone::Light) - 0.30).abs() < 1e-12);
        assert!((strongest(Tone::Dark) - 0.30).abs() < 1e-12);
        assert!((strongest(Tone::Deep) - 0.25).abs() < 1e-12);
        // The first step of land is a twelfth of the cap, the first of water a fifth.
        let first = |tone| Overlay { tone, step: 1 }.opacity();
        assert!((first(Tone::Light) - 0.30 / 12.0).abs() < 1e-12);
        assert!((first(Tone::Deep) - 0.25 / 5.0).abs() < 1e-12);
    }

    #[test]
    fn a_map_of_only_pasture_has_no_shading_at_all() {
        let map = TileMap::parse("pa pa pa pa\n pa pa pa pa\npa pa pa pa\n pa pa pa pa\n").unwrap();
        for seed in 1..=5 {
            let shading = shading_of(&Layout::new(&map, seed));
            assert!(shading.land.is_empty() && shading.open_water.is_empty());
            assert!(shading.ponds.is_empty());
        }
    }

    #[test]
    fn a_dike_is_light_on_the_side_that_faces_north_west_and_dark_on_the_side_that_faces_south_east(
    ) {
        let map = TileMap::parse(
            "pa pa pa pa pa pa\n pa pa pa pa pa pa\npa pa dk dk dk pa\n pa pa pa pa pa pa\npa pa pa pa pa pa\n",
        )
        .unwrap();
        for seed in 1..=3 {
            let layout = Layout::new(&map, seed);
            let mut crest = layout
                .lines
                .iter()
                .find(|line| line.family.is_raised())
                .unwrap()
                .points
                .clone();
            if crest[0].x > crest[crest.len() - 1].x {
                crest.reverse();
            }
            let (first, last) = (crest[0], crest[crest.len() - 1]);
            let shading = shading_of(&layout);
            let (mut light, mut dark, mut wrong) = (0, 0, 0);
            for piece in &shading.land {
                let centre = middle_of(piece);
                // Along the dike, not at its two ends where the slope turns round.
                if centre.distance(first) < 12.0 || centre.distance(last) < 12.0 {
                    continue;
                }
                // The side of the crest, walking from west to east: north is on the left.
                let nearest = (0..crest.len() - 1)
                    .min_by(|a, b| {
                        centre
                            .distance_to_segment(crest[*a], crest[*a + 1])
                            .total_cmp(&centre.distance_to_segment(crest[*b], crest[*b + 1]))
                    })
                    .unwrap();
                let (from, to) = (crest[nearest], crest[nearest + 1]);
                let on_the_left = (to.x - from.x) * (centre.y - from.y)
                    - (to.y - from.y) * (centre.x - from.x)
                    > 0.0;
                match piece.overlay.tone {
                    Tone::Light => {
                        light += 1;
                        wrong += usize::from(!on_the_left);
                    }
                    Tone::Dark => {
                        dark += 1;
                        wrong += usize::from(on_the_left);
                    }
                    Tone::Deep | Tone::Sea | Tone::Sand | Tone::Lavender | Tone::Bare(_) => {
                        unreachable!(
                            "the land has no water tint, and a hill no slufter and no bare face"
                        )
                    }
                }
            }
            assert!(light > 10 && dark > 10, "seed {seed}: {light} {dark}");
            assert!(
                wrong * 20 <= light + dark,
                "seed {seed}: {wrong} of {} on the wrong side",
                light + dark
            );
        }
    }

    #[test]
    fn the_tint_of_a_lake_is_stronger_12_m_from_the_shore_than_2_m_from_it_and_absent_on_land() {
        let layout = lake_in_pasture();
        let shading = shading_of(&layout);
        let samples = &layout.relief().samples;
        let lake = TileKind::Lake;
        let (mut near, mut far) = (Vec::new(), Vec::new());
        for row in 0..samples.rows() {
            for column in 0..samples.columns() {
                let point = samples.point(column, row);
                if layout.surface.ground(point) != Some(lake) {
                    continue;
                }
                let step = overlay_at(&shading.open_water, point).map_or(0, |overlay| overlay.step);
                match layout.surface.depth(point, lake) {
                    depth if (1.8..2.2).contains(&depth) => near.push(step),
                    depth if (11.8..12.2).contains(&depth) => far.push(step),
                    _ => {}
                }
            }
        }
        assert!(
            near.len() > 20 && far.len() > 5,
            "{} {}",
            near.len(),
            far.len()
        );
        // A lake is 1.5 m deep from 7.5 m out, and 0.4 m deep at 2 m: a quarter of that.
        assert!(far.iter().all(|step| *step == WATER_STEPS), "{far:?}");
        assert!(near.iter().all(|step| *step <= 2), "{near:?}");
        assert!(near.iter().max() < far.iter().min());
        // No cell of land is tinted: every tinted cell has the lake at its middle.
        for piece in &shading.open_water {
            assert_eq!(layout.surface.ground(middle_of(piece)), Some(lake));
        }
        assert!(shading
            .land
            .iter()
            .all(|piece| piece.overlay.tone != Tone::Deep));
    }

    #[test]
    fn a_pond_is_tinted_in_its_middle_and_not_at_its_edge() {
        let map = TileMap::parse("pa pa pa\n pa po pa\npa pa pa\n").unwrap();
        let layout = Layout::new(&map, 2);
        let shading = shading_of(&layout);
        let pond = &layout.ponds[0];
        let step_at =
            |point: Point| overlay_at(&shading.ponds, point).map_or(0, |overlay| overlay.step);
        assert_eq!(step_at(pond.centre), WATER_STEPS);
        // Just inside its outline all round, a cell is at most a fifth of the way down.
        for edge in &pond.outline {
            let near_the_edge = pond.centre + (*edge - pond.centre) * 0.97;
            assert!(step_at(near_the_edge) <= 1, "{near_the_edge:?}");
        }
        // Nothing of the pond is shaded as land.
        assert!(overlay_at(&shading.land, pond.centre).is_none());
    }

    #[test]
    fn a_cell_that_the_rim_cuts_is_cut_to_the_map() {
        let map = TileMap::parse("pa dk dk pa\n pa pa pa pa\n").unwrap();
        let layout = Layout::new(&map, 4);
        let shading = shading_of(&layout);
        let inside = |point: Point| {
            layout.hexes.iter().any(|(hex, _)| {
                let corners = hex.corner_points();
                (0..6).all(|index| {
                    let (from, to) = (corners[index], corners[(index + 1) % 6]);
                    (to.x - from.x) * (point.y - from.y) - (to.y - from.y) * (point.x - from.x)
                        >= -1e-9
                })
            })
        };
        let mut cut = 0;
        for piece in shading.land.iter().chain(&shading.open_water) {
            assert!(piece.part.points.iter().all(|corner| inside(*corner)));
            cut += usize::from(piece.part.points.len() != 4);
        }
        assert!(!shading.land.is_empty());
        assert!(cut > 0, "the rim cuts some cells in two");
    }

    #[test]
    fn a_polygon_is_clipped_to_a_convex_one() {
        let square = [
            Point::new(0.0, 0.0),
            Point::new(2.0, 0.0),
            Point::new(2.0, 2.0),
            Point::new(0.0, 2.0),
        ];
        let half_plane = [
            Point::new(1.0, -5.0),
            Point::new(5.0, -5.0),
            Point::new(5.0, 5.0),
            Point::new(1.0, 5.0),
        ];
        let clipped = clip_to_convex(&square, &half_plane);
        assert_eq!(clipped.len(), 4);
        assert!(clipped.iter().all(|corner| corner.x >= 1.0 - 1e-12));
        let apart = [
            Point::new(5.0, 0.0),
            Point::new(6.0, 0.0),
            Point::new(6.0, 1.0),
        ];
        assert_eq!(clip_to_convex(&apart, &half_plane).len(), 3);
        assert!(clip_to_convex(&square, &apart).is_empty());
    }
}
