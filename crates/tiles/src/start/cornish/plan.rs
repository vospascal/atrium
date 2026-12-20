//! The order the Cornish coast's rules are asked in, and nothing else. First what the seed
//! decides, each from the ones before it (the stretches along the coast, the shore, the cliffs,
//! the creek, the coves' valleys); then the tiles, each rule over what the ones before it left:
//! the farmland everywhere, the slate and the heath, the creek's woods and marsh, the valleys'
//! sides, the sea (and what of it the land closes off), the creek's water, the streams and the
//! beaches, and last the wood on whatever bank is still farmed.

use crate::api::TileMap;

use super::super::canvas::Canvas;
use super::super::entry::Start;
use super::super::frame::Frame;
use super::cliffs::Cliffs;
use super::coves;
use super::creek::{self, Creek};
use super::farmland;
use super::shore::{self, Shore};
use super::stretches::Stretches;

pub(super) fn build(start: &Start, seed: u64) -> TileMap {
    let frame = Frame::draw(start.columns, start.rows, seed);
    let stretches = Stretches::draw(&frame, seed);
    let shore = Shore::draw(&frame, &stretches, seed);
    let cliffs = Cliffs::draw(&frame, seed);
    let creek = Creek::draw(&frame, &stretches, &shore, seed);
    let valleys = coves::plan(&frame, &stretches, &shore, seed);
    let mut canvas = Canvas::new(frame);
    farmland::paint(&mut canvas, seed);
    cliffs.paint(&mut canvas, &shore);
    creek.paint_valley(&mut canvas);
    coves::paint_valleys(&mut canvas, &valleys, seed);
    shore.paint(&mut canvas);
    shore::close_pools(&mut canvas);
    creek.paint_water(&mut canvas);
    coves::paint_water(&mut canvas, &valleys, &shore);
    creek::wood_the_banks(&mut canvas);

    canvas.into_map()
}
