//! Lines of equal height by marching squares on a 1 m grid fixed to the world.
//!
//! The levels are `0.25 + i * interval` for a whole number `i`, negative below
//! the water, and the interval follows the map (`interval_for`): 0.5 m for a
//! map whose highest land is 8 m or less, 1 m up to 20 m, 2 m up to 40 m and
//! 5 m above, the interval of a paper map of downs and cliffs. The
//! quarter metre stays at every interval: the flat kinds stand at 0.5, 0.9,
//! 1.0 and 1.1 m, a little way from every level, so a flat field has none,
//! and 0 (the shore) is never one, so no shore is drawn twice.
//!
//! Where the interval is more than 0.5 m a land level has a half-way level
//! between it and the next, `0.25 + (i + 1/2) * interval`, the supplementary
//! contour of a paper map: it is what shows a low rise or a shallow dip on a
//! map whose interval was chosen for a high dune. These are traced here like
//! any other and say so (`is_halfway`); which stretches of them are worth
//! drawing is the drawing's to decide.
//!
//! The index lines are the levels with `i % 4 == 0` and `i != 0`: every
//! fourth level, which the drawing makes heavier and numbers, and not the foot
//! line `i = 0`, a quarter metre over the water, which follows every shore,
//! ditch bank and pond and would be heavy and numbered along each of them.
//!
//! The lines run to the rim. The grid has no height outside the map, and none
//! is sampled there: the grid is extended one step outwards, each point just
//! outside taking the mean of the samples inside it that it touches, the lines
//! are traced over the extended grid, and every line is clipped to the map
//! where it leaves it, at the rim to a millionth of a metre. What the lines do
//! in the strip outside, which is thrown away, is of no matter.

use std::ops::Range;

use crate::parallel::{in_parallel, runs};
use crate::point::Point;

/// The side of a cell of the grid, in metres.
const STEP: f64 = 1.0;
/// The level that `i = 0` is, in metres above the water.
const FIRST_LEVEL: f64 = 0.25;
/// Every this many levels one is an index line.
pub(super) const INDEX_EVERY: i64 = 4;
/// An interval this long or shorter has no half-way lines: at 0.5 m the lines
/// are close enough on any ground that is not flat.
const HALFWAY_ABOVE: f64 = 0.5;

/// How far apart the levels are on a map whose highest land stands `range`
/// metres above the water: 0.5 m up to 8 m, 1 m up to 20 m, 2 m up to 40 m and
/// 5 m above that (a down of chalk to about 100 m: 20 lines up its cliff, where
/// 2 m drew 50 and as many half-way lines between).
pub(super) fn interval_for(range: f64) -> f64 {
    if range <= 8.0 {
        0.5
    } else if range <= 20.0 {
        1.0
    } else if range <= 40.0 {
        2.0
    } else {
        5.0
    }
}

/// The grid points: whole metres of the world.
#[derive(Debug)]
pub(super) struct Grid {
    left: f64,
    bottom: f64,
    pub(super) columns: usize,
    pub(super) rows: usize,
}

impl Grid {
    pub(super) fn new(bounds: (Point, Point)) -> Grid {
        let (left, bottom) = (bounds.0.x.floor(), bounds.0.y.floor());
        Grid {
            left,
            bottom,
            columns: ((bounds.1.x.ceil() - left) / STEP) as usize + 1,
            rows: ((bounds.1.y.ceil() - bottom) / STEP) as usize + 1,
        }
    }

    pub(super) fn point(&self, column: usize, row: usize) -> Point {
        Point::new(
            self.left + column as f64 * STEP,
            self.bottom + row as f64 * STEP,
        )
    }

    /// The cell that `point` is in, as the column and row of its lower-left
    /// grid point and how far across and up the cell the point is, each from 0
    /// to 1; `None` outside the grid.
    pub(super) fn cell_of(&self, point: Point) -> Option<(usize, usize, f64, f64)> {
        let (across, up) = ((point.x - self.left) / STEP, (point.y - self.bottom) / STEP);
        if !(across >= 0.0 && up >= 0.0) {
            return None;
        }
        let (column, row) = (across.floor() as usize, up.floor() as usize);
        (column + 1 < self.columns && row + 1 < self.rows).then_some((
            column,
            row,
            across - column as f64,
            up - row as f64,
        ))
    }

