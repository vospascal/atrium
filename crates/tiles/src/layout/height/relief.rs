//! What the height shows when it is sampled on a 1 m grid fixed to the world:
//! its lines of equal height, its lowest and highest point, and how deep into
//! its patch each ground goes. One pass over the grid makes all of it, so the
//! drawing and the summary read the same samples, and the drawing shades its
//! slopes and tints its water from the same grid the contours are traced on.

use std::collections::BTreeMap;
use std::ops::Range;

use crate::kinds::TileKind;
use crate::parallel::in_parallel;
use crate::point::Point;

use super::contours::{self, extended, Contour, Grid, Inside};
use super::prints::{Prints, CELL};
use super::{Surface, DEPTH_CAP};

/// A ground is worth saying the depth of when it goes this deep, in metres.
pub(crate) const DEEP: f64 = 10.0;

/// What the samples of one cell of the grid say besides their heights: the lowest and the
/// highest of them, and how deep into its patch each ground goes among them. Kept for each cell,
/// so that what a whole relief says can be put together from cells sampled at different times.
#[derive(Debug, Clone)]
struct Summary {
    lowest: f64,
    highest: f64,
    deepest: Vec<(TileKind, f64)>,
}

impl Summary {
    /// The summary of no sample at all.
    fn of_nothing() -> Summary {
        Summary {
            lowest: f64::INFINITY,
            highest: f64::NEG_INFINITY,
            deepest: Vec::new(),
        }
    }
}

/// The samples of a relief, kept for the relief of a later layout of nearly the same map: where
/// that layout's surface is the same as this one's was, they are its samples too.
#[derive(Debug)]
pub(crate) struct Earlier {
    /// The number of the ground of the layout they were taken of (`Layout::ground_id`).
    ground: u64,
    /// What the surface the samples were taken of was, cell by cell.
    prints: Prints,
    columns: usize,
    rows: usize,
    heights: Vec<f64>,
    summaries: Vec<Summary>,
}

impl Earlier {
    /// How many bytes the samples and what is said of each cell hold.
    pub(crate) fn held_bytes(&self) -> usize {
        std::mem::size_of_val(self.heights.as_slice())
            + self.prints.held_bytes()
            + self
                .summaries
                .iter()
                .map(|summary| {
                    std::mem::size_of::<Summary>()
                        + std::mem::size_of_val(summary.deepest.as_slice())
                })
                .sum::<usize>()
    }
}

/// The height at the points of the grid: whole metres of the world.
#[derive(Debug)]
pub(crate) struct Samples {
    grid: Grid,
    /// The height at each point inside the map; a point just outside it that touches one
    /// inside has the mean of those (see `contours`), so that a cell with one corner inside
    /// has all four, and any other point outside is NaN.
    grown: Vec<f64>,
    /// Which points are inside the map.
    inside: Inside,
}

impl Samples {
    /// How many points there are across and up the grid.
    pub(crate) fn columns(&self) -> usize {
        self.grid.columns
    }

    pub(crate) fn rows(&self) -> usize {
        self.grid.rows
    }

    pub(crate) fn point(&self, column: usize, row: usize) -> Point {
        self.grid.point(column, row)
    }

    /// The height at a grid point, or NaN when it is more than a step outside the map.
    pub(crate) fn grown(&self, column: usize, row: usize) -> f64 {
        self.grown[row * self.grid.columns + column]
    }

    /// How steep the ground is at `point`, in metres up per metre along, read
    /// from the grid: the slope of the surface that is bilinear between the four
    /// grid points of the cell the point is in. `None` outside the grid or
    /// where a corner of the cell is more than a step outside the map.
    pub(crate) fn slope_at(&self, point: Point) -> Option<f64> {
        let (column, row, across, up) = self.grid.cell_of(point)?;
        let corner = |along: usize, over: usize| self.grown(column + along, row + over);
        let (low_left, low_right) = (corner(0, 0), corner(1, 0));
        let (high_left, high_right) = (corner(0, 1), corner(1, 1));
        let east = (low_right - low_left) * (1.0 - up) + (high_right - high_left) * up;
        let north = (high_left - low_left) * (1.0 - across) + (high_right - low_right) * across;
        let slope = east.hypot(north);
        slope.is_finite().then_some(slope)
    }

    /// The height at `point`, bilinear between the four grid points round it. `None` outside the grid
    /// or where a corner is more than a step outside the map.
    pub(crate) fn height_at(&self, point: Point) -> Option<f64> {
        let (column, row, across, up) = self.grid.cell_of(point)?;
        let corner = |along: usize, over: usize| self.grown(column + along, row + over);
        let height = (corner(0, 0) * (1.0 - across) + corner(1, 0) * across) * (1.0 - up)
            + (corner(0, 1) * (1.0 - across) + corner(1, 1) * across) * up;
        height.is_finite().then_some(height)
    }

