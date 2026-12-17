//! The water of one lake as cells of the grid: which cells it fills, how deep each
//! is, and what lies past each of their faces. Geometry in, a plain list out; the
//! solver (`solve`) never sees a map.
//!
//! The cells of a lake are those whose middle is inside its rings (found one row of
//! cells at a time, from where the rings cross the row) and whose bed is under the
//! water. What lies past a face with no cell of the lake behind it is read from the
//! ground at the middle of the cell behind: the sea is a mouth, no map at all is the
//! rim of the map, anything else is a bank.

use std::collections::HashMap;

use crate::kinds::{rules, Role};
use crate::layout::height::Surface;
use crate::layout::regions::Region;
use crate::point::Point;

use super::grid::{cell_of, centre_of, Cell, SIDE};
use super::rim::Rim;

/// A bed this close to the surface or higher is not water: a cell with less is left dry,
/// so the shallowest water, which carries almost nothing, does not choke the solve.
const LEAST_DEPTH: f64 = 0.05;

/// How thin the water over a bed above the water's surface is taken to be, in metres: the scale of
/// `film`. By eye: a bed 0.3 m above it carries a film of 5 mm.
const FILM: f64 = 0.1;

/// How deep the water is over a bed `depth` metres below its surface, negative for a bed above it:
/// the depth where the bed is well under, and where it is not a film that thins the higher the bed
/// (a softplus of scale `FILM`). The water at low tide crosses a bed that is dry by the films, so its
/// flow keeps to the lowest of it, where its channel will be, and not to every cell alike.
pub(crate) fn film(depth: f64) -> f64 {
    FILM * (depth / FILM).exp().ln_1p()
}

/// What lies past a face of a cell of a basin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Edge {
    /// Another cell of the basin, by its index.
    Cell(usize),
    /// A bank: land, or the water of another lake.
    Bank,
    /// The sea: a mouth.
    Sea,
    /// The rim of the map, in stretch `n` of the rim the lake reaches.
    Rim(usize),
}

/// The cells of one lake.
pub(super) struct Basin {
    pub(super) cells: Vec<Cell>,
    /// How deep each cell is, in metres.
    pub(super) depths: Vec<f64>,
    /// What lies past each cell's east, north, west and south face.
    pub(super) edges: Vec<[Edge; 4]>,
    /// The middle of each stretch of the rim the lake reaches.
    pub(super) stretch_middles: Vec<Point>,
    /// The way each stretch faces, out of the map: the mean of the edges it is made of, a unit
    /// vector. A river crosses a stretch along it.
    pub(super) stretch_normals: Vec<Point>,
}

impl Basin {
    /// The basin of `region`, which is a lake, with its water `level` metres below high water at a
    /// point: the cells of its water at high water, each as deep as the water is at that level, a
    /// cell whose level is lower by its `film`.
    pub(super) fn new(
        region: &Region,
        surface: &Surface,
        rim: &Rim,
        level: &(dyn Fn(Point) -> f64 + Sync),
    ) -> Basin {
        // the height under every cell is most of a basin's time (a river's lake has thousands of cells, and
        // it is read seven times a layout, `height/scour.rs`): read on every core, in runs, kept in order
        let inside = cells_inside(&region.rings);
        let read = crate::parallel::in_parallel(&crate::parallel::runs(inside.len(), 64), |run| {
            inside[run.clone()]
                .iter()
                .filter_map(|cell| {
                    let centre = centre_of(*cell);
                    let height = surface.height(centre)?;
                    (height < -LEAST_DEPTH).then(|| {
                        let level = level(centre);
                        let depth = if level > 0.0 {
                            film(-height - level)
                        } else {
                            -height
                        };
                        (*cell, depth)
                    })
                })
                .collect::<Vec<_>>()
        });
        let (cells, depths): (Vec<Cell>, Vec<f64>) = read.into_iter().flatten().unzip();
        let index: HashMap<Cell, usize> = cells
            .iter()
            .enumerate()
            .map(|(position, cell)| (*cell, position))
            .collect();

        let mut edges = Vec::with_capacity(cells.len());
        let mut rim_cells: Vec<usize> = Vec::new();
        let mut face_normals: Vec<(usize, Point)> = Vec::new();
        for (position, cell) in cells.iter().enumerate() {
            let mut here = [Edge::Bank; 4];
            for (face, beside) in cell.beside().into_iter().enumerate() {
                here[face] = match index.get(&beside) {
                    Some(other) => Edge::Cell(*other),
                    None => match surface.ground(centre_of(beside)) {
                        None => {
                            rim_cells.push(position);
                            // The way the rim faces here, kept for the stretch's mean below.
                            let looks = Point::new(
                                f64::from(beside.column - cell.column),
                                f64::from(beside.row - cell.row),
                            );
                            face_normals.push((
                                position,
                                rim.outward(centre_of(*cell) + looks * (SIDE / 2.0)),
                            ));
                            // The stretch is told below, once the cells of a stretch are known.
                            Edge::Rim(usize::MAX)
                        }
                        Some(ground) => match rules(ground).role {
                            Role::OpenWater(bed) if bed.sea => Edge::Sea,
                            _ => Edge::Bank,
                        },
                    },
                };
            }
            edges.push(here);
        }

        // A stretch of the rim is a run of cells along it: cells that touch it and are
        // within a cell of each other, as far as one reaches round a corner.
        rim_cells.sort_unstable();
        rim_cells.dedup();
        let mut stretch_of: HashMap<usize, usize> = HashMap::new();
        let mut stretch_middles: Vec<Point> = Vec::new();
        let mut members: Vec<Vec<usize>> = Vec::new();
        for start in &rim_cells {
            if stretch_of.contains_key(start) {
                continue;
            }
            let id = members.len();
            let mut run = vec![*start];
            stretch_of.insert(*start, id);
            let mut next = 0;
            while next < run.len() {
                let here = cells[run[next]];
                next += 1;
                for other in &rim_cells {
                    let there = cells[*other];
                    if !stretch_of.contains_key(other)
                        && (here.column - there.column).abs() <= 1
                        && (here.row - there.row).abs() <= 1
                    {
                        stretch_of.insert(*other, id);
                        run.push(*other);
                    }
                }
            }
            members.push(run);
        }
        for run in &members {
            let sum = run
                .iter()
                .map(|position| centre_of(cells[*position]))
                .fold(Point::new(0.0, 0.0), |sum, point| sum + point);
            stretch_middles.push(sum * (1.0 / run.len() as f64));
        }
        for (position, here) in edges.iter_mut().enumerate() {
            for edge in here.iter_mut() {
                if *edge == Edge::Rim(usize::MAX) {
                    *edge = Edge::Rim(stretch_of[&position]);
                }
            }
        }
        // The mean of the faces' edges' normals, a face for a face, so that a long edge counts for
        // what it covers.
        let mut stretch_normals = vec![Point::new(0.0, 0.0); members.len()];
        for (position, normal) in face_normals {
            let stretch = stretch_of[&position];
            stretch_normals[stretch] = stretch_normals[stretch] + normal;
        }
        for normal in &mut stretch_normals {
            let length = normal.length();
            if length > 1e-9 {
                *normal = *normal * (1.0 / length);
            }
        }
        Basin {
            cells,
            depths,
            edges,
            stretch_middles,
            stretch_normals,
        }
    }
}

