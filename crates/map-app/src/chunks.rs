//! The page as chunks fixed to the ground, one for each of the generator's
//! pieces (`atrium_tiles::Piece`, 128 m squares named by whole numbers of them
//! east and south of the origin). A chunk is that square drawn at one pixel
//! to the metre, 128 px, so it covers the same ground for as long as the app
//! runs, whatever the map around it does. A tile added at the edge of the map
//! makes new chunks and moves no old one. That picture is what every chunk of
//! the map holds, however far the camera is from it: it is as sharp as a screen
//! with a few kilometres across it, and a chunk the camera is nearer to is
//! drawn again as sharp as the screen needs (`detail.rs`).
//!
//! Each chunk's picture has a gutter, 4 pixels of the ground around it drawn
//! like the rest (the piece's drawing reaches 6 m beyond its square, so
//! the gutter is real ground), so that the GPU's smoothing across the border of
//! two chunks reads the neighbour's pixels and not a repeat of its own last row,
//! and the smaller levels (down to the third, where the gutter is one pixel) are
//! of the same pixels a picture in one piece would have had.

use std::collections::BTreeSet;

use atrium_tiles::Piece;

use crate::geometry::MetreRect;
use crate::sight::Sight;

/// The page is drawn at this many pixels to the metre for every chunk of the map; the
/// per-chunk detail (`detail.rs`) draws anything closer than that. (The generator writes
/// its pieces at 4 and the whole map at 6.)
pub const PIXELS_PER_METRE: f64 = 1.0;

/// The side of a chunk, not counting its gutter.
pub const CHUNK_PIXELS: u32 = 128;

/// Pixels of the neighbours' ground round a chunk's picture.
pub const GUTTER: u32 = 4;

/// The side of a chunk's picture.
pub const PICTURE_PIXELS: u32 = CHUNK_PIXELS + 2 * GUTTER;

/// What of a chunk's picture is the chunk (left, top, right, bottom, each from 0
/// to 1): its gutter is not, and is only there for the GPU to read across the
/// border of the chunk with a neighbour.
pub const INNER_UV: [f32; 4] = [
    GUTTER as f32 / PICTURE_PIXELS as f32,
    GUTTER as f32 / PICTURE_PIXELS as f32,
    (GUTTER + CHUNK_PIXELS) as f32 / PICTURE_PIXELS as f32,
    (GUTTER + CHUNK_PIXELS) as f32 / PICTURE_PIXELS as f32,
];

/// How many levels a chunk's picture has: the gutter is 4, 2 and 1
/// pixels wide in them, and below that there is no neighbour pixel left to read.
pub const LEVELS: usize = 3;

/// The ground a chunk covers, not counting its gutter.
pub fn ground(piece: Piece) -> MetreRect {
    let (west, north) = piece.corner();
    MetreRect {
        west,
        south: north - Piece::SIDE,
        east: west + Piece::SIDE,
        north,
    }
}

/// The ground a picture of the chunk shows when it has `margin_pixels` more on each side.
pub fn ground_with(piece: Piece, margin_pixels: u32) -> MetreRect {
    let ground = ground(piece);
    let metres = f64::from(margin_pixels) / PIXELS_PER_METRE;
    MetreRect {
        west: ground.west - metres,
        south: ground.south - metres,
        east: ground.east + metres,
        north: ground.north + metres,
    }
}

/// The chunks that have some of the ground in them.
pub fn touching(ground: MetreRect) -> BTreeSet<Piece> {
    let first = |metres: f64| (metres / Piece::SIDE).floor() as i32;
    // a rectangle that ends on a chunk's edge has nothing in the next chunk
    let last = |metres: f64, first: i32| (((metres / Piece::SIDE).ceil() as i32) - 1).max(first);
    let (first_column, first_row) = (first(ground.west), first(-ground.north));
    let (last_column, last_row) = (
        last(ground.east, first_column),
        last(-ground.south, first_row),
    );
    (first_row..=last_row)
        .flat_map(|row| (first_column..=last_column).map(move |column| Piece::new(column, row)))
        .collect()
}

/// The chunks in the order to draw them: those in `sight` first, the nearest to
/// the point it is centred on before the rest, then the others by the same
/// distance. The picture then fills in from where the person is looking.
pub fn nearest_first(keys: impl IntoIterator<Item = Piece>, sight: &Sight) -> Vec<Piece> {
    let (middle_east, middle_north) = sight.centre();
    let mut keys: Vec<(bool, f64, Piece)> = keys
        .into_iter()
        .map(|key| {
            let (east, north) = ground(key).centre();
            let distance = (east - middle_east).hypot(north - middle_north);
            (!sight.sees(ground(key)), distance, key)
        })
        .collect();
    keys.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)));
    keys.into_iter().map(|(_, _, key)| key).collect()
}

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

#[cfg(test)]
mod tests {
    use super::*;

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

    fn key(row: i32, column: i32) -> Piece {
        Piece::new(column, row)
    }

    fn rect(west: f64, south: f64, east: f64, north: f64) -> MetreRect {
        MetreRect {
            west,
            south,
            east,
            north,
        }
    }

    #[test]
    fn a_chunk_is_128_metres_square_and_row_zero_is_the_one_north_of_the_origin_down() {
        let first = ground(key(0, 0));
        assert_eq!((first.west, first.east), (0.0, 128.0));
        assert_eq!((first.north, first.south), (0.0, -128.0));
        let other = ground(key(-2, 3));
        assert_eq!((other.west, other.east), (384.0, 512.0));
        assert_eq!((other.north, other.south), (256.0, 128.0));
    }