    /// The columns, and the rows, whose points lie in a box of the world.
    pub(crate) fn columns_within(&self, from: f64, to: f64) -> Range<usize> {
        self.grid.columns_within(from, to)
    }

    pub(crate) fn rows_within(&self, from: f64, to: f64) -> Range<usize> {
        self.grid.rows_within(from, to)
    }

    /// Whether the grid point is inside the map.
    pub(crate) fn is_inside(&self, column: usize, row: usize) -> bool {
        self.inside.holds(row * self.grid.columns + column)
    }
}

/// Where the surface a relief was taken of is what it was under an earlier layout, as far as a
/// height looks (`Prints::sampled_again`): there the height, the ground and the depth at every
/// point are what they were, so what is made of those alone can be taken from what was made then
/// (the shading's rows, `svg/shading.rs`).
#[derive(Debug, Clone)]
pub(crate) struct AsBefore {
    /// The number of the ground of that earlier layout (`Layout::ground_id`).
    ground: u64,
    /// For each cell of `prints::CELL` samples, row after row, whether a point in it may differ.
    again: Vec<bool>,
    /// How many cells a row has.
    across: usize,
}

impl AsBefore {
    /// Whether the surface at every point of the rows `rows` of the samples' grid, over the whole
    /// width of the map, is what it was on the ground numbered `ground`.
    pub(crate) fn rows_as_on(&self, ground: u64, rows: Range<usize>) -> bool {
        if self.ground != ground || self.across == 0 {
            return false;
        }
        let up = self.again.len() / self.across;
        let cells = rows.start / CELL..(rows.end.div_ceil(CELL)).min(up);
        !self.again[cells.start * self.across..cells.end * self.across]
            .iter()
            .any(|again| *again)
    }
}

#[derive(Debug)]
pub(crate) struct Relief {
    /// The height on the 1 m grid.
    pub(crate) samples: Samples,
    /// Lines of equal height, at the levels the contours are drawn at.
    pub(crate) contours: Vec<Contour>,
    /// How far apart the levels of the contours are, in metres: it follows the
    /// highest land (`contours::interval_for`).
    pub(crate) interval: f64,
    /// The lowest and the highest height sampled, in metres.
    pub(crate) lowest: f64,
    pub(crate) highest: f64,
    /// For each ground that has a point `DEEP` or more inside its patch, in the
    /// order of `TileKind::ALL`, its deepest sample, at most `DEPTH_CAP`.
    pub(crate) deepest: Vec<(TileKind, f64)>,
    /// What each cell of the grid says, row after row.
    summaries: Vec<Summary>,
    /// Where the surface is what it was for the earlier relief this one was taken with; `None`
    /// when it was taken with none, or with one of another grid.
    pub(crate) as_before: Option<AsBefore>,
    /// How many of those cells were sampled for this relief, and not taken from an earlier one,
    /// and how many there are: what the tests ask, to know that something was taken.
    #[cfg(test)]
    pub(crate) cells_sampled: (usize, usize),
}

impl Relief {
    /// How far apart the index lines are, in metres.
    pub(crate) fn index_spacing(&self) -> f64 {
        self.interval * contours::INDEX_EVERY as f64
    }

