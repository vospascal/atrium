//! The order the landscape rules are asked in, and nothing else. First what the
//! seed decides, in the order the decisions depend on each other (the belts,
//! the river, the dikes along it, the canal and the stream that must reach it,
//! the polders, the places); then the tiles, painted from the broad to the
//! particular, each rule over what the ones before it left: the ground of every
//! belt, the water, the dikes, the canal and stream, the forelands and the marsh
//! that the dikes wall in, the places, and last the ditches, which give way to
//! everything.

use crate::api::TileMap;

use super::belts::Belts;
use super::canal::{self, Canal};
use super::canvas::Canvas;
use super::coast;
use super::dikes;
#[cfg(test)]
use super::dikes::Dikes;
use super::ditches;
use super::dunes;
use super::entry::Start;
use super::frame::Frame;
use super::marsh::Marsh;
use super::places::{self, Place, Placer, STREAM_KEEP};
use super::polder;
#[cfg(test)]
use super::polder::Polder;
use super::river::River;
use super::sand_country;
use super::stream::{self, Stream};

/// What the seed decided, kept beside the map so that the tests can ask it.
#[cfg(test)]
pub(super) struct Plan {
    pub(super) frame: Frame,
    pub(super) belts: Belts,
    pub(super) river: River,
    pub(super) dikes: Dikes,
    pub(super) canals: Vec<Canal>,
    pub(super) streams: Vec<Stream>,
    pub(super) polders: [Polder; 2],
    pub(super) places: Vec<Place>,
}

pub(super) struct Built {
    pub(super) map: TileMap,
    #[cfg(test)]
    pub(super) plan: Plan,
}

pub(super) fn build(start: &Start, seed: u64) -> Built {
    let frame = Frame::draw(start.columns, start.rows, seed);
    let belts = Belts::draw(&frame, seed);
    let river = River::draw(&frame, &belts, seed);
    let marsh = Marsh::draw(&belts, seed);
    let dikes = dikes::plan(&frame, &belts, &river, &marsh, seed);
    let mut placer = Placer::new(&frame, &belts, &river, &dikes, seed);
    let (canal, lake) = canal::plan(&frame, &belts, &river, &dikes, &mut placer, seed);
    let canals: Vec<Canal> = canal.into_iter().collect();
    let mut places: Vec<Place> = lake.into_iter().collect();
    let streams: Vec<Stream> = stream::plan(&frame, &belts, &river, seed)
        .into_iter()
        .collect();
    for stream in &streams {
        placer.keep_clear(&stream.tiles, STREAM_KEEP);
    }
    let polders = polder::draw(canals.first().map(|canal| canal.axis), seed);
    places.extend(placer.rest(&polders));

    let mut canvas = Canvas::new(frame);
    coast::paint(&mut canvas, &belts);
    dunes::paint(&mut canvas, &belts, seed);
    polder::paint_fields(&mut canvas, &polders, &belts, &river);
    sand_country::paint(&mut canvas, &belts, &river, seed);
    river.paint(&mut canvas);
    dikes.paint(&mut canvas);
    places::paint(&mut canvas, &places, seed);
    canal::paint(&mut canvas, &canals);
    for stream in &streams {
        stream::paint(&mut canvas, stream, seed);
    }
    dikes.paint_forelands(&mut canvas, &river);
    ditches::paint(
        &mut canvas,
        &polders,
        &belts,
        &river,
        &places::wiels(&places),
    );

    Built {
        map: canvas.into_map(),
        #[cfg(test)]
        plan: Plan {
            frame,
            belts,
            river,
            dikes,
            canals,
            streams,
            polders,
            places,
        },
    }
}
