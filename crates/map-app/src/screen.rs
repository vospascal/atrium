//! What the window shows and how a scroll, a pinch or a click on it is read:
//! the view of the map, the chunks of the page, the close picture and the
//! palette. The window and the offscreen picture both go through this, so the
//! picture shows what the window would.

use std::collections::BTreeSet;
use std::time::Duration;

use atrium_tiles::Piece;

use crate::chunks::{reaches, PIXELS_PER_METRE};
use crate::geometry::{MetreRect, PixelRect};
use crate::palette;
use crate::scene::{self, Draw, FlatHex};
use crate::sharpen::{Next, Sharpening};
use crate::shown_page::ShownPage;
use crate::view::View;

/// One line of a mouse wheel is this much zoom: a notch is a tenth.
const ZOOM_PER_WHEEL_LINE: f64 = 1.1;

/// Where a point of the window is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Region {
    Palette { logical_y: f64 },
    Map,
}

/// What a new page did to what the window holds.
pub struct PageChange {
    /// Chunks that are gone from the page.
    pub dropped: Vec<Piece>,
    /// The close picture was of ground that is about to change.
    pub sharp_dropped: bool,
}

pub struct Screen {
    window_width: f64,
    window_height: f64,
    scale_factor: f64,
    view: Option<View>,
    shown: ShownPage,
    sharpening: Sharpening,
    palette_size: Option<(f64, f64)>,
}

impl Screen {
    pub fn new(window_width: f64, window_height: f64, scale_factor: f64) -> Screen {
        Screen {
            window_width,
            window_height,
            scale_factor,
            view: None,
            shown: ShownPage::default(),
            sharpening: Sharpening::default(),
            palette_size: None,
        }
    }

    /// The revision of the map the page is meant to show.
    pub fn revision(&self) -> Option<u64> {
        self.shown.revision()
    }

    pub fn resized(&mut self, window_width: f64, window_height: f64, scale_factor: f64) {
        let scale_changed = scale_factor != self.scale_factor;
        self.window_width = window_width;
        self.window_height = window_height;
        self.scale_factor = scale_factor;
        if scale_changed {
            self.palette_size = None;
        }
        let area = self.map_area();
        if let (Some(view), Some(extent)) = (self.view, self.shown.extent()) {
            self.view = Some(view.moved_to(extent, area));
        }
    }

    fn palette_width(&self) -> f64 {
        (palette::WIDTH * self.scale_factor).round()
    }

    fn map_area(&self) -> PixelRect {
        let left = self.palette_width();
        PixelRect {
            left,
            top: 0.0,
            width: (self.window_width - left).max(1.0),
            height: self.window_height.max(1.0),
        }
    }

    pub fn region_at(&self, x: f64, y: f64) -> Region {
        if x < self.palette_width() {
            Region::Palette {
                logical_y: y / self.scale_factor,
            }
        } else {
            Region::Map
        }
    }

    /// The ground at a point of the map area.
    pub fn metres_at(&self, x: f64, y: f64) -> Option<(f64, f64)> {
        self.view.as_ref().map(|view| view.metres_at(x, y))
    }

    /// The page of the map as of `revision` is known: it covers `extent` and its
    /// drawing has `pieces`, of which `drawn` are about to be drawn again. This
    /// lists the chunks of the page before that are no longer on it, so that
    /// their pictures can go, and whether the close picture was of ground that
    /// is about to change; it is nothing if this page is older than the one held.
    pub fn page_arrived(
        &mut self,
        revision: u64,
        extent: MetreRect,
        pieces: BTreeSet<Piece>,
        drawn: &[Piece],
    ) -> Option<PageChange> {
        let dropped = self.shown.page_arrived(revision, extent, pieces)?;
        let area = self.map_area();
        // Only the first page fits the view. After it the camera is in metres
        // and stays where it is when the page grows, so a tile added at the
        // edge does not make the map jump.
        self.view = Some(match self.view {
            Some(view) => view.moved_to(extent, area),
            None => View::fitted(extent, area),
        });
        // the close picture is stale where the edit changes what it shows, and right everywhere else
        let sharp_dropped = self.view.is_some_and(|view| {
            reaches(view.visible(), drawn.iter().chain(&dropped).copied())
                && self.sharpening.is_shown_for(&view)
        });
        if sharp_dropped {
            self.sharpening.picture_stale();
        }
        Some(PageChange {
            dropped,
            sharp_dropped,
        })
    }

    /// A chunk arrived. This says whether it counts, and is then to be given to
    /// the renderer.
    pub fn chunk_arrived(&mut self, piece: Piece) -> bool {
        self.shown.chunk_arrived(piece)
    }

    /// The ground the map area shows, once there is a view.
    pub fn visible(&self) -> Option<MetreRect> {
        self.view.as_ref().map(View::visible)
    }

    /// Shows exactly this ground, as a picture of a place was asked for.
    pub fn look_at(&mut self, east: f64, north: f64, metres_across: f64) {
        if let Some(extent) = self.shown.extent() {
            self.view = Some(View::centred(
                extent,
                self.map_area(),
                east,
                north,
                metres_across,
            ));
        }
    }

