//! Where the ground is an alder carr's, wet alder wood on peat (`TileKind::Carr`): how much of each sample of a
//! piece is, so that its wet floor runs over into the grass beside it without a line. Pure; the ground is painted
//! by `carr_ground` (`water.wgsl`), its sedge and ferns are `Form::Sedge` (`plants.wgsl`), and both ask
//! `carr_level` (`shader.wgsl`) where a hummock stands out of the water.

use crate::plants::PlantField;

/// How far a carr's ground reaches, in samples (metres): the share of a sample is that of the carr in the square
/// reaching this far round it, so it is a half at a carr's edge, all from this far inside it and none from this far
/// outside. By eye.
pub const REACH: usize = 6;

/// How much of each sample of a piece is a carr's, row by row from the north side, or `None` where no carr is in
/// reach. `is_carr(column, row)` is asked from `REACH` samples outside the piece on every side, and is `None` where
/// the world has no ground, which counts for neither: a carr at the map's rim is as wet there as inside it.
pub fn share(is_carr: impl Fn(isize, isize) -> Option<bool>) -> Option<Vec<f32>> {
    let across = PlantField::ACROSS;
    let wide = across + 2 * REACH;
    // carr samples and known samples, summed from the north-west corner
    let mut sums = vec![(0u32, 0u32); (wide + 1) * (wide + 1)];
    for row in 0..wide {
        let mut in_the_row = (0u32, 0u32);
        for column in 0..wide {
            let at = is_carr(
                column as isize - REACH as isize,
                row as isize - REACH as isize,
            );
            in_the_row.0 += u32::from(at == Some(true));
            in_the_row.1 += u32::from(at.is_some());
            let above = sums[row * (wide + 1) + column + 1];
            sums[(row + 1) * (wide + 1) + column + 1] =
                (above.0 + in_the_row.0, above.1 + in_the_row.1);
        }
    }
    if sums[sums.len() - 1].0 == 0 {
        return None;
    }
    let side = 2 * REACH + 1;
    Some(
        (0..across * across)
            .map(|sample| {
                let (column, row) = (sample % across, sample / across);
                let corner = |column: usize, row: usize| sums[row * (wide + 1) + column];
                let (north_west, north_east) = (corner(column, row), corner(column + side, row));
                let (south_west, south_east) = (
                    corner(column, row + side),
                    corner(column + side, row + side),
                );
                let carr = (south_east.0 + north_west.0) - (north_east.0 + south_west.0);
                let known = (south_east.1 + north_west.1) - (north_east.1 + south_west.1);
                carr as f32 / known.max(1) as f32
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_carrs_ground_is_half_at_its_edge_and_runs_out_over_its_reach_both_ways() {
        let across = PlantField::ACROSS;
        // carr west of column 60
        let shares = share(|column, _| Some(column < 60)).unwrap();
        let at = |column: usize| shares[40 * across + column];
        assert_eq!(at(60 - REACH - 1), 1.0);
        assert!(at(59) > 0.5 && at(60) < 0.5);
        assert_eq!(at(60 + REACH), 0.0);
        for column in 1..across {
            assert!(at(column) <= at(column - 1));
        }
    }

    #[test]
    fn no_carr_in_reach_is_no_share_and_the_maps_rim_does_not_dry_a_carr() {
        assert!(share(|_, _| Some(false)).is_none());
        assert!(share(|column, _| Some(column < -(REACH as isize))).is_none());
        let shares = share(|column, _| (column >= 0).then_some(true)).unwrap();
        assert!(shares.iter().all(|share| *share == 1.0));
    }
}
