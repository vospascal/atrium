//! The channels the water carves out over the sea's sand from a river's mouth (Pascal, 2026-12-13: a
//! river stopped dead on the sand at low tide; "we know the m3/s"). Up the river the water shapes its
//! own bed in rounds with the lake's flow (`scour.rs`); beyond the border there is no lake and no
//! solved flow, and the river's water runs on over the sea's bed, which falls away from the shore, and
//! cuts its way to where the sea keeps water at low tide (the river at Katwijk runs straight out
//! between its sandbanks to the surf).
//!
//! What runs, in cubic metres a second: the river's, which crosses the border where its flow at low
//! water does (in the channels `scour.rs` shaped), with the ebb of the tide's prism up the river
//! added to it; each stream that ends on the sea's sand, its own discharge, speed times width times
//! depth; and the water each cell of the sea's sand holds between high and low water, which leaves on
//! the ebb at its peak at pi times that prism over the tide's period.
//!
//! Where it runs: down the bed to the sea, the way water drains at low tide. The sea is the cells of
//! the sea that keep `WET_AT_LOW_WATER` of water at low tide by themselves. From there the water is
//! flooded back up (a priority flood, Barnes, Lehman and Mulla 2014): each cell drains to the
//! neighbour it was reached from, so every cell has a way down to the sea that never climbs more than
//! it must.
//!
//! How big: a channel carries its peak flow at `SCOURING_SPEED` (`scour.rs`), so its cross-section is
//! the flow over that speed, `WIDE_FOR_DEEP` times as wide as it is deep, with its sides at
//! `STEEPEST_SIDE`. Its floor is that deep below low water, so a river's is wet when the tide is out,
//! and no deeper below the sand than its water is deep, so a stream's is a groove in the beach and
//! not a trench (a trench across the surf bent the waves' rows). Where it comes out in the sea its
//! floor rises to the sea's own bed (`SHOALING`), as a channel shoals onto the sand it brings out.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::f64::consts::PI;

use crate::kinds::{rules, LineFamily, Role, TIDE_RANGE_METRES};
use crate::layout::lakes::film;
use crate::layout::lines::{Flow, Line};
use crate::point::Point;

use super::scour::{Grid, CELL, SCOURING_SPEED, TIDE_PERIOD_SECONDS};
use super::Surface;

/// The side of a cell the carved bed is kept in, in metres, read between cells.
const CARVE_CELL: f64 = 1.0;

/// How much water the sea's own bed keeps at low tide where the water has reached the sea, in metres.
/// By eye.
const WET_AT_LOW_WATER: f64 = 0.6;

/// How much a channel's floor falls each metre from where it comes out in the sea, where its floor
/// is the sea's own bed: 1 in 40, by eye.
pub(super) const SHOALING: f64 = 1.0 / 40.0;

/// How many times as wide as it is deep a channel is, across its floor. Tidal creeks are 5 to 10;
/// by eye.
pub(super) const WIDE_FOR_DEEP: f64 = 8.0;

/// The least flow that carves a channel, in m3/s: less soaks into the sand. By eye.
pub(super) const LEAST_FLOW: f64 = 0.2;

/// How many steps a doubling of the flow is sized in: a channel is as big as its flow rounded to the
/// nearest step, 9 % apart, so that an edit that changes the river's flow by a hair leaves the
/// channels and the pieces of the map they run through as they were.
const STEPS_A_DOUBLING: f64 = 8.0;

/// The steepest a carved channel's side is, and the bed against land: 1 in 5, by eye (sand under water
/// stands at up to about 30 degrees, a slope of 0.58; the river's bed as `scour.rs` shapes it reaches
/// about 1 in 2 at the worst of the start maps).
pub(crate) const STEEPEST_SIDE: f64 = 0.2;

/// How many cells up and down a channel the line it is carved along is averaged over, so that it
/// bends where the cells turn in steps of 45 degrees.
const SMOOTHING: usize = 3;

/// The deepest any channel is carved below high water, in metres, which bounds how far a cell's side
/// reaches.
pub(super) const DEEPEST: f64 = 8.0;

/// `flow` rounded to the nearest of the steps channels are sized in.
pub(super) fn in_steps(flow: f64) -> f64 {
    ((flow.log2() * STEPS_A_DOUBLING).round() / STEPS_A_DOUBLING).exp2()
}

