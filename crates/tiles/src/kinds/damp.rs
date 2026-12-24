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
    // small faint flecks of wet grass, uneven: the rushes are the map app's plants, and a dark mark in the drawing
    // shows as a smudge under its short grass
    pattern: Some(Pattern {
        width: 7.0,
        height: 7.0,
        rotation: 0.0,
        content: r##"<path d="M1.2,1.6 l0.2,-0.4 M4.9,0.9 l0.1,-0.3 M5.8,4.2 l0.2,-0.4 M2.6,5.4 l0.1,-0.3 M3.4,3.1 l0.15,-0.35" stroke="#94a35a" stroke-width="0.25" stroke-linecap="round" fill="none"/>"##,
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
