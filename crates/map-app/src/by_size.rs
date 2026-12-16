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
//!   its true outline, and the simplest form that stays within `curve` pixels is the one drawn;
//! - **when a small plant is one triangle** (a tuft of grass, a reed): under `plant` pixels tall.
//!   This step is by eye, not `curve`'s: a tuft bends by a quarter of its lean off the straight,
//!   so by `curve` the triangle would be drawn only under a pixel or two, where it saves nothing;
//! - **when a tree seen near has fewer leaves**: under `leaves` pixels across its crown, each clump has
//!   fewer rosettes, each larger (`trees_shader::FEW_LEAVES_PER_CLUMP`). By eye too: by `curve` a tree is
//!   seen near from 15 pixels across, where a ball would differ in its outline, but the eye takes a ball
//!   for a different tree at any size, so the near form stays and only its leaves get fewer;
//! - **how much of a shader's detail is drawn** (a ripple, the lace of foam, a blade of grass):
//!   all of it from `detail_full` pixels across, none of it under `detail_from`, and between the
//!   two it goes over into its average, so that what is too small to see is the tone it has from
//!   afar and not a shimmer. A shader asks `detail_seen(metres, footprint)` (`shader.wgsl`) with
//!   the real size of the detail and the metres a pixel is across where it is drawn; that is one
//!   line over two numbers of the view's uniform, which `Steps::detail_words` makes and tests.
//!
//! `plant` and `leaves` are the two steps a person picks, by name (`Quality`: low, medium, high),
//! since their far forms cost less and look the same only at a size the eye can argue about. The
//! others are where a thing stops being seen at all, and stay as they are.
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
    /// A small plant is drawn as one triangle, not its full strip, while it is under this many
    /// pixels tall.
    pub plant: f64,
    /// A tree seen near has every leaf rosette from this many pixels across its crown, and fewer,
    /// larger ones under.
    pub leaves: f64,
    /// A shader's detail is not drawn under this many pixels across: its average is.
    pub detail_from: f64,
    /// A shader's detail is drawn in full from this many pixels across.
    pub detail_full: f64,
}

/// How much of what is seen near is drawn in full, as a person picks it: the steps of the two far
/// forms that look the same and cost less (the small plant as one triangle, the tree with fewer
/// leaves). Every other step is the same in all three: those are where a thing stops being seen,
/// not a choice of cost.
///
/// Decided by Pascal on 2026-12-13: a setting with names, low as the app starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    /// The far forms from furthest out: the most a frame saves with no difference the eye takes
    /// for a different plant or tree.
    Low,
    /// The far forms from half as far out.
    Medium,
    /// Every tuft its full strip and every tree every leaf, whatever its size.
    High,
}

impl Quality {
    pub const ALL: [Quality; 3] = [Quality::Low, Quality::Medium, Quality::High];

    /// The steps it draws by.
    pub const fn steps(self) -> Steps {
        let (plant, leaves) = match self {
            Quality::Low => (PLANT_PIXELS, LEAVES_PIXELS),
            Quality::Medium => (PLANT_PIXELS / 2.0, LEAVES_PIXELS / 2.0),
            Quality::High => (0.0, 0.0),
        };
        Steps {
            thing: 1.0,
            line: 0.25,
            curve: 0.25,
            plant,
            leaves,
            detail_from: 1.25,
            detail_full: 10.0 / 3.0,
        }
    }

    /// The quality `steps` are, if they are one of the three.
    pub fn of(steps: &Steps) -> Option<Quality> {
        Quality::ALL
            .into_iter()
            .find(|quality| quality.steps() == *steps)
    }

    /// The next one, high going round to low: what the key `Q` steps through.
    pub fn next(self) -> Quality {
        match self {
            Quality::Low => Quality::Medium,
            Quality::Medium => Quality::High,
            Quality::High => Quality::Low,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Quality::Low => "low",
            Quality::Medium => "medium",
            Quality::High => "high",
        }
    }

