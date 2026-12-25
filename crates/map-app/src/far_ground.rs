//! A far chunk's ground as few triangles, by its size on the screen: which of the chunk's samples are its points, and
//! the triangles between them. Pure; `grounds_gpu.rs` holds what is made here.
//!
//! A mesh is made for a level of `terrain::STRIDES`, the metres of a cell that is at most `GROUND_CELL_PIXELS` on the
//! screen (`terrain::mesh_stride`). The chunk is cut in four again and again (as `even_ground.rs` cuts a level one) until
//! a square may be drawn as one:
//!
//! - a square where every point is the same ground and lies within `CURVE_PIXELS` of the square's own surface: what is
//!   drawn is what the cells would have drawn;
//! - a cell of the level, whatever its ground is, for it is a few pixels across. In a chunk with a part left out, at the
//!   map's rim, only the first holds: the rim is seen against the paper, and its cells were a metre at every distance.
//!
//! **No crack opens.** Which points a side of a chunk has is worked out from the samples on that side alone, which both
//! its chunks hold, and from a level (`side_points`); the finer level's points hold the coarser's. So a mesh has, for
//! each of its sides, triangles for each level that may lie beside it, and is drawn with those of the finer of the two.
//! It says which points those are, and where the two do not say the same (a mark the two chunks have otherwise at a sample
//! they share, a part left out, an edit that one of them has and the other has not yet) both draw every metre
//! (`Runs::beside`).

use std::ops::Range;

use atrium_tiles::Heights;

use crate::by_size::Steps;
use crate::even_ground::{self, Square};
use crate::ground::Ground;
use crate::terrain::{GroundMesh, MeshVertex, CELLS, GROUND_CELL_PIXELS, STRIDES};

const ACROSS: usize = Heights::ACROSS;

/// How many pixels the ground may lie off a square drawn as one, and off a chunk's side between two of its points
/// (`by_size.rs`).
const CURVE_PIXELS: f64 = Steps::USUAL.curve;

/// The metres of `pixels` on the ground a chunk has a cell of `stride` metres for, where that is nearest the eye.
fn metres(pixels: f64, stride: usize) -> f32 {
    (pixels * stride as f64 / GROUND_CELL_PIXELS) as f32
}

/// The sides of a chunk, in the order `Runs` has their triangles in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    North,
    East,
    South,
    West,
}

impl Side {
    pub const ALL: [Side; 4] = [Side::North, Side::East, Side::South, Side::West];

    fn opposite(self) -> Side {
        match self {
            Side::North => Side::South,
            Side::East => Side::West,
            Side::South => Side::North,
            Side::West => Side::East,
        }
    }

    /// The columns and rows from a chunk to the one beside it there (rows go south).
    pub fn step(self) -> (i32, i32) {
        match self {
            Side::North => (0, -1),
            Side::East => (1, 0),
            Side::South => (0, 1),
            Side::West => (-1, 0),
        }
    }

    /// The sample `along` metres along the side, from the west or the north.
    fn sample(self, along: usize) -> usize {
        match self {
            Side::North => along,
            Side::East => along * ACROSS + CELLS,
            Side::South => CELLS * ACROSS + along,
            Side::West => along * ACROSS,
        }
    }

    /// How far along the side a sample of it is.
    fn along(self, point: usize) -> usize {
        match self {
            Side::North | Side::South => point % ACROSS,
            Side::East | Side::West => point / ACROSS,
        }
    }

    /// The sample so many metres into the chunk from one on the side.
    fn inward(self, point: usize, metres: usize) -> usize {
        match self {
            Side::North => point + metres * ACROSS,
            Side::East => point - metres,
            Side::South => point - metres * ACROSS,
            Side::West => point + metres,
        }
    }

    /// The side both points lie on, if one.
    fn of(one: usize, other: usize) -> Option<Side> {
        let place = |point: usize| (point % ACROSS, point / ACROSS);
        let on = |(column, row): (usize, usize), side| match side {
            Side::North => row == 0,
            Side::East => column == CELLS,
            Side::South => row == CELLS,
            Side::West => column == 0,
        };
        Side::ALL
            .into_iter()
            .find(|side| on(place(one), *side) && on(place(other), *side))
    }
}

