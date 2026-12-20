//! The bed the water shapes through a river's mouth, in rounds (Pascal, 2026-12-13: "erosion and
//! calculate flow of water", "the loop"). The beds are made for high water: across a mouth the bed is
//! the sea's and the lake's mixed, shallow from shore to shore, and when the tide is out it is dry, or
//! holds a pool where an arm round a bank goes nowhere. The water shapes its own bed: where it runs
//! fast it scours, where it runs slow the sand settles, and a deeper bed draws more of the water, so
//! the channels that carry it grow and the rest fills to flats.
//!
//! A round: the lake's flow is solved at low water on the bed as it is (`layout/lakes`), with the
//! bed holding shallow water back (Manning 1891: water runs as fast as its depth to the two thirds), and
//! a bed above the water carrying a film that thins the higher it lies (`lakes::film`), so the river
//! keeps to the lowest of the bed as made, its thalweg, and not to every cell alike. Each cell's bed
//! then moves `SETTLING` of the way to its depth for the flow it carries: below low water by that flow
//! per metre of width over `SCOURING_SPEED`, the speed at which a tidal channel in sand neither grows
//! nor fills (Escoffier 1940; O'Brien 1969). Where the water carries next to nothing (`STILL`,
//! `RUNNING`) it does not dig, and the sand settles to a flat a little above low water (`FLAT`), which
//! dries when the tide is out. A deeper cell draws more of the flow the next round, so the channels
//! that carry it grow and the rest fills. A hollow the water does not run through keeps its water
//! when the tide is out, as a pool the tide leaves behind.
//!
//! The change is smoothed over the cells round each once, and the row of the sea along the border is
//! given the river's depth beside it, so that the bed has no step where cells meet or at the border;
//! beyond it the sea's channels are carved from the river's water (`drainage.rs`).
//!
//! Up the river the tide's share falls to nothing (`bed::TIDE_REACH`), and the change with it: the
//! river inland is the river as made. Splitting round a bank as the solved flow splits, an arm keeps a
//! channel as big as the share it carries, or fills to a flat that dries at low water; and as the flow
//! changes smoothly with the map, so does the bed: a small edit moves it a little.

use crate::kinds::{rules, Role, TIDE_RANGE_METRES};
use crate::layout::lakes::film;
use crate::point::{smoothstep, Point};

use super::Surface;

/// How many rounds the bed is shaped in: five rounds of half the way leave 3 % of a change still to
/// go, and the channels have formed on the start maps (by eye: more rounds overshoot into blocks).
pub(crate) const ROUNDS: usize = 5;

/// The side of a cell, in metres: the lakes' own cells.
pub(super) const CELL: f64 = 4.0;

/// How far round the borders between the lake and the sea the bed is shaped, in metres: past the
/// tide's reach up the river (`bed::TIDE_REACH`), and out over the flats to where the sea keeps
/// water at low tide.
pub(super) const AROUND: f64 = 400.0;

/// The period of the tide, in seconds: the principal lunar half-day tide, M2, 12.42 hours.
pub(super) const TIDE_PERIOD_SECONDS: f64 = 12.42 * 3600.0;

/// The speed at which water neither scours nor fills a channel in sand, in metres a second: the peak
/// speed in a tidal inlet that is as big as its tide keeps it, about 1 m/s (Escoffier 1940; O'Brien
/// 1969).
pub(super) const SCOURING_SPEED: f64 = 1.0;

/// How much of the way to its depth for the flow a bed moves each round. By eye: a half reaches the
/// depth within a centimetre in five rounds and does not overshoot.
const SETTLING: f64 = 0.5;

/// Below this flow per metre of width at low water, in square metres a second, the water does not
/// dig the bed deeper; from `RUNNING` on it does fully. A film carries next to nothing however fast
/// it runs and digs no channel: these are the flows of a channel 5 and 20 cm deep at the scouring
/// speed. By eye.
const STILL: f64 = 0.05;
const RUNNING: f64 = 0.2;

