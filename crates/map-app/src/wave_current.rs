//! Waves on a current: how much higher a wave gets where water runs against it, as in a mui's rip
//! (Pascal, 2026-12-13: the white water at a mui "should be part of the simulation", not added). A
//! wave that runs into a current coming against it is slowed and shortened, and the energy that keeps
//! coming from behind piles up in it: it grows, steepens, and breaks where it would not on still
//! water. Nothing here decides where the white water is: the shader's breaking rule (a wave breaks at
//! `BREAKER_INDEX` of the depth) does, on the height this gives.
//!
//! The physics, for a wave and a current along the same line, on a steady current (Longuet-Higgins and
//! Stewart 1961; Jonsson 1990): the wave's frequency as it is seen from the ground, `omega = 2 pi / T`,
//! is the same everywhere, and in the water that moves it is `sigma = omega - k U`, so on an opposing
//! current (`U` below 0) the wave is shorter (`k` larger) with `sigma^2 = g k tanh(k d)`. What is
//! conserved is not the energy's flux but the wave action's, `E (c_g + U) / sigma`; so the height on the
//! current over the height on still water at the same depth is
//! `sqrt((c_g0 / omega) / ((c_g + U) / sigma))`. Where `c_g + U` comes to nothing the current is as fast as
//! the wave's energy goes against it: the wave cannot get through (it is blocked) and breaks.

use std::f64::consts::PI;

use crate::waves::GRAVITY;

/// How many intervals the table of the current has, evenly spaced from still water to
/// `CURRENT_TABLE_MOST`.
pub const CURRENT_STEPS: usize = 8;

/// The fastest current against the waves in the table, in metres a second: a little more than the
/// fastest rip on average (0.5 to 1 m/s, Dalrymple et al. 2011).
pub const CURRENT_TABLE_MOST: f64 = 1.2;

/// What the table holds where a wave is blocked: it is as good as without end, and breaks.
pub const BLOCKED: f64 = 4.0;

/// The wave's speed of energy in water `depth` deep, for a wave number `k` and its own frequency `sigma`.
fn group_speed(k: f64, depth: f64, sigma: f64) -> f64 {
    let twice = 2.0 * k * depth;
    let fraction = if twice > 40.0 {
        0.5
    } else if twice < 1e-9 {
        1.0
    } else {
        0.5 * (1.0 + twice / twice.sinh())
    };
    fraction * sigma / k
}

/// The wave's own frequency for the wave number `k` in water `depth` deep: `sqrt(g k tanh(k d))`.
fn own_frequency(k: f64, depth: f64) -> f64 {
    (GRAVITY * k * (k * depth).tanh()).sqrt()
}

/// The wave number of a wave of `period` seconds in water `depth` metres deep on a current `along` it in
/// metres a second (below 0 against it), and its own frequency; `None` where the current blocks it.
pub fn on_current(depth: f64, period: f64, along: f64) -> Option<(f64, f64)> {
    let omega = 2.0 * PI / period;
    let depth = depth.max(1e-3);
    // what is left of the frequency seen from the ground: nothing at the wave number sought; it rises
    // with k while c_g + U is above 0, then falls
    let left = |k: f64| own_frequency(k, depth) + k * along - omega;
    let rising = |k: f64| group_speed(k, depth, own_frequency(k, depth)) + along;
    // the wave number on still water, which is where an opposing current's starts from
    let (mut low, mut high) = (1e-6, 1.0);
    while own_frequency(high, depth) < omega {
        high *= 2.0;
    }
    for _ in 0..80 {
        let middle = 0.5 * (low + high);
        if own_frequency(middle, depth) < omega {
            low = middle;
        } else {
            high = middle;
        }
    }
    let still = 0.5 * (low + high);
    if along >= 0.0 {
        // a following current: the wave is longer, k below the still water's, and left only rises
        let (mut low, mut high) = (1e-9, still);
        for _ in 0..80 {
            let middle = 0.5 * (low + high);
            if left(middle) < 0.0 {
                low = middle;
            } else {
                high = middle;
            }
        }
        let k = 0.5 * (low + high);
        return Some((k, own_frequency(k, depth)));
    }
    // against it: where c_g + U comes to nothing is the most `left` can be
    let mut peak = still;
    while rising(peak) > 0.0 {
        peak *= 2.0;
        if peak > 1e6 {
            return None;
        }
    }
    let (mut low, mut high) = (still, peak);
    for _ in 0..80 {
        let middle = 0.5 * (low + high);
        if rising(middle) > 0.0 {
            low = middle;
        } else {
            high = middle;
        }
    }
    let peak = low;
    if left(peak) < 0.0 {
        return None;
    }
    let (mut low, mut high) = (still, peak);
    for _ in 0..80 {
        let middle = 0.5 * (low + high);
        if left(middle) < 0.0 {
            low = middle;
        } else {
            high = middle;
        }
    }
    let k = 0.5 * (low + high);
    Some((k, own_frequency(k, depth)))
}

