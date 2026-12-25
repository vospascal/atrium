//! The ground as it rises: the heights of the chunks that are on screen, the
//! height of any point of them, where a ray from the camera meets the ground,
//! and the mesh a chunk is drawn as. Pure arithmetic, so what the drawing and the
//! pointer say is tested without a GPU.
//!
//! One rule says what the surface is, and the mesh, the height lookup and the
//! ray all use it: a chunk's samples are a grid a metre apart (`Heights`); each
//! cell of four samples is two triangles, split along the diagonal from its
//! north-west corner to its south-east corner (`cell_height` and
//! the mesh's are the same triangles, but for level ground, drawn as fewer: `even_ground.rs`); a cell with a corner that has
//! no height is not part of the surface. Where there is no surface the ground is
//! the paper, at height 0.

use std::collections::HashMap;
use std::sync::Arc;

use atrium_tiles::{Heights, Landmark, Piece, Prop, StandingTree};

use crate::ground::Ground;

use crate::chunks::INNER_UV;
use crate::land::Land;
use crate::plants::PlantField;
use crate::tree_forms::StandSizes;
use crate::trees::Standing;

/// Cells along a chunk's side.
pub const CELLS: usize = Heights::ACROSS - 1;

/// How far a ray moves between two looks at the ground at most, horizontally or
/// vertically, in metres: half a cell, so a hill or a ditch of the generator's
/// size is not stepped over.
const MARCH_METRES: f64 = 0.5;

/// Steps of halving the bracket round a crossing: the bracket is at most half a
/// metre, so this is far finer than any pixel.
const REFINEMENTS: usize = 40;

/// The most steps of one ray, so that a ray that grazes the ground a very long
/// way cannot hold the app up: past it the paper at height 0 is the answer.
const MOST_STEPS: usize = 40_000;

/// The ground of the chunks that are shown.
#[derive(Debug, Clone, Default)]
pub struct Terrain {
    grids: HashMap<Piece, Grid>,
}

#[derive(Debug, Clone)]
struct Grid {
    heights: Arc<Ground>,
    trees: Arc<[StandingTree]>,
    /// What stands on the chunk drawn from a model of its own.
    landmarks: Arc<[Landmark]>,
    /// The timber props of the chunk (`props`).
    props: Arc<[Prop]>,
    /// The highest sample of the ground.
    highest: f64,
    /// The highest top of a crown over the paper, or 0 if there are no trees.
    tallest: f64,
    /// The widest crown, in metres of radius, or 0.
    widest: f64,
    /// How large the trees' parts are, in the order they are drawn from (`tree_forms.rs`).
    tree_sizes: StandSizes,
    /// The trees as a frame judges them, in the same order.
    standing: Arc<[Standing]>,
    /// What grows on the chunk (`plants.rs`), if anything does.
    plants: Option<Arc<PlantField>>,
}

/// The height of the surface of a cell at a point of it, `across` of the way from
/// its west side to its east side and `down` of the way from its north side to
/// its south side (each 0 to 1), or `None` if the cell has a corner with no
/// height. The two triangles are north-west, south-west, south-east (where
/// `down >= across`) and north-west, south-east, north-east.
fn cell_height(heights: &Ground, column: usize, row: usize, across: f64, down: f64) -> Option<f64> {
    let corner = |column: usize, row: usize| heights.at(column, row).map(f64::from);
    let north_west = corner(column, row)?;
    let north_east = corner(column + 1, row)?;
    let south_west = corner(column, row + 1)?;
    let south_east = corner(column + 1, row + 1)?;
    Some(if down >= across {
        north_west + down * (south_west - north_west) + across * (south_east - south_west)
    } else {
        north_west + across * (north_east - north_west) + down * (south_east - north_east)
    })
}

impl Terrain {
    pub fn new() -> Terrain {
        Terrain::default()
    }

