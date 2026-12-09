//! A piece of the generator's drawing as the picture of a chunk. The piece is
//! an SVG of its own square (its `viewBox` is the square, in the frame every
//! drawing of the top view shares, and it holds no paper), so reading it needs
//! nothing of the map it came from, and drawing it needs only where its ground
//! goes in the picture.

use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use atrium_tiles::{Piece, Pieces};

use crate::chunks::{ground, ground_with, GUTTER, LEVELS, PICTURE_PIXELS, PIXELS_PER_METRE};
use crate::detail::{self, Want};
use crate::geometry::MetreRect;
use crate::image::Image;
use crate::parallel::in_finishing_order;
use crate::rasterise::{self, Tree};

/// How many times larger than the piece's own drawing a picture at
/// `pixels_per_metre` is, the drawing being `tree_pixels` wide for `Piece::SIDE` metres.
pub fn scale(tree_pixels: f64, pixels_per_metre: f64) -> f64 {
    pixels_per_metre / (tree_pixels / Piece::SIDE)
}

/// The transform that puts the piece's drawing, `tree_pixels` wide for its
/// `Piece::SIDE` metres with its north west corner at the tree's origin, into a
/// picture of `region` (metres) at `pixels_per_metre`: `[scale, shift_x, shift_y]`.
pub fn transform(
    tree_pixels: f64,
    piece: Piece,
    region: MetreRect,
    pixels_per_metre: f64,
) -> [f64; 3] {
    let square = ground(piece);
    [
        scale(tree_pixels, pixels_per_metre),
        (square.west - region.west) * pixels_per_metre,
        (region.north - square.north) * pixels_per_metre,
    ]
}

/// The tree of a piece's drawing, and how long reading it took.
pub fn read(pieces: &Pieces, piece: Piece) -> Result<(Tree, Duration), String> {
    let svg = pieces.svg(piece).ok_or_else(|| {
        format!(
            "the drawing has no piece at column {}, row {}",
            piece.column(),
            piece.row()
        )
    })?;
    let started = Instant::now();
    let tree = rasterise::parse(svg)?;
    Ok((tree, started.elapsed()))
}

/// The picture of a chunk from its piece's tree: the chunk's ground and the
/// gutter of the neighbours' ground round it, at four pixels to the metre. The
/// piece draws 6 m beyond its square and the gutter is 4 m, so the gutter has
/// ground in it and not the edge of the drawing.
pub fn chunk_picture(tree: &Tree, piece: Piece) -> Result<Image, String> {
    rasterise::draw(
        tree,
        transform(
            rasterise::size(tree).0,
            piece,
            ground_with(piece, GUTTER),
            PIXELS_PER_METRE,
        ),
        PICTURE_PIXELS,
        PICTURE_PIXELS,
        None,
    )
}

/// The picture of a chunk's detail (`detail.rs`): the same ground as the
/// chunk's picture, the gutter 4 m, at the level's own scale.
pub fn detail_picture(tree: &Tree, piece: Piece, level: u32) -> Result<Image, String> {
    let side = detail::picture_pixels(level);
    rasterise::draw(
        tree,
        transform(
            rasterise::size(tree).0,
            piece,
            ground_with(piece, GUTTER),
            detail::pixels_per_metre(level),
        ),
        side,
        side,
        None,
    )
}

/// A chunk's picture and its levels, and what they cost.
pub struct DrawnChunk {
    pub levels: Vec<Image>,
    pub reading: Duration,
    pub drawing: Duration,
}

/// Reads the piece and draws its chunk with its levels.
pub fn draw_chunk(pieces: &Pieces, piece: Piece) -> Result<DrawnChunk, String> {
    let (tree, reading) = read(pieces, piece)?;
    let started = Instant::now();
    let levels = chunk_picture(&tree, piece)?.with_levels(LEVELS);
    Ok(DrawnChunk {
        levels,
        reading,
        drawing: started.elapsed(),
    })
}

/// The memory the pictures being drawn side by side may take, so that a view
/// that wants many of the largest does not draw them all at once.
const IN_FLIGHT_BYTES: u64 = 640 << 20;

