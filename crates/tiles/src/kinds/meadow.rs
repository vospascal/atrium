//! The rules of the meadow kind.

use super::definition::{Class, KindRules, Land, Role};

pub(super) const RULES: KindRules = KindRules {
    name: "meadow",
    code: "me",
    walk_cost: Some(1.0),
    fill: "#b9c26a",
    role: Role::Ground(Land {
        clump: 0.8,
        class: Class::Grass,
        level: 0.5,
        roughness: 0.1,
        wavelength: 20.0,
        rise: 1.5,
        foredune: false,
        cliff: None,
        downs: None,
        bare: None,
        swales: None,
    }),
    // no marks: a pattern of flower dots showed as a lattice under the map app's own flowers
    pattern: None,
    trees: None,
    pools: None,
    creeks: None,
};
