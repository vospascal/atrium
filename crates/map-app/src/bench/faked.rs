//! A scene made without the generator: the depth, flow and kind of water over a rectangle of
//! ground come from named shapes (`shape.rs`), and everything the shader reads is made from
//! them the way the generator's is made from its pieces.
//!
//! The seam is narrow and the same for both: the water goes through `water_field::WaterGrid`
//! into `WaterField::from_grid`, the code that fills the gaps, blends the sea into the rivers
//! and writes the half floats, so the field is made by the same code whichever it came from; the
//! ground goes through `Ground`; the chunk's picture and the picture of where the water is painted
//! are made at the pixels to the metre a camera near them is given at once (`detail::AT_ONCE`, as
//! the scenes of real tiles are, `tiles.rs`). What is *mine* here, and
//! only here, is the colours (`SAND` ... `water_colour`), which mimic the generator's drawing
//! (its sand, its pasture, its water tint by depth); they are not the generator's.

use std::sync::Arc;

use atrium_tiles::{Heights, Piece, StandingTree, WaterKind};

use crate::bench::shape::Shape;
use crate::bench::staged::Staged;
use crate::chunks::{self, ground_with, GUTTER};
use crate::detail::{self, AT_ONCE};
use crate::geometry::MetreRect;
use crate::ground::Ground;
use crate::image::Image;
use crate::land::Land;
use crate::pipeline::Drawn;
use crate::water_field::{GridWater, WaterField, WaterGrid};

const SAND: [f32; 3] = [232.0, 214.0, 164.0];
const PASTURE: [f32; 3] = [184.0, 192.0, 98.0];
/// Bare rock standing out of the water: a grey a little warm, as the drawing's stones are.
const ROCK: [f32; 3] = [128.0, 124.0, 116.0];
/// The floor of a scene of trees and no shapes: a plain mid grey, so what stands on it is seen alone.
const FLOOR: [f32; 3] = [118.0, 118.0, 116.0];
/// The sea's tint where it is shallow and where it is as deep as the generator's floor goes
/// (`waves::SEA_FLOOR_METRES`), and the same for every other water.
const SEA_SHALLOW: [f32; 3] = [132.0, 176.0, 178.0];
const SEA_DEEP: [f32; 3] = [84.0, 126.0, 138.0];
const FRESH_SHALLOW: [f32; 3] = [140.0, 176.0, 170.0];
const FRESH_DEEP: [f32; 3] = [100.0, 140.0, 140.0];
/// The depth at which the tint is the deep one: the generator's sea floor.
const TINT_DEPTH: f64 = crate::waves::SEA_FLOOR_METRES;
/// The depth over which the water's weight goes from none at the shore to all: a few centimetres, a crisp shore.
const SHORE_DEPTH: f64 = 0.04;

/// The shapes as a source of water.
struct FakedWater<'a> {
    shapes: &'a [Shape],
}

impl FakedWater<'_> {
    /// The deepest water of the shapes at a point, in metres, no deeper than a rock's face is under it, and none
    /// where a rock stands out of it.
    fn at_point(&self, east: f64, north: f64) -> Option<GridWater> {
        let deepest = self
            .shapes
            .iter()
            .filter_map(|shape| shape.water(east, north))
            .max_by(|one, other| one.depth.total_cmp(&other.depth))?;
        match self.rock_face(east, north) {
            None => Some(deepest),
            Some(face) if face >= 0.0 => None,
            Some(face) => Some(GridWater {
                depth: deepest.depth.min(-face as f32),
                ..deepest
            }),
        }
    }

    /// The highest face of the rocks at a point, in metres over high water, if any rock reaches it.
    fn rock_face(&self, east: f64, north: f64) -> Option<f64> {
        self.shapes
            .iter()
            .filter_map(|shape| shape.rock_face(east, north))
            .max_by(f64::total_cmp)
    }

    fn ground(&self, east: f64, north: f64) -> f64 {
        self.shapes
            .iter()
            .map(|shape| shape.ground(east, north))
            .fold(0.0, f64::max)
    }

    /// Whether the land at a point is sand: it is drawn as sand and the wind ripples it.
    fn sandy(&self, east: f64, north: f64) -> bool {
        self.shapes
            .iter()
            .any(|shape| shape.sandy() && shape.ground(east, north) > 0.0)
    }

    fn dry_colour(&self, east: f64, north: f64) -> [f32; 3] {
        let sandy = self.sandy(east, north);
        if self.shapes.is_empty() {
            FLOOR
        } else if self.rock_face(east, north).is_some_and(|face| face >= 0.0) {
            ROCK
        } else if sandy {
            SAND
        } else {
            PASTURE
        }
    }
}