/// The bed the water carved over the sea's sand, kept in cells of `CARVE_CELL`.
#[derive(Debug)]
pub(super) struct Carved {
    origin: Point,
    columns: usize,
    rows: usize,
    /// How deep the bed is at least at each corner of a cell, below high water, in metres.
    depths: Vec<f32>,
    /// How far below high water the water stands at low tide in the channel at each corner, in
    /// metres: its floor less the depth of its own water, which runs down it however low the tide;
    /// the tide's range where no channel is.
    stands: Vec<f32>,
    /// Each stretch of channel carved. What the heights' prints note.
    pub(super) stretches: Vec<Stretch>,
}

/// A stretch of channel carved over the sand, from one cell to the next down the way its water goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Stretch {
    pub(super) from: Point,
    pub(super) to: Point,
    /// How deep its floor is below high water at `from` and at `to`, in metres: it slopes from one to
    /// the other, so that a channel down a sloping beach is no stair of level floors.
    pub(super) floor: [f64; 2],
    /// Half the width of its floor, in metres.
    pub(super) half: f64,
    /// How deep its own water stands on its floor, in metres, however low the tide.
    pub(super) deep: f64,
}

impl Stretch {
    /// How deep its floor is below high water across from `point`, and how far `point` is from
    /// its line, in metres.
    fn floor_at(&self, point: Point) -> (f64, f64) {
        let along = self.to - self.from;
        let length_squared = along.x * along.x + along.y * along.y;
        let share = if length_squared > 0.0 {
            (((point.x - self.from.x) * along.x + (point.y - self.from.y) * along.y)
                / length_squared)
                .clamp(0.0, 1.0)
        } else {
            0.0
        };
        (
            self.floor[0] + (self.floor[1] - self.floor[0]) * share,
            point.distance_to_segment(self.from, self.to),
        )
    }
}

impl Carved {
    /// How deep the carved bed is at least at `point`: 0 where nothing was carved.
    pub(super) fn depth_at(&self, point: Point) -> f64 {
        let x = (point.x - self.origin.x) / CARVE_CELL;
        let y = (point.y - self.origin.y) / CARVE_CELL;
        if x < 0.0 || y < 0.0 {
            return 0.0;
        }
        let (column, row) = (x.floor() as usize, y.floor() as usize);
        if column + 1 >= self.columns || row + 1 >= self.rows {
            return 0.0;
        }
        self.read(&self.depths, column, row, x - column as f64, y - row as f64)
    }

    /// How far below high water the water stands at low tide at `point`, in metres, where a channel
    /// carved over the sand holds its own water there: its floor less the depth of the water that
    /// runs down it. `None` where no channel holds water.
    pub(super) fn stand_at(&self, point: Point) -> Option<f64> {
        let x = (point.x - self.origin.x) / CARVE_CELL;
        let y = (point.y - self.origin.y) / CARVE_CELL;
        if x < 0.0 || y < 0.0 {
            return None;
        }
        let (column, row) = (x.floor() as usize, y.floor() as usize);
        if column + 1 >= self.columns || row + 1 >= self.rows {
            return None;
        }
        let stand = self.read(&self.stands, column, row, x - column as f64, y - row as f64);
        (stand < TIDE_RANGE_METRES - 1e-3).then_some(stand)
    }

    /// A print of all `depth_at` and `stand_at` read: the grid and its two values a corner.
    pub(super) fn print(&self) -> u64 {
        let mix = |print: u64, bits: u64| (print ^ bits).wrapping_mul(0x0000_0100_0000_01b3);
        let grid = [
            self.origin.x.to_bits(),
            self.origin.y.to_bits(),
            self.columns as u64,
            self.rows as u64,
        ];
        grid.into_iter()
            .chain(self.depths.iter().map(|depth| u64::from(depth.to_bits())))
            .chain(self.stands.iter().map(|stand| u64::from(stand.to_bits())))
            .fold(0xcbf2_9ce4_8422_2325, mix)
    }

    /// `values` read between the four corners of the cell at `column` and `row`, `across` and `up`
    /// of the way along it.
    fn read(&self, values: &[f32], column: usize, row: usize, across: f64, up: f64) -> f64 {
        let at = |column: usize, row: usize| f64::from(values[row * self.columns + column]);
        let low = at(column, row) * (1.0 - across) + at(column + 1, row) * across;
        let high = at(column, row + 1) * (1.0 - across) + at(column + 1, row + 1) * across;
        low * (1.0 - up) + high * up
    }
}