    /// The land of a chunk, which replaces what it had.
    pub fn insert(&mut self, piece: Piece, land: &Land) {
        let mut highest = 0.0_f64;
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                if let Some(height) = land.heights.at(column, row) {
                    highest = highest.max(f64::from(height));
                }
            }
        }
        let mut grid = Grid {
            heights: Arc::clone(&land.heights),
            trees: Arc::clone(&land.trees),
            landmarks: Arc::clone(&land.landmarks),
            props: Arc::clone(&land.props),
            highest,
            tallest: highest,
            widest: land
                .trees
                .iter()
                .map(StandingTree::radius)
                .fold(0.0, f64::max),
            tree_sizes: StandSizes::of(&land.trees),
            standing: Arc::from([]),
            plants: land.plants.clone(),
        };
        grid.standing = crate::tree_forms::widest_first(&land.trees)
            .map(|tree| {
                let foot =
                    Terrain::height_of(&grid, piece, tree.east(), tree.north()).unwrap_or(0.0);
                Standing::of(tree, foot)
            })
            .collect();
        let tallest = land
            .trees
            .iter()
            .map(|tree| {
                Terrain::height_of(&grid, piece, tree.east(), tree.north()).unwrap_or(0.0)
                    + tree.height()
            })
            .fold(highest, f64::max);
        grid.tallest = tallest;
        self.grids.insert(piece, grid);
    }

    /// The timber props of `piece`, if its land is held.
    pub fn props(&self, piece: Piece) -> &[Prop] {
        self.grids.get(&piece).map_or(&[], |grid| &grid.props)
    }

    pub fn remove(&mut self, piece: Piece) {
        self.grids.remove(&piece);
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.grids.is_empty()
    }

    /// The highest ground there is, in metres, never less than 0.
    pub fn highest(&self) -> f64 {
        self.grids
            .values()
            .map(|grid| grid.highest)
            .fold(0.0, f64::max)
    }

    /// The highest thing standing on the paper, ground or the top of a crown.
    pub fn tallest(&self) -> f64 {
        self.grids
            .values()
            .map(|grid| grid.tallest)
            .fold(0.0, f64::max)
    }

    /// How far the crowns of a chunk's trees reach over its sides at most, in
    /// metres; `None` for a chunk with no trees, or that is not held.
    pub fn crown_reach(&self, piece: Piece) -> Option<f64> {
        self.grids
            .get(&piece)
            .filter(|grid| !grid.trees.is_empty())
            .map(|grid| grid.widest)
    }

    /// How large the parts of a chunk's trees are, by which they are drawn; `None` for a
    /// chunk with no trees, or that is not held.
    /// What grows on a chunk, or `None` if nothing does.
    pub fn plants(&self, piece: Piece) -> Option<&PlantField> {
        self.grids.get(&piece)?.plants.as_deref()
    }

    /// A chunk's trees as a frame judges them, the widest first (`trees::Standing`).
    pub fn standing(&self, piece: Piece) -> Option<&[Standing]> {
        self.grids.get(&piece).map(|grid| &*grid.standing)
    }

    pub fn tree_sizes(&self, piece: Piece) -> Option<&StandSizes> {
        self.grids
            .get(&piece)
            .filter(|grid| !grid.trees.is_empty())
            .map(|grid| &grid.tree_sizes)
    }

    /// What stands on the held chunks drawn from a model of its own.
    pub fn landmarks(&self) -> impl Iterator<Item = Landmark> + '_ {
        self.grids
            .values()
            .flat_map(|grid| grid.landmarks.iter().copied())
    }

    /// The trees of each chunk held, for a thread of its own to read.
    pub fn tree_lists(&self) -> Vec<Arc<[StandingTree]>> {
        self.grids
            .values()
            .map(|grid| Arc::clone(&grid.trees))
            .collect()
    }

    /// The trees whose feet are on a chunk, if it is held.
    pub fn trees(&self, piece: Piece) -> Option<&[StandingTree]> {
        self.grids.get(&piece).map(|grid| &*grid.trees)
    }

    /// The height of the surface at a point, which is the height of the triangle
    /// of the mesh that is over it, or `None` where there is no surface.
    pub fn height(&self, east: f64, north: f64) -> Option<f64> {
        let piece = Piece::at(east, north);
        self.height_in(piece, east, north).or_else(|| {
            // a point on the side two chunks share belongs to one of them and
            // both hold the same samples along it, so ask the one across
            let other = Piece::at(east - 1e-7, north + 1e-7);
            (other != piece)
                .then(|| self.height_in(other, east, north))
                .flatten()
        })
    }

    /// The height of the surface at a point, or 0, the paper.
    pub fn height_or_paper(&self, east: f64, north: f64) -> f64 {
        self.height(east, north).unwrap_or(0.0)
    }

    fn height_in(&self, piece: Piece, east: f64, north: f64) -> Option<f64> {
        Terrain::height_of(self.grids.get(&piece)?, piece, east, north)
    }

    fn height_of(grid: &Grid, piece: Piece, east: f64, north: f64) -> Option<f64> {
        let (corner_east, corner_north) = piece.corner();
        let across_metres = ((east - corner_east) / Heights::STEP).clamp(0.0, CELLS as f64);
        let down_metres = ((corner_north - north) / Heights::STEP).clamp(0.0, CELLS as f64);
        let column = (across_metres.floor() as usize).min(CELLS - 1);
        let row = (down_metres.floor() as usize).min(CELLS - 1);
        cell_height(
            &grid.heights,
            column,
            row,
            across_metres - column as f64,
            down_metres - row as f64,
        )
    }

    /// Where a ray from `origin` going `direction` (east, north, up) first meets
    /// the ground, as east, north and height: the surface where there is one, and
    /// the paper at height 0 where there is not. `None` for a ray that does not
    /// go down, or that starts under the paper.
    ///
    /// The ray is looked at every half metre from where it comes down to the
    /// highest ground, and the half metre in which it passes into the ground is
    /// halved until it is a point. A ray that starts inside the ground (a camera
    /// in a hill) lands where it starts.
    pub fn hit(&self, origin: [f64; 3], direction: [f64; 3]) -> Option<[f64; 3]> {
        if direction[2] >= 0.0 || origin[2] <= 0.0 {
            return None;
        }
        let at = |along: f64| -> [f64; 3] {
            std::array::from_fn(|axis| origin[axis] + along * direction[axis])
        };
        // how far above the surface the ray is at a distance along it
        let above = |along: f64| -> f64 {
            let point = at(along);
            point[2] - self.height_or_paper(point[0], point[1])
        };
        let paper = -origin[2] / direction[2];
        let top = self.highest();
        let mut near = if origin[2] > top {
            ((top - origin[2]) / direction[2]).min(paper)
        } else {
            0.0
        };
        if above(near) <= 0.0 {
            return Some(at(near));
        }
        let fastest = direction[0]
            .hypot(direction[1])
            .max(direction[2].abs())
            .max(f64::MIN_POSITIVE);
        let step = MARCH_METRES / fastest;
        for _ in 0..MOST_STEPS {
            let far = (near + step).min(paper);
            if above(far) <= 0.0 {
                let (mut over, mut under) = (near, far);
                for _ in 0..REFINEMENTS {
                    let middle = (over + under) / 2.0;
                    if above(middle) <= 0.0 {
                        under = middle;
                    } else {
                        over = middle;
                    }
                }
                let point = at((over + under) / 2.0);
                return Some([point[0], point[1], self.height_or_paper(point[0], point[1])]);
            }
            if far >= paper {
                break;
            }
            near = far;
        }
        Some([at(paper)[0], at(paper)[1], 0.0])
    }
}

