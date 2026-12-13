//! The day's panel's picture as an SVG text, drawn by resvg like the layers' (`layers_svg.rs`). Where
//! everything is comes from `day_panel.rs`, which a click reads too.

use std::fmt::Write;

use crate::day_panel::{self, HEIGHT, PLAY, SPEED, TEXT_LEFT, TRACK_Y, WIDTH};
use crate::daytime::{self, Day};
use crate::rasterise;
use crate::renderer::Renderer;
use crate::scene::Slot;
use crate::screen::Screen;
use crate::sun::Sun;

const PAPER: &str = "#f4f1ea";
const TEXT: &str = "#2b2b26";
const QUIET: &str = "#6b6a60";
const OUTLINE: &str = "#00000033";
const DAYLIGHT: &str = "#e9d79a";
const NIGHT: &str = "#46506a";
const THUMB: &str = "#d9822b";

/// What the picture shows, rounded to what can be seen of it, so a running clock draws it again a few
/// times a second at most and not every frame: the hour to five minutes (the slider's track is about
/// 13 pixels an hour) and the tide to a tenth of a metre, as its words say it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub playing: bool,
    /// The speed's name.
    pub speed: String,
    /// The hour of the day in minutes, in steps of five; `None` is the drawing's own light.
    pub minutes: Option<i64>,
    pub tide: String,
}

impl Shown {
    pub fn of(hour: Option<f64>, tide_hours: f64, day: Day) -> Shown {
        Shown {
            playing: day.playing,
            speed: daytime::speed_name(day.speed),
            minutes: hour.map(|hour| ((hour * 60.0 / 5.0).round() as i64 * 5) % (24 * 60)),
            tide: daytime::tide_words(tide_hours),
        }
    }
}

/// The track coloured by whether the sun is up, a quarter of an hour at a time.
fn track(svg: &mut String) {
    let step = 0.25;
    let width = day_panel::x_of(step) - day_panel::x_of(0.0);
    for index in 0..(24.0 / step) as usize {
        let hour = index as f64 * step;
        let up = Sun::at(hour + step / 2.0).elevation > 0.0;
        let _ = writeln!(
            svg,
            "<rect x=\"{:.2}\" y=\"{}\" width=\"{:.2}\" height=\"8\" fill=\"{}\"/>",
            day_panel::x_of(hour),
            TRACK_Y - 4.0,
            width + 0.3,
            if up { DAYLIGHT } else { NIGHT }
        );
    }
    let _ = writeln!(
        svg,
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"8\" rx=\"2\" fill=\"none\" stroke=\"{OUTLINE}\"/>",
        day_panel::x_of(0.0),
        TRACK_Y - 4.0,
        day_panel::x_of(24.0) - day_panel::x_of(0.0)
    );
    for hour in [0, 6, 12, 18, 24] {
        let _ = writeln!(
            svg,
            "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"10\" fill=\"{QUIET}\">{hour}</text>",
            day_panel::x_of(f64::from(hour)),
            TRACK_Y + 20.0
        );
    }
}

