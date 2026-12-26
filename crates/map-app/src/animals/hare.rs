//! The brown hare: head and body 55 to 65 cm, ears 9 to 11 cm, up to 70 km/h (Wikipedia, "European hare"), alone or
//! two on open grass, arable land and the dunes' grass. It sits low and feeds, sits up to look, moves on in a few
//! hops and seldom runs a few metres. Its hop's speed (1.2 m/s, a run 3.5 m/s) and how often are by eye; Polish
//! fields hold 5 to 9 hares on 100 hectares, the model for how rare it is here.
use super::habitat::{LAND, OPEN, ROUGH};
use super::species::{Clip, Deed, Home, Species};
use super::wary::{Foul, Wary};

pub static SPECIES: Species = Species {
    name: "hare",
    near: include_bytes!("../../../../art/map/animals/hare.glb"),
    far: include_bytes!("../../../../art/map/animals/hare-far.glb"),
    other_coat: None,
    length: 0.44,
    shadow: [0.2, 0.11],
    bird: false,
    walk_speed: 1.2,
    graze_speed: 0.2,
    swim_speed: 0.0,
    turn_rate: 150.0,
    spacing: 10.0,
    wander: 3.0,
    size_spread: 0.06,
    home: Home::Territory {
        ground: OPEN,
        span: 1,
        share: 0.2,
        group: [1, 2],
        least_samples: 1500,
        round: 150.0,
        rest: Clip::Graze,
        out_at_noon: 1.0,
        deeds: &[
            (0.34, Deed::Stay(Clip::Graze, [8.0, 25.0])),
            (0.18, Deed::Lie([20.0, 60.0])),
            (0.22, Deed::Stay(Clip::Look, [5.0, 8.0])),
            (0.22, Deed::Move(Clip::Walk, [0.8, 2.5], 1.0)),
            (0.04, Deed::Move(Clip::Walk, [4.0, 9.0], 3.0)),
        ],
    },
    flies: None,
    wary: Wary {
        flight: [22.0, 70.0],
        alert: 1.3,
        reaction: [0.6, 1.2],
        alarm: Clip::Look,
        edges: false,
        speed: 10.0,
        far: 70.0,
        cover: ROUGH,
        over: LAND,
        together: false,
        foul: Foul::GoesToGround,
    },
};
