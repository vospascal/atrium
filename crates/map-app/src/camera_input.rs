//! The camera's share of a window's input, one implementation for the map's window (`app.rs`)
//! and the bench's (`bench/window.rs`). They were two and drifted apart: on a trackpad the
//! bench zoomed where the map moved along the ground, and it could not move along the ground at
//! all (Pascal, 2026-12-13).
//!
//! Pascal's controls (2026-12-10): the left button turns and tilts, the middle and right
//! buttons move along the ground, the wheel zooms; on a trackpad two fingers move along the
//! ground, with Option they turn and tilt, a pinch zooms and turning the fingers turns; `T` is
//! between looking straight down and the tilted view. Which press is which is `gesture.rs`.
//!
//! The walk is in both windows too (Pascal, 2026-12-25: "can you make it so the bench also has the pov
//! tools"): `E` stands a person on the ground under the pointer or goes back to the map (`walk_keyed`),
//! and the arrows walk and turn (`walk_arrow`, held by `Screen::walk_arrow` and moved by `Screen::walk_on`).

use winit::dpi::PhysicalPosition;
use winit::event::{MouseScrollDelta, TouchPhase};
use winit::keyboard::{Key, NamedKey};

use crate::gesture;
use crate::screen::Screen;
use crate::walk::Arrow;

/// A scroll: a mouse wheel's lines zoom; a trackpad's pixels move along the ground, or turn
/// and tilt with Option (`alt`) held.
pub fn scrolled(screen: &mut Screen, delta: MouseScrollDelta, alt: bool) {
    match delta {
        MouseScrollDelta::LineDelta(_, lines) => screen.wheeled(f64::from(lines)),
        MouseScrollDelta::PixelDelta(PhysicalPosition { x, y }) => {
            if alt {
                screen.orbited_by_pixels(x, y);
            } else {
                screen.panned_by_pixels(x, y);
            }
        }
    }
}

/// A pinch on the trackpad by `delta` (0.02 is two percent wider): zooms. Whether it did.
pub fn pinched(screen: &mut Screen, delta: f64, phase: TouchPhase) -> bool {
    let going = phase != TouchPhase::Cancelled;
    if going {
        screen.pinched(delta);
    }
    going
}

/// The fingers turned on the trackpad by `degrees`: the view turns. Whether it did.
pub fn rotated(screen: &mut Screen, degrees: f32, phase: TouchPhase) -> bool {
    let going = phase != TouchPhase::Cancelled;
    if going {
        screen.rotated(f64::from(degrees));
    }
    going
}

/// A key typed as `character` with no Command held: `T` toggles the tilt. Whether it was the
/// camera's.
pub fn keyed(screen: &mut Screen, character: &str) -> bool {
    let tilt = character.eq_ignore_ascii_case("t");
    if tilt {
        screen.tilt_toggled();
    }
    tilt
}

/// A key typed as `character` with no Command held, with the pointer at `pointer`: `E` stands a person on
/// the ground under the pointer, or walking is the map again round where they stand. Whether they walk now,
/// if it was the walk's key.
pub fn walk_keyed(screen: &mut Screen, character: &str, pointer: (f64, f64)) -> Option<bool> {
    character.eq_ignore_ascii_case("e").then(|| {
        screen.walk_toggled(Some(pointer));
        screen.walking()
    })
}

/// What to say when the walk begins or ends (`walk_keyed`).
pub fn walk_said(walking: bool) -> &'static str {
    if walking {
        "walking: the arrows walk and turn, Shift runs, a drag looks round"
    } else {
        "the map"
    }
}

/// The arrow a key is for walking, if it is one.
pub fn walk_arrow(key: &Key) -> Option<Arrow> {
    match key {
        Key::Named(NamedKey::ArrowUp) => Some(Arrow::Forward),
        Key::Named(NamedKey::ArrowDown) => Some(Arrow::Back),
        Key::Named(NamedKey::ArrowLeft) => Some(Arrow::Left),
        Key::Named(NamedKey::ArrowRight) => Some(Arrow::Right),
        _ => None,
    }
}

