//! Mute swans: 1.2 m bill to tail (they stretch to 1.5). A pair on a large water, that walks
//! ashore to graze where a bank lets it.

use super::habitat::SWIM;
use super::species::{Clip, Home, Species};
use super::wary::{Foul, Wary};

pub static SPECIES: Species = Species {
    name: "swan",
    near: include_bytes!("../../../../art/map/animals/swan.glb"),
    far: include_bytes!("../../../../art/map/animals/swan-far.glb"),
    other_coat: None,
    length: 1.2,
    shadow: [0.5, 0.26],
    bird: true,
    walk_speed: 0.4,
    graze_speed: 0.1,
    swim_speed: 0.6,
    turn_rate: 45.0,
    spacing: 2.4,
    wander: 0.5,
    size_spread: 0.04,
    home: Home::Pairs {
        least_square_metres: 1200.0,
        square_metres_a_pair: 40_000.0,
        share: 0.7,
    },
    flies: None,
    wary: Wary {
        flight: [23.0, 60.0],
        alert: 1.5,
        reaction: [1.0, 2.0],
        alarm: Clip::Stand,
        edges: false,
        speed: 1.0,
        far: 30.0,
        cover: 0,
        over: SWIM,
        together: true,
        foul: Foul::FaceWind(Clip::Sleep),
    },
};