    pub fn from_name(name: &str) -> Option<Quality> {
        Quality::ALL
            .into_iter()
            .find(|quality| quality.name() == name)
    }

    /// The names, for a message that refuses another.
    pub fn names() -> String {
        Quality::ALL.map(Quality::name).join(", ")
    }
}

impl Steps {
    /// As the app starts: the default quality's.
    ///
    /// The two of the shaders' details are by eye, and older than this rule: they are where the
    /// water's marks went over into their average from the day they were drawn (a pixel of 0.3
    /// to 0.8 of a mark's cell, 2026-12-10), now said in pixels and for every detail.
    pub const USUAL: Steps = Quality::Low.steps();

    /// How wide a tuft of grass is at the least on the screen, in pixels: from further away fewer are drawn, each
    /// wider by as much, covering the same ground (`plants::kept`). A `thing` at high quality, and at low
    /// `TUFT_PIXELS` things, as far as the quality's far plants go (`plant`), medium between.
    ///
    /// Tufts a pixel wide made a far field millions of triangles of a pixel, each shaded as a block of four by the
    /// GPU: on the 70 by 70 map walking (2880x1800) the plants were 9.3 ms of a 19 ms frame, at 3 pixels 5.2 and
    /// looking the same (Pascal 2026-12-16: "tufts/grass all that should probably have a way lower version of
    /// it").
    pub fn tuft(&self) -> f64 {
        let far = (self.plant / PLANT_PIXELS).clamp(0.0, 1.0);
        self.thing * (1.0 + (TUFT_PIXELS - 1.0) * far)
    }

    /// Everything is drawn, in its full form, whatever its size: to compare with. A shader's
    /// detail smaller than a pixel is then drawn as it falls on the pixels, which shimmers.
    pub const ALL_IN_FULL: Steps = Steps {
        thing: 0.0,
        line: 0.0,
        curve: 0.0,
        plant: 0.0,
        leaves: 0.0,
        detail_from: 0.0,
        detail_full: 0.0,
    };

    /// Why these numbers cannot be steps, if they cannot.
    pub fn refusal(&self) -> Option<String> {
        [
            ("thing", self.thing),
            ("line", self.line),
            ("curve", self.curve),
            ("plant", self.plant),
            ("leaves", self.leaves),
            ("detail_from", self.detail_from),
            ("detail_full", self.detail_full),
        ]
        .into_iter()
        .find(|(_, pixels)| !(0.0..=MOST_PIXELS).contains(pixels))
        .map(|(name, pixels)| format!("{name} is 0 to {MOST_PIXELS} pixels, not {pixels}"))
        .or_else(|| {
            (self.detail_from > self.detail_full).then(|| {
                format!(
                    "detail_from ({}) is no more than detail_full ({})",
                    self.detail_from, self.detail_full
                )
            })
        })
    }

    /// The size in metres from which a shader's detail is drawn in full, and the size under which
    /// none of it is, where a pixel is `footprint` metres across: what `view` answers for the point
    /// looked at.
    pub fn detail_sizes(&self, footprint: f64) -> DetailSizes {
        DetailSizes {
            in_full_from: self.detail_full * footprint,
            none_under: self.detail_from * footprint,
        }
    }

    /// What a shader is given, as the view's uniform holds it: how many metres across a pixel is
    /// when a detail of one metre is still drawn in full, and when none of it is. A shader's whole
    /// rule is then one line (`detail_seen` in `shader.wgsl`):
    /// `1 - smoothstep(metres * words[0], metres * words[1], footprint)`.
    ///
    /// The cases that line cannot take are settled here, so that the second word is always more
    /// than the first: no step at all is a pixel that is never reached, and two equal steps are a
    /// ten-thousandth apart.
    pub fn detail_words(&self) -> [f32; 4] {
        let per_pixel = |pixels: f64| {
            if pixels > 0.0 {
                (1.0 / pixels).min(NEVER)
            } else {
                NEVER
            }
        };
        let full = per_pixel(self.detail_full);
        let gone = if self.detail_full > 0.0 {
            per_pixel(self.detail_from)
        } else {
            2.0 * NEVER
        };
        [full as f32, gone.max(full * 1.0001) as f32, 0.0, 0.0]
    }
}

