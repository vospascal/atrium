//! When to draw the visible part of the page again at the screen's resolution.
//! The whole-page picture has a fixed number of pixels to the metre; close up
//! it is soft. Drawing the visible part costs a fraction of a second, so it is
//! done once the view has been still for a moment, not while it moves.

use std::time::Duration;

use crate::view::View;

/// How long the view stays as it is before the close picture is asked for.
pub const REST: Duration = Duration::from_millis(250);

/// The screen must show this much more than the whole-page picture has before
/// it is worth drawing again: a hair above 1 is the same picture.
const WORTH_IT: f64 = 1.05;

#[derive(Debug, PartialEq)]
pub enum Next {
    Nothing,
    /// Look again at this time (since the app started).
    WakeAt(Duration),
    Ask(View),
}

#[derive(Debug, Default)]
pub struct Sharpening {
    watched: Option<View>,
    changed_at: Duration,
    asked_for: Option<View>,
    ready: Option<View>,
}

impl Sharpening {
    /// What to do now that the view is `view` and it is `now`. The page's chunks
    /// have `page_pixels_per_metre`.
    pub fn poll(&mut self, view: &View, page_pixels_per_metre: f64, now: Duration) -> Next {
        if self.watched != Some(*view) {
            self.watched = Some(*view);
            self.changed_at = now;
        }
        if view.pixels_per_metre() <= page_pixels_per_metre * WORTH_IT
            || self.asked_for == Some(*view)
        {
            return Next::Nothing;
        }
        let ready_at = self.changed_at + REST;
        if now < ready_at {
            return Next::WakeAt(ready_at);
        }
        self.asked_for = Some(*view);
        Next::Ask(*view)
    }

    /// A close picture of `view` has been drawn. It is shown while the view is
    /// still that one.
    pub fn arrived(&mut self, view: &View) {
        if self.asked_for == Some(*view) {
            self.ready = Some(*view);
        }
    }

    pub fn is_shown_for(&self, view: &View) -> bool {
        self.ready == Some(*view)
    }

    /// The ground the close picture shows is being drawn again, so the picture
    /// is wrong and is not shown. It is not asked for again: the thread that
    /// draws it was asked for this view and draws it again when the pieces are.
    pub fn picture_stale(&mut self) {
        self.ready = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{MetreRect, PixelRect};

    fn page() -> MetreRect {
        MetreRect {
            west: 0.0,
            south: 0.0,
            east: 600.0,
            north: 400.0,
        }
    }

    fn area() -> PixelRect {
        PixelRect {
            left: 0.0,
            top: 0.0,
            width: 1200.0,
            height: 800.0,
        }
    }

    fn close_view() -> View {
        View::centred(page(), area(), 300.0, 200.0, 100.0)
    }

    fn at(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    #[test]
    fn a_view_that_shows_no_more_than_the_picture_has_needs_nothing() {
        let mut sharpening = Sharpening::default();
        let fitted = View::fitted(page(), area());
        // 6 pixels to the metre is far more than a fitted view of a 1200 pixel window
        assert_eq!(sharpening.poll(&fitted, 6.0, at(0)), Next::Nothing);
        assert_eq!(sharpening.poll(&fitted, 6.0, at(5000)), Next::Nothing);
    }

    #[test]
    fn a_close_view_is_asked_for_only_after_it_has_rested() {
        let mut sharpening = Sharpening::default();
        let view = close_view();
        assert_eq!(
            sharpening.poll(&view, 6.0, at(1000)),
            Next::WakeAt(at(1250))
        );
        assert_eq!(
            sharpening.poll(&view, 6.0, at(1200)),
            Next::WakeAt(at(1250))
        );
        assert_eq!(sharpening.poll(&view, 6.0, at(1250)), Next::Ask(view));
    }

    #[test]
    fn a_view_that_moves_starts_the_wait_again() {
        let mut sharpening = Sharpening::default();
        let view = close_view();
        let mut moved = view;
        sharpening.poll(&view, 6.0, at(0));
        moved.pan_by_pixels(10.0, 0.0);
        assert_eq!(sharpening.poll(&moved, 6.0, at(200)), Next::WakeAt(at(450)));
    }

    #[test]
    fn a_view_is_asked_for_once_and_shown_until_it_moves() {
        let mut sharpening = Sharpening::default();
        let view = close_view();
        sharpening.poll(&view, 6.0, at(0));
        assert_eq!(sharpening.poll(&view, 6.0, at(300)), Next::Ask(view));
        assert_eq!(sharpening.poll(&view, 6.0, at(400)), Next::Nothing);
        assert!(!sharpening.is_shown_for(&view));
        sharpening.arrived(&view);
        assert!(sharpening.is_shown_for(&view));
        let mut moved = view;
        moved.zoom_about(600.0, 400.0, 1.2);
        assert!(!sharpening.is_shown_for(&moved));
    }

    #[test]
    fn a_picture_of_a_view_that_was_not_asked_for_last_is_not_shown() {
        let mut sharpening = Sharpening::default();
        let first = close_view();
        let mut second = first;
        second.pan_by_pixels(50.0, 0.0);
        sharpening.poll(&first, 6.0, at(0));
        assert_eq!(sharpening.poll(&first, 6.0, at(300)), Next::Ask(first));
        sharpening.poll(&second, 6.0, at(310));
        assert_eq!(sharpening.poll(&second, 6.0, at(600)), Next::Ask(second));
        sharpening.arrived(&first);
        assert!(!sharpening.is_shown_for(&first));
        sharpening.arrived(&second);
        assert!(sharpening.is_shown_for(&second));
    }

    #[test]
    fn a_stale_picture_is_dropped_and_is_not_asked_for_again() {
        let mut sharpening = Sharpening::default();
        let view = close_view();
        sharpening.poll(&view, 6.0, at(0));
        sharpening.poll(&view, 6.0, at(300));
        sharpening.arrived(&view);
        sharpening.picture_stale();
        assert!(!sharpening.is_shown_for(&view));
        assert_eq!(sharpening.poll(&view, 6.0, at(500)), Next::Nothing);
        // the picture that comes back for the view it was asked for is shown
        sharpening.arrived(&view);
        assert!(sharpening.is_shown_for(&view));
    }
}