    /// The chunk grid is the generator's piece grid, to the metre.
    #[test]
    fn a_chunk_is_where_the_generators_piece_is_and_four_pixels_to_the_metre() {
        for (column, row) in [(0, 0), (3, -2), (-4, 5), (-1, -1)] {
            let piece = Piece::new(column, row);
            let area = ground(piece);
            assert_eq!((area.west, area.north), piece.corner());
            assert_eq!((area.width(), area.height()), (Piece::SIDE, Piece::SIDE));
            // the point just inside the north west corner is in the piece
            assert_eq!(Piece::at(area.west + 0.1, area.north - 0.1), piece);
            assert_eq!(touching(area).into_iter().collect::<Vec<_>>(), [piece]);
        }
        assert_eq!(Piece::SIDE * PIXELS_PER_METRE, f64::from(CHUNK_PIXELS));
    }

    #[test]
    fn the_ground_of_a_chunk_never_changes_with_the_map() {
        // there is no map in it: the same key is the same ground, the whole point
        assert_eq!(ground(key(4, -7)), ground(key(4, -7)));
        assert_eq!(ground(key(4, -7)).west, -896.0);
    }

    #[test]
    fn a_page_touches_the_chunks_that_hold_some_of_its_ground() {
        // the start map's page: about 663 m wide, 428 m tall, north of the origin
        let page = rect(-68.72, -405.43, 594.8, 23.0);
        let chunks = touching(page);
        let columns: BTreeSet<i32> = chunks.iter().map(|chunk| chunk.column()).collect();
        let rows: BTreeSet<i32> = chunks.iter().map(|chunk| chunk.row()).collect();
        assert_eq!(columns.into_iter().collect::<Vec<_>>(), [-1, 0, 1, 2, 3, 4]);
        assert_eq!(rows.into_iter().collect::<Vec<_>>(), [-1, 0, 1, 2, 3]);
        assert_eq!(chunks.len(), 30);
    }

    #[test]
    fn a_rectangle_ending_on_a_chunk_edge_has_nothing_in_the_next_chunk() {
        let chunks = touching(rect(0.0, -128.0, 128.0, 0.0));
        assert_eq!(chunks.into_iter().collect::<Vec<_>>(), [key(0, 0)]);
        let chunks = touching(rect(0.0, -128.0, 128.5, 0.0));
        assert_eq!(chunks.len(), 2);
    }

    #[test]
    fn growing_the_page_adds_chunks_and_keeps_the_others() {
        let page = rect(-68.72, -405.43, 594.8, 23.0);
        let before = touching(page);
        for (name, grown) in [
            (
                "north",
                rect(page.west, page.south, page.east, page.north + 30.0),
            ),
            (
                "west",
                rect(page.west - 30.0, page.south, page.east, page.north),
            ),
            (
                "east",
                rect(page.west, page.south, page.east + 30.0, page.north),
            ),
            (
                "south",
                rect(page.west, page.south - 30.0, page.east, page.north),
            ),
        ] {
            let after = touching(grown);
            assert!(before.is_subset(&after), "{name}: no chunk is lost");
            // and what is new is a row or a column of chunks, not a different layout
            assert!(after.len() <= before.len() + 6, "{name}");
        }
    }

    #[test]
    fn shrinking_the_page_drops_the_chunks_that_no_longer_touch_it() {
        let page = rect(-68.72, -405.43, 594.8, 23.0);
        let smaller = rect(page.west + 140.0, page.south, page.east, page.north);
        let (before, after) = (touching(page), touching(smaller));
        assert!(after.is_subset(&before));
        let dropped: Vec<Piece> = before.difference(&after).copied().collect();
        assert!(dropped.iter().all(|chunk| chunk.column() <= 0));
        assert!(!dropped.is_empty());
    }

    #[test]
    fn the_chunks_shown_come_first_nearest_the_middle_of_the_view_first() {
        let visible = Sight::of_rect(rect(100.0, -128.0, 300.0, 0.0));
        let keys = [
            key(0, 0),
            key(0, 1),
            key(0, 2),
            key(0, 3),
            key(1, 1),
            key(-1, 1),
        ];
        let order = nearest_first(keys, &visible);
        // (0,1) is 128..256 east, 0..-128 north: its middle is the view's, 200, -64
        assert_eq!(order[0], key(0, 1));
        let shown = |chunk: &Piece| {
            let area = ground(*chunk);
            area.west < 300.0 && area.east > 100.0 && area.south < 0.0 && area.north > -128.0
        };
        let first_hidden = order.iter().position(|chunk| !shown(chunk)).unwrap();
        assert!(order[first_hidden..].iter().all(|chunk| !shown(chunk)));
        assert_eq!(order.len(), keys.len());
    }

    #[test]
    fn the_order_is_the_same_for_the_same_chunks_in_any_order() {
        let visible = Sight::of_rect(rect(0.0, -128.0, 128.0, 0.0));
        let keys = [key(0, 0), key(0, 1), key(1, 0), key(1, 1)];
        let mut reversed = keys;
        reversed.reverse();
        assert_eq!(
            nearest_first(keys, &visible),
            nearest_first(reversed, &visible)
        );
    }

    #[test]
    fn the_gutter_is_a_whole_number_of_pixels_at_every_level_that_is_kept() {
        assert_eq!(GUTTER >> (LEVELS - 1), 1);
        assert_eq!(
            PICTURE_PIXELS >> (LEVELS - 1) << (LEVELS - 1),
            PICTURE_PIXELS
        );
        let with_gutter = ground_with(key(0, 0), GUTTER);
        assert_eq!(with_gutter.width(), 136.0);
    }
}
