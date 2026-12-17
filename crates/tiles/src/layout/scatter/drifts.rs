//! Drifts of plants: heather on a heath, marram on the dunes, grey dune grass behind them. Each plant's numbers
//! and where it may grow are in its own file (`heather.rs`, `marram.rs`, `dune_grass.rs`); how a drift is laid
//! is here, the same for all.
//!
//! A drift may stand in each cell of a world-fixed grid, an ellipse with its size and its turn from the
//! cell's hash, so what grows does not depend on which cells a map covers. It is one to three lobes, so its
//! outline is irregular, and neighbours overlap and merge into irregular patches. A lobe is kept where its
//! edge at eight places and halfway out at four may grow its plant and is off the water; one that reaches off
//! it is tried smaller. All the numbers are by eye.
//!
//! After an edit a cell's drift is taken from the layout before when the surface it stands on is what it was
//! (`Before`, `lay`): a painted tile changes the ground of a few hundred cells of a hundred thousand, and laying
//! them all again was 40 ms of every tile on a 70 by 70 map. A plant that is laid with `lay` is taken so without
//! doing anything for it; what it owes is in `lay`'s own words.
//!
//! The columns of the grid are laid on all the cores (`parallel.rs`), in their order, so what grows is the same
//! however many there are: finding the height of the ground at a place, which marram asks, is slow, and laid on
//! one core marram took 274 ms of the 70 by 70 start map's 1.4 s layout.

use crate::drift::{Drift, Plant};
use crate::kinds::TileKind;
use crate::layout::height::Changed;
use crate::parallel::in_parallel;
use crate::point::Point;
use crate::random::cell_unit;

use super::grid::{candidate, present, size, width};
use super::nearby::Nearby;
use super::World;

/// A plant that grows in drifts: its ground, and the numbers its drifts are laid with.
pub(super) struct Planting {
    /// The plant.
    pub(super) plant: Plant,
    /// The ground it grows on; a drift is only laid where a map has some.
    pub(super) ground: TileKind,
    /// The side of a cell of the grid, in metres, and the chance a cell has a drift.
    pub(super) cell: f64,
    pub(super) chance: f64,
    /// The half length and the half width of a drift's first lobe, in metres.
    pub(super) half_length: (f64, f64),
    pub(super) half_width: (f64, f64),
    /// How far a drift's long way may turn from east to west, either way, in radians.
    pub(super) most_turn: f64,
    /// Makes this plant's drifts apart from the other plants', the trees' and the pools' of the same cells.
    pub(super) salt: u64,
}

impl Planting {
    /// How far from its cell a drift of the plant can reach, in metres, and more: its middle is in the cell,
    /// the first lobe reaches its half length from there, and another lobe has its middle on the first's edge
    /// and is smaller.
    fn reach(&self) -> f64 {
        2.0 * self.half_length.1
    }
}

/// How many drifts each cell of a plant's grid has: with the plant's drifts, which lie column after column and
/// in a column row after row, it says which are whose.
#[derive(Debug, Clone, Default)]
pub(crate) struct Cells {
    /// The first column and the first row of the grid, and how many rows it has.
    first: (i64, i64),
    rows: usize,
    /// The drifts of each cell, column after column.
    counts: Vec<u8>,
    /// How many of the cells took their drifts from the layout before.
    #[cfg(test)]
    pub(crate) taken: usize,
}

impl Cells {
    /// How many drifts the cells have together.
    pub(super) fn drifts(&self) -> usize {
        self.counts.iter().map(|count| usize::from(*count)).sum()
    }

    /// How many cells there are.
    #[cfg(test)]
    pub(crate) fn count(&self) -> usize {
        self.counts.len()
    }

    /// Whether these are the cells of `other`, each with as many drifts, whatever was taken.
    #[cfg(test)]
    pub(crate) fn same_as(&self, other: &Cells) -> bool {
        (self.first, self.rows, &self.counts) == (other.first, other.rows, &other.counts)
    }
}

