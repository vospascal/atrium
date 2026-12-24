//! The rules of the bulbs kind.
//!
//! Its fields lie in beds (`TileKind::beds`), which the layout lays field by field along each field's ditch
//! (`layout/beds.rs`) and the drawing draws so; it has no pattern of its own over the whole region, which lay one
//! way over every field, 20 degrees off north.

use super::definition::{Class, KindRules, Land, Role};

/// How wide a bed of bulbs is, in metres.
pub(super) const BED_WIDTH: f64 = 4.0;
/// The beds' colours, in the order they lie across a field, again and again: dusty pink, pale yellow, a dusty lilac
/// and warm red. Pink, yellow and red are measured from the flower heads of the sketch "Bollenland"
/// (`docs/sketches/dutch-landscape-tiles.png`); the sketch has no lilac, so it is as soft as the pink.
pub(super) const BED_COLOURS: [[u8; 3]; 4] = [
    [0xd4, 0x93, 0x97],
    [0xed, 0xd2, 0x93],
    [0xa8, 0x87, 0xa8],
    [0xc4, 0x66, 0x50],
];
/// The bare soil of a field's headland and of the paths between its beds: the brown of the sandy soil bulbs are
/// grown on, one tone, measured from the sketch "Bollenland" (its strip of ploughed soil renders #9e866f).
pub(super) const SOIL: [u8; 3] = [0xa1, 0x89, 0x72];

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