/// The panel as it shows `shown`.
pub fn write(shown: &Shown) -> String {
    let mut svg = String::new();
    let _ = writeln!(
        svg,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{WIDTH}\" height=\"{HEIGHT}\" font-family=\"sans-serif\">"
    );
    let _ = writeln!(
        svg,
        "<rect x=\"0.5\" y=\"0.5\" width=\"{}\" height=\"{}\" rx=\"8\" fill=\"{PAPER}\" fill-opacity=\"0.95\" stroke=\"{OUTLINE}\"/>",
        WIDTH - 1.0,
        HEIGHT - 1.0
    );
    // the play button: a triangle while the clock stands, two bars while it runs
    let [left, top, width, height] = PLAY;
    let (middle_x, middle_y) = (left + width / 2.0, top + height / 2.0);
    let _ = writeln!(
        svg,
        "<circle cx=\"{middle_x}\" cy=\"{middle_y}\" r=\"{}\" fill=\"{TEXT}\"/>",
        width / 2.0
    );
    if shown.playing {
        for offset in [-5.0, 2.0] {
            let _ = writeln!(
                svg,
                "<rect x=\"{}\" y=\"{}\" width=\"3.5\" height=\"14\" fill=\"{PAPER}\"/>",
                middle_x + offset,
                middle_y - 7.0
            );
        }
    } else {
        let _ = writeln!(
            svg,
            "<path d=\"M{} {} L{} {} L{} {} Z\" fill=\"{PAPER}\"/>",
            middle_x - 4.0,
            middle_y - 8.0,
            middle_x + 8.0,
            middle_y,
            middle_x - 4.0,
            middle_y + 8.0
        );
    }
    track(&mut svg);
    // the time and the tide in words, and the thumb on the hour
    let time = match shown.minutes {
        Some(minutes) => {
            let hour = minutes as f64 / 60.0;
            let _ = writeln!(
                svg,
                "<circle cx=\"{:.2}\" cy=\"{TRACK_Y}\" r=\"8\" fill=\"{THUMB}\" stroke=\"{TEXT}\" stroke-width=\"1.5\"/>",
                day_panel::x_of(hour)
            );
            daytime::clock_words(hour)
        }
        None => "the drawing's light".into(),
    };
    let _ = writeln!(
        svg,
        "<text x=\"{TEXT_LEFT}\" y=\"{}\" font-size=\"16\" font-weight=\"bold\" fill=\"{TEXT}\">{time}</text>",
        TRACK_Y + 1.0
    );
    let _ = writeln!(
        svg,
        "<text x=\"{TEXT_LEFT}\" y=\"{}\" font-size=\"11\" fill=\"{QUIET}\">tide: {}</text>",
        TRACK_Y + 20.0,
        shown.tide
    );
    // the speed's button
    let [left, top, width, height] = SPEED;
    let _ = writeln!(
        svg,
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"5\" fill=\"{PAPER}\" stroke=\"{OUTLINE}\"/>",
        left + 0.5,
        top + 0.5,
        width - 1.0,
        height - 1.0
    );
    let _ = writeln!(
        svg,
        "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" dominant-baseline=\"central\" font-size=\"11\" fill=\"{TEXT}\">{}</text>",
        left + width / 2.0,
        top + height / 2.0,
        shown.speed
    );
    svg.push_str("</svg>\n");
    svg
}

/// Draws the panel's picture again and gives it to the renderer if the one it has is not of what the
/// screen shows now (`Screen::day_panel_wanted`): before a frame, in the window and offscreen.
pub fn keep_current(screen: &mut Screen, renderer: &mut Renderer) -> Result<(), String> {
    if let Some((shown, scale_factor)) = screen.day_panel_wanted() {
        let image = rasterise::draw_svg(&write(&shown), scale_factor)?;
        screen.day_panel_drawn(shown, scale_factor, image.width, image.height);
        renderer.set_image(Slot::DayPanel, &[image]);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_says_the_time_the_tide_and_the_speed_and_resvg_draws_it() {
        let day = Day {
            playing: true,
            speed: 600.0,
        };
        let shown = Shown::of(Some(18.07), 3.0, day);
        assert_eq!(shown.minutes, Some(18 * 60 + 5));
        let svg = write(&shown);
        assert!(svg.contains(">18:05</text>"));
        assert!(svg.contains("tide: 0.7 m below high water, going out"));
        assert!(svg.contains(">10 min/s</text>"));
        // the night at both ends of the track and the day in its middle
        assert!(svg.contains(NIGHT) && svg.contains(DAYLIGHT));
        let image = rasterise::draw_svg(&svg, 2.0).expect("an svg resvg reads");
        assert_eq!(
            (image.width, image.height),
            ((WIDTH * 2.0) as u32, (HEIGHT * 2.0) as u32)
        );
        let drawn = write(&Shown::of(None, 0.0, Day::default()));
        assert!(drawn.contains("the drawing's light") && !drawn.contains(THUMB));
    }

    #[test]
    fn a_running_clock_changes_the_picture_only_every_five_minutes() {
        let day = Day::default();
        assert_eq!(
            Shown::of(Some(10.0), 2.0, day),
            Shown::of(Some(10.0 + 2.0 / 60.0), 2.0 + 2.0 / 60.0, day)
        );
        assert_ne!(
            Shown::of(Some(10.0), 2.0, day),
            Shown::of(Some(10.0 + 5.0 / 60.0), 2.0, day)
        );
    }
}
