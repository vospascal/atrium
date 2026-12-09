//! What a frame shows, as a list of things to draw, in order, in physical
//! pixels. Deciding this is arithmetic; the renderer only carries it out, so
//! what is on screen (and in which order) is tested without a GPU.

use crate::chunks;
use crate::geometry::{MetreRect, PixelRect};
use crate::view::View;
use atrium_tiles::Piece;

/// The colour of the window and of a place with no tile.
pub const BACKGROUND: [u8; 3] = [0xf4, 0xf1, 0xea];

/// The strip behind the palette's rows.
const PALETTE_BACKING: [u8; 3] = [0xe9, 0xe5, 0xda];

/// The pictures the renderer holds, by what they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    /// The page drawn in one piece, which only `--seams` shows, to compare the
    /// chunks with.
    SinglePiece,
    /// The part of the drawing the view shows, drawn at the screen's resolution.
    Sharp,
    Palette,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vertex {
    pub position: [f32; 2],
    pub colour: [u8; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub enum Draw {
    /// A picture stretched over a rectangle.
    Quad { slot: Slot, rect: PixelRect },
    /// A chunk's picture, with its gutter left out, over a rectangle.
    Chunk { key: Piece, rect: PixelRect },
    /// Flat triangles, three vertices each.
    Triangles(Vec<Vertex>),
}

/// A hexagon to fill with a colour: a tile that has changed and that the
/// blueprint does not show yet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlatHex {
    pub corners: [(f64, f64); 6],
    pub colour: [u8; 3],
}

pub struct Frame<'a> {
    pub window_height: f64,
    /// Present once the first blueprint has arrived.
    pub view: Option<&'a View>,
    /// The chunks of the page that are shown, in any order.
    pub chunks: &'a [Piece],
    /// Where the page in one piece is, instead of the chunks, when `--seams`
    /// asks for it.
    pub single_piece: Option<MetreRect>,
    pub sharp_is_current: bool,
    pub flat_hexes: &'a [FlatHex],
    /// The palette's picture size in physical pixels, when there is one.
    pub palette_size: Option<(f64, f64)>,
    /// How wide the strip is in physical pixels.
    pub palette_width: f64,
}

pub fn draw_list(frame: &Frame) -> Vec<Draw> {
    let mut draws = Vec::new();
    if let Some(view) = frame.view {
        if let Some(page) = frame.single_piece {
            draws.push(Draw::Quad {
                slot: Slot::SinglePiece,
                rect: ground_rect(view, page),
            });
        } else {
            draws.extend(frame.chunks.iter().map(|key| Draw::Chunk {
                key: *key,
                rect: ground_rect(view, chunks::ground(*key)),
            }));
        }
        if frame.sharp_is_current {
            draws.push(Draw::Quad {
                slot: Slot::Sharp,
                rect: view.area(),
            });
        }
        let mut triangles = Vec::new();
        for hex in frame.flat_hexes {
            let corners = hex.corners.map(|(east, north)| {
                let (x, y) = view.pixel_at(east, north);
                Vertex {
                    position: [x as f32, y as f32],
                    colour: hex.colour,
                }
            });
            for third in 1..5 {
                triangles.extend([corners[0], corners[third], corners[third + 1]]);
            }
        }
        if !triangles.is_empty() {
            draws.push(Draw::Triangles(triangles));
        }
    }
    draws.push(Draw::Triangles(rectangle(
        PixelRect {
            left: 0.0,
            top: 0.0,
            width: frame.palette_width,
            height: frame.window_height,
        },
        PALETTE_BACKING,
    )));
    if let Some((width, height)) = frame.palette_size {
        draws.push(Draw::Quad {
            slot: Slot::Palette,
            rect: PixelRect {
                left: 0.0,
                top: 0.0,
                width,
                height,
            },
        });
    }
    draws
}

/// Where the view puts a piece of the ground. The corners are each worked out
/// from the ground's own corner, so that two pieces that share an edge on the
/// ground share it on the screen to the last bit, and no pixel falls between them.
fn ground_rect(view: &View, ground: MetreRect) -> PixelRect {
    let (left, top) = view.pixel_at(ground.west, ground.north);
    let (right, bottom) = view.pixel_at(ground.east, ground.south);
    PixelRect {
        left,
        top,
        width: right - left,
        height: bottom - top,
    }
}

