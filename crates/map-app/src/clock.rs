//! The living water's clock: a value in seconds that runs at a rate, or stands still. The window's
//! runs from the moment it opens; a headless world's stands at the value it is given (a picture is
//! of one moment). The `world` tool sets it, so an agent can ask for the sea at a time and keep it
//! there while it looks.

/// A clock. `now` is always the caller's own real time in seconds, so the clock holds no timer and is
/// tested without waiting.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Clock {
    /// The clock's value at `anchored_at`.
    value: f64,
    anchored_at: f64,
    paused: bool,
    rate: f64,
}

/// The most the clock runs at, in seconds of its own for each real second.
pub const MOST_RATE: f64 = 100.0;

impl Clock {
    /// Running from 0 at rate 1: the window's.
    pub fn running() -> Clock {
        Clock {
            value: 0.0,
            anchored_at: 0.0,
            paused: false,
            rate: 1.0,
        }
    }

    /// Standing at 0: a headless world's.
    pub fn standing() -> Clock {
        Clock {
            paused: true,
            ..Clock::running()
        }
    }

    pub fn seconds(&self, now: f64) -> f64 {
        if self.paused {
            self.value
        } else {
            self.value + (now - self.anchored_at) * self.rate
        }
    }

    pub fn paused(&self) -> bool {
        self.paused
    }

    pub fn rate(&self) -> f64 {
        self.rate
    }

    /// Changes what is given; the value is continuous across a change of rate or pause.
    pub fn change(
        &mut self,
        now: f64,
        value: Option<f64>,
        paused: Option<bool>,
        rate: Option<f64>,
    ) -> Result<(), String> {
        if let Some(value) = value {
            if !value.is_finite() || value < 0.0 {
                return Err(format!("the time is seconds from 0, not {value}"));
            }
        }
        if let Some(rate) = rate {
            if !rate.is_finite() || !(0.0..=MOST_RATE).contains(&rate) {
                return Err(format!("the rate is from 0 to {MOST_RATE}, not {rate}"));
            }
        }
        let current = self.seconds(now);
        self.value = value.unwrap_or(current);
        self.anchored_at = now;
        self.paused = paused.unwrap_or(self.paused);
        self.rate = rate.unwrap_or(self.rate);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_running_clock_follows_real_time_and_a_standing_one_does_not() {
        let running = Clock::running();
        assert_eq!(running.seconds(7.5), 7.5);
        assert_eq!(Clock::standing().seconds(7.5), 0.0);
    }

    #[test]
    fn a_change_of_rate_or_pause_keeps_the_value_it_had() {
        let mut clock = Clock::running();
        clock.change(10.0, None, None, Some(2.0)).unwrap();
        assert_eq!(clock.seconds(10.0), 10.0);
        assert_eq!(clock.seconds(11.0), 12.0);
        clock.change(11.0, None, Some(true), None).unwrap();
        assert_eq!(clock.seconds(50.0), 12.0);
        clock.change(50.0, Some(3.0), Some(false), None).unwrap();
        assert_eq!(clock.seconds(51.0), 5.0);
    }

    #[test]
    fn what_is_not_a_time_or_a_rate_is_refused_and_changes_nothing() {
        let mut clock = Clock::running();
        let before = clock;
        assert!(clock.change(1.0, Some(-1.0), None, None).is_err());
        assert!(clock.change(1.0, None, None, Some(1000.0)).is_err());
        assert!(clock.change(1.0, Some(f64::NAN), None, None).is_err());
        assert_eq!(clock, before);
    }
}
