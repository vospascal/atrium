//! What is left to chance in the weather, all of it from a seed: the same seed gives the same.

/// A source of chances: each `salt` asks it for another number, always the same one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Chance(u64);

impl Chance {
    pub fn new(seed: u64) -> Chance {
        Chance(mixed(seed ^ 0x9e37_79b9_7f4a_7c15))
    }

    /// The source that belongs to `number` of this one.
    pub fn of(self, number: i64) -> Chance {
        Chance(mixed(
            self.0 ^ (number as u64).wrapping_mul(0xd6e8_feb8_6659_fd93),
        ))
    }

    /// A number from 0 up to 1.
    pub fn share(self, salt: i64) -> f64 {
        (self.of(salt).0 >> 11) as f64 / (1u64 << 53) as f64
    }

    /// A number between two.
    pub fn between(self, from: f64, to: f64, salt: i64) -> f64 {
        from + (to - from) * self.share(salt)
    }

    /// A smooth wandering from -1 to 1 over `along`, a new way to go at each whole number of it.
    pub fn wander(self, along: f64) -> f64 {
        let whole = along.floor();
        let part = along - whole;
        let eased = part * part * (3.0 - 2.0 * part);
        let [here, next] = [0, 1].map(|step| 2.0 * self.share(whole as i64 + step) - 1.0);
        here + (next - here) * eased
    }
}

/// The finaliser of splitmix64 (Steele, Lea and Flood 2014).
fn mixed(value: u64) -> u64 {
    let value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

/// How far `at` is from `from` to `to`, 0 to 1, starting and ending gently.
pub(super) fn eased(from: f64, to: f64, at: f64) -> f64 {
    let along = ((at - from) / (to - from)).clamp(0.0, 1.0);
    along * along * (3.0 - 2.0 * along)
}
