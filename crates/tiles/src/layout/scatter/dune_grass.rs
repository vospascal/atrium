//! Drifts of grey dune grass behind the foredune: where the sand lies still, short grasses and moss (buntgras,
//! zandzegge, the grey dune) close over it in wide patches with bare sand between, as the dunes behind the
//! "Zeeduin" of Pascal's `docs/sketches/dutch-3d-layouts-poldermolen-and-dunes.png` turn from marram to grass.
//! Laid as every drift is (`drifts.rs`), on the sand marram grows on, none on the foredune and more the
//! further from the sea. All the numbers are by eye.

use crate::drift::{Drift, Plant};
use crate::kinds::TileKind;
use crate::point::smoothstep;

use super::drifts::{lay, Before, Cells, Planting};
use super::marram::FROM_HEIGHT;
use super::nearby::Nearby;
use super::World;

/// A drift may stand in a cell of 10 m, in nine of ten; an ellipse 10 to 24 m long and 6 to 14 m wide, turned
/// any way, so neighbours merge into a cover with holes.
const DUNE_GRASS: Planting = Planting {
    plant: Plant::DuneGrass,
    ground: TileKind::Sand,
    cell: 10.0,
    chance: 0.9,
    half_length: (5.0, 12.0),
    half_width: (3.0, 7.0),
    most_turn: std::f64::consts::PI,
    salt: 0x6475_6e65_0001,
};

/// None nearer the sea than this many metres, about the foredune's crest (28 to 42 m, `height/foredune.rs`),
/// and every drift kept from that many on.
const FROM: f64 = 40.0;
const WHOLE_FROM: f64 = 120.0;
/// A drift is taken after an edit where the surface within `REACH` of it is what it was (`drifts::lay`).
const _: () = assert!(WHOLE_FROM <= crate::layout::height::REACH);

pub(super) fn build(world: &World, nearby: &Nearby, before: Option<Before>) -> (Vec<Drift>, Cells) {
    lay(
        world,
        nearby,
        &DUNE_GRASS,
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
                .distance_to_the_sea(point, WHOLE_FROM)
                .unwrap_or(WHOLE_FROM);
            smoothstep(FROM, WHOLE_FROM, from_the_sea)
        },
    )
}
