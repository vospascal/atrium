//! The tiles round the listener: what the wind and the rain are heard in.

use std::collections::HashMap;

use atrium_tiles::{Place, TileKind};

use crate::api::Listener;

/// The tiles whose centre is this near are what the listener hears the weather in.
pub(crate) const RADIUS_METRES: f64 = 100.0;

/// The tiles near the listener and their kinds.
pub(crate) fn tiles_near(
    tiles: &HashMap<Place, TileKind>,
    listener: Listener,
) -> impl Iterator<Item = (Place, TileKind)> + '_ {
    let here = Place::at(listener.east, listener.north);
    // Rows are 25.5 m apart and columns 29.4 m: this many reach past the radius.
    let reach = (RADIUS_METRES / 25.0).ceil() as i32 + 1;
    (here.row() - reach..=here.row() + reach)
        .flat_map(move |row| {
            (here.column() - reach..=here.column() + reach)
                .map(move |column| Place::new(row, column))
        })
        .filter(move |place| {
            let (east, north) = place.centre();
            (east - listener.east).hypot(north - listener.north) <= RADIUS_METRES
        })
        .filter_map(|place| tiles.get(&place).map(|kind| (place, *kind)))
}
