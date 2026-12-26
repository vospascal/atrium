//! Greylag geese: 0.76 m bill to tail. A flock grazes the grass beside a water and swims on it. How many a
//! field holds is by eye.

use super::habitat::{GRAZE, SHORE, SWIM};
use super::species::{Clip, Home, Species};
use super::wary::{Foul, Wary};

pub static SPECIES: Species = Species {
    name: "goose",
    near: include_bytes!("../../../../art/map/animals/goose.glb"),
    far: include_bytes!("../../../../art/map/animals/goose-far.glb"),
    other_coat: None,
    length: 0.76,
    shadow: [0.32, 0.18],
    bird: true,
    walk_speed: 0.55,
    graze_speed: 0.1,
    swim_speed: 0.45,
    turn_rate: 90.0,
    spacing: 2.2,
    wander: 0.5,
    size_spread: 0.05,
    home: Home::Waterside {
        per_hectare: [12.0, 18.0],
        least_hectares: 0.15,
        water_square_metres: 1500.0,
        share: 0.35,
    },
    flies: None,
    wary: Wary {
        flight: [20.0, 77.0],
        alert: 1.5,
        reaction: [0.8, 1.8],
        alarm: Clip::Stand,
        edges: true,
        speed: 1.2,
        far: 30.0,
        cover: SWIM,
        over: GRAZE | SWIM | SHORE,
        together: true,
        foul: Foul::FaceWind(Clip::Lie),
    },
};
