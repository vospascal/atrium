//! The weather to come as text, an hour a line: what the `world` tool answers and the command line prints.

use std::fmt::Write;

use super::over_time::called;
use super::{weather_at, Moment, Pins, Weather, OKTAS};
use crate::daytime::clock_words;
use crate::geometry::MetreRect;

/// The hours `hours` from `moment` on over the ground of a map, at whole steps of an hour, with what `pins` holds held.
pub fn forecast(moment: Moment, hours: u32, pins: &Pins, over: MetreRect) -> String {
    let mut text = format!("the weather of seed {}", moment.seed);
    if !pins.is_empty() {
        let _ = write!(text, ", held: {pins}");
    }
    text.push('\n');
    let mut day = None;
    for hour in 0..hours {
        let at = moment.later(f64::from(hour));
        if day != Some(at.day) {
            day = Some(at.day);
            let _ = writeln!(text, "day {}: {}", at.day, called(at.seed, at.day));
            text.push_str(
                " time  sky                 wind          gusts  rain  air   dew pt  damp  one sees  fog    dew  shade  ground  thunder\n",
            );
        }
        let _ = writeln!(
            text,
            "{:>5}  {}",
            clock_words(at.hour),
            line(&weather_at(at, pins, over))
        );
    }
    text
}

fn line(weather: &Weather) -> String {
    let wind = weather.wind();
    let some = |value: f64, least: f64, words: String| {
        if value < least {
            "-".to_string()
        } else {
            words
        }
    };
    let foggy = weather.visibility() < 1000.0 && weather.fog_extinction() > 0.0;
    format!(
        "{:<19} {:>4.1} m/s {:<4} {:>5.1}  {:>4}  {:>4.1}  {:>5.1}  {:>3.0} %  {:>8}  {:>5}  {:>4}  {:>5}  {:>6}  {}",
        sky(weather),
        wind.speed(),
        wind.compass_point(),
        wind.speed() * weather.value(super::Quantity::Gustiness),
        some(weather.rain(), 0.05, format!("{:.1}", weather.rain())),
        weather.temperature(),
        weather.dew_point(),
        100.0 * weather.humidity(),
        if weather.visibility() < 1000.0 {
            format!("{:.0} m", weather.visibility())
        } else {
            format!("{:.0} km", weather.visibility() / 1000.0)
        },
        some(
            weather.fog_depth(),
            if foggy { 0.0 } else { f64::INFINITY },
            format!("{:.0} m", weather.fog_depth())
        ),
        some(weather.dew(), 0.005, format!("{:.2}", weather.dew())),
        some(
            weather.shade_dew(),
            0.005,
            format!("{:.2}", weather.shade_dew())
        ),
        some(
            weather.wetness(),
            0.005,
            format!("{:.0} %", 100.0 * weather.wetness())
        ),
        storm(weather),
    )
}

/// A thunderstorm in words: how heavy, and how far the edge of its rain is before the map or past it.
pub(super) fn storm(weather: &Weather) -> String {
    let [heavy, front] =
        [super::Quantity::Thunder, super::Quantity::StormFront].map(|held| weather.value(held));
    if heavy < 0.01 {
        return "-".into();
    }
    let kilometres = front.abs() / 1000.0;
    let place = if front > 0.0 {
        format!("{kilometres:.0} km off")
    } else if front > -super::thunderstorm::BURST {
        "over the map".to_string()
    } else {
        format!("{kilometres:.0} km past")
    };
    format!("a thunderstorm of {:.0} % {place}", 100.0 * heavy)
}

/// The cloud in words: how much, and whether it lies in a layer or stands in heaps.
fn sky(weather: &Weather) -> String {
    let oktas = (weather.cover() * OKTAS).round();
    let how_much = match oktas as u32 {
        0 => return "clear".into(),
        1 | 2 => "few",
        3 | 4 => "scattered",
        5..=7 => "broken",
        _ => "overcast",
    };
    let heaped = weather.value(super::Quantity::CloudHeaped) > 0.5;
    format!(
        "{how_much} {} {oktas}/8",
        if heaped { "heaps" } else { "layer" }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_forecast_has_a_line_an_hour_and_says_each_day_and_what_is_held() {
        let moment = Moment::parse("5,0,20").unwrap();
        let text = forecast(
            moment,
            24,
            &Pins::parse("rain=3").unwrap(),
            crate::weather::A_USUAL_MAP,
        );
        assert!(text.starts_with("the weather of seed 5, held: rain=3\nday 0: calm"));
        assert!(text.contains("\nday 1: "));
        let hours: Vec<&str> = text.lines().filter(|line| line.contains("m/s")).collect();
        assert_eq!(hours.len(), 24);
        assert!(hours[0].starts_with("20:00") && hours[4].starts_with("00:00"));
        assert!(hours.iter().all(|line| line.contains(" 3.0 ")));
    }
}