    /// Samples `surface` over the map inside `bounds`. A cell of the grid (`prints::CELL`) whose
    /// surface is what it was for `earlier`, as far as a height looks, is not sampled: its samples
    /// are taken from there. The relief is the same either way, to the bit.
    pub(crate) fn take(
        surface: &Surface,
        bounds: (Point, Point),
        earlier: Option<&Earlier>,
    ) -> Relief {
        let grid = Grid::new(bounds);
        let (across, up) = (grid.columns.div_ceil(CELL), grid.rows.div_ceil(CELL));
        debug_assert_eq!(surface.prints().across(), (across, up));
        let earlier =
            earlier.filter(|earlier| (earlier.columns, earlier.rows) == (grid.columns, grid.rows));
        let again = earlier.map_or_else(
            || vec![true; across * up],
            |earlier| surface.prints().sampled_again(&earlier.prints),
        );
        let cells: Vec<usize> = (0..across * up).filter(|cell| again[*cell]).collect();
        // The cells are sampled on every core and put in their places: a sample depends on its
        // point alone, and the lowest, the highest and the deepest are the same in any order, so
        // the relief is the same on any machine.
        let sampled = in_parallel(&cells, |cell| {
            let columns = (cell % across) * CELL..((cell % across + 1) * CELL).min(grid.columns);
            let rows = (cell / across) * CELL..((cell / across + 1) * CELL).min(grid.rows);
            let mut heights = vec![f64::NAN; columns.len() * rows.len()];
            let mut deepest: BTreeMap<TileKind, f64> = BTreeMap::new();
            let (mut lowest, mut highest) = (f64::INFINITY, f64::NEG_INFINITY);
            for (up, row) in rows.clone().enumerate() {
                for (along, column) in columns.clone().enumerate() {
                    let point = grid.point(column, row);
                    let (Some(ground), Some(height)) =
                        (surface.ground(point), surface.height(point))
                    else {
                        continue;
                    };
                    heights[up * columns.len() + along] = height;
                    lowest = lowest.min(height);
                    highest = highest.max(height);
                    let depth = surface.depth(point, ground);
                    let best = deepest.entry(ground).or_insert(0.0);
                    *best = best.max(depth);
                }
            }
            let summary = Summary {
                lowest,
                highest,
                deepest: deepest.into_iter().collect(),
            };
            (columns, rows, heights, summary)
        });
        let (mut heights, mut summaries) = match earlier {
            Some(earlier) if cells.len() < across * up => {
                (earlier.heights.clone(), earlier.summaries.clone())
            }
            _ => (
                vec![f64::NAN; grid.columns * grid.rows],
                vec![Summary::of_nothing(); across * up],
            ),
        };
        for (cell, (columns, rows, sampled, summary)) in cells.iter().zip(sampled) {
            for (up, row) in rows.enumerate() {
                let from = row * grid.columns + columns.start;
                heights[from..from + columns.len()]
                    .copy_from_slice(&sampled[up * columns.len()..(up + 1) * columns.len()]);
            }
            summaries[*cell] = summary;
        }
        let mut deepest: BTreeMap<TileKind, f64> = BTreeMap::new();
        let (mut lowest, mut highest) = (f64::INFINITY, f64::NEG_INFINITY);
        for summary in &summaries {
            lowest = lowest.min(summary.lowest);
            highest = highest.max(summary.highest);
            for (ground, depth) in &summary.deepest {
                let best = deepest.entry(*ground).or_insert(0.0);
                *best = best.max(*depth);
            }
        }
        let deepest = TileKind::ALL
            .into_iter()
            .filter_map(|kind| {
                deepest
                    .get(&kind)
                    .filter(|depth| **depth >= DEEP)
                    .map(|depth| (kind, depth.min(DEPTH_CAP)))
            })
            .collect();
        let interval = contours::interval_for(highest.max(0.0));
        let (grown, inside) = extended(&grid, heights);
        let contours = contours::trace(&grid, &grown, lowest, highest, interval, |point| {
            surface.ground(point).is_some()
        });
        Relief {
            samples: Samples {
                grid,
                grown,
                inside,
            },
            contours,
            interval,
            lowest,
            highest,
            deepest,
            summaries,
            as_before: earlier.map(|earlier| AsBefore {
                ground: earlier.ground,
                again,
                across,
            }),
            #[cfg(test)]
            cells_sampled: (cells.len(), across * up),
        }
    }

    /// This relief taken over whole by a later layout of the same ground, the one numbered
    /// `ground`: everywhere the surface is what it was, and nothing was sampled.
    pub(crate) fn taken_over(&mut self, ground: u64) {
        let (across, up) = (
            self.samples.grid.columns.div_ceil(CELL),
            self.samples.grid.rows.div_ceil(CELL),
        );
        self.as_before = Some(AsBefore {
            ground,
            again: vec![false; across * up],
            across,
        });
        #[cfg(test)]
        {
            self.cells_sampled.0 = 0;
        }
    }

    /// The samples, kept for the relief of a later layout, with the `prints` of the surface they
    /// were taken of and the number of its `ground`. The relief itself stays, for a later layout
    /// of the same ground.
    pub(crate) fn kept(&self, prints: Prints, ground: u64) -> Earlier {
        // The heights as they were sampled: nothing outside the map.
        let Samples {
            grid,
            grown: heights,
            inside,
        } = &self.samples;
        let heights = heights
            .iter()
            .enumerate()
            .map(|(place, height)| {
                if inside.holds(place) {
                    *height
                } else {
                    f64::NAN
                }
            })
            .collect();
        Earlier {
            ground,
            prints,
            columns: grid.columns,
            rows: grid.rows,
            heights,
            summaries: self.summaries.clone(),
        }
    }
}
