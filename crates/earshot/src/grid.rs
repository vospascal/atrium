//! The tiles of a map as the beds ask about them: across which side which tile lies, and which tiles of a sort
//! hang together.

use std::collections::{HashMap, HashSet};

use atrium_tiles::{Place, TileKind};

/// The radius of the disc with a tile's area, and that area: a hex 29.44 m across its flats.
pub(crate) const TILE_AREA_SQUARE_METRES: f64 = 750.7;
pub(crate) const TILE_RADIUS_METRES: f64 = 15.46;

/// Across each side of `place`: the middle of the side, and the place there.
pub(crate) fn across(place: Place) -> [((f64, f64), Place); 6] {
    let centre = place.centre();
    let corners = place.corners();
    std::array::from_fn(|side| {
        let (from, to) = (corners[side], corners[(side + 1) % 6]);
        let middle = ((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
        // The neighbour's centre is the mirror of this one in the side.
        let neighbour = Place::at(2.0 * middle.0 - centre.0, 2.0 * middle.1 - centre.1);
        (middle, neighbour)
    })
}

/// The tiles `wanted` accepts, in groups that hang together side by side; each group in order, and the groups by
/// their first tile, which names them.
pub(crate) fn groups(
    tiles: &HashMap<Place, TileKind>,
    wanted: impl Fn(TileKind) -> bool,
) -> Vec<Vec<Place>> {
    let mut places: Vec<Place> = tiles
        .iter()
        .filter(|(_, kind)| wanted(**kind))
        .map(|(place, _)| *place)
        .collect();
    places.sort_unstable();
    let mut left: HashSet<Place> = places.iter().copied().collect();
    let mut groups = Vec::new();
    for first in places {
        if !left.remove(&first) {
            continue;
        }
        let mut group = vec![first];
        let mut next = 0;
        while next < group.len() {
            for (_, neighbour) in across(group[next]) {
                if left.remove(&neighbour) {
                    group.push(neighbour);
                }
            }
            next += 1;
        }
        group.sort_unstable();
        groups.push(group);
    }
    groups
}
