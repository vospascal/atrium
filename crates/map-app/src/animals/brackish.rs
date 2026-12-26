//! Which water a water bird keeps away from: what the sea's water comes into, and all that is near it.

use atrium_tiles::{Piece, Pieces, Water, WaterKind};

use super::habitat::ACROSS;

/// How far a mallard, a swan and a goose on the water keep from water the sea's comes into, in metres. The water's shader
/// blends a lake into the sea over 32 m each way, 45 m along the diagonal, so past this no fresh water has any share of
/// the sea in its look either, and a ditch behind a sea dike is too near.
pub(super) const FROM_THE_SEA: f64 = 50.0;

/// The metres looked at past each side of the piece.
const MARGIN: usize = FROM_THE_SEA as usize;
const SIDE: usize = ACROSS + 2 * MARGIN;

/// Whether the sea's water comes into the water at a sample: the sea, a creek and a slufter's, and a river, a canal, a
/// ditch or a stream as far up as the tide reaches.
fn salt(water: &Water, column: usize, row: usize) -> bool {
    match water.kind(column, row) {
        None => false,
        Some(WaterKind::Sea | WaterKind::Creek | WaterKind::Slufter) => true,
        Some(
            WaterKind::Lake
            | WaterKind::Pond
            | WaterKind::Stream
            | WaterKind::Ditch
            | WaterKind::Canal,
        ) => water.tide(column, row) > 0.0,
    }
}

/// Which samples of `piece` are nearer than `FROM_THE_SEA` to such water, on the piece or on one beside it.
pub(super) fn near_the_sea(pieces: &Pieces, piece: Piece) -> Vec<bool> {
    let mut found = vec![false; SIDE * SIDE];
    let mut any = false;
    let last = ACROSS - 1;
    for column_step in -1..=1i32 {
        for row_step in -1..=1i32 {
            let near = Piece::new(piece.column() + column_step, piece.row() + row_step);
            let Some(water) = pieces.water(near) else {
                continue;
            };
            // the samples of the piece beside that are within the margin
            let span = |step: i32| match step {
                -1 => last - MARGIN..=last,
                0 => 0..=last,
                _ => 0..=MARGIN,
            };
            let place = |step: i32, sample: usize| {
                (MARGIN + sample).wrapping_add_signed(step as isize * last as isize)
            };
            for row in span(row_step) {
                for column in span(column_step) {
                    if salt(water, column, row) {
                        found[place(row_step, row) * SIDE + place(column_step, column)] = true;
                        any = true;
                    }
                }
            }
        }
    }
    if any {
        within(&found)
    } else {
        vec![false; ACROSS * ACROSS]
    }
}

/// Which samples in the middle of a square of `SIDE` are nearer than `FROM_THE_SEA` to one that is `marked`: how far each
/// is from one along its row first, and then down its column over those.
fn within(marked: &[bool]) -> Vec<bool> {
    let mut along = vec![u16::MAX; SIDE * SIDE];
    for (marked, along) in marked.chunks(SIDE).zip(along.chunks_mut(SIDE)) {
        let mut sweep = |columns: &mut dyn Iterator<Item = usize>| {
            let mut far = u16::MAX;
            for column in columns {
                far = if marked[column] {
                    0
                } else {
                    far.saturating_add(1)
                };
                along[column] = along[column].min(far);
            }
        };
        sweep(&mut (0..SIDE));
        sweep(&mut (0..SIDE).rev());
    }
    // for each row off, how far along it is still near
    let reach: Vec<f64> = (0..=MARGIN)
        .map(|down| (FROM_THE_SEA.powi(2) - (down as f64).powi(2)).sqrt())
        .collect();
    let mut near = vec![false; ACROSS * ACROSS];
    for row in 0..ACROSS {
        for other in row..=row + 2 * MARGIN {
            let reach = reach[other.abs_diff(row + MARGIN)];
            let along = &along[other * SIDE + MARGIN..][..ACROSS];
            for (near, along) in near[row * ACROSS..][..ACROSS].iter_mut().zip(along) {
                *near |= f64::from(*along) < reach;
            }
        }
    }
    near
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sample_is_near_what_is_marked_by_the_straight_distance() {
        // one on the piece, one in the margin west of it and one in its far corner
        for (column, row) in [(MARGIN + 60, MARGIN + 40), (3, MARGIN + 9), (0, 0)] {
            let mut marked = vec![false; SIDE * SIDE];
            marked[row * SIDE + column] = true;
            let near = within(&marked);
            for (index, near) in near.into_iter().enumerate() {
                let across = (index % ACROSS + MARGIN) as f64 - column as f64;
                let down = (index / ACROSS + MARGIN) as f64 - row as f64;
                assert_eq!(near, across.hypot(down) < FROM_THE_SEA, "{across}, {down}");
            }
        }
    }
}
