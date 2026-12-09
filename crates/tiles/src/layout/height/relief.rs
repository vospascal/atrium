//! What the height shows when it is sampled on a 1 m grid fixed to the world:
//! its lines of equal height, its lowest and highest point, and how deep into
//! its patch each ground goes. One pass over the grid makes all of it, so the
//! drawing and the summary read the same samples, and the drawing shades its
//! slopes and tints its water from the same grid the contours are traced on.

use std::collections::BTreeMap;
use std::ops::Range;

use crate::kinds::TileKind;
use crate::parallel::{in_parallel, runs};
use crate::point::Point;

use super::contours::{self, extended, Contour, Grid};
use super::{Surface, DEPTH_CAP};

/// A ground is worth saying the depth of when it goes this deep, in metres.
pub(crate) const DEEP: f64 = 10.0;

/// How many rows of the grid one job samples: enough that taking a job costs nothing beside doing
/// it, few enough that a small map still has a job for every core.
const ROWS_PER_JOB: usize = 8;

/// What one job sampled: the heights of its rows and what was lowest, highest and deepest in them.
struct Sampled {
    heights: Vec<f64>,
    deepest: BTreeMap<TileKind, f64>,
    lowest: f64,
    highest: f64,
}

/// The height at the points of the grid: whole metres of the world.
#[derive(Debug)]
pub(crate) struct Samples {
    grid: Grid,
    /// NaN where the point is outside the map.
    heights: Vec<f64>,
    /// The same, with each point just outside the map that touches one inside
    /// it given the mean of those (see `contours`), so that a cell with one
    /// corner inside has all four.
    grown: Vec<f64>,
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

    /// The columns, and the rows, whose points lie in a box of the world.
    pub(crate) fn columns_within(&self, from: f64, to: f64) -> Range<usize> {
        self.grid.columns_within(from, to)
    }

    pub(crate) fn rows_within(&self, from: f64, to: f64) -> Range<usize> {
        self.grid.rows_within(from, to)
    }

    /// Whether the grid point is inside the map.
    pub(crate) fn is_inside(&self, column: usize, row: usize) -> bool {
        !self.heights[row * self.grid.columns + column].is_nan()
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
}

impl Relief {
    /// How far apart the index lines are, in metres.
    pub(crate) fn index_spacing(&self) -> f64 {
        self.interval * contours::INDEX_EVERY as f64
    }

    /// Samples `surface` over the map inside `bounds`.
    pub(crate) fn take(surface: &Surface, bounds: (Point, Point)) -> Relief {
        let grid = Grid::new(bounds);
        // The rows are sampled on every core, a run of rows per job, and put together in the
        // order of the rows: a sample depends on its point alone, and the lowest, the highest and
        // the deepest are the same in any order, so the relief is the same on any machine.
        let sampled = in_parallel(&runs(grid.rows, ROWS_PER_JOB), |rows| {
            let mut part = Sampled {
                heights: vec![f64::NAN; grid.columns * rows.len()],
                deepest: BTreeMap::new(),
                lowest: f64::INFINITY,
                highest: f64::NEG_INFINITY,
            };
            for (index, row) in rows.clone().enumerate() {
                for column in 0..grid.columns {
                    let point = grid.point(column, row);
                    let (Some(ground), Some(height)) =
                        (surface.ground(point), surface.height(point))
                    else {
                        continue;
                    };
                    part.heights[index * grid.columns + column] = height;
                    part.lowest = part.lowest.min(height);
                    part.highest = part.highest.max(height);
                    let depth = surface.depth(point, ground);
                    let best = part.deepest.entry(ground).or_insert(0.0);
                    *best = best.max(depth);
                }
            }
            part
        });
        let mut heights = Vec::with_capacity(grid.columns * grid.rows);
        let mut deepest: BTreeMap<TileKind, f64> = BTreeMap::new();
        let (mut lowest, mut highest) = (f64::INFINITY, f64::NEG_INFINITY);
        for part in sampled {
            heights.extend(part.heights);
            lowest = lowest.min(part.lowest);
            highest = highest.max(part.highest);
            for (ground, depth) in part.deepest {
                let best = deepest.entry(ground).or_insert(0.0);
                *best = best.max(depth);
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
        let contours = contours::trace(&grid, &heights, lowest, highest, interval, |point| {
            surface.ground(point).is_some()
        });
        let grown = extended(&grid, &heights);
        Relief {
            samples: Samples {
                grid,
                heights,
                grown,
            },
            contours,
            interval,
            lowest,
            highest,
            deepest,
        }
    }
}
