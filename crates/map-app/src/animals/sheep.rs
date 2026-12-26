//! Sheep: a Texel-sized ewe, 0.68 m at the back. A flock grazes a pasture field, 8 to 12 ewes a hectare
//! (lowland ewes, README). Speeds and spacing by eye.

use super::habitat::GRAZE;
use super::species::{Clip, Home, Species};
use super::wary::{Foul, Wary};

pub static SPECIES: Species = Species {
    name: "sheep",
    near: include_bytes!("../../../../art/map/animals/sheep.glb"),
    far: include_bytes!("../../../../art/map/animals/sheep-far.glb"),
    other_coat: None,
    length: 1.15,
    shadow: [0.55, 0.28],
    bird: false,
    walk_speed: 0.9,
    graze_speed: 0.08,
    swim_speed: 0.0,
    turn_rate: 70.0,
    spacing: 4.5,
    wander: 1.1,
    size_spread: 0.06,
    home: Home::Pasture {
        per_hectare: [8.0, 12.0],
        least_hectares: 0.2,
        share: 0.55,
    },
    flies: None,
    wary: Wary {
        flight: [5.7, 11.4],
        alert: 2.5,
        reaction: [0.8, 1.6],
        alarm: Clip::Stand,
        edges: true,
        speed: 4.5,
        far: 22.0,
        cover: 0,
        over: GRAZE,
        together: true,
        foul: Foul::Bunch,
    },
};
