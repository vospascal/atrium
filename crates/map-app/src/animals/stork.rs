//! The white stork on the ground: 100 to 115 cm from bill to tail and 100 to 125 cm tall (Wikipedia, "White
//! stork"), alone or a pair on a wet meadow or the grass of a polder, walking slowly with its head down. Speeds
//! ("a slow and steady pace", the same page), how often it does each and how many there are are by eye. Put up by
//! a walker it flies as the stork of the sky (`birds/white_stork.rs`) and comes down again (`wing.rs`).
use super::habitat::{LAND, MEADOW};
use super::species::{Clip, Deed, Home, Species};
use super::wary::{Foul, Wary};

pub static SPECIES: Species = Species {
    name: "stork",
    near: include_bytes!("../../../../art/map/animals/stork.glb"),
    far: include_bytes!("../../../../art/map/animals/stork-far.glb"),
    other_coat: None,
    length: 0.74,
    shadow: [0.24, 0.13],
    bird: true,
    walk_speed: 0.7,
    graze_speed: 0.25,
    swim_speed: 0.0,
    turn_rate: 60.0,
    spacing: 10.0,
    wander: 3.0,
    size_spread: 0.05,
    home: Home::Territory {
        ground: MEADOW,
        span: 4,
        share: 0.6,
        group: [1, 2],
        least_samples: 2500,
        round: 120.0,
        rest: Clip::Graze,
        out_at_noon: 1.0,
        deeds: &[
            (0.42, Deed::Move(Clip::GrazeWalk, [1.0, 4.0], 1.0)),
            (0.24, Deed::Stay(Clip::Graze, [3.0, 8.0])),
            (0.16, Deed::Stay(Clip::Look, [8.0, 8.0])),
            (0.08, Deed::Stay(Clip::Stand, [4.0, 12.0])),
            (0.06, Deed::Stay(Clip::Strike, [2.0, 3.0])),
            (0.04, Deed::Stay(Clip::Preen, [6.0, 12.0])),
        ],
    },
    flies: Some(crate::birds::Species::WhiteStork),
    wary: Wary {
        flight: [30.0, 60.0],
        alert: 1.5,
        reaction: [1.0, 2.0],
        alarm: Clip::Look,
        edges: true,
        speed: 1.4,
        far: 25.0,
        cover: 0,
        over: LAND,
        together: true,
        foul: Foul::FaceWind(Clip::Stand),
    },
};
