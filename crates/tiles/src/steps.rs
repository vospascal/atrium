//! How long each step of a making took: of a layout, of the cutting of its pieces. It is for a
//! person who asks where the time goes; nothing that is made depends on it.

use std::fmt;
use std::time::{Duration, Instant};

/// The steps of one making and how long each took, in the order they ran.
#[derive(Debug, Clone, Default)]
pub struct StepTimes {
    steps: Vec<(&'static str, Duration)>,
}

impl StepTimes {
    /// Each step's name and how long it took, in the order they ran.
    pub fn iter(&self) -> impl Iterator<Item = (&'static str, Duration)> + '_ {
        self.steps.iter().copied()
    }

    /// All the steps together.
    pub fn total(&self) -> Duration {
        self.steps.iter().map(|(_, took)| *took).sum()
    }
}

/// The steps that took a tenth of a millisecond or more, as `links 3.1 ms, ground 5.0 ms`.
impl fmt::Display for StepTimes {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let shown: Vec<String> = self
            .steps
            .iter()
            .filter(|(_, took)| took.as_micros() >= 100)
            .map(|(name, took)| format!("{name} {:.1} ms", took.as_secs_f64() * 1000.0))
            .collect();
        formatter.write_str(&shown.join(", "))
    }
}

/// Times the steps of one making: `step` names what was done since the step before it.
pub(crate) struct Clock {
    last: Instant,
    steps: Vec<(&'static str, Duration)>,
}

impl Clock {
    pub(crate) fn new() -> Clock {
        Clock {
            last: Instant::now(),
            steps: Vec::new(),
        }
    }

    /// What ran since the clock was made, or since the step before, was `name`.
    pub(crate) fn step(&mut self, name: &'static str) {
        let now = Instant::now();
        self.steps.push((name, now - self.last));
        self.last = now;
    }

    pub(crate) fn done(self) -> StepTimes {
        StepTimes { steps: self.steps }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Layout, Start, TileMap};

    /// A measurement, not a check: how long the start map, each step of its layout and each step of
    /// the cutting take as the map grows, seed 1, past the most hexes `Start::new` allows. Run it
    /// in release:
    /// `cargo test --release -p atrium-tiles -- --ignored --nocapture the_steps_of_a_start_map_as_it_grows`.
    /// It measures 780 to 25 thousand tiles (a minute). `ATRIUM_TILES_SIZES=224x224,316x316` before
    /// the command measures those sizes instead: 50 and 100 thousand tiles, minutes each. The most
    /// memory it held is what `/usr/bin/time -l` says of the test's own program. `made` is one number
    /// for all the pieces: the same before and after a change that should only be faster.
    #[test]
    #[ignore = "a measurement: prints the time of every step for start maps of growing size"]
    fn the_steps_of_a_start_map_as_it_grows() {
        let asked = std::env::var("ATRIUM_TILES_SIZES").unwrap_or_default();
        let sizes: Vec<(usize, usize)> = if asked.is_empty() {
            vec![(30, 26), (70, 70), (100, 100), (158, 158)]
        } else {
            asked
                .split(',')
                .map(|size| {
                    let (columns, rows) = size.split_once('x').expect("a size is <columns>x<rows>");
                    (
                        columns.parse().expect("columns are a whole number"),
                        rows.parse().expect("rows are a whole number"),
                    )
                })
                .collect()
        };
        for (columns, rows) in sizes {
            let start = Start::past_the_most(columns, rows);
            let started = Instant::now();
            let map = TileMap::started(&start, 1);
            let start_time = started.elapsed();
            let (layout, layout_steps) = Layout::timed(&map, 1);
            let (pieces, piece_steps) = layout.pieces_timed();
            // One number for everything that was made: it changes if any piece's drawing, heights,
            // trees or water does, so a faster step can be seen to make the same bytes.
            let made = pieces.fingerprints().fold(0u64, |made, (piece, print)| {
                made.rotate_left(7)
                    ^ print
                    ^ ((piece.column() as u64) << 32)
                    ^ (piece.row() as u64 & 0xffff_ffff)
            });
            println!(
                "{columns}x{rows}, {} tiles, {} pieces, made {made:016x}: start map {:.0} ms, layout {:.0} ms, pieces {:.0} ms\n  layout steps: {layout_steps}\n  pieces steps: {piece_steps}",
                columns * rows,
                pieces.fingerprints().count(),
                start_time.as_secs_f64() * 1000.0,
                layout_steps.total().as_secs_f64() * 1000.0,
                piece_steps.total().as_secs_f64() * 1000.0,
            );
        }
    }

    #[test]
    fn the_steps_are_kept_in_order_and_add_up_and_a_step_of_no_time_is_not_shown() {
        let times = StepTimes {
            steps: vec![
                ("links", Duration::from_micros(3100)),
                ("ground", Duration::from_micros(40)),
                ("warp", Duration::from_millis(5)),
            ],
        };
        let names: Vec<&str> = times.iter().map(|(name, _)| name).collect();
        assert_eq!(names, ["links", "ground", "warp"]);
        assert_eq!(times.total(), Duration::from_micros(8140));
        assert_eq!(times.to_string(), "links 3.1 ms, warp 5.0 ms");
    }

    #[test]
    fn a_clock_names_what_ran_since_the_step_before() {
        let mut clock = Clock::new();
        clock.step("first");
        std::thread::sleep(Duration::from_millis(2));
        clock.step("second");
        let times = clock.done();
        let steps: Vec<(&str, Duration)> = times.iter().collect();
        assert_eq!(steps.len(), 2);
        assert_eq!((steps[0].0, steps[1].0), ("first", "second"));
        assert!(steps[1].1 >= Duration::from_millis(2));
        assert!(steps[0].1 < steps[1].1);
    }
}
