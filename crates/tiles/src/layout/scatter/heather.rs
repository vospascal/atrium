//! Drifts of heather on a heath: where the ling grows, with dry grass and sand between, as Pascal's
//! `docs/sketches/open-heide-tile.png` and his photographs of Dutch heaths have it. Laid as every drift is
//! (`drifts.rs`), wherever the ground is heath. All the numbers are by eye.

use crate::drift::{Drift, Plant};
use crate::kinds::TileKind;

use super::drifts::{lay, Before, Cells, Planting};
use super::nearby::Nearby;
use super::World;

/// A drift may stand in a cell of 8 m, in eight of ten; an ellipse 6 to 16 m long and 3 to 7 m wide, its long
/// way within 26 degrees of east to west: the drifts lie along the slope in Pascal's tile, and a heath's slopes
/// are mostly long ridges here.
const HEATHER: Planting = Planting {
    plant: Plant::Heather,
    ground: TileKind::Heath,
    cell: 8.0,
    chance: 0.8,
    half_length: (3.0, 8.0),
    half_width: (1.5, 3.5),
    most_turn: 0.45,
    salt: 0x6865_6174_0001,
};

pub(super) fn build(world: &World, nearby: &Nearby, before: Option<Before>) -> (Vec<Drift>, Cells) {
    lay(
        world,
        nearby,
        &HEATHER,
        before,
        |point| world.surface.ground(point) == Some(TileKind::Heath),
        |_| 1.0,
    )
}
