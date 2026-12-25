//! A low passes to the north, and its fronts cross the map in a day. Ahead of it the sky fills from high up and the
//! wind goes to the south; the warm front brings hours of rain under lowering cloud; then warm, damp, grey air with
//! some drizzle on a south-westerly; and the cold front a short burst of heavy rain, a veer to the north-west with
//! the day's hardest gusts, a drop in temperature and clearing.
//!
//! The order and what each front does are published (the README names where); how long each part takes and its
//! numbers are the research's own timeline, not confirmed: by eye.

use super::super::thunderstorm::Passing;
use super::{from, track, Air, Day};

/// The hours a cold front takes to pass.
const PASSES_IN: f64 = 1.2;
/// The share of the cold fronts that have a thunderstorm on them.
const STORMS: f64 = 0.4;

/// The warm front's rain, from when to when, and the hour the cold front is over the map.
fn fronts(day: &Day) -> [f64; 3] {
    let own = day.own;
    let begins = own.between(5.0, 8.5, 1);
    let ends = begins + own.between(3.0, 5.0, 2);
    [begins, ends, (ends + 3.5).max(own.between(14.5, 19.0, 3))]
}

/// The thunderstorm on the cold front: its rain is the front's own burst.
pub(super) fn storm(day: &Day) -> Option<Passing> {
    let own = day.own;
    let [_, _, cold] = fronts(day);
    (own.share(20) < STORMS).then(|| Passing {
        strength: own.between(0.4, 0.9, 21),
        metres_per_second: own.between(9.0, 13.0, 22),
        from_degrees: own.between(235.0, 275.0, 23),
        hour: cold - 0.3,
        stays_cool: 0.0,
    })
}

pub(super) fn air(day: &Day, hour: f64) -> Air {
    let own = day.own;
    let [begins, ends, cold] = fronts(day);
    let strength = own.between(0.75, 1.25, 4);
    let steady = own.between(1.0, 4.0, 5);
    let burst = match storm(day) {
        Some(_) => 0.0,
        None => own.between(5.0, 18.0, 6),
    };
    let drizzle = own.between(0.0, 0.7, 7);
    let mild = own.between(-1.0, 1.5, 8);
    let temperature = mild
        + track(
            [
                (-3.0, 12.0),
                (begins, 11.0),
                (ends + 1.0, 15.0),
                (cold - 0.6, 17.0),
                (cold + PASSES_IN, 12.5),
                (27.0, 10.5),
            ],
            hour,
        );
    let spread = track(
        [
            (-3.0, 4.0),
            (begins - 1.0, 5.0),
            (begins + 2.0, 1.4),
            (cold, 1.0),
            (cold + 2.5, 4.5),
            (27.0, 3.0),
        ],
        hour,
    );
    Air {
        speed: strength
            * track(
                [
                    (-3.0, 3.5),
                    (begins, 6.5),
                    (ends, 8.0),
                    (cold - 1.5, 9.0),
                    (cold, 12.0),
                    (cold + 2.0, 8.5),
                    (27.0, 7.0),
                ],
                hour,
            ),
        from: from(track(
            [
                (-3.0, 180.0),
                (begins, 200.0),
                (ends, 228.0),
                (cold - PASSES_IN / 2.0, 238.0),
                (cold + PASSES_IN / 2.0, 295.0),
                (27.0, 285.0),
            ],
            hour,
        )),
        gustiness: track(
            [
                (begins, 1.35),
                (cold - 1.5, 1.45),
                (cold, 1.9),
                (cold + 2.0, 1.65),
            ],
            hour,
        ),
        cover: track(
            [
                (begins - 6.0, 0.2),
                (begins - 2.0, 0.9),
                (begins - 0.5, 1.0),
                (cold + PASSES_IN / 2.0, 1.0),
                (cold + 3.0, 0.5),
            ],
            hour,
        ),
        base: track(
            [
                (begins - 6.0, 4000.0),
                (begins, 1800.0),
                (ends, 500.0),
                (cold, 450.0),
                (cold + 2.5, 1000.0),
            ],
            hour,
        ),
        heaped: track([(cold - 0.6, 0.0), (cold + 2.0, 1.0)], hour),
        rain: track(
            [
                (begins, 0.0),
                (begins + 1.0, 0.6 * steady),
                (ends - 1.0, steady),
                (ends + 0.5, drizzle),
                (cold - PASSES_IN, drizzle),
                (cold, burst),
                (cold + PASSES_IN / 2.0, 0.0),
            ],
            hour,
        ),
        showery: track([(cold - 0.6, 0.0), (cold + 0.6, 1.0)], hour),
        temperature,
        dew_point: temperature - spread,
        sea_fog: 0.0,
        fog_front: 0.0,
        ..Air::STORMLESS
    }
}
