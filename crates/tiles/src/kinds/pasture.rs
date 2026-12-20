//! The rules of the pasture kind.

use super::definition::{Class, KindRules, Land, Role};

pub(super) const RULES: KindRules = KindRules {
    name: "pasture",
    code: "pa",
    walk_cost: Some(1.0),
    fill: "#b4bb62",
    role: Role::Ground(Land {
        clump: 0.8,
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
    pattern: None,
    trees: None,
    pools: None,
    creeks: None,
};