    /// A trackpad scroll or a drag with the right button: the map follows the fingers.
    pub fn panned_by_pixels(&mut self, delta_x: f64, delta_y: f64) {
        if let Some(view) = &mut self.view {
            view.pan_by_pixels(delta_x, delta_y);
        }
    }

    /// A mouse wheel turned by `lines` (up is positive) with the pointer at a point.
    pub fn wheeled(&mut self, x: f64, y: f64, lines: f64) {
        self.zoomed(x, y, ZOOM_PER_WHEEL_LINE.powf(lines));
    }

    /// A pinch: `delta` is the fraction the fingers spread by (0.02 is two percent).
    pub fn pinched(&mut self, x: f64, y: f64, delta: f64) {
        self.zoomed(x, y, 1.0 + delta);
    }

    fn zoomed(&mut self, x: f64, y: f64, factor: f64) {
        if let Some(view) = &mut self.view {
            view.zoom_about(x, y, factor);
        }
    }

    /// What to do about the close picture at this time.
    pub fn poll_sharpening(&mut self, now: Duration) -> Next {
        match (&self.view, self.shown.extent()) {
            (Some(view), Some(_)) => self.sharpening.poll(view, PIXELS_PER_METRE, now),
            _ => Next::Nothing,
        }
    }

    /// A close picture came back; it counts if it is of the newest drawing.
    pub fn sharpened(&mut self, revision: u64, view: &View) {
        if self.shown.revision() == Some(revision) {
            self.sharpening.arrived(view);
        }
    }

    pub fn palette_scale(&self) -> f64 {
        self.scale_factor
    }

    /// The palette's picture of this many pixels is in the renderer.
    pub fn palette_drawn(&mut self, width: u32, height: u32) {
        self.palette_size = Some((f64::from(width), f64::from(height)));
    }

    pub fn needs_palette(&self) -> bool {
        self.palette_size.is_none()
    }

