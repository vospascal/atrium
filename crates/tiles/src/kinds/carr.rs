//! The rules of the carr kind.

use super::definition::{Class, KindRules, Land, Pattern, Role, TreeRules};

pub(super) const RULES: KindRules = KindRules {
    name: "carr",
    code: "ca",
    walk_cost: Some(4.0),
    fill: "#7d9470",
    role: Role::Ground(Land {
        clump: 0.85,
        class: Class::Woody,
        level: 0.12,
        roughness: 0.05,
        wavelength: 8.0,
        rise: 0.3,
        foredune: false,
        cliff: None,
        downs: None,
        bare: None,
        swales: None,
    }),
    pattern: Some(Pattern {
        width: 9.0,
        height: 9.0,
        rotation: 0.0,
        content: r##"<ellipse cx="2.5" cy="3" rx="2" ry="1.1" fill="#8fb0ad" fill-opacity="0.3"/><ellipse cx="6.5" cy="7" rx="1.6" ry="0.9" fill="#8fb0ad" fill-opacity="0.3"/>"##,
    }),
    trees: Some(TreeRules {
        cell: 6.0,
        jitter: 1.0,
        radius: (2.0, 3.5),
        height: (8.0, 12.0),
        chance: 0.7,
        scrub: 2.0,
        core: None,
        fringe: None,
    }),
    pools: None,
    creeks: None,
};
