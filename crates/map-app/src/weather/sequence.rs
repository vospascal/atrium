//! Which kind of day follows which, and for how many days.
//!
//! Days come in spells: a high stands for some days, a passing depression takes one, and the air behind it is
//! showery for one or two. **By eye**, as such a June goes: no published table of the order was found.

use super::chance::Chance;
use super::kinds::{Day, Kind};

/// How many days a spell of a kind lasts, at least and at most.
fn lasts(kind: Kind) -> [i64; 2] {
    match kind {
        Kind::CalmHigh => [2, 4],
        Kind::Depression => [1, 1],
        Kind::Showery => [1, 2],
        Kind::SeaFog => [1, 2],
        Kind::HotAndHumid => [1, 1],
    }
}

/// What can come after a spell of a kind, with the share of the times it does. A front is always followed by
/// showery air. A high ends in fog off the sea, when its last warm air comes over the cold water, in a front, or in a
/// hot damp day with thunder, after which the air is cooler.
pub(super) fn followed_by(kind: Kind) -> &'static [(Kind, f64)] {
    match kind {
        Kind::CalmHigh => &[
            (Kind::Depression, 0.4),
            (Kind::HotAndHumid, 0.3),
            (Kind::SeaFog, 0.3),
        ],
        Kind::Depression => &[(Kind::Showery, 1.0)],
        Kind::Showery => &[(Kind::CalmHigh, 0.6), (Kind::Depression, 0.4)],
        Kind::SeaFog => &[(Kind::Depression, 0.6), (Kind::CalmHigh, 0.4)],
        Kind::HotAndHumid => &[(Kind::Showery, 0.5), (Kind::CalmHigh, 0.5)],
    }
}

/// The days before, on and after `day`. The first spell is a high, and the day before the first is of it.
pub(super) fn around(seed: u64, day: i64) -> [Day; 3] {
    let chance = Chance::new(seed);
    let mut spell = 0;
    let mut kind = Kind::CalmHigh;
    let mut begins = 0;
    let length = |kind: Kind, spell: i64| {
        let [least, most] = lasts(kind);
        least + (chance.of(spell).share(1) * (most - least + 1) as f64) as i64
    };
    [day - 1, day, day + 1].map(|day| {
        while day >= begins + length(kind, spell) {
            begins += length(kind, spell);
            let mut left = chance.of(spell).share(2);
            let after = followed_by(kind);
            kind = after
                .iter()
                .find(|(_, share)| {
                    left -= share;
                    left < 0.0
                })
                .unwrap_or(&after[after.len() - 1])
                .0;
            spell += 1;
        }
        Day {
            kind,
            own: chance.of(-1).of(day),
            spell: chance.of(spell).of(3),
        }
    })
}