/// A chunk's far mesh.
#[derive(Debug, Clone, PartialEq)]
pub struct FarGround {
    /// The samples that are its points, by their number in the full grid.
    pub points: Vec<u16>,
    /// The corners of its triangles, by their number in `points`: those inside, then each side's.
    pub indices: Vec<u16>,
    pub runs: Runs,
}

/// Which of a far mesh's triangles are where.
#[derive(Debug, Clone, PartialEq)]
pub struct Runs {
    inside: Range<u32>,
    /// The triangles at each side for a chunk beside it of each of `STRIDES`; those coarser than its own are its own.
    sides: [[Range<u32>; STRIDES.len()]; 4],
    /// Which metres of each side have a point there, a bit each from its beginning.
    points: [[u128; STRIDES.len()]; 4],
    /// The place of its own stride in `STRIDES`.
    own: usize,
}

/// What lies at a side of a far chunk.
#[derive(Debug, Clone, Copy)]
pub enum Beside<'a> {
    /// Nothing that is drawn.
    Nothing,
    /// A chunk in full, with every metre of its sides.
    Full,
    Far(&'a Runs),
}

/// The place of a stride in `STRIDES`.
fn level_of(stride: usize) -> usize {
    STRIDES
        .iter()
        .position(|held| *held == stride)
        .unwrap_or_else(|| unreachable!("{stride} is not one of STRIDES"))
}

/// Whether each metre along a side is one of its points where the finer of the two chunks there has a cell of
/// `stride` metres: a point every `stride`, and every metre of a cell in which the ground bends or becomes another. It
/// holds what every coarser level has too, so that a square of the coarser chunk has its corners among them.
/// `sample` is the one so many metres along.
fn side_points<'a>(sample: impl Fn(usize) -> &'a MeshVertex, stride: usize) -> Vec<bool> {
    let mut points = vec![false; ACROSS];
    for step in STRIDES.into_iter().filter(|step| *step >= stride) {
        let most = metres(CURVE_PIXELS, step);
        for from in (0..CELLS).step_by(step) {
            let (first, last) = (sample(from), sample(from + step));
            points[from] = true;
            points[from + step] = true;
            let straight = (1..=step).all(|at| {
                let share = at as f32 / step as f32;
                let line = first.position[2] + (last.position[2] - first.position[2]) * share;
                let here = sample(from + at);
                (here.position[2] - line).abs() <= most && first.is_the_ground_of(here)
            });
            if !straight {
                points[from..=from + step].fill(true);
            }
        }
    }
    points
}

/// A triangle, turned as a cell's are; its first corner, whose ground the shader takes what it does not mix from, stays.
fn turned([a, b, c]: [usize; 3], corners: &mut Vec<usize>) {
    let place = |point: usize| ((point % ACROSS) as i64, (point / ACROSS) as i64);
    let (at, to_b, to_c) = (place(a), place(b), place(c));
    let turn = (to_b.0 - at.0) * (to_c.1 - at.1) - (to_b.1 - at.1) * (to_c.0 - at.0);
    corners.extend(if turn < 0 { [a, b, c] } else { [a, c, b] });
}

/// The chunk as its cutting asks about it.
struct Cut<'a> {
    vertices: &'a [MeshVertex],
    ground: &'a Ground,
    complete: bool,
    stride: usize,
}

