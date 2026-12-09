//! The rules of the bulbs kind.

use super::definition::{Class, KindRules, Land, Pattern, Role};

pub(super) const RULES: KindRules = KindRules {
    name: "bulbs",
    code: "bu",
    walk_cost: Some(3.0),
    fill: "#d9a0b0",
    role: Role::Ground(Land {
        clump: 0.9,
        class: Class::Arable,
        level: 0.9,
        roughness: 0.03,
        wavelength: 20.0,
        rise: 1.0,
        foredune: false,
        swales: None,
    }),
    pattern: Some(Pattern {
        width: 12.0,
        height: 12.0,
        rotation: 20.0,
        content: r##"<rect x="0" y="0" width="4" height="12" fill="#d58fb0"/><rect x="4" y="0" width="4" height="12" fill="#e6d36a"/><rect x="8" y="0" width="4" height="12" fill="#d0604a"/>"##,
    }),
    trees: None,
    pools: None,
    creeks: None,
};
