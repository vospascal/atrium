//! `--seams`: what drawing the page in chunks costs against drawing it in one
//! piece, and where. The one piece is the generator's whole drawing of the map
//! (`map_svg`), which the app never draws from: it is here only to be the
//! reference the chunks and their detail are measured against.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use atrium_tiles::{Layout, Piece, TileMap, View as DrawingView};

use crate::chunks::{ground, ground_with, CHUNK_PIXELS, GUTTER, PICTURE_PIXELS, PIXELS_PER_METRE};
use crate::detail;
use crate::geometry::MetreRect;
use crate::image::Image;
use crate::offscreen;
use crate::page_frame::PageFrame;
use crate::rasterise::{self, Tree};
use crate::renderer::Renderer;
use crate::requests::PictureRequest;
use crate::scene::{FlatHex, Slot, BACKGROUND};
use crate::screen::Screen;

/// How close to the border of two chunks, in screen pixels, a pixel counts as on it.
const BORDER_BAND: f64 = 2.0;

/// How far from the edge of a chunk's picture, in pixels, what the rasteriser does at the
/// edge of a picture reaches: measured, the blur's missing neighbours (3 standard deviations of
/// 2 pixels), see `README.md`.
const EDGE_BAND: u32 = 6;

/// Level 0 of each chunk of the page, as the picture has them.
pub type Pictures = BTreeMap<Piece, Image>;

/// Level 0 of the detail of each chunk that has some, with its level (`detail.rs`).
pub type Details = BTreeMap<Piece, (u32, Image)>;

/// The generator's whole drawing of a map, read.
struct WholePage {
    tree: Tree,
    frame: PageFrame,
}

impl WholePage {
    fn lay_out(map: &TileMap, seed: u64) -> Result<WholePage, String> {
        let layout = Layout::new(map, seed);
        let svg = layout.map_svg(DrawingView::Top);
        // the pieces' drawing leaves the trees out (they stand: `trees.rs`) and the whole
        // drawing keeps them, so the crowns are taken out of the whole one; it is trusted
        // only if what is taken out is exactly the trees the pieces say there are
        let pieces = layout.pieces();
        let standing: usize = pieces
            .fingerprints()
            .map(|(piece, _)| pieces.trees(piece).len())
            .sum();
        let (svg, crowns) = without_crowns(&svg);
        if crowns != standing {
            return Err(format!(
                "--seams cannot tell the crowns in the whole drawing from the rest: it has {crowns} circles that look like crowns and the pieces have {standing} trees"
            ));
        }
        Ok(WholePage {
            frame: PageFrame::from_svg(&svg)?,
            tree: rasterise::parse(&svg)?,
        })
    }

    /// The ground the drawing covers: it draws nothing beyond it, where a piece
    /// goes on drawing up to its margin.
    fn page(&self) -> MetreRect {
        self.frame.metres()
    }

    /// The ground of `region` as a picture of `width` by `height` pixels at
    /// `pixels_per_metre`. The whole drawing has its own paper.
    fn draw(
        &self,
        region: MetreRect,
        pixels_per_metre: f64,
        width: u32,
        height: u32,
    ) -> Result<Image, String> {
        rasterise::draw(
            &self.tree,
            self.frame.region_transform(region, pixels_per_metre),
            width,
            height,
            None,
        )
    }
}

/// The generator's top view draws a crown as a `<circle>` of a fill and an
/// outline with `fill-opacity="0.85"` and `stroke-width="0.25"` (`svg/tree.rs`) and
/// nothing else is drawn with that pair. `svg` without them, and how many there were.
fn without_crowns(svg: &str) -> (String, usize) {
    const OPACITY: &str = "fill-opacity=\"0.85\"";
    const WIDTH: &str = "stroke-width=\"0.25\"";
    let mut kept = String::with_capacity(svg.len());
    let (mut rest, mut crowns) = (svg, 0);
    while let Some(start) = rest.find("<circle") {
        let Some(length) = rest[start..].find("/>").map(|end| end + 2) else {
            break;
        };
        let element = &rest[start..start + length];
        kept.push_str(&rest[..start]);
        if element.contains(OPACITY) && element.contains(WIDTH) {
            crowns += 1;
        } else {
            kept.push_str(element);
        }
        rest = &rest[start + length..];
    }
    kept.push_str(rest);
    (kept, crowns)
}

