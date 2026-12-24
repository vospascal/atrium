//! How a dike's ground and grass are told to the shader, sample by sample: how much of the dike's look a sample
//! has, fading into the grass beside it, and the slope its tone is taken from, smoothed. Pure.

use atrium_tiles::Heights;

/// Over how many metres past a dike's foot its look fades into the grass beside it.
pub const FEATHER: f64 = 7.0;
/// The slope is the mean over this many samples either way, so it does not step with the mesh's facets.
const SMOOTH: isize = 2;
/// How far round a chunk a dike can reach into it.
const PAD: isize = FEATHER as isize + 1;

/// What a sample near a dike has of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DikeSample {
    /// 1 on the dike, falling to 0 at `FEATHER` metres from it.
    pub share: f32,
    /// The ground's slope east and north, rise over run.
    pub slope: (f64, f64),
}

/// The samples of a chunk within `FEATHER` metres of a dike (and a metre past, where the share is 0, so that a
/// triangle that takes its mark from such a sample paints nothing). `on_dike` and `height` are asked with places
/// past the chunk's sides too; `takes(column, row)` is whether the look may fade onto a sample off the dike.
/// `None` where no dike is near.
pub fn near(
    on_dike: impl Fn(isize, isize) -> bool,
    height: impl Fn(isize, isize) -> Option<f32>,
    takes: impl Fn(usize, usize) -> bool,
) -> Option<Vec<Option<DikeSample>>> {
    let across = Heights::ACROSS as isize;
    let side = across + 2 * PAD;
    let index = |column: isize, row: isize| ((row + PAD) * side + column + PAD) as usize;
    let mut far = vec![f64::INFINITY; (side * side) as usize];
    let mut any = false;
    for row in -PAD..across + PAD {
        for column in -PAD..across + PAD {
            if on_dike(column, row) {
                far[index(column, row)] = 0.0;
                any = true;
            }
        }
    }
    if !any {
        return None;
    }
    // the distance to the dike, in two passes over the grid, a straight step 1 and a slant one the root of 2
    let steps = [(-1, 0, 1.0), (0, -1, 1.0), (-1, -1, 1.414), (1, -1, 1.414)];
    for way in [1, -1] {
        for line in 0..side {
            for place in 0..side {
                let (column, row) = if way == 1 {
                    (place - PAD, line - PAD)
                } else {
                    (side - 1 - place - PAD, side - 1 - line - PAD)
                };
                for (east, south, step) in steps {
                    let (near_column, near_row) = (column + way * east, row + way * south);
                    let inside = |at: isize| (-PAD..across + PAD).contains(&at);
                    if inside(near_column) && inside(near_row) {
                        let through = far[index(near_column, near_row)] + step;
                        if through < far[index(column, row)] {
                            far[index(column, row)] = through;
                        }
                    }
                }
            }
        }
    }
    let gradient = |column: isize, row: isize| {
        let here = height(column, row)?;
        let along = |before: Option<f32>, after: Option<f32>| match (before, after) {
            (Some(before), Some(after)) => f64::from(after - before) / 2.0,
            (None, Some(after)) => f64::from(after - here),
            (Some(before), None) => f64::from(here - before),
            (None, None) => 0.0,
        };
        Some((
            along(height(column - 1, row), height(column + 1, row)) / Heights::STEP,
            -along(height(column, row - 1), height(column, row + 1)) / Heights::STEP,
        ))
    };
    let mut samples = vec![None; (across * across) as usize];
    for row in 0..across {
        for column in 0..across {
            let distance = far[index(column, row)];
            if distance > FEATHER + 1.0 {
                continue;
            }
            if distance > 0.0 && !takes(column as usize, row as usize) {
                continue;
            }
            let (mut east, mut north, mut count) = (0.0, 0.0, 0.0);
            for up in -SMOOTH..=SMOOTH {
                for over in -SMOOTH..=SMOOTH {
                    if let Some((slope_east, slope_north)) = gradient(column + over, row + up) {
                        east += slope_east;
                        north += slope_north;
                        count += 1.0;
                    }
                }
            }
            let count = f64::max(count, 1.0);
            samples[(row * across + column) as usize] = Some(DikeSample {
                share: (1.0 - distance / FEATHER).clamp(0.0, 1.0) as f32,
                slope: (east / count, north / count),
            });
        }
    }
    Some(samples)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dikes_look_is_whole_on_it_and_fades_out_over_the_feather() {
        // a dike along column 40, rising 1 m a metre east of it
        let samples = near(
            |column, _| column == 40,
            |column, _| Some(column.max(40) as f32),
            |_, _| true,
        )
        .expect("a dike");
        let at = |column: usize| samples[60 * Heights::ACROSS + column];
        assert_eq!(at(40).unwrap().share, 1.0);
        let half = at(40 + FEATHER as usize / 2).unwrap().share;
        assert!(half > 0.4 && half < 0.7, "{half}");
        assert_eq!(at(40 + FEATHER as usize).unwrap().share, 0.0);
        assert_eq!(at(40 + FEATHER as usize + 3), None);
        let slope = at(48).unwrap().slope;
        assert!(
            (slope.0 - 1.0).abs() < 1e-9 && slope.1.abs() < 1e-9,
            "{slope:?}"
        );
    }

    #[test]
    fn the_look_does_not_fade_onto_what_takes_none_and_no_dike_is_none() {
        let samples = near(|column, _| column == 40, |_, _| Some(0.0), |_, _| false).unwrap();
        assert!(samples[40].is_some() && samples[41].is_none());
        assert!(near(|_, _| false, |_, _| Some(0.0), |_, _| true).is_none());
    }
}
