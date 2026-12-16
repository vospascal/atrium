//! What a tree is made of, in parts and forms, and how much of a chunk's trees is drawn
//! by their size on the screen (`by_size.rs`). Pure, and it knows no ground: `trees.rs`
//! makes the instances, the shapes and the shadows these numbers count.
//!
//! A chunk's trees are kept with the widest crowns first, and `StandSizes::drawn` says
//! how many of them are drawn, how many with a trunk, and which form of the ball each
//! crown is (`Ball`). The look of a tree that is drawn in full is what it was.

use serde::Serialize;

use atrium_tiles::StandingTree;

use crate::by_size::{self, Sizes, Steps};

/// The forms of the ball a crown is made from, the full one first. A simpler one is
/// drawn for a crown that is small on the screen (`by_size::good_up_to`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ball {
    /// The tree as it is modelled.
    Full,
    Middle,
    Simple,
}

impl Ball {
    pub const ALL: [Ball; 3] = [Ball::Full, Ball::Middle, Ball::Simple];

    /// How many segments round and how many rings from the top to the bottom. The rings
    /// are even in number, so that one of them is the widest: seen from above a simpler
    /// ball is as wide as the full one.
    pub const fn parts(self) -> (usize, usize) {
        match self {
            Ball::Full => (20, 12),
            Ball::Middle => (12, 8),
            Ball::Simple => (8, 6),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Ball::Full => "full",
            Ball::Middle => "middle",
            Ball::Simple => "simple",
        }
    }

    /// The triangles of a crown of this form.
    pub fn triangles(self) -> usize {
        let (segments, rings) = self.parts();
        segments * (rings - 1) * 2
    }
}

/// The sides of a trunk.
pub const TRUNK_SIDES: usize = 6;
/// The shadow's parts: round, and rings out from its middle.
pub const SHADOW_SEGMENTS: usize = 16;
pub const SHADOW_RINGS: usize = 2;

/// The triangles of a tree's shadow.
pub const fn shadow_triangle_count() -> usize {
    SHADOW_SEGMENTS + (SHADOW_RINGS - 1) * SHADOW_SEGMENTS * 2
}

/// A chunk's trees in the order they are drawn from: the widest crowns first.
pub fn widest_first(trees: &[StandingTree]) -> impl Iterator<Item = &StandingTree> {
    by_size::largest_first(trees, StandingTree::radius)
        .into_iter()
        .map(|place| &trees[place])
}

/// How large the parts of a chunk's trees are, in the order `Stand::of` puts them in:
/// what `by_size` counts.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StandSizes {
    /// How wide each crown is.
    crowns: Sizes,
    /// How wide each trunk is.
    trunks: Sizes,
}

impl StandSizes {
    /// Trees with crowns and trunks this wide, in metres (or pixels), widest crowns first.
    fn of_widths(crowns: &[f64], trunks: &[f64]) -> StandSizes {
        StandSizes {
            crowns: Sizes::of(crowns.iter().copied()),
            trunks: Sizes::of(trunks.iter().copied()),
        }
    }

    /// How many trees there are.
    pub fn len(&self) -> u32 {
        self.crowns.len()
    }

    pub fn of(trees: &[StandingTree]) -> StandSizes {
        StandSizes {
            crowns: Sizes::of(widest_first(trees).map(|tree| 2.0 * tree.radius())),
            trunks: Sizes::of(widest_first(trees).map(|tree| 2.0 * tree.trunk_radius())),
        }
    }

    /// What is drawn of the trees on a screen that has `pixels_per_metre` where they
    /// stand, by `steps`.
    pub fn drawn(&self, pixels_per_metre: f64, steps: &Steps) -> Drawn {
        let crowns = self.crowns.at_least(steps.thing, pixels_per_metre);
        // a form is drawn for the crowns too large for the simpler one after it
        let too_large_for = |ball: Ball| match by_size::good_up_to(ball.parts().0, steps.curve) {
            Some(pixels) => self.crowns.at_least(pixels, pixels_per_metre).min(crowns),
            None => crowns,
        };
        let full = too_large_for(Ball::Middle);
        Drawn {
            leafy: self
                .crowns
                .at_least(steps.leaves, pixels_per_metre)
                .min(full),
            shadows: crowns,
            trunks: self
                .trunks
                .at_least(steps.line, pixels_per_metre)
                .min(crowns),
            full,
            middle: too_large_for(Ball::Simple).max(full),
            crowns,
        }
    }
}

/// A tree as a frame sees it: its place among its chunk's trees (`widest_first`), and how wide its
/// crown and its trunk are on the screen, in pixels, where it stands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OnScreen {
    pub tree: u32,
    pub crown: f64,
    pub trunk: f64,
}

