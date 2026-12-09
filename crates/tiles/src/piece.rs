//! A square of ground of the top view, fixed to the world: the unit the drawing
//! is cut into, so that a change to one tile touches few of them.

/// A square of ground of the top view, 128 m on a side, fixed to the world: its
/// column is where it lies east and its row where it lies south, as `Place`
/// counts rows. Whole numbers; a piece may lie west or north of the origin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Piece {
    // The row first, so that pieces sort row by row, north to south, and west to east in a row.
    row: i32,
    column: i32,
}

impl Piece {
    /// How long a side of a piece is, in metres.
    pub const SIDE: f64 = 128.0;

    /// The piece at `column` and `row`.
    pub fn new(column: i32, row: i32) -> Piece {
        Piece { row, column }
    }

    /// The column: 0 is the one whose west side is at east 0, and columns run east.
    pub fn column(self) -> i32 {
        self.column
    }

    /// The row: 0 is the one whose north side is at north 0, and rows run south.
    pub fn row(self) -> i32 {
        self.row
    }

    /// The piece that holds the point `east`, `north`, in metres. A point on the
    /// side between two pieces is in the one to the east or the south.
    pub fn at(east: f64, north: f64) -> Piece {
        Piece {
            row: (-north / Piece::SIDE).floor() as i32,
            column: (east / Piece::SIDE).floor() as i32,
        }
    }

    /// The north-west corner: metres east, metres north.
    pub fn corner(self) -> (f64, f64) {
        (
            f64::from(self.column) * Piece::SIDE,
            -f64::from(self.row) * Piece::SIDE,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_piece_is_128_metres_east_and_south_from_the_origin_and_may_lie_west_and_north_of_it() {
        let piece = Piece::new(2, 3);
        assert_eq!((piece.column(), piece.row()), (2, 3));
        assert_eq!(piece.corner(), (256.0, -384.0));
        assert_eq!(Piece::new(-1, -1).corner(), (-128.0, 128.0));
        // Rows run south: a point 10 m north of the origin is in row -1.
        assert_eq!(Piece::at(10.0, 10.0), Piece::new(0, -1));
        assert_eq!(Piece::at(10.0, -10.0), Piece::new(0, 0));
        assert_eq!(Piece::at(-0.5, -0.5), Piece::new(-1, 0));
    }

    #[test]
    fn a_point_is_in_the_piece_whose_corner_is_to_its_north_west_and_the_sides_belong_east_and_south(
    ) {
        for column in -3..4 {
            for row in -3..4 {
                let piece = Piece::new(column, row);
                let (east, north) = piece.corner();
                assert_eq!(Piece::at(east, north), piece, "the corner");
                assert_eq!(
                    Piece::at(east + Piece::SIDE - 0.01, north - Piece::SIDE + 0.01),
                    piece,
                    "the far corner, just inside"
                );
                assert_eq!(
                    Piece::at(east + Piece::SIDE, north),
                    Piece::new(column + 1, row)
                );
                assert_eq!(
                    Piece::at(east, north - Piece::SIDE),
                    Piece::new(column, row + 1)
                );
            }
        }
    }

    #[test]
    fn pieces_sort_by_row_and_then_by_column() {
        let mut pieces = vec![
            Piece::new(1, 1),
            Piece::new(0, 2),
            Piece::new(-1, 1),
            Piece::new(5, 0),
        ];
        pieces.sort();
        assert_eq!(
            pieces,
            vec![
                Piece::new(5, 0),
                Piece::new(-1, 1),
                Piece::new(1, 1),
                Piece::new(0, 2)
            ]
        );
    }
}