/// The cells whose middle is inside `rings` (even-odd, so a clockwise ring is a hole),
/// by row, a row from west to east.
fn cells_inside(rings: &[Vec<Point>]) -> Vec<Cell> {
    let points = || rings.iter().flatten();
    let (low, high) = (
        points().map(|point| point.y).fold(f64::INFINITY, f64::min),
        points()
            .map(|point| point.y)
            .fold(f64::NEG_INFINITY, f64::max),
    );
    if !low.is_finite() {
        return Vec::new();
    }
    let first_row = cell_of(Point::new(0.0, low)).row;
    let last_row = cell_of(Point::new(0.0, high)).row;
    let mut found = Vec::new();
    let mut crossings: Vec<f64> = Vec::new();
    for row in first_row..=last_row {
        let y = centre_of(Cell { column: 0, row }).y;
        crossings.clear();
        for ring in rings {
            for (index, from) in ring.iter().enumerate() {
                let to = ring[(index + 1) % ring.len()];
                // Half open, so a corner exactly at `y` is crossed once, not twice or never.
                if (from.y <= y) != (to.y <= y) {
                    crossings.push(from.x + (y - from.y) * (to.x - from.x) / (to.y - from.y));
                }
            }
        }
        crossings.sort_by(f64::total_cmp);
        for pair in crossings.chunks_exact(2) {
            // The columns whose middle, (column + 1/2) * SIDE, is between the two.
            let first = (pair[0] / SIDE - 0.5).ceil() as i32;
            let last = (pair[1] / SIDE - 0.5).floor() as i32;
            found.extend((first..=last).map(|column| Cell { column, row }));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(low: f64, high: f64) -> Vec<Point> {
        vec![
            Point::new(low, low),
            Point::new(high, low),
            Point::new(high, high),
            Point::new(low, high),
        ]
    }

    #[test]
    fn the_cells_inside_a_square_are_those_whose_middle_is_in_it() {
        // From 0 to 16 m: four columns of cells of 4 m and four rows.
        let found = cells_inside(&[square(0.0, 16.0)]);
        assert_eq!(found.len(), 16);
        assert!(found
            .iter()
            .all(|cell| (0..4).contains(&cell.column) && (0..4).contains(&cell.row)));
        // A square from 1 to 15 m holds the middles at 2, 6, 10 and 14 and so the same cells.
        assert_eq!(cells_inside(&[square(1.0, 15.0)]).len(), 16);
        // From 3 to 13 m only the middles at 6 and 10.
        assert_eq!(cells_inside(&[square(3.0, 13.0)]).len(), 4);
    }

    #[test]
    fn a_ring_inside_another_is_a_hole() {
        let mut hole = square(8.0, 24.0);
        hole.reverse();
        let found = cells_inside(&[square(0.0, 32.0), hole]);
        assert_eq!(found.len(), 64 - 16);
        assert!(!found.contains(&Cell { column: 3, row: 3 }));
        assert!(found.contains(&Cell { column: 1, row: 1 }));
    }

    #[test]
    fn nothing_is_inside_no_rings() {
        assert!(cells_inside(&[]).is_empty());
    }
}
