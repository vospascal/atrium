//! The rules of the willows kind: a grass lane with pollard willows along it,
//! the Dutch "knotwilgenlaantje".

use super::definition::{KindRules, LineFamily, LineRules, Role, Row};

pub(super) const RULES: KindRules = KindRules {
    name: "willows",
    code: "wi",
    walk_cost: Some(0.6),
    fill: "#d8dcae",
    role: Role::Line(LineRules {
        family: LineFamily::Planted(Row {
            spacing: 7.0,
            from_middle: 2.0,
            crown: 1.8,
            height: 4.0,
        }),
        straight: true,
        width: 2.5,
    }),
    pattern: None,
    trees: None,
    pools: None,
    creeks: None,
};