/// How far above low water the sand settles where the water stands, as a share of the tide's fall:
/// a flat dries when the tide is out. Tidal flats lie between low water and the middle of the tide;
/// a quarter by eye.
const FLAT: f64 = 0.25;

/// The least the bed is deep where it fills, in metres below high water: a flat the tide covers.
/// By eye.
const SHALLOWEST: f64 = 0.3;

/// The deepest the bed is scoured, in metres below high water.
const DEEPEST: f64 = 8.0;

/// The grid the bed is shaped on round a mouth: its south-west corner and size in cells.
#[derive(Clone, Copy, Debug)]
pub(super) struct Grid {
    pub(super) origin: Point,
    pub(super) columns: usize,
    pub(super) rows: usize,
}

impl Grid {
    /// The grid round the mouth of `surface`: the borders' box and `AROUND` round it, on whole cells
    /// of the world, so that the cells are where they were when the map grows. `None` with no mouth.
    pub(super) fn of(surface: &Surface) -> Option<Grid> {
        let mouth = surface.chains.mouth.as_ref()?;
        let (mut low, mut high) = (
            Point::new(f64::INFINITY, f64::INFINITY),
            Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
        );
        for segment in mouth.borders.segments() {
            for point in [segment.start, segment.end] {
                low = Point::new(low.x.min(point.x), low.y.min(point.y));
                high = Point::new(high.x.max(point.x), high.y.max(point.y));
            }
        }
        if low.x > high.x {
            return None;
        }
        let around = Point::new(AROUND, AROUND);
        Grid::round(low - around, high + around)
    }

    /// The grid over the box from `low` to `high`, grown out to whole cells of the world, so that the cells are
    /// where they were when the box grows. `None` when it is less than two cells either way.
    pub(super) fn round(low: Point, high: Point) -> Option<Grid> {
        let on_cells = |value: f64, round: fn(f64) -> f64| round(value / CELL) * CELL;
        let origin = Point::new(on_cells(low.x, f64::floor), on_cells(low.y, f64::floor));
        let columns = ((on_cells(high.x, f64::ceil) - origin.x) / CELL) as usize;
        let rows = ((on_cells(high.y, f64::ceil) - origin.y) / CELL) as usize;
        (columns >= 2 && rows >= 2).then_some(Grid {
            origin,
            columns,
            rows,
        })
    }

    pub(super) fn count(&self) -> usize {
        self.columns * self.rows
    }

    /// The middle of the cell `index`.
    pub(super) fn centre(&self, index: usize) -> Point {
        Point::new(
            self.origin.x + ((index % self.columns) as f64 + 0.5) * CELL,
            self.origin.y + ((index / self.columns) as f64 + 0.5) * CELL,
        )
    }

    /// The cells beside `index` across its east, north, west and south faces.
    pub(super) fn faces(&self, index: usize) -> [Option<usize>; 4] {
        let (column, row) = (index % self.columns, index / self.columns);
        [
            (column + 1 < self.columns).then(|| index + 1),
            (row + 1 < self.rows).then(|| index + self.columns),
            (column > 0).then(|| index - 1),
            (row > 0).then(|| index - self.columns),
        ]
    }

    /// The value at `point` of a value at the middle of each cell, read between the four nearest
    /// middles; 0 outside.
    fn read(&self, values: &[f32], point: Point) -> f64 {
        let x = (point.x - self.origin.x) / CELL - 0.5;
        let y = (point.y - self.origin.y) / CELL - 0.5;
        if x < 0.0 || y < 0.0 {
            return 0.0;
        }
        let (column, row) = (x.floor() as usize, y.floor() as usize);
        if column + 1 >= self.columns || row + 1 >= self.rows {
            return 0.0;
        }
        let (across, up) = (x - column as f64, y - row as f64);
        let at = |column: usize, row: usize| f64::from(values[row * self.columns + column]);
        let low = at(column, row) * (1.0 - across) + at(column + 1, row) * across;
        let high = at(column, row + 1) * (1.0 - across) + at(column + 1, row + 1) * across;
        low * (1.0 - up) + high * up
    }
}

