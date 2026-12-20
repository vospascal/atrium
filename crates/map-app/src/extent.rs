//! How much ground the page covers, worked out from the map's own tiles. The
//! generator's pieces are squares of ground that say nothing of the map they
//! came from, and the union of them is up to a piece too big on every side, so
//! the window cannot fit the view to them. The tiles' corners and the margin
//! the generator draws round them are what it fits to.
//!
//! The tiles are asked of the map itself (`TileMap::places`), not read out of its text: the lines after the rows
//! (`way`, `storm`, `height`) are not rows of tiles, and read as such they put tiles under the map, one row for each.

use atrium_tiles::{Place, TileMap};

use crate::geometry::MetreRect;

/// The ground the generator draws round the tiles of the map, in metres.
const MARGIN: f64 = 6.0;

/// Every place of the map that has a tile.
pub fn tiles(map: &TileMap) -> Vec<Place> {
    let mut places: Vec<Place> = map.places().map(|(place, _)| place).collect();
    places.sort();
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
    fn the_lines_after_the_rows_are_no_tiles_and_leave_the_page_as_it_is() {
        let plain = TileMap::parse("pa pa\n pa pa\n").unwrap();
        let with_lines = TileMap::parse(
            "pa pa\n pa pa\nheight 0 0 1.5\nheight 1 1 2\nway footpath 1,-1 5,-5\nstorm 3\n",
        )
        .unwrap();
        assert_eq!(tiles(&with_lines), tiles(&plain));
        assert_eq!(page_of(&with_lines), page_of(&plain));
        assert_eq!(tiles(&with_lines).len(), 4);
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