impl Cut<'_> {
    fn squares(&self, square: Square, into: &mut Vec<Square>) {
        let Square { column, row, size } = square;
        if size == 1 {
            if self.ground.has_cell(column, row) {
                into.push(square);
            }
        } else if self.is_one(square) {
            into.push(square);
        } else {
            let half = size / 2;
            for (across, down) in [(0, 0), (half, 0), (0, half), (half, half)] {
                self.squares(
                    Square {
                        column: column + across,
                        row: row + down,
                        size: half,
                    },
                    into,
                );
            }
        }
    }

    fn is_one(&self, square: Square) -> bool {
        let Square { column, row, size } = square;
        if self.complete && size <= self.stride {
            return true;
        }
        let whole = self.complete
            || (row..row + size)
                .all(|row| (column..column + size).all(|column| self.ground.has_cell(column, row)));
        whole
            && self.is_the_same_ground(square)
            && self.lies_within(square, metres(CURVE_PIXELS, self.stride))
    }

    fn is_the_same_ground(&self, square: Square) -> bool {
        let first = &self.vertices[square.point(0, 0)];
        (0..=square.size).all(|down| {
            (0..=square.size)
                .all(|across| first.looks_as(&self.vertices[square.point(across, down)]))
        })
    }

    /// Whether every sample of the square is within `most` metres of the surface over its corners.
    fn lies_within(&self, square: Square, most: f32) -> bool {
        let size = square.size;
        let height =
            |across: usize, down: usize| self.vertices[square.point(across, down)].position[2];
        let (north_west, north_east) = (height(0, 0), height(size, 0));
        let (south_west, south_east) = (height(0, size), height(size, size));
        (0..=size).all(|down| {
            let share = down as f32 / size as f32;
            let west = north_west + (south_west - north_west) * share;
            let east = north_east + (south_east - north_east) * share;
            (0..=size).all(|across| {
                let surface = west + (east - west) * across as f32 / size as f32;
                (height(across, down) - surface).abs() <= most
            })
        })
    }
}

impl FarGround {
    /// The mesh of the chunk of `full`, whose heights are `ground`'s, with a cell every `stride` metres, more than 1.
    pub fn of(full: &GroundMesh, ground: &Ground, stride: usize) -> FarGround {
        let (vertices, complete) = (&full.vertices, full.complete);
        let own = level_of(stride);
        // which points each side has beside a chunk of each level up to its own
        let held_by: Vec<[Vec<bool>; 4]> = STRIDES[..=own]
            .iter()
            .map(|beside| {
                Side::ALL.map(|side| {
                    if complete {
                        side_points(|at| &vertices[side.sample(at)], *beside)
                    } else {
                        vec![true; ACROSS]
                    }
                })
            })
            .collect();
        let cut = Cut {
            vertices,
            ground,
            complete,
            stride,
        };
        let mut squares = Vec::new();
        cut.squares(
            Square {
                column: 0,
                row: 0,
                size: CELLS,
            },
            &mut squares,
        );

        // the points inside the chunk that a square's side must keep: the squares' corners, and the outline of what is
        // left out, which the map's rim stands along
        let mut kept = vec![false; ACROSS * ACROSS];
        for square in &squares {
            for (across, down) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                kept[square.point(across * square.size, down * square.size)] = true;
            }
        }
        if !complete {
            for cell in 0..CELLS * CELLS {
                let (column, row) = (cell % CELLS, cell / CELLS);
                if !ground.has_cell(column, row) {
                    let cell = Square {
                        column,
                        row,
                        size: 1,
                    };
                    for (across, down) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        kept[cell.point(across, down)] = true;
                    }
                }
            }
        }

        let mut inside: Vec<usize> = Vec::new();
        let mut at_sides: [Vec<Vec<usize>>; 4] = std::array::from_fn(|_| vec![Vec::new(); own + 1]);
        let mut round = Vec::new();
        for square in &squares {
            let Square { column, row, size } = *square;
            let at_a_side =
                row == 0 || column == 0 || row + size == CELLS || column + size == CELLS;
            if size == 1 || !at_a_side {
                even_ground::triangles(*square, |point| kept[point], &mut round, &mut inside);
                continue;
            }
            // the triangles on a side of the chunk are that side's: a fan from the square's inner corner nearest the
            // side's beginning, or from its middle where the square's other edges have points of their own
            let edges = square.edges();
            let side_of = |edge: &[usize]| Side::of(edge[0], edge[size]);
            let at_sides_of_it = edges.iter().filter(|edge| side_of(edge).is_some()).count();
            let plain = at_sides_of_it <= 2
                && edges
                    .iter()
                    .filter(|edge| side_of(edge).is_none())
                    .all(|edge| !edge[1..size].iter().any(|point| kept[*point]));
            let middle = square.point(size / 2, size / 2);
            for edge in &edges {
                let Some(side) = side_of(edge) else {
                    if !plain {
                        even_ground::fan(middle, edge, |point| kept[point], &mut inside);
                    }
                    continue;
                };
                // along the side from its beginning
                let mut edge = edge.clone();
                if side.along(edge[0]) > side.along(edge[size]) {
                    edge.reverse();
                }
                let (first, last) = (side.inward(edge[0], size), side.inward(edge[size], size));
                let apex = if !plain {
                    middle
                } else if at_sides_of_it > 1 && side.along(edge[0]) == 0 {
                    last
                } else {
                    first
                };
                if plain && at_sides_of_it == 1 {
                    turned([edge[size], first, last], &mut inside);
                }
                for (level, of_level) in held_by.iter().enumerate() {
                    let into = &mut at_sides[side as usize][level];
                    let mut from = edge[0];
                    for point in &edge[1..] {
                        if of_level[side as usize][side.along(*point)] {
                            turned([from, apex, *point], into);
                            from = *point;
                        }
                    }
                }
            }
        }

        let mut place = vec![u16::MAX; ACROSS * ACROSS];
        let mut points = Vec::new();
        let mut indices = Vec::new();
        let mut put = |corners: &[usize]| {
            let first = indices.len() as u32;
            indices.extend(corners.iter().map(|point| {
                if place[*point] == u16::MAX {
                    place[*point] = points.len() as u16;
                    points.push(*point as u16);
                }
                place[*point]
            }));
            first..indices.len() as u32
        };
        // its own level's sides come right after the inside, so that a chunk among others as far is one draw
        let inside = put(&inside);
        let own_sides = [0, 1, 2, 3].map(|side| put(&at_sides[side][own]));
        let sides = [0, 1, 2, 3].map(|side| {
            std::array::from_fn(|level| {
                if level < own {
                    put(&at_sides[side][level])
                } else {
                    own_sides[side].clone()
                }
            })
        });
        FarGround {
            points,
            indices,
            runs: Runs {
                inside,
                sides,
                points: Side::ALL.map(|side| {
                    std::array::from_fn(|level| bits(&held_by[level.min(own)][side as usize]))
                }),
                own,
            },
        }
    }
}

