//! The one exhaustive `match` over the kinds. It only delegates: a new kind
//! gets its own file and one line here, and the compiler stops until it has both.

use super::definition::KindRules;
use super::{
    bog, bulbs, canal, carr, chalk, crop, damp, dike, ditch, hay, heath, lake, marsh, meadow,
    orchard, pasture, pond, sand, sea, slate, stream, willows, wood, TileKind,
};

pub(crate) fn rules(kind: TileKind) -> &'static KindRules {
    match kind {
        TileKind::Pasture => &pasture::RULES,
        TileKind::Meadow => &meadow::RULES,
        TileKind::Hay => &hay::RULES,
        TileKind::Damp => &damp::RULES,
        TileKind::Crop => &crop::RULES,
        TileKind::Bulbs => &bulbs::RULES,
        TileKind::Orchard => &orchard::RULES,
        TileKind::Wood => &wood::RULES,
        TileKind::Carr => &carr::RULES,
        TileKind::Heath => &heath::RULES,
        TileKind::Bog => &bog::RULES,
        TileKind::Sand => &sand::RULES,
        TileKind::Marsh => &marsh::RULES,
        TileKind::Lake => &lake::RULES,
        TileKind::Sea => &sea::RULES,
        TileKind::Pond => &pond::RULES,
        TileKind::Stream => &stream::RULES,
        TileKind::Ditch => &ditch::RULES,
        TileKind::Canal => &canal::RULES,
        TileKind::Dike => &dike::RULES,
        TileKind::Willows => &willows::RULES,
        TileKind::Chalk => &chalk::RULES,
        TileKind::Slate => &slate::RULES,
    }
}
