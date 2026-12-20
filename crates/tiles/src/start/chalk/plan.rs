//! The order the chalk coast's rules are asked in, and nothing else. First what the seed
//! decides, each from the ones before it (the stretches along the coast, the shore, the downs,
//! the valleys, the haven); then the tiles, each rule over what the ones before it left: the
//! farmland everywhere, the downs, the valleys in them, the haven's floor, the sea, the creek and
//! the stream, and last the salt.

use crate::api::TileMap;

use super::super::canvas::Canvas;
use super::super::entry::Start;
use super::super::frame::Frame;
use super::downs::Downs;
use super::haven::{self, Haven};
use super::shore::Shore;
use super::slip::Slip;
use super::stretches::Stretches;
use super::valleys;
use super::weald;

pub(super) fn build(start: &Start, seed: u64) -> TileMap {
    let frame = Frame::draw(start.columns, start.rows, seed);
    let stretches = Stretches::draw(&frame, seed);
    let shore = Shore::draw(&frame, &stretches, seed);
    let slip = Slip::draw(&stretches);
    let downs = Downs::draw(&frame, &shore, seed);
    let valleys = valleys::plan(&frame, &stretches, &shore, &downs, seed);
    let haven = Haven::draw(&frame, &stretches, &shore, &downs, seed);
    let mut canvas = Canvas::new(frame);
    weald::paint(&mut canvas, seed);
    downs.paint(&mut canvas, &shore, &slip);
    valleys::paint(&mut canvas, &valleys);
    haven.paint_floor(&mut canvas);
    shore.paint(&mut canvas);
    haven.paint_water(&mut canvas);
    haven::paint_salt(&mut canvas);

    canvas.into_map()
}