/// What is drawn of trees each judged where it stands (`OnScreen`), by `steps`: the places of those
/// drawn, the largest on the screen first, and how many of them are drawn in each form, as
/// `StandSizes::drawn` says it of a chunk's trees all judged at its nearest point. A tree far off in a
/// chunk one stands in is then drawn as far as it is, not as the near ones.
pub fn by_screen(mut trees: Vec<OnScreen>, steps: &Steps) -> (Vec<u32>, Drawn) {
    trees.sort_by(|one, other| other.crown.total_cmp(&one.crown));
    let sizes = StandSizes::of_widths(
        &trees.iter().map(|tree| tree.crown).collect::<Vec<_>>(),
        &trees.iter().map(|tree| tree.trunk).collect::<Vec<_>>(),
    );
    // the widths are pixels already: one pixel to the "metre"
    let drawn = sizes.drawn(1.0, steps);
    let order = trees
        .iter()
        .take(drawn.crowns as usize)
        .map(|tree| tree.tree)
        .collect();
    (order, drawn)
}

/// What is drawn of a chunk's trees: each number is the first so many of them, the
/// widest first.
///
/// The line round a crown has no number: it is drawn with every crown that is, however
/// thin it is on the screen. It is a share of what a crown covers that does not get
/// less with distance (a quarter of a metre round a crown of three is a sixth of it),
/// so a wood without it is a lighter wood: left out under a quarter of a pixel, the
/// whole 70x70 map was 43.6 dB from the full picture where it is 46.4 with it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Drawn {
    pub shadows: u32,
    pub trunks: u32,
    /// Of the crowns, the first `full` are the full ball, those up to `middle` the
    /// middle one and those up to `crowns` the simple one; the rest are not drawn.
    pub full: u32,
    /// Of the full ones, which are drawn seen near, the first `leafy` have every leaf rosette and
    /// the rest fewer (`Steps::leaves`).
    pub leafy: u32,
    pub middle: u32,
    pub crowns: u32,
}

impl Drawn {
    /// Which trees each form of the ball is drawn for.
    pub fn of_form(&self, ball: Ball) -> std::ops::Range<u32> {
        match ball {
            Ball::Full => 0..self.full,
            Ball::Middle => self.full..self.middle,
            Ball::Simple => self.middle..self.crowns,
        }
    }

    pub fn is_nothing(&self) -> bool {
        self.crowns == 0 && self.trunks == 0
    }

    /// The triangles this is, shadows apart: each crown twice (once for the line round
    /// it) and the trunks.
    pub fn triangles(&self) -> u64 {
        let crowns: u64 = Ball::ALL
            .into_iter()
            .map(|ball| {
                let trees = self.of_form(ball);
                u64::from(trees.end - trees.start) * 2 * ball.triangles() as u64
            })
            .sum();
        crowns + u64::from(self.trunks) * (TRUNK_SIDES * 2) as u64
    }
}

/// What a frame draws of the trees of the chunks that are shown, counted: the measure
/// of what the rule saves (`view` answers with it).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Counted {
    /// The trees standing on the chunks that are shown, in sight or not.
    pub standing: u64,
    /// Those drawn, by the form of their crown.
    pub full: u64,
    /// Of the full ones, those with fewer leaves.
    pub few_leaves: u64,
    pub middle: u64,
    pub simple: u64,
    /// Those drawn with a trunk and with a shadow.
    pub trunks: u64,
    pub shadows: u64,
    /// The triangles of all of it, shadows too.
    pub triangles: u64,
}

impl Counted {
    pub fn add(&mut self, drawn: &Drawn) {
        let count = |ball: Ball| {
            let trees = drawn.of_form(ball);
            u64::from(trees.end - trees.start)
        };
        self.full += count(Ball::Full);
        self.few_leaves += u64::from(drawn.full - drawn.leafy);
        self.middle += count(Ball::Middle);
        self.simple += count(Ball::Simple);
        self.trunks += u64::from(drawn.trunks);
        self.shadows += u64::from(drawn.shadows);
        self.triangles +=
            drawn.triangles() + u64::from(drawn.shadows) * shadow_triangle_count() as u64;
    }
}

/// What is drawn for one tree in full, in triangles: the crown twice (once larger and
/// turned inside out for the line round it) and the trunk.
pub fn triangles_per_tree() -> usize {
    Ball::Full.triangles() * 2 + TRUNK_SIDES * 2
}

#[cfg(test)]
mod tests {
    use super::*;

    fn five_trees() -> StandSizes {
        StandSizes::of_widths(&[10.0, 6.0, 6.0, 2.0, 0.8], &[1.0, 0.6, 0.6, 0.2, 0.1])
    }

