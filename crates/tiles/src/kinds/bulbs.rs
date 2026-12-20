//! The rules of the bulbs kind.
//!
//! Its fields lie in beds (`TileKind::beds`), which the layout lays field by field along each field's ditch
//! (`layout/beds.rs`) and the drawing draws so; it has no pattern of its own over the whole region, which lay one
//! way over every field, 20 degrees off north.

use super::definition::{Class, KindRules, Land, Role};

/// How wide a bed of bulbs is, in metres.
pub(super) const BED_WIDTH: f64 = 4.0;
/// The beds' colours, in the order they lie across a field, again and again: pink, yellow, purple and red, deep as a
/// field in flower is (Pascal 2026-12-17, of pictures of fields in bands of red, yellow and purple: "deeper color").
pub(super) const BED_COLOURS: [[u8; 3]; 4] = [
    [0xe2, 0x63, 0x9f],
    [0xef, 0xc2, 0x1c],
    [0x8f, 0x52, 0xad],
    [0xcf, 0x3a, 0x2e],
];
/// The bare soil of a field's headland and of the paths between its beds: the brown of the sandy soil bulbs are
/// grown on, damp in the shade of the beds and paler where the sun dries it; one tone between, by eye from Pascal's
/// photographs of Dutch fields (2026-12-17: "there is mostly normaly dirt in between them there on brown soil").
/// Grass was tried first, from pictures of a game's fields.
pub(super) const SOIL: [u8; 3] = [0x8c, 0x6b, 0x4d];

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
