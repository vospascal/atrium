//! What a tree is made of, in parts and forms, and how much of a chunk's trees is drawn
//! by their size on the screen (`by_size.rs`). Pure, and it knows no ground: `trees.rs`
//! makes the instances, the shapes and the shadows these numbers count.
//!
//! A chunk's trees are kept with the widest crowns first, and `StandSizes::drawn` says
//! how many of them are drawn, how many with a trunk, and how many seen near, with their
//! leaves; the rest are far, a quad each.

use serde::Serialize;

use atrium_tiles::StandingTree;

use crate::by_size::{self, Sizes, Steps};

/// A crown is drawn seen near, its leaves and its wood, from the size at which a ball of this many sides round
/// would show its corners (`by_size::good_up_to`); smaller it is one quad turned to the camera, its ball worked out
/// in its pixels (`vertex_far_crown` in `trees.wgsl`). Until 2026-12-16 the far crown was a ball of triangles in
/// two forms, of 12 sides and of 8, and the near one took over from the one of 12; kept so the near form starts
/// where it did.
const NEAR_FROM_SIDES: usize = 12;

/// The triangles of a crown drawn far: a quad (`vertex_far_crown`).
pub const FAR_CROWN_TRIANGLES: usize = 2;

/// How wide a crown is on the screen, in pixels, from which it is drawn seen near, by `steps`: every crown
/// when the curve asks for every form in full.
pub fn near_from(steps: &Steps) -> f64 {
    by_size::good_up_to(NEAR_FROM_SIDES, steps.curve).unwrap_or(0.0)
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
        let full = self
            .crowns
            .at_least(near_from(steps), pixels_per_metre)
            .min(crowns);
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
            crowns,
            hidden: 0,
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
    /// Of the crowns, the first `full` are seen near and those up to `crowns` far; the rest are
    /// not drawn.
    pub full: u32,
    /// Of the full ones, which are drawn seen near, the first `leafy` have every leaf rosette and
    /// the rest fewer (`Steps::leaves`).
    pub leafy: u32,
    pub crowns: u32,
    /// Trees in the view that nearer crowns hide (`hidden.rs`), not drawn here: wholly, or but for a trunk
    /// that may show under them, drawn as the chunk's trunks alone.
    pub hidden: u32,
}

impl Drawn {
    /// The trees seen near.
    pub fn near(&self) -> std::ops::Range<u32> {
        0..self.full
    }

    /// The trees drawn far, a quad each.
    pub fn far(&self) -> std::ops::Range<u32> {
        self.full..self.crowns
    }

    pub fn is_nothing(&self) -> bool {
        self.crowns == 0 && self.trunks == 0
    }

    /// The triangles this is, shadows apart: the trees seen near, the far crowns' quads and the trunks
    /// of those not seen near (a near tree's wood is among its parts).
    pub fn triangles(&self) -> u64 {
        let near = u64::from(self.full) * near_triangles() as u64;
        let far = u64::from(self.crowns - self.full) * FAR_CROWN_TRIANGLES as u64;
        let trunks = u64::from(self.trunks.saturating_sub(self.full)) * (TRUNK_SIDES * 2) as u64;
        near + far + trunks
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
    pub far: u64,
    /// Those in the view that nearer crowns hide (`hidden.rs`).
    pub hidden: u64,
    /// Those drawn with a trunk and with a shadow.
    pub trunks: u64,
    pub shadows: u64,
    /// The triangles of all of it, shadows too.
    pub triangles: u64,
}

impl Counted {
    pub fn add(&mut self, drawn: &Drawn) {
        self.full += drawn.near().len() as u64;
        self.few_leaves += u64::from(drawn.full - drawn.leafy);
        self.far += drawn.far().len() as u64;
        self.hidden += u64::from(drawn.hidden);
        self.trunks += u64::from(drawn.trunks);
        self.shadows += u64::from(drawn.shadows);
        self.triangles +=
            drawn.triangles() + u64::from(drawn.shadows) * shadow_triangle_count() as u64;
    }
}

/// What is drawn for one tree seen near with every leaf, in triangles: its parts, two triangles each
/// (`trees_shader.rs`), the trunk among them.
pub fn near_triangles() -> usize {
    crate::trees_shader::NEAR_VERTICES as usize / 3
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
                crowns: 4,
                hidden: 0,
            }
        );
        // two: 20, 12, 12, 4 and 1.6 pixels; a crown is seen near from 21
        assert_eq!(
            trees.drawn(2.0, &Steps::USUAL),
            Drawn {
                shadows: 5,
                trunks: 4,
                full: 0,
                leafy: 0,
                crowns: 5,
                hidden: 0,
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
                crowns: 5,
                hidden: 0,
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
        assert_eq!((near.near(), near.far()), (0..3, 3..5));
        // three seen near, two far quads and those two's trunks
        assert_eq!(
            near.triangles(),
            3 * near_triangles() as u64 + 2 * 2 + 2 * 12
        );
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
        // the near one first and in full, the far one far, the third not at all
        assert_eq!(order, vec![1, 0]);
        assert_eq!((drawn.near(), drawn.far()), (0..1, 1..2));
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
            crowns: 5,
            hidden: 0,
        };
        for pixels_per_metre in [0.001, 0.5, 8.0, f64::INFINITY] {
            assert_eq!(
                five_trees().drawn(pixels_per_metre, &Steps::ALL_IN_FULL),
                all
            );
        }
        // and with the usual steps, where the scale is not known
        assert_eq!(five_trees().drawn(f64::INFINITY, &Steps::USUAL), all);
        assert_eq!(all.triangles(), 5 * near_triangles() as u64);
    }

    #[test]
    fn every_crown_that_is_drawn_has_one_form_at_every_scale() {
        let trees = five_trees();
        let mut pixels_per_metre = 0.02;
        while pixels_per_metre < 200.0 {
            let drawn = trees.drawn(pixels_per_metre, &Steps::USUAL);
            assert!(drawn.full <= drawn.crowns);
            assert!(drawn.trunks <= drawn.crowns && drawn.shadows == drawn.crowns);
            assert_eq!(
                (drawn.near().len() + drawn.far().len()) as u32,
                drawn.crowns,
                "{pixels_per_metre}"
            );
            pixels_per_metre *= 1.3;
        }
    }
}