/// The drifts of a plant on the layout before, and where the surface may differ from that layout's.
#[derive(Clone, Copy)]
pub(super) struct Before<'a> {
    pub(super) changed: &'a Changed,
    pub(super) cells: &'a Cells,
    pub(super) drifts: &'a [Drift],
}

/// A drift is one to this many lobes: the first its own ellipse, each other one smaller, from this share to
/// that of it, its middle out on the first's edge by this share of the way, turned from it by up to this,
/// either way, in radians; so a drift's outline is irregular, as the photographs' patches are.
const MOST_LOBES: f64 = 3.0;
const LOBE_SIZE: (f64, f64) = (0.4, 0.75);
const LOBE_OUT: f64 = 0.8;
const LOBE_TURN: f64 = 0.7;
/// The sizes a lobe is tried at, its own first, until it fits.
const TRIED: [f64; 3] = [1.0, 0.7, 0.45];

/// What the salts of a drift's turn and lobes add to the plant's own.
const SALT_TURN: u64 = 1;
const SALT_LOBES: u64 = 2;
const SALT_KEEP: u64 = 3;

/// The drifts of `planting` on the map of `world`, each lobe where `grows` says its plant may grow at every
/// place of it that is looked at; of the cells that may have one, `keeps` of their middle are kept, 0 to 1, so a
/// plant may be thicker in one place than in another. With them, how many each cell has.
///
/// A cell whose surface is what it was for `before`, as far as a drift of the plant reaches, takes the drifts it
/// had there. For that, `grows` and `keeps` must answer from the surface alone (`World::surface`), and from
/// nothing of it farther than `prints::REACH` from the place they are asked about: that is what `Changed`
/// vouches for, with the seed and the bounds. One that reads the paths, the trees or the pools must not be laid
/// here. The run of edits in `layout/tests/kept.rs` holds every drift laid so against a layout made whole.
pub(super) fn lay(
    world: &World,
    nearby: &Nearby,
    planting: &Planting,
    before: Option<Before>,
    grows: impl Fn(Point) -> bool + Sync,
    keeps: impl Fn(Point) -> f64 + Sync,
) -> (Vec<Drift>, Cells) {
    if !world
        .regions
        .iter()
        .any(|region| region.ground == planting.ground)
    {
        return (Vec::new(), Cells::default());
    }
    let seed = world.seed ^ planting.salt;
    let of = |coordinate: f64| (coordinate / planting.cell).floor() as i64;
    let columns: Vec<i64> = (of(world.bounds.0.x)..=of(world.bounds.1.x)).collect();
    let rows = of(world.bounds.0.y)..=of(world.bounds.1.y);
    let first = (columns[0], *rows.start());
    let up = rows.clone().count();
    // of the same grid, and where each column's drifts begin among the plant's
    let before = before
        .filter(|before| {
            (before.cells.first, before.cells.rows) == (first, up)
                && before.cells.counts.len() == columns.len() * up
        })
        .map(|before| {
            let mut begins = Vec::with_capacity(columns.len());
            let mut begin = 0;
            for column in before.cells.counts.chunks(up) {
                begins.push(begin);
                begin += column
                    .iter()
                    .map(|count| usize::from(*count))
                    .sum::<usize>();
            }
            (before, begins)
        });
    let reach = Point::new(planting.reach(), planting.reach());
    let numbered: Vec<(usize, i64)> = columns.iter().copied().enumerate().collect();
    let laid = in_parallel(&numbered, |&(column, across)| {
        let mut drifts = Vec::new();
        let mut counts = Vec::with_capacity(up);
        let mut taken = 0;
        let mut begin = before.as_ref().map_or(0, |(_, begins)| begins[column]);
        for (row, up_the_grid) in rows.clone().enumerate() {
            let low = Point::new(across as f64, up_the_grid as f64) * planting.cell;
            let high = low + Point::new(planting.cell, planting.cell);
            let had = before
                .as_ref()
                .map(|(before, _)| (before, usize::from(before.cells.counts[column * up + row])));
            match had {
                Some((before, had)) if !before.changed.in_box(low - reach, high + reach) => {
                    drifts.extend_from_slice(&before.drifts[begin..begin + had]);
                    counts.push(had as u8);
                    taken += 1;
                }
                _ => {
                    let cell = lay_cell(
                        nearby,
                        planting,
                        (&grows, &keeps),
                        seed,
                        across,
                        up_the_grid,
                    );
                    counts.push(cell.len() as u8);
                    drifts.extend(cell);
                }
            }
            begin += had.map_or(0, |(_, had)| had);
        }
        (drifts, counts, taken)
    });
    let mut cells = Cells {
        first,
        rows: up,
        counts: Vec::with_capacity(columns.len() * up),
        #[cfg(test)]
        taken: 0,
    };
    let mut drifts = Vec::new();
    for (of_column, counts, taken) in laid {
        drifts.extend(of_column);
        cells.counts.extend(counts);
        #[cfg(test)]
        {
            cells.taken += taken;
        }
        #[cfg(not(test))]
        let _ = taken;
    }
    (drifts, cells)
}