/// A button went down at `at` on the map with `keys` held: the press it is, with the ground
/// under the pointer held if it is a grab. `left_draws` is whether a path tool is chosen, whose
/// left drag draws and does not turn (the bench has none).
pub fn pressed(
    screen: &mut Screen,
    button: gesture::Button,
    keys: gesture::Keys,
    at: (f64, f64),
    left_draws: bool,
) -> gesture::Gesture {
    let press = gesture::Gesture::pressed(button, keys, at, left_draws);
    if press.kind() == gesture::Kind::Grab {
        screen.grab_started(at.0, at.1);
    }
    press
}

/// The button of `press` came up: a grab lets the ground go. What else the release does (a
/// click, the end of a stroke) is the window's.
pub fn released(screen: &mut Screen, press: gesture::Gesture) -> gesture::Release {
    let release = press.released();
    if release == gesture::Release::EndGrab {
        screen.grab_ended();
    }
    release
}

/// The pointer went from `previous` to `position` during a press of `kind`: a turn turns and
/// tilts the view, a grab moves the ground held under the pointer. Whether the camera moved.
pub fn followed(
    screen: &mut Screen,
    kind: gesture::Kind,
    previous: (f64, f64),
    position: (f64, f64),
) -> bool {
    let (delta_x, delta_y) = (position.0 - previous.0, position.1 - previous.1);
    match kind {
        gesture::Kind::Turn => screen.orbited_by_pixels(delta_x, delta_y),
        gesture::Kind::Grab => screen.grab_moved(position.0, position.1, delta_x, delta_y),
        gesture::Kind::ClickOrTurn
        | gesture::Kind::ClickOrDraw
        | gesture::Kind::Draw
        | gesture::Kind::Pick
        | gesture::Kind::Stroke => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::CameraView;
    use crate::screen::tests::{arrive, screen};

    fn shown() -> Screen {
        let mut screen = screen();
        arrive(&mut screen, 0);
        screen
    }

    fn view(screen: &Screen) -> CameraView {
        screen.camera_view().expect("a page has arrived")
    }

    #[test]
    fn a_wheel_zooms_two_fingers_move_along_the_ground_and_with_option_turn() {
        let mut screen = shown();
        let start = view(&screen);
        scrolled(&mut screen, MouseScrollDelta::LineDelta(0.0, 2.0), false);
        let zoomed = view(&screen);
        assert!(zoomed.metres_across < start.metres_across);
        assert_eq!((zoomed.east, zoomed.north), (start.east, start.north));
        let fingers = |x, y| MouseScrollDelta::PixelDelta(PhysicalPosition::new(x, y));
        scrolled(&mut screen, fingers(30.0, 80.0), false);
        let moved = view(&screen);
        assert!((moved.east, moved.north) != (zoomed.east, zoomed.north));
        assert_eq!(moved.metres_across, zoomed.metres_across);
        assert_eq!(moved.turn_degrees, zoomed.turn_degrees);
        scrolled(&mut screen, fingers(80.0, 0.0), true);
        let turned = view(&screen);
        assert_ne!(turned.turn_degrees, moved.turn_degrees);
        assert_eq!((turned.east, turned.north), (moved.east, moved.north));
    }

    #[test]
    fn a_pinch_zooms_a_turn_of_the_fingers_turns_and_a_cancelled_one_does_nothing() {
        let mut screen = shown();
        let start = view(&screen);
        assert!(pinched(&mut screen, 0.1, TouchPhase::Moved));
        assert!(view(&screen).metres_across < start.metres_across);
        let pinched_view = view(&screen);
        assert!(!pinched(&mut screen, 0.1, TouchPhase::Cancelled));
        assert!(!rotated(&mut screen, 10.0, TouchPhase::Cancelled));
        assert_eq!(view(&screen), pinched_view);
        assert!(rotated(&mut screen, 10.0, TouchPhase::Moved));
        assert_ne!(view(&screen).turn_degrees, pinched_view.turn_degrees);
    }

    #[test]
    fn e_stands_a_person_and_is_the_map_again_and_the_arrows_are_the_walks_only_while_walking() {
        let mut screen = shown();
        let start = view(&screen);
        assert_eq!(walk_keyed(&mut screen, "x", (640.0, 400.0)), None);
        assert_eq!(view(&screen), start);
        // looking at the map an arrow going down is not the walk's: the bench gives it to its clock
        let forward = walk_arrow(&Key::Named(NamedKey::ArrowUp)).expect("an arrow");
        assert!(!screen.walk_arrow(forward, true, false));
        assert_eq!(walk_keyed(&mut screen, "E", (640.0, 400.0)), Some(true));
        assert!(view(&screen).walking);
        assert!(screen.walk_arrow(forward, true, false));
        screen.walk_on(std::time::Duration::ZERO);
        let stood = view(&screen);
        // a frame of a twentieth of a second, at the walk's 6 m/s
        assert!(screen.walk_on(std::time::Duration::from_millis(50)));
        let walked = view(&screen);
        let gone = (walked.east - stood.east).hypot(walked.north - stood.north);
        assert!((gone - 0.3).abs() < 0.001, "{gone} m in a frame");
        assert_eq!(walk_keyed(&mut screen, "e", (640.0, 400.0)), Some(false));
        assert!(!view(&screen).walking);
        // back at the map the arrow that was held walks no more
        assert!(!screen.walk_on(std::time::Duration::from_millis(100)));
        assert_eq!(walk_arrow(&Key::Named(NamedKey::Space)), None);
    }

    #[test]
    fn t_toggles_the_tilt_and_no_other_key_is_the_cameras() {
        let mut screen = shown();
        let start = view(&screen);
        assert!(!keyed(&mut screen, "x"));
        assert_eq!(view(&screen), start);
        assert!(keyed(&mut screen, "T"));
        assert_ne!(view(&screen).tilt_degrees, start.tilt_degrees);
    }

    #[test]
    fn a_left_drag_with_a_path_tool_does_not_move_the_camera() {
        let mut screen = shown();
        let slop = screen.click_slop();
        let start = view(&screen);
        let mut press = pressed(
            &mut screen,
            gesture::Button::Left,
            gesture::Keys::default(),
            (700.0, 450.0),
            true,
        );
        let kind = press.moved((780.0, 500.0), slop);
        assert_eq!(kind, gesture::Kind::Draw);
        assert!(!followed(&mut screen, kind, (700.0, 450.0), (780.0, 500.0)));
        assert_eq!(view(&screen), start);
        assert_eq!(released(&mut screen, press), gesture::Release::EndDraw);
    }

    #[test]
    fn a_left_drag_turns_and_a_right_drag_moves_along_the_ground_and_lets_it_go() {
        let mut screen = shown();
        let slop = screen.click_slop();
        let keys = gesture::Keys::default();
        let start = view(&screen);
        let mut press = pressed(
            &mut screen,
            gesture::Button::Left,
            keys,
            (700.0, 450.0),
            false,
        );
        // within the slop it may still be a click, and the camera stays
        let kind = press.moved((701.0, 450.0), slop);
        assert!(!followed(&mut screen, kind, (700.0, 450.0), (701.0, 450.0)));
        let kind = press.moved((760.0, 450.0), slop);
        assert!(followed(&mut screen, kind, (701.0, 450.0), (760.0, 450.0)));
        let turned = view(&screen);
        assert_ne!(turned.turn_degrees, start.turn_degrees);
        assert_eq!(released(&mut screen, press), gesture::Release::Nothing);

        let mut press = pressed(
            &mut screen,
            gesture::Button::Right,
            keys,
            (700.0, 450.0),
            false,
        );
        let kind = press.moved((700.0, 520.0), slop);
        assert!(followed(&mut screen, kind, (700.0, 450.0), (700.0, 520.0)));
        let moved = view(&screen);
        assert!((moved.east, moved.north) != (turned.east, turned.north));
        assert_eq!(moved.turn_degrees, turned.turn_degrees);
        assert_eq!(released(&mut screen, press), gesture::Release::EndGrab);
    }
}
