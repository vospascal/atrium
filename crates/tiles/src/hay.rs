//! A cut hay meadow: its windrows run east and west, `WINDROW_SPACING` metres apart on lines of the world's
//! metres north, and a few round bales lie beside them. The map app paints the windrows by the same spacing
//! (`shader.wgsl`, `hay_windrow`), so a bale stands by its row across every piece.

use crate::point::Point;

/// How far apart the windrows of a hay meadow lie, in metres. A rake gathers a mower's swaths of 2.5 to 3 m
/// into one windrow; the sketch's are about 3 m apart.
pub const WINDROW_SPACING: f64 = 3.2;
/// The bales: at most one to a cell of the world this many metres across, on this share of the cells, about 20
/// to the hectare (a first cut of 3 to 4 t of dry hay a hectare is some 12 round bales of 300 kg; by eye up,
/// as the sketch has a handful to a field).
const CELL: f64 = 22.0;
const SHARE: f64 = 0.95;
/// A bale lies this far beside its row's middle at most, and is turned this much either way from square to it.
const BESIDE: f64 = 0.7;
const WOBBLE: f64 = 0.45;
/// How far from a bale every ground must be hay, so none stands on a field's edge, a ditch or a bank.
const CLEAR: f64 = 3.0;

/// The round bales of the hay land in the box from `low` to `high`: where each stands and which way its axis
/// is, counter-clockwise. `hay` says whether the ground at a point is hay with nothing else on it. A bale is
/// decided by its cell of the world alone, so it stays where it is when the map is edited elsewhere.
pub(crate) fn bales(low: Point, high: Point, hay: impl Fn(Point) -> bool) -> Vec<(Point, f64)> {
    let cells = |from: f64, to: f64| (from / CELL).floor() as i64..=(to / CELL).floor() as i64;
    let mut bales = Vec::new();
    for row in cells(low.y, high.y) {
        for column in cells(low.x, high.x) {
            let unit = |salt: u64| unit(column, row, salt);
            if unit(0) >= SHARE {
                continue;
            }
            let east = (column as f64 + unit(1)) * CELL;
            let north = (row as f64 + unit(2)) * CELL;
            let at = Point::new(
                east,
                (north / WINDROW_SPACING).round() * WINDROW_SPACING
                    + (unit(3) - 0.5) * 2.0 * BESIDE,
            );
            let clear = [
                (0.0, 0.0),
                (CLEAR, 0.0),
                (-CLEAR, 0.0),
                (0.0, CLEAR),
                (0.0, -CLEAR),
            ]
            .into_iter()
            .all(|(x, y)| hay(Point::new(at.x + x, at.y + y)));
            if clear {
                // its flat ends across the windrow, as a baler drops it
                let turn = std::f64::consts::FRAC_PI_2 + (unit(4) - 0.5) * 2.0 * WOBBLE;
                bales.push((at, turn));
            }
        }
    }
    bales
}

/// A number from 0 to 1 for a cell and a salt.
fn unit(column: i64, row: i64, salt: u64) -> f64 {
    let mut seed = (column as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (row as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ salt.wrapping_add(1).wrapping_mul(0x1656_67B1_9E37_79F9);
    seed ^= seed >> 31;
    seed = seed.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    seed ^= seed >> 29;
    (seed >> 11) as f64 / ((1u64 << 53) as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bales_stand_by_their_windrows_inside_the_hay_and_none_outside() {
        let (low, high) = (Point::new(-200.0, -200.0), Point::new(200.0, 200.0));
        // hay west of x = 0 only
        let found = bales(low, high, |point| point.x < 0.0);
        // about 20 to the hectare over the 9.7 ha of hay of the cells the box touches
        assert!((150..=230).contains(&found.len()), "{}", found.len());
        for (at, _) in &found {
            assert!(at.x <= -CLEAR, "{}", at.x);
            let row = at.y / WINDROW_SPACING;
            assert!((row - row.round()).abs() * WINDROW_SPACING <= BESIDE + 1e-9);
        }
        assert_eq!(found, bales(low, high, |point| point.x < 0.0));
    }
}
