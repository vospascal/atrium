//! A chunk's triangles where its ground is even: a square of cells that lies level and is the same ground at every
//! point (the open water above all, whose shader is the dearest there is) is drawn as a few large triangles in place of
//! two a metre. What is drawn is the same: every number the shader is given is the same over the square but the place,
//! which goes evenly. What it saves is pixels shaded twice: the GPU shades blocks of two by two pixels, and along
//! every triangle's side a block is shaded for each of the two triangles it lies in.
//!
//! No crack opens: a square's side keeps every point that a smaller square or a cell beside it has a corner on, and
//! a chunk's side keeps all of its points. A far chunk is cut in squares the same way, by more than that
//! (`far_ground.rs`).

use atrium_tiles::Heights;

use crate::terrain::CELLS;

/// The most cells along a side of a square drawn as one: at 16 its sides are few beside its pixels already.
const MOST: usize = 16;

const ACROSS: usize = Heights::ACROSS;

/// The triangles of the cells that are `wanted` (column, row), each once and turned as a full cell's: a cell its own two
/// (`terrain::complete_indices`), but where all the points of a square are the `same` as each other (the numbers of
/// two vertices), few for the whole square. None if they are more than `most` corners, which on land that is nowhere
/// even is known before any triangle is made.
pub fn indices(
    wanted: impl Fn(usize, usize) -> bool,
    same: impl Fn(usize, usize) -> bool,
    most: usize,
) -> Option<Vec<u16>> {
    let vertex = |column: usize, row: usize| row * ACROSS + column;
    // how large the square is that each cell is drawn in, 0 for a cell left out: a square of four even squares whose
    // points are the same is one
    let mut square = vec![0_usize; CELLS * CELLS];
    let mut even = vec![false; CELLS * CELLS];
    for row in 0..CELLS {
        for column in 0..CELLS {
            if wanted(column, row) {
                let first = vertex(column, row);
                square[row * CELLS + column] = 1;
                even[row * CELLS + column] = [first + 1, first + ACROSS, first + ACROSS + 1]
                    .into_iter()
                    .all(|other| same(first, other));
            }
        }
    }
    let mut size = 2;
    while size <= MOST {
        let half = size / 2;
        for row in (0..CELLS).step_by(size) {
            for column in (0..CELLS).step_by(size) {
                let at = |across: usize, down: usize| (row + down) * CELLS + column + across;
                // (even squares side by side share their points, so all four are the same ground)
                let whole = [(0, 0), (half, 0), (0, half), (half, half)]
                    .into_iter()
                    .all(|(across, down)| even[at(across, down)]);
                even[at(0, 0)] = whole;
                if whole {
                    for down in 0..size {
                        square[at(0, down)..at(size, down)].fill(size);
                    }
                }
            }
        }
        size *= 2;
    }

    let alone = square.iter().filter(|size| **size == 1).count();
    if alone * 6 > most {
        return None;
    }

    let corner_of = |column: usize, row: usize, size: usize| {
        column.is_multiple_of(size) && row.is_multiple_of(size)
    };
    let squares = || {
        (0..CELLS * CELLS).filter_map(|cell| {
            let (column, row, size) = (cell % CELLS, cell / CELLS, square[cell]);
            (size > 0 && corner_of(column, row, size)).then_some(Square { column, row, size })
        })
    };
    // the points a square's side must keep
    let mut kept = vec![false; ACROSS * ACROSS];
    for along in 0..ACROSS {
        for (column, row) in [(along, 0), (along, CELLS), (0, along), (CELLS, along)] {
            kept[vertex(column, row)] = true;
        }
    }
    for square in squares() {
        for (across, down) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            kept[square.point(across * square.size, down * square.size)] = true;
        }
    }

    let mut corners = Vec::new();
    let mut round = Vec::new();
    for square in squares() {
        triangles(square, |point| kept[point], &mut round, &mut corners);
    }
    (corners.len() <= most).then(|| corners.into_iter().map(|point| point as u16).collect())
}

/// A square of a chunk's cells: the column and the row of its north-west corner, and how many cells a side it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Square {
    pub column: usize,
    pub row: usize,
    pub size: usize,
}

impl Square {
    /// The number of the sample so many metres east and south of its corner.
    pub fn point(self, across: usize, down: usize) -> usize {
        (self.row + down) * ACROSS + self.column + across
    }

    /// The samples of each of its edges, round it from the north-west corner by the south-west, the south-east and the
    /// north-east, as a cell's triangles turn; each has both its corners.
    pub fn edges(self) -> [Vec<usize>; 4] {
        let size = self.size;
        [
            (0..=size).map(|step| self.point(0, step)).collect(),
            (0..=size).map(|step| self.point(step, size)).collect(),
            (0..=size)
                .map(|step| self.point(size, size - step))
                .collect(),
            (0..=size).map(|step| self.point(size - step, 0)).collect(),
        ]
    }
}