/// A point of something standing in the world that is not a chunk: where it is
/// (east, north, up, in metres) and its colour, already multiplied by its alpha
/// where it is see-through.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorldVertex {
    pub position: [f32; 3],
    pub colour: [u8; 4],
}

/// A point of a chunk's mesh: where it is (east, north, up, in metres) and which
/// point of the chunk's picture is on it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshVertex {
    pub position: [f32; 3],
    pub uv: [f32; 2],
    /// Whether the ground here is bare dry sand (`Ground::bare_sand`).
    pub bare_sand: bool,
    /// Whether it is dry sand, bare or grown on (`Ground::sand`).
    pub sand: bool,
    /// Whether it is a bog's sphagnum (`Ground::moss`).
    pub moss: bool,
    /// Whether it is a wood's floor (`Ground::floor`).
    pub floor: bool,
    /// How much of it is a groyne's stones, 0 to 1 (`Ground::stones`).
    pub stones: f32,
    /// How far into a bulb field the ground round it is (`Ground::bulbs`).
    pub bulbs: f32,
    /// Which way across the beds of the bulb field there lie (`Ground::bed_direction`).
    pub bed_direction: u16,
    /// How much of it is grown over with grass the drawing does not have (`Ground::grass`).
    pub grass: f32,
    /// How much of it is a landmark's concrete footing (`Ground::footing`).
    pub footing: f32,
    /// Whether it is trodden by a gate (`Ground::trodden`).
    pub trodden: bool,
    /// How far a crop's nearest tramline is, signed, taken to 0 to 1 (`Ground::tramline`).
    pub tramline: f32,
    /// Its rock, the foot of a cliff and its slope, as the shader is given them (`Ground::rock`).
    pub rock: [u8; 4],
    /// How much of it is a strand of shale, shingle and weed, 0 to 1 (`Ground::strand`).
    pub strand: f32,
    /// How much of the sea's bed here is mud, 0 to 1 (`Ground::sea_mud`).
    pub sea_mud: f32,
    /// Whether it is plain pasture (`Ground::pasture`).
    pub pasture: bool,
    /// Whether it is damp grassland (`Ground::damp`).
    pub damp: bool,
    /// Whether it is a path of earth through grass (`Ground::earth_path`).
    pub earth_path: f32,
    /// How far into a reed marsh it is (`Ground::reed_marsh`).
    pub reed_marsh: f32,
    /// Whether it is a cut hay meadow (`Ground::hay`).
    pub hay: bool,
    /// How much of it is an alder carr's (`Ground::carr`).
    pub carr: f32,
    /// What it is of an orchard (`Ground::orchard`).
    pub orchard: f32,
}

/// The mesh a chunk's ground is drawn as: a vertex at every sample, in rows from
/// the north side.
#[derive(Debug, Clone, PartialEq)]
pub struct GroundMesh {
    pub vertices: Vec<MeshVertex>,
    /// The triangles' corners when some cell has no height and is left out, or when much of the chunk is even ground
    /// drawn as few (`even_ground.rs`); else, which is most land, it is `None` and the triangles are
    /// `complete_indices()`, which all such chunks share.
    pub own_indices: Option<Vec<u16>>,
    /// Whether every cell has its heights, so that the chunk may be drawn at any of `STRIDES`.
    pub complete: bool,
}

/// An even chunk's own triangles are at the most one in this many of the full mesh's: with more, holding them (2 bytes
/// a corner) is not worth what they save.
const EVEN_SHARE: usize = 2;

impl MeshVertex {
    /// Whether two points are the same ground at the same height, wherever each is.
    fn same_ground(&self, other: &MeshVertex) -> bool {
        self.position[2] == other.position[2]
            && *self
                == MeshVertex {
                    position: self.position,
                    uv: self.uv,
                    ..*other
                }
    }
}

/// The triangles of a chunk in which every cell is complete: for the cell at
/// `column`, `row`, its corners are the vertices `a` (north-west), `a + 1` (north-east),
/// `a + ACROSS` (south-west) and `a + ACROSS + 1` (south-east), and its triangles
/// are north-west, south-west, south-east and north-west, south-east, north-east.
pub fn complete_indices() -> Vec<u16> {
    let across = Heights::ACROSS;
    let mut indices = Vec::with_capacity(CELLS * CELLS * 6);
    for row in 0..CELLS {
        for column in 0..CELLS {
            let north_west = (row * across + column) as u16;
            let (north_east, south_west) = (north_west + 1, north_west + across as u16);
            let south_east = south_west + 1;
            indices.extend([
                north_west, south_west, south_east, north_west, south_east, north_east,
            ]);
        }
    }
    indices
}

