//! A short flight between two perches: the path a bird takes and where it is
//! along it.
//!
//! The path is a shallow arc over the straight line between the two spots:
//! it rises by a tenth of the horizontal distance, never more than 3 m, so a
//! bird that crosses a field flies a little up and down and one that hops a
//! metre barely leaves the line. The bird eases in and out of it, as a
//! take-off and a landing are slower than the middle of the hop.
//!
//! Everything here is pure arithmetic on a clock in samples, so a source
//! follows a flight on the audio thread without allocating.

use crate::types::Vec3;

/// How much of the horizontal distance the arc rises above the straight line.
pub const RISE_FRACTION: f32 = 0.1;

/// The most the arc rises above the straight line (m), however far the hop:
/// at most that far above the higher end.
pub const MOST_RISE_METRES: f32 = 3.0;

/// Segments the arc is measured in: far more than a shallow arc needs, so the
/// length is exact to well under a millimetre.
const LENGTH_SEGMENTS: usize = 64;

/// The way from one spot to another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlightPath {
    pub from: Vec3,
    pub to: Vec3,
}

impl FlightPath {
    /// How far the middle of the arc lies above the straight line (m): a
    /// tenth of the horizontal distance, at most [`MOST_RISE_METRES`].
    pub fn rise(&self) -> f32 {
        let horizontal = (self.to.x - self.from.x).hypot(self.to.y - self.from.y);
        (horizontal * RISE_FRACTION).min(MOST_RISE_METRES)
    }

    /// The point a fraction `fraction` (0 to 1) of the way along the arc,
    /// counted evenly along the line between the ends.
    fn along(&self, fraction: f32) -> Vec3 {
        let straight = self.from + (self.to - self.from) * fraction;
        Vec3::new(
            straight.x,
            straight.y,
            straight.z + self.rise() * 4.0 * fraction * (1.0 - fraction),
        )
    }

    /// How long the arc is (m).
    pub fn length(&self) -> f32 {
        let mut length = 0.0;
        let mut previous = self.from;
        for segment in 1..=LENGTH_SEGMENTS {
            let point = self.along(segment as f32 / LENGTH_SEGMENTS as f32);
            length += previous.distance_to(point);
            previous = point;
        }
        length
    }

    /// Where the bird is `progress` (0 to 1) of the way through its flight
    /// in time: eased in and out, so it leaves and lands slowly. Exactly the
    /// start at 0 and exactly the end from 1 on.
    pub fn at_progress(&self, progress: f32) -> Vec3 {
        if progress <= 0.0 {
            return self.from;
        }
        if progress >= 1.0 {
            return self.to;
        }
        self.along(progress * progress * (3.0 - 2.0 * progress))
    }
}

/// A flight the plan asks of a voice, on the session's clock in samples.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
    pub path: FlightPath,
    /// When it takes off, in output samples on the session's clock.
    pub at_sample: u64,
    /// How long it lasts (samples); 0 is no flight at all, the bird put on
    /// its spot.
    pub duration_samples: u64,
    /// How far into the flight it starts (samples): more than 0 only for a
    /// scene moved into the middle of one.
    pub skip_samples: u64,
}

impl Flight {
    /// The sample at which it has landed.
    pub fn lands_at_sample(&self) -> u64 {
        (self.at_sample + self.duration_samples).saturating_sub(self.skip_samples)
    }