/// The triangles between a square's `middle` and the points of one of its edges that are `kept`.
pub fn fan(middle: usize, edge: &[usize], kept: impl Fn(usize) -> bool, corners: &mut Vec<usize>) {
    let mut from = edge[0];
    for point in edge[1..].iter().copied().filter(|point| kept(*point)) {
        corners.extend([middle, from, point]);
        from = point;
    }
}

/// The triangles of a square whose edges keep the points that are `kept`, its corners among them: two where it has no
/// others, else a fan round its middle. `round` is room to work in.
pub fn triangles(
    square: Square,
    kept: impl Fn(usize) -> bool,
    round: &mut Vec<usize>,
    corners: &mut Vec<usize>,
) {
    let size = square.size;
    round.clear();
    round.extend((0..size).map(|step| square.point(0, step)));
    round.extend((0..size).map(|step| square.point(step, size)));
    round.extend((0..size).map(|step| square.point(size, size - step)));
    round.extend((0..size).map(|step| square.point(size - step, 0)));
    round.retain(|point| kept(*point));
    if let [north_west, south_west, south_east, north_east] = round[..] {
        corners.extend([north_west, south_west, south_east]);
        corners.extend([north_west, south_east, north_east]);
    } else {
        let middle = square.point(size / 2, size / 2);
        for (at, point) in round.iter().enumerate() {
            corners.extend([middle, *point, round[(at + 1) % round.len()]]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::complete_indices;

    /// `super::indices`, however many they are.
    fn indices(
        wanted: impl Fn(usize, usize) -> bool,
        same: impl Fn(usize, usize) -> bool,
    ) -> Vec<u16> {
        super::indices(wanted, same, usize::MAX).unwrap()
    }

    /// Every cell's two triangles' worth of ground is covered once, every triangle turns as a cell's, and every
    /// edge inside the chunk is between two triangles: no crack, no T.
    fn covers_once(indices: &[u16], cells: usize) {
        let place = |index: u16| {
            let index = usize::from(index) as i64;
            (index % ACROSS as i64, index / ACROSS as i64)
        };
        let mut edges = std::collections::BTreeMap::new();
        let mut area = 0;
        for corners in indices.chunks(3) {
            let [a, b, c] = [corners[0], corners[1], corners[2]].map(place);
            let turn = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
            assert!(turn < 0, "{a:?} {b:?} {c:?} turns as a cell's");
            area -= turn;
            for (from, to) in [(a, b), (b, c), (c, a)] {
                *edges.entry((from.min(to), from.max(to))).or_insert(0) += 1;
            }
        }
        assert_eq!(area, 2 * cells as i64);
        let last = CELLS as i64;
        for ((from, to), count) in edges {
            let on_a_side = (from.0 == to.0 && (from.0 == 0 || from.0 == last))
                || (from.1 == to.1 && (from.1 == 0 || from.1 == last));
            if on_a_side {
                assert_eq!(
                    (to.0 - from.0) + (to.1 - from.1),
                    1,
                    "a side keeps its points"
                );
            }
            if cells == CELLS * CELLS {
                assert_eq!(count, if on_a_side { 1 } else { 2 }, "{from:?} {to:?}");
            }
        }
    }

    #[test]
    fn ground_with_nothing_even_is_the_full_mesh() {
        assert_eq!(indices(|_, _| true, |_, _| false), complete_indices());
    }

    #[test]
    fn more_triangles_than_asked_for_are_none() {
        let full = CELLS * CELLS * 6;
        assert!(super::indices(|_, _| true, |_, _| false, full).is_some());
        assert!(super::indices(|_, _| true, |_, _| false, full - 1).is_none());
        assert!(super::indices(|_, _| true, |_, _| true, 600).is_none());
    }

    #[test]
    fn a_level_sea_is_a_few_triangles_and_its_sides_keep_every_point() {
        let sea = indices(|_, _| true, |_, _| true);
        covers_once(&sea, CELLS * CELLS);
        assert!(sea.len() * 30 < complete_indices().len(), "{}", sea.len());
    }

    #[test]
    fn a_shore_through_a_chunk_has_no_crack_and_its_land_every_cell() {
        // the sea below a wavy shore, each point of the land its own ground
        let is_land = |point: usize| {
            let (column, row) = (point % ACROSS, point / ACROSS);
            (row as f64) < 50.0 + 20.0 * (column as f64 / 9.0).sin()
        };
        let mixed = indices(
            |_, _| true,
            |one, other| one == other || !(is_land(one) || is_land(other)),
        );
        covers_once(&mixed, CELLS * CELLS);
        let land_cells = (0..CELLS * CELLS)
            .filter(|cell| is_land(cell / CELLS * ACROSS + cell % CELLS))
            .count();
        assert!(mixed.len() / 6 > land_cells);
        assert!(mixed.len() < complete_indices().len() / 2 + land_cells * 3);
    }

    #[test]
    fn a_cell_left_out_is_in_no_triangle() {
        let hole = |column: usize, row: usize| !((40..45).contains(&column) && row == 33);
        covers_once(&indices(hole, |_, _| true), CELLS * CELLS - 5);
    }
}
