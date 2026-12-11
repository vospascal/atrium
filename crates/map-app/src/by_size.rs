//! What is drawn of a thing, by how large it is on the screen. Pure: the rule every kind of thing
//! that stands on the map is drawn by (the trees are the first), tested without a GPU.
//!
//! A thing has a real size in metres, and where it stands the screen has so many pixels to the
//! metre (the scale in the corner says how many at the point looked at, `scale_bar.rs`). Their
//! product is its size on the screen, and that decides three things, with one set of numbers
//! (`Steps`) for every kind:
//!
//! - **whether a thing is drawn at all**: from `thing` pixels across. A lighthouse is seen from
//!   far, a fox only from near; neither needs a rule of its own, only its size;
//! - **whether a thin part of it is drawn** (a trunk, a mast, a leg): from `line` pixels wide.
//!   A line is seen well under a pixel, as a darker edge, so its number is smaller. This is for
//!   a part that stands apart; a line that is a share of the thing's own outline goes with the
//!   thing (the line round a crown, `tree_forms::Drawn`);
//! - **which form of it is drawn**: a round thing drawn with fewer sides is that many pixels off
//!   its true outline, and the simplest form that stays within `curve` pixels is the one drawn.
//!
//! What makes this cost nothing to decide is the order: the things of a kind on a chunk are kept
//! **largest first**, in the buffer they are drawn from, so "every thing at least this large" is
//! the first so many (`Sizes::at_least`), found by halving, and a form's things are a run of them.
//! Nothing is drawn twice or copied for a form; a form is a shared shape and a range.

use serde::Serialize;

/// The numbers of the rule, in pixels of the screen.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Steps {
    /// A thing is drawn from this many pixels across.
    pub thing: f64,
    /// A thin part of a thing is drawn from this many pixels wide.
    pub line: f64,
    /// A simpler form is drawn while its outline is no further than this from the full form's.
    pub curve: f64,
}

impl Steps {
    /// As the app starts.
    pub const USUAL: Steps = Steps {
        thing: 1.0,
        line: 0.25,
        curve: 0.25,
    };

    /// Everything is drawn, in its full form, whatever its size: what the app did before, kept
    /// to compare with.
    pub const ALL_IN_FULL: Steps = Steps {
        thing: 0.0,
        line: 0.0,
        curve: 0.0,
    };

    /// Why these numbers cannot be steps, if they cannot.
    pub fn refusal(&self) -> Option<String> {
        [
            ("thing", self.thing),
            ("line", self.line),
            ("curve", self.curve),
        ]
        .into_iter()
        .find(|(_, pixels)| !(0.0..=MOST_PIXELS).contains(pixels))
        .map(|(name, pixels)| format!("{name} is 0 to {MOST_PIXELS} pixels, not {pixels}"))
    }
}

impl Default for Steps {
    fn default() -> Steps {
        Steps::USUAL
    }
}

/// The most a step may be set to: more hides things a person plainly sees.
const MOST_PIXELS: f64 = 64.0;

/// The sizes of the things of one kind on a chunk, in metres, in the order they are drawn from:
/// largest first.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sizes(Vec<f64>);

impl Sizes {
    /// The sizes of things that are in the order `largest_first` gave. A size that is larger than
    /// one before it (a part that does not grow with its thing) counts as the smallest before it,
    /// so that the first so many always hold every thing that is large enough, and now and then
    /// one that is not.
    pub fn of(sizes: impl IntoIterator<Item = f64>) -> Sizes {
        let mut sizes: Vec<f64> = sizes.into_iter().collect();
        let mut largest_after = 0.0_f64;
        for size in sizes.iter_mut().rev() {
            largest_after = largest_after.max(*size);
            *size = largest_after;
        }
        Sizes(sizes)
    }

    pub fn len(&self) -> u32 {
        self.0.len() as u32
    }

    /// How many are at least `pixels` across on a screen with `pixels_per_metre` where they
    /// stand: the first so many.
    pub fn at_least(&self, pixels: f64, pixels_per_metre: f64) -> u32 {
        if pixels <= 0.0 {
            return self.len();
        }
        self.0
            .partition_point(|metres| metres * pixels_per_metre >= pixels) as u32
    }
}

/// The places of `things` in the order they are drawn from: the largest first, and those of one
/// size in the order they were in.
pub fn largest_first<T>(things: &[T], size: impl Fn(&T) -> f64) -> Vec<usize> {
    let mut order: Vec<usize> = (0..things.len()).collect();
    order.sort_by(|a, b| size(&things[*b]).total_cmp(&size(&things[*a])));
    order
}