    /// The columns whose points lie between the world's `from` and `to` east.
    pub(super) fn columns_within(&self, from: f64, to: f64) -> Range<usize> {
        within(self.left, self.columns, from, to)
    }

    /// The rows whose points lie between the world's `from` and `to` north.
    pub(super) fn rows_within(&self, from: f64, to: f64) -> Range<usize> {
        within(self.bottom, self.rows, from, to)
    }
}

/// The indices `0..count` of grid points from `origin` a step apart that lie
/// between `from` and `to`: empty when none do.
fn within(origin: f64, count: usize, from: f64, to: f64) -> Range<usize> {
    let first = (((from - origin) / STEP).ceil().max(0.0) as usize).min(count);
    let end = ((((to - origin) / STEP).floor() + 1.0).clamp(0.0, count as f64)) as usize;
    first..end.max(first)
}

/// One line of equal height: open where it runs off the sampled map, closed otherwise.
#[derive(Debug)]
pub(crate) struct Contour {
    /// The height it runs at, in metres above the water.
    pub(crate) level: f64,
    pub(crate) points: Vec<Point>,
    pub(crate) closed: bool,
    /// Which level it is: `level = 0.25 + step * interval`, or half an interval
    /// more for a half-way line.
    step: i64,
    /// Whether this is the half-way line between `step` and the next.
    halfway: bool,
}

impl Contour {
    pub(crate) fn below_water(&self) -> bool {
        self.level < 0.0
    }

    /// Whether this is an index line: a whole level with `i % 4 == 0` that is
    /// not the foot line `i = 0`.
    pub(crate) fn is_index(&self) -> bool {
        !self.halfway && self.step != 0 && self.step % INDEX_EVERY == 0
    }

    /// Whether this is a half-way line, between two levels of the interval.
    pub(crate) fn is_halfway(&self) -> bool {
        self.halfway
    }
}

/// The cells of the grid are walked in blocks of this many across and up when a level is traced.
const BLOCK: usize = 16;

/// The lowest and the highest height among the points of each block of cells (the points on the
/// block's far edges too), so that a level is traced only through the blocks that hold it.
/// A level passes through a cell only when one of its corners is at or above the level and
/// another below it, so a block whose lowest is not below the level, or whose highest is below
/// it, has no piece of that level. (A level crosses a few blocks of a map, and looking for it in
/// all of its four million cells was the most of what tracing took: 45 ms of the relief after an
/// edit of a 70 by 70 map went to 17.)
struct Blocks {
    across: usize,
    lowest: Vec<f64>,
    highest: Vec<f64>,
}

impl Blocks {
    /// The lowest and the highest of `heights`, skipping what is NaN (outside the map): such a
    /// point only takes its cell out of the tracing, and the block then holds the level for its
    /// other cells.
    fn of(grid: &Grid, heights: &[f64]) -> Blocks {
        let (across, up) = (
            (grid.columns - 1).div_ceil(BLOCK),
            (grid.rows - 1).div_ceil(BLOCK),
        );
        let found = in_parallel(&runs(up, 4), |block_rows| {
            let mut found = Vec::new();
            for block_row in block_rows.clone() {
                let rows = block_row * BLOCK..(block_row * BLOCK + BLOCK).min(grid.rows - 1) + 1;
                for block_column in 0..across {
                    let columns = block_column * BLOCK
                        ..(block_column * BLOCK + BLOCK).min(grid.columns - 1) + 1;
                    let (mut lowest, mut highest) = (f64::INFINITY, f64::NEG_INFINITY);
                    for row in rows.clone() {
                        for height in &heights
                            [row * grid.columns + columns.start..row * grid.columns + columns.end]
                        {
                            lowest = lowest.min(*height);
                            highest = highest.max(*height);
                        }
                    }
                    found.push((lowest, highest));
                }
            }
            found
        });
        let (lowest, highest) = found.into_iter().flatten().unzip();
        Blocks {
            across,
            lowest,
            highest,
        }
    }

    /// Whether a piece of `level` can be in the block: it has a point below the level and one at
    /// or above it.
    fn may_hold(&self, block_column: usize, block_row: usize, level: f64) -> bool {
        let block = block_row * self.across + block_column;
        self.lowest[block] < level && level <= self.highest[block]
    }
}

