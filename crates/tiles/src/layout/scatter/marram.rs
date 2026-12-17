//! Drifts of marram on the dunes: where the helmgras grows, in tussocks with bare sand between, as the dune of
//! Pascal's `docs/sketches/dutch-3d-layouts-poldermolen-and-dunes.png` ("Zeeduin") has it. Laid as every
//! drift is (`drifts.rs`), on sand that stands above the beach: marram takes hold at the dune's foot, out of
//! reach of the ordinary tides, and none grows on the beach below it. It is thickest on the foredune, where
//! the wind brings it fresh sand to grow through, and grows rarer behind it, where the sand lies still and grey
//! dune grass takes over (`dune_grass.rs`). All the numbers are by eye.

use crate::drift::{Drift, Plant};
use crate::kinds::TileKind;
use crate::point::smoothstep;

use super::drifts::{lay, Before, Cells, Planting};
use super::nearby::Nearby;
use super::World;

/// A drift may stand in a cell of 6 m, in three of four; an ellipse 4 to 10 m long and 2.4 to 6 m wide,
/// turned any way: the sketch's tussocks gather in patches with no way to them.
const MARRAM: Planting = Planting {
    plant: Plant::Marram,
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
pub(super) const FROM_HEIGHT: f64 = 2.0;

/// Every drift is kept out to this many metres from the sea, about where the foredune's lee ends (58 to
/// 72 m, `height/foredune.rs`); from there fewer, down to this share at that many metres and past it.
const WHOLE_TO: f64 = 70.0;
const FEWEST: f64 = 0.12;
const FEWEST_FROM: f64 = 160.0;
/// A drift is taken after an edit where the surface within `REACH` of it is what it was (`drifts::lay`).
const _: () = assert!(FEWEST_FROM <= crate::layout::height::REACH);

pub(super) fn build(world: &World, nearby: &Nearby, before: Option<Before>) -> (Vec<Drift>, Cells) {
    lay(
        world,
        nearby,
        &MARRAM,
        before,
        |point| {
            world.surface.ground(point) == Some(TileKind::Sand)
                && world
                    .surface
                    .height(point)
                    .is_some_and(|height| height >= FROM_HEIGHT)
        },
        |point| {
            let from_the_sea = world
                .surface
                .distance_to_the_sea(point, FEWEST_FROM)
                .unwrap_or(FEWEST_FROM);
            1.0 - (1.0 - FEWEST) * smoothstep(WHOLE_TO, FEWEST_FROM, from_the_sea)
        },
    )
}
