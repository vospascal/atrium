//! Seeded chance and smooth noise over the ground past the map: the same seed and place give the same number.

/// A number from 0 up to 1 for a cell of a lattice and what it is asked for (`salt`).
pub fn chance(seed: u64, column: i64, row: i64, salt: u64) -> f64 {
    let mut hash = seed ^ salt.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    for part in [column as u64, row as u64] {
        hash = (hash ^ part).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        hash ^= hash >> 29;
        hash = hash.wrapping_mul(0x94d0_49bb_1331_11eb);
        hash ^= hash >> 32;
    }
    (hash >> 11) as f64 / (1u64 << 53) as f64
}

/// From 0 at `from` to 1 at `to`, level at both.
pub fn eased(from: f64, to: f64, value: f64) -> f64 {
    let along = ((value - from) / (to - from)).clamp(0.0, 1.0);
    along * along * (3.0 - 2.0 * along)
}

/// Smooth noise from -1 to 1 at a point, its humps about `wavelength` metres apart.
pub fn waves(seed: u64, point: (f64, f64), wavelength: f64, salt: u64) -> f64 {
    // a hump and a hollow are two cells
    let (x, y) = (point.0 * 2.0 / wavelength, point.1 * 2.0 / wavelength);
    let (column, row) = (x.floor(), y.floor());
    let (across, up) = (eased(0.0, 1.0, x - column), eased(0.0, 1.0, y - row));
    let at = |east: i64, north: i64| {
        chance(seed, column as i64 + east, row as i64 + north, salt) * 2.0 - 1.0
    };
    let mixed = |a: f64, b: f64, share: f64| a + (b - a) * share;
    mixed(
        mixed(at(0, 0), at(1, 0), across),
        mixed(at(0, 1), at(1, 1), across),
        up,
    )
}