impl WaterGrid for FakedWater<'_> {
    fn has_water(&self, piece: Piece) -> bool {
        let (corner_east, corner_north) = piece.corner();
        (0..Heights::ACROSS).any(|row| {
            (0..Heights::ACROSS).any(|column| {
                self.at_point(corner_east + column as f64, corner_north - row as f64)
                    .is_some()
            })
        })
    }

    fn at(&self, column: i32, row: i32) -> Option<GridWater> {
        self.at_point(f64::from(column), -f64::from(row))
    }

    /// A faked scene has no rim: its shapes go on for ever.
    fn is_map(&self, _column: i32, _row: i32) -> bool {
        true
    }
}

/// The colour of a water of `kind` that is `depth` metres deep: paler where it is shallow.
fn water_colour(kind: WaterKind, depth: f64) -> [f32; 3] {
    let (shallow, deep) = match kind {
        WaterKind::Sea => (SEA_SHALLOW, SEA_DEEP),
        _ => (FRESH_SHALLOW, FRESH_DEEP),
    };
    let t = (depth / TINT_DEPTH).clamp(0.0, 1.0);
    let t = (t * t * (3.0 - 2.0 * t)) as f32;
    [0, 1, 2].map(|channel| shallow[channel] + (deep[channel] - shallow[channel]) * t)
}

/// A picture of `side` pixels at `pixels_per_metre` over the ground of `piece` with a gutter of
/// 4 m (the chunk's `GUTTER`), each pixel made by `colour` from the point of
/// ground at its middle, which makes a pixel of premultiplied red, green, blue and alpha.
fn picture(
    piece: Piece,
    side: u32,
    pixels_per_metre: f64,
    colour: impl Fn(f64, f64) -> [u8; 4],
) -> Image {
    let region = ground_with(piece, GUTTER);
    let mut pixels = Vec::with_capacity(side as usize * side as usize * 4);
    for row in 0..side {
        for column in 0..side {
            let east = region.west + (f64::from(column) + 0.5) / pixels_per_metre;
            let north = region.north - (f64::from(row) + 0.5) / pixels_per_metre;
            pixels.extend(colour(east, north));
        }
    }
    Image {
        width: side,
        height: side,
        pixels,
    }
}

fn bytes(colour: [f32; 3], alpha: f32) -> [u8; 4] {
    let [red, green, blue] =
        colour.map(|channel| (channel * alpha).round().clamp(0.0, 255.0) as u8);
    [red, green, blue, (alpha * 255.0).round() as u8]
}

