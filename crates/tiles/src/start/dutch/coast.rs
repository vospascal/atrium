//! The coast: the sea, a beach one tile wide, and a second tile of sand behind it,
//! in the same way along the whole shore. Neither is marked: the foredune is not
//! a column of raised tiles, it stands on the sand by the sea wherever the sea is
//! (the height, `layout/height/foredune.rs`). Behind them lie the dunes
//! (`dunes.rs`); the river cuts through all of it where it meets the sea.

use crate::kinds::TileKind;

use super::super::canvas::Canvas;
use super::belts::{Belts, BEACH, FOREDUNE};

pub(super) fn paint(canvas: &mut Canvas, belts: &Belts) {
    let frame = *canvas.frame();
    for hex in frame.hexes() {
        let site = frame.site(hex);
        let shore = belts.coast(site.y);
        if site.x < shore {
            canvas.claim(hex, TileKind::Sea);
        } else if site.x < shore + BEACH + FOREDUNE {
            canvas.paint(hex, TileKind::Sand);
        }
    }
}
