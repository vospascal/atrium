//! The velocity of a solved basin as a field over the world: what a point asks.
//!
//! The solver gives the speed at the four faces of every cell. Those are kept
//! where they are, on the faces: the speed along x on the faces that look east
//! and west, the speed along y on the faces that look north and south (a staggered
//! grid). A point's velocity is each component interpolated linearly between the
//! four faces of its kind that surround it, and along a wall the nearest row of faces
//! stands for the half cell beside it. So the field is continuous, a face that is a
//! bank holds exactly 0 and the speed across a bank of the grid is exactly 0 there, and a
//! 1 m sample shows no step at the edge of a cell of 4 m.

use crate::point::Point;

use super::grid::{centre_of, Cell as GridCell, SIDE};
use super::solve::{Solved, EAST, NORTH, SOUTH, WEST};

/// The velocity of the water of one basin: the faces of the box of cells it fills.
#[derive(Debug)]
pub(crate) struct Field {
    /// The column and the row of the lowest cell of the box.
    first_column: i32,
    first_row: i32,
    columns: usize,
    rows: usize,
    /// Speed along x at the faces that look east and west: `columns + 1` to a row, `rows` rows.
    along_x: Vec<f64>,
    /// Speed along y at the faces that look north and south: `columns` to a row, `rows + 1` rows.
    along_y: Vec<f64>,
}

impl Field {
    /// The field of the basin of `cells` (the cells of the grid, in the order of `solved`).
    pub(super) fn new(cells: &[GridCell], solved: &Solved) -> Field {
        let first_column = cells.iter().map(|cell| cell.column).min().unwrap_or(0);
        let first_row = cells.iter().map(|cell| cell.row).min().unwrap_or(0);
        let columns = cells
            .iter()
            .map(|cell| (cell.column - first_column) as usize + 1)
            .max()
            .unwrap_or(0);
        let rows = cells
            .iter()
            .map(|cell| (cell.row - first_row) as usize + 1)
            .max()
            .unwrap_or(0);
        let mut field = Field {
            first_column,
            first_row,
            columns,
            rows,
            along_x: vec![0.0; (columns + 1) * rows],
            along_y: vec![0.0; columns * (rows + 1)],
        };
        for (cell, faces) in cells.iter().zip(&solved.faces) {
            let (column, row) = (
                (cell.column - first_column) as usize,
                (cell.row - first_row) as usize,
            );
            // Two cells that share a face agree on it, so either may write it.
            field.along_x[row * (columns + 1) + column] = faces[WEST];
            field.along_x[row * (columns + 1) + column + 1] = faces[EAST];
            field.along_y[row * columns + column] = faces[SOUTH];
            field.along_y[(row + 1) * columns + column] = faces[NORTH];
        }
        field
    }

    /// The box the field fills, low and high corner, in metres.
    fn corners(&self) -> (Point, Point) {
        let low = centre_of(GridCell {
            column: self.first_column,
            row: self.first_row,
        }) - Point::new(SIDE / 2.0, SIDE / 2.0);
        (
            low,
            low + Point::new(self.columns as f64 * SIDE, self.rows as f64 * SIDE),
        )
    }

    /// Whether the box of the field shares any ground with the box from `low` to `high`: outside its
    /// own box a field gives no velocity.
    pub(crate) fn reaches(&self, low: Point, high: Point) -> bool {
        let (mine_low, mine_high) = self.corners();
        mine_low.x <= high.x && mine_high.x >= low.x && mine_low.y <= high.y && mine_high.y >= low.y
    }

    /// The velocity at `point`, `(east, north)` in metres per second; 0 beyond the box.
    pub(crate) fn velocity(&self, point: Point) -> [f64; 2] {
        let (low, high) = self.corners();
        if point.x < low.x || point.x > high.x || point.y < low.y || point.y > high.y {
            return [0.0, 0.0];
        }
        // In cells from the corner of the box; the x faces are on whole columns and the middle
        // of the rows, the y faces on the middle of the columns and whole rows.
        let (across, up) = ((point.x - low.x) / SIDE, (point.y - low.y) / SIDE);
        let east = interpolate(&self.along_x, self.columns + 1, self.rows, across, up - 0.5);
        let north = interpolate(&self.along_y, self.columns, self.rows + 1, across - 0.5, up);
        [east, north]
    }
}