/// Draws the pictures of `wanted` (`detail.rs`) on `threads` threads, fewer if
/// they are large, starting them in the order given, and hands each over as it
/// is done. Once `stop` is set no more are started.
pub fn draw_details(
    pieces: &Pieces,
    wanted: &[Want],
    threads: usize,
    stop: &AtomicBool,
    mut deliver: impl FnMut(Want, Result<DrawnChunk, String>),
) {
    let heaviest = wanted
        .iter()
        .map(|want| detail::bytes(want.level))
        .max()
        .unwrap_or(1);
    let threads = threads.min(
        usize::try_from(IN_FLIGHT_BYTES / heaviest)
            .unwrap_or(1)
            .max(1),
    );
    in_finishing_order(
        wanted,
        threads,
        stop,
        |want| -> Result<DrawnChunk, String> {
            let (tree, reading) = read(pieces, want.piece)?;
            let started = Instant::now();
            let levels = detail_picture(&tree, want.piece, want.level)?
                .with_levels(detail::mip_levels(want.level));
            Ok(DrawnChunk {
                levels,
                reading,
                drawing: started.elapsed(),
            })
        },
        |want, drawn| deliver(*want, drawn),
    );
}

/// Draws the chunks of `wanted` on `threads` threads, starting them in the
/// order given, and hands each over as it is done. Once `stop` is set no more
/// are started.
pub fn draw_chunks(
    pieces: &Pieces,
    wanted: &[Piece],
    threads: usize,
    stop: &AtomicBool,
    deliver: impl FnMut(Piece, Result<DrawnChunk, String>),
) {
    let mut deliver = deliver;
    in_finishing_order(
        wanted,
        threads,
        stop,
        |piece| draw_chunk(pieces, *piece),
        |piece, drawn| deliver(*piece, drawn),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::started_pieces;
    use std::collections::BTreeSet;

    #[test]
    fn the_transform_puts_the_squares_corner_where_the_region_says() {
        let piece = Piece::new(2, -1);
        let square = ground(piece);
        // a picture of the square with a 4 m gutter at 4 pixels to the metre: the corner is 16 px in
        let t = transform(512.0, piece, ground_with(piece, GUTTER), 4.0);
        assert_eq!(t, [1.0, 16.0, 16.0]);
        // the same picture at 20 pixels to the metre of just the square: five times the tree, no shift
        let t = transform(512.0, piece, square, 20.0);
        assert_eq!(t, [5.0, 0.0, 0.0]);
        // a region that starts east and south of the corner pulls the drawing up and left
        let region = MetreRect {
            west: square.west + 10.0,
            south: square.south,
            east: square.east,
            north: square.north - 5.0,
        };
        assert_eq!(transform(512.0, piece, region, 2.0), [0.5, -20.0, -10.0]);
    }

    #[test]
    fn a_chunk_is_the_pieces_picture_with_a_gutter_and_every_level() {
        let pieces = started_pieces();
        let (piece, _) = pieces
            .fingerprints()
            .find(|(piece, _)| pieces.svg(*piece).is_some_and(|svg| svg.len() > 20_000))
            .expect("a piece with something in it");
        let drawn = draw_chunk(pieces, piece).unwrap();
        assert_eq!(drawn.levels.len(), LEVELS);
        assert_eq!(
            (drawn.levels[0].width, drawn.levels[0].height),
            (PICTURE_PIXELS, PICTURE_PIXELS)
        );
        assert!(
            drawn.levels[0].pixels.chunks(4).any(|pixel| pixel[3] > 0),
            "something is drawn"
        );
    }

    #[test]
    fn a_piece_the_drawing_does_not_have_is_an_error_not_a_blank_chunk() {
        let pieces = started_pieces();
        assert!(draw_chunk(pieces, Piece::new(1000, 1000)).is_err());
    }

    #[test]
    fn every_chunk_asked_for_is_delivered_once_whatever_the_threads() {
        let pieces = started_pieces();
        let wanted: Vec<Piece> = pieces
            .fingerprints()
            .map(|(piece, _)| piece)
            .take(6)
            .collect();
        let mut got = BTreeSet::new();
        draw_chunks(
            pieces,
            &wanted,
            3,
            &AtomicBool::new(false),
            |piece, drawn| {
                assert!(drawn.is_ok());
                assert!(got.insert(piece), "once");
            },
        );
        assert_eq!(got.into_iter().collect::<Vec<_>>(), {
            let mut sorted = wanted.clone();
            sorted.sort();
            sorted
        });
    }
}
