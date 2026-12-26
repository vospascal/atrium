//! The grey heron: 84 to 102 cm from bill to tail and up to 100 cm tall (Wikipedia, "Grey heron"), alone at the
//! edge of fresh water, on the bank or in the shallows. It stands still most of the time, walks a few slow steps
//! and now and then strikes at the water. Speeds, how often it does each and how many there are are by eye.
use super::habitat::{LAND, WADE};
use super::species::{Clip, Deed, Home, Species};
use super::wary::{Foul, Wary};

pub static SPECIES: Species = Species {
    name: "heron",
    near: include_bytes!("../../../../art/map/animals/heron.glb"),
    far: include_bytes!("../../../../art/map/animals/heron-far.glb"),
    other_coat: None,
    length: 0.67,
    shadow: [0.2, 0.12],
    bird: true,
    walk_speed: 0.3,
    graze_speed: 0.12,
    swim_speed: 0.0,
    turn_rate: 40.0,
    spacing: 4.0,
    wander: 0.35,
    size_spread: 0.05,
    home: Home::Territory {
        ground: WADE,
        span: 3,
        share: 0.6,
        group: [1, 1],
        least_samples: 80,
        round: 200.0,
        rest: Clip::Stand,
        out_at_noon: 1.0,
        deeds: &[
            (0.35, Deed::Stay(Clip::Stand, [15.0, 45.0])),
            (0.18, Deed::Stay(Clip::Sleep, [20.0, 50.0])),
            (0.2, Deed::Stay(Clip::Graze, [8.0, 25.0])),
            (0.14, Deed::Move(Clip::GrazeWalk, [0.4, 1.2], 1.0)),
            (0.07, Deed::Stay(Clip::Strike, [2.0, 3.0])),
            (0.04, Deed::Stay(Clip::Look, [8.0, 8.0])),
            (0.02, Deed::Stay(Clip::Preen, [6.0, 12.0])),
        ],
    },
    flies: None,
    wary: Wary {
        flight: [30.0, 60.0],
        alert: 1.5,
        reaction: [1.0, 2.5],
        alarm: Clip::Look,
        edges: true,
        speed: 0.9,
        far: 18.0,
        cover: 0,
        over: WADE | LAND,
        together: true,
        foul: Foul::FaceWind(Clip::Sleep),
    },
};
