//! The day's clock: one time that moves the sun's hour and the tide together (Pascal, 2026-12-13: "a way
//! to move time and also then tide"). The hour of the day (`sun.rs`) and the hours after high water
//! (`tide.rs`) are kept as they were, and the clock moves both by the same hours, so which tide comes at
//! which hour is chosen once (the `V` key, `world {"tide"}`) and then follows: a tide is 12.42 hours, so
//! high water comes about 50 minutes later each day, as it does, without being written anywhere.
//!
//! Pure: what a step of the clock does to the hour and the tide, and how fast it may run. The window
//! runs it from its frames (`App::frame_draws`); a headless world keeps it standing, as a picture is one
//! moment.

use crate::tide;

/// The speeds the clock runs at, in seconds of the day for each real second: a minute, ten minutes and
/// an hour a second. A whole day is 24 minutes, 2.4 minutes or 24 seconds.
pub const SPEEDS: [f64; 3] = [60.0, 600.0, 3600.0];

/// The hour the clock starts from when the light is the drawing's own: noon, the nearest to the
/// drawing's high light.
pub const FROM_DRAWN: f64 = 12.0;

/// Whether the day's clock runs, and how fast.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct Day {
    pub playing: bool,
    /// Seconds of the day for each real second, one of `SPEEDS`.
    pub speed: f64,
}

impl Default for Day {
    fn default() -> Day {
        Day {
            playing: false,
            speed: SPEEDS[1],
        }
    }
}

impl Day {
    /// The hours of the day that pass in `real_seconds` of the window's time: none while it stands.
    pub fn hours_in(self, real_seconds: f64) -> f64 {
        if self.playing {
            real_seconds.max(0.0) * self.speed / 3600.0
        } else {
            0.0
        }
    }

    /// The seconds the clouds drift in `real_seconds` while the clock runs: the day's own, but over about a minute a
    /// second they would fly by, and they keep to that.
    pub fn clouds_in(self, real_seconds: f64) -> f64 {
        const FASTEST: f64 = 60.0;
        (3600.0 * self.hours_in(real_seconds)).min(FASTEST * real_seconds.max(0.0))
    }

    /// The next speed, back to the slowest after the fastest.
    pub fn next_speed(self) -> f64 {
        let index = SPEEDS
            .iter()
            .position(|speed| *speed == self.speed)
            .map_or(0, |index| (index + 1) % SPEEDS.len());
        SPEEDS[index]
    }
}

/// Why a speed is refused, if it is: it is one of `SPEEDS`.
pub fn speed_refusal(speed: f64) -> Option<String> {
    (!SPEEDS.contains(&speed)).then(|| {
        format!(
            "the day's clock runs at {} seconds of the day a second, not {speed}",
            SPEEDS.map(|speed| speed.to_string()).join(", ")
        )
    })
}

/// What its speed is called on the panel.
pub fn speed_name(speed: f64) -> String {
    if speed >= 3600.0 {
        format!("{} h/s", speed / 3600.0)
    } else {
        format!("{} min/s", speed / 60.0)
    }
}

/// Why a step of the clock is refused, if it is: it is a number of hours, at most two days either way.
pub fn advance_refusal(hours: f64) -> Option<String> {
    (!hours.is_finite() || hours.abs() > 48.0).then(|| {
        format!("the day's clock moves at most 48 hours at a time, either way, not {hours}")
    })
}

/// The hour of the day and the tide `hours` later (or earlier, if negative): both move by the same
/// time, each round its own cycle. From the drawing's own light the clock starts at `FROM_DRAWN`.
pub fn advanced(hour: Option<f64>, tide_hours: f64, hours: f64) -> (f64, f64) {
    let hour = hour.unwrap_or(FROM_DRAWN);
    (
        (hour + hours).rem_euclid(24.0),
        (tide_hours + hours).rem_euclid(tide::PERIOD_HOURS),
    )
}

/// The tide in words: how far below high water the sea is and whether it is going out or coming in.
pub fn tide_words(tide_hours: f64) -> String {
    let fall = tide::fall(tide_hours);
    let going_out = tide_hours < tide::PERIOD_HOURS / 2.0;
    if fall < 0.05 {
        "high water".into()
    } else if fall > atrium_tiles::TIDE_RANGE_METRES - 0.05 {
        "low water".into()
    } else {
        format!(
            "{fall:.1} m below high water, {}",
            if going_out { "going out" } else { "coming in" }
        )
    }
}

/// An hour of the day as the panel writes it: 18:05.
pub fn clock_words(hour: f64) -> String {
    let minutes = (hour * 60.0).round() as i64 % (24 * 60);
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sun_and_the_tide_move_by_the_same_hours_each_round_its_own_cycle() {
        let (hour, tide_hours) = advanced(Some(22.0), 12.0, 3.0);
        assert!((hour - 1.0).abs() < 1e-12, "past midnight: {hour}");
        assert!((tide_hours - (15.0 - tide::PERIOD_HOURS)).abs() < 1e-12);
        // and back
        let (hour, tide_hours) = advanced(Some(hour), tide_hours, -3.0);
        assert!((hour - 22.0).abs() < 1e-9 && (tide_hours - 12.0).abs() < 1e-9);
        // from the drawing's light the clock starts at noon
        assert_eq!(advanced(None, 0.0, 0.0), (FROM_DRAWN, 0.0));
    }

    #[test]
    fn high_water_comes_about_fifty_minutes_later_each_day() {
        // high water at 06:00; a day later it is high water again 0.84 hours after six
        let (_, tide_hours) = advanced(Some(6.0), 0.0, 24.0);
        let later_by = tide::PERIOD_HOURS - tide_hours;
        let minutes = (2.0 * tide::PERIOD_HOURS - 24.0) * 60.0;
        assert!((later_by * 60.0 - minutes).abs() < 1e-9);
        assert!((minutes - 50.4).abs() < 0.1, "{minutes} minutes");
    }

    #[test]
    fn the_clock_runs_only_while_it_plays_and_its_speeds_go_round() {
        let mut day = Day::default();
        assert_eq!(day.hours_in(1.0), 0.0);
        day.playing = true;
        assert!(
            (day.hours_in(6.0) - 1.0).abs() < 1e-12,
            "ten minutes a second"
        );
        assert_eq!(day.hours_in(-1.0), 0.0);
        day.speed = SPEEDS[2];
        assert_eq!(day.next_speed(), SPEEDS[0]);
        assert!(speed_refusal(600.0).is_none() && speed_refusal(500.0).is_some());
        assert_eq!(speed_name(600.0), "10 min/s");
        assert_eq!(speed_name(3600.0), "1 h/s");
    }

    #[test]
    fn the_panel_says_the_time_and_where_the_tide_is() {
        assert_eq!(clock_words(18.0 + 5.0 / 60.0), "18:05");
        assert_eq!(clock_words(23.999), "00:00");
        assert_eq!(tide_words(0.0), "high water");
        assert_eq!(tide_words(tide::PERIOD_HOURS / 2.0), "low water");
        assert_eq!(tide_words(3.0), "0.7 m below high water, going out");
        assert!(tide_words(9.5).ends_with("coming in"));
    }
}
