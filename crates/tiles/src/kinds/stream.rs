//! The rules of the stream kind.

use super::definition::{Channel, KindRules, LineFamily, LineRules, Role};

pub(super) const RULES: KindRules = KindRules {
    name: "stream",
    code: "st",
    walk_cost: None,
    fill: "#8fb0ad",
    role: Role::Line(LineRules {
        family: LineFamily::Water(Channel {
            depth: 0.4,
            bank_run: 2.0,
            speed: 0.4,
        }),
        straight: false,
        width: 3.0,
    }),
    pattern: None,
    trees: None,
    pools: None,
    creeks: None,
};
