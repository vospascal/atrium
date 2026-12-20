//! The rules of the hay kind.

use super::definition::{Class, KindRules, Land, Pattern, Role};

pub(super) const RULES: KindRules = KindRules {
    name: "hay",
    code: "ha",
    walk_cost: Some(1.5),
    fill: "#c3c06a",
    role: Role::Ground(Land {
        clump: 0.9,
        class: Class::Grass,
        level: 0.5,
        roughness: 0.08,
        wavelength: 20.0,
        rise: 1.5,
        foredune: false,
        cliff: None,
        downs: None,
        bare: None,
        swales: None,
    }),
    pattern: Some(Pattern {
        width: 6.0,
        height: 3.0,
        rotation: 0.0,
        content: r##"<path d="M0,1.5 Q1.5,0.2 3,1.5 T6,1.5" stroke="#d9c77a" stroke-width="0.3" fill="none"/>"##,
    }),
    trees: None,
    pools: None,
    creeks: None,
};