/// The chunk `piece` of the scene, with the trees of `trees` whose foot is in it.
fn chunk(source: &FakedWater, piece: Piece, trees: &[StandingTree]) -> Drawn {
    let chunk_picture = picture(
        piece,
        detail::picture_pixels(AT_ONCE),
        detail::pixels_per_metre(AT_ONCE),
        |east, north| match source.at_point(east, north) {
            Some(water) => bytes(water_colour(water.kind, f64::from(water.depth)), 1.0),
            None => bytes(source.dry_colour(east, north), 1.0),
        },
    );
    let water_side = detail::picture_pixels(detail::water_level(AT_ONCE));
    let water_per_metre = detail::pixels_per_metre(detail::water_level(AT_ONCE));
    let (corner_east, corner_north) = piece.corner();
    let field = WaterField::from_grid(source, piece);
    let cover = field.is_some().then(|| {
        picture(
            piece,
            water_side,
            water_per_metre,
            |east, north| match source.at_point(east, north) {
                Some(water) => bytes(
                    water_colour(water.kind, f64::from(water.depth)),
                    (f64::from(water.depth) / SHORE_DEPTH).min(1.0) as f32,
                ),
                None => [0, 0, 0, 0],
            },
        )
        .with_levels(detail::mip_levels(detail::water_level(AT_ONCE)))
    });
    let heights = Ground::from_fn(|column, row| {
        source.ground(corner_east + column as f64, corner_north - row as f64) as f32
    })
    .with_bare_sand(|column, row| {
        source.sandy(corner_east + column as f64, corner_north - row as f64)
    })
    .with_sand(|column, row| source.sandy(corner_east + column as f64, corner_north - row as f64));
    Drawn {
        levels: chunk_picture.with_levels(detail::mip_levels(AT_ONCE)),
        water: cover,
        land: Land {
            heights: Arc::new(heights),
            trees: trees
                .iter()
                .filter(|tree| Piece::at(tree.east(), tree.north()) == piece)
                .copied()
                .collect(),
            landmarks: Arc::from([]),
            props: Arc::from([]),
            water: field.map(Arc::new),
            plants: None,
            drains: crate::wet_ground::drains_of(None),
            habitat: None,
        },
    }
}