impl Default for Steps {
    fn default() -> Steps {
        Steps::USUAL
    }
}

/// The sizes of shader detail at a place, in metres (`Steps::detail_sizes`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct DetailSizes {
    pub in_full_from: f64,
    pub none_under: f64,
}

/// The most a step may be set to: more hides things a person plainly sees.
const MOST_PIXELS: f64 = 256.0;

/// How tall a small plant is on the screen, in pixels, under which it is one triangle at low
/// quality: by eye, from pictures of the whole map beside the full strip's (2026-12-13).
const PLANT_PIXELS: f64 = 24.0;

/// How many things wide a tuft of grass is at the least at low quality (`Steps::tuft`): by eye, from a walk on the
/// 70 by 70 map at 1, 2, 3 and 4 (2026-12-16); at 4 the grass at 50 m got a coarser grain, at 3 it did not.
const TUFT_PIXELS: f64 = 3.0;

/// How wide a tree's crown is on the screen, in pixels, under which it has fewer leaves at low
/// quality: by eye, from pictures of a wood beside every leaf's (2026-12-13). At 256 a near tree's
/// leaves are plainly larger blobs; at 128 Pascal saw it "still mostly same".
const LEAVES_PIXELS: f64 = 128.0;

/// A pixel so many metres across that no view has it: what stands for "never" in the numbers a
/// shader is given, and small enough to be multiplied by a detail's metres in an `f32`.
const NEVER: f64 = 1e30;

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

    /// `detail_seen` of `shader.wgsl`, the one line a shader has, over the words it is given.
    fn seen(steps: &Steps, metres: f32, footprint: f32) -> f32 {
        let [full, gone, ..] = steps.detail_words();
        let along = ((footprint - metres * full) / (metres * gone - metres * full)).clamp(0.0, 1.0);
        1.0 - along * along * (3.0 - 2.0 * along)
    }

    #[test]
    fn a_shaders_detail_goes_from_all_to_its_average_as_it_gets_small_on_the_screen() {
        let steps = Steps::USUAL;
        // a detail of a metre: in full while a pixel is 0.3 m or less, gone from 0.8 m
        assert_eq!(seen(&steps, 1.0, 0.01), 1.0);
        assert!((seen(&steps, 1.0, 0.3) - 1.0).abs() < 1e-5);
        assert!((seen(&steps, 1.0, 0.55) - 0.5).abs() < 1e-5);
        assert!(seen(&steps, 1.0, 0.8).abs() < 1e-5);
        assert_eq!(seen(&steps, 1.0, 5.0), 0.0);
        // it is the size on the screen that counts: ten times the detail, ten times the pixel
        for footprint in [0.2, 0.4, 0.6, 0.9] {
            let small = seen(&steps, 1.0, footprint);
            let large = seen(&steps, 10.0, 10.0 * footprint);
            assert!((small - large).abs() < 1e-5, "{footprint}");
        }
        // and never more of it from further away
        let mut footprint = 0.01;
        let mut before = 1.0;
        while footprint < 3.0 {
            let now = seen(&steps, 1.0, footprint);
            assert!(now <= before && (0.0..=1.0).contains(&now));
            before = now;
            footprint *= 1.1;
        }
        // the sizes said for a place are where the line has all and none
        let sizes = steps.detail_sizes(0.5);
        assert!((sizes.in_full_from - 5.0 / 3.0).abs() < 1e-12 && sizes.none_under == 0.625);
        assert!((seen(&steps, sizes.in_full_from as f32, 0.5) - 1.0).abs() < 1e-5);
        assert!(seen(&steps, sizes.none_under as f32, 0.5).abs() < 1e-5);
    }

    #[test]
    fn the_words_a_shader_is_given_always_have_the_second_above_the_first() {
        // with no steps every detail is drawn, however large the pixel and the detail
        for footprint in [0.0, 0.001, 1.0, 100_000.0] {
            assert_eq!(seen(&Steps::ALL_IN_FULL, 0.5, footprint), 1.0);
            assert_eq!(seen(&Steps::ALL_IN_FULL, 1000.0, footprint), 1.0);
        }
        // two equal steps are a hard one
        let hard = Steps {
            detail_from: 2.0,
            detail_full: 2.0,
            ..Steps::USUAL
        };
        assert_eq!(seen(&hard, 1.0, 0.4), 1.0);
        assert_eq!(seen(&hard, 1.0, 0.6), 0.0);
        // from nothing: gone only when the pixel is without end
        let slow = Steps {
            detail_from: 0.0,
            ..Steps::USUAL
        };
        assert!(seen(&slow, 1.0, 100.0) > 0.99);
        let tiny = Steps {
            detail_from: 1e-300,
            detail_full: 1e-200,
            ..Steps::USUAL
        };
        for steps in [Steps::USUAL, Steps::ALL_IN_FULL, hard, slow, tiny] {
            let [full, gone, ..] = steps.detail_words();
            assert!(full > 0.0 && gone > full && gone.is_finite(), "{steps:?}");
            assert!((1000.0 * gone).is_finite(), "{steps:?}");
        }
        let [full, gone, ..] = Steps::USUAL.detail_words();
        assert!((full - 0.3).abs() < 1e-6 && (gone - 0.8).abs() < 1e-6);
    }

    #[test]
    fn a_quality_changes_only_the_far_forms_and_lower_starts_them_further_out() {
        let [low, medium, high] = Quality::ALL.map(Quality::steps);
        assert_eq!(Steps::USUAL, low, "the app starts at low");
        assert_eq!(
            (high.plant, high.leaves),
            (0.0, 0.0),
            "high draws all in full"
        );
        assert!(low.plant > medium.plant && low.leaves > medium.leaves);
        assert!(medium.plant > high.plant && medium.leaves > high.leaves);
        // the least tuft: a pixel at high, wider the lower
        assert_eq!(
            [low, medium, high].map(|steps| steps.tuft()),
            [3.0, 2.0, 1.0]
        );
        assert_eq!(Steps::ALL_IN_FULL.tuft(), 0.0);
        for steps in [medium, high] {
            let others = Steps {
                plant: low.plant,
                leaves: low.leaves,
                ..steps
            };
            assert_eq!(others, low, "every other step is the same");
        }
        for quality in Quality::ALL {
            assert_eq!(quality.steps().refusal(), None);
            assert_eq!(Quality::of(&quality.steps()), Some(quality));
            assert_eq!(Quality::from_name(quality.name()), Some(quality));
        }
        assert_eq!(
            Quality::of(&Steps::ALL_IN_FULL),
            None,
            "not one of the three"
        );
        assert_eq!(Quality::from_name("ultra"), None);
        assert_eq!(Quality::High.next(), Quality::Low);
    }

    #[test]
    fn steps_are_from_nothing_to_256_pixels() {
        assert_eq!(Steps::USUAL.refusal(), None);
        assert_eq!(Steps::ALL_IN_FULL.refusal(), None);
        let refused = Steps {
            line: -1.0,
            ..Steps::USUAL
        }
        .refusal()
        .unwrap();
        assert!(refused.starts_with("line is 0 to 256 pixels"), "{refused}");
        assert!(Steps {
            curve: f64::NAN,
            ..Steps::USUAL
        }
        .refusal()
        .is_some());
        let crossed = Steps {
            detail_from: 4.0,
            detail_full: 2.0,
            ..Steps::USUAL
        };
        assert!(crossed.refusal().unwrap().starts_with("detail_from (4)"));
    }
}