/// The bed of the lake round a mouth as the water has shaped it.
#[derive(Debug)]
pub(super) struct Scour {
    pub(super) grid: Grid,
    /// How deep each cell of the lake's tidal water was made, below high water, in metres; 0 for a
    /// cell that is not.
    made: Vec<f32>,
    /// How deep the water has shaped it.
    shaped: Vec<f32>,
    /// How much of the tide's fall reaches it.
    tide: Vec<f32>,
    /// How much deeper the bed is than it was made, in metres (shallower where negative), to the
    /// centimetre: the tide's share of the way from made to shaped.
    pub(super) change: Vec<f32>,
}

impl Scour {
    /// How much deeper the bed is at `point` than it was made, in metres.
    pub(super) fn change_at(&self, point: Point) -> f64 {
        self.grid.read(&self.change, point)
    }

    /// The water the tide brings up the river between low and high water, in cubic metres: its
    /// prism, which runs out again on the ebb.
    pub(super) fn prism(&self) -> f64 {
        (0..self.grid.count())
            .map(|index| {
                let (made, shaped, tide) = (
                    f64::from(self.made[index]),
                    f64::from(self.shaped[index]),
                    f64::from(self.tide[index]),
                );
                let depth = made + tide * (shaped - made);
                CELL * CELL * (TIDE_RANGE_METRES * tide).min(depth)
            })
            .sum()
    }

    /// How far below high water the water stands at `point` at low tide, in metres: the tide's
    /// fall, as much of it as reaches the river there.
    pub(super) fn low_water_at(&self, point: Point) -> f64 {
        TIDE_RANGE_METRES * self.grid.read(&self.tide, point)
    }
}

/// The bed of the river round the mouth of `surface` as it was made, before the water shapes it:
/// each cell of the lake the tide reaches, how deep it is and how much of the tide reaches it. `None`
/// with no mouth.
pub(super) fn made(surface: &Surface) -> Option<Scour> {
    let grid = Grid::of(surface)?;
    // each cell's own ground and height, so read on every core, in runs kept in order
    let cell = |index: usize| -> (f32, f32) {
        let point = grid.centre(index);
        let sea = match surface.ground(point).map(|ground| rules(ground).role) {
            Some(Role::OpenWater(bed)) => bed.sea,
            _ => return (0.0, 0.0),
        };
        let height = surface.height(point).unwrap_or(0.0);
        if height >= 0.0 {
            return (0.0, 0.0);
        }
        // the sea's bed only as the river's is carried on into it (`next`)
        if sea {
            return (-height as f32, 0.0);
        }
        let tide = surface.tide_share(point, false);
        if tide > 0.0 {
            (-height as f32, tide as f32)
        } else {
            (0.0, 0.0)
        }
    };
    let (made, tide): (Vec<f32>, Vec<f32>) =
        crate::parallel::in_parallel(&crate::parallel::runs(grid.count(), 256), |run| {
            run.clone().map(cell).collect::<Vec<_>>()
        })
        .into_iter()
        .flatten()
        .unzip();
    Some(Scour {
        grid,
        shaped: made.clone(),
        change: vec![0.0; made.len()],
        made,
        tide,
    })
}

