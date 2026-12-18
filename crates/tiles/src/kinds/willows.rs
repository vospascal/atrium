//! The rules of the willows kind: a grass lane with pollard willows along it,
//! the Dutch "knotwilgenlaantje".
//!
//! Its trees are grown willows, not the freshly cut pollards they were first laid as, 4 m tall and under 4 m
//! across (Pascal 2026-12-18: "the willows i just see are like way to small", "10–25+ m is more normal i
//! think"). A weeping willow, which is the tree the map draws, is 10 to 15 m tall and as wide; a white willow
//! left to grow reaches 25 m. The row's are 12 m tall and 10 m across. They stand 14 m apart along each side,
//! the two sides 8 m apart and staggered, so a tree's nearest neighbour is 10.6 m off, across the lane, and no
//! crown grows into another ("space them out bit more so there not in to each other").

use super::definition::{KindRules, LineFamily, LineRules, Role, Row};

pub(super) const RULES: KindRules = KindRules {
    name: "willows",
    code: "wi",
    walk_cost: Some(0.6),
    fill: "#d8dcae",
    role: Role::Line(LineRules {
        family: LineFamily::Planted(Row {
            spacing: 14.0,
            from_middle: 4.0,
            crown: 5.0,
            height: 12.0,
        }),
        straight: true,
        width: 2.5,
    }),
    pattern: None,
    trees: None,
    pools: None,
    creeks: None,
};
