//! The rules of the heath kind.

use super::definition::{Class, KindRules, Land, Pattern, Role, TreeRules};

pub(super) const RULES: KindRules = KindRules {
    name: "heath",
    code: "he",
    walk_cost: Some(1.0),
    fill: "#bfb07a",
    role: Role::Ground(Land {
        clump: 0.8,
        class: Class::Rough,
        level: 2.0,
        roughness: 0.6,
        wavelength: 35.0,
        rise: 5.0,
        foredune: false,
        swales: None,
    }),
    pattern: Some(Pattern {
        width: 4.0,
        height: 4.0,
        rotation: 0.0,
        content: r##"<circle cx="1" cy="1" r="0.4" fill="#b79ac0"/><circle cx="3" cy="3" r="0.4" fill="#b79ac0"/>"##,
    }),
    trees: Some(TreeRules {
        cell: 18.0,
        jitter: 1.0,
        radius: (2.0, 3.0),
        height: (6.0, 9.0),
        chance: 0.3,
        scrub: 0.0,
        core: None,
        fringe: Some(10.0),
    }),
    pools: None,
    creeks: None,
};
