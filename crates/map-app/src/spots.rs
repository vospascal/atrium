//! The places a tile can be added: empty places that share an edge with a tile.
//! The rule is this module's alone. The tool that refuses a tile anywhere else
//! (`tool.rs`) and the pale hexagons that show where one may go (`scene.rs`, from
//! `Session`) both ask here, so the hexagons are exactly the places that are not
//! refused. Pure: a function of the map.

use std::collections::BTreeSet;

use atrium_tiles::{Place, TileMap};

use crate::extent::tiles;

/// Whether a tile can be added at `place`: it has none and touches one that has.
pub fn is_spot(map: &TileMap, place: Place) -> bool {
    map.kind(place).is_none() && touches_a_tile(map, place)
}

/// Every place a tile can be added, which is the empty places round the tiles:
/// a hole in the map is one, a place two away from every tile is not.
pub fn of(map: &TileMap) -> BTreeSet<Place> {
    tiles(map)
        .into_iter()
        .flat_map(neighbours)
        .filter(|place| map.kind(*place).is_none())
        .collect()
}

fn touches_a_tile(map: &TileMap, place: Place) -> bool {
    neighbours(place)
        .into_iter()
        .any(|neighbour| map.kind(neighbour).is_some())
}

/// The six places that share an edge with `place`. They are found from the
/// place's own corners: across the middle of each edge lies the neighbour's
/// centre, as far past the edge as the place's centre is before it.
pub fn neighbours(place: Place) -> [Place; 6] {
    let (centre_east, centre_north) = place.centre();
    let corners = place.corners();
    std::array::from_fn(|at| {
        let (from_east, from_north) = corners[at];
        let (to_east, to_north) = corners[(at + 1) % 6];
        let middle_east = (from_east + to_east) / 2.0;
        let middle_north = (from_north + to_north) / 2.0;
        Place::at(
            2.0 * middle_east - centre_east,
            2.0 * middle_north - centre_north,
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(text: &str) -> TileMap {
        TileMap::parse(text).unwrap()
    }

    #[test]
    fn the_neighbours_are_six_other_places_that_have_the_place_as_a_neighbour() {
        for row in 0..6 {
            for column in 0..6 {
                let place = Place::new(row, column);
                let around = neighbours(place);
                for (at, neighbour) in around.iter().enumerate() {
                    assert_ne!(*neighbour, place);
                    assert!(neighbours(*neighbour).contains(&place));
                    assert!(!around[..at].contains(neighbour), "twice: {neighbour:?}");
                }
            }
        }
    }

    #[test]
    fn an_even_row_place_touches_the_ones_beside_it_and_the_rows_above_and_below() {
        let around = neighbours(Place::new(2, 3));
        for expected in [
            Place::new(2, 2),
            Place::new(2, 4),
            Place::new(1, 2),
            Place::new(1, 3),
            Place::new(3, 2),
            Place::new(3, 3),
        ] {
            assert!(around.contains(&expected), "{expected:?} in {around:?}");
        }
    }

    #[test]
    fn one_tile_has_six_spots_round_it_and_none_on_it() {
        let one = map("pa");
        let spots = of(&one);
        assert_eq!(spots.len(), 6);
        assert!(!spots.contains(&Place::new(0, 0)));
        for neighbour in neighbours(Place::new(0, 0)) {
            assert!(spots.contains(&neighbour), "{neighbour:?}");
        }
    }

    #[test]
    fn a_place_two_away_is_not_a_spot() {
        let one = map("pa");
        let spots = of(&one);
        for place in [Place::new(0, 2), Place::new(0, -2), Place::new(2, 0)] {
            assert!(!spots.contains(&place), "{place:?}");
            assert!(!is_spot(&one, place));
        }
    }

    #[test]
    fn a_hole_in_the_map_is_a_spot() {
        // a ring of tiles with a place missing in the middle: a hole has six tile neighbours
        let hole = Place::new(2, 2);
        let mut ring = map("pa");
        for neighbour in neighbours(hole) {
            ring = ring.painted(neighbour, atrium_tiles::TileKind::Pasture);
        }
        assert!(ring.kind(hole).is_none());
        assert!(of(&ring).contains(&hole));
        assert!(is_spot(&ring, hole));
    }

    #[test]
    fn a_place_with_a_tile_is_never_a_spot_and_no_tile_means_no_spot() {
        let two = map("pa wo");
        assert!(!of(&two).contains(&Place::new(0, 0)));
        assert!(!of(&two).contains(&Place::new(0, 1)));
        assert!(!is_spot(&two, Place::new(0, 1)));
    }

    /// The list and the one-place rule are the same rule: asking every place near the map.
    #[test]
    fn the_list_is_the_places_the_rule_accepts() {
        let map = map("pa pa .. pa\n.. pa wo ..\n");
        let listed = of(&map);
        let mut asked = BTreeSet::new();
        for row in -3..8 {
            for column in -3..8 {
                let place = Place::new(row, column);
                if is_spot(&map, place) {
                    asked.insert(place);
                }
            }
        }
        assert_eq!(listed, asked);
        assert!(!listed.is_empty());
    }
}
