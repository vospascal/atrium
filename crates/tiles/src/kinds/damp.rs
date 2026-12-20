//! The rules of the damp kind.

use super::definition::{Class, KindRules, Land, Pattern, PoolRules, Role, Swales, Troughs};

pub(super) const RULES: KindRules = KindRules {
    name: "damp",
    code: "da",
    walk_cost: Some(2.0),
    fill: "#a6b266",
    role: Role::Ground(Land {
        clump: 0.8,
        class: Class::Grass,
        level: 0.4,
        roughness: 0.06,
        wavelength: 12.0,
        rise: 0.4,
        foredune: false,
        cliff: None,
        downs: None,
        bare: None,
        swales: Some(Swales {
            reach: 80.0,
            spacing: 20.0,
            relief: 0.2,
        }),
    }),
    pattern: Some(Pattern {
        width: 5.0,
        height: 5.0,
        rotation: 0.0,
        content: r##"<path d="M1,2 l0.5,-1.4 M3.6,4.6 l0.5,-1.4" stroke="#6f8a45" stroke-width="0.3" stroke-linecap="round" fill="none"/>"##,
    }),
    trees: None,
    pools: Some(PoolRules {
        cell: 10.0,
        chance: 0.20,
        middle: None,
        radius: (0.7, 1.4),
        fill: "#9db5b0",
        troughs: Some(Troughs {
            gap: 11.0,
            length: (6.0, 14.0),
            width: (1.2, 2.0),
        }),
        lobes: None,
    }),
    creeks: None,
};
