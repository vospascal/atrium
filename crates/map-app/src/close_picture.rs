//! The picture of the ground in view at the screen's own resolution, drawn from
//! the pieces. The chunks have four pixels to the metre; closer than that they
//! are soft, so once the view rests the pieces in it are drawn again at the
//! view's scale (their SVG has no resolution of its own), each into the box of
//! the picture its square covers, side by side on all cores, and the boxes are
//! laid together over the paper.
//!
//! A piece draws everything within 6 m of its square, so a pixel on the border
//! of two pieces is complete in either, and the boxes need no clipping: they
//! are rounded outwards to whole pixels and where two overlap the pixels are
//! the same. The pictures of the pieces are kept for the view they were drawn
//! for, so that after an edit only the pieces whose fingerprint changed are
//! drawn again, and the rest are laid together as they were.

use std::collections::BTreeMap;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use atrium_tiles::{Piece, Pieces};

use crate::chunks::{ground, touching};
use crate::image::Image;
use crate::parallel::in_finishing_order;
use crate::piece_draw::{read, scale as drawing_scale};
use crate::plan::Fingerprints;
use crate::rasterise;
use crate::scene::BACKGROUND;
use crate::view::View;

/// The part of the close picture a piece's square covers, in whole pixels, and
/// where the square's north west corner is in it (in pixels, from the box's top
/// left, which is where the drawing's origin goes).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Footprint {
    pub left: u32,
    pub top: u32,
    pub width: u32,
    pub height: u32,
    pub corner: (f64, f64),
}

/// The size of the close picture of `view`: its area in whole pixels.
pub fn picture_size(view: &View) -> (u32, u32) {
    let area = view.area();
    (area.width.round() as u32, area.height.round() as u32)
}

/// Where `piece`'s square falls in the close picture of `view`, or `None` if
/// it is not in the picture.
pub fn footprint(view: &View, piece: Piece) -> Option<Footprint> {
    let (width, height) = picture_size(view);
    let (visible, scale) = (view.visible(), view.pixels_per_metre());
    let square = ground(piece);
    let (west, north) = (
        (square.west - visible.west) * scale,
        (visible.north - square.north) * scale,
    );
    let (east, south) = (
        (square.east - visible.west) * scale,
        (visible.north - square.south) * scale,
    );
    let clamp = |pixel: f64, most: u32| pixel.clamp(0.0, f64::from(most)) as u32;
    let (left, right) = (clamp(west.floor(), width), clamp(east.ceil(), width));
    let (top, bottom) = (clamp(north.floor(), height), clamp(south.ceil(), height));
    (right > left && bottom > top).then(|| Footprint {
        left,
        top,
        width: right - left,
        height: bottom - top,
        corner: (west - f64::from(left), north - f64::from(top)),
    })
}

/// What making a close picture cost.
#[derive(Debug, Clone, Copy, Default)]
pub struct CloseTimes {
    pub drawn: usize,
    pub reused: usize,
    pub wall: Duration,
}

/// The pictures of pieces drawn for one view, kept with the fingerprint each
/// was drawn from.
#[derive(Default)]
pub struct ClosePictures {
    view: Option<View>,
    kept: BTreeMap<Piece, (u64, Footprint, Image)>,
}

