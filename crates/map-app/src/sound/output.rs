//! What the map is heard on, and how the map lies round whoever listens there. The app's choice, never a
//! scene's; what is heard and how loud (`atrium-earshot`, `plan.rs`, `voices.rs`) knows nothing of it.
//!
//! On headphones the engine's listener walks through the map and turns with the walker. On speakers it sits
//! on the one seat of the room and never moves, and the map goes by it: what the walker faces is at the front.

use atrium_session::{
    setup_for_headphones, setup_for_speakers, ListeningSetup, OutputMode, Position, LIVING_ROOM,
};

/// What the sound plays on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Output {
    #[default]
    Headphones,
    /// Five speakers and a subwoofer round one seat, at the bearings of ITU-R BS.775.
    Surround51,
}

const NAMED: [(&str, Output); 2] = [
    ("headphones", Output::Headphones),
    ("5.1", Output::Surround51),
];

impl Output {
    pub(crate) fn names() -> [&'static str; NAMED.len()] {
        NAMED.map(|(name, _)| name)
    }

    pub(crate) fn named(name: &str) -> Option<Output> {
        NAMED
            .into_iter()
            .find(|(own, _)| *own == name)
            .map(|(_, output)| output)
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Output::Headphones => "headphones",
            Output::Surround51 => "5.1",
        }
    }

    /// The other one: what a key goes to.
    pub(crate) fn next(self) -> Output {
        match self {
            Output::Headphones => Output::Surround51,
            Output::Surround51 => Output::Headphones,
        }
    }

    /// How many channels it plays; six are L, R, C, LFE, Ls, Rs.
    pub(crate) fn channels(self) -> usize {
        match self {
            Output::Headphones => 2,
            Output::Surround51 => 6,
        }
    }

    pub(super) fn setup(self) -> ListeningSetup {
        match self {
            Output::Headphones => setup_for_headphones("map".into()),
            Output::Surround51 => {
                setup_for_speakers("map".into(), OutputMode::Surround51, LIVING_ROOM)
            }
        }
    }

    /// The level where the listener is, of channels at `levels` dB: an ear hears its own channel, so two ears are
    /// the mean of their powers; every speaker is heard on the seat, so theirs add up.
    pub(crate) fn level_there(self, levels: impl Iterator<Item = f64>) -> Option<f64> {
        let power: f64 = levels.map(super::power).sum();
        let power = match self {
            Output::Headphones => power / self.channels() as f64,
            Output::Surround51 => power,
        };
        (power > 0.0).then(|| 10.0 * power.log10())
    }
}

/// Where a place of the map is in the engine's room, in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Frame {
    /// The place of the map that is at `seat`.
    walker: (f64, f64),
    seat: (f64, f64),
    /// The compass bearing of the map that lies where the engine has north.
    front_degrees: f64,
}

impl Frame {
    /// The map as it is, for a listener who walks in it.
    pub(super) const MAP: Frame = Frame {
        walker: (0.0, 0.0),
        seat: (0.0, 0.0),
        front_degrees: 0.0,
    };

    /// The map round a seat whose front wall is to the engine's north: `walker` is on it, and what they face is
    /// at the front.
    pub(super) fn round_a_seat(seat: (f64, f64), walker: (f64, f64), facing_degrees: f64) -> Frame {
        Frame {
            walker,
            seat,
            front_degrees: facing_degrees,
        }
    }

    /// A compass bearing of the map as the engine has it.
    pub(super) fn bearing(&self, degrees: f64) -> f64 {
        (degrees - self.front_degrees).rem_euclid(360.0)
    }

    /// The place `east`, `north` and `height` metres on the map, as the engine takes it.
    pub(super) fn place(&self, [east, north, height]: [f64; 3]) -> Position {
        let (east, north) = (east - self.walker.0, north - self.walker.1);
        let (sine, cosine) = self.front_degrees.to_radians().sin_cos();
        Position {
            x: (self.seat.0 + east * cosine - north * sine) as f32,
            y: (self.seat.1 + east * sine + north * cosine) as f32,
            z: height as f32,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_output_has_a_name_and_its_channels() {
        for name in Output::names() {
            let output = Output::named(name).unwrap();
            assert_eq!(output.name(), name);
            assert_eq!(output.next().next(), output);
            let layout = output.setup().output_mode.speaker_layout();
            assert_eq!(layout.map_or(2, |_| 6), output.channels());
        }
        assert_eq!(Output::named("stereo"), None);
    }

    /// Whatever the walker faces is ahead of the seat, what is on their right is on its right, and nothing comes
    /// nearer or goes further off as they turn.
    #[test]
    fn the_map_turns_round_the_seat_so_that_what_is_faced_is_in_front() {
        let (seat, walker) = ((30.0, 30.0), (700.0, -600.0));
        for facing in [0.0, 90.0, 217.0, 270.0] {
            let frame = Frame::round_a_seat(seat, walker, facing);
            for (off, right, ahead) in [(0.0, 0.0, 1.0), (90.0, 1.0, 0.0), (180.0, 0.0, -1.0)] {
                let (sine, cosine) = f64::to_radians(facing + off).sin_cos();
                let place = [walker.0 + 50.0 * sine, walker.1 + 50.0 * cosine, 4.0];
                let there = frame.place(place);
                assert!((f64::from(there.x) - seat.0 - 50.0 * right).abs() < 1e-3);
                assert!((f64::from(there.y) - seat.1 - 50.0 * ahead).abs() < 1e-3);
                assert_eq!(there.z, 4.0);
                let bearing = frame.bearing(facing + off);
                assert!((bearing - off).abs() < 1e-9, "{facing} {off}: {bearing}");
            }
        }
        let as_it_is = Frame::MAP.place([12.0, -7.0, 2.0]);
        assert_eq!((as_it_is.x, as_it_is.y, as_it_is.z), (12.0, -7.0, 2.0));
    }

    #[test]
    fn ears_are_a_mean_and_speakers_a_sum() {
        let both = [60.0, 60.0];
        let ears = Output::Headphones.level_there(both.into_iter());
        assert!((ears.unwrap() - 60.0).abs() < 1e-9);
        let speakers = Output::Surround51.level_there(both.into_iter());
        assert!((speakers.unwrap() - 63.01).abs() < 0.01);
    }
}
