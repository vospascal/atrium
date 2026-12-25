//! Running water: each stream a line of sources along its course. Water that stands or creeps (a ditch, a canal, a
//! pond, a lake) is silent.

use std::collections::HashMap;

use atrium_tiles::{Place, TileKind};

use crate::api::{Air, Bed, BedKind, Listener};
use crate::choice::Candidate;
use crate::grid;
use crate::line::{self, Segment, Voice};

/// Water slower than this makes no sound. By choice: the map's streams run at 0.4 m/s, its canals at 0.05 and its
/// ditches at 0.02.
const RUNS_METRES_PER_SECOND: f64 = 0.2;

/// A natural shallow stream over stones, 2 m wide: 36 dB(A) at 20 m and 49 beside it, 13 dB apart as a line source
/// is between 20 m and 1 m (Calarco and Galbrun, Internoise 2015).
const LEVEL_DECIBELS: f64 = 36.0;
const LEVEL_AT_METRES: f64 = 20.0;

/// The nearest the water counts as being, in metres.
const LEAST_DISTANCE_METRES: f64 = 1.0;
/// How high above the ground the water sounds, in metres.
const HEIGHT_METRES: f64 = 0.1;

/// The course of a stream.
#[derive(Debug, Clone)]
pub(crate) struct Stream {
    /// The first of its tiles, by which it is known.
    pub(crate) name: Place,
    pub(crate) course: Vec<Segment>,
}

fn runs(kind: TileKind) -> bool {
    kind.flow_speed()
        .is_some_and(|speed| speed >= RUNS_METRES_PER_SECOND)
}

/// The course through one tile, from the middle of each side it goes on across to the tile's centre, or straight
/// from side to side where the layout cuts the corner too (two sides 120 degrees apart).
fn through(tiles: &HashMap<Place, TileKind>, place: Place) -> Vec<Segment> {
    let doors: Vec<(usize, (f64, f64))> = grid::across(place)
        .into_iter()
        .enumerate()
        .filter(|(_, (_, neighbour))| tiles.get(neighbour).is_some_and(|kind| kind.is_water()))
        .map(|(side, (middle, _))| (side, middle))
        .collect();
    if let [(first, start), (second, end)] = doors[..] {
        if matches!(second - first, 2 | 4) {
            return vec![Segment { start, end }];
        }
    }
    let centre = place.centre();
    doors
        .into_iter()
        .map(|(_, door)| Segment {
            start: door,
            end: centre,
        })
        .collect()
}

/// Every stream of the map. One tile alone is no stream but a pipe of still water, as a duck decoy's are.
pub(crate) fn find(tiles: &HashMap<Place, TileKind>) -> Vec<Stream> {
    grid::groups(tiles, runs)
        .into_iter()
        .filter(|places| places.len() > 1)
        .map(|places| Stream {
            name: places[0],
            course: places
                .iter()
                .flat_map(|place| through(tiles, *place))
                .collect(),
        })
        .collect()
}

/// Each stream of `streams` as the listener would hear it.
pub(crate) fn heard(
    streams: &[Stream],
    listener: Listener,
    air: Air,
) -> impl Iterator<Item = Candidate> + '_ {
    let voice = Voice {
        power_per_metre: 10f64.powf(LEVEL_DECIBELS / 10.0) * 2.0 * LEVEL_AT_METRES,
        least_distance: LEAST_DISTANCE_METRES,
        height: HEIGHT_METRES,
    };
    streams.iter().map(move |stream| {
        let received = line::received(&stream.course, &voice, listener, air);
        let (bearing_degrees, width_degrees) = received.bearings.middle_and_width();
        Candidate {
            name: stream.name,
            bed: Bed {
                kind: BedKind::Stream,
                bearing_degrees,
                width_degrees,
                distance_metres: received.nearest,
                level_db_spl: 10.0 * received.intensity.log10(),
            },
        }
    })
}
