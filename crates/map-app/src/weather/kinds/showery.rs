//! Cool air off the sea behind a front: a fresh, gusty westerly, heaps of cloud with sun between, and a handful of
//! showers through the day, each some twenty minutes to three quarters of an hour with a sharp start, a cooler
//! gust and a closed sky while it is overhead. By eye, after the research's figures for a shower, which it marks
//! as not confirmed.

use super::super::chance::eased;
use super::super::damp;
use super::{daily, from, track, Air, Day};

/// The hours showers come in, and into how many turns they are divided, each with a shower or none.
const SHOWERS_FROM: f64 = 7.5;
const TURN_HOURS: f64 = 2.3;
const TURNS: i64 = 6;
/// The share of the turns that have one.
const SHOWERS: f64 = 0.65;
/// How many hours before it rains the sky begins to close, and after it to open.
const CLOSES_IN: f64 = 0.7;

pub(super) fn air(day: &Day, hour: f64) -> Air {
    let own = day.own;
    let (coolest, warmest) = (own.between(8.5, 11.0, 1), own.between(14.5, 18.0, 2));
    let mut air = {
        let temperature = daily(coolest, warmest, hour);
        let dew_point =
            temperature - track([(5.0, 2.8), (13.0, 7.0), (17.0, 7.0), (24.0, 3.2)], hour);
        let blows = own.between(5.5, 9.0, 3);
        Air {
            speed: blows * track([(5.0, 0.65), (13.0, 1.0), (17.0, 1.0), (23.0, 0.65)], hour),
            from: from(day.spell.between(255.0, 310.0, 1) + 12.0 * own.share(4)),
            gustiness: 1.6,
            cover: track([(5.0, 0.35), (12.0, 0.6), (17.0, 0.6), (23.0, 0.3)], hour),
            base: damp::cloud_base(temperature, dew_point).max(500.0),
            heaped: 1.0,
            rain: 0.0,
            showery: 1.0,
            temperature,
            dew_point,
            sea_fog: 0.0,
            fog_front: 0.0,
            ..Air::STORMLESS
        }
    };
    for turn in 0..TURNS {
        let shower = own.of(100 + turn);
        if shower.share(1) >= SHOWERS {
            continue;
        }
        let half = shower.between(0.17, 0.38, 2);
        let middle = SHOWERS_FROM + TURN_HOURS * (turn as f64 + shower.between(0.25, 0.75, 3));
        let off = (hour - middle).abs();
        let overhead = 1.0 - eased(half + 0.1, half + CLOSES_IN, off);
        // most showers are light, and a few heavy
        let most = 2.0 + 16.0 * shower.share(4).powi(2);
        air.cover += (1.0 - air.cover) * overhead;
        air.rain += most * (1.0 - eased(0.3 * half, half, off));
        air.speed *= 1.0 + 0.25 * overhead;
        air.gustiness += 0.4 * overhead;
        // its rain cools the air towards the dew point
        air.temperature -= (0.25 * (air.temperature - air.dew_point)).max(0.0) * overhead;
    }
    air
}