/// How much larger than a circle's radius the corners of a polygon of `sides` are when it has the
/// circle's area: a round thing drawn with fewer sides keeps its size on the screen, and so a
/// wood of simple crowns covers the ground a wood of full ones does.
pub fn same_area_scale(sides: usize) -> f64 {
    let sides = sides as f64;
    (std::f64::consts::TAU / (sides * (std::f64::consts::TAU / sides).sin())).sqrt()
}

/// How far the outline of that polygon is from the circle at most, as a share of the radius: its
/// corners are outside it and the middles of its sides inside.
pub fn outline_error(sides: usize) -> f64 {
    let scale = same_area_scale(sides);
    let inside = 1.0 - scale * (std::f64::consts::PI / sides as f64).cos();
    (scale - 1.0).max(inside)
}

/// The most pixels across at which a round thing of `sides` is within `curve` pixels of a circle:
/// `None` when no size is (a `curve` of 0, which asks for the full form always).
pub fn good_up_to(sides: usize, curve: f64) -> Option<f64> {
    (curve > 0.0).then(|| 2.0 * curve / outline_error(sides))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_so_many_are_those_at_least_that_large_on_the_screen() {
        let sizes = Sizes::of([12.0, 8.0, 8.0, 3.0, 1.0]);
        // two pixels to the metre: 24, 16, 16, 6 and 2 pixels
        assert_eq!(sizes.at_least(30.0, 2.0), 0);
        assert_eq!(sizes.at_least(24.0, 2.0), 1);
        assert_eq!(sizes.at_least(16.0, 2.0), 3);
        assert_eq!(sizes.at_least(5.0, 2.0), 4);
        assert_eq!(sizes.at_least(1.0, 2.0), 5);
        // nearer, more of them are large enough; further, fewer
        assert_eq!(sizes.at_least(16.0, 8.0), 4);
        assert_eq!(sizes.at_least(16.0, 0.5), 0);
        // a step of nothing draws everything, at any scale
        assert_eq!(sizes.at_least(0.0, 0.0001), 5);
        assert_eq!(Sizes::default().at_least(1.0, 1.0), 0);
    }

    #[test]
    fn a_count_never_leaves_out_a_thing_that_is_large_enough() {
        // a part that does not grow with its thing: the third has the largest
        let parts = [0.4, 0.2, 0.9, 0.1];
        let sizes = Sizes::of(parts);
        for pixels in [0.05, 0.15, 0.3, 0.5, 1.0] {
            let drawn = sizes.at_least(pixels, 1.0) as usize;
            for (place, part) in parts.iter().enumerate() {
                assert!(*part < pixels || place < drawn, "{part} at {pixels}");
            }
        }
        // and what is in order is counted exactly
        assert_eq!(Sizes::of([0.9, 0.4, 0.2, 0.1]).at_least(0.3, 1.0), 2);
    }

    #[test]
    fn the_largest_come_first_and_equals_keep_their_order() {
        let things = [("a", 2.0), ("b", 5.0), ("c", 2.0), ("d", 9.0)];
        let order = largest_first(&things, |thing| thing.1);
        let names: Vec<&str> = order.iter().map(|place| things[*place].0).collect();
        assert_eq!(names, ["d", "b", "a", "c"]);
    }

    #[test]
    fn a_polygon_of_the_circles_area_is_nearer_the_circle_the_more_sides_it_has() {
        for sides in [6, 8, 12, 20, 48] {
            let scale = same_area_scale(sides);
            let area =
                sides as f64 / 2.0 * scale * scale * (std::f64::consts::TAU / sides as f64).sin();
            assert!((area - std::f64::consts::PI).abs() < 1e-12, "{sides}");
            assert!(scale > 1.0);
        }
        assert!((outline_error(8) - 0.0539).abs() < 1e-4);
        assert!((outline_error(12) - 0.0233).abs() < 1e-4);
        assert!(outline_error(20) < outline_error(12));
        // eight sides are within a quarter of a pixel up to nine pixels across, twelve up to 21
        assert!((good_up_to(8, 0.25).unwrap() - 9.28).abs() < 0.01);
        assert!((good_up_to(12, 0.25).unwrap() - 21.5).abs() < 0.1);
        assert_eq!(good_up_to(8, 0.0), None);
    }

    #[test]
    fn steps_are_from_nothing_to_64_pixels() {
        assert_eq!(Steps::USUAL.refusal(), None);
        assert_eq!(Steps::ALL_IN_FULL.refusal(), None);
        let refused = Steps {
            line: -1.0,
            ..Steps::USUAL
        }
        .refusal()
        .unwrap();
        assert!(refused.starts_with("line is 0 to 64 pixels"), "{refused}");
        assert!(Steps {
            curve: f64::NAN,
            ..Steps::USUAL
        }
        .refusal()
        .is_some());
    }
}
