//! The order the landscape rules are asked in, and nothing else. First what the
//! seed decides, in the order the decisions depend on each other (the belts,
//! the river, the dikes along it, the canal and the stream that must reach it,
//! the polders, the places); then the tiles, painted from the broad to the
//! particular, each rule over what the ones before it left: the ground of every
//! belt, the water, the dikes, the canal and stream, the forelands and the marsh
//! that the dikes wall in, the places, and last the ditches, which give way to
//! everything.

use crate::api::TileMap;
use crate::kinds::TileKind;

use super::super::canvas::Canvas;
use super::super::entry::Start;
use super::super::frame::Frame;
use super::belts::Belts;
use super::canal::{self, Canal};
use super::coast;
use super::dikes::{self, Dikes};
use super::ditches;
use super::dunes;
use super::marsh::Marsh;
use super::places::{self, Place, Placer, STREAM_KEEP};
use super::polder::{self, Polder};
use super::river::River;
use super::sand_country;
use super::stream::{self, Stream};

/// What the seed decided: what the tiles are painted from, and kept beside the map so that the
/// tests can ask it.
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

    let mut plan = Plan {
        frame,
        belts,
        river,
        dikes,
        canals,
        streams,
        polders,
        places,
    };
    let mut canvas = paint(&plan, seed);
    // A wiel keeps the ditches one tile away, and in a polder of a few tiles that can be the only
    // ditch there was. A polder has ditches before it has a wiel: the wiel is given up.
    if !has_a_ditch(&canvas) && !places::wiels(&plan.places).is_empty() {
        plan.places
            .retain(|place| !matches!(place, Place::Wiel { .. }));
        canvas = paint(&plan, seed);
    }

    Built {
        map: canvas.into_map(),
        #[cfg(test)]
        plan,
    }
}

/// The tiles, painted from the broad to the particular, each rule over what the ones before it
/// left; the ditches last, which give way to everything.
fn paint(plan: &Plan, seed: u64) -> Canvas {
    let mut canvas = Canvas::new(plan.frame);
    coast::paint(&mut canvas, &plan.belts);
    dunes::paint(&mut canvas, &plan.belts, seed);
    polder::paint_fields(&mut canvas, &plan.polders, &plan.belts, &plan.river);
    sand_country::paint(&mut canvas, &plan.belts, &plan.river, seed);
    plan.river.paint(&mut canvas);
    plan.dikes.paint(&mut canvas);
    places::paint(&mut canvas, &plan.places, seed);
    canal::paint(&mut canvas, &plan.canals);
    for stream in &plan.streams {
        stream::paint(&mut canvas, stream, seed);
    }
    plan.dikes.paint_forelands(&mut canvas, &plan.river);
    ditches::paint(
        &mut canvas,
        &plan.polders,
        &plan.belts,
        &plan.river,
        &places::wiels(&plan.places),
    );
    canvas
}

fn has_a_ditch(canvas: &Canvas) -> bool {
    canvas
        .frame()
        .hexes()
        .into_iter()
        .any(|hex| canvas.kind(hex) == Some(TileKind::Ditch))
}
