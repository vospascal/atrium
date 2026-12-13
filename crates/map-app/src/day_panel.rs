//! The day's panel at the top of the map, in its middle, where the sky is (Pascal, 2026-12-13: "time and
//! tide with a gui"): a button that runs or stands the day's clock (`daytime.rs`), a slider of the
//! hours of the day, the time and the tide in words, and the clock's speed. Pure: where everything is,
//! which the picture (`day_panel_svg.rs`) and a click agree on. Sizes are logical pixels, from the
//! panel's top left.

/// What a click on the panel does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hit {
    /// The clock runs or stands.
    Play,
    /// The clock's next speed.
    Speed,
    /// The slider: the hour of the day under the pointer, from 0 up to 24.
    Slider(f64),
}

/// How wide and tall the panel is.
pub const WIDTH: f64 = 580.0;
pub const HEIGHT: f64 = 64.0;

/// Space between the panel and the map area's top edge.
const MARGIN: f64 = 14.0;

/// The play button.
pub const PLAY: [f64; 4] = [10.0, 12.0, 40.0, 40.0];

/// The slider's track: where 0:00 and 24:00 are, and the height its middle is at.
pub const TRACK_LEFT: f64 = 66.0;
pub const TRACK_RIGHT: f64 = 282.0;
pub const TRACK_Y: f64 = 26.0;

/// How far above and below the track a press still takes the slider.
const TRACK_REACH: f64 = 18.0;

/// Where the time and the tide are written.
pub const TEXT_LEFT: f64 = 298.0;

/// The speed's button.
pub const SPEED: [f64; 4] = [WIDTH - 86.0, 20.0, 76.0, 24.0];

// nothing of the panel lies on another part of it, checked when compiled
const _: () = assert!(PLAY[0] + PLAY[2] < TRACK_LEFT - 8.0 && TRACK_RIGHT + 8.0 < TEXT_LEFT);
const _: () = assert!(TEXT_LEFT + 190.0 < SPEED[0]);

/// Where the panel's top left corner is, in a map area that begins `map_left` from the window's left
/// and is `map_width` wide: in its middle at the top, or at its left if it is narrower than the panel.
pub fn corner(map_left: f64, map_width: f64) -> (f64, f64) {
    (map_left + ((map_width - WIDTH) / 2.0).max(MARGIN), MARGIN)
}

/// The x of an hour of the day on the track.
pub fn x_of(hour: f64) -> f64 {
    TRACK_LEFT + (TRACK_RIGHT - TRACK_LEFT) * hour.clamp(0.0, 24.0) / 24.0
}

/// The hour of the day at `x` on the track, held to the track's ends, short of 24 (which is 0).
pub fn hour_at(x: f64) -> f64 {
    (24.0 * (x - TRACK_LEFT) / (TRACK_RIGHT - TRACK_LEFT)).clamp(0.0, 24.0 - 1.0 / 60.0)
}

/// What a press at `(x, y)` in the panel does, if anything.
pub fn hit(x: f64, y: f64) -> Option<Hit> {
    let inside = |[left, top, width, height]: [f64; 4]| {
        x >= left && x < left + width && y >= top && y < top + height
    };
    if !(0.0..WIDTH).contains(&x) || !(0.0..HEIGHT).contains(&y) {
        return None;
    }
    if inside(PLAY) {
        return Some(Hit::Play);
    }
    if inside(SPEED) {
        return Some(Hit::Speed);
    }
    let on_track = (TRACK_LEFT - 8.0..=TRACK_RIGHT + 8.0).contains(&x);
    (on_track && (y - TRACK_Y).abs() <= TRACK_REACH).then(|| Hit::Slider(hour_at(x)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_slider_reads_back_the_hour_it_draws_and_holds_to_its_ends() {
        for hour in [0.0, 6.5, 12.0, 18.25] {
            assert!((hour_at(x_of(hour)) - hour).abs() < 1e-9, "{hour}");
        }
        assert_eq!(hour_at(TRACK_LEFT - 50.0), 0.0);
        assert!(hour_at(TRACK_RIGHT + 50.0) < 24.0);
    }

    #[test]
    fn a_press_finds_the_button_the_speed_or_the_slider_and_nothing_else() {
        let middle =
            |[left, top, width, height]: [f64; 4]| (left + width / 2.0, top + height / 2.0);
        let (x, y) = middle(PLAY);
        assert_eq!(hit(x, y), Some(Hit::Play));
        let (x, y) = middle(SPEED);
        assert_eq!(hit(x, y), Some(Hit::Speed));
        assert_eq!(hit(x_of(18.0), TRACK_Y + 10.0), Some(Hit::Slider(18.0)));
        assert_eq!(
            hit(TEXT_LEFT + 20.0, TRACK_Y),
            None,
            "the words are not a control"
        );
        assert_eq!(hit(-1.0, TRACK_Y), None);
        assert_eq!(hit(x_of(6.0), HEIGHT + 1.0), None);
    }

    #[test]
    fn it_lies_at_the_top_in_the_middle_of_the_map() {
        let (left, top) = corner(220.0, 1220.0);
        assert!((left + WIDTH / 2.0 - (220.0 + 610.0)).abs() < 1e-9);
        assert_eq!(top, MARGIN);
        assert_eq!(corner(220.0, 300.0).0, 220.0 + MARGIN);
    }
}