/// What the report is made from.
pub struct Inputs<'a> {
    pub renderer: &'a mut Renderer,
    pub screen: &'a mut Screen,
    pub pictures: &'a Pictures,
    pub details: &'a Details,
    pub map: &'a TileMap,
    pub seed: u64,
    /// The frame as drawn from the chunks.
    pub chunked: &'a Image,
    pub request: &'a PictureRequest,
    pub flat_hexes: &'a [FlatHex],
}

/// Prints the chunks of the page against the page drawn in one piece: first
/// the pixels of the chunks, then the whole frame by the same renderer, then
/// the detail of the chunks, if the view is close enough to have any.
pub fn report(inputs: Inputs) -> Result<(), String> {
    let Inputs {
        renderer,
        screen,
        pictures,
        details,
        map,
        seed,
        chunked,
        request,
        flat_hexes,
    } = inputs;
    let started = Instant::now();
    let whole = WholePage::lay_out(map, seed)?;
    eprintln!(
        "seams: the whole drawing laid out and read in {:?}",
        started.elapsed()
    );

    let pieces: BTreeSet<Piece> = pictures.keys().copied().collect();
    let bounds = |side: fn(&Piece) -> i32| {
        let sides = pieces.iter().map(side);
        sides.clone().min().zip(sides.max())
    };
    let (Some((first_row, last_row)), Some((first_column, last_column))) =
        (bounds(|piece| piece.row()), bounds(|piece| piece.column()))
    else {
        return Err("--seams has no page".into());
    };
    let (north_west, south_east) = (
        ground(Piece::new(first_column, first_row)),
        ground(Piece::new(last_column, last_row)),
    );
    let all = MetreRect {
        west: north_west.west,
        north: north_west.north,
        east: south_east.east,
        south: south_east.south,
    };
    // the whole drawing has paper only over its own page; the window clears to the same colour everywhere else
    let one_piece = whole
        .draw(
            all,
            PIXELS_PER_METRE,
            (all.width() * PIXELS_PER_METRE) as u32,
            (all.height() * PIXELS_PER_METRE) as u32,
        )?
        .flattened(BACKGROUND);

    // the drawing itself first: a chunk's own pixels against the same ground in one piece
    let (mut drawing_worst, mut drawing_pixels, mut over_four) = (0, 0u64, 0u64);
    let (mut at_border, mut inside_border, mut counted) = (0u64, 0u64, 0u64);
    let mut worst_at = (Piece::new(0, 0), 0u32, 0u32);
    let page = whole.page();
    // whether the middle of the pixel at `x`, `y` of a picture whose top left is `margin` pixels
    // before the chunk's corner is on the whole drawing's page
    let on_page = |piece: &Piece, x: u32, y: u32, margin: u32| {
        let square = ground(*piece);
        let east = square.west + (f64::from(x) + 0.5 - f64::from(margin)) / PIXELS_PER_METRE;
        let north = square.north - (f64::from(y) + 0.5 - f64::from(margin)) / PIXELS_PER_METRE;
        east > page.west && east < page.east && north > page.south && north < page.north
    };
    for (piece, held) in pictures {
        let inside = held
            .cropped(GUTTER, GUTTER, CHUNK_PIXELS, CHUNK_PIXELS)
            .flattened(BACKGROUND);
        let reference = one_piece.cropped(
            (piece.column() - first_column) as u32 * CHUNK_PIXELS,
            (piece.row() - first_row) as u32 * CHUNK_PIXELS,
            CHUNK_PIXELS,
            CHUNK_PIXELS,
        );
        for (at, (one, other)) in inside
            .pixels
            .chunks(4)
            .zip(reference.pixels.chunks(4))
            .enumerate()
        {
            let (x, y) = (at as u32 % CHUNK_PIXELS, at as u32 / CHUNK_PIXELS);
            if !on_page(piece, x, y, 0) {
                continue;
            }
            counted += 1;
            let here = one
                .iter()
                .zip(other)
                .map(|(a, b)| a.abs_diff(*b))
                .max()
                .unwrap_or(0);
            drawing_pixels += u64::from(here > 0);
            if here > 4 {
                over_four += 1;
                let edge = |at: u32| !(4..CHUNK_PIXELS - 4).contains(&at);
                if edge(x) || edge(y) {
                    at_border += 1;
                } else {
                    inside_border += 1;
                }
            }
            if here > drawing_worst {
                drawing_worst = here;
                worst_at = (*piece, at as u32 % CHUNK_PIXELS, at as u32 / CHUNK_PIXELS);
            }
        }
    }
    eprintln!(
        "seams: the pixels of the chunks against the page drawn in one piece: at most {drawing_worst} of 255 (in chunk column {}, row {} at {}, {}), {drawing_pixels} of {} pixels on the page differ at all, {over_four} by more than 4 ({at_border} within 4 px of a chunk border, {inside_border} further in)",
        worst_at.0.column(),
        worst_at.0.row(),
        worst_at.1,
        worst_at.2,
        counted
    );

    // the gutters: a chunk's 16 pixels of its neighbours' ground against the same ground in one
    // piece, for the chunks that have neighbours all round; a stroke along a cut edge would show here
    let (mut gutter_worst, mut gutter_over_four, mut gutter_pixels, mut gutter_chunks) =
        (0u8, 0u64, 0u64, 0u64);
    let mut gutter_worst_at = (Piece::new(0, 0), 0u32, 0u32);
    // within EDGE_BAND pixels of the picture's edge the rasteriser's own edge shows: a blur has
    // nothing beyond the edge to blur with, and a shape just outside leaks a row; counted apart
    let (mut edge_over_four, mut edge_worst) = (0u64, 0u8);
    let near_edge = |at: u32| !(EDGE_BAND..PICTURE_PIXELS - EDGE_BAND).contains(&at);
    for (piece, held) in pictures {
        let (column, row) = (piece.column() - first_column, piece.row() - first_row);
        if column == 0 || row == 0 || piece.column() == last_column || piece.row() == last_row {
            continue;
        }
        gutter_chunks += 1;
        let reference = one_piece.cropped(
            column as u32 * CHUNK_PIXELS - GUTTER,
            row as u32 * CHUNK_PIXELS - GUTTER,
            PICTURE_PIXELS,
            PICTURE_PIXELS,
        );
        let held = held.flattened(BACKGROUND);
        for (at, (one, other)) in held
            .pixels
            .chunks(4)
            .zip(reference.pixels.chunks(4))
            .enumerate()
        {
            let (x, y) = (at as u32 % PICTURE_PIXELS, at as u32 / PICTURE_PIXELS);
            let in_gutter = |at: u32| !(GUTTER..GUTTER + CHUNK_PIXELS).contains(&at);
            if !(in_gutter(x) || in_gutter(y)) || !on_page(piece, x, y, GUTTER) {
                continue;
            }
            gutter_pixels += 1;
            let here = one
                .iter()
                .zip(other)
                .map(|(a, b)| a.abs_diff(*b))
                .max()
                .unwrap_or(0);
            if near_edge(x) || near_edge(y) {
                edge_over_four += u64::from(here > 4);
                edge_worst = edge_worst.max(here);
                continue;
            }
            gutter_over_four += u64::from(here > 4);
            if here > gutter_worst {
                gutter_worst = here;
                gutter_worst_at = (*piece, x, y);
            }
        }
    }
    eprintln!(
        "seams: the gutters of {gutter_chunks} chunks against the page in one piece: at most {gutter_worst} of 255 (chunk column {}, row {} at {}, {} of its picture), {gutter_over_four} of {gutter_pixels} pixels by more than 4; within {EDGE_BAND} px of the picture's edge: {edge_over_four} by more than 4, at most {edge_worst}",
        gutter_worst_at.0.column(),
        gutter_worst_at.0.row(),
        gutter_worst_at.1,
        gutter_worst_at.2
    );

    // then the frame: the same renderer, the same view
    renderer.set_image(Slot::SinglePiece, &one_piece.with_levels(usize::MAX));
    let single = offscreen::draw_to_image(
        renderer,
        request.width,
        request.height,
        &screen.draws(flat_hexes, &[], &[], Some(all)),
    )?;
    // where the chunks' borders are on the screen: the lines the chunks have for edges, which in
    // the top view, the one this is for, are straight across and up
    let (mut vertical, mut horizontal) = (Vec::new(), Vec::new());
    for corners in screen.chunk_outlines() {
        vertical.extend(corners.iter().map(|corner| corner.0));
        horizontal.extend(corners.iter().map(|corner| corner.1));
    }
    let near = |lines: &[f64], at: u32| {
        lines
            .iter()
            .any(|line| (line - (f64::from(at) + 0.5)).abs() <= BORDER_BAND)
    };
    let (largest, pixels) = chunked.difference(&single);
    let (mut over_four, mut worst, mut worst_at) = (0u64, 0u8, (0u32, 0u32));
    let (mut border_worst, mut border_pixels) = (0u8, 0u64);
    for (at, (one, other)) in chunked
        .pixels
        .chunks(4)
        .zip(single.pixels.chunks(4))
        .enumerate()
    {
        let (x, y) = (at as u32 % chunked.width, at as u32 / chunked.width);
        let here = one
            .iter()
            .zip(other)
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap_or(0);
        over_four += u64::from(here > 4);
        if here > worst {
            (worst, worst_at) = (here, (x, y));
        }
        if near(&vertical, x) || near(&horizontal, y) {
            border_worst = border_worst.max(here);
            border_pixels += 1;
        }
    }
    eprintln!(
        "seams: the frame of chunks against the frame of the page in one piece: at most {largest} of 255, {pixels} of {} pixels differ at all, {over_four} by more than 4; the largest is at {}, {}",
        u64::from(chunked.width) * u64::from(chunked.height),
        worst_at.0,
        worst_at.1
    );
    eprintln!(
        "seams: within {BORDER_BAND} px of a chunk border ({border_pixels} pixels) at most {border_worst} of 255"
    );

    // and the detail of the chunks in view, from the pieces, against the whole drawing at the same scale
    for (piece, (level, held)) in details {
        let (pixels_per_metre, side) = (
            detail::pixels_per_metre(*level),
            detail::picture_pixels(*level),
        );
        let region = ground_with(*piece, GUTTER);
        let reference = whole
            .draw(region, pixels_per_metre, side, side)?
            .flattened(BACKGROUND);
        let held = held.flattened(BACKGROUND);
        // the rasteriser's own edge reaches as many pixels as it scales
        let band = (f64::from(EDGE_BAND) * pixels_per_metre / PIXELS_PER_METRE).ceil() as u32;
        let (mut worst, mut over_four, mut counted) = (0u8, 0u64, 0u64);
        let (mut edge_worst, mut edge_over_four) = (0u8, 0u64);
        for (at, (one, other)) in held
            .pixels
            .chunks(4)
            .zip(reference.pixels.chunks(4))
            .enumerate()
        {
            let (x, y) = (at as u32 % side, at as u32 / side);
            let east = region.west + (f64::from(x) + 0.5) / pixels_per_metre;
            let north = region.north - (f64::from(y) + 0.5) / pixels_per_metre;
            if !(east > page.west && east < page.east && north > page.south && north < page.north) {
                continue;
            }
            counted += 1;
            let here = one
                .iter()
                .zip(other)
                .map(|(a, b)| a.abs_diff(*b))
                .max()
                .unwrap_or(0);
            if !(band..side - band).contains(&x) || !(band..side - band).contains(&y) {
                edge_worst = edge_worst.max(here);
                edge_over_four += u64::from(here > 4);
            } else {
                worst = worst.max(here);
                over_four += u64::from(here > 4);
            }
        }
        eprintln!(
            "seams: the detail of chunk column {}, row {} at {level} against the whole drawing at the same scale: at most {worst} of 255 and {over_four} of {counted} pixels by more than 4; within {band} px of the picture's edge at most {edge_worst}, {edge_over_four} by more than 4",
            piece.column(),
            piece.row()
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::{started_map, started_pieces, SEED};

    #[test]
    fn crowns_are_taken_out_and_counted_and_the_rest_is_left_as_it_was() {
        let crown = r##"<circle cx="1" cy="-2" r="2.5" fill="#5f7a3a" fill-opacity="0.85" stroke="#3f5526" stroke-width="0.25"/>"##;
        let other = r##"<circle cx="3" cy="4" r="1" fill="#000000" stroke-width="0.25"/>"##;
        let text = format!("<g>{crown}\n{other}{crown}</g>");
        let (kept, crowns) = without_crowns(&text);
        assert_eq!(crowns, 2);
        assert_eq!(kept, format!("<g>\n{other}</g>"));
        assert_eq!(without_crowns("<g/>"), ("<g/>".to_string(), 0));
    }

    /// The test that makes `--seams` honest: what is taken out of the generator's whole
    /// drawing is as many circles as the pieces say there are trees.
    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn the_crowns_of_the_whole_drawing_are_as_many_as_the_trees_of_the_pieces() {
        let svg = Layout::new(started_map(), SEED).map_svg(DrawingView::Top);
        let (kept, crowns) = without_crowns(&svg);
        let pieces = started_pieces();
        let standing: usize = pieces
            .fingerprints()
            .map(|(piece, _)| pieces.trees(piece).len())
            .sum();
        assert!(standing > 50);
        assert_eq!(crowns, standing);
        assert!(kept.len() < svg.len());
    }
}
