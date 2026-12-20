//! The farmland behind the heath: small fields of pasture, meadow and hay with a crop here and
//! there, and woods, each a patch of the noise. The fields are small, as Cornwall's are behind
//! their hedges.

use crate::kinds::TileKind;

use super::super::canvas::Canvas;
use super::super::noise::field;

const SALT_WOOD: u64 = 0x434F_5744;
const SALT_FIELD: u64 = 0x434F_4644;

/// All the land of the map: the rules after this one lay the cliffs, the creek, the coves and
/// the sea over it.
pub(super) fn paint(canvas: &mut Canvas, seed: u64) {
    let frame = *canvas.frame();
    for hex in frame.hexes() {
        let site = frame.site(hex);
        let field_is = field(seed, SALT_FIELD, 2.5, site);
        let kind = if field(seed, SALT_WOOD, 4.0, site) > 0.76 {
            TileKind::Wood
        } else if field_is > 0.8 {
            TileKind::Crop
        } else if field_is > 0.62 {
            TileKind::Hay
        } else if field_is < 0.3 {
            TileKind::Meadow
        } else {
            TileKind::Pasture
        };
        canvas.paint(hex, kind);
    }
}