/// How many metres a cell of a chunk's mesh may be, the finest first: a far chunk is drawn with fewer
/// points (`mesh_stride`). Each divides `CELLS`.
pub const STRIDES: [usize; 4] = [1, 2, 4, 8];

/// How many pixels a cell of a chunk's mesh may be across where the chunk is nearest, and no more: the
/// coarsest of `STRIDES` that stays under it is drawn. By eye, on the 70 by 70 start map from above (a
/// pixel 0.66 m), where cells of 4 m looked the same as cells of 1 m (2026-12-16): its heights and the
/// marks it carries (moss, tramlines, bare sand) are then smaller than the eye takes apart. Under a few
/// pixels a triangle is shaded four times over by the GPU's blocks of two by two pixels, and the
/// ground's and the water's shaders were the most of a frame from above.
pub const GROUND_CELL_PIXELS: f64 = 6.0;

/// How many metres a cell of a chunk's mesh is where the screen has `pixels_per_metre` at its nearest
/// point: the coarsest of `STRIDES` no larger than `GROUND_CELL_PIXELS` there. With every step 0 (all
/// drawn in full) it is 1.
pub fn mesh_stride(pixels_per_metre: f64, steps: &crate::by_size::Steps) -> usize {
    if steps.curve <= 0.0 {
        return 1;
    }
    STRIDES
        .into_iter()
        .rev()
        .find(|stride| *stride as f64 * pixels_per_metre <= GROUND_CELL_PIXELS)
        .unwrap_or(1)
}

/// The triangles of a complete chunk drawn with a cell every `stride` metres (`STRIDES`) over the same
/// vertices: inside, a quad every `stride`; round it a band in which the full row of points on the
/// chunk's side is joined to the coarse ring inside it. The side is the same points at every stride, so
/// a chunk meets its neighbour on the same line whatever either is drawn with, and no crack opens.
pub fn stride_indices(stride: usize) -> Vec<u16> {
    if stride <= 1 {
        return complete_indices();
    }
    let across = Heights::ACROSS;
    let index = |(column, row): (usize, usize)| (row * across + column) as u16;
    let mut indices = Vec::new();
    // the corners in the same turn as a full cell's north-west, south-west, south-east
    let mut triangle = |a: (usize, usize), b: (usize, usize), c: (usize, usize)| {
        let turn = (b.0 as i64 - a.0 as i64) * (c.1 as i64 - a.1 as i64)
            - (b.1 as i64 - a.1 as i64) * (c.0 as i64 - a.0 as i64);
        if turn < 0 {
            indices.extend([index(a), index(b), index(c)]);
        } else if turn > 0 {
            indices.extend([index(a), index(c), index(b)]);
        }
    };
    for row in (stride..CELLS - stride).step_by(stride) {
        for column in (stride..CELLS - stride).step_by(stride) {
            let north_west = (column, row);
            let north_east = (column + stride, row);
            let south_west = (column, row + stride);
            let south_east = (column + stride, row + stride);
            triangle(north_west, south_west, south_east);
            triangle(north_west, south_east, north_east);
        }
    }
    // the four bands: the side's every point, and the coarse ring's, along the side
    let along: Vec<usize> = (0..=CELLS).collect();
    let ring: Vec<usize> = (stride..=CELLS - stride).step_by(stride).collect();
    // each side as a point along it at the chunk's edge, and on the coarse ring inside
    type Along<'a> = &'a dyn Fn(usize) -> (usize, usize);
    let sides: [(Along, Along); 4] = [
        (&|at| (at, 0), &|at| (at, stride)),
        (&|at| (at, CELLS), &|at| (at, CELLS - stride)),
        (&|at| (0, at), &|at| (stride, at)),
        (&|at| (CELLS, at), &|at| (CELLS - stride, at)),
    ];
    for (side, inside) in sides {
        let (mut outer, mut inner) = (0, 0);
        while outer + 1 < along.len() || inner + 1 < ring.len() {
            // the next point is the one that comes first along the side
            let take_outer = inner + 1 == ring.len()
                || (outer + 1 < along.len() && along[outer + 1] <= ring[inner + 1]);
            if take_outer {
                triangle(
                    side(along[outer]),
                    inside(ring[inner]),
                    side(along[outer + 1]),
                );
                outer += 1;
            } else {
                triangle(
                    side(along[outer]),
                    inside(ring[inner]),
                    inside(ring[inner + 1]),
                );
                inner += 1;
            }
        }
    }
    indices
}

