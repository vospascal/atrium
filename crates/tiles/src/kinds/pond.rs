//! The rules of the pond kind.

use super::definition::{Basin, KindRules, Role};

pub(super) const RULES: KindRules = KindRules {
    name: "pond",
    code: "po",
    walk_cost: None,
    fill: "#8fb0ad",
    role: Role::Pool(Basin {
        depth: 1.0,
        clump: 0.1,
    }),
    pattern: None,
    trees: None,
    pools: None,
    creeks: None,
};
