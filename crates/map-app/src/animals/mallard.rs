//! Mallards: drake and duck, 0.57 and 0.54 m bill to tail. Small groups on any fresh water, a drake with a
//! duck beside it first. How many a water holds is by eye; the README says why.

use super::species::{Home, Species};

pub const DRAKE: Species = Species {
    name: "mallard-male",
    near: include_bytes!("../../../../art/map/animals/mallard-male.glb"),
    far: include_bytes!("../../../../art/map/animals/mallard-male-far.glb"),
    length: 0.57,
    shadow: [0.24, 0.13],
    bird: true,
    walk_speed: 0.45,
    graze_speed: 0.0,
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
};

pub const DUCK: Species = Species {
    name: "mallard-female",
    near: include_bytes!("../../../../art/map/animals/mallard-female.glb"),
    far: include_bytes!("../../../../art/map/animals/mallard-female-far.glb"),
    length: 0.54,
    shadow: [0.23, 0.12],
    bird: true,
    walk_speed: 0.45,
    graze_speed: 0.0,
    swim_speed: 0.45,
    turn_rate: 90.0,
    spacing: 1.6,
    wander: 0.35,
    size_spread: 0.05,
    home: Home::Mate,
};
