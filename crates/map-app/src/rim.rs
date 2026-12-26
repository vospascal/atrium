//! The rim of the map: the sides of tiles that have no tile beside them. The map
//! is a slab, and a wall stands along each of these sides (`walls.rs`). A pure
//! function of the map, so it is computed once for each revision, like the spots.

use atrium_tiles::{TileKind, TileMap};

use crate::extent::tiles;
use crate::spots::neighbours;

/// One side of a tile that has no tile across it: its two ends, in metres east
/// and north, and the tile's kind.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Side {
    pub kind: TileKind,
    pub from: (f64, f64),
    pub to: (f64, f64),
}

/// Every side of every tile with no tile beside it. A tile alone has six; a hole in
/// the map has the six of the tiles round it that face the hole.
pub fn of(map: &TileMap) -> Vec<Side> {
    let mut sides = Vec::new();
    for place in tiles(map) {
        let Some(kind) = map.kind(place) else {
            continue;
        };
        let corners = place.corners();
        for (at, neighbour) in neighbours(place).into_iter().enumerate() {
            if map.kind(neighbour).is_none() {
                sides.push(Side {
                    kind,
                    from: corners[at],
                    to: corners[(at + 1) % 6],
                });
            }
        }
    }
    sides
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(text: &str) -> TileMap {
        TileMap::parse(text).unwrap()
    }

    #[test]
    fn one_tile_has_six_rim_sides() {
        assert_eq!(of(&map("pa")).len(), 6);
    }

    #[test]
    fn two_tiles_side_by_side_have_ten_because_the_side_they_share_is_not_the_rim() {
        assert_eq!(of(&map("pa wo")).len(), 10);
    }

    #[test]
    fn a_hole_counts_its_walls_are_the_sides_of_the_tiles_round_it() {
        // a ring of six tiles round a place with none: the open centre is a hole
        let ring = map(".. pa pa\npa .. pa\n.. pa pa");
        let solid = map(".. pa pa\npa pa pa\n.. pa pa");
        assert_eq!(of(&solid).len(), 18);
        // the ring's outside is the same 18 sides, and the hole adds the 6 that face it
        assert_eq!(of(&ring).len(), 18 + 6);
    }

    #[test]
    fn every_side_is_the_length_of_a_hex_side_and_belongs_to_one_tile() {
        let sides = of(&map("pa wo he"));
        let length = |side: &Side| (side.to.0 - side.from.0).hypot(side.to.1 - side.from.1);
        let first = length(&sides[0]);
        assert!(sides.iter().all(|side| (length(side) - first).abs() < 1e-9));
        for (at, side) in sides.iter().enumerate() {
            // a side two tiles share is not here at all, so no side is twice, either way round
            assert!(!sides[at + 1..]
                .iter()
                .any(|other| (other.from == side.to && other.to == side.from)
                    || (other.from == side.from && other.to == side.to)));
        }
    }
}
