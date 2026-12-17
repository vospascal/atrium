//! The flow of the water through a basin of square cells, depth-averaged and
//! ideal. Pure: it reads a list of cells and what is beside each, and no geometry.
//!
//! The water has a velocity potential, `speed = -grad(phi)`, and the volume that
//! enters a cell is the volume that leaves it. A face between two cells carries
//! `depth * (phi_a - phi_b)` cubic metres a second (the speed along the face
//! times the depth times the side of a cell, which cancels the side), so
//!
//! ```text
//! sum over the faces of a cell of  k (phi_cell - phi_beside)  =  what is put in
//! ```
//!
//! with `k` the depth at the face (the harmonic mean of the two cells' depths).
//! The banks let nothing through (no term). Where the basin is open to the sea
//! the face is held at phi = 0, half a cell from the middle of the cell: that is
//! the outlet, and takes whatever arrives. Where a river comes onto the map the
//! face has a prescribed speed into the basin, so the water put in there is that
//! speed times the depth times the side. Where a line ends in it the water is put
//! in, or taken out, at the cells at its end (`Cell::source`, `Cell::held`).
//!
//! Solved by conjugate gradients with the diagonal as preconditioner. The matrix
//! is symmetric and positive definite when at least one face or cell is held, so it
//! converges; with nothing held there is no outlet, the water has nowhere to go
//! and the answer is that it stands still (`None`).

/// What lies beyond a face of a cell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Beyond {
    /// Another cell of the basin, by its index.
    Cell(usize),
    /// A bank: nothing passes.
    Bank,
    /// The outlet: open water held at phi = 0 half a cell away.
    Outlet,
    /// A river comes in here, at this speed in metres per second.
    Inflow(f64),
}

/// A cell of the basin.
#[derive(Clone, Copy, Debug)]
pub(super) struct Cell {
    /// How deep the water is, in metres.
    pub(super) depth: f64,
    /// What lies beyond its east, north, west and south faces, in that order.
    pub(super) beyond: [Beyond; 4],
    /// Cubic metres a second put into the cell by a line that ends in it; negative for one
    /// that takes water out and does not hold the cell at phi = 0.
    pub(super) source: f64,
    /// Whether the cell is held at phi = 0: a line that leaves the basin takes whatever comes.
    pub(super) held: bool,
}

/// The side of a cell in metres and the velocity, along each axis, at the four faces of
/// every cell: east and west along x, north and south along y, each positive towards
/// east and north.
pub(super) struct Solved {
    pub(super) faces: Vec<[f64; 4]>,
}

pub(super) const EAST: usize = 0;
pub(super) const NORTH: usize = 1;
pub(super) const WEST: usize = 2;
pub(super) const SOUTH: usize = 3;

/// How small the residual has to be, against what is put in: a hundred thousandth. The speeds that come
/// out are right to far better than the depth of a lake is known.
const TOLERANCE: f64 = 1e-5;

/// What the iteration reads of a cell.
struct Row {
    diagonal: f64,
    preconditioner: f64,
    conductances: [f64; 4],
    others: [usize; 4],
}

/// The harmonic mean of two depths: the depth a face carries.
fn between(one: f64, other: f64) -> f64 {
    2.0 * one * other / (one + other)
}

/// How much faster than the potential's slope the water runs at a face `depth` metres deep: 1 for
/// ideal water, and with the bed's `friction` the depth to the two thirds (Manning 1891), so that
/// shallow water is held back and the flow gathers where the water is deep. A constant factor would
/// not change the speeds, which the volume put in decides, so the depth is taken in metres.
fn running(depth: f64, friction: bool) -> f64 {
    if friction {
        depth.powf(2.0 / 3.0)
    } else {
        1.0
    }
}

