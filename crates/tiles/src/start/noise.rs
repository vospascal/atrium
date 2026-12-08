//! The two kinds of chance a start map uses, both from `crate::random` so the
//! same size and seed give the same map on every machine: dice for the choices
//! the seed makes once, and a field of smooth noise fixed to the plane for
//! everything that varies from tile to tile.

use crate::random::{cell_hash, value_noise, Random};

use super::frame::Site;

/// Smooth noise in [0, 1) at a site; `wavelength` is in tile units, `salt` tells
/// the fields apart.
pub(super) fn field(seed: u64, salt: u64, wavelength: f64, site: Site) -> f64 {
    (value_noise(seed, site.x / wavelength, site.y / wavelength, salt) + 1.0) / 2.0
}

/// The choices one rule makes, from a stream of its own: a rule that draws one
/// more value does not move what any other rule drew.
#[derive(Clone)]
pub(super) struct Dice {
    random: Random,
}

impl Dice {
    pub(super) fn new(seed: u64, salt: u64) -> Dice {
        Dice {
            random: Random::new(cell_hash(seed, 0, 0, salt)),
        }
    }

    /// A value in [0, 1).
    pub(super) fn unit(&mut self) -> f64 {
        self.random.unit()
    }

    /// A value in [low, high).
    pub(super) fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.unit()
    }

    pub(super) fn flip(&mut self) -> bool {
        self.unit() < 0.5
    }

    pub(super) fn chance(&mut self, probability: f64) -> bool {
        self.unit() < probability
    }

    /// A whole number below `count`, which must be above 0.
    pub(super) fn below(&mut self, count: usize) -> usize {
        self.random.below(count)
    }

    /// The items in a seeded order (Fisher-Yates).
    pub(super) fn shuffle<T>(&mut self, items: &mut [T]) {
        for index in (1..items.len()).rev() {
            let other = self.below(index + 1);
            items.swap(index, other);
        }
    }
}