/// The bed the water carves over the sea's sand round the mouth of `surface`, from the river's water
/// across the border and of `lines` that end on the sand; `None` on a map with no mouth. The river's
/// flow at low water (`at_low_water`, east and north in metres a second, with the water's surface
/// `low_water` metres below high water at a point) says how much it brings and where along the border
/// it crosses, in its channels; the ebb of the tide's `prism` up the river is added to it, crossing
/// where the river does.
pub(super) fn carved(
    surface: &Surface,
    lines: &[Line],
    at_low_water: &dyn Fn(Point) -> [f64; 2],
    low_water: &dyn Fn(Point) -> f64,
    prism: f64,
) -> Option<Carved> {
    let grid = Grid::of(surface)?;
    let (columns, rows) = (grid.columns, grid.rows);
    let centre = |index: usize| grid.centre(index);

    // each cell: open water, of the sea or not, and its bed's height above high water
    // (each cell's own, so read on every core, in runs kept in order)
    let cell = |index: usize| {
        let point = centre(index);
        let Role::OpenWater(bed) = rules(surface.ground(point)?).role else {
            return None;
        };
        let height = surface.height(point)?;
        (height < 0.0).then_some((bed.sea, height))
    };
    let cells: Vec<Option<(bool, f64)>> =
        crate::parallel::in_parallel(&crate::parallel::runs(grid.count(), 256), |run| {
            run.clone().map(cell).collect::<Vec<_>>()
        })
        .into_iter()
        .flatten()
        .collect();
    let sea = |index: usize| {
        cells[index]
            .filter(|(sea, _)| *sea)
            .map(|(_, height)| height)
    };

    let neighbours = |index: usize| {
        let (column, row) = ((index % columns) as i64, (index / columns) as i64);
        [
            (1, 0),
            (1, 1),
            (0, 1),
            (-1, 1),
            (-1, 0),
            (-1, -1),
            (0, -1),
            (1, -1),
        ]
        .into_iter()
        .filter_map(move |(east, north)| {
            let (column, row) = (column + east, row + north);
            // `then`, not `then_some`: the index of a neighbour off the grid (a row of -1) is not
            // to be worked out at all, it overflows
            (column >= 0 && row >= 0 && column < columns as i64 && row < rows as i64)
                .then(|| row as usize * columns + column as usize)
        })
    };
    let on_the_edge = |index: usize| {
        let (column, row) = (index % columns, index / columns);
        column == 0 || row == 0 || column + 1 == columns || row + 1 == rows
    };

    // flooded up from the sea that keeps water at low tide: the order the cells are reached in, and
    // where each drains to
    let key = |height: f64| (height * 1e4).round() as i64;
    let mut receiver: Vec<Option<usize>> = vec![None; cells.len()];
    let mut reached = vec![false; cells.len()];
    let mut order = Vec::new();
    let mut waiting = BinaryHeap::new();
    // the river's bed carried across the border is the river's, not the sea's deep water
    let river_bed = |index: usize| {
        surface
            .chains
            .mouth
            .as_ref()
            .and_then(|mouth| mouth.scour.as_ref())
            .is_some_and(|scour| scour.change_at(centre(index)) != 0.0)
    };
    let seas: Vec<(usize, f64)> = (0..cells.len())
        .filter_map(|index| sea(index).map(|height| (index, height)))
        .collect();
    for (index, height) in seas {
        let deep = height <= -(TIDE_RANGE_METRES + WET_AT_LOW_WATER) && !river_bed(index);
        if deep || on_the_edge(index) {
            reached[index] = true;
            waiting.push(Reverse((key(height), index)));
        }
    }
    while let Some(Reverse((level, index))) = waiting.pop() {
        order.push(index);
        for next in neighbours(index) {
            let Some(height) = sea(next) else { continue };
            if reached[next] {
                continue;
            }
            reached[next] = true;
            receiver[next] = Some(index);
            waiting.push(Reverse((key(height).max(level), next)));
        }
    }

    // what each cell of the sea's sand brings: its own ebb, and the river where it crosses the border
    let area = CELL * CELL;
    let mut flow: Vec<f64> = (0..cells.len())
        .map(|index| {
            sea(index).map_or(0.0, |height| {
                PI * area * TIDE_RANGE_METRES.min(-height) / TIDE_PERIOD_SECONDS
            })
        })
        .collect();
    let looks = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)];
    let mut crossing = vec![0.0; cells.len()];
    for (index, cell) in cells.iter().enumerate() {
        let Some((false, height)) = *cell else {
            continue;
        };
        let point = centre(index);
        let out_of = |[east, north]: [f64; 2], face: usize| {
            let (look_east, look_north) = looks[face];
            (east * look_east + north * look_north).max(0.0)
        };
        let low = at_low_water(point);
        let low_depth = film(-height - low_water(point));
        for (face, beside) in grid.faces(index).into_iter().enumerate() {
            let Some(beside) = beside.filter(|beside| sea(*beside).is_some()) else {
                continue;
            };
            crossing[beside] += out_of(low, face) * low_depth * CELL;
        }
    }
    // what the river brings at the ebb's strongest: its own, and the tide's prism up the river
    let crossings: f64 = crossing.iter().sum();
    let brought = crossings + PI * prism / TIDE_PERIOD_SECONDS;
    if crossings > 0.0 {
        for (index, share) in crossing.iter().enumerate() {
            flow[index] += brought * share / crossings;
        }
    }
    for line in lines {
        let (LineFamily::Water(channel), Some(way), false) = (line.family, line.flow, line.closed)
        else {
            continue;
        };
        let end = match way {
            Flow::Forward => line.points.last(),
            Flow::Backward => line.points.first(),
        };
        let Some(end) = end else { continue };
        let nearest = (0..cells.len())
            .filter(|index| sea(*index).is_some())
            .map(|index| (centre(index).distance(*end), index))
            .filter(|(distance, _)| *distance <= 3.0 * CELL)
            .min_by(|one, other| one.0.total_cmp(&other.0).then(one.1.cmp(&other.1)));
        if let Some((_, index)) = nearest {
            flow[index] += channel.speed * line.width * channel.depth;
        }
    }

    // gathered down to the sea, the farthest first
    for index in order.iter().rev() {
        if let Some(down) = receiver[*index] {
            flow[down] += flow[*index];
        }
    }

    // the channels: the cells that carry enough, each with the cell up it that brings the most
    let carries = |index: usize| reached[index] && flow[index] >= LEAST_FLOW;
    let mut main_up: Vec<Option<usize>> = vec![None; cells.len()];
    for index in order.iter().copied().filter(|index| carries(*index)) {
        if let Some(down) = receiver[index].filter(|down| carries(*down)) {
            let better = main_up[down].is_none_or(|other| {
                flow[index] > flow[other] || (flow[index] == flow[other] && index < other)
            });
            if better {
                main_up[down] = Some(index);
            }
        }
    }
    // each channel's line averaged over a few cells up and down it
    let smoothed = |index: usize| {
        let mut sum = centre(index);
        let mut count = 1.0;
        let (mut up, mut down) = (index, index);
        for _ in 0..SMOOTHING {
            if let Some(next) = main_up[up] {
                up = next;
                sum = sum + centre(up);
                count += 1.0;
            }
            if let Some(next) = receiver[down].filter(|next| carries(*next)) {
                down = next;
                sum = sum + centre(down);
                count += 1.0;
            }
        }
        sum * (1.0 / count)
    };

    // how far each cell is from the sea down the way its water goes, the sea first
    let mut to_the_sea = vec![0.0; cells.len()];
    for index in order.iter().copied() {
        if let Some(down) = receiver[index] {
            to_the_sea[index] = to_the_sea[down] + centre(index).distance(centre(down));
        }
    }
    // each carrying cell's floor below high water and how deep its water is
    let floor_of = |index: usize| {
        let section = in_steps(flow[index]) / SCOURING_SPEED;
        let deep = (section / WIDE_FOR_DEEP).sqrt();
        // its floor rises to the sea's own bed where it comes out, as a channel shoals onto the sand
        // it brings out (its ebb delta), and does not end in a step
        let shoaling = TIDE_RANGE_METRES + WET_AT_LOW_WATER + SHOALING * to_the_sea[index];
        // as deep below low water as its water is, and no deeper below the sand: a river's is wet at
        // low water, and a stream's a groove in the beach that its water runs down, not a trench
        let below_the_sand = cells[index].map_or(0.0, |(_, height)| -height) + deep;
        let floor = (TIDE_RANGE_METRES + deep)
            .min(below_the_sand)
            .min(shoaling)
            .min(DEEPEST);
        (floor, deep)
    };
    let mut stretches = Vec::new();
    for index in order.iter().copied().filter(|index| carries(*index)) {
        let Some(down) = receiver[index] else {
            continue;
        };
        let (floor, deep) = floor_of(index);
        // it slopes to the floor of the cell below, or ends level where the channel ends
        let (to, floor_down) = if carries(down) {
            (smoothed(down), floor_of(down).0)
        } else {
            (centre(down), floor)
        };
        stretches.push(Stretch {
            from: smoothed(index),
            to,
            floor: [floor, floor_down],
            half: 0.5 * WIDE_FOR_DEEP * deep,
            deep,
        });
    }

    Some(carve(
        stretches,
        grid.origin,
        Point::new(columns as f64 * CELL, rows as f64 * CELL),
        Held::WhereDeeper,
    ))
}

