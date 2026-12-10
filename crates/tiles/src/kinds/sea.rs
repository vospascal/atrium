//! The rules of the sea kind.

use super::definition::{Bed, KindRules, Pattern, Role};

pub(super) const RULES: KindRules = KindRules {
    name: "sea",
    code: "se",
    walk_cost: None,
    fill: "#7fa6a8",
    role: Role::OpenWater(Bed {
        clump: 0.95,
        slope: 0.08,
        deepest: 2.5,
        sea: true,
        // No river comes onto the map through the sea: its water is the waves.
        inflow_speed: 0.0,
    }),
    pattern: Some(Pattern {
        width: 10.0,
        height: 8.0,
        rotation: 0.0,
        content: r##"<path d="M1,2 q1.2,-1 2.5,0 t2.5,0 M5,6 q1.2,-1 2.5,0 t2.5,0" stroke="#a9c4c2" stroke-width="0.3" fill="none" stroke-linecap="round"/>"##,
    }),
    trees: None,
    pools: None,
    creeks: None,
};
