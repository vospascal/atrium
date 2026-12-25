//! Where the surf is: the edges of the sea's tiles that meet land that waves break on, and that
//! the open sea reaches.

use std::collections::HashMap;

use atrium_tiles::{Place, TileKind};

/// How far apart the steps of a ray over the water are. A tile is nearly 30 m across.
const RAY_STEP_METRES: f64 = 10.0;

/// The turns from the edge's seaward direction, in degrees, in which the open sea is looked for.
const RAY_TURNS_DEGREES: [f64; 3] = [-40.0, 0.0, 40.0];

/// One edge of the shore: its two ends, east and north in metres.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Segment {
    pub(crate) start: (f64, f64),
    pub(crate) end: (f64, f64),
}

impl Segment {
    pub(crate) fn middle(&self) -> (f64, f64) {
        (
            (self.start.0 + self.end.0) / 2.0,
            (self.start.1 + self.end.1) / 2.0,
        )
    }

    /// The distance from a point to the nearest point of the edge.
    pub(crate) fn distance(&self, east: f64, north: f64) -> f64 {
        let along = (self.end.0 - self.start.0, self.end.1 - self.start.1);
        let fraction = (((east - self.start.0) * along.0 + (north - self.start.1) * along.1)
            / (along.0 * along.0 + along.1 * along.1))
            .clamp(0.0, 1.0);
        (self.start.0 + along.0 * fraction - east).hypot(self.start.1 + along.1 * fraction - north)
    }
}

/// Whether waves break on land of this kind: every ground but the salt marsh, whose plants take
/// the waves' energy before they break.
fn breaks_waves(kind: TileKind) -> bool {
    !kind.is_water() && kind != TileKind::Marsh
}

/// Whether the open sea, which goes on past the map's rim, lies along a ray over sea tiles from
/// `from` towards `direction`.
fn reaches_open_sea(
    tiles: &HashMap<Place, TileKind>,
    from: (f64, f64),
    direction: (f64, f64),
) -> bool {
    let mut travelled = 1.0;
    loop {
        let place = Place::at(
            from.0 + direction.0 * travelled,
            from.1 + direction.1 * travelled,
        );
        match tiles.get(&place) {
            None => return true,
            Some(kind) if !kind.is_sea() => return false,
            Some(_) => travelled += RAY_STEP_METRES,
        }
    }
}

/// Every edge of the shore of the map, in the order of its sea tiles.
pub(crate) fn find(places: &[(Place, TileKind)]) -> Vec<Segment> {
    let tiles: HashMap<Place, TileKind> = places.iter().copied().collect();
    let mut segments = Vec::new();
    for (place, _) in places.iter().filter(|(_, kind)| kind.is_sea()) {
        let centre = place.centre();
        let corners = place.corners();
        for side in 0..6 {
            let segment = Segment {
                start: corners[side],
                end: corners[(side + 1) % 6],
            };
            let middle = segment.middle();
            // The neighbour across the edge: its centre is the mirror of this one.
            let across = Place::at(2.0 * middle.0 - centre.0, 2.0 * middle.1 - centre.1);
            if !tiles.get(&across).is_some_and(|kind| breaks_waves(*kind)) {
                continue;
            }
            let length = (centre.0 - middle.0).hypot(centre.1 - middle.1);
            let seaward = (
                (centre.0 - middle.0) / length,
                (centre.1 - middle.1) / length,
            );
            let exposed = RAY_TURNS_DEGREES.iter().any(|turn| {
                let (sine, cosine) = turn.to_radians().sin_cos();
                let direction = (
                    seaward.0 * cosine - seaward.1 * sine,
                    seaward.0 * sine + seaward.1 * cosine,
                );
                reaches_open_sea(&tiles, middle, direction)
            });
            if exposed {
                segments.push(segment);
            }
        }
    }
    segments
}
