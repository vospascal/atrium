//! The roe deer: 95 to 135 cm from nose to tail and 63 to 67 cm at the shoulder (Wikipedia, "Roe deer"), one to
//! three at a wood's edge or in a clearing, never far from cover. It grazes, lifts its head to look, walks a few
//! steps and sometimes lies. Its walk is Froude number 0.25 of its leg (Alexander's dynamic similarity, 1.1
//! m/s); the rest is by eye. In the open it is mostly out at dusk and night (the same page), so fewer at noon.
use super::habitat::{COVER, LAND, WOOD};
use super::species::{Clip, Deed, Home, Species};
use super::wary::{Foul, Wary};

pub static SPECIES: Species = Species {
    name: "roe-deer",
    near: include_bytes!("../../../../art/map/animals/roe-deer.glb"),
    far: include_bytes!("../../../../art/map/animals/roe-deer-far.glb"),
    other_coat: None,
    length: 0.94,
    shadow: [0.42, 0.14],
    bird: false,
    walk_speed: 1.1,
    graze_speed: 0.12,
    swim_speed: 0.0,
    turn_rate: 80.0,
    spacing: 9.0,
    wander: 3.0,
    size_spread: 0.05,
    home: Home::Territory {
        ground: COVER,
        span: 3,
        share: 0.8,
        group: [1, 3],
        least_samples: 600,
        round: 200.0,
        rest: Clip::Graze,
        out_at_noon: 0.7,
        deeds: &[
            (0.42, Deed::Stay(Clip::Graze, [8.0, 25.0])),
            (0.2, Deed::Move(Clip::GrazeWalk, [0.8, 3.0], 1.0)),
            (0.2, Deed::Stay(Clip::Look, [6.0, 8.0])),
            (0.1, Deed::Stay(Clip::Stand, [3.0, 8.0])),
            (0.05, Deed::Lie([30.0, 80.0])),
            (0.03, Deed::Move(Clip::Walk, [2.0, 5.0], 1.0)),
        ],
    },
    flies: None,
    wary: Wary {
        flight: [42.0, 65.0],
        alert: 1.5,
        reaction: [0.7, 1.5],
        alarm: Clip::Stand,
        edges: true,
        speed: 9.0,
        far: 60.0,
        cover: WOOD,
        over: LAND,
        together: true,
        foul: Foul::Bunch,
    },
};
