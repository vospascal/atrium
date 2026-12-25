//! The last, hot day of a spell under a high: warm damp air from the south over the land, heaps of cloud that tower in
//! the afternoon, and on most such days a thunderstorm late in it, from the south west. After it the air is cooler.
//! By eye, after how such days go: no published table of their hours was found.

use super::super::damp;
use super::super::thunderstorm::Passing;
use super::{daily, from, track, Air, Day};

/// The share of these days whose storm comes.
const STORMS: f64 = 0.8;

pub(super) fn storm(day: &Day) -> Option<Passing> {
    let own = day.own;
    (own.share(20) < STORMS).then(|| Passing {
        strength: own.between(0.5, 1.0, 21),
        metres_per_second: own.between(8.0, 12.5, 22),
        from_degrees: own.between(200.0, 250.0, 23),
        hour: own.between(14.5, 18.8, 24),
        stays_cool: 0.65,
    })
}

pub(super) fn air(day: &Day, hour: f64) -> Air {
    let own = day.own;
    let (coolest, warmest) = (own.between(14.0, 17.0, 1), own.between(26.0, 29.5, 2));
    let temperature = daily(coolest, warmest, hour);
    // damp all day: the afternoon's mixing brings down little that is drier
    let dew_point = coolest + track([(6.0, -0.8), (13.0, 1.6), (22.0, 1.0)], hour);
    let blows = own.between(2.6, 4.2, 3);
    Air {
        speed: blows * track([(5.0, 0.5), (13.0, 1.0), (18.0, 1.0), (23.0, 0.6)], hour),
        from: from(own.between(125.0, 185.0, 4)),
        gustiness: track([(7.0, 1.25), (12.0, 1.5), (17.0, 1.5), (21.0, 1.25)], hour),
        cover: track(
            [
                (7.0, 0.12),
                (11.0, 0.35),
                (14.0, 0.5),
                (19.0, 0.5),
                (23.0, 0.25),
            ],
            hour,
        ),
        base: damp::cloud_base(temperature, dew_point).max(600.0),
        heaped: 1.0,
        rain: 0.0,
        showery: 1.0,
        temperature,
        dew_point,
        sea_fog: 0.0,
        fog_front: 0.0,
        ..Air::STORMLESS
    }
}
