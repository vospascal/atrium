//! The sand country, the eastern third: no dikes, heath and wood on sand, some of
//! it raised, and along the river a strip of meadow one tile wide. The places in
//! it (the stream, a duck decoy, a bog, a sand drift) are laid over this by
//! `stream.rs` and `places.rs`.

use crate::kinds::TileKind;

use super::super::canvas::Canvas;
use super::super::noise::field;
use super::belts::Belts;
use super::river::River;

const SALT_HEIGHT: u64 = 0x53484754;
const SALT_COVER: u64 = 0x53434F56;

/// The meadow along the river, in tile units from the bank.
pub(super) const MEADOW_STRIP: f64 = 1.0;

pub(super) fn paint(canvas: &mut Canvas, belts: &Belts, river: &River, seed: u64) {
    let frame = *canvas.frame();
    for hex in frame.hexes() {
        let site = frame.site(hex);
        if site.x < belts.sand_start {
            continue;
        }
        let high = field(seed, SALT_HEIGHT, 3.0, site);
        let cover = field(seed, SALT_COVER, 4.0, site);
        let bank = river.bank_distance(site);
        if (0.0..MEADOW_STRIP).contains(&bank) {
            canvas.paint(hex, TileKind::Meadow);
        } else if cover > 0.62 {
            canvas.paint_raised_if(hex, TileKind::Wood, high > 0.55);
        } else {
            canvas.paint_raised_if(hex, TileKind::Heath, high > 0.5);
        }
    }
}
