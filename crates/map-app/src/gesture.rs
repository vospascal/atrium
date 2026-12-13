//! What a press of a mouse button on the map is, from the button, the keys held
//! and how far the pointer goes before the button comes up. Pure, so that a
//! click, a turn, a stroke and a grab are told apart without a window.
//!
//! These are Pascal's controls (2026-12-10): the left button turns and tilts the
//! camera, the middle and right buttons move along the ground, the wheel zooms.
//! The left button is also the tool's, so a press that goes nowhere is a click
//! and applies the tool, and one that goes somewhere is a turn and applies
//! nothing. Which of the two it is cannot be known when the button goes down, so
//! the tool is applied when it comes up. Shift makes the press a stroke at once
//! and Alt picks the kind under the pointer at once: both are decided by the
//! keys at the press, and a stroke is a drag that paints.
//!
//! With a path tool chosen (`Choice::draws_paths`) the left drag is the tool's too, as a city
//! builder's road tool is: a drag draws (or erases) and does not turn the camera, and a press
//! that goes nowhere is a click, which the tool uses as well (the start or the end of a straight
//! way). The camera is still moved by the middle and right buttons and the wheel.

/// How far, in logical pixels, the pointer may move with the left button down
/// and the press still be a click. A hand on a mouse or a trackpad moves a pixel
/// or two while it presses; four is more than that and less than a deliberate drag.
pub const CLICK_SLOP_LOGICAL_PIXELS: f64 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Left,
    Middle,
    Right,
}

/// The keys that change what the left button does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Keys {
    pub shift: bool,
    pub alt: bool,
}

/// What a press is, so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Alt and the left button: takes the kind under the pointer as the choice, once.
    Pick,
    /// Shift and the left button: paints every tile the pointer passes.
    Stroke,
    /// The left button, not yet known to be either: a click if it comes up where it went down.
    ClickOrTurn,
    /// The left button with a path tool chosen, not yet known to be either: a click if it comes
    /// up where it went down.
    ClickOrDraw,
    /// The left button with a path tool, after the pointer has gone past the slop: draws or
    /// erases along the pointer's way and does not move the camera.
    Draw,
    /// The left button after the pointer has gone past the slop: turns and tilts the camera.
    Turn,
    /// The middle or right button: moves along the ground.
    Grab,
}

/// What the button coming up does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Release {
    /// Apply the tool once at the place under the pointer.
    Click,
    /// The stroke is over.
    EndStroke,
    /// The drag of a path tool is over.
    EndDraw,
    /// The ground is let go.
    EndGrab,
    Nothing,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gesture {
    button: Button,
    kind: Kind,
    start: (f64, f64),
}

impl Gesture {
    /// A button went down at `at` (physical pixels). `left_draws` is whether the tool chosen is
    /// a path tool, whose left drag draws.
    pub fn pressed(button: Button, keys: Keys, at: (f64, f64), left_draws: bool) -> Gesture {
        let kind = match button {
            Button::Middle | Button::Right => Kind::Grab,
            Button::Left if keys.alt => Kind::Pick,
            Button::Left if left_draws => Kind::ClickOrDraw,
            Button::Left if keys.shift => Kind::Stroke,
            Button::Left => Kind::ClickOrTurn,
        };
        Gesture {
            button,
            kind,
            start: at,
        }
    }