/// How much higher a wave of `period` seconds is in water `depth` metres deep where a current of
/// `against` metres a second runs against it, than on still water of the same depth, by the
/// conservation of wave action; `None` where the current blocks it.
pub fn height_factor(depth: f64, period: f64, against: f64) -> Option<f64> {
    let depth = depth.max(1e-3);
    let omega = 2.0 * PI / period;
    let (still_k, _) = on_current(depth, period, 0.0)?;
    let still_flux = group_speed(still_k, depth, omega) / omega;
    let (k, sigma) = on_current(depth, period, -against)?;
    let flux = (group_speed(k, depth, sigma) - against) / sigma;
    (flux > 0.0).then(|| (still_flux / flux).sqrt())
}

/// The height factor at the depths of the wave tables (`TABLE_STEPS + 1`, evenly spaced in the square
/// root of the depth to `TABLE_DEPTH_METRES`) for each of `CURRENT_STEPS + 1` currents against the wave,
/// depth after depth: `BLOCKED` where the current blocks the wave, and never more than that.
pub fn height_table(steps: usize, period: f64) -> Vec<f64> {
    let mut table = Vec::with_capacity((steps + 1) * (CURRENT_STEPS + 1));
    for step in 0..=steps {
        let share = step as f64 / steps as f64;
        let depth = (crate::waves::TABLE_DEPTH_METRES * share * share).max(0.02);
        for current in 0..=CURRENT_STEPS {
            let against = CURRENT_TABLE_MOST * current as f64 / CURRENT_STEPS as f64;
            table.push(
                height_factor(depth, period, against).map_or(BLOCKED, |factor| factor.min(BLOCKED)),
            );
        }
    }
    table
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn still_water_changes_nothing_and_a_current_against_the_wave_raises_it() {
        for (depth, period) in [(0.5, 3.0), (1.0, 4.0), (2.5, 6.0), (12.0, 3.0)] {
            assert!((height_factor(depth, period, 0.0).unwrap() - 1.0).abs() < 1e-6);
            let mut before = 1.0;
            for against in [0.2, 0.4, 0.6] {
                let factor = height_factor(depth, period, against).unwrap();
                assert!(
                    factor > before,
                    "{depth} m, {period} s, {against} m/s: {factor}"
                );
                before = factor;
            }
        }
        // a following current lowers it, and lengthens it
        let (k_still, _) = on_current(1.0, 4.0, 0.0).unwrap();
        let (k_following, _) = on_current(1.0, 4.0, 0.5).unwrap();
        let (k_against, _) = on_current(1.0, 4.0, -0.5).unwrap();
        assert!(k_following < k_still && k_against > k_still);
        assert!(height_factor(1.0, 4.0, -0.5).unwrap() < 1.0);
    }

    #[test]
    fn on_deep_water_a_wave_is_blocked_by_a_quarter_of_its_speed_against_it() {
        // the textbook's result: in deep water a wave is blocked where the current against it is a
        // quarter of its speed on still water, g T / 8 pi
        let period = 3.0;
        let blocking = GRAVITY * period / (8.0 * PI);
        assert!(height_factor(100.0, period, 0.98 * blocking).is_some());
        assert!(height_factor(100.0, period, 1.02 * blocking).is_none());
        // and in shallow water, where the energy goes as fast as the crests, sqrt(g d), a rip is far
        // from blocking a wave: the North Sea's short waves are raised by a few tens of per cent
        let factor = height_factor(1.0, 3.0, 0.7).unwrap();
        assert!(factor > 1.1 && factor < 1.6, "{factor}");
    }

    #[test]
    fn the_table_is_depth_after_depth_one_for_still_water_and_blocked_where_it_should_be() {
        let table = height_table(64, 3.0);
        assert_eq!(table.len(), 65 * (CURRENT_STEPS + 1));
        for depth in 0..=64 {
            assert!((table[depth * (CURRENT_STEPS + 1)] - 1.0).abs() < 1e-6);
        }
        // a 3 s wave in deep water (the table's deepest, 12 m) is blocked by 0.94 m/s: the last two
        // currents of the table
        let deepest = &table[64 * (CURRENT_STEPS + 1)..];
        assert_eq!(deepest[CURRENT_STEPS], BLOCKED);
        assert!(deepest[4] < BLOCKED);
    }
}
