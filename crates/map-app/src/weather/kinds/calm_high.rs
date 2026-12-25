//! A calm day under a high. The night is clear and nearly still, so the ground cools, and there may be dew and at
//! dawn a shallow fog. Fair-weather clouds grow from mid-morning and are gone by evening. The wind of the day is
//! light, from the north-east as a high over the British Isles gives it, and on many days the sea breeze turns it
//! to the north-west in the afternoon and drops with the sun.
//!
//! The coast is a west coast, as the Dutch one is and as the start maps have it. The course of the day is the
//! research's timeline (`docs/realistic-weather-research.md`), which it marks as not confirmed: by eye.

use super::super::chance::eased;
use super::super::damp;
use super::{daily, from, track, Air, Day};

/// Where the sea breeze comes from.
const OFF_THE_SEA: f64 = 295.0;
/// The share of the days that have one.
const SEA_BREEZES: f64 = 0.65;
/// The base of the few low clouds there can be before the sun has lifted them, in metres.
const LOWEST_BASE: f64 = 600.0;

pub(super) fn air(day: &Day, hour: f64) -> Air {
    let own = day.own;
    let (coolest, warmest) = (own.between(8.0, 11.0, 1), own.between(18.5, 24.0, 2));
    let temperature = daily(coolest, warmest, hour);
    // the afternoon's mixing brings drier air down
    let dew_point = coolest + own.between(-3.6, 0.2, 3)
        - track([(8.0, 0.0), (13.0, 1.5), (17.0, 1.5), (22.0, 0.0)], hour);
    let (still, blows) = (own.between(0.5, 1.6, 4), own.between(3.0, 4.6, 5));
    let breeze = if own.share(6) < SEA_BREEZES {
        eased(11.5, 14.5, hour) * (1.0 - eased(18.0, 22.0, hour))
    } else {
        0.0
    };
    // by way of the north, which is how it turns
    let steady = day.spell.between(20.0, 75.0, 1);
    let turned = steady + (OFF_THE_SEA - 360.0 - steady) * breeze;
    let most = own.between(0.2, 0.5, 7);
    Air {
        speed: track(
            [
                (6.0, still),
                (11.0, 0.7 * blows),
                (14.0, blows),
                (17.0, blows),
                (21.5, 1.2 * still),
                (27.0, still),
            ],
            hour,
        ) + 0.8 * breeze,
        from: from(turned),
        gustiness: track([(7.0, 1.25), (12.0, 1.5), (17.0, 1.5), (21.0, 1.25)], hour),
        cover: track([(8.5, 0.0), (13.0, most), (15.0, most), (19.5, 0.0)], hour),
        base: damp::cloud_base(temperature, dew_point).max(LOWEST_BASE),
        heaped: 1.0,
        rain: 0.0,
        showery: 0.0,
        temperature,
        dew_point,
        sea_fog: 0.0,
        fog_front: 0.0,
        ..Air::STORMLESS
    }
}