/// The bed one round further than `scour`, with the lake's flow on it at low water (`velocity`, east
/// and north in metres a second), on the mouth of `surface`. `None` when no river runs through it.
pub(super) fn next(
    surface: &Surface,
    scour: &Scour,
    velocity: &dyn Fn(Point) -> [f64; 2],
) -> Option<Scour> {
    let Scour {
        grid,
        made,
        tide,
        shaped,
        ..
    } = scour;
    let grid = *grid;
    let is_sea = |index: usize| {
        surface
            .ground(grid.centre(index))
            .is_some_and(|ground| matches!(rules(ground).role, Role::OpenWater(bed) if bed.sea))
    };
    let fall = |index: usize| TIDE_RANGE_METRES * f64::from(tide[index]);
    let depth = |index: usize| {
        f64::from(made[index]) + f64::from(tide[index]) * f64::from(shaped[index] - made[index])
    };
    // how deep the water is at low water: a dry cell is a film the river crosses (`layout/lakes`)
    let low = |index: usize| film(depth(index) - fall(index));

    // whether the river runs out across the border at low water
    let looks = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)];
    let mut river = 0.0;
    for index in (0..grid.count()).filter(|index| tide[*index] > 0.0) {
        let [east, north] = velocity(grid.centre(index));
        for (face, beside) in grid.faces(index).into_iter().enumerate() {
            if beside.is_some_and(is_sea) {
                let (look_east, look_north) = looks[face];
                river += (east * look_east + north * look_north).max(0.0) * low(index) * CELL;
            }
        }
    }
    if river < 0.1 {
        return None;
    }

    // each cell a round nearer the depth at which the river at low water neither scours nor fills
    let shaped: Vec<f32> = (0..grid.count())
        .map(|index| {
            if tide[index] <= 0.0 {
                return 0.0;
            }
            let now = f64::from(shaped[index]);
            let [east, north] = velocity(grid.centre(index));
            // the flow at low water, held back by the bed where it is shallow (`layout/lakes`)
            let carried = east.hypot(north) * low(index);
            let running = smoothstep(STILL, RUNNING, carried);
            // where the water runs, its channel; where it stands, sand settles to a flat that dries
            // when the tide is out
            let wanted = fall(index) * (1.0 - FLAT * (1.0 - running)) + carried / SCOURING_SPEED;
            let step = SETTLING * (wanted - now);
            let step = if step > 0.0 { step * running } else { step };
            (now + step).clamp(SHALLOWEST.min(now), DEEPEST) as f32
        })
        .collect();
    let mut change: Vec<f32> = (0..grid.count())
        .map(|index| f64::from(tide[index]) * f64::from(shaped[index] - made[index]))
        .map(|change| change as f32)
        .collect();
    // the cells of the sea along the border at least as deep as the river's beside them, so the
    // border, read between the two, does not dip
    let along_the_border: Vec<(usize, f32)> = (0..grid.count())
        .filter(|index| tide[*index] <= 0.0 && is_sea(*index))
        .filter_map(|index| {
            let river: Vec<f32> = grid
                .faces(index)
                .into_iter()
                .flatten()
                .filter(|beside| tide[*beside] > 0.0)
                .map(|beside| made[beside] + change[beside] - made[index])
                .collect();
            (!river.is_empty()).then(|| (index, river.iter().sum::<f32>() / river.len() as f32))
        })
        .collect();
    let mut shaped_here: Vec<bool> = tide.iter().map(|tide| *tide > 0.0).collect();
    for (index, deepest) in along_the_border {
        change[index] = change[index].max(deepest);
        shaped_here[index] = true;
    }
    // smoothed once over the cells round each, as a bed is over a few metres: the cells are read
    // straight between their middles, and a channel's side between two cells 4 m apart would be a
    // step, and the river's cells and the sea's beside them would meet in one
    let (columns, rows) = (grid.columns, grid.rows);
    let change: Vec<f32> = (0..grid.count())
        .map(|index| {
            if !shaped_here[index] {
                return change[index];
            }
            let (column, row) = ((index % columns) as i64, (index / columns) as i64);
            let mut sum = 0.0;
            let mut count = 0.0;
            for row in row - 1..=row + 1 {
                for column in column - 1..=column + 1 {
                    if row >= 0
                        && column >= 0
                        && (row as usize) < rows
                        && (column as usize) < columns
                    {
                        sum += change[row as usize * columns + column as usize];
                        count += 1.0;
                    }
                }
            }
            sum / count
        })
        .collect();
    let change = change
        .into_iter()
        .map(|change| (change * 100.0).round() / 100.0)
        .collect();
    Some(Scour {
        grid,
        made: made.clone(),
        shaped,
        tide: tide.clone(),
        change,
    })
}