    /// Where the bird is at `clock_sample`, once the flight has begun: on
    /// the arc while it lasts, on its target from then on.
    pub fn position_at(&self, clock_sample: u64) -> Vec3 {
        if self.duration_samples == 0 {
            return self.path.to;
        }
        let elapsed = clock_sample.saturating_sub(self.at_sample) + self.skip_samples;
        self.path
            .at_progress(elapsed as f32 / self.duration_samples as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(distance: f32, rise_to: f32) -> FlightPath {
        FlightPath {
            from: Vec3::new(0.0, 0.0, 5.0),
            to: Vec3::new(distance, 0.0, 5.0 + rise_to),
        }
    }

    /// The arc rises by a tenth of the way across and never more than 3 m.
    #[test]
    fn the_arc_rises_a_tenth_of_the_way_and_at_most_three_metres() {
        assert!((path(20.0, 0.0).rise() - 2.0).abs() < 1e-6);
        assert!((path(100.0, 0.0).rise() - 3.0).abs() < 1e-6);
        assert!(path(0.0, 4.0).rise().abs() < 1e-6, "straight up has none");
        let high = path(100.0, 0.0);
        let middle = high.at_progress(0.5);
        assert!((middle.z - (5.0 + 3.0)).abs() < 1e-4, "{middle:?}");
    }

    /// Never higher than 3 m above the higher end, whichever way the ends lie.
    #[test]
    fn it_never_climbs_more_than_three_metres_above_the_higher_end() {
        for (distance, climb) in [(10.0, 0.0), (60.0, 2.0), (60.0, -4.0), (200.0, 8.0)] {
            let path = path(distance, climb);
            let higher_end = path.from.z.max(path.to.z);
            for step in 0..=200 {
                let point = path.at_progress(step as f32 / 200.0);
                assert!(point.z <= higher_end + MOST_RISE_METRES + 1e-4);
            }
        }
    }

    /// It starts exactly on the first spot and lands exactly on the second.
    #[test]
    fn it_leaves_and_lands_exactly_on_the_spots() {
        let path = path(17.3, 1.1);
        assert_eq!(path.at_progress(0.0), path.from);
        assert_eq!(path.at_progress(1.0), path.to);
        assert_eq!(path.at_progress(7.0), path.to);
    }

    /// Easing: slow at both ends, fastest in the middle, never going back.
    #[test]
    fn it_eases_in_and_out_without_going_back() {
        let path = path(20.0, 0.0);
        let along: Vec<f32> = (0..=100)
            .map(|step| path.at_progress(step as f32 / 100.0).x)
            .collect();
        assert!(along.windows(2).all(|pair| pair[1] >= pair[0]));
        let first_tenth = along[10] - along[0];
        let middle_tenth = along[55] - along[45];
        assert!(middle_tenth > 4.0 * first_tenth);
    }

    /// The arc is a parabola that rises h over a span L, whose length is
    /// known exactly: ½·√(L² + 16h²) + L²/(8h) · asinh(4h / L).
    #[test]
    fn the_arc_is_a_little_longer_than_the_straight_line() {
        let (span, rise): (f32, f32) = (20.0, 2.0);
        let exact = 0.5 * (span * span + 16.0 * rise * rise).sqrt()
            + span * span / (8.0 * rise) * (4.0 * rise / span).asinh();
        let path = path(span, 0.0);
        assert!((path.length() - exact).abs() < 0.005, "{}", path.length());
        assert!(path.length() > span && path.length() < 1.03 * span);
    }

    /// A flight begun partway is that far along, and one with no duration is
    /// a bird put on its spot.
    #[test]
    fn a_flight_is_followed_by_the_clock() {
        let flight = Flight {
            path: path(20.0, 0.0),
            at_sample: 1000,
            duration_samples: 400,
            skip_samples: 0,
        };
        assert_eq!(flight.position_at(1000), flight.path.from);
        let halfway = flight.position_at(1200);
        assert!((halfway.x - 10.0).abs() < 1e-3);
        assert_eq!(flight.position_at(1400), flight.path.to);
        assert_eq!(flight.lands_at_sample(), 1400);

        let resumed = Flight {
            at_sample: 5000,
            skip_samples: 200,
            ..flight
        };
        assert!((resumed.position_at(5000).x - 10.0).abs() < 1e-3);
        assert_eq!(resumed.lands_at_sample(), 5200);

        let put = Flight {
            duration_samples: 0,
            ..flight
        };
        assert_eq!(put.position_at(0), put.path.to);
    }
}
