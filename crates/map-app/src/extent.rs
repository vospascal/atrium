//! How much ground the page covers, worked out from the map's own tiles. The
//! generator's pieces are squares of ground that say nothing of the map they
//! came from, and the union of them is up to a piece too big on every side, so
//! the window cannot fit the view to them. The tiles' corners and the margin
//! the generator draws round them are what it fits to.
//!
//! The map is read in its text form, the one stable way out of `TileMap` that
//! says where every tile is: `at <row> <column>` if the first row is not row 0,
//! then a line per row of tokens, `..` for no hex.

use atrium_tiles::{Place, TileMap};

use crate::geometry::MetreRect;

/// The ground the generator draws round the tiles of the map, in metres.
const MARGIN: f64 = 6.0;

/// Every place of the map that has a tile.
pub fn tiles(map: &TileMap) -> Vec<Place> {
    let text = map.to_string();
    let mut lines = text.lines().peekable();
    let (mut first_row, mut first_column) = (0, 0);
    if let Some(origin) = lines.peek().and_then(|line| line.strip_prefix("at ")) {
        let numbers: Vec<i32> = origin
            .split_whitespace()
            .filter_map(|number| number.parse().ok())
            .collect();
        if let [row, column] = numbers[..] {
            (first_row, first_column) = (row, column);
            lines.next();
        }
    }
    let mut places = Vec::new();
    for (row, line) in lines.enumerate() {
        for (column, token) in line.split_whitespace().enumerate() {
            if token != ".." {
                places.push(Place::new(
                    first_row + row as i32,
                    first_column + column as i32,
                ));
            }
        }
    }
    places
}

/// The ground the page of `map` covers: its tiles and the margin round them.
pub fn page_of(map: &TileMap) -> MetreRect {
    let mut page = MetreRect {
        west: f64::INFINITY,
        south: f64::INFINITY,
        east: f64::NEG_INFINITY,
        north: f64::NEG_INFINITY,
    };
    for place in tiles(map) {
        for (east, north) in place.corners() {
            page.west = page.west.min(east);
            page.east = page.east.max(east);
            page.south = page.south.min(north);
            page.north = page.north.max(north);
        }
    }
    if page.west > page.east {
        // a map with no tile has no page: one square of ground at the origin keeps the view well defined
        return MetreRect {
            west: -MARGIN,
            south: -MARGIN,
            east: MARGIN,
            north: MARGIN,
        };
    }
    MetreRect {
        west: page.west - MARGIN,
        south: page.south - MARGIN,
        east: page.east + MARGIN,
        north: page.north + MARGIN,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::page_frame::PageFrame;
    use atrium_tiles::{Layout, Start, TileKind, View};

    fn started() -> TileMap {
        TileMap::started(&Start::new(20, 16).unwrap(), 3)
    }

    /// The generator draws the page as the tiles and a margin; this is that, to the centimetre.
    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn the_page_is_the_generators_own_frame() {
        let map = started();
        let drawn = PageFrame::from_svg(&Layout::new(&map, 3).map_svg(View::Top))
            .unwrap()
            .metres();
        let page = page_of(&map);
        for (ours, theirs) in [
            (page.west, drawn.west),
            (page.south, drawn.south),
            (page.east, drawn.east),
            (page.north, drawn.north),
        ] {
            assert!((ours - theirs).abs() < 0.01, "{page:?} against {drawn:?}");
        }
    }

    #[test]
    fn a_tile_added_north_and_west_of_the_corner_grows_the_page_that_way_only() {
        let map = started();
        let before = page_of(&map);
        let grown = map.painted(Place::new(-1, -1), TileKind::Pasture);
        let after = page_of(&grown);
        assert!(after.west < before.west && after.north > before.north);
        assert_eq!((after.east, after.south), (before.east, before.south));
    }

    #[test]
    fn a_map_with_one_tile_is_that_tile_and_the_margin() {
        let map = TileMap::parse("pa").unwrap();
        let (centre_east, centre_north) = Place::new(0, 0).centre();
        let page = page_of(&map);
        assert!(((page.west + page.east) / 2.0 - centre_east).abs() < 1e-9);
        assert!(((page.south + page.north) / 2.0 - centre_north).abs() < 1e-9);
        assert!(page.width() > 2.0 * MARGIN && page.width() < 60.0);
    }
}