    #[test]
    fn what_is_drawn_of_trees_goes_by_how_large_they_are_on_the_screen() {
        let trees = five_trees();
        // half a pixel to the metre: crowns of 5, 3, 3, 1 and 0.4 pixels, trunks of 0.5 to 0.05
        assert_eq!(
            trees.drawn(0.5, &Steps::USUAL),
            Drawn {
                shadows: 4,
                trunks: 3,
                full: 0,
                leafy: 0,
                middle: 0,
                crowns: 4,
            }
        );
        // two: 20, 12, 12, 4 and 1.6 pixels; the simple ball is good up to 9, the middle one to 21
        assert_eq!(
            trees.drawn(2.0, &Steps::USUAL),
            Drawn {
                shadows: 5,
                trunks: 4,
                full: 0,
                leafy: 0,
                middle: 3,
                crowns: 5,
            }
        );
        // eight: 80, 48, 48, 16 and 6.4 pixels
        let near = trees.drawn(8.0, &Steps::USUAL);
        assert_eq!(
            near,
            Drawn {
                shadows: 5,
                trunks: 5,
                full: 3,
                leafy: 0,
                middle: 4,
                crowns: 5,
            }
        );
        // seen near, no crown has every leaf at low quality (under 128 pixels); at medium (64) the
        // crown of 80 pixels has, the two of 48 have not
        assert_eq!(
            trees
                .drawn(8.0, &crate::by_size::Quality::Medium.steps())
                .leafy,
            1
        );
        assert_eq!(Ball::ALL.map(|ball| near.of_form(ball)), [0..3, 3..4, 4..5]);
        assert_eq!(near.triangles(), 3 * 880 + 336 + 160 + 5 * 12);
        // so far that nothing is a pixel
        let far = trees.drawn(0.05, &Steps::USUAL);
        assert!(far.is_nothing() && far.shadows == 0);
    }

    #[test]
    fn trees_judged_each_where_it_stands_are_drawn_as_large_as_each_is_on_the_screen() {
        // a chunk's widest tree far off (20 pixels), a narrower one near (80) and one too small to see
        let trees = vec![
            OnScreen {
                tree: 0,
                crown: 20.0,
                trunk: 2.0,
            },
            OnScreen {
                tree: 1,
                crown: 80.0,
                trunk: 8.0,
            },
            OnScreen {
                tree: 2,
                crown: 0.4,
                trunk: 0.04,
            },
        ];
        let (order, drawn) = by_screen(trees, &Steps::USUAL);
        // the near one first and in full, the far one in the middle form, the third not at all
        assert_eq!(order, vec![1, 0]);
        assert_eq!(
            Ball::ALL.map(|ball| drawn.of_form(ball)),
            [0..1, 1..2, 2..2]
        );
        assert_eq!((drawn.crowns, drawn.trunks, drawn.shadows), (2, 2, 2));
        // as `StandSizes::drawn` says it of the same widths at one pixel to the metre
        assert_eq!(
            drawn,
            StandSizes::of_widths(&[80.0, 20.0, 0.4], &[8.0, 2.0, 0.04]).drawn(1.0, &Steps::USUAL)
        );
        assert_eq!(by_screen(Vec::new(), &Steps::USUAL).0, Vec::<u32>::new());
    }

    #[test]
    fn with_no_steps_every_tree_is_drawn_in_full_at_any_scale() {
        let all = Drawn {
            shadows: 5,
            trunks: 5,
            full: 5,
            leafy: 5,
            middle: 5,
            crowns: 5,
        };
        for pixels_per_metre in [0.001, 0.5, 8.0, f64::INFINITY] {
            assert_eq!(
                five_trees().drawn(pixels_per_metre, &Steps::ALL_IN_FULL),
                all
            );
        }
        // and with the usual steps, where the scale is not known
        assert_eq!(five_trees().drawn(f64::INFINITY, &Steps::USUAL), all);
        assert_eq!(all.triangles(), 5 * triangles_per_tree() as u64);
    }

    #[test]
    fn every_crown_that_is_drawn_has_one_form_at_every_scale() {
        let trees = five_trees();
        let mut pixels_per_metre = 0.02;
        while pixels_per_metre < 200.0 {
            let drawn = trees.drawn(pixels_per_metre, &Steps::USUAL);
            assert!(drawn.full <= drawn.middle && drawn.middle <= drawn.crowns);
            assert!(drawn.trunks <= drawn.crowns && drawn.shadows == drawn.crowns);
            let covered: u32 = Ball::ALL
                .into_iter()
                .map(|ball| drawn.of_form(ball).len() as u32)
                .sum();
            assert_eq!(covered, drawn.crowns, "{pixels_per_metre}");
            pixels_per_metre *= 1.3;
        }
    }
}
