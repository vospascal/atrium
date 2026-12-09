//! A place on a map's grid, as the text form counts it, and where it lies in
//! metres. This is what a consumer that points at a map speaks in: it never
//! sees the axial coordinates the layout works in.

use crate::api::{column_of, hex_at};
use crate::hex::Hex;
use crate::point::Point;

/// A place on the grid of a map: its row (row 0 is the north row, rows run
/// south) and its column (odd rows sit half a hex to the east), exactly as the
/// text form of a map counts them. A place need not hold a tile, and it may lie
/// off the map, north of row 0 or west of column 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Place {
    row: i32,
    column: i32,
}

impl Place {
    /// The place at `row` and `column` of the text form.
    pub fn new(row: i32, column: i32) -> Place {
        Place { row, column }
    }

    /// The row; 0 is the north row.
    pub fn row(self) -> i32 {
        self.row
    }

    /// The column; 0 is the west column.
    pub fn column(self) -> i32 {
        self.column
    }

    /// The place whose hex holds the point `east`, `north`, in metres. This is
    /// the frame of the drawing: in the top view that point is at `(east,
    /// -north)` in the SVG's user units.
    pub fn at(east: f64, north: f64) -> Place {
        Place::of(Hex::containing(Point::new(east, north)))
    }

    /// The centre of the place's hex, east and north in metres.
    pub fn centre(self) -> (f64, f64) {
        let centre = self.hex().centre();
        (centre.x, centre.y)
    }

    /// The six corners of the place's hex, east and north in metres, counter-clockwise.
    pub fn corners(self) -> [(f64, f64); 6] {
        self.hex()
            .corner_points()
            .map(|corner| (corner.x, corner.y))
    }

    pub(crate) fn hex(self) -> Hex {
        hex_at(self.row, self.column)
    }

    pub(crate) fn of(hex: Hex) -> Place {
        Place {
            row: hex.r,
            column: column_of(hex),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hex::{RADIUS, SPACING};
    use crate::{Layout, TileMap, View};

    #[test]
    fn a_place_is_the_row_and_column_of_the_text_form_and_goes_to_its_hex_and_back() {
        for row in -3..6 {
            for column in -3..6 {
                let place = Place::new(row, column);
                assert_eq!((place.row(), place.column()), (row, column));
                assert_eq!(Place::of(place.hex()), place);
            }
        }
    }

    #[test]
    fn rows_run_south_columns_east_and_an_odd_row_sits_half_a_hex_east() {
        let (east, north) = Place::new(0, 0).centre();
        let (next_east, next_north) = Place::new(0, 1).centre();
        assert!((next_east - east - SPACING).abs() < 1e-9);
        assert!((next_north - north).abs() < 1e-9);
        let (odd_east, odd_north) = Place::new(1, 0).centre();
        assert!((odd_east - east - SPACING / 2.0).abs() < 1e-9);
        assert!((north - odd_north - 1.5 * RADIUS).abs() < 1e-9);
        let (even_east, _) = Place::new(2, 0).centre();
        assert!((even_east - east).abs() < 1e-9);
    }

    /// What a consumer that shows the drawing and points at it relies on.
    #[test]
    fn in_the_top_view_a_point_east_and_north_is_at_east_and_minus_north_in_the_svg() {
        let map = TileMap::parse("pa pa wo\n pa la pa\nhe pa pa\n").expect("a map that reads");
        let layout = Layout::new(&map, 1);
        // The map alone has that margin on all four sides; the drawing with a legend has the
        // legend's column west of it and the same frame.
        let alone = layout.map_svg(View::Top);
        let with_legend = layout.svg(View::Top);
        assert!(with_legend.contains("pasture") && !alone.contains("pasture"));
        let svg = alone;
        let view_box = svg
            .split("viewBox=\"")
            .nth(1)
            .and_then(|rest| rest.split('"').next())
            .expect("the drawing has a view box");
        let numbers: Vec<f64> = view_box
            .split(' ')
            .map(|number| number.parse().expect("a number"))
            .collect();
        let (left, top, width, height) = (numbers[0], numbers[1], numbers[2], numbers[3]);
        let corners: Vec<(f64, f64)> = (0..3)
            .flat_map(|row| (0..3).map(move |column| Place::new(row, column)))
            .flat_map(|place| place.corners())
            .collect();
        let east = |pick: fn(f64, f64) -> f64, start: f64| {
            corners
                .iter()
                .fold(start, |found, corner| pick(found, corner.0))
        };
        let north = |pick: fn(f64, f64) -> f64, start: f64| {
            corners
                .iter()
                .fold(start, |found, corner| pick(found, corner.1))
        };
        let (most_east, most_north) = (east(f64::max, f64::MIN), north(f64::max, f64::MIN));
        let least_north = north(f64::min, f64::MAX);
        // The same margin lies east of the easternmost corner and north of the
        // northernmost one, which holds only if x is east and y is minus north.
        let margin_east = left + width - most_east;
        let margin_north = -top - most_north;
        assert!(margin_east > 0.0, "{margin_east}");
        assert!(
            (margin_east - margin_north).abs() < 0.01,
            "{margin_east} {margin_north}"
        );
        assert!((-(top + height) - (least_north - margin_north)).abs() < 0.01);
        let least_east = east(f64::min, f64::MAX);
        assert!((least_east - left - margin_east).abs() < 0.01);
    }

    #[test]
    fn a_point_is_in_the_place_whose_centre_is_nearest() {
        for row in -2..5 {
            for column in -2..5 {
                let place = Place::new(row, column);
                let (east, north) = place.centre();
                assert_eq!(Place::at(east, north), place);
                // Most of the way to each corner is still this hex.
                for (corner_east, corner_north) in place.corners() {
                    let inside = (
                        east + (corner_east - east) * 0.9,
                        north + (corner_north - north) * 0.9,
                    );
                    assert_eq!(Place::at(inside.0, inside.1), place);
                    let distance = (corner_east - east).hypot(corner_north - north);
                    assert!((distance - RADIUS).abs() < 1e-9);
                }
            }
        }
    }
}
