//! Warm damp air drifts in over a sea that is still cold: fog comes with the light wind off the water and stands
//! over the coast through the night and the morning. The sun thins it from the ground up to a low grey cloud with
//! some brightness in the afternoon, and with the evening it is back. Such days come from April to September; that
//! the fog lifts by day and how much is by eye.

use super::{daily, from, track, Air, Day};

pub(super) fn air(day: &Day, hour: f64) -> Air {
    let own = day.own;
    // the sea's own warmth in early June and little more by day
    let temperature = daily(own.between(10.5, 12.0, 1), own.between(13.5, 15.5, 2), hour);
    let clears = own.between(1.2, 3.2, 3);
    let spread = track(
        [
            (-3.0, 0.8),
            (2.0, 0.15),
            (8.0, 0.15),
            (13.5, clears),
            (16.0, clears),
            (21.0, 0.5),
            (27.0, 0.3),
        ],
        hour,
    );
    let blows = own.between(1.8, 3.0, 4);
    Air {
        speed: blows * track([(6.0, 0.85), (14.0, 1.15), (20.0, 0.85)], hour),
        from: from(day.spell.between(280.0, 335.0, 1)),
        gustiness: 1.2,
        cover: track(
            [
                (9.0, 0.95),
                (13.5, own.between(0.4, 0.85, 5)),
                (16.0, own.between(0.4, 0.85, 5)),
                (20.0, 0.95),
            ],
            hour,
        ),
        base: track(
            [(8.0, 120.0), (14.0, 450.0), (16.0, 450.0), (21.0, 150.0)],
            hour,
        ),
        heaped: 0.0,
        rain: 0.0,
        showery: 0.0,
        temperature,
        dew_point: temperature - spread,
    }
}
