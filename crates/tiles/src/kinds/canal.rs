//! The rules of the canal kind.

use super::definition::{Channel, KindRules, LineFamily, LineRules, Role};

pub(super) const RULES: KindRules = KindRules {
    name: "canal",
    code: "cn",
    walk_cost: None,
    fill: "#8fb0ad",
    role: Role::Line(LineRules {
        family: LineFamily::Water(Channel {
            depth: 2.0,
            bank_run: 1.5,
            speed: 0.05,
        }),
        straight: true,
        width: 8.0,
    }),
    pattern: None,
    trees: None,
    pools: None,
    creeks: None,
};
