//! Cows: black-and-white and, some, brown-and-white, 1.45 m at the back. A herd grazes a pasture field, 6 to 8 a hectare (IPLO, README).
//! Speeds and spacing by eye.

use super::habitat::GRAZE;
use super::species::{Clip, Coat, Home, Species};
use super::wary::{Foul, Wary};

/// How many are brown-and-white: of the 990,090 Holstein cows kept for breeding in the Netherlands 161,058 are red
/// (Wageningen's list of breeds of Dutch farm animals, 2026).
const BROWN: f32 = 0.16;

pub static SPECIES: Species = Species {
    name: "cow",
    near: include_bytes!("../../../../art/map/animals/cow.glb"),
    far: include_bytes!("../../../../art/map/animals/cow-far.glb"),
    other_coat: Some(Coat {
        picture: include_bytes!("../../../../art/map/animals/cow-brown.png"),
        share: BROWN,
    }),
    length: 2.4,
    shadow: [1.15, 0.5],
    bird: false,
    walk_speed: 1.0,
    graze_speed: 0.09,
    swim_speed: 0.0,
    turn_rate: 45.0,
    spacing: 7.5,
    wander: 1.6,
    size_spread: 0.05,
    home: Home::Pasture {
        per_hectare: [6.0, 8.0],
        least_hectares: 0.4,
        share: 0.45,
    },
    flies: None,
    wary: Wary {
        flight: [1.5, 7.6],
        alert: 2.0,
        reaction: [1.2, 2.5],
        alarm: Clip::Stand,
        edges: true,
        speed: 3.2,
        far: 9.0,
        cover: 0,
        over: GRAZE,
        together: false,
        foul: Foul::Bunch,
    },
};
