//! The rules of the dike kind.

use super::definition::{KindRules, LineFamily, LineRules, Ridge, Role};

pub(super) const RULES: KindRules = KindRules {
    name: "dike",
    code: "dk",
    walk_cost: Some(0.5),
    fill: "#9aa551",
    role: Role::Line(LineRules {
        family: LineFamily::Raised(Ridge {
            rise: 3.0,
            slope_run: 2.5,
        }),
        straight: false,
        width: 4.0,
    }),
    pattern: None,
    trees: None,
    pools: None,
    creeks: None,
};