/// The chunks of the ground in `area` (west, south, east, north), made from the shapes, with `trees`
/// standing on it.
pub fn staged(area: [f64; 4], shapes: &[Shape], trees: &[StandingTree]) -> Staged {
    let source = FakedWater { shapes };
    let pieces = chunks::touching(MetreRect {
        west: area[0],
        south: area[1],
        east: area[2],
        north: area[3],
    });
    let chunks: Vec<(Piece, Drawn)> = pieces
        .iter()
        .map(|piece| (*piece, chunk(&source, *piece, trees)))
        .collect();
    // the page covers whole chunks, as the generator's does
    let ground = pieces.iter().map(|piece| chunks::ground(*piece));
    let extent = ground.fold(None, |sum: Option<MetreRect>, next| {
        Some(match sum {
            None => next,
            Some(sum) => MetreRect {
                west: sum.west.min(next.west),
                south: sum.south.min(next.south),
                east: sum.east.max(next.east),
                north: sum.north.max(next.north),
            },
        })
    });
    Staged {
        extent: extent.unwrap_or(MetreRect {
            west: 0.0,
            south: 0.0,
            east: 1.0,
            north: 1.0,
        }),
        pieces,
        chunks,
        rim: Vec::new(),
        map_sea: crate::screen::MapSea::default(),
        underfoot: crate::birds::Underfoot::default(),
        seed: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::shape::Shape;

    fn beach() -> Vec<Shape> {
        vec![Shape::parse("beach").unwrap()]
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn the_area_is_made_of_whole_chunks_that_touch_it() {
        // 128 m a chunk: four across and two up
        let scene = staged([-384.0, -128.0, 128.0, 128.0], &beach(), &[]);
        assert_eq!(scene.pieces.len(), 8);
        assert_eq!(scene.chunks.len(), 8);
        for (piece, _) in &scene.chunks {
            assert!(scene.pieces.contains(piece));
        }
        assert_eq!((scene.extent.west, scene.extent.east), (-384.0, 128.0));
        assert_eq!((scene.extent.south, scene.extent.north), (-128.0, 128.0));
        // an area that is not on the chunks' edges has the chunks it touches: three columns
        // (-256..-128, -128..0, 0..128) by two rows
        assert_eq!(
            staged([-130.0, -10.0, 10.0, 10.0], &beach(), &[])
                .pieces
                .len(),
            6
        );
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn a_chunks_pictures_are_the_size_the_apps_are_and_its_water_is_where_the_shapes_say() {
        let scene = staged([-128.0, -128.0, 128.0, 128.0], &beach(), &[]);
        for (piece, drawn) in &scene.chunks {
            assert_eq!(drawn.levels.len(), detail::mip_levels(AT_ONCE));
            assert_eq!(drawn.levels[0].width, detail::picture_pixels(AT_ONCE));
            let (corner_east, _) = piece.corner();
            let wet = corner_east + 128.0 <= 0.0;
            // west of the shore it is sea with a field and a picture of it; east of it there is none
            assert_eq!(drawn.land.water.is_some(), corner_east < 0.0, "{piece:?}");
            assert_eq!(drawn.water.is_some(), drawn.land.water.is_some());
            if let Some(cover) = &drawn.water {
                assert_eq!(cover[0].width, 272);
                assert_eq!(cover.len(), detail::mip_levels(256));
                let weighted = cover[0]
                    .pixels
                    .chunks(4)
                    .filter(|pixel| pixel[3] > 0)
                    .count();
                if wet {
                    // the chunk and its 4 m of gutter: the gutter east of the shore is land
                    let share = weighted as f64 / (272.0 * 272.0);
                    assert!((share - 132.0 / 136.0).abs() < 0.01, "{share}");
                }
            }
            // a picture is opaque: the ground is everywhere
            assert!(drawn.levels[0]
                .pixels
                .chunks(4)
                .all(|pixel| pixel[3] == 255));
        }
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn the_field_of_a_faked_scene_is_made_by_the_code_that_makes_the_generators() {
        // the depth in the field is the shape's depth at the sample, in half floats
        let shapes = beach();
        let source = FakedWater { shapes: &shapes };
        let piece = Piece::new(-1, 0);
        let field = WaterField::from_grid(&source, piece).expect("sea");
        let (corner_east, corner_north) = piece.corner();
        for (column, row) in [(0usize, 0usize), (60, 60), (100, 10)] {
            let [depth, east, north, wetness] = field.at(column, row);
            let want = shapes[0]
                .water(corner_east + column as f64, corner_north - row as f64)
                .unwrap();
            assert!(
                (depth - want.depth).abs() < 0.002 * want.depth.max(1.0),
                "{depth} {}",
                want.depth
            );
            assert_eq!((east, north), (0.0, 0.0));
            // a sea that has no river in it is all sea
            assert_eq!(wetness, crate::water_field::wetness(1.0));
        }
        // and the rim of the area is a rim: the piece east of the shore has no water, so no field
        assert!(WaterField::from_grid(&source, Piece::new(0, 0)).is_none());
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn the_ground_rises_behind_the_beach_and_is_flat_under_the_sea() {
        let scene = staged([-128.0, -128.0, 128.0, 128.0], &beach(), &[]);
        let (_, land) = scene
            .chunks
            .iter()
            .find(|(piece, _)| piece.corner().0 == 0.0)
            .expect("a chunk of land");
        assert_eq!(land.land.heights.at(0, 0), Some(0.0));
        assert!((land.land.heights.at(100, 0).unwrap() - 5.0).abs() < 1e-5);
        let (_, sea) = scene
            .chunks
            .iter()
            .find(|(piece, _)| piece.corner().0 == -128.0)
            .expect("a chunk of sea");
        assert_eq!(sea.land.heights.at(64, 64), Some(0.0));
    }

    #[test]
    fn the_water_is_paler_where_it_is_shallow_and_the_sea_is_not_the_lakes_colour() {
        let shallow = water_colour(WaterKind::Sea, 0.1);
        let deep = water_colour(WaterKind::Sea, 2.5);
        assert!(shallow[0] > deep[0] && shallow[1] > deep[1]);
        assert_eq!(
            water_colour(WaterKind::Sea, 6.0),
            water_colour(WaterKind::Sea, 2.5)
        );
        assert_ne!(water_colour(WaterKind::Lake, 2.5), deep);
    }
}
