//! The ground's normal at a point, from the slope of the height function and
//! not from the triangles, so shading is smooth and does not show the lattice.

use crate::layout::Surface;
use crate::point::Point;

/// How far either way the height is read to find the slope, in metres: about
/// half a lattice step, well inside the wavelength of the roughest ground.
pub(super) const STEP: f64 = 0.25;

/// The slope along one axis from the heights a step before and after the
/// point, either of which may be missing where the ground ends at the rim: the
/// central difference when both are there, one-sided when one is, level when
/// neither is.
fn gradient(before: Option<f64>, here: f64, after: Option<f64>) -> f64 {
    match (before, after) {
        (Some(before), Some(after)) => (after - before) / (2.0 * STEP),
        (Some(before), None) => (here - before) / STEP,
        (None, Some(after)) => (after - here) / STEP,
        (None, None) => 0.0,
    }
}

/// The unit normal of a surface that rises `east` and `north` metres per metre.
fn normal_of(east: f64, north: f64) -> [f64; 3] {
    let length = (east * east + north * north + 1.0).sqrt();
    [-east / length, -north / length, 1.0 / length]
}

/// The height at `point` and the unit normal of the ground there. At the rim
/// the point itself is read through `height_near` and a probe outside the map
/// is left out, so the slope there is one-sided.
pub(super) fn height_and_normal(surface: &Surface, point: Point) -> (f64, [f64; 3]) {
    let here = surface.height_near(point);
    let probe = |across: f64, up: f64| surface.height(point + Point::new(across, up) * STEP);
    let east = gradient(probe(-1.0, 0.0), here, probe(1.0, 0.0));
    let north = gradient(probe(0.0, -1.0), here, probe(0.0, 1.0));
    (here, normal_of(east, north))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plane_has_the_same_slope_from_either_side_and_from_one() {
        let rise = 0.5;
        let at = |distance: f64| rise * distance;
        let central = gradient(Some(at(-STEP)), at(0.0), Some(at(STEP)));
        let before = gradient(Some(at(-STEP)), at(0.0), None);
        let after = gradient(None, at(0.0), Some(at(STEP)));
        for found in [central, before, after] {
            assert!((found - rise).abs() < 1e-12);
        }
        assert_eq!(gradient(None, 3.0, None), 0.0);
    }

    #[test]
    fn the_normal_is_a_unit_vector_that_leans_away_from_the_rise() {
        let flat = normal_of(0.0, 0.0);
        assert_eq!(flat, [0.0, 0.0, 1.0]);
        let [x, y, z] = normal_of(1.0, 0.0);
        // A 45 degree slope up to the east faces west and up.
        assert!((x + 0.5f64.sqrt()).abs() < 1e-12);
        assert_eq!(y, 0.0);
        assert!((z - 0.5f64.sqrt()).abs() < 1e-12);
        let [x, y, z] = normal_of(2.0, -3.0);
        assert!((x * x + y * y + z * z - 1.0).abs() < 1e-12);
        assert!(x < 0.0 && y > 0.0 && z > 0.0);
    }
}