/// Which side of a cell a crossing is on: a side is a horizontal or a vertical
/// step between two grid points, named by its lower-left grid point. (Twelve bytes: a level
/// of a large map has a million of them.)
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Crossing {
    vertical: bool,
    column: u32,
    row: u32,
}

/// The contours of `grown`, the heights `extended` past the rim (NaN outside that), one for
/// each level `0.25 + step * interval` between `lowest` and `highest`, and, where the
/// interval is more than 0.5 m, one for each half-way level above the water,
/// in order of level, clipped to the points for which `inside` is true.
///
/// A level's lines depend on the heights and the level alone, so the levels are traced on every
/// core and put together in their order. (One after the other, each reading the whole grid, they
/// were a third of what the heights of a map of fifty thousand tiles took.)
pub(super) fn trace(
    grid: &Grid,
    grown: &[f64],
    lowest: f64,
    highest: f64,
    interval: f64,
    inside: impl Fn(Point) -> bool + Sync,
) -> Vec<Contour> {
    if !(lowest.is_finite() && highest.is_finite()) {
        return Vec::new();
    }
    // Levels are counted in half intervals: even ones are the whole levels,
    // odd ones the half-way levels.
    let half = interval / 2.0;
    let first = ((lowest - FIRST_LEVEL) / half).ceil() as i64;
    let last = ((highest - FIRST_LEVEL) / half).floor() as i64;
    let levels: Vec<(i64, bool, f64)> = (first..=last)
        .map(|halves| {
            (
                halves,
                halves.rem_euclid(2) == 1,
                FIRST_LEVEL + half * halves as f64,
            )
        })
        .filter(|(_, halfway, level)| !(*halfway && (interval <= HALFWAY_ABOVE || *level < 0.0)))
        .collect();
    let blocks = Blocks::of(grid, grown);
    in_parallel(&levels, |(halves, halfway, level)| {
        let mut contours = Vec::new();
        for mut contour in at_level(grid, grown, &blocks, *level) {
            contour.step = halves.div_euclid(2);
            contour.halfway = *halfway;
            contours.extend(clip(contour, &inside));
        }
        contours
    })
    .into_iter()
    .flatten()
    .collect()
}

/// Which points of a grid are inside the map, a bit a point: an eighth of a byte where a
/// second copy of the heights, NaN outside, was eight.
#[derive(Debug)]
pub(crate) struct Inside {
    bits: Vec<u64>,
}

impl Inside {
    /// The points of `heights` that have a height, found on every core a run of words at a time.
    fn of(heights: &[f64]) -> Inside {
        let words = heights.len().div_ceil(64);
        let bits = in_parallel(&runs(words, 4096), |run| {
            run.clone()
                .map(|word| {
                    let points = &heights[word * 64..(word * 64 + 64).min(heights.len())];
                    points
                        .iter()
                        .enumerate()
                        .filter(|(_, height)| !height.is_nan())
                        .fold(0u64, |bits, (bit, _)| bits | 1 << bit)
                })
                .collect::<Vec<u64>>()
        })
        .into_iter()
        .flatten()
        .collect();
        Inside { bits }
    }

    /// Whether the point at `place` of the grid, row after row, is inside the map.
    pub(crate) fn holds(&self, place: usize) -> bool {
        self.bits[place / 64] >> (place % 64) & 1 == 1
    }
}

/// The heights with each point just outside the map (NaN) that touches a
/// sample inside it, even at a corner, given the mean of the samples it touches,
/// and which points were inside. A cell with one corner inside then has all four.
pub(super) fn extended(grid: &Grid, mut heights: Vec<f64>) -> (Vec<f64>, Inside) {
    let inside = Inside::of(&heights);
    // Only a point inside is read, and only a point outside is written, so the rows are worked
    // out on every core from the heights as they were sampled and written after.
    let found = in_parallel(&runs(grid.rows, 32), |rows| {
        let mut found = Vec::new();
        for row in rows.clone() {
            for column in 0..grid.columns {
                if inside.holds(row * grid.columns + column) {
                    continue;
                }
                // The sum starts where the sum of an iterator of numbers does, which is at minus
                // nothing.
                let (mut sum, mut known) = (-0.0, 0usize);
                for up in row.saturating_sub(1)..=(row + 1).min(grid.rows - 1) {
                    for across in column.saturating_sub(1)..=(column + 1).min(grid.columns - 1) {
                        if inside.holds(up * grid.columns + across) {
                            sum += heights[up * grid.columns + across];
                            known += 1;
                        }
                    }
                }
                if known > 0 {
                    found.push((row * grid.columns + column, sum / known as f64));
                }
            }
        }
        found
    });
    for (place, height) in found.into_iter().flatten() {
        heights[place] = height;
    }
    (heights, inside)
}

