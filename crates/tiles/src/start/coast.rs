//! The coast: the sea, a beach one tile wide, and the foredune, a column of
//! raised sand, in the same way along the whole shore. Behind them lie the
//! dunes (`dunes.rs`); the river cuts through all of it where it meets the sea.

use crate::kinds::TileKind;

use super::belts::{Belts, BEACH, FOREDUNE};
use super::canvas::Canvas;

pub(super) fn paint(canvas: &mut Canvas, belts: &Belts) {
    let frame = *canvas.frame();
    for hex in frame.hexes() {
        let site = frame.site(hex);
        let shore = belts.coast(site.y);
        if site.x < shore {
            canvas.claim(hex, TileKind::Sea);
        } else if site.x < shore + BEACH {
            canvas.paint(hex, TileKind::Sand);
        } else if site.x < shore + BEACH + FOREDUNE {
            canvas.paint_raised_if(hex, TileKind::Sand, true);
        }
    }
}
