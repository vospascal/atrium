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
        // beds of tulips in flower, 4 m wide: pink, yellow, purple, red, deep as a field in flower is (Pascal
        // 2026-12-17, of pictures of fields in bands of red, yellow and purple: "deeper color")
        width: 16.0,
        height: 16.0,
        rotation: 20.0,
        content: r##"<rect x="0" y="0" width="4" height="16" fill="#e2639f"/><rect x="4" y="0" width="4" height="16" fill="#efc21c"/><rect x="8" y="0" width="4" height="16" fill="#8f52ad"/><rect x="12" y="0" width="4" height="16" fill="#cf3a2e"/>"##,
    }),
    trees: None,
    pools: None,
    creeks: None,
};
