//! The red fox: head and body 70 to 90 cm, the tail about 70 % of that, 35 to 40 cm at the shoulder (Wikipedia,
//! "Red fox"), alone along a wood's edge, a fence, a dike or the dunes. It trots along the edge, stops and looks
//! about, and sits. Rare, and more often out at dawn and dusk than at noon, when two of three are hidden. Its
//! trot is Froude number 1 of its leg (Alexander's dynamic similarity, 1.7 m/s); the rest is by eye.
use super::habitat::{EDGE, LAND, WOOD};
use super::species::{Clip, Deed, Home, Species};
use super::wary::{Foul, Wary};

pub static SPECIES: Species = Species {
    name: "fox",
    near: include_bytes!("../../../../art/map/animals/fox.glb"),
    far: include_bytes!("../../../../art/map/animals/fox-far.glb"),
    other_coat: None,
    length: 1.14,
    shadow: [0.45, 0.14],
    bird: false,
    walk_speed: 1.7,
    graze_speed: 0.3,
    swim_speed: 0.0,
    turn_rate: 100.0,
    spacing: 12.0,
    wander: 3.0,
    size_spread: 0.05,
    home: Home::Territory {
        ground: EDGE,
        span: 5,
        share: 0.8,
        group: [1, 1],
        least_samples: 800,
        round: 60.0,
        rest: Clip::Stand,
        out_at_noon: 0.35,
        deeds: &[
            (0.3, Deed::Stay(Clip::Stand, [2.0, 6.0])),
            (0.26, Deed::Stay(Clip::Look, [6.0, 8.0])),
            (0.14, Deed::Lie([8.0, 25.0])),
            (0.1, Deed::Stay(Clip::Graze, [3.0, 6.0])),
            (0.2, Deed::Move(Clip::Walk, [3.0, 9.0], 1.0)),
        ],
    },
    flies: None,
    wary: Wary {
        flight: [40.0, 60.0],
        alert: 1.5,
        reaction: [0.6, 1.2],
        alarm: Clip::Look,
        edges: false,
        speed: 8.0,
        far: 60.0,
        cover: WOOD,
        over: LAND,
        together: true,
        foul: Foul::GoesToGround,
    },
};
