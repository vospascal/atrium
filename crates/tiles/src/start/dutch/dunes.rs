//! The dunes behind the foredune and the wood belt behind them. In the first
//! stretch behind the foredune lies the dune valley: lowered sand, here and
//! there a pond. Behind it the lee: heath where the cover noise is high, sand
//! where it is not, each raised where the height noise is. Then the wood belt.

use crate::hex::Hex;
use crate::kinds::TileKind;
use crate::lift::Lift;

use super::super::canvas::Canvas;
use super::super::noise::{field, Dice};
use super::belts::Belts;

const SALT_HEIGHT: u64 = 0x44484754;
const SALT_COVER: u64 = 0x44434F56;
const SALT_PONDS: u64 = 0x44504E44;

/// How deep behind the foredune the dune valley reaches, in tile units.
const VALLEY_DEPTH: f64 = 1.2;
/// The chance that a tile of the valley, with no pond beside it, is one.
const POND_CHANCE: f64 = 0.15;

pub(super) fn paint(canvas: &mut Canvas, belts: &Belts, seed: u64) {
    let frame = *canvas.frame();
    let mut dice = Dice::new(seed, SALT_PONDS);
    let mut ponds: Vec<Hex> = Vec::new();
    for hex in frame.hexes() {
        let site = frame.site(hex);
        let behind = belts.dunes_start(site.y);
        if site.x < behind || site.x >= belts.wood_end {
            continue;
        }
        let high = field(seed, SALT_HEIGHT, 3.0, site);
        let cover = field(seed, SALT_COVER, 4.0, site);
        if site.x >= belts.dune_end {
            canvas.paint_raised_if(hex, TileKind::Wood, high > 0.62);
        } else if site.x < behind + VALLEY_DEPTH && high < 0.5 {
            let free = ponds.iter().all(|pond| pond.distance(hex) > 1);
            if dice.chance(POND_CHANCE) && free {
                ponds.push(hex);
                canvas.paint(hex, TileKind::Pond);
            } else {
                canvas.paint_marked(hex, TileKind::Sand, Lift::Lowered);
            }
        } else if cover > 0.5 {
            canvas.paint_raised_if(hex, TileKind::Heath, high > 0.55);
        } else {
            canvas.paint_raised_if(hex, TileKind::Sand, high > 0.6);
        }
    }
}
