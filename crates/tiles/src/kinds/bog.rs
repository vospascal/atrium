//! The rules of the bog kind.

use super::definition::{Class, KindRules, Land, Pattern, PoolRules, Role, TreeRules};

pub(super) const RULES: KindRules = KindRules {
    name: "bog",
    code: "bo",
    walk_cost: Some(3.0),
    fill: "#a8845e",
    role: Role::Ground(Land {
        clump: 0.8,
        class: Class::Rough,
        level: 1.5,
        roughness: 0.2,
        wavelength: 6.0,
        rise: 1.0,
        foredune: false,
        swales: None,
    }),
    pattern: Some(Pattern {
        width: 5.0,
        height: 5.0,
        rotation: 0.0,
        content: r##"<circle cx="1" cy="1.2" r="0.4" fill="#c2603f"/><circle cx="3.6" cy="2.6" r="0.4" fill="#c2603f"/><circle cx="2" cy="4.2" r="0.4" fill="#c2603f"/>"##,
    }),
    trees: Some(TreeRules {
        cell: 20.0,
        jitter: 1.0,
        radius: (1.5, 2.2),
        height: (3.0, 5.0),
        chance: 0.25,
        scrub: 0.0,
        core: None,
        fringe: Some(8.0),
    }),
    pools: Some(PoolRules {
        cell: 14.0,
        chance: 0.47,
        middle: Some(12.0),
        radius: (2.0, 5.0),
        fill: "#6f6a58",
        troughs: None,
    }),
    creeks: None,
};
