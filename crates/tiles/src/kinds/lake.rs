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
        deepest: 1.5,
        sea: false,
    }),
    pattern: None,
    trees: None,
    pools: None,
    creeks: None,
};
