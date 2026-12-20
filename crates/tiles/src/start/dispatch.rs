//! Which rules make the start map of a coast, and which version of them: the `match` on the
//! coast, and nothing else.

use crate::api::TileMap;

use super::chalk;
use super::cornish;
use super::dutch;
use super::entry::{Coast, Start};

pub(super) fn started(start: &Start, seed: u64) -> TileMap {
    match start.coast() {
        Coast::Dutch => dutch::started(start, seed),
        Coast::Chalk => chalk::started(start, seed),
        Coast::Cornish => cornish::started(start, seed),
    }
}

pub(super) fn version(coast: Coast) -> u64 {
    match coast {
        Coast::Dutch => dutch::VERSION,
        Coast::Chalk => chalk::VERSION,
        Coast::Cornish => cornish::VERSION,
    }
}
