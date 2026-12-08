//! The crate's random source, copied from `atrium-recipe` (xorshift64*, as
//! the engine's plan uses) and not shared with it: the workspace has no random
//! crate, and a layout must come out the same from the same seed on every
//! platform. It adds what a layout needs and a recipe does not: a stateless
//! hash of a world cell, so scatter and noise are fixed to the world and do not
//! depend on which map asks, and value noise made from it.

#[derive(Clone, Debug)]
pub(crate) struct Random {
    state: u64,
}

impl Random {
    pub(crate) fn new(seed: u64) -> Self {
        // Never zero, which xorshift would stay at.
        Self {
            state: seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1,
        }
    }

    /// A value in [0, 1).
    pub(crate) fn unit(&mut self) -> f64 {
        self.state ^= self.state >> 12;
        self.state ^= self.state << 25;
        self.state ^= self.state >> 27;
        let value = self.state.wrapping_mul(0x2545_F491_4F6C_DD1D);
        (value >> 11) as f64 / (1u64 << 53) as f64
    }

    /// A whole number below `count`, which must be above 0.
    pub(crate) fn below(&mut self, count: usize) -> usize {
        ((self.unit() * count as f64) as usize).min(count - 1)
    }
}

/// The finaliser of splitmix64: every input bit moves every output bit.
fn mix(mut value: u64) -> u64 {
    value ^= value >> 30;
    value = value.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value ^= value >> 27;
    value = value.wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

/// A hash of a cell of the world and a seed. `salt` tells apart the several
/// values one cell needs. The same arguments give the same hash for ever.
pub(crate) fn cell_hash(seed: u64, first: i64, second: i64, salt: u64) -> u64 {
    let mut hash = mix(seed ^ salt.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    hash = mix(hash ^ (first as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93));
    mix(hash ^ (second as u64).wrapping_mul(0xA076_1D64_78BD_642F))
}

/// The cell's hash as a value in [0, 1).
pub(crate) fn cell_unit(seed: u64, first: i64, second: i64, salt: u64) -> f64 {
    (cell_hash(seed, first, second, salt) >> 11) as f64 / (1u64 << 53) as f64
}

/// Smooth value noise in [-1, 1] at a point measured in wavelengths: one value
/// per whole cell from the hash, blended between with a smoothstep.
pub(crate) fn value_noise(seed: u64, x: f64, y: f64, salt: u64) -> f64 {
    let floor_x = x.floor();
    let floor_y = y.floor();
    let (cell_x, cell_y) = (floor_x as i64, floor_y as i64);
    let fade = |fraction: f64| fraction * fraction * (3.0 - 2.0 * fraction);
    let blend_x = fade(x - floor_x);
    let blend_y = fade(y - floor_y);
    let corner = |step_x: i64, step_y: i64| {
        cell_unit(seed, cell_x + step_x, cell_y + step_y, salt) * 2.0 - 1.0
    };
    let low = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * blend_x;
    let high = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * blend_x;
    low + (high - low) * blend_y
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_gives_the_same_values_in_range() {
        let mut first = Random::new(7);
        let mut second = Random::new(7);
        for _ in 0..1000 {
            let value = first.unit();
            assert_eq!(value, second.unit());
            assert!((0.0..1.0).contains(&value));
        }
        assert_ne!(Random::new(7).unit(), Random::new(8).unit());
    }

    #[test]
    fn below_stays_below() {
        let mut random = Random::new(3);
        for count in 1..20 {
            for _ in 0..50 {
                assert!(random.below(count) < count);
            }
        }
    }

    #[test]
    fn a_cell_hash_is_fixed_and_depends_on_every_argument() {
        let hash = cell_hash(1, 2, 3, 4);
        assert_eq!(hash, cell_hash(1, 2, 3, 4));
        assert_ne!(hash, cell_hash(2, 2, 3, 4));
        assert_ne!(hash, cell_hash(1, 3, 3, 4));
        assert_ne!(hash, cell_hash(1, 2, 4, 4));
        assert_ne!(hash, cell_hash(1, 2, 3, 5));
        assert_ne!(cell_hash(1, 2, 3, 4), cell_hash(1, 3, 2, 4));
        for cell in -50..50 {
            let value = cell_unit(9, cell, -cell, 1);
            assert!((0.0..1.0).contains(&value));
        }
    }

    #[test]
    fn value_noise_is_in_range_continuous_and_not_flat() {
        let mut lowest = f64::INFINITY;
        let mut highest = f64::NEG_INFINITY;
        let mut previous = value_noise(5, -20.0, 3.3, 1);
        for step in 1..4000 {
            let x = -20.0 + f64::from(step) * 0.01;
            let value = value_noise(5, x, 3.3, 1);
            assert!((-1.0..=1.0).contains(&value));
            assert!((value - previous).abs() < 0.1, "jump at {x}");
            lowest = lowest.min(value);
            highest = highest.max(value);
            previous = value;
        }
        assert!(highest - lowest > 0.5);
        // At a whole cell the noise is that cell's own value.
        let own = cell_unit(5, 2, 3, 1) * 2.0 - 1.0;
        assert!((value_noise(5, 2.0, 3.0, 1) - own).abs() < 1e-12);
    }
}
