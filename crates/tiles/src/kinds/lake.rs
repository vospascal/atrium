//! The rules of the lake kind.

use super::definition::{Bed, KindRules, Role};

pub(super) const RULES: KindRules = KindRules {
    name: "lake",
    code: "la",
    walk_cost: None,
    fill: "#8fb0ad",
    role: Role::OpenWater(Bed {
        clump: 0.85,
        slope: 0.2,
        // One slope all the way down: the knee is the deepest.
        knee: 1.5,
        outer_slope: 0.2,
        deepest: 1.5,
        sea: false,
        // A Dutch lowland river in ordinary flow, not in flood. The IJssel carries about 300 to 340
        // m3/s on average (Wikipedia, "IJssel") through a main channel 80 to 120 m wide (Gensen et
        // al. 2020, table 1 of Schoonderwoerd 2024, University of Twente): with a depth of some 5 m,
        // which is an estimate and not a figure found, that is 0.5 to 0.7 m/s, where the flood the
        // design uses runs at 1.4 m/s (the same thesis, section 3.4.1). The Overijsselse Vecht,
        // at 30 to 50 m3/s on average, has side channels designed for 0.5 to 1 m/s at its average
        // winter discharge (the memo on the Vechterweerd side channel). No measured mean velocity
        // was found; 0.5 m/s is the low end of what these give, and the README says so.
        inflow_speed: 0.5,
    }),
    pattern: None,
    trees: None,
    pools: None,
    creeks: None,
};