    pub fn button(&self) -> Button {
        self.button
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// The pointer moved to `to`. A press that was a click so far is a turn once the
    /// pointer is more than `slop` pixels from where it went down, and stays one
    /// if the pointer comes back. Says what the press is now.
    pub fn moved(&mut self, to: (f64, f64), slop: f64) -> Kind {
        if (to.0 - self.start.0).hypot(to.1 - self.start.1) > slop {
            match self.kind {
                Kind::ClickOrTurn => self.kind = Kind::Turn,
                Kind::ClickOrDraw => self.kind = Kind::Draw,
                _ => {}
            }
        }
        self.kind
    }

    /// The button came up.
    pub fn released(self) -> Release {
        match self.kind {
            Kind::ClickOrTurn | Kind::ClickOrDraw => Release::Click,
            Kind::Stroke => Release::EndStroke,
            Kind::Draw => Release::EndDraw,
            Kind::Grab => Release::EndGrab,
            Kind::Pick | Kind::Turn => Release::Nothing,
        }
    }

    /// Whether the spot under the pointer is shown: not while the camera is
    /// being turned or the ground moved, when the pointer is not choosing a place.
    pub fn shows_hover(gesture: Option<&Gesture>) -> bool {
        !gesture.is_some_and(|gesture| matches!(gesture.kind, Kind::Turn | Kind::Grab))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SLOP: f64 = 8.0;

    fn left(keys: Keys) -> Gesture {
        Gesture::pressed(Button::Left, keys, (100.0, 100.0), false)
    }

    /// The left button with a path tool chosen.
    fn left_with_a_path_tool() -> Gesture {
        Gesture::pressed(Button::Left, Keys::default(), (100.0, 100.0), true)
    }

    #[test]
    fn the_left_button_alone_is_a_click_or_a_turn_and_its_keys_decide_at_once() {
        assert_eq!(left(Keys::default()).kind(), Kind::ClickOrTurn);
        assert_eq!(
            left(Keys {
                shift: true,
                alt: false
            })
            .kind(),
            Kind::Stroke
        );
        assert_eq!(
            left(Keys {
                shift: false,
                alt: true
            })
            .kind(),
            Kind::Pick
        );
        // alt picks even with shift held: the pick is one place, not a stroke
        assert_eq!(
            left(Keys {
                shift: true,
                alt: true
            })
            .kind(),
            Kind::Pick
        );
    }

    #[test]
    fn the_middle_and_right_buttons_grab_the_ground_with_any_keys() {
        for button in [Button::Middle, Button::Right] {
            for keys in [
                Keys::default(),
                Keys {
                    shift: true,
                    alt: true,
                },
            ] {
                assert_eq!(
                    Gesture::pressed(button, keys, (1.0, 2.0), true).kind(),
                    Kind::Grab
                );
            }
        }
    }

    #[test]
    fn a_press_that_comes_up_where_it_went_down_is_a_click() {
        let mut gesture = left(Keys::default());
        assert_eq!(gesture.moved((100.0, 100.0), SLOP), Kind::ClickOrTurn);
        assert_eq!(gesture.released(), Release::Click);
        // a hand's shake within the slop, in any direction, is still a click
        for to in [(105.0, 100.0), (100.0, 94.0), (105.5, 105.5), (96.0, 96.0)] {
            let mut gesture = left(Keys::default());
            assert_eq!(gesture.moved(to, SLOP), Kind::ClickOrTurn, "{to:?}");
            assert_eq!(gesture.released(), Release::Click);
        }
    }

    #[test]
    fn a_press_whose_pointer_goes_past_the_slop_is_a_turn_and_applies_nothing() {
        let mut gesture = left(Keys::default());
        assert_eq!(gesture.moved((100.0, 109.0), SLOP), Kind::Turn);
        assert_eq!(gesture.released(), Release::Nothing);
    }

    #[test]
    fn the_slop_is_measured_in_a_straight_line_and_from_where_the_press_began() {
        // 6 across and 6 down is 8.49 away: past 8
        let mut diagonal = left(Keys::default());
        assert_eq!(diagonal.moved((106.0, 106.0), SLOP), Kind::Turn);
        // small steps that add up are a turn too: it is the distance from the press
        let mut crawl = left(Keys::default());
        for step in 1..=10 {
            crawl.moved((100.0 + f64::from(step), 100.0), SLOP);
        }
        assert_eq!(crawl.kind(), Kind::Turn);
    }

    #[test]
    fn once_a_turn_always_a_turn_even_if_the_pointer_comes_back() {
        let mut gesture = left(Keys::default());
        gesture.moved((150.0, 100.0), SLOP);
        assert_eq!(gesture.moved((100.0, 100.0), SLOP), Kind::Turn);
        assert_eq!(gesture.released(), Release::Nothing);
    }

    #[test]
    fn a_stroke_stays_a_stroke_and_a_pick_a_pick_however_far_the_pointer_goes() {
        let mut stroke = left(Keys {
            shift: true,
            alt: false,
        });
        assert_eq!(stroke.moved((900.0, 900.0), SLOP), Kind::Stroke);
        assert_eq!(stroke.released(), Release::EndStroke);
        let mut pick = left(Keys {
            shift: false,
            alt: true,
        });
        assert_eq!(pick.moved((900.0, 900.0), SLOP), Kind::Pick);
        assert_eq!(pick.released(), Release::Nothing);
    }

    #[test]
    fn a_grab_moves_and_applies_nothing() {
        let mut grab = Gesture::pressed(Button::Middle, Keys::default(), (5.0, 5.0), false);
        assert_eq!(grab.moved((500.0, 500.0), SLOP), Kind::Grab);
        assert_eq!(grab.released(), Release::EndGrab);
    }

    #[test]
    fn the_hover_is_hidden_only_while_turning_or_grabbing() {
        assert!(Gesture::shows_hover(None));
        assert!(Gesture::shows_hover(Some(&left(Keys::default()))));
        assert!(Gesture::shows_hover(Some(&left(Keys {
            shift: true,
            alt: false
        }))));
        let mut turn = left(Keys::default());
        turn.moved((300.0, 300.0), SLOP);
        assert!(!Gesture::shows_hover(Some(&turn)));
        let grab = Gesture::pressed(Button::Right, Keys::default(), (0.0, 0.0), false);
        assert!(!Gesture::shows_hover(Some(&grab)));
    }

    #[test]
    fn a_left_drag_with_a_path_tool_draws_and_with_any_other_tool_turns() {
        for (left_draws, expected) in [(true, Kind::Draw), (false, Kind::Turn)] {
            let mut gesture =
                Gesture::pressed(Button::Left, Keys::default(), (100.0, 100.0), left_draws);
            assert_eq!(gesture.moved((100.0, 100.0), SLOP), {
                if left_draws {
                    Kind::ClickOrDraw
                } else {
                    Kind::ClickOrTurn
                }
            });
            assert_eq!(gesture.moved((100.0, 120.0), SLOP), expected);
        }
        let mut drawing = left_with_a_path_tool();
        drawing.moved((100.0, 120.0), SLOP);
        assert_eq!(drawing.released(), Release::EndDraw);
        let mut turning = left(Keys::default());
        turning.moved((100.0, 120.0), SLOP);
        assert_eq!(turning.released(), Release::Nothing);
    }

    #[test]
    fn with_a_path_tool_a_press_that_goes_nowhere_is_a_click_and_a_drawing_stays_one() {
        let mut click = left_with_a_path_tool();
        assert_eq!(click.moved((103.0, 102.0), SLOP), Kind::ClickOrDraw);
        assert_eq!(click.released(), Release::Click);
        // once a drawing, always a drawing, even if the pointer comes back
        let mut drawing = left_with_a_path_tool();
        drawing.moved((200.0, 100.0), SLOP);
        assert_eq!(drawing.moved((100.0, 100.0), SLOP), Kind::Draw);
        assert_eq!(drawing.released(), Release::EndDraw);
    }

    #[test]
    fn a_path_tool_leaves_the_other_buttons_and_the_pick_as_they_were() {
        for button in [Button::Middle, Button::Right] {
            assert_eq!(
                Gesture::pressed(button, Keys::default(), (1.0, 1.0), true).kind(),
                Kind::Grab
            );
        }
        let alt = Keys {
            shift: false,
            alt: true,
        };
        assert_eq!(
            Gesture::pressed(Button::Left, alt, (1.0, 1.0), true).kind(),
            Kind::Pick
        );
        // shift does not make a stroke of a path tool's press: it draws
        let shift = Keys {
            shift: true,
            alt: false,
        };
        assert_eq!(
            Gesture::pressed(Button::Left, shift, (1.0, 1.0), true).kind(),
            Kind::ClickOrDraw
        );
    }
}
