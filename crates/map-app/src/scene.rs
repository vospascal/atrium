//! What a frame shows, as a list of things to draw, in order, in physical
//! pixels. Deciding this is arithmetic; the renderer only carries it out, so
//! what is on screen (and in which order) is tested without a GPU.
//!
//! The ground is drawn through the camera (`camera.rs`): a chunk is a polygon of
//! ground whose corners are put on the screen one by one, each with how deep it
//! is, so that the GPU's perspective is the camera's.

use crate::camera::Camera;
use crate::chunks::{self, INNER_UV};
use crate::geometry::{MetreRect, PixelRect};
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
    Palette,
}

/// A picture that can be put on the ground.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    Slot(Slot),
    /// A chunk's picture, with its gutter left out.
    Chunk(Piece),
    /// The picture of a chunk's detail (`detail.rs`), the same part of it.
    Detail(Piece),
}

/// A chunk of the page that is shown, and whether it has a picture of its own
/// that is sharper than the chunk's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShownChunk {
    pub piece: Piece,
    pub detailed: bool,
}

/// A point of a flat shape on the screen: where it is in the window, how deep in
/// front of the camera (what the GPU's perspective divides by), and, for a
/// picture, which point of it. The depth of a point of the window itself is 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vertex {
    pub position: [f32; 2],
    pub depth: f32,
    pub colour: [u8; 3],
    pub alpha: u8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corner {
    pub position: [f32; 2],
    pub depth: f32,
    pub uv: [f32; 2],
}

#[derive(Debug, Clone, PartialEq)]
pub enum Draw {
    /// A picture stretched over a rectangle of the window.
    Quad { slot: Slot, rect: PixelRect },
    /// A picture on a convex polygon of the ground, given by its corners in order.
    Ground {
        surface: Surface,
        corners: Vec<Corner>,
    },
    /// Flat triangles, three vertices each.
    Triangles(Vec<Vertex>),
}

/// A hexagon of the ground to fill with a colour, more or less see-through.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlatHex {
    pub corners: [(f64, f64); 6],
    pub colour: [u8; 3],
    /// 255 is solid.
    pub alpha: u8,
}

pub struct Frame<'a> {
    pub window_height: f64,
    /// Present once the first blueprint has arrived.
    pub camera: Option<&'a Camera>,
    /// The chunks of the page that are shown, in any order.
    pub chunks: &'a [ShownChunk],
    /// Where the page in one piece is, instead of the chunks, when `--seams`
    /// asks for it.
    pub single_piece: Option<MetreRect>,
    /// Tiles that have changed and that the blueprint does not show yet.
    pub flat_hexes: &'a [FlatHex],
    /// The places a tile can be added, over the ground; the one under the pointer last.
    pub spots: &'a [FlatHex],
    /// The palette's picture size in physical pixels, when there is one.
    pub palette_size: Option<(f64, f64)>,
    /// How wide the strip is in physical pixels.
    pub palette_width: f64,
}

