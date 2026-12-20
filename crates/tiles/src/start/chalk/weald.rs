//! The low farmland behind the downs, as the Weald lies under the South Downs' scarp: pasture
//! with fields of crop and hay among it and woods here and there, each a patch of the noise.

use crate::kinds::TileKind;

use super::super::canvas::Canvas;
use super::super::noise::field;

const SALT_WOOD: u64 = 0x4348_5744;
const SALT_CROP: u64 = 0x4348_4352;
const SALT_HAY: u64 = 0x4348_4859;

/// All the land of the map: the rules after this one lay the downs, the haven and the sea over
/// it.
pub(super) fn paint(canvas: &mut Canvas, seed: u64) {
    let frame = *canvas.frame();
    for hex in frame.hexes() {
        let site = frame.site(hex);
        let kind = if field(seed, SALT_WOOD, 4.5, site) > 0.68 {
            TileKind::Wood
        } else if field(seed, SALT_CROP, 6.0, site) > 0.55 {
            TileKind::Crop
        } else if field(seed, SALT_HAY, 4.0, site) > 0.72 {
            TileKind::Hay
        } else {
            TileKind::Pasture
        };
        canvas.paint(hex, kind);
    }
}
