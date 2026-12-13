//! The tide: how far the sea stands below high water at an hour of the tide.
//!
//! The generator lays the sea's level as one height, and the drawing shows the sea there. That height is
//! **high water**: the tide only ever falls from it, and what it uncovers is the bed the generator already
//! made under the sea (a beach of 1 in 50 to 1.5 m deep, then 1 in 100), so a falling tide shows a wide wet
//! beach where the drawing has shallow sea, and nothing of the land changes. At high water the picture is
//! the drawing's, as it was before there was a tide.
//!
//! The tide is the principal lunar half-day tide alone (M2, 12.42 hours), whose height is a cosine of the
//! time since high water. The range is the coast's: the North Sea's tide turns round an amphidromic point
//! off the Dutch coast, and near Den Helder and Texel, where the sketches are, its range is the smallest
//! of the Dutch coast. 1.4 m is a rounded figure for there, **not measured here**: Rijkswaterstaat's tables
//! were not readable when this was written, and a day's forecast for Texel in June had ranges of 1.1 to
//! 1.3 m. Spring and neap tides (the sun's half-day tide, a fortnight's beat) are left out.

use std::f64::consts::TAU;

/// The time from one high water to the next, in hours: the period of the moon's half-day tide (M2).
pub const PERIOD_HOURS: f64 = 12.42;
/// From high water to low water, in metres: a rounded figure for the coast at Texel (above).
pub const RANGE_METRES: f64 = 1.4;

/// How far the sea stands below high water, in metres, `hours` after high water.
pub fn fall(hours: f64) -> f64 {
    RANGE_METRES * 0.5 * (1.0 - (TAU * hours / PERIOD_HOURS).cos())
}

/// The tide an hour later, from high water; past low water it rises again, and after a whole tide it
/// is high water.
pub fn hour_after(hours: f64) -> f64 {
    let next = hours.floor() + 1.0;
    if next >= PERIOD_HOURS {
        0.0
    } else {
        next
    }
}

/// Why `hours` is not an hour of the tide, if it is not.
pub fn refusal(hours: f64) -> Option<String> {
    (!(0.0..PERIOD_HOURS).contains(&hours)).then(|| {
        format!("an hour of the tide is from 0 (high water) up to {PERIOD_HOURS}, not {hours}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sea_is_at_high_water_at_hour_0_and_the_range_below_it_half_a_tide_later() {
        assert_eq!(fall(0.0), 0.0);
        assert!((fall(PERIOD_HOURS / 2.0) - RANGE_METRES).abs() < 1e-12);
        assert!((fall(PERIOD_HOURS / 4.0) - RANGE_METRES / 2.0).abs() < 1e-12);
        assert!(fall(PERIOD_HOURS).abs() < 1e-12);
        // the sea falls fastest at half tide: the rule of twelfths' 1, 2, 3, 3, 2, 1 (in twelfths of the
        // range for each sixth of the fall) is this cosine to within a fiftieth of the range
        let sixth = PERIOD_HOURS / 12.0;
        for (step, twelfths) in [1.0, 3.0, 6.0, 9.0, 11.0, 12.0].into_iter().enumerate() {
            let by_rule = RANGE_METRES * twelfths / 12.0;
            let here = fall(sixth * (step + 1) as f64);
            assert!(
                (here - by_rule).abs() < RANGE_METRES / 50.0,
                "{step}: {here} {by_rule}"
            );
        }
    }

    #[test]
    fn a_step_goes_an_hour_on_and_back_to_high_water_after_a_whole_tide() {
        let mut hours = 0.0;
        let mut steps = 0;
        loop {
            hours = hour_after(hours);
            steps += 1;
            if hours == 0.0 {
                break;
            }
            assert!(refusal(hours).is_none());
        }
        assert_eq!(steps, 13);
        assert_eq!(hour_after(2.5), 3.0);
    }

    #[test]
    fn an_hour_outside_a_tide_is_refused_in_words() {
        for refused in [-0.1, PERIOD_HOURS, 13.0, f64::NAN] {
            assert!(
                refusal(refused).unwrap().contains("hour of the tide"),
                "{refused}"
            );
        }
        assert!(refusal(0.0).is_none() && refusal(6.21).is_none());
    }
}
