//! The rules of the sand kind.

use super::definition::{Class, KindRules, Land, Pattern, Role};

pub(super) const RULES: KindRules = KindRules {
    name: "sand",
    code: "sa",
    walk_cost: Some(1.5),
    fill: "#e3d3a0",
    role: Role::Ground(Land {
        clump: 0.8,
        class: Class::Rough,
        level: 3.0,
        roughness: 2.2,
        wavelength: 24.0,
        rise: 8.0,
        foredune: true,
        cliff: None,
        downs: None,
        bare: None,
        swales: None,
    }),
    pattern: Some(Pattern {
        width: 5.0,
        height: 5.0,
        rotation: 0.0,
        content: r##"<circle cx="0.8" cy="1" r="0.2" fill="#c9b580"/><circle cx="3" cy="0.6" r="0.2" fill="#c9b580"/><circle cx="4.2" cy="2.8" r="0.2" fill="#c9b580"/><circle cx="1.6" cy="3.2" r="0.2" fill="#c9b580"/><circle cx="3.4" cy="4.4" r="0.2" fill="#c9b580"/>"##,
    }),
    trees: None,
    pools: None,
    creeks: None,
};