/// A bit for each metre of a side but its last, which every side has.
fn bits(points: &[bool]) -> u128 {
    points[..CELLS]
        .iter()
        .enumerate()
        .fold(0, |bits, (at, point)| bits | u128::from(*point) << at)
}

impl Runs {
    /// The triangles to draw it with where this lies at its sides (`Side::ALL`): runs of `FarGround::indices`, one for
    /// most chunks.
    pub fn beside(&self, beside: [Beside; 4]) -> Vec<Range<u32>> {
        let mut runs = vec![self.inside.clone()];
        for (side, beside) in Side::ALL.into_iter().zip(beside) {
            let next = self.sides[side as usize][self.level_at(side, beside)].clone();
            match runs.last_mut() {
                Some(last) if last.end == next.start => last.end = next.end,
                _ => runs.push(next),
            }
        }
        runs.retain(|run| !run.is_empty());
        runs
    }

    /// The level whose points its side has there: that of the finer of the two, if both have the same points at it.
    fn level_at(&self, side: Side, beside: Beside) -> usize {
        match beside {
            Beside::Nothing => self.own,
            Beside::Full => 0,
            Beside::Far(other) => {
                let level = self.own.min(other.own);
                let theirs = other.points[side.opposite() as usize][level];
                if self.points[side as usize][level] == theirs {
                    level
                } else {
                    0
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::Arc;

    use atrium_tiles::Piece;

    use super::*;
    use crate::fixtures::started_pieces;
    use crate::land::Land;
    use crate::terrain::complete_indices;

    fn far(ground: &Ground, stride: usize) -> FarGround {
        FarGround::of(
            &GroundMesh::of(Piece::new(0, 0), ground, false),
            ground,
            stride,
        )
    }

    fn place(point: usize) -> (i64, i64) {
        ((point % ACROSS) as i64, (point / ACROSS) as i64)
    }

    /// Its triangles beside these, the corners as numbers of the grid's samples.
    fn triangles(far: &FarGround, beside: [Beside; 4]) -> Vec<[usize; 3]> {
        far.runs
            .beside(beside)
            .into_iter()
            .flat_map(|run| &far.indices[run.start as usize..run.end as usize])
            .map(|index| usize::from(far.points[usize::from(*index)]))
            .collect::<Vec<_>>()
            .chunks(3)
            .map(|corners| [corners[0], corners[1], corners[2]])
            .collect()
    }

    /// The points on a side of the chunk, metres along it, after a check that every cell is covered once by triangles
    /// that turn as a cell's, and that every edge inside is between two of them, but round what is left out.
    fn sides(triangles: &[[usize; 3]], cells: usize, complete: bool) -> [Vec<usize>; 4] {
        let mut edges = BTreeMap::new();
        let mut area = 0;
        for corners in triangles {
            let [a, b, c] = corners.map(place);
            let turn = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
            assert!(turn < 0, "{a:?} {b:?} {c:?} turns as a cell's");
            area -= turn;
            for (from, to) in [(0, 1), (1, 2), (2, 0)] {
                let (from, to) = (corners[from], corners[to]);
                *edges.entry((from.min(to), from.max(to))).or_insert(0) += 1;
            }
        }
        assert_eq!(area, 2 * cells as i64);
        let mut sides: [Vec<usize>; 4] = Default::default();
        for ((from, to), count) in edges {
            match Side::of(from, to) {
                Some(side) => {
                    assert_eq!(count, 1);
                    for point in [from, to] {
                        sides[side as usize].push(side.along(point));
                    }
                }
                None => {
                    let length = {
                        let (a, b) = (place(from), place(to));
                        (a.0 - b.0).abs() + (a.1 - b.1).abs()
                    };
                    // along what is left out the outline keeps every metre
                    assert!(
                        count == 2 || (!complete && length == 1),
                        "{from} {to} {count}"
                    );
                }
            }
        }
        for side in &mut sides {
            side.sort_unstable();
            side.dedup();
        }
        sides
    }

    fn cells(ground: &Ground) -> usize {
        (0..CELLS * CELLS)
            .filter(|cell| ground.has_cell(cell % CELLS, cell / CELLS))
            .count()
    }

    /// A hill, a cliff that runs out over the east side, and level ground north of both.
    fn land() -> Ground {
        Ground::from_fn(|column, row| {
            let (east, south) = (column as f32, row as f32);
            let hill = 6.0 * (-((east - 40.0).powi(2) + (south - 90.0).powi(2)) / 400.0).exp();
            let cliff = if south > 60.0 + 5.0 * (east / 9.0).sin() && east > 70.0 {
                20.0
            } else {
                0.0
            };
            hill + cliff
        })
    }

    #[test]
    fn level_ground_is_a_few_triangles_and_a_cell_is_the_most_a_side_leaves_out() {
        let ground = Ground::from_fn(|_, _| 0.0);
        for stride in [2, 4, 8] {
            let mesh = far(&ground, stride);
            let alone = [Beside::Nothing; 4];
            let drawn = triangles(&mesh, alone);
            assert_eq!(drawn.len(), 4 * CELLS / stride);
            let every: Vec<usize> = (0..=CELLS).step_by(stride).collect();
            assert_eq!(
                sides(&drawn, CELLS * CELLS, true),
                [0; 4].map(|_| every.clone())
            );
            assert_eq!(mesh.runs.beside(alone).len(), 1, "one draw");
            let coarser = far(&ground, 8);
            assert_eq!(
                mesh.runs.beside([Beside::Far(&coarser.runs); 4]),
                mesh.runs.beside(alone)
            );
        }
    }

    #[test]
    fn a_far_mesh_has_no_crack_and_a_side_keeps_every_metre_of_a_cliff() {
        let ground = land();
        for stride in [2, 4, 8] {
            let mesh = far(&ground, stride);
            for beside in [
                [Beside::Nothing; 4],
                [Beside::Full; 4],
                [
                    Beside::Full,
                    Beside::Nothing,
                    Beside::Far(&mesh.runs),
                    Beside::Full,
                ],
            ] {
                let drawn = triangles(&mesh, beside);
                assert!(drawn.len() < complete_indices().len() / 3);
                sides(&drawn, CELLS * CELLS, true);
            }
            let own = sides(&triangles(&mesh, [Beside::Nothing; 4]), CELLS * CELLS, true);
            let east = &own[Side::East as usize];
            assert!(east.windows(2).any(|pair| pair[1] == pair[0] + 1));
            // (a side's points at a level hold those of the coarser: all of the cell of 8 m the cliff is in)
            assert!(east.len() <= CELLS / stride + 1 + 8, "{}", east.len());
        }
    }

    #[test]
    fn two_chunks_that_do_not_have_the_same_points_on_their_side_both_draw_every_metre() {
        let (level, cliff) = (far(&Ground::from_fn(|_, _| 0.0), 8), far(&land(), 8));
        for (one, other, side) in [(&level, &cliff, Side::West), (&cliff, &level, Side::East)] {
            let drawn = triangles(one, [Beside::Far(&other.runs); 4]);
            assert_eq!(
                sides(&drawn, CELLS * CELLS, true)[side as usize].len(),
                ACROSS
            );
        }
    }

    /// A chunk with a hole has the hole's outline by the metre and is coarse where it is the same ground.
    #[test]
    fn a_chunk_with_a_part_left_out_keeps_its_outline() {
        let ground = Ground::from_fn(|column, row| if column + row < 60 { f32::NAN } else { 0.0 });
        let drawn = triangles(&far(&ground, 8), [Beside::Nothing; 4]);
        sides(&drawn, cells(&ground), false);
        assert!(drawn.len() < 2000, "{}", drawn.len());
    }

    /// The two ends of every cell the ground has at a side.
    fn by_the_metre(ground: &Ground, side: Side) -> Vec<usize> {
        let mut points: Vec<usize> = (0..CELLS)
            .filter(|at| match side {
                Side::North => ground.has_cell(*at, 0),
                Side::East => ground.has_cell(CELLS - 1, *at),
                Side::South => ground.has_cell(*at, CELLS - 1),
                Side::West => ground.has_cell(0, *at),
            })
            .flat_map(|at| [at, at + 1])
            .collect();
        points.dedup();
        points
    }

    /// The rule two chunks meet by, over a map's own land with all its marks.
    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn chunks_side_by_side_have_the_same_points_on_their_side_at_any_two_levels() {
        let pieces = started_pieces();
        let meshes: BTreeMap<Piece, (Arc<Ground>, [FarGround; 3])> = pieces
            .fingerprints()
            .filter_map(|(piece, _)| {
                let ground = Land::of(pieces, piece)?.heights;
                let far = [2, 4, 8].map(|stride| far(&ground, stride));
                Some((piece, (ground, far)))
            })
            .collect();
        let (mut met, mut coarse) = (0, 0);
        for (piece, (here, mine)) in &meshes {
            for side in [Side::East, Side::South] {
                let (columns, rows) = side.step();
                let beside = Piece::new(piece.column() + columns, piece.row() + rows);
                let Some((there, theirs)) = meshes.get(&beside) else {
                    continue;
                };
                for (one, other) in [(0, 0), (1, 1), (2, 2), (0, 2), (2, 1)] {
                    let of = |mesh: &FarGround, beside: &FarGround, ground: &Ground, side: Side| {
                        let count = cells(ground);
                        let drawn = triangles(mesh, [Beside::Far(&beside.runs); 4]);
                        sides(&drawn, count, count == CELLS * CELLS)[side as usize].clone()
                    };
                    let (mine, theirs) = (&mine[one], &theirs[other]);
                    let points = of(mine, theirs, here, side);
                    let beside = of(theirs, mine, there, side.opposite());
                    if [here, there].map(|ground| cells(ground)) == [CELLS * CELLS; 2] {
                        assert_eq!(points, beside, "{piece:?} {side:?} {one} {other}");
                    } else {
                        // at the rim the ground of the one may go on past the other's: each has every metre of its own
                        assert_eq!(points, by_the_metre(here, side), "{piece:?} {side:?}");
                        assert_eq!(beside, by_the_metre(there, side.opposite()), "{piece:?}");
                    }
                    met += 1;
                    coarse += usize::from(points.len() < ACROSS / 2 + 10);
                }
            }
        }
        assert!(met > 100 && coarse * 3 > met, "{coarse} of {met}");
    }
}