/// The part of `contour` inside the map: the whole of it if it all is, otherwise
/// the open lines between where it leaves and where it comes back, each ending
/// on the rim.
fn clip(contour: Contour, inside: &impl Fn(Point) -> bool) -> Vec<Contour> {
    let mut points = contour.points;
    let flags: Vec<bool> = points.iter().map(|point| inside(*point)).collect();
    if flags.iter().all(|flag| *flag) {
        return vec![Contour {
            level: contour.level,
            points,
            closed: contour.closed,
            step: contour.step,
            halfway: contour.halfway,
        }];
    }
    if contour.closed {
        // Start at a point outside and come back to it, so that the ring is a
        // line that begins and ends outside.
        let first_outside = flags.iter().position(|flag| !*flag).unwrap_or(0);
        points.rotate_left(first_outside);
        points.push(points[0]);
    }
    let flags: Vec<bool> = points.iter().map(|point| inside(*point)).collect();
    // Where the segment from `outside` to `within` crosses the rim.
    let rim = |outside: Point, within: Point| {
        let (mut near, mut far) = (within, outside);
        for _ in 0..30 {
            let middle = (near + far) * 0.5;
            if inside(middle) {
                near = middle;
            } else {
                far = middle;
            }
        }
        near
    };
    let mut lines: Vec<Vec<Point>> = Vec::new();
    let mut run: Vec<Point> = Vec::new();
    for (index, point) in points.iter().enumerate() {
        if flags[index] {
            if run.is_empty() && index > 0 && !flags[index - 1] {
                run.push(rim(points[index - 1], *point));
            }
            run.push(*point);
        } else if !run.is_empty() {
            run.push(rim(*point, points[index - 1]));
            lines.push(std::mem::take(&mut run));
        }
    }
    if !run.is_empty() {
        lines.push(run);
    }
    lines
        .into_iter()
        .filter(|line| line.len() >= 2)
        .map(|points| Contour {
            level: contour.level,
            points,
            closed: false,
            step: contour.step,
            halfway: contour.halfway,
        })
        .collect()
}