/// Where the water a channel keeps at low tide is held (`carve`).
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Held {
    /// Where the channel's bed is deeper than the water's level, the lowest level of the stretches there: a
    /// groove over the sea's sand, each stretch of which is level.
    WhereDeeper,
    /// Over the whole cut, at the level of the stretch that cuts deepest there, which goes on along the channel as
    /// its floor does: its water's edge lies on its sides wherever its floor slopes, not on a cell's edge.
    OverTheCut,
}

/// `stretches` carved into the bed over the box from `low` that is `size` across: a flat floor across each one's
/// width, its sides at the steepest sand stands, and the water that runs down it standing on its floor however low
/// the tide, `held` so.
pub(super) fn carve(stretches: Vec<Stretch>, low: Point, size: Point, held: Held) -> Carved {
    let carve_columns = (size.x / CARVE_CELL) as usize + 1;
    let carve_rows = (size.y / CARVE_CELL) as usize + 1;
    let mut depths = vec![0.0_f32; carve_columns * carve_rows];
    let mut stands = vec![TIDE_RANGE_METRES as f32; carve_columns * carve_rows];
    for stretch in &stretches {
        let (from, to, half) = (stretch.from, stretch.to, stretch.half);
        let reach = half + stretch.floor[0].max(stretch.floor[1]) / STEEPEST_SIDE;
        let column_range = |a: f64, b: f64| {
            let least = ((a.min(b) - reach - low.x) / CARVE_CELL).floor().max(0.0) as usize;
            let most = ((a.max(b) + reach - low.x) / CARVE_CELL).ceil() as usize;
            least..=most.min(carve_columns - 1)
        };
        let row_range = |a: f64, b: f64| {
            let least = ((a.min(b) - reach - low.y) / CARVE_CELL).floor().max(0.0) as usize;
            let most = ((a.max(b) + reach - low.y) / CARVE_CELL).ceil() as usize;
            least..=most.min(carve_rows - 1)
        };
        for row in row_range(from.y, to.y) {
            for column in column_range(from.x, to.x) {
                let point = Point::new(
                    low.x + column as f64 * CARVE_CELL,
                    low.y + row as f64 * CARVE_CELL,
                );
                let (floor, off) = stretch.floor_at(point);
                let depth = (floor - STEEPEST_SIDE * (off - half).max(0.0)) as f32;
                let index = row * carve_columns + column;
                // the water that runs down it stands this deep on its floor, however low the tide
                let stand = (floor - stretch.deep).max(0.0) as f32;
                match held {
                    Held::WhereDeeper => {
                        if depth > stand {
                            stands[index] = stands[index].min(stand);
                        }
                    }
                    Held::OverTheCut => {
                        if depth > 0.0 && depth > depths[index] {
                            stands[index] = if stretch.deep > 0.0 {
                                stand
                            } else {
                                TIDE_RANGE_METRES as f32
                            };
                        }
                    }
                }
                depths[index] = depths[index].max(depth);
            }
        }
    }
    Carved {
        origin: low,
        columns: carve_columns,
        rows: carve_rows,
        depths,
        stands,
        stretches,
    }
}