/// `values` laid on a grid of `columns` by `rows`, read at the fractional place `(across, up)`. A
/// place beyond the grid takes the nearest edge of it: along a wall the water slides, it does
/// not stick, which is what ideal flow does.
fn interpolate(values: &[f64], columns: usize, rows: usize, across: f64, up: f64) -> f64 {
    let across = across.clamp(0.0, (columns - 1) as f64);
    let up = up.clamp(0.0, (rows - 1) as f64);
    let (column, row) = (across.floor() as usize, up.floor() as usize);
    let (along, over) = (across - column as f64, up - row as f64);
    // The next one, which is the same one at the far edge, where the weight on it is 0.
    let (next_column, next_row) = ((column + 1).min(columns - 1), (row + 1).min(rows - 1));
    let at = |column: usize, row: usize| values[row * columns + column];
    let below = at(column, row) * (1.0 - along) + at(next_column, row) * along;
    let above = at(column, next_row) * (1.0 - along) + at(next_column, next_row) * along;
    below * (1.0 - over) + above * over
}

#[cfg(test)]
mod tests {
    use super::super::solve::{solve, Beyond, Cell};
    use super::*;

    /// A basin of 3 by 3 cells, 2 m deep, closed on every side but the middle of the west side,
    /// where a river comes in at 0.5 m/s, and the middle of the east side, which is the outlet.
    fn basin() -> (Vec<GridCell>, Field) {
        let grid: Vec<GridCell> = (0..3)
            .flat_map(|row| (0..3).map(move |column| GridCell { column, row }))
            .collect();
        let cells: Vec<Cell> = grid
            .iter()
            .map(|here| {
                let beside = |column: i32, row: i32, inside: Beyond| -> Beyond {
                    if (0..3).contains(&column) && (0..3).contains(&row) {
                        Beyond::Cell((row * 3 + column) as usize)
                    } else {
                        inside
                    }
                };
                let (column, row) = (here.column, here.row);
                let west = if row == 1 {
                    Beyond::Inflow(0.5)
                } else {
                    Beyond::Bank
                };
                let east = if row == 1 {
                    Beyond::Outlet
                } else {
                    Beyond::Bank
                };
                Cell {
                    depth: 2.0,
                    beyond: [
                        beside(column + 1, row, east),
                        beside(column, row + 1, Beyond::Bank),
                        beside(column - 1, row, west),
                        beside(column, row - 1, Beyond::Bank),
                    ],
                    source: 0.0,
                    held: false,
                }
            })
            .collect();
        let solved = solve(&cells, SIDE, false).expect("a river with an outlet");
        let field = Field::new(&grid, &solved);
        (grid, field)
    }

    #[test]
    fn the_water_does_not_cross_a_bank_of_the_grid_at_all() {
        let (_, field) = basin();
        let (low, high) = field.corners();
        let mut along = low.x;
        while along <= high.x {
            // On the north and south walls the speed north is exactly nothing.
            assert_eq!(field.velocity(Point::new(along, high.y))[1], 0.0, "{along}");
            assert_eq!(field.velocity(Point::new(along, low.y))[1], 0.0, "{along}");
            along += 0.25;
        }
        // On the west wall the water comes in only where the river does: at the middle of its cell the
        // speed is the river's, 0.5 m/s, and at the middle of the cells beside it nothing comes in.
        let east = |up: f64| field.velocity(Point::new(low.x, low.y + up))[0];
        assert!(
            (east(1.5 * SIDE) - 0.5).abs() < 1e-9,
            "{}",
            east(1.5 * SIDE)
        );
        assert_eq!(east(0.5 * SIDE), 0.0);
        assert_eq!(east(2.5 * SIDE), 0.0);
    }

    #[test]
    fn what_comes_in_goes_through_every_section_and_the_field_is_continuous() {
        let (_, field) = basin();
        let (low, high) = field.corners();
        // The river brings 0.5 m/s * 2 m * 4 m = 4 m3/s in, and it goes through a section of the
        // basin, a line across the middle of it, whatever else the water does.
        let mut through = 0.0;
        let mut up = low.y;
        while up < high.y {
            through +=
                field.velocity(Point::new((low.x + high.x) / 2.0, up + 0.005))[0] * 2.0 * 0.01;
            up += 0.01;
        }
        assert!((through - 4.0).abs() < 0.05, "{through}");
        // A millimetre apart the velocity is a millimetre's worth apart, whatever is crossed:
        // the middle of a cell, the edge of a cell, a wall.
        let mut point = Point::new(low.x - 1.0, low.y - 1.0);
        let mut last = field.velocity(point);
        let mut worst: f64 = 0.0;
        while point.x < high.x + 1.0 {
            point = Point::new(
                point.x + 0.001,
                low.y + (point.x - low.x).rem_euclid(SIDE * 3.0),
            );
            let now = field.velocity(point);
            worst = worst.max((now[0] - last[0]).abs().max((now[1] - last[1]).abs()));
            last = now;
        }
        assert!(
            worst < 0.02,
            "the velocity jumps by {worst} in a step of a millimetre"
        );
    }
}