/// The lobes of the drift of one cell of the grid, if it has one.
fn lay_cell(
    nearby: &Nearby,
    planting: &Planting,
    (grows, keeps): (&impl Fn(Point) -> bool, &impl Fn(Point) -> f64),
    seed: u64,
    across: i64,
    up: i64,
) -> Vec<Drift> {
    if !present(seed, across, up, planting.chance) {
        return Vec::new();
    }
    let middle = candidate(seed, across, up, planting.cell, 1.0);
    if !grows(middle) {
        return Vec::new();
    }
    let kept = keeps(middle);
    if kept < 1.0 && cell_unit(seed, across, up, planting.salt + SALT_KEEP) >= kept {
        return Vec::new();
    }
    let half_length = size(seed, across, up, planting.half_length);
    let half_width = width(seed, across, up, planting.half_width).min(half_length);
    let turn =
        (cell_unit(seed, across, up, planting.salt + SALT_TURN) - 0.5) * 2.0 * planting.most_turn;
    let first = Drift::new(
        planting.plant,
        middle.x,
        middle.y,
        half_length,
        half_width,
        turn,
    );
    let mut drifts = Vec::new();
    let lobes = 1 + (cell_unit(seed, across, up, planting.salt + SALT_LOBES) * MOST_LOBES) as u64;
    for lobe in 0..lobes {
        let drift = if lobe == 0 {
            first
        } else {
            // the lobe's own numbers, from the cell's hash with the lobe in the salt
            let unit = |which: u64| {
                cell_unit(
                    seed,
                    across,
                    up,
                    planting.salt + SALT_LOBES + 16 * lobe + which,
                )
            };
            let (east, north) = first.edge_point(unit(1) * std::f64::consts::TAU, LOBE_OUT);
            let share = LOBE_SIZE.0 + (LOBE_SIZE.1 - LOBE_SIZE.0) * unit(2);
            let lobe_turn = turn + (unit(3) - 0.5) * 2.0 * LOBE_TURN;
            Drift::new(
                planting.plant,
                east,
                north,
                half_length * share,
                half_width * share,
                lobe_turn,
            )
        };
        if let Some(fitted) = TRIED
            .into_iter()
            .map(|share| drift.scaled(share))
            .find(|tried| fits(nearby, tried, grows))
        {
            drifts.push(fitted);
        }
    }
    drifts
}

/// Whether the plant may grow all over `drift` and it is off the water: its edge at eight places and halfway
/// out at four.
fn fits(nearby: &Nearby, drift: &Drift, grows: &impl Fn(Point) -> bool) -> bool {
    let places = (0..8)
        .map(|step| (step, 1.0))
        .chain((0..8).step_by(2).map(|step| (step, 0.5)));
    for (step, share) in places {
        let (east, north) = drift.edge_point(f64::from(step) * std::f64::consts::FRAC_PI_4, share);
        let point = Point::new(east, north);
        if !grows(point) {
            return false;
        }
        let mut in_water = false;
        nearby.lines_near(point, 0.0, |line, distance| {
            in_water |= line.family.is_water() && distance <= line.width / 2.0;
        });
        if in_water {
            return false;
        }
    }
    true
}
