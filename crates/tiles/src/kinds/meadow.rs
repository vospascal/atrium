//! The rules of the meadow kind.

use super::definition::{Class, KindRules, Land, Pattern, Role};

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
    pattern: Some(Pattern {
        width: 7.0,
        height: 7.0,
        rotation: 0.0,
        content: r##"<circle cx="1" cy="1" r="0.3" fill="#ffffff"/><circle cx="4.5" cy="2.2" r="0.3" fill="#e6d36a"/><circle cx="2.4" cy="5.2" r="0.3" fill="#d58fb0"/><circle cx="6" cy="6" r="0.3" fill="#ffffff"/>"##,
    }),
    trees: None,
    pools: None,
    creeks: None,
};
