//! A piece of the generator's drawing as the picture of a chunk. The piece is
//! an SVG of its own square (its `viewBox` is the square, in the frame every
//! drawing of the top view shares, and it holds no paper), so reading it needs
//! nothing of the map it came from, and drawing it needs only where its ground
//! goes in the picture.

use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use atrium_tiles::{Piece, Pieces};

use crate::chunks::{
    ground_with, transform, CHUNK_PIXELS, GUTTER, LEVELS, PICTURE_PIXELS, PIXELS_PER_METRE,
};
use crate::detail::{self, Want};
use crate::image::Image;
use crate::parallel::in_finishing_order;
use crate::rasterise::{self, Tree};
use crate::water_picture;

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
/// gutter of the neighbours' ground round it, at one pixel to the metre. The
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

/// A chunk's picture and its levels, the picture of where its water is painted if it has water
/// (`water_picture.rs`), and what they cost.
pub struct DrawnChunk {
    pub levels: Vec<Image>,
    pub water: Option<Vec<Image>>,
    pub reading: Duration,
    pub drawing: Duration,
    /// Of `drawing`, what the water's picture took: its two drawings are read and drawn.
    pub water_drawing: Duration,
}

/// The picture of where the water of `piece` is painted for a chunk picture of `level`, and how long it took.
fn draw_water(
    pieces: &Pieces,
    piece: Piece,
    level: u32,
) -> Result<(Option<Vec<Image>>, Duration), String> {
    let started = Instant::now();
    let cover = pieces
        .water(piece)
        .map(|water| water_picture::cover_levels(water, piece, level))
        .transpose()?;
    Ok((cover, started.elapsed()))
}

/// Reads the piece and draws its chunk with its levels.
pub fn draw_chunk(pieces: &Pieces, piece: Piece) -> Result<DrawnChunk, String> {
    let (tree, reading) = read(pieces, piece)?;
    let started = Instant::now();
    let levels = chunk_picture(&tree, piece)?.with_levels(LEVELS);
    let (water, water_drawing) = draw_water(pieces, piece, CHUNK_PIXELS)?;
    Ok(DrawnChunk {
        levels,
        water,
        reading,
        drawing: started.elapsed(),
        water_drawing,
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
            let (water, water_drawing) = draw_water(pieces, want.piece, want.level)?;
            Ok(DrawnChunk {
                levels,
                water,
                reading,
                drawing: started.elapsed(),
                water_drawing,
            })
        },
        |want, drawn| deliver(*want, drawn),
    );
}

/// Draws the chunks of `wanted` on `threads` threads, starting them in the
/// order given, and hands each over as it is done, with what `also` makes of the piece on the same
/// thread: whatever else a chunk needs that is the piece's alone, so that it is not made one chunk
/// after the other by the thread the chunks are handed to. Once `stop` is set no more are started.
pub fn draw_chunks<Also: Send>(
    pieces: &Pieces,
    wanted: &[Piece],
    threads: usize,
    stop: &AtomicBool,
    also: impl Fn(Piece) -> Also + Sync,
    deliver: impl FnMut(Piece, Result<(DrawnChunk, Also), String>),
) {
    let mut deliver = deliver;
    in_finishing_order(
        wanted,
        threads,
        stop,
        |piece| draw_chunk(pieces, *piece).map(|drawn| (drawn, also(*piece))),
        |piece, drawn| deliver(*piece, drawn),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::started_pieces;
    use std::collections::BTreeSet;

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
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
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn a_piece_the_drawing_does_not_have_is_an_error_not_a_blank_chunk() {
        let pieces = started_pieces();
        assert!(draw_chunk(pieces, Piece::new(1000, 1000)).is_err());
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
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
            |piece| piece,
            |piece, drawn| {
                assert_eq!(drawn.map(|(_, also)| also), Ok(piece));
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