impl GroundMesh {
    /// The mesh over `piece`'s heights, in the world's metres. The picture's texture coordinates run
    /// over the part of it that the chunk shows (`INNER_UV`) from the chunk's
    /// north-west corner to its south-east corner, the same as when the chunk
    /// was a flat square. With `flat` every height is 0: the ground as the
    /// paper, for comparing the chunks with the drawing in one piece.
    pub fn of(piece: Piece, heights: &Ground, flat: bool) -> GroundMesh {
        let (corner_east, corner_north) = piece.corner();
        let mut vertices = Vec::with_capacity(Heights::ACROSS * Heights::ACROSS);
        let mut complete = true;
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                let height = heights.at(column, row);
                complete &= height.is_some();
                let (across, down) = (column as f32 / CELLS as f32, row as f32 / CELLS as f32);
                vertices.push(MeshVertex {
                    // whole metres of the world, so the vertex two chunks share is
                    // the same bits in both and no crack opens between them
                    position: [
                        (corner_east + column as f64 * Heights::STEP) as f32,
                        (corner_north - row as f64 * Heights::STEP) as f32,
                        if flat { 0.0 } else { height.unwrap_or(0.0) },
                    ],
                    uv: [
                        INNER_UV[0] + (INNER_UV[2] - INNER_UV[0]) * across,
                        INNER_UV[1] + (INNER_UV[3] - INNER_UV[1]) * down,
                    ],
                    bare_sand: heights.bare_sand(column, row),
                    sand: heights.sand(column, row),
                    moss: heights.moss(column, row),
                    floor: heights.floor(column, row),
                    stones: heights.stones(column, row),
                    bulbs: heights.bulbs(column, row),
                    bed_direction: heights.bed_direction(column, row),
                    grass: heights.grass(column, row),
                    footing: heights.footing(column, row),
                    trodden: heights.trodden(column, row),
                    tramline: heights.tramline(column, row),
                    rock: heights.rock(column, row),
                    strand: heights.strand(column, row),
                    sea_mud: heights.sea_mud(column, row),
                    pasture: heights.pasture(column, row),
                    damp: heights.damp(column, row),
                    earth_path: heights.earth_path(column, row),
                    reed_marsh: heights.reed_marsh(column, row),
                    hay: heights.hay(column, row),
                    carr: heights.carr(column, row),
                    orchard: heights.orchard(column, row),
                });
            }
        }
        let own_indices = crate::even_ground::indices(
            |column, row| {
                [(0, 0), (1, 0), (0, 1), (1, 1)]
                    .iter()
                    .all(|(across, down)| heights.at(column + across, row + down).is_some())
            },
            |one, other| vertices[one].same_ground(&vertices[other]),
            if complete {
                CELLS * CELLS * 6 / EVEN_SHARE
            } else {
                usize::MAX
            },
        );
        GroundMesh {
            vertices,
            own_indices,
            complete,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::Camera;
    use crate::fixtures::{highest_piece, started_pieces, started_terrain};
    use crate::geometry::{MetreRect, PixelRect};

    /// The corners of a triangle of a chunk's indices, as (column, row).
    fn corners(triangle: &[u16]) -> [(i64, i64); 3] {
        let across = Heights::ACROSS as i64;
        [0, 1, 2].map(|corner| {
            let index = i64::from(triangle[corner]);
            (index % across, index / across)
        })
    }

    #[test]
    fn a_coarse_mesh_covers_its_chunk_once_in_one_turn_and_keeps_every_point_of_its_sides() {
        for stride in STRIDES {
            let indices = stride_indices(stride);
            let mut area = 0;
            let mut side_edges = std::collections::BTreeMap::new();
            for triangle in indices.chunks(3) {
                let [a, b, c] = corners(triangle);
                let turn = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
                assert!(
                    turn < 0,
                    "stride {stride}: every triangle turns as a full cell's"
                );
                area -= turn;
                for (from, to) in [(a, b), (b, c), (c, a)] {
                    let on_a_side = (from.0 == to.0 && (from.0 == 0 || from.0 == CELLS as i64))
                        || (from.1 == to.1 && (from.1 == 0 || from.1 == CELLS as i64));
                    if on_a_side {
                        *side_edges.entry((from.min(to), from.max(to))).or_insert(0) += 1;
                    }
                }
            }
            // twice the chunk's area: every metre of it under exactly one triangle, as none lies outside it
            assert_eq!(area, 2 * (CELLS * CELLS) as i64, "stride {stride}");
            // the sides in metre-long pieces, each once: the same line as a neighbour's at any stride
            assert_eq!(side_edges.len(), 4 * CELLS, "stride {stride}");
            assert!(
                side_edges.values().all(|count| *count == 1),
                "stride {stride}"
            );
            assert!(side_edges
                .keys()
                .all(|(from, to)| (from.0 - to.0).abs() + (from.1 - to.1).abs() == 1));
        }
        assert_eq!(stride_indices(1), complete_indices());
        // a far chunk is about a sixteenth of the triangles
        assert!(stride_indices(4).len() * 10 < complete_indices().len());
    }

    #[test]
    fn a_chunk_is_drawn_with_the_coarsest_cells_that_stay_a_few_pixels() {
        let steps = crate::by_size::Steps::USUAL;
        // the 70 by 70 map from above: 1.5 pixels to the metre, cells of 4 m are 6 pixels
        assert_eq!(mesh_stride(1.5, &steps), 4);
        assert_eq!(mesh_stride(0.5, &steps), 8);
        assert_eq!(mesh_stride(6.0, &steps), 1);
        assert_eq!(mesh_stride(3.0, &steps), 2);
        assert_eq!(mesh_stride(f64::INFINITY, &steps), 1);
        assert_eq!(mesh_stride(0.5, &crate::by_size::Steps::ALL_IN_FULL), 1);
    }

    fn page() -> MetreRect {
        MetreRect {
            west: -1000.0,
            south: -1000.0,
            east: 1000.0,
            north: 1000.0,
        }
    }

    fn area() -> PixelRect {
        PixelRect {
            left: 220.0,
            top: 0.0,
            width: 1200.0,
            height: 900.0,
        }
    }

    /// The height of the mesh's own triangles at a point, worked out from the vertices and
    /// the indices the GPU is given, by barycentric coordinates: independent of `Terrain::height`.
    fn mesh_height(piece: Piece, heights: &Ground, east: f64, north: f64) -> Option<f64> {
        let mesh = GroundMesh::of(piece, heights, false);
        let indices = mesh.own_indices.clone().unwrap_or_else(complete_indices);
        for triangle in indices.chunks(3) {
            let [a, b, c] = [triangle[0], triangle[1], triangle[2]]
                .map(|index| mesh.vertices[usize::from(index)].position)
                .map(|position| {
                    [
                        f64::from(position[0]),
                        f64::from(position[1]),
                        f64::from(position[2]),
                    ]
                });
            let determinant = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
            let first_weight =
                ((b[1] - c[1]) * (east - c[0]) + (c[0] - b[0]) * (north - c[1])) / determinant;
            let second_weight =
                ((c[1] - a[1]) * (east - c[0]) + (a[0] - c[0]) * (north - c[1])) / determinant;
            let third_weight = 1.0 - first_weight - second_weight;
            if [first_weight, second_weight, third_weight]
                .iter()
                .all(|weight| *weight >= -1e-9)
            {
                return Some(first_weight * a[2] + second_weight * b[2] + third_weight * c[2]);
            }
        }
        None
    }

    /// What the mesh draws and what the lookup says are the same surface: a point computed by
    /// the lookup lies on the drawn triangles, to float precision.
    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn the_height_lookup_is_the_height_of_the_triangles_the_mesh_draws() {
        let pieces = started_pieces();
        let terrain = started_terrain();
        let (piece, (east, north, _)) = highest_piece();
        let heights = &Ground::of(pieces.heights(piece).unwrap());
        let mut checked = 0;
        for step in 0..400 {
            // points all over the chunk, on a path that is not along the cells
            let across = 3.7 + f64::from(step) * 0.311;
            let down = 5.3 + f64::from(step) * 0.307;
            let (point_east, point_north) = (
                piece.corner().0 + across % 126.0 + 1.0,
                piece.corner().1 - (down % 126.0 + 1.0),
            );
            let (Some(looked), Some(drawn)) = (
                terrain.height(point_east, point_north),
                mesh_height(piece, heights, point_east, point_north),
            ) else {
                continue;
            };
            assert!(
                (looked - drawn).abs() < 1e-4,
                "{looked} against {drawn} at {point_east}, {point_north}"
            );
            checked += 1;
        }
        assert!(checked > 100);
        // and on the samples the lookup is the sample
        let sample = terrain.height(east, north).unwrap();
        let column = (east - piece.corner().0) as usize;
        let row = (piece.corner().1 - north) as usize;
        assert!((sample - f64::from(heights.at(column, row).unwrap())).abs() < 1e-6);
    }

    #[test]
    fn two_chunks_that_share_a_side_agree_about_the_height_on_it() {
        let terrain = started_terrain();
        let (piece, (_, north, _)) = highest_piece();
        let side = piece.corner().0 + Piece::SIDE;
        for step in 0..30 {
            let at = north + f64::from(step) * 0.37 - 5.0;
            let here = terrain.height(side - 1e-9, at);
            let there = terrain.height(side + 1e-9, at);
            if let (Some(here), Some(there)) = (here, there) {
                assert!((here - there).abs() < 1e-5, "{here} {there} at {at}");
            }
        }
    }

    #[test]
    fn a_chunk_shares_the_triangles_unless_a_cell_is_left_out_or_much_of_it_is_even() {
        let pieces = started_pieces();
        let (mut shared, mut even, mut partial) = (0, 0, 0);
        for (piece, _) in pieces.fingerprints() {
            let heights = &Ground::of(pieces.heights(piece).unwrap());
            let mesh = GroundMesh::of(piece, heights, false);
            assert_eq!(mesh.vertices.len(), Heights::ACROSS * Heights::ACROSS);
            let whole = (0..Heights::ACROSS)
                .all(|row| (0..Heights::ACROSS).all(|column| heights.at(column, row).is_some()));
            assert_eq!(mesh.complete, whole);
            match &mesh.own_indices {
                None => {
                    assert!(whole);
                    shared += 1;
                }
                Some(indices) => {
                    assert!(indices.len() < CELLS * CELLS * 6 && indices.len() % 3 == 0);
                    // no triangle has a corner without a height
                    for index in indices {
                        let at = usize::from(*index);
                        assert!(heights
                            .at(at % Heights::ACROSS, at / Heights::ACROSS)
                            .is_some());
                    }
                    if whole {
                        even += 1;
                    } else {
                        partial += 1;
                    }
                }
            }
        }
        assert!(
            shared > 0 && even > 0 && partial > 0,
            "{shared} shared, {even} even, {partial} partial"
        );
        assert_eq!(complete_indices().len(), CELLS * CELLS * 6);
    }

    #[test]
    fn the_mesh_vertices_are_whole_metres_of_the_world_and_the_picture_runs_over_the_inside() {
        let (piece, _) = highest_piece();
        let heights = &Ground::of(started_pieces().heights(piece).unwrap());
        let mesh = GroundMesh::of(piece, heights, false);
        let (corner_east, corner_north) = piece.corner();
        assert_eq!(
            mesh.vertices[0].position[..2],
            [corner_east as f32, corner_north as f32]
        );
        let last = mesh.vertices.last().unwrap();
        assert_eq!(
            last.position[..2],
            [
                (corner_east + Piece::SIDE) as f32,
                (corner_north - Piece::SIDE) as f32
            ]
        );
        assert_eq!(mesh.vertices[0].uv, [INNER_UV[0], INNER_UV[1]]);
        assert_eq!(last.uv, [INNER_UV[2], INNER_UV[3]]);
        // flat: the same grid at height 0
        let flat = GroundMesh::of(piece, heights, true);
        assert!(flat.vertices.iter().all(|vertex| vertex.position[2] == 0.0));
        assert_eq!(
            flat.vertices[500].position[..2],
            mesh.vertices[500].position[..2]
        );
    }

    fn pixel_ray_round_trip(
        camera: &Camera,
        terrain: &Terrain,
        east: f64,
        north: f64,
        up: f64,
    ) -> Option<[f64; 3]> {
        let at = camera.project_at(east, north, up);
        let (origin, direction) = camera.ray(at.x, at.y);
        terrain.hit(origin, direction)
    }

    /// For a point on the ground that the camera sees, pointing at its pixel gives the point back;
    /// for one that a hill hides, it gives a point of the hill, nearer.
    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn pointing_at_the_pixel_of_a_ground_point_gives_it_back_or_what_hides_it() {
        let terrain = started_terrain();
        let (_, (hill_east, hill_north, hill_top)) = highest_piece();
        let (mut seen, mut hidden, mut on_a_slope, mut grazed) = (0, 0, 0, 0);
        for turn in [0.0, 60.0, 130.0, 180.0, 250.0] {
            let camera =
                Camera::centred(page(), area(), (hill_east, hill_north), 160.0, 70.0, turn);
            let position = {
                let (origin, _) = camera.ray(820.0, 450.0);
                origin
            };
            for east_step in -8..=8 {
                for north_step in -8..=8 {
                    let east = hill_east + f64::from(east_step) * 6.0;
                    let north = hill_north + f64::from(north_step) * 6.0;
                    let Some(up) = terrain.height(east, north) else {
                        continue;
                    };
                    let Some(hit) =
                        pixel_ray_round_trip(&camera, &terrain.clone(), east, north, up)
                    else {
                        continue;
                    };
                    let on_surface = terrain.height_or_paper(hit[0], hit[1]);
                    assert!(
                        (hit[2] - on_surface).abs() < 0.05,
                        "the hit is on the surface: {hit:?} {on_surface}"
                    );
                    let miss = (hit[0] - east).hypot(hit[1] - north).hypot(hit[2] - up);
                    if miss < 0.05 {
                        seen += 1;
                        on_a_slope += usize::from(up > 0.5 && up < hill_top - 0.5);
                    } else {
                        let nearer = |point: [f64; 3]| -> f64 {
                            (point[0] - position[0]).powi(2)
                                + (point[1] - position[1]).powi(2)
                                + (point[2] - position[2]).powi(2)
                        };
                        if nearer(hit) < nearer([east, north, up]) {
                            // hidden: what is hit is nearer the camera than the point, and higher, as a ray
                            // that comes down from the camera meets what hides a point before it
                            assert!(
                                hit[2] > up,
                                "a hill hides what is lower behind it: {hit:?} {up}"
                            );
                            hidden += 1;
                        } else {
                            // the ray only grazes the surface at the point, skimming a crest: the angle between
                            // the ray and the surface there is small, and the pixel is on the silhouette
                            let (origin, direction) = {
                                let at = camera.project_at(east, north, up);
                                camera.ray(at.x, at.y)
                            };
                            let slope_east = (terrain.height_or_paper(east + 0.5, north)
                                - terrain.height_or_paper(east - 0.5, north))
                                / 1.0;
                            let slope_north = (terrain.height_or_paper(east, north + 0.5)
                                - terrain.height_or_paper(east, north - 0.5))
                                / 1.0;
                            let normal = [-slope_east, -slope_north, 1.0];
                            let length = |vector: [f64; 3]| {
                                vector.iter().map(|part| part * part).sum::<f64>().sqrt()
                            };
                            let sine = (direction
                                .iter()
                                .zip(normal)
                                .map(|(a, b)| a * b)
                                .sum::<f64>()
                                / (length(direction) * length(normal)))
                            .abs();
                            assert!(sine < 0.3, "a miss that is not a graze: sine {sine}, {hit:?} for {east},{north},{up} from {origin:?}");
                            grazed += 1;
                        }
                    }
                }
            }
        }
        assert!(grazed * 10 < seen, "{grazed} grazes of {seen} seen");
        assert!(seen > 300, "{seen} points seen");
        assert!(hidden > 20, "{hidden} points hidden behind something");
        assert!(on_a_slope > 100, "{on_a_slope} on slopes");
    }

    #[test]
    fn the_top_of_the_highest_hill_is_pointed_at_to_a_few_centimetres_from_every_side() {
        let terrain = started_terrain();
        let (_, (east, north, top)) = highest_piece();
        for turn in [0.0, 90.0, 180.0, 270.0] {
            let camera = Camera::centred(page(), area(), (east, north), 120.0, 60.0, turn);
            let hit = pixel_ray_round_trip(&camera, terrain, east, north, top).unwrap();
            assert!(
                (hit[0] - east).hypot(hit[1] - north) < 0.05,
                "{turn}: {hit:?}"
            );
            assert!((hit[2] - top).abs() < 0.05);
        }
    }

    #[test]
    fn a_ray_that_goes_over_the_edge_of_the_map_lands_on_the_paper() {
        let terrain = started_terrain();
        // far from every chunk there is nothing but the paper
        let camera = Camera::centred(page(), area(), (800.0, 800.0), 160.0, 55.0, 30.0);
        for (x, y) in [(820.0, 450.0), (300.0, 700.0), (1300.0, 100.0)] {
            let (origin, direction) = camera.ray(x, y);
            let hit = terrain.hit(origin, direction).unwrap();
            let flat = camera.ground_at(x, y).unwrap();
            assert_eq!(hit[2], 0.0);
            assert!((hit[0] - flat.0).hypot(hit[1] - flat.1) < 1e-6);
        }
        // and with no terrain at all
        assert!(Terrain::new().is_empty());
        let (origin, direction) = camera.ray(820.0, 450.0);
        let flat = camera.ground_at(820.0, 450.0).unwrap();
        let hit = Terrain::new().hit(origin, direction).unwrap();
        assert!((hit[0] - flat.0).hypot(hit[1] - flat.1) < 1e-6);
    }

    #[test]
    fn a_ray_that_does_not_go_down_or_starts_under_the_paper_hits_nothing() {
        let terrain = started_terrain();
        assert_eq!(terrain.hit([0.0, 0.0, 50.0], [1.0, 0.0, 0.0]), None);
        assert_eq!(terrain.hit([0.0, 0.0, 50.0], [1.0, 0.0, 0.5]), None);
        assert_eq!(terrain.hit([0.0, 0.0, -1.0], [0.0, 0.0, -1.0]), None);
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn a_ray_from_inside_the_ground_lands_where_it_starts() {
        let terrain = started_terrain();
        let (_, (east, north, top)) = highest_piece();
        let hit = terrain
            .hit([east, north, top - 1.0], [0.3, 0.1, -1.0])
            .unwrap();
        assert_eq!([hit[0], hit[1]], [east, north]);
    }

    #[test]
    fn the_highest_ground_is_the_highest_sample() {
        let terrain = started_terrain();
        let (_, (_, _, top)) = highest_piece();
        assert!((terrain.highest() - top).abs() < 1e-6);
        assert_eq!(Terrain::new().highest(), 0.0);
        assert_eq!(Terrain::new().height(10.0, 10.0), None);
        assert_eq!(Terrain::new().height_or_paper(10.0, 10.0), 0.0);
    }

    #[test]
    fn the_tallest_thing_is_a_crown_top_or_the_ground_and_a_chunk_says_how_far_its_crowns_reach() {
        let terrain = started_terrain();
        let pieces = crate::fixtures::started_pieces();
        let mut best = terrain.highest();
        for (piece, _) in pieces.fingerprints() {
            let trees = pieces.trees(piece);
            for tree in trees {
                let top = terrain.height_or_paper(tree.east(), tree.north()) + tree.height();
                best = best.max(top);
            }
            match terrain.crown_reach(piece) {
                Some(reach) => {
                    assert!(!trees.is_empty());
                    let widest = trees.iter().map(StandingTree::radius).fold(0.0, f64::max);
                    assert_eq!(reach, widest);
                }
                None => assert!(trees.is_empty()),
            }
        }
        assert!((terrain.tallest() - best).abs() < 1e-9);
        assert!(
            terrain.tallest() > terrain.highest(),
            "a tree stands taller than the ground here"
        );
        assert_eq!(Terrain::new().tallest(), 0.0);
        assert_eq!(Terrain::new().crown_reach(Piece::new(0, 0)), None);
    }

    #[test]
    fn a_chunk_that_goes_takes_its_trees_with_it() {
        let pieces = crate::fixtures::started_pieces();
        let (piece, _) = pieces
            .fingerprints()
            .find(|(piece, _)| !pieces.trees(*piece).is_empty())
            .unwrap();
        let mut terrain = Terrain::new();
        assert!(terrain.trees(piece).is_none());
        terrain.insert(piece, &Land::of(pieces, piece).unwrap());
        assert_eq!(terrain.trees(piece).unwrap(), pieces.trees(piece));
        assert!(terrain.tallest() > 0.0);
        terrain.remove(piece);
        assert!(terrain.trees(piece).is_none());
        assert_eq!(terrain.tallest(), 0.0);
    }
}
