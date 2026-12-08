//! The level of a path where it crosses water: it holds the height of the
//! banks across the gap instead of dipping into the water.

/// The level at every sample of a line, given the level where the ground is
/// dry and `None` where it is under the water. A run of wet samples is
/// interpolated linearly, by the distance `along` the line, between the last dry
/// sample before it and the first after; a run at an end of the line holds the
/// one dry level it has, and a line that is wet throughout is at 0.
pub(super) fn levels(dry: &[Option<f64>], along: &[f64]) -> Vec<f64> {
    debug_assert_eq!(dry.len(), along.len());
    let mut levels = Vec::with_capacity(dry.len());
    for (index, level) in dry.iter().enumerate() {
        if let Some(level) = level {
            levels.push(*level);
            continue;
        }
        let before = (0..index)
            .rev()
            .find_map(|other| dry[other].map(|level| (along[other], level)));
        let after =
            (index + 1..dry.len()).find_map(|other| dry[other].map(|level| (along[other], level)));
        levels.push(match (before, after) {
            (Some((from, low)), Some((to, high))) => {
                low + (high - low) * (along[index] - from) / (to - from)
            }
            (Some((_, level)), None) | (None, Some((_, level))) => level,
            (None, None) => 0.0,
        });
    }
    levels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dry_samples_keep_their_level_and_a_wet_run_is_a_straight_line_between_the_banks() {
        let along = [0.0, 1.0, 2.0, 3.0, 4.0, 6.0];
        let dry = [Some(1.0), None, None, Some(2.0), Some(2.0), None];
        let found = levels(&dry, &along);
        assert_eq!(found[0], 1.0);
        assert!((found[1] - 4.0 / 3.0).abs() < 1e-12);
        assert!((found[2] - 5.0 / 3.0).abs() < 1e-12);
        assert_eq!(found[3], 2.0);
        // A run at the end holds the last dry level.
        assert_eq!(found[5], 2.0);
    }

    #[test]
    fn a_run_at_the_start_holds_the_first_dry_level_and_all_wet_is_zero() {
        assert_eq!(
            levels(&[None, None, Some(0.7)], &[0.0, 1.0, 2.0]),
            [0.7, 0.7, 0.7]
        );
        assert_eq!(levels(&[None, None], &[0.0, 1.0]), [0.0, 0.0]);
        assert!(levels(&[], &[]).is_empty());
    }
}
