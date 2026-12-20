//! The rules of the crop kind.

use super::definition::{Class, KindRules, Land, Pattern, Role};

pub(super) const RULES: KindRules = KindRules {
    name: "crop",
    code: "cr",
    walk_cost: Some(3.0),
    fill: "#dcc873",
    role: Role::Ground(Land {
        clump: 0.9,
        class: Class::Arable,
        level: 0.9,
        roughness: 0.04,
        wavelength: 20.0,
        rise: 2.0,
        foredune: false,
        cliff: None,
        downs: None,
        bare: None,
        swales: None,
    }),
    pattern: Some(Pattern {
        width: 3.0,
        height: 3.0,
        rotation: 20.0,
        content: r##"<path d="M0,1.5 H3" stroke="#b9a24f" stroke-width="0.3" fill="none"/>"##,
    }),
    trees: None,
    pools: None,
    creeks: None,
};
