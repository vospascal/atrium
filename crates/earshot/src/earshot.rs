//! The facade: the map's shore, stands, streams and tiles, read once, and each kind of bed asked in turn.

use std::collections::{HashMap, HashSet};

use atrium_tiles::{Place, TileKind, TileMap};

use crate::api::{Air, Bed, BedKind, Caller, Listener, Nearest, Sea, Voice};
use crate::bearings::bearing;
use crate::choice::{choose, Held};
use crate::line::Segment;
use crate::stand::{self, Stand};
use crate::stream::{self, Stream};
use crate::voices::{self, HeldVoices};
use crate::{gust, rain, reeds, shore, singers, surf, wind, wood};

/// A bed quieter than this at the listener is not worth playing: a quiet countryside is 25 to
/// 35 dB(A).
pub(crate) const LEAST_LEVEL_DECIBELS: f64 = 20.0;

/// What can be heard on one map. Make it again when the map changes: reading the map is the
/// slow part, and `heard` is asked ten times a second.
#[derive(Debug, Clone)]
pub struct Earshot {
    shore: Vec<Segment>,
    tiles: HashMap<Place, TileKind>,
    woods: Vec<Stand>,
    reeds: Vec<Stand>,
    /// The tiles of `reeds`.
    reed_places: HashSet<Place>,
    streams: Vec<Stream>,
    pub(crate) singers: Vec<Caller>,
}

impl Earshot {
    /// Reads the map.
    pub fn new(map: &TileMap) -> Earshot {
        let places: Vec<(Place, TileKind)> = map.places().collect();
        let tiles: HashMap<Place, TileKind> = places.iter().copied().collect();
        let reeds = reeds::find(&tiles);
        Earshot {
            shore: shore::find(&places),
            woods: wood::find(&tiles),
            reed_places: reeds
                .iter()
                .flat_map(|bed| &bed.tiles)
                .map(|tile| Place::at(tile.centre.0, tile.centre.1))
                .collect(),
            reeds,
            streams: stream::find(&tiles),
            singers: singers::find(&tiles),
            tiles,
        }
    }

    /// What is heard at the listener, the loudest first; nothing under 20 dB(A).
    pub fn heard(&self, listener: Listener, air: Air, sea: Sea) -> Vec<Bed> {
        self.follow(listener, air, sea, &mut Held::default())
    }

    /// The same for a listener who moves: `held` is what was heard at the asking before, so that two woods about
    /// as loud do not take turns.
    pub fn follow(&self, listener: Listener, air: Air, sea: Sea, held: &mut Held) -> Vec<Bed> {
        // Which beds there are is asked in the mean wind: in that of the moment a gust in the grass would cover a
        // stream and the lull after it bring it back.
        let wind =
            |reeds_apart| wind::heard(&self.tiles, &self.reed_places, reeds_apart, listener, air);
        let mut beds: Vec<Bed> = [
            surf::heard(&self.shore, listener, air, sea),
            wind(true),
            rain::heard(&self.tiles, listener, air),
        ]
        .into_iter()
        .flatten()
        .collect();
        // One wood or reed bed and one water, each if what sounds besides does not cover it.
        let plants = wood::heard(&self.woods, &self.tiles, listener, air).chain(reeds::heard(
            &self.reeds,
            listener,
            air,
        ));
        let plants = choose(&mut held.plants, plants, &beds);
        // The reeds that are not a bed of their own are part of the wind all round.
        if !self.reeds.is_empty() && plants.is_none_or(|bed| bed.kind != BedKind::Reeds) {
            beds.retain(|bed| bed.kind != BedKind::Wind);
            beds.extend(wind(false));
        }
        beds.extend(plants);
        let water = stream::heard(&self.streams, listener, air);
        let water = choose(&mut held.water, water, &beds);
        beds.extend(water);
        for bed in &mut beds {
            bed.level_db_spl += gust::over_the_mean_decibels(bed.kind, air);
        }
        beds.retain(|bed| bed.level_db_spl >= LEAST_LEVEL_DECIBELS);
        beds.sort_by(|first, second| second.level_db_spl.total_cmp(&first.level_db_spl));
        beds
    }

    /// The creatures heard over `beds` (what `follow` gave for the same listener and air), the loudest first and at
    /// most [`MOST_VOICES`](crate::MOST_VOICES): the map's own singers and `callers`, the creatures the caller of
    /// this has, with the sun `sun_degrees` over the horizon. `held` is what was heard at the asking before.
    pub fn voices(
        &self,
        listener: Listener,
        air: Air,
        sun_degrees: f64,
        callers: &[Caller],
        beds: &[Bed],
        held: &mut HeldVoices,
    ) -> Vec<Voice> {
        // As the beds are chosen: in the mean wind, so that no gust takes a bird away.
        let over = beds
            .iter()
            .map(|bed| bed.level_db_spl - gust::over_the_mean_decibels(bed.kind, air));
        let callers = self.singers.iter().chain(callers);
        voices::heard(callers, listener, air, sun_degrees, over, held)
    }

    /// Where the nearest wood, reed bed and running water are from a point, metres east and north: those the map
    /// has, the nearest first.
    pub fn nearest(&self, east: f64, north: f64) -> Vec<Nearest> {
        let stands = |stands: &[Stand]| {
            stands
                .iter()
                .filter_map(|one| stand::nearest(one, east, north))
                .min_by(|first, second| first.1.total_cmp(&second.1))
        };
        let water = self
            .streams
            .iter()
            .flat_map(|stream| &stream.course)
            .map(|segment| (segment.nearest(east, north), segment.distance(east, north)))
            .min_by(|first, second| first.1.total_cmp(&second.1));
        let mut nearest: Vec<Nearest> = [
            (BedKind::Wood, stands(&self.woods)),
            (BedKind::Reeds, stands(&self.reeds)),
            (BedKind::Stream, water),
        ]
        .into_iter()
        .filter_map(|(kind, found)| {
            let (at, distance_metres) = found?;
            Some(Nearest {
                kind,
                bearing_degrees: bearing(at.0 - east, at.1 - north),
                distance_metres,
            })
        })
        .collect();
        nearest.sort_by(|first, second| first.distance_metres.total_cmp(&second.distance_metres));
        nearest
    }
}