impl ClosePictures {
    /// The close picture of `view` from `pieces`, whose fingerprints are
    /// `fingerprints`, drawn on `threads` threads.
    pub fn draw(
        &mut self,
        pieces: &Pieces,
        fingerprints: &Fingerprints,
        view: &View,
        threads: usize,
    ) -> Result<(Image, CloseTimes), String> {
        let started = Instant::now();
        if self.view != Some(*view) {
            self.kept.clear();
            self.view = Some(*view);
        }
        let wanted: Vec<Piece> = touching(view.visible())
            .into_iter()
            .filter(|piece| fingerprints.contains_key(piece))
            .collect();
        self.kept
            .retain(|piece, (fingerprint, _, _)| fingerprints.get(piece) == Some(fingerprint));
        let missing: Vec<Piece> = wanted
            .iter()
            .filter(|piece| !self.kept.contains_key(piece))
            .copied()
            .collect();
        let mut failure = None;
        let stop = AtomicBool::new(false);
        let pixels_per_metre = view.pixels_per_metre();
        in_finishing_order(
            &missing,
            threads,
            &stop,
            |piece| -> Result<Option<(Footprint, Image)>, String> {
                let Some(footprint) = footprint(view, *piece) else {
                    return Ok(None);
                };
                let (tree, _) = read(pieces, *piece)?;
                let tree_pixels = rasterise::size(&tree).0;
                let image = rasterise::draw(
                    &tree,
                    [
                        drawing_scale(tree_pixels, pixels_per_metre),
                        footprint.corner.0,
                        footprint.corner.1,
                    ],
                    footprint.width,
                    footprint.height,
                    Some(BACKGROUND),
                )?;
                Ok(Some((footprint, image)))
            },
            |piece, drawn| match drawn {
                Ok(Some((footprint, image))) => {
                    self.kept
                        .insert(*piece, (fingerprints[piece], footprint, image));
                }
                Ok(None) => {}
                Err(why) => {
                    failure.get_or_insert(why);
                    stop.store(true, std::sync::atomic::Ordering::Relaxed);
                }
            },
        );
        if let Some(why) = failure {
            return Err(why);
        }
        let (width, height) = picture_size(view);
        let mut picture = Image::filled(width, height, BACKGROUND);
        let mut times = CloseTimes::default();
        for piece in &wanted {
            if let Some((_, footprint, image)) = self.kept.get(piece) {
                picture.put(image, footprint.left, footprint.top);
                if missing.contains(piece) {
                    times.drawn += 1;
                } else {
                    times.reused += 1;
                }
            }
        }
        times.wall = started.elapsed();
        Ok((picture, times))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::{started_map, started_pieces};
    use crate::geometry::{MetreRect, PixelRect};
    use crate::page_frame::PageFrame;

    fn view_of(west: f64, south: f64, east: f64, north: f64, width: f64, height: f64) -> View {
        // the height follows from the width: the area's shape is the caller's to choose, the ground is `west..east`
        let page = MetreRect {
            west: -1000.0,
            south: -1000.0,
            east: 1000.0,
            north: 1000.0,
        };
        let area = PixelRect {
            left: 0.0,
            top: 0.0,
            width,
            height,
        };
        View::centred(
            page,
            area,
            (west + east) / 2.0,
            (south + north) / 2.0,
            east - west,
        )
    }

    #[test]
    fn the_boxes_of_the_pieces_in_view_cover_the_picture_and_stay_inside_it() {
        // 150 m across at 8 px/m: 1200 by 800 pixels, over the corner of four pieces
        let view = view_of(100.0, -50.0, 250.0, 50.0, 1200.0, 800.0);
        let (width, height) = picture_size(&view);
        let mut covered = vec![false; width as usize * height as usize];
        for piece in touching(view.visible()) {
            let Some(footprint) = footprint(&view, piece) else {
                continue;
            };
            assert!(footprint.left + footprint.width <= width);
            assert!(footprint.top + footprint.height <= height);
            for y in footprint.top..footprint.top + footprint.height {
                for x in footprint.left..footprint.left + footprint.width {
                    covered[(y * width + x) as usize] = true;
                }
            }
        }
        assert!(
            covered.iter().all(|pixel| *pixel),
            "no pixel is left to chance"
        );
    }

    #[test]
    fn a_box_starts_on_the_pixel_the_squares_edge_is_in_and_says_how_far_in_the_edge_is() {
        let view = view_of(100.0, -64.0, 200.0, 0.0, 800.0, 512.0);
        // 8 px/m: the piece at column 0 ends at 128 m, 28 m = 224 px from the west edge of the view
        let first = footprint(&view, Piece::new(0, 0)).unwrap();
        assert_eq!((first.left, first.top), (0, 0));
        assert_eq!(first.width, 224);
        // its corner is 100 m west of the view: 800 px to the left of the box
        assert!((first.corner.0 + 800.0).abs() < 1e-6);
        let second = footprint(&view, Piece::new(1, 0)).unwrap();
        assert_eq!(second.left, 224);
        assert!(second.corner.0.abs() < 1e-6);
    }

    #[test]
    fn a_piece_outside_the_picture_has_no_box() {
        let view = view_of(100.0, -50.0, 150.0, 0.0, 400.0, 400.0);
        assert!(footprint(&view, Piece::new(5, 5)).is_none());
        assert!(footprint(&view, Piece::new(-1, 0)).is_none());
    }

    /// The close picture of a piece has to be what the whole drawing shows: the
    /// pieces cut and laid together against the drawing in one piece.
    #[test]
    fn laid_together_the_pieces_are_the_whole_drawing_at_the_views_scale() {
        use atrium_tiles::{Layout, View as DrawingView};
        let map = started_map();
        let pieces = started_pieces();
        let fingerprints: Fingerprints = pieces.fingerprints().collect();
        // 80 m across over the middle of a piece boundary where something is drawn
        let view = view_of(100.0, -230.0, 180.0, -170.0, 640.0, 480.0);
        let mut close = ClosePictures::default();
        let (picture, times) = close.draw(pieces, &fingerprints, &view, 2).unwrap();
        assert!(times.drawn > 0 && times.reused == 0);

        let svg = Layout::new(map, crate::fixtures::SEED).map_svg(DrawingView::Top);
        let frame = PageFrame::from_svg(&svg).unwrap();
        let tree = rasterise::parse(&svg).unwrap();
        let whole = rasterise::draw(
            &tree,
            frame.region_transform(view.visible(), view.pixels_per_metre()),
            640,
            480,
            None,
        )
        .unwrap();
        let (largest, pixels) = picture.difference(&whole);
        // not the same bytes: the pieces hold cut shapes, and the rasteriser's anti-aliasing and
        // pattern phase differ with the numbers it is given. A seam would be far more than this.
        let over_four = picture
            .pixels
            .chunks(4)
            .zip(whole.pixels.chunks(4))
            .filter(|(one, other)| one.iter().zip(*other).any(|(a, b)| a.abs_diff(*b) > 4))
            .count();
        assert!(
            largest <= 40 && over_four * 100 < 640 * 480,
            "largest {largest} of 255, {pixels} pixels differ, {over_four} by more than 4"
        );
    }

    #[test]
    fn a_second_picture_of_the_same_view_draws_nothing_and_a_changed_piece_is_drawn_alone() {
        let pieces = started_pieces();
        let mut fingerprints: Fingerprints = pieces.fingerprints().collect();
        let view = view_of(100.0, -230.0, 180.0, -170.0, 640.0, 480.0);
        let mut close = ClosePictures::default();
        let (first, one) = close.draw(pieces, &fingerprints, &view, 2).unwrap();
        let (again, two) = close.draw(pieces, &fingerprints, &view, 2).unwrap();
        assert_eq!(first, again);
        assert_eq!((two.drawn, two.reused), (0, one.drawn));
        // one piece in view changes
        let changed = *touching(view.visible()).iter().next().unwrap();
        *fingerprints.get_mut(&changed).unwrap() ^= 1;
        let (_, three) = close.draw(pieces, &fingerprints, &view, 2).unwrap();
        assert_eq!(three.drawn, 1);
        assert_eq!(three.reused, one.drawn - 1);
        // another view starts again
        let moved = view_of(101.0, -230.0, 181.0, -170.0, 640.0, 480.0);
        let (_, four) = close.draw(pieces, &fingerprints, &moved, 2).unwrap();
        assert_eq!(four.reused, 0);
    }
}
