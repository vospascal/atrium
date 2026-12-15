//! Drifts of marram on the dunes: where the helmgras grows, in tussocks with bare sand between, as the dune of
//! Pascal's `docs/sketches/dutch-3d-layouts-poldermolen-and-dunes.png` ("Zeeduin") has it. Laid as every
//! drift is (`drifts.rs`), on sand that stands above the beach: marram takes hold at the dune's foot, out of
//! reach of the ordinary tides, and none grows on the beach below it. All the numbers are by eye.

use crate::drift::Drift;
use crate::kinds::TileKind;

use super::drifts::{lay, Planting};
use super::nearby::Nearby;
use super::World;

/// A drift may stand in a cell of 6 m, in three of four; an ellipse 4 to 10 m long and 2.4 to 6 m wide,
/// turned any way: the sketch's tussocks gather in patches with no way to them.
const MARRAM: Planting = Planting {
    ground: TileKind::Sand,
    cell: 6.0,
    chance: 0.75,
    half_length: (2.0, 5.0),
    half_width: (1.2, 3.0),
    most_turn: std::f64::consts::PI,
    salt: 0x6d61_7272_0001,
};

/// How high over high water sand must stand to grow marram, in metres: halfway up the dune's foot, which the
/// foredune puts 1.2 m up at the beach's end and 3 m up where its face begins (`height/foredune.rs`).
const FROM_HEIGHT: f64 = 2.0;

pub(super) fn build(world: &World, nearby: &Nearby) -> Vec<Drift> {
    lay(world, nearby, &MARRAM, |point| {
        world.surface.ground(point) == Some(TileKind::Sand)
            && world
                .surface
                .height(point)
                .is_some_and(|height| height >= FROM_HEIGHT)
    })
}
