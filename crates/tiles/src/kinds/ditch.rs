//! The rules of the ditch kind.

use super::definition::{Channel, KindRules, LineFamily, LineRules, Role};

pub(super) const RULES: KindRules = KindRules {
    name: "ditch",
    code: "di",
    walk_cost: None,
    fill: "#8fb0ad",
    role: Role::Line(LineRules {
        family: LineFamily::Water(Channel {
            depth: 0.6,
            bank_run: 1.0,
            speed: 0.02,
        }),
        straight: true,
        width: 2.0,
    }),
    pattern: None,
    trees: None,
    pools: None,
    creeks: None,
};