fn rectangle(rect: PixelRect, colour: [u8; 3]) -> Vec<Vertex> {
    let (left, top) = (rect.left as f32, rect.top as f32);
    let (right, bottom) = (
        (rect.left + rect.width) as f32,
        (rect.top + rect.height) as f32,
    );
    let corner = |x: f32, y: f32| Vertex {
        position: [x, y],
        colour,
    };
    vec![
        corner(left, top),
        corner(right, top),
        corner(right, bottom),
        corner(left, top),
        corner(right, bottom),
        corner(left, bottom),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page() -> MetreRect {
        MetreRect {
            west: 0.0,
            south: 0.0,
            east: 100.0,
            north: 60.0,
        }
    }

    fn area() -> PixelRect {
        PixelRect {
            left: 440.0,
            top: 0.0,
            width: 1000.0,
            height: 700.0,
        }
    }

    /// The two chunks east of the origin and north of it: 0..256 m across, 0..128 m up.
    static CHUNKS: std::sync::LazyLock<[Piece; 2]> =
        std::sync::LazyLock::new(|| [Piece::new(0, -1), Piece::new(1, -1)]);

    fn frame<'a>(view: Option<&'a View>, hexes: &'a [FlatHex]) -> Frame<'a> {
        Frame {
            window_height: 700.0,
            view,
            chunks: &*CHUNKS,
            single_piece: None,
            sharp_is_current: false,
            flat_hexes: hexes,
            palette_size: Some((440.0, 700.0)),
            palette_width: 440.0,
        }
    }

    /// What each thing is: a chunk, a slot's picture, or flat triangles.
    #[derive(Debug, PartialEq)]
    enum Thing {
        Chunk,
        Picture(Slot),
        Flat,
    }

    fn things(draws: &[Draw]) -> Vec<Thing> {
        draws
            .iter()
            .map(|draw| match draw {
                Draw::Quad { slot, .. } => Thing::Picture(*slot),
                Draw::Chunk { .. } => Thing::Chunk,
                Draw::Triangles(_) => Thing::Flat,
            })
            .collect()
    }

    #[test]
    fn before_the_first_page_there_is_only_the_palette() {
        let draws = draw_list(&frame(None, &[]));
        assert_eq!(things(&draws), [Thing::Flat, Thing::Picture(Slot::Palette)]);
    }

    #[test]
    fn a_chunk_lies_where_the_view_puts_its_ground() {
        let view = View::fitted(page(), area());
        let draws = draw_list(&frame(Some(&view), &[]));
        let Draw::Chunk { key, rect } = &draws[0] else {
            panic!("the chunks come first");
        };
        assert_eq!(*key, CHUNKS[0]);
        let (left, top) = view.pixel_at(0.0, 128.0);
        assert!((rect.left - left).abs() < 1e-9 && (rect.top - top).abs() < 1e-9);
        assert!((rect.width - 128.0 * view.pixels_per_metre()).abs() < 1e-6);
        assert!((rect.height - 128.0 * view.pixels_per_metre()).abs() < 1e-6);
    }

    /// Two chunks that touch on the ground touch on the screen, to the last bit
    /// of the numbers the GPU gets, at any zoom, so no pixel falls between them.
    #[test]
    fn chunks_that_share_an_edge_share_it_on_the_screen() {
        let mut view = View::fitted(page(), area());
        for zoom in [1.0, 1.37, 0.61, 3.3, 7.77] {
            view.zoom_about(700.0, 300.0, zoom);
            view.pan_by_pixels(13.7, -8.3);
            let draws = draw_list(&frame(Some(&view), &[]));
            let (Draw::Chunk { rect: west, .. }, Draw::Chunk { rect: east, .. }) =
                (&draws[0], &draws[1])
            else {
                panic!("two chunks");
            };
            assert_eq!(
                ((west.left + west.width) as f32),
                east.left as f32,
                "zoom {zoom}"
            );
            assert_eq!(west.top as f32, east.top as f32);
            assert_eq!(
                (west.top + west.height) as f32,
                (east.top + east.height) as f32
            );
        }
    }

    #[test]
    fn the_page_in_one_piece_is_drawn_instead_of_the_chunks_when_asked_for() {
        let view = View::fitted(page(), area());
        let mut single = frame(Some(&view), &[]);
        single.single_piece = Some(page());
        let draws = draw_list(&single);
        assert_eq!(
            things(&draws),
            [
                Thing::Picture(Slot::SinglePiece),
                Thing::Flat,
                Thing::Picture(Slot::Palette)
            ]
        );
    }

    #[test]
    fn the_sharp_picture_is_over_the_chunks_and_under_the_flat_hexes_and_the_palette() {
        let view = View::fitted(page(), area());
        let hex = FlatHex {
            corners: [
                (10.0, 10.0),
                (12.0, 10.0),
                (13.0, 12.0),
                (12.0, 14.0),
                (10.0, 14.0),
                (9.0, 12.0),
            ],
            colour: [1, 2, 3],
        };
        let mut frame = frame(Some(&view), std::slice::from_ref(&hex));
        frame.sharp_is_current = true;
        assert_eq!(
            things(&draw_list(&frame)),
            [
                Thing::Chunk,
                Thing::Chunk,
                Thing::Picture(Slot::Sharp),
                Thing::Flat,
                Thing::Flat,
                Thing::Picture(Slot::Palette)
            ]
        );
    }

    #[test]
    fn a_hexagon_is_four_triangles_of_its_colour_at_the_corners_pixels() {
        let view = View::fitted(page(), area());
        let corners = [
            (10.0, 10.0),
            (12.0, 10.0),
            (13.0, 12.0),
            (12.0, 14.0),
            (10.0, 14.0),
            (9.0, 12.0),
        ];
        let hex = FlatHex {
            corners,
            colour: [9, 8, 7],
        };
        let draws = draw_list(&frame(Some(&view), std::slice::from_ref(&hex)));
        let Draw::Triangles(vertices) = &draws[2] else {
            panic!("the hexagon follows the chunks");
        };
        assert_eq!(vertices.len(), 12);
        assert!(vertices.iter().all(|vertex| vertex.colour == [9, 8, 7]));
        let (x, y) = view.pixel_at(corners[0].0, corners[0].1);
        assert_eq!(vertices[0].position, [x as f32, y as f32]);
        let (x, y) = view.pixel_at(corners[5].0, corners[5].1);
        assert_eq!(vertices[11].position, [x as f32, y as f32]);
    }
}
