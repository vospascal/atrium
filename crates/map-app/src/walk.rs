//! Walking with the keys: which arrows are held, and how far that goes in a moment. Pure, so the
//! pace is tested without a window; `Screen::walk_on` moves the camera by it every frame for as
//! long as a key is held.

/// How fast the person walks, in metres a second. Not a person's pace: that is 1.27 to 1.46 m/s
/// (Bohannon 1997), and across a map of 600 m it was far too slow (Pascal, 2026-12-13). About four
/// times it, by eye, as a game's walk is.
pub const WALKING_METRES_PER_SECOND: f64 = 6.0;

/// With Shift held the person runs: an easy jog. By eye: walking is slow across a map of 600 m.
const RUNNING_FACTOR: f64 = 3.0;

/// How fast the arrows turn the person, in degrees a second. By eye: a look round in six seconds.
const TURN_DEGREES_PER_SECOND: f64 = 60.0;

/// A frame longer than this moves the person as far as this would: a stall does not leap.
const LONGEST_STEP_SECONDS: f64 = 0.1;

/// An arrow key of the walk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arrow {
    Forward,
    Back,
    Left,
    Right,
}

/// The arrows held now.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Held {
    forward: bool,
    back: bool,
    left: bool,
    right: bool,
    running: bool,
}

/// What a moment of walking does: metres forward (back is negative) and degrees of turn
/// (to the right is positive).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stride {
    pub forward_metres: f64,
    pub turn_degrees: f64,
}

impl Held {
    /// An arrow went down (`down`) or up.
    pub fn set(&mut self, arrow: Arrow, down: bool) {
        match arrow {
            Arrow::Forward => self.forward = down,
            Arrow::Back => self.back = down,
            Arrow::Left => self.left = down,
            Arrow::Right => self.right = down,
        }
    }

    /// Whether Shift is held, which runs.
    pub fn set_running(&mut self, running: bool) {
        self.running = running;
    }

    /// Whether any arrow is held: the person moves, and frames follow one another.
    pub fn any(&self) -> bool {
        self.forward || self.back || self.left || self.right
    }

    /// How far the arrows held go in `seconds`. Two opposite arrows cancel.
    pub fn stride(&self, seconds: f64) -> Stride {
        let seconds = seconds.clamp(0.0, LONGEST_STEP_SECONDS);
        let way = |plus: bool, minus: bool| f64::from(i8::from(plus) - i8::from(minus));
        let pace = if self.running {
            WALKING_METRES_PER_SECOND * RUNNING_FACTOR
        } else {
            WALKING_METRES_PER_SECOND
        };
        Stride {
            forward_metres: way(self.forward, self.back) * pace * seconds,
            turn_degrees: way(self.right, self.left) * TURN_DEGREES_PER_SECOND * seconds,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_of_the_up_arrow_is_a_walkers_second_and_shift_runs() {
        let mut held = Held::default();
        assert!(!held.any());
        held.set(Arrow::Forward, true);
        assert!(held.any());
        // ten frames of a tenth of a second
        let walked: f64 = (0..10).map(|_| held.stride(0.1).forward_metres).sum();
        assert!((walked - WALKING_METRES_PER_SECOND).abs() < 1e-9);
        held.set_running(true);
        assert!((held.stride(0.1).forward_metres - WALKING_METRES_PER_SECOND * 0.3).abs() < 1e-9);
    }

    #[test]
    fn opposite_arrows_cancel_turning_is_to_the_right_and_a_stall_does_not_leap() {
        let mut held = Held::default();
        held.set(Arrow::Forward, true);
        held.set(Arrow::Back, true);
        held.set(Arrow::Right, true);
        let stride = held.stride(0.05);
        assert_eq!(stride.forward_metres, 0.0);
        assert!((stride.turn_degrees - 3.0).abs() < 1e-9);
        held.set(Arrow::Back, false);
        assert_eq!(held.stride(5.0), held.stride(LONGEST_STEP_SECONDS));
        held.set(Arrow::Forward, false);
        held.set(Arrow::Right, false);
        assert!(!held.any());
    }
}