pub fn draw_list(frame: &Frame) -> Vec<Draw> {
    let mut draws = Vec::new();
    if let Some(camera) = frame.camera {
        if let Some(page) = frame.single_piece {
            draws.extend(ground(
                camera,
                Surface::Slot(Slot::SinglePiece),
                page,
                [0.0, 0.0, 1.0, 1.0],
            ));
        } else {
            for chunk in frame.chunks {
                draws.extend(ground(
                    camera,
                    if chunk.detailed {
                        Surface::Detail(chunk.piece)
                    } else {
                        Surface::Chunk(chunk.piece)
                    },
                    chunks::ground(chunk.piece),
                    INNER_UV,
                ));
            }
        }
        for hexes in [frame.flat_hexes, frame.spots] {
            let triangles = triangles(camera, hexes);
            if !triangles.is_empty() {
                draws.push(Draw::Triangles(triangles));
            }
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

/// A square of ground with a picture on it, of which `uv` (left, top, right,
/// bottom, each from 0 to 1) is the square. Each corner is worked out from the
/// ground's own corner, so that two squares that share an edge on the ground
/// share it on the screen to the last bit, and no pixel falls between them.
/// Nothing if none of the square is in front of the camera.
fn ground(camera: &Camera, surface: Surface, square: MetreRect, uv: [f32; 4]) -> Option<Draw> {
    let outline = [
        (square.west, square.north),
        (square.east, square.north),
        (square.east, square.south),
        (square.west, square.south),
    ];
    let corners: Vec<Corner> = camera
        .in_front(&outline)
        .into_iter()
        .map(|(east, north)| {
            let at = camera.project_unclipped(east, north);
            let across = ((east - square.west) / square.width()) as f32;
            let down = ((square.north - north) / square.height()) as f32;
            Corner {
                position: [at.x as f32, at.y as f32],
                depth: at.depth as f32,
                uv: [
                    uv[0] + (uv[2] - uv[0]) * across,
                    uv[1] + (uv[3] - uv[1]) * down,
                ],
            }
        })
        .collect();
    (corners.len() >= 3).then_some(Draw::Ground { surface, corners })
}

/// The hexagons as triangles, fans of four from each one's first corner.
fn triangles(camera: &Camera, hexes: &[FlatHex]) -> Vec<Vertex> {
    let mut triangles = Vec::new();
    for hex in hexes {
        let corners: Vec<Vertex> = camera
            .in_front(&hex.corners)
            .into_iter()
            .map(|(east, north)| {
                let at = camera.project_unclipped(east, north);
                Vertex {
                    position: [at.x as f32, at.y as f32],
                    depth: at.depth as f32,
                    colour: hex.colour,
                    alpha: hex.alpha,
                }
            })
            .collect();
        for third in 1..corners.len().saturating_sub(1) {
            triangles.extend([corners[0], corners[third], corners[third + 1]]);
        }
    }
    triangles
}

fn rectangle(rect: PixelRect, colour: [u8; 3]) -> Vec<Vertex> {
    let (left, top) = (rect.left as f32, rect.top as f32);
    let (right, bottom) = (
        (rect.left + rect.width) as f32,
        (rect.top + rect.height) as f32,
    );
    let corner = |x: f32, y: f32| Vertex {
        position: [x, y],
        depth: 1.0,
        colour,
        alpha: 255,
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
            east: 300.0,
            north: 200.0,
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
    static CHUNKS: std::sync::LazyLock<[ShownChunk; 2]> = std::sync::LazyLock::new(|| {
        [Piece::new(0, -1), Piece::new(1, -1)].map(|piece| ShownChunk {
            piece,
            detailed: false,
        })
    });

    fn camera(tilt: f64, turn: f64) -> Camera {
        Camera::centred(page(), area(), (128.0, 64.0), 300.0, tilt, turn)
    }

    fn frame<'a>(
        camera: Option<&'a Camera>,
        flat: &'a [FlatHex],
        spots: &'a [FlatHex],
    ) -> Frame<'a> {
        Frame {
            window_height: 700.0,
            camera,
            chunks: &*CHUNKS,
            single_piece: None,
            flat_hexes: flat,
            spots,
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
                Draw::Ground {
                    surface: Surface::Slot(slot),
                    ..
                } => Thing::Picture(*slot),
                Draw::Ground { .. } => Thing::Chunk,
                Draw::Triangles(_) => Thing::Flat,
            })
            .collect()
    }

    fn hex_at(east: f64, north: f64, colour: [u8; 3], alpha: u8) -> FlatHex {
        let corners = Place::at(east, north).corners();
        FlatHex {
            corners,
            colour,
            alpha,
        }
    }

    use atrium_tiles::Place;

    fn chunk_corners(draw: &Draw) -> &[Corner] {
        let Draw::Ground { corners, .. } = draw else {
            panic!("a chunk");
        };
        corners
    }

    #[test]
    fn before_the_first_page_there_is_only_the_palette() {
        let draws = draw_list(&frame(None, &[], &[]));
        assert_eq!(things(&draws), [Thing::Flat, Thing::Picture(Slot::Palette)]);
    }

    #[test]
    fn a_chunk_lies_where_the_camera_puts_its_ground_corner_by_corner() {
        for (tilt, turn) in [(0.0, 0.0), (50.0, 0.0), (60.0, 40.0)] {
            let camera = camera(tilt, turn);
            let draws = draw_list(&frame(Some(&camera), &[], &[]));
            let corners = chunk_corners(&draws[0]);
            assert_eq!(corners.len(), 4);
            // north west, north east, south east, south west of the first chunk
            for (corner, (east, north)) in
                corners
                    .iter()
                    .zip([(0.0, 128.0), (128.0, 128.0), (128.0, 0.0), (0.0, 0.0)])
            {
                let at = camera.project(east, north).unwrap();
                assert_eq!(corner.position, [at.x as f32, at.y as f32], "{tilt} {turn}");
                assert_eq!(corner.depth, at.depth as f32);
            }
        }
    }

    #[test]
    fn at_tilt_0_a_chunk_is_a_rectangle_the_size_of_its_metres_at_the_scale() {
        let camera = camera(0.0, 0.0);
        let draws = draw_list(&frame(Some(&camera), &[], &[]));
        let corners = chunk_corners(&draws[0]);
        let scale = camera.pixels_per_metre() as f32;
        assert!((corners[1].position[0] - corners[0].position[0] - 128.0 * scale).abs() < 0.01);
        assert!((corners[2].position[1] - corners[1].position[1] - 128.0 * scale).abs() < 0.01);
        assert_eq!(corners[0].position[1], corners[1].position[1]);
        assert_eq!(corners[0].position[0], corners[3].position[0]);
        // the ground is all as deep as the camera is high
        assert!(corners
            .iter()
            .all(|corner| corner.depth == corners[0].depth));
    }

    #[test]
    fn a_chunks_picture_is_its_inside_the_gutter_left_out() {
        let camera = camera(50.0, 0.0);
        let draws = draw_list(&frame(Some(&camera), &[], &[]));
        let corners = chunk_corners(&draws[0]);
        assert_eq!(corners[0].uv, [INNER_UV[0], INNER_UV[1]]);
        assert_eq!(corners[1].uv, [INNER_UV[2], INNER_UV[1]]);
        assert_eq!(corners[2].uv, [INNER_UV[2], INNER_UV[3]]);
        assert_eq!(corners[3].uv, [INNER_UV[0], INNER_UV[3]]);
    }

    /// Two chunks that touch on the ground touch on the screen, to the last bit
    /// of the numbers the GPU gets, at any angle and zoom, so no pixel falls between them.
    #[test]
    fn chunks_that_share_an_edge_share_it_on_the_screen() {
        let mut camera = camera(50.0, 0.0);
        for (zoom, turn) in [
            (1.0, 0.0),
            (1.37, 20.0),
            (0.61, -50.0),
            (3.3, 33.0),
            (7.77, 90.0),
        ] {
            camera.zoom_by(zoom);
            camera.pan_by_pixels(13.7, -8.3);
            camera.turn_by(turn);
            let draws = draw_list(&frame(Some(&camera), &[], &[]));
            let (west, east) = (chunk_corners(&draws[0]), chunk_corners(&draws[1]));
            // the west chunk's east edge is the east chunk's west edge
            assert_eq!(
                west[1],
                Corner {
                    uv: west[1].uv,
                    ..east[0]
                },
                "zoom {zoom}"
            );
            assert_eq!(
                west[2],
                Corner {
                    uv: west[2].uv,
                    ..east[3]
                },
                "zoom {zoom}"
            );
        }
    }

    #[test]
    fn ground_behind_the_camera_is_cut_off_and_ground_wholly_behind_it_is_not_drawn() {
        let camera = camera(70.0, 0.0);
        // a chunk that straddles the line below the camera is cut to what is in front of it
        let straddling = ground(
            &camera,
            Surface::Chunk(Piece::new(0, 0)),
            MetreRect {
                west: 100.0,
                south: -2000.0,
                east: 230.0,
                north: 120.0,
            },
            [0.0, 0.0, 1.0, 1.0],
        );
        let Some(Draw::Ground { corners, .. }) = straddling else {
            panic!("part of it is in front");
        };
        assert!(corners.len() >= 4);
        assert!(corners.iter().all(|corner| corner.depth > 0.0));
        // and its picture still runs over the ground it has been cut from
        assert!(corners.iter().any(|corner| corner.uv[1] < 1.0));
        let behind = ground(
            &camera,
            Surface::Chunk(Piece::new(0, 0)),
            MetreRect {
                west: 100.0,
                south: -5000.0,
                east: 230.0,
                north: -4000.0,
            },
            [0.0, 0.0, 1.0, 1.0],
        );
        assert!(behind.is_none());
    }

    #[test]
    fn the_page_in_one_piece_is_drawn_instead_of_the_chunks_when_asked_for() {
        let camera = camera(0.0, 0.0);
        let mut single = frame(Some(&camera), &[], &[]);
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
    fn the_flat_hexes_and_then_the_spots_are_over_the_chunks_and_under_the_palette() {
        let camera = camera(0.0, 0.0);
        let pending = hex_at(10.0, -10.0, [1, 2, 3], 255);
        let spot = hex_at(40.0, -10.0, [255, 255, 255], 150);
        let frame = frame(
            Some(&camera),
            std::slice::from_ref(&pending),
            std::slice::from_ref(&spot),
        );
        let draws = draw_list(&frame);
        assert_eq!(
            things(&draws),
            [
                Thing::Chunk,
                Thing::Chunk,
                Thing::Flat,
                Thing::Flat,
                Thing::Flat,
                Thing::Picture(Slot::Palette)
            ]
        );
        let (Draw::Triangles(first), Draw::Triangles(second)) = (&draws[2], &draws[3]) else {
            panic!("flat");
        };
        assert_eq!(first[0].alpha, 255);
        assert_eq!(second[0].alpha, 150);
    }

    #[test]
    fn a_chunk_with_detail_is_drawn_from_its_own_picture() {
        let camera = camera(50.0, 0.0);
        let chunks = [
            ShownChunk {
                piece: CHUNKS[0].piece,
                detailed: true,
            },
            CHUNKS[1],
        ];
        let mut detailed = frame(Some(&camera), &[], &[]);
        detailed.chunks = &chunks;
        let draws = draw_list(&detailed);
        let surfaces: Vec<Surface> = draws
            .iter()
            .filter_map(|draw| match draw {
                Draw::Ground { surface, .. } => Some(*surface),
                _ => None,
            })
            .collect();
        assert_eq!(
            surfaces,
            [
                Surface::Detail(CHUNKS[0].piece),
                Surface::Chunk(CHUNKS[1].piece)
            ]
        );
        // over the same ground and the same part of the picture
        let Draw::Ground { corners, .. } = &draws[0] else {
            panic!("ground");
        };
        assert_eq!(corners[0].uv, [INNER_UV[0], INNER_UV[1]]);
    }

    #[test]
    fn a_hexagon_is_four_triangles_of_its_colour_and_alpha_at_its_corners_on_the_ground() {
        let camera = camera(50.0, 20.0);
        let hex = hex_at(60.0, -60.0, [9, 8, 7], 128);
        let draws = draw_list(&frame(Some(&camera), &[], std::slice::from_ref(&hex)));
        let Draw::Triangles(vertices) = &draws[2] else {
            panic!("the hexagon follows the chunks");
        };
        assert_eq!(vertices.len(), 12);
        assert!(vertices
            .iter()
            .all(|vertex| vertex.colour == [9, 8, 7] && vertex.alpha == 128));
        let first = camera.project(hex.corners[0].0, hex.corners[0].1).unwrap();
        assert_eq!(vertices[0].position, [first.x as f32, first.y as f32]);
        assert_eq!(vertices[0].depth, first.depth as f32);
        let last = camera.project(hex.corners[5].0, hex.corners[5].1).unwrap();
        assert_eq!(vertices[11].position, [last.x as f32, last.y as f32]);
    }

    #[test]
    fn a_hexagon_is_smaller_on_the_screen_the_further_it_is_in_a_tilted_view() {
        let camera = camera(60.0, 0.0);
        let width_of = |north: f64| {
            let hex = hex_at(128.0, north, [0, 0, 0], 255);
            let draws = draw_list(&frame(Some(&camera), std::slice::from_ref(&hex), &[]));
            let Draw::Triangles(vertices) = &draws[2] else {
                panic!("a hexagon");
            };
            let xs = vertices.iter().map(|vertex| vertex.position[0]);
            xs.clone().fold(f32::MIN, f32::max) - xs.fold(f32::MAX, f32::min)
        };
        // the camera is south of the middle, looking north: the ground further north is further away
        assert!(width_of(-100.0) > width_of(-10.0));
        assert!(width_of(-10.0) > width_of(120.0));
    }
}
