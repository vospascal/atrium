//! Mallards: drake and duck, 0.57 and 0.54 m bill to tail. Small groups on any fresh water, a drake with a
//! duck beside it first; where a bank lets them they walk ashore to graze and lie. How many a water holds is by eye; the README says why.

use super::habitat::SWIM;
use super::species::{Clip, Home, Species};
use super::wary::{Foul, Wary};

pub static DRAKE: Species = Species {
    name: "mallard-male",
    near: include_bytes!("../../../../art/map/animals/mallard-male.glb"),
    far: include_bytes!("../../../../art/map/animals/mallard-male-far.glb"),
    other_coat: None,
    length: 0.57,
    shadow: [0.24, 0.13],
    bird: true,
    walk_speed: 0.45,
    graze_speed: 0.08,
    swim_speed: 0.45,
    turn_rate: 90.0,
    spacing: 1.6,
    wander: 0.35,
    size_spread: 0.05,
    home: Home::Flocks {
        square_metres_a_group: 1500.0,
        most: 6,
        mate: 3,
    },
    flies: None,
    wary: Wary {
        flight: [32.0, 92.0],
        alert: 1.3,
        reaction: [0.6, 1.5],
        alarm: Clip::Stand,
        edges: false,
        speed: 0.7,
        far: 25.0,
        cover: 0,
        over: SWIM,
        together: true,
        foul: Foul::FaceWind(Clip::Sleep),
    },
};

pub static DUCK: Species = Species {
    name: "mallard-female",
    near: include_bytes!("../../../../art/map/animals/mallard-female.glb"),
    far: include_bytes!("../../../../art/map/animals/mallard-female-far.glb"),
    other_coat: None,
    length: 0.54,
    shadow: [0.23, 0.12],
    bird: true,
    walk_speed: 0.45,
    graze_speed: 0.08,
    swim_speed: 0.45,
    turn_rate: 90.0,
    spacing: 1.6,
    wander: 0.35,
    size_spread: 0.05,
    home: Home::Mate,
    flies: None,
    wary: Wary {
        flight: [32.0, 92.0],
        alert: 1.3,
        reaction: [0.6, 1.5],
        alarm: Clip::Stand,
        edges: false,
        speed: 0.7,
        far: 25.0,
        cover: 0,
        over: SWIM,
        together: true,
        foul: Foul::FaceWind(Clip::Sleep),
    },
};
