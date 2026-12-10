//! The coarse grid the water of a lake is solved on, fixed to the world.
//!
//! Cells are `SIDE` metres square, the cell at (`column`, `row`) lying from
//! `column * SIDE` east and `row * SIDE` north. The grid is the world's and not
//! the map's, so a cell is the same cell whatever the map around it, and the
//! field does not shift when a tile is placed elsewhere.

use crate::point::Point;

/// The side of a cell, in metres. 4 m puts seven cells across the narrowest river of
/// tiles (a tile is 26 m across) and keeps the solve a few thousand cells on the
/// largest lakes; the 1 m samples of a piece are interpolated between them
/// (`field`), so the size is not seen.
pub(super) const SIDE: f64 = 4.0;

/// A cell of the grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Cell {
    pub(crate) column: i32,
    pub(crate) row: i32,
}

/// The middle of `cell`.
pub(super) fn centre_of(cell: Cell) -> Point {
    Point::new(
        (f64::from(cell.column) + 0.5) * SIDE,
        (f64::from(cell.row) + 0.5) * SIDE,
    )
}

/// The cell that holds `point`.
pub(super) fn cell_of(point: Point) -> Cell {
    Cell {
        column: (point.x / SIDE).floor() as i32,
        row: (point.y / SIDE).floor() as i32,
    }
}

impl Cell {
    /// The cell beside this one east, north, west and south, in that order.
    pub(super) fn beside(self) -> [Cell; 4] {
        [
            Cell {
                column: self.column + 1,
                ..self
            },
            Cell {
                row: self.row + 1,
                ..self
            },
            Cell {
                column: self.column - 1,
                ..self
            },
            Cell {
                row: self.row - 1,
                ..self
            },
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_is_in_the_cell_whose_middle_is_nearest_and_the_grid_is_the_worlds() {
        assert_eq!(cell_of(Point::new(0.0, 0.0)), Cell { column: 0, row: 0 });
        assert_eq!(
            cell_of(Point::new(3.99, -0.01)),
            Cell { column: 0, row: -1 }
        );
        assert_eq!(cell_of(Point::new(-4.0, 4.0)), Cell { column: -1, row: 1 });
        let middle = centre_of(Cell { column: -3, row: 2 });
        assert_eq!(middle, Point::new(-10.0, 10.0));
        assert_eq!(cell_of(middle), Cell { column: -3, row: 2 });
        assert_eq!(
            Cell { column: 0, row: 0 }.beside(),
            [
                Cell { column: 1, row: 0 },
                Cell { column: 0, row: 1 },
                Cell { column: -1, row: 0 },
                Cell { column: 0, row: -1 }
            ]
        );
    }
}