    /// What to draw. `single_piece` is the page in one piece, for `--seams`, drawn
    /// where it says instead of the chunks.
    pub fn draws(&self, flat_hexes: &[FlatHex], single_piece: Option<MetreRect>) -> Vec<Draw> {
        scene::draw_list(&scene::Frame {
            window_height: self.window_height,
            view: self.view.as_ref(),
            chunks: &self.shown.chunks(),
            single_piece,
            sharp_is_current: self
                .view
                .as_ref()
                .is_some_and(|view| self.sharpening.is_shown_for(view)),
            flat_hexes,
            palette_size: self.palette_size,
            palette_width: self.palette_width(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunks::touching;
    use crate::scene::Slot;

    /// 600 m by 400 m, a little west of the origin and north of it.
    fn extent() -> MetreRect {
        MetreRect {
            west: -50.0,
            south: 0.0,
            east: 550.0,
            north: 400.0,
        }
    }

    /// The pieces of the page, whatever is drawn in them.
    fn pieces() -> BTreeSet<Piece> {
        touching(extent())
    }

    /// A page of this revision with nothing changed.
    fn arrive(screen: &mut Screen, revision: u64) -> Option<PageChange> {
        screen.page_arrived(revision, extent(), pieces(), &[])
    }

    fn screen() -> Screen {
        Screen::new(1440.0, 900.0, 2.0)
    }

    #[test]
    fn the_strip_is_220_logical_pixels_and_the_map_area_is_the_rest() {
        let screen = screen();
        assert_eq!(screen.palette_width(), 440.0);
        let area = screen.map_area();
        assert_eq!((area.left, area.width, area.height), (440.0, 1000.0, 900.0));
        assert_eq!(
            screen.region_at(100.0, 60.0),
            Region::Palette { logical_y: 30.0 }
        );
        assert_eq!(screen.region_at(440.0, 60.0), Region::Map);
    }

    #[test]
    fn only_the_first_blueprint_fits_the_page() {
        let mut screen = screen();
        assert!(screen.view.is_none());
        screen.panned_by_pixels(10.0, 10.0);
        assert!(
            screen.view.is_none(),
            "no view to move before the first blueprint"
        );
        arrive(&mut screen, 0);
        let fitted = *screen.view.as_ref().unwrap();
        screen.wheeled(900.0, 450.0, 3.0);
        let zoomed = *screen.view.as_ref().unwrap();
        assert!(zoomed.pixels_per_metre() > fitted.pixels_per_metre());
        arrive(&mut screen, 1);
        assert_eq!(
            screen.view.as_ref().unwrap().pixels_per_metre(),
            zoomed.pixels_per_metre()
        );
    }

    #[test]
    fn a_page_that_grows_at_an_edge_does_not_move_the_map_on_the_screen() {
        let mut screen = screen();
        arrive(&mut screen, 0);
        let point_before = screen.metres_at(900.0, 450.0).unwrap();
        let scale = screen.view.as_ref().unwrap().pixels_per_metre();
        // one more tile to the west and the north: the viewBox starts further out and is bigger
        let grown = MetreRect {
            west: -70.0,
            south: 0.0,
            east: 550.0,
            north: 420.0,
        };
        screen.page_arrived(1, grown, touching(grown), &[]);
        assert_eq!(screen.metres_at(900.0, 450.0).unwrap(), point_before);
        assert_eq!(screen.view.as_ref().unwrap().pixels_per_metre(), scale);
    }

    #[test]
    fn a_wheel_zooms_about_the_pointer_and_a_pinch_too() {
        let mut screen = screen();
        arrive(&mut screen, 0);
        let before = screen.metres_at(700.0, 300.0).unwrap();
        screen.wheeled(700.0, 300.0, 2.0);
        let after = screen.metres_at(700.0, 300.0).unwrap();
        assert!((before.0 - after.0).abs() < 1e-9 && (before.1 - after.1).abs() < 1e-9);
        let scale = screen.view.as_ref().unwrap().pixels_per_metre();
        screen.pinched(700.0, 300.0, 0.1);
        let pinched = screen.view.as_ref().unwrap().pixels_per_metre();
        assert!((pinched / scale - 1.1).abs() < 1e-9);
        screen.wheeled(700.0, 300.0, -1.0);
        assert!(screen.view.as_ref().unwrap().pixels_per_metre() < pinched);
    }

    #[test]
    fn before_a_page_only_the_palette_is_drawn_and_after_its_chunks_the_chunks_come_first() {
        let mut screen = screen();
        screen.palette_drawn(440, 1000);
        let before = screen.draws(&[], None);
        assert!(matches!(
            before.last(),
            Some(Draw::Quad {
                slot: Slot::Palette,
                ..
            })
        ));
        assert_eq!(before.len(), 2);
        arrive(&mut screen, 0);
        assert_eq!(
            screen.draws(&[], None).len(),
            2,
            "a frame has no chunk drawn yet"
        );
        let key = Piece::new(0, -1);
        assert!(screen.chunk_arrived(key));
        let after = screen.draws(&[], None);
        assert!(matches!(after[0], Draw::Chunk { key: shown, .. } if shown == key));
    }

    #[test]
    fn a_close_picture_of_an_older_drawing_is_not_shown() {
        let mut screen = screen();
        arrive(&mut screen, 0);
        screen.wheeled(900.0, 450.0, 40.0);
        let view = *screen.view.as_ref().unwrap();
        screen.poll_sharpening(Duration::from_secs(1));
        let Next::Ask(asked) = screen.poll_sharpening(Duration::from_secs(2)) else {
            panic!("a close view asks for a close picture");
        };
        assert_eq!(asked, view);
        arrive(&mut screen, 1);
        screen.sharpened(0, &view);
        assert!(!sharp_is_drawn(&screen));
    }

    fn sharp_is_drawn(screen: &Screen) -> bool {
        screen.draws(&[], None).iter().any(|draw| {
            matches!(
                draw,
                Draw::Quad {
                    slot: Slot::Sharp,
                    ..
                }
            )
        })
    }

    /// A close view of the middle of the page, with its picture shown.
    fn close_and_shown(screen: &mut Screen) -> View {
        arrive(screen, 0);
        screen.wheeled(900.0, 450.0, 40.0);
        let view = *screen.view.as_ref().unwrap();
        screen.poll_sharpening(Duration::from_secs(1));
        screen.poll_sharpening(Duration::from_secs(2));
        screen.sharpened(0, &view);
        assert!(sharp_is_drawn(screen));
        view
    }

    #[test]
    fn a_page_that_changes_ground_the_close_picture_shows_drops_it() {
        let mut screen = screen();
        let view = close_and_shown(&mut screen);
        let (east, north) = view.visible().centre();
        let under = Piece::at(east, north);
        let change = screen
            .page_arrived(1, extent(), pieces(), &[under])
            .unwrap();
        assert!(change.sharp_dropped);
        assert!(!sharp_is_drawn(&screen));
        // the picture of the same view that comes back for the new page is shown
        screen.sharpened(1, &view);
        assert!(sharp_is_drawn(&screen));
    }

    #[test]
    fn a_page_that_changes_ground_elsewhere_keeps_the_close_picture() {
        let mut screen = screen();
        close_and_shown(&mut screen);
        let far = Piece::at(-40.0, 10.0);
        let change = screen.page_arrived(1, extent(), pieces(), &[far]).unwrap();
        assert!(!change.sharp_dropped);
        assert!(sharp_is_drawn(&screen));
    }

    #[test]
    fn a_chunk_dropped_from_the_page_is_listed() {
        let mut screen = screen();
        arrive(&mut screen, 0);
        let gone = Piece::new(-1, -1);
        assert!(screen.chunk_arrived(gone));
        let mut fewer = pieces();
        fewer.remove(&gone);
        let change = screen.page_arrived(1, extent(), fewer, &[]).unwrap();
        assert_eq!(change.dropped, [gone]);
    }

    #[test]
    fn changing_the_scale_asks_for_the_palette_again() {
        let mut screen = screen();
        screen.palette_drawn(440, 1000);
        assert!(!screen.needs_palette());
        screen.resized(1440.0, 900.0, 2.0);
        assert!(!screen.needs_palette());
        screen.resized(720.0, 450.0, 1.0);
        assert!(screen.needs_palette());
    }
}
