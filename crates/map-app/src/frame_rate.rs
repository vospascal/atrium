//! How fast the window draws: the frames it presents, counted over half a second at a time. The window
//! draws only when something changes, or every frame while the living water is in sight, so a gap
//! longer than `IDLE` is the window resting, not a slow frame: it starts a new count and is not one of
//! the frames. Presenting waits for the display, so the count is at most the display's rate.
//! Pure: the window gives it the times, in seconds.

use serde::Serialize;

/// A reading of the frames drawn over the last half second or so.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct FrameRate {
    /// Frames a second.
    pub per_second: f64,
    /// The mean time from one frame to the next, in milliseconds.
    pub mean_ms: f64,
    /// The longest of them: a frame that stuttered.
    pub worst_ms: f64,
    /// How many frames it is of.
    pub frames: u32,
}

impl std::fmt::Display for FrameRate {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "{:.0} fps ({:.1} ms a frame, worst {:.1})",
            self.per_second, self.mean_ms, self.worst_ms
        )
    }
}

#[derive(Debug, Default)]
pub struct FrameCounter {
    last: Option<f64>,
    frames: u32,
    seconds: f64,
    worst: f64,
    reading: Option<FrameRate>,
}

impl FrameCounter {
    /// How long a count is before it is read.
    pub const EVERY: f64 = 0.5;
    /// A gap longer than this between two frames is the window resting.
    pub const IDLE: f64 = 0.25;

    /// A frame was presented at `at` seconds; a new reading when this one completes a count.
    pub fn frame(&mut self, at: f64) -> Option<FrameRate> {
        let previous = self.last.replace(at);
        let gap = at - previous?;
        if !(0.0..=Self::IDLE).contains(&gap) {
            // resting, or the clock went back: the count starts again from here
            self.frames = 0;
            self.seconds = 0.0;
            self.worst = 0.0;
            return None;
        }
        self.frames += 1;
        self.seconds += gap;
        self.worst = self.worst.max(gap);
        if self.seconds < Self::EVERY {
            return None;
        }
        let reading = FrameRate {
            per_second: f64::from(self.frames) / self.seconds,
            mean_ms: self.seconds / f64::from(self.frames) * 1000.0,
            worst_ms: self.worst * 1000.0,
            frames: self.frames,
        };
        self.frames = 0;
        self.seconds = 0.0;
        self.worst = 0.0;
        self.reading = Some(reading);
        Some(reading)
    }

    /// The last reading, if a count has completed.
    pub fn reading(&self) -> Option<FrameRate> {
        self.reading
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frames(counter: &mut FrameCounter, from: f64, every: f64, count: usize) -> Vec<FrameRate> {
        (0..count)
            .filter_map(|index| counter.frame(from + index as f64 * every))
            .collect()
    }

    #[test]
    fn steady_frames_read_as_their_rate_every_half_second() {
        let mut counter = FrameCounter::default();
        let readings = frames(&mut counter, 10.0, 1.0 / 120.0, 241);
        assert_eq!(readings.len(), 4, "{readings:?}");
        for reading in &readings {
            assert!((reading.per_second - 120.0).abs() < 0.5, "{reading:?}");
            assert!((reading.mean_ms - 8.333).abs() < 0.05, "{reading:?}");
            assert!((reading.worst_ms - 8.333).abs() < 0.05, "{reading:?}");
        }
        assert_eq!(counter.reading(), readings.last().copied());
    }

    #[test]
    fn a_stutter_shows_as_the_worst_and_lowers_the_rate() {
        let mut counter = FrameCounter::default();
        let mut at = 0.0;
        counter.frame(at);
        let mut readings = Vec::new();
        for index in 0..100 {
            at += if index == 40 { 0.1 } else { 1.0 / 60.0 };
            readings.extend(counter.frame(at));
        }
        // the count the stutter is in says it; the ones before and after do not
        assert_eq!(readings.len(), 3, "{readings:?}");
        for steady in [readings[0], readings[2]] {
            assert!((steady.worst_ms - 16.667).abs() < 0.01, "{steady:?}");
        }
        assert!(
            (readings[1].worst_ms - 100.0).abs() < 1e-6,
            "{:?}",
            readings[1]
        );
        assert!(readings[1].per_second < 60.0, "{:?}", readings[1]);
    }

    #[test]
    fn a_resting_window_starts_a_new_count_and_is_not_a_slow_frame() {
        let mut counter = FrameCounter::default();
        assert!(frames(&mut counter, 0.0, 1.0 / 60.0, 20).is_empty());
        // three seconds of nothing, then steady frames again: the rest is not in any reading
        let readings = frames(&mut counter, 3.3, 1.0 / 60.0, 40);
        assert_eq!(readings.len(), 1);
        assert!(
            (readings[0].per_second - 60.0).abs() < 0.5,
            "{:?}",
            readings[0]
        );
        assert!(readings[0].worst_ms < 17.0, "{:?}", readings[0]);
        assert_eq!(
            readings[0].to_string(),
            "60 fps (16.7 ms a frame, worst 16.7)"
        );
    }

    #[test]
    fn nothing_is_read_before_a_count_completes() {
        let mut counter = FrameCounter::default();
        assert_eq!(counter.frame(1.0), None);
        assert_eq!(counter.frame(1.1), None);
        assert_eq!(counter.reading(), None);
    }
}