/// Solves the basin of cells of `side` metres, of ideal water or with the bed's `friction`. `None`
/// when the water has no outlet or none is put in.
pub(super) fn solve(cells: &[Cell], side: f64, friction: bool) -> Option<Solved> {
    let count = cells.len();
    // What is put in each cell, in cubic metres a second.
    let put_in: Vec<f64> = cells
        .iter()
        .map(|cell| {
            cell.source
                + cell
                    .beyond
                    .iter()
                    .map(|beyond| match beyond {
                        Beyond::Inflow(speed) => speed * cell.depth * side,
                        _ => 0.0,
                    })
                    .sum::<f64>()
        })
        .collect();
    let has_outlet = cells
        .iter()
        .any(|cell| cell.held || cell.beyond.contains(&Beyond::Outlet));
    if !has_outlet || put_in.iter().all(|volume| *volume == 0.0) {
        return None;
    }

    // The matrix is made of the conductance of each face, `k`, and the cell beyond it. A held
    // cell keeps the potential 0 whatever is done to it (see `apply`), so it needs no special
    // case as a neighbour.
    let conductances: Vec<[f64; 4]> = cells
        .iter()
        .map(|cell| {
            cell.beyond.map(|beyond| match beyond {
                Beyond::Cell(other) => {
                    let depth = between(cell.depth, cells[other].depth);
                    depth * running(depth, friction)
                }
                Beyond::Outlet => 2.0 * cell.depth * running(cell.depth, friction),
                Beyond::Bank | Beyond::Inflow(_) => 0.0,
            })
        })
        .collect();
    // What the loop reads of a cell lies together: the diagonal, the preconditioner, and the four
    // faces' conductance and the cell beyond each. A face with no cell beyond points at the slot after
    // the last cell, which holds 0 for ever and has a conductance of 0, so it takes exactly nothing from
    // the sum (x - 0 * 0 is x to the bit) and the loop needs no test. A held cell keeps the potential
    // 0 whatever is done to it, so its row is the identity.
    let rows: Vec<Row> = (0..count)
        .map(|index| {
            let held = cells[index].held;
            let diagonal: f64 = conductances[index].iter().sum();
            let mut row = Row {
                diagonal: if held { 1.0 } else { diagonal },
                preconditioner: if held || diagonal <= 0.0 {
                    1.0
                } else {
                    1.0 / diagonal
                },
                conductances: [0.0; 4],
                others: [count; 4],
            };
            if !held {
                for (face, beyond) in cells[index].beyond.iter().enumerate() {
                    if let Beyond::Cell(other) = beyond {
                        row.conductances[face] = conductances[index][face];
                        row.others[face] = *other;
                    }
                }
            }
            row
        })
        .collect();
    let rhs: Vec<f64> = (0..count)
        .map(|index| {
            if cells[index].held {
                0.0
            } else {
                put_in[index]
            }
        })
        .collect();

    // the unknowns and the vectors of the iteration have the extra slot that stays 0
    let mut potential = vec![0.0; count + 1];
    let mut residual = rhs.clone();
    residual.push(0.0);
    let mut preconditioned: Vec<f64> = rows
        .iter()
        .zip(&residual)
        .map(|(row, value)| value * row.preconditioner)
        .collect();
    preconditioned.push(0.0);
    let mut direction = preconditioned.clone();
    let mut progress: f64 = (0..count).fold(-0.0, |sum, index| {
        sum + residual[index] * preconditioned[index]
    });
    let mut residual_squared: f64 = rhs.iter().map(|value| value * value).sum();
    let start = residual_squared.sqrt();
    let mut applied = vec![0.0; count + 1];
    // Three passes over the cells an iteration, each adding its sums in the order of the cells: the
    // product with the matrix and the curvature, then the step, the residual, its square sum and the
    // preconditioned residual with its product, then the new direction.
    for _ in 0..(20 * count + 200) {
        if residual_squared.sqrt() <= TOLERANCE * start {
            break;
        }
        let mut curvature = -0.0;
        for ((row, own), applied) in rows.iter().zip(&direction).zip(applied.iter_mut()) {
            let mut sum = row.diagonal * own;
            for face in 0..4 {
                sum -= row.conductances[face] * direction[row.others[face]];
            }
            *applied = sum;
            curvature += own * sum;
        }
        if curvature <= 0.0 {
            break;
        }
        let step = progress / curvature;
        residual_squared = -0.0;
        let mut next = -0.0;
        for ((((potential, residual), preconditioned), (direction, applied)), row) in potential
            .iter_mut()
            .zip(residual.iter_mut())
            .zip(preconditioned.iter_mut())
            .zip(direction.iter().zip(applied.iter()))
            .zip(&rows)
        {
            *potential += step * direction;
            *residual -= step * applied;
            residual_squared += *residual * *residual;
            *preconditioned = *residual * row.preconditioner;
            next += *residual * *preconditioned;
        }
        let share = next / progress;
        progress = next;
        for (direction, preconditioned) in direction.iter_mut().zip(&preconditioned).take(count) {
            *direction = preconditioned + share * *direction;
        }
    }

    // The speed at each face, towards east and north.
    let faces = cells
        .iter()
        .enumerate()
        .map(|(index, cell)| {
            let mut velocity = [0.0; 4];
            for (face, beyond) in cell.beyond.iter().enumerate() {
                // Towards which way the face looks: +1 for east and north, -1 for west and south.
                let outward = if face == EAST || face == NORTH {
                    1.0
                } else {
                    -1.0
                };
                let leaving = match beyond {
                    Beyond::Cell(other) => {
                        let depth = between(cell.depth, cells[*other].depth);
                        running(depth, friction) * (potential[index] - potential[*other]) / side
                    }
                    Beyond::Outlet => {
                        running(cell.depth, friction) * potential[index] / (side / 2.0)
                    }
                    Beyond::Bank => 0.0,
                    // The water comes in: against the way the face looks.
                    Beyond::Inflow(speed) => -speed,
                };
                velocity[face] = outward * leaving;
            }
            velocity
        })
        .collect();
    Some(Solved { faces })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A straight channel of `columns` cells, `width` cells wide, `depth` metres deep, running
    /// east: the river comes in at its west end at `speed` and leaves by its east end into the sea.
    fn channel(columns: usize, width: usize, depth: f64, speed: f64) -> Vec<Cell> {
        let index = |column: usize, row: usize| row * columns + column;
        let mut cells = Vec::new();
        for row in 0..width {
            for column in 0..columns {
                let beside = |across: bool, forward: bool| -> Beyond {
                    let (column_of, row_of) = if across {
                        (column as i64 + if forward { 1 } else { -1 }, row as i64)
                    } else {
                        (column as i64, row as i64 + if forward { 1 } else { -1 })
                    };
                    if row_of < 0 || row_of >= width as i64 {
                        Beyond::Bank
                    } else if column_of < 0 {
                        Beyond::Inflow(speed)
                    } else if column_of >= columns as i64 {
                        Beyond::Outlet
                    } else {
                        Beyond::Cell(index(column_of as usize, row_of as usize))
                    }
                };
                cells.push(Cell {
                    depth,
                    beyond: [
                        beside(true, true),
                        beside(false, true),
                        beside(true, false),
                        beside(false, false),
                    ],
                    source: 0.0,
                    held: false,
                });
            }
        }
        cells
    }

    #[test]
    fn a_straight_channel_runs_at_the_speed_it_is_fed_at_from_end_to_end_and_not_at_its_banks() {
        let cells = channel(30, 5, 2.0, 0.5);
        let solved = solve(&cells, 4.0, false).expect("a channel with an inflow and an outlet");
        for (cell, faces) in cells.iter().zip(&solved.faces) {
            // East at every east face, and nothing through the banks.
            assert!((faces[EAST] - 0.5).abs() < 1e-6, "{faces:?}");
            assert!((faces[WEST] - 0.5).abs() < 1e-6, "{faces:?}");
            for face in [NORTH, SOUTH] {
                if cell.beyond[face] == Beyond::Bank {
                    assert_eq!(faces[face], 0.0);
                }
                assert!(faces[face].abs() < 1e-6, "{faces:?}");
            }
        }
    }

    #[test]
    fn the_same_discharge_runs_faster_in_a_narrow_stretch_and_slower_in_a_wide_one() {
        // Cells of a channel 4 wide, then 2 wide, then 4 wide again, all one depth.
        let (columns, wide, narrow) = (36usize, 4usize, 2usize);
        let width_at = |column: usize| {
            if (12..24).contains(&column) {
                narrow
            } else {
                wide
            }
        };
        let mut identity: Vec<Option<usize>> = Vec::new();
        let mut count = 0;
        for row in 0..wide {
            for column in 0..columns {
                let inside = row < width_at(column);
                identity.push(inside.then(|| {
                    count += 1;
                    count - 1
                }));
            }
        }
        let at = |column: i64, row: i64| -> Option<usize> {
            (column >= 0 && column < columns as i64 && row >= 0 && row < wide as i64)
                .then(|| identity[(row as usize) * columns + column as usize])
                .flatten()
        };
        let mut cells = vec![
            Cell {
                depth: 1.0,
                beyond: [Beyond::Bank; 4],
                source: 0.0,
                held: false,
            };
            count
        ];
        for row in 0..wide as i64 {
            for column in 0..columns as i64 {
                let Some(index) = at(column, row) else {
                    continue;
                };
                let side = |across: i64, up: i64| -> Beyond {
                    if column + across < 0 {
                        Beyond::Inflow(0.5)
                    } else if column + across >= columns as i64 {
                        Beyond::Outlet
                    } else {
                        at(column + across, row + up).map_or(Beyond::Bank, Beyond::Cell)
                    }
                };
                cells[index].beyond = [side(1, 0), side(0, 1), side(-1, 0), side(0, -1)];
            }
        }
        let solved = solve(&cells, 4.0, false).expect("solved");
        let speed_in = |column: i64| -> f64 {
            // The mean of the east faces' speed over the cross-section at this column.
            let speeds: Vec<f64> = (0..wide as i64)
                .filter_map(|row| at(column, row))
                .map(|index| solved.faces[index][EAST])
                .collect();
            speeds.iter().sum::<f64>() / speeds.len() as f64
        };
        let (before, through, after) = (speed_in(6), speed_in(18), speed_in(30));
        assert!((before - 0.5).abs() < 0.01, "{before}");
        assert!((after - 0.5).abs() < 0.01, "{after}");
        // Twice as fast through a channel half as wide.
        assert!((through - 1.0).abs() < 0.02, "{through}");
    }

    #[test]
    fn what_goes_in_comes_out_whatever_the_shape() {
        let cells = channel(20, 4, 1.5, 0.4);
        let solved = solve(&cells, 4.0, false).unwrap();
        // The discharge through the west end and the east end: speed times depth times the side.
        let (mut incoming, mut outgoing) = (0.0, 0.0);
        for (cell, faces) in cells.iter().zip(&solved.faces) {
            if matches!(cell.beyond[WEST], Beyond::Inflow(_)) {
                incoming += faces[WEST] * cell.depth * 4.0;
            }
            if cell.beyond[EAST] == Beyond::Outlet {
                outgoing += faces[EAST] * cell.depth * 4.0;
            }
        }
        assert!(
            (incoming - 0.4 * 1.5 * 4.0 * 4.0).abs() < 1e-9,
            "{incoming}"
        );
        assert!((incoming - outgoing).abs() / incoming < 1e-6, "{outgoing}");
    }

    #[test]
    fn a_basin_with_no_outlet_or_nothing_put_in_stands_still() {
        let mut closed = channel(10, 3, 1.0, 0.5);
        for cell in &mut closed {
            for beyond in &mut cell.beyond {
                if *beyond == Beyond::Outlet {
                    *beyond = Beyond::Bank;
                }
            }
        }
        assert!(solve(&closed, 4.0, false).is_none());
        let dry = channel(10, 3, 1.0, 0.0);
        assert!(solve(&dry, 4.0, false).is_none());
    }

    #[test]
    fn a_line_that_ends_in_a_basin_puts_its_discharge_in_and_a_held_cell_takes_it_out() {
        // Three cells in a row: a stream feeds the first (0.5 m3/s), the third is held.
        let mut cells = vec![
            Cell {
                depth: 1.0,
                beyond: [Beyond::Cell(1), Beyond::Bank, Beyond::Bank, Beyond::Bank],
                source: 0.5,
                held: false,
            },
            Cell {
                depth: 1.0,
                beyond: [Beyond::Cell(2), Beyond::Bank, Beyond::Cell(0), Beyond::Bank],
                source: 0.0,
                held: false,
            },
            Cell {
                depth: 1.0,
                beyond: [Beyond::Bank, Beyond::Bank, Beyond::Cell(1), Beyond::Bank],
                source: 0.0,
                held: true,
            },
        ];
        let solved = solve(&cells, 4.0, false).unwrap();
        // 0.5 m3/s through a face 4 m wide and 1 m deep is 0.125 m/s.
        assert!((solved.faces[0][EAST] - 0.125).abs() < 1e-9);
        assert!((solved.faces[1][EAST] - 0.125).abs() < 1e-9);
        // Nothing held and no outlet: it stands still.
        cells[2].held = false;
        assert!(solve(&cells, 4.0, false).is_none());
    }
}