fn at_level(grid: &Grid, heights: &[f64], blocks: &Blocks, level: f64) -> Vec<Contour> {
    let height = |column: usize, row: usize| heights[row * grid.columns + column];
    // Where the line crosses a side, by linear interpolation along it.
    let crossing_point = |side: Crossing| {
        let (column, row) = (side.column as usize, side.row as usize);
        let start = height(column, row);
        let (end_column, end_row) = if side.vertical {
            (column, row + 1)
        } else {
            (column + 1, row)
        };
        let end = height(end_column, end_row);
        let along = ((level - start) / (end - start)).clamp(0.0, 1.0);
        let from = grid.point(column, row);
        let to = grid.point(end_column, end_row);
        from + (to - from) * along
    };

    // The cells are visited row after row and, along a row, left to right, as if every cell were
    // looked at: the order of the pieces decides where a closed line starts. The blocks only say
    // which stretches of a row have nothing in them.
    let mut pieces: Vec<(Crossing, Crossing)> = Vec::new();
    for row in 0..grid.rows - 1 {
        for block_column in 0..blocks.across {
            if !blocks.may_hold(block_column, row / BLOCK, level) {
                continue;
            }
            let columns =
                block_column * BLOCK..(block_column * BLOCK + BLOCK).min(grid.columns - 1);
            for column in columns {
                let corners = [
                    height(column, row),
                    height(column + 1, row),
                    height(column + 1, row + 1),
                    height(column, row + 1),
                ];
                if corners.iter().any(|value| value.is_nan()) {
                    continue;
                }
                let case = corners
                    .iter()
                    .enumerate()
                    .map(|(bit, value)| usize::from(*value >= level) << bit)
                    .sum::<usize>();
                let side = |vertical: bool, column: usize, row: usize| Crossing {
                    vertical,
                    column: column as u32,
                    row: row as u32,
                };
                let bottom = side(false, column, row);
                let right = side(true, column + 1, row);
                let top = side(false, column, row + 1);
                let left = side(true, column, row);
                let middle_up = corners.iter().sum::<f64>() / 4.0 >= level;
                match case {
                    1 | 14 => pieces.push((left, bottom)),
                    2 | 13 => pieces.push((bottom, right)),
                    3 | 12 => pieces.push((left, right)),
                    4 | 11 => pieces.push((right, top)),
                    6 | 9 => pieces.push((bottom, top)),
                    7 | 8 => pieces.push((left, top)),
                    5 | 10 => {
                        // A saddle: the two high corners are joined or not by the middle.
                        let joined = (case == 5) == middle_up;
                        if joined {
                            pieces.push((bottom, right));
                            pieces.push((left, top));
                        } else {
                            pieces.push((left, bottom));
                            pieces.push((right, top));
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    join(&pieces, level, crossing_point)
}

/// Joins the pieces that share a crossing into lines.
fn join(
    pieces: &[(Crossing, Crossing)],
    level: f64,
    crossing_point: impl Fn(Crossing) -> Point,
) -> Vec<Contour> {
    // Every crossing with each piece end that is on it (a piece's number twice over, plus 1 for
    // its second end), in the order of the crossings and, at one crossing, of the pieces: one
    // list, sorted. (A table of a list per crossing was ten times the pieces themselves, and
    // what the tracing of a level held.) `place` says where each piece end is in that list, so
    // that the pieces that meet at a crossing are found beside it and not by a search.
    let mut at: Vec<(Crossing, u32)> = Vec::with_capacity(pieces.len() * 2);
    for (number, (first, second)) in pieces.iter().enumerate() {
        at.push((*first, number as u32 * 2));
        at.push((*second, number as u32 * 2 + 1));
    }
    at.sort_unstable();
    let mut place = vec![0u32; at.len()];
    for (index, (_, end)) in at.iter().enumerate() {
        place[*end as usize] = index as u32;
    }
    let mut used = vec![false; pieces.len()];
    let mut contours = Vec::new();
    // Open lines start at a crossing with one piece; whatever is left is a ring.
    let open_starts = at
        .chunk_by(|one, next| one.0 == next.0)
        .filter(|found| found.len() == 1)
        .map(|found| (found[0].0, found[0].1 as usize / 2));
    let ring_starts = (0..pieces.len()).map(|number| (pieces[number].0, number));
    for (is_open, starts) in [
        (true, open_starts.collect::<Vec<_>>()),
        (false, ring_starts.collect()),
    ] {
        for (start, first_piece) in starts {
            if used[first_piece] {
                continue;
            }
            let mut crossings = vec![start];
            let (mut here, mut piece) = (start, first_piece);
            loop {
                used[piece] = true;
                let (first, second) = pieces[piece];
                let end = usize::from(first == here);
                here = if end == 1 { second } else { first };
                crossings.push(here);
                // The first piece end on this crossing, then those after it: the lowest number
                // that is not used yet.
                let mut index = place[piece * 2 + end] as usize;
                while index > 0 && at[index - 1].0 == here {
                    index -= 1;
                }
                let next = at[index..]
                    .iter()
                    .take_while(|(other, _)| *other == here)
                    .map(|(_, end)| *end as usize / 2)
                    .find(|number| !used[*number]);
                let Some(next) = next else {
                    break;
                };
                piece = next;
            }
            let closed = !is_open && crossings.first() == crossings.last();
            if closed {
                crossings.pop();
            }
            contours.push(Contour {
                level,
                points: crossings.into_iter().map(&crossing_point).collect(),
                closed,
                // The caller says which level it is.
                step: 0,
                halfway: false,
            });
        }
    }
    contours
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The contours of `height` over a grid of `columns` by `rows` points.
    fn trace_function(
        columns: usize,
        rows: usize,
        height: impl Fn(f64, f64) -> f64,
    ) -> Vec<Contour> {
        trace_at(columns, rows, 0.5, height)
    }

    fn trace_at(
        columns: usize,
        rows: usize,
        interval: f64,
        height: impl Fn(f64, f64) -> f64,
    ) -> Vec<Contour> {
        trace_inside_at(columns, rows, interval, height, |_, _| true)
    }

    /// The contours of `height` over a grid, which has a height only where
    /// `inside` is true: the map is the part of the plane for which it is.
    fn trace_inside(
        columns: usize,
        rows: usize,
        height: impl Fn(f64, f64) -> f64,
        inside: impl Fn(f64, f64) -> bool + Sync,
    ) -> Vec<Contour> {
        trace_inside_at(columns, rows, 0.5, height, inside)
    }

    fn trace_inside_at(
        columns: usize,
        rows: usize,
        interval: f64,
        height: impl Fn(f64, f64) -> f64,
        inside: impl Fn(f64, f64) -> bool + Sync,
    ) -> Vec<Contour> {
        let grid = Grid::new((
            Point::new(0.0, 0.0),
            Point::new((columns - 1) as f64, (rows - 1) as f64),
        ));
        assert_eq!((grid.columns, grid.rows), (columns, rows));
        let heights: Vec<f64> = (0..rows)
            .flat_map(|row| (0..columns).map(move |column| (column, row)))
            .map(|(column, row)| {
                let (x, y) = (column as f64, row as f64);
                if inside(x, y) {
                    height(x, y)
                } else {
                    f64::NAN
                }
            })
            .collect();
        let lowest = heights.iter().copied().fold(f64::INFINITY, f64::min);
        let highest = heights.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        trace(
            &grid,
            &extended(&grid, heights.clone()).0,
            lowest,
            highest,
            interval,
            |point| inside(point.x, point.y),
        )
    }

    #[test]
    fn the_interval_is_half_a_metre_up_to_8_m_a_metre_up_to_20_two_up_to_40_and_five_above() {
        assert_eq!(interval_for(0.0), 0.5);
        assert_eq!(interval_for(1.4), 0.5);
        assert_eq!(interval_for(8.0), 0.5);
        assert_eq!(interval_for(8.000_001), 1.0);
        assert_eq!(interval_for(14.4), 1.0);
        assert_eq!(interval_for(20.0), 1.0);
        assert_eq!(interval_for(20.000_001), 2.0);
        assert_eq!(interval_for(40.0), 2.0);
        assert_eq!(interval_for(40.000_001), 5.0);
        assert_eq!(interval_for(104.0), 5.0);
    }

    #[test]
    fn levels_are_a_quarter_metre_plus_whole_intervals_and_every_fourth_but_the_foot_is_an_index_line(
    ) {
        // A ramp from -2.2 m to 27.3 m, drawn at each of the three intervals.
        for interval in [0.5, 1.0, 2.0] {
            let ramp = trace_at(60, 4, interval, |x, _| -2.2 + x * 0.5);
            let whole: Vec<&Contour> = ramp.iter().filter(|line| !line.is_halfway()).collect();
            assert!(whole.len() >= 5, "interval {interval}");
            for line in &whole {
                let steps = (line.level - 0.25) / interval;
                assert!((steps - steps.round()).abs() < 1e-12, "{}", line.level);
                // Exactly the levels with a whole number of intervals that is a
                // multiple of 4, bar the foot line, which is level 0.25.
                assert_eq!(
                    line.is_index(),
                    steps.round() as i64 % 4 == 0 && steps.round() as i64 != 0,
                    "level {} at {interval}",
                    line.level
                );
                // 0 is never a level.
                assert!(line.level != 0.0);
            }
            assert!(whole
                .iter()
                .any(|line| line.level == 0.25 && !line.is_index()));
            let index_levels: Vec<f64> = whole
                .iter()
                .filter(|line| line.is_index())
                .map(|line| line.level)
                .collect();
            assert!(index_levels.len() >= 2, "{index_levels:?}");
            for pair in index_levels.windows(2) {
                // Every fourth level, except across the foot line, where the
                // one that would be the fifth is missing and the gap is twice as wide.
                let gap = pair[1] - pair[0];
                assert!(
                    (gap - 4.0 * interval).abs() < 1e-12 || (gap - 8.0 * interval).abs() < 1e-12,
                    "{gap} at {interval}"
                );
            }
            // A half-way line is never an index line.
            assert!(ramp
                .iter()
                .filter(|line| line.is_halfway())
                .all(|line| !line.is_index()));
        }
        // Below the water the same interval carries on: -4.75, -3.75, ... at 1 m, and i = -4 (-3.75) is an index.
        let below = trace_at(30, 4, 1.0, |x, _| -5.0 + x * 0.2);
        let levels: Vec<f64> = below.iter().map(|line| line.level).collect();
        assert_eq!(&levels[..3], [-4.75, -3.75, -2.75]);
        assert!(below
            .iter()
            .find(|line| line.level == -3.75)
            .unwrap()
            .is_index());
        assert!(!below
            .iter()
            .find(|line| line.level == -2.75)
            .unwrap()
            .is_index());
        // The foot line is a line, a quarter metre up, and not an index line.
        let foot = trace_at(30, 4, 1.0, |x, _| -1.0 + x * 0.2)
            .into_iter()
            .find(|line| line.level == 0.25)
            .unwrap();
        assert!(!foot.is_index());
    }

    #[test]
    fn above_half_a_metre_there_is_a_line_half_way_between_two_levels_on_land_and_none_below_the_water(
    ) {
        // 1 m: 0.75, 1.75, ... between the whole levels, and none under the water.
        let ramp = trace_at(60, 4, 1.0, |x, _| -2.2 + x * 0.23);
        let halfway: Vec<f64> = ramp
            .iter()
            .filter(|line| line.is_halfway())
            .map(|line| line.level)
            .collect();
        assert_eq!(
            halfway,
            [0.75, 1.75, 2.75, 3.75, 4.75, 5.75, 6.75, 7.75, 8.75, 9.75, 10.75]
        );
        // 2 m: 1.25, 3.25, ...
        let coarse = trace_at(60, 4, 2.0, |x, _| -2.2 + x * 0.23);
        let halfway: Vec<f64> = coarse
            .iter()
            .filter(|line| line.is_halfway())
            .map(|line| line.level)
            .collect();
        assert_eq!(halfway, [1.25, 3.25, 5.25, 7.25, 9.25, 11.25]);
        // The lines are in order of level, whole and half-way together.
        for interval in [1.0, 2.0] {
            let all = trace_at(60, 4, interval, |x, _| -2.2 + x * 0.23);
            assert!(all.windows(2).all(|pair| pair[0].level <= pair[1].level));
        }
        // At 0.5 m there are none.
        assert!(trace_at(60, 4, 0.5, |x, _| -2.2 + x * 0.23)
            .iter()
            .all(|line| !line.is_halfway()));
        // A half-way line runs where the ground is that high, like any other.
        let line = ramp.iter().find(|line| line.level == 3.75).unwrap();
        assert!(line
            .points
            .iter()
            .all(|point| (point.x - (3.75 + 2.2) / 0.23).abs() < 1e-9));
    }

    #[test]
    fn a_hill_has_a_closed_ring_at_each_level_at_the_radius_where_it_is_that_high() {
        // A cone 3.2 m high with its foot 8 m out: a ring at 0.25, 0.75, ... 2.75.
        let contours = trace_function(30, 30, |x, y| {
            let radius = ((x - 14.5).powi(2) + (y - 14.5).powi(2)).sqrt();
            (3.2 - 0.4 * radius).max(0.0)
        });
        let levels: Vec<f64> = contours.iter().map(|contour| contour.level).collect();
        assert_eq!(levels, [0.25, 0.75, 1.25, 1.75, 2.25, 2.75]);
        for ring in &contours {
            assert!(ring.closed, "level {}", ring.level);
            let wanted = (3.2 - ring.level) / 0.4;
            for point in &ring.points {
                let radius = ((point.x - 14.5).powi(2) + (point.y - 14.5).powi(2)).sqrt();
                // The cone is straight, so linear interpolation is nearly exact.
                assert!(
                    (radius - wanted).abs() < 0.12,
                    "level {}: {radius} against {wanted}",
                    ring.level
                );
            }
        }
    }

    #[test]
    fn a_ramp_has_a_line_across_it_for_each_level_that_ends_at_its_sides() {
        let ramp = trace_function(10, 6, |x, _| x * 0.3);
        let levels: Vec<f64> = ramp.iter().map(|contour| contour.level).collect();
        assert_eq!(levels, [0.25, 0.75, 1.25, 1.75, 2.25]);
        for line in &ramp {
            assert!(!line.closed);
            assert_eq!(line.points.len(), 6);
            let across = line.level / 0.3;
            assert!(line
                .points
                .iter()
                .all(|point| (point.x - across).abs() < 1e-9));
        }
    }

    #[test]
    fn a_saddle_is_joined_by_what_the_middle_says() {
        // High corners (0,0) and (1,1), low ones (1,0) and (0,1). Where the
        // middle is above the level the high corners join, so the lines cut off
        // the low corners; where it is below they cut off the high ones.
        let contours = trace_function(2, 2, |x, y| if x == y { 1.0 } else { 0.0 });
        assert_eq!(contours.len(), 4);
        assert!(contours.iter().all(|contour| contour.points.len() == 2));
        let at = |level: f64| -> Vec<Vec<Point>> {
            contours
                .iter()
                .filter(|contour| contour.level == level)
                .map(|contour| contour.points.clone())
                .collect()
        };
        let joined = at(0.25);
        assert!(joined
            .iter()
            .any(|points| points.contains(&Point::new(0.75, 0.0))
                && points.contains(&Point::new(1.0, 0.25))));
        let apart = at(0.75);
        assert!(apart
            .iter()
            .any(|points| points.contains(&Point::new(0.25, 0.0))
                && points.contains(&Point::new(0.0, 0.25))));
    }

    #[test]
    fn a_line_runs_to_the_rim_and_not_to_the_last_whole_cell() {
        // The map ends at x = 6.4, between grid points: the lines across the
        // ramp end on it, not at the last whole cell at x = 6.
        let ramp = trace_inside(10, 12, |_, y| y * 0.3, |x, _| x <= 6.4);
        let levels: Vec<f64> = ramp.iter().map(|contour| contour.level).collect();
        assert_eq!(levels, [0.25, 0.75, 1.25, 1.75, 2.25, 2.75, 3.25]);
        let mut checked = 0;
        for line in &ramp {
            assert!(!line.closed);
            // A line within a cell or two of the top or bottom of the grid has
            // the edge of the grid in its extension, and is not checked here.
            let across = line.level / 0.3;
            if !(1.5..=9.5).contains(&across) {
                continue;
            }
            checked += 1;
            let (first, last) = (line.points[0], line.points[line.points.len() - 1]);
            let (east, west) = if first.x > last.x {
                (first, last)
            } else {
                (last, first)
            };
            assert!(
                (east.x - 6.4).abs() < 1e-6,
                "level {}: {}",
                line.level,
                east.x
            );
            assert!(west.x.abs() < 1e-9, "level {}: {}", line.level, west.x);
            // The line is across the ramp where the samples are; the last
            // stretch, in the extension, is the mean of what is beside it.
            for point in &line.points {
                let tolerance = if point.x <= 6.0 { 1e-9 } else { 0.2 };
                assert!(
                    (point.y - across).abs() < tolerance,
                    "level {}: {point:?}",
                    line.level
                );
            }
        }
        assert!(checked >= 4, "only {checked} lines checked");
    }

    #[test]
    fn a_hill_cut_by_the_rim_is_an_open_line_between_two_points_on_it() {
        // The same cone, with the map ending at x = 14.5 through its middle.
        let contours = trace_inside(
            30,
            30,
            |x, y| {
                let radius = ((x - 14.5).powi(2) + (y - 14.5).powi(2)).sqrt();
                (3.2 - 0.4 * radius).max(0.0)
            },
            |x, _| x <= 14.5,
        );
        assert_eq!(contours.len(), 6);
        for line in &contours {
            assert!(!line.closed, "level {}", line.level);
            for end in [line.points[0], line.points[line.points.len() - 1]] {
                assert!((end.x - 14.5).abs() < 1e-6, "level {}: {end:?}", line.level);
            }
            assert!(line.points.iter().all(|point| point.x <= 14.5 + 1e-9));
        }
    }

    #[test]
    fn no_point_of_any_line_is_outside_the_map_and_no_height_is_read_there() {
        // A map with a notch cut out of its corner: the height outside is NaN,
        // so reading it would show.
        let inside = |x: f64, y: f64| !(x > 10.5 && y > 10.5);
        let contours = trace_inside(16, 16, |x, y| 0.2 * x + 0.1 * y, inside);
        assert!(contours.len() >= 5);
        for line in &contours {
            for point in &line.points {
                assert!(point.x.is_finite() && point.y.is_finite());
                assert!(inside(point.x, point.y), "level {}: {point:?}", line.level);
            }
        }
    }
}
