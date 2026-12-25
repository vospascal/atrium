//! Trees that stand: what the renderer is given for a chunk's trees, and the
//! shapes they are drawn from. Pure: instances, meshes and shadows are functions
//! of the generator's `StandingTree`s and the ground, so they are tested without
//! a GPU.
//!
//! The look is the generator's drawing of a tree (`crates/tiles/src/svg/tree.rs`,
//! `palette.rs`), made to stand: a crown of flat colour with a thin darker line
//! round it, a lighter patch on the side towards the light, a darker underside,
//! a trunk, and a soft shadow on the ground away from the light. No gloss and no
//! gradients; the tones are three and have hard edges, as the drawing's have.
//! Every proportion of a tree comes from `StandingTree`; none is made here.
//!
//! How much of a chunk's trees is drawn, and in which form, goes by their size on the
//! screen: `tree_forms.rs`. The instances and the shadows here are in the order it
//! counts them in, the widest crowns first.

use bytemuck::{Pod, Zeroable};

use atrium_tiles::{Growth, StandingTree};

use crate::terrain::Terrain;
use crate::tree_forms::{
    shadow_triangle_count, widest_first, SHADOW_RINGS, SHADOW_SEGMENTS, TRUNK_SIDES,
};

// What follows is the generator's, copied because `atrium-tiles` keeps its
// drawing's constants to itself. If they change there they must change here;
// recorded as a gap in the README, like `walls::SOIL`.

/// How wide the line round a crown is, in metres: `stroke-width="0.25"` in
/// `svg/tree.rs`.
pub const OUTLINE_WIDTH_METRES: f64 = 0.25;
/// The lit patch of a crown, as `PATCH_SIZE` and `PATCH_OFFSET` in `svg/tree.rs`
/// say it: its radius, and how far towards the light from the middle of the
/// disc, both as a fraction of the crown's radius.
const PATCH_SIZE: f64 = 0.55;
const PATCH_OFFSET: f64 = 0.3;
/// How much white the lit patch is mixed with: `CROWN_LIGHT_OPACITY` in `svg/palette.rs`.
pub const LIT_WHITE: f64 = 0.16;
/// How much of its colour the underside of a crown keeps: `BASE_SHADE` in
/// `svg/palette.rs`, which the drawing uses for what stands where it meets the ground.
pub const UNDERSIDE_KEEPS: f64 = 0.7;
/// The shadow of a tree: its colour and opacity (`SHADOW`, `SHADOW_OPACITY` in
/// `svg/palette.rs`) and how far from under the crown, as a fraction of its
/// radius, it lies towards the south-east (`SHADOW_OFFSET` in `svg/tree.rs`).
const SHADOW_COLOUR: [u8; 3] = [0x1d, 0x28, 0x14];
const SHADOW_OPACITY: f64 = 0.25;
const SHADOW_OFFSET: f64 = 0.35;
/// The app's own, not the drawing's, whose disc has a hard edge: the shadow is soft and leafy, as the
/// sketches' are. Its full darkness reaches `SHADOW_CORE` of the crown's radius and fades to nothing at
/// `SHADOW_EDGE`, and its outline goes `SHADOW_LUMP` in and out, differently for each tree. By eye.
const SHADOW_CORE: f64 = 0.7;
const SHADOW_EDGE: f64 = 1.16;
const SHADOW_LUMP: f64 = 0.08;
const SHADOW_LOBES: f64 = 5.0;

/// Where the underside of a crown begins, as the height of the normal: the
/// generator's drawing has no underside, and this is this app's own choice (a little
/// below the equator, so the lower side of a crown seen low is darker and one seen
/// from above is not).
pub const UNDERSIDE_BELOW: f64 = -0.15;

/// How far above the ground a shadow lies, in metres: the ground's own mesh is
/// cut across its cells and the shadow's triangles are cut across theirs, and this
/// keeps the one from showing through the other.
const SHADOW_LIFT_METRES: f64 = 0.08;

/// Where the light is, as a direction from a point towards it (east, north, up):
/// the generator's lit patch is `PATCH_OFFSET` of a radius to the north-west of
/// the middle of the disc, and on a ball that is the point whose normal leans
/// that far from the vertical towards the north-west.
pub fn light_direction() -> [f32; 3] {
    let lean = (PATCH_OFFSET * std::f64::consts::SQRT_2).asin();
    let along = std::f64::consts::FRAC_1_SQRT_2 * lean.sin();
    [-along as f32, along as f32, lean.cos() as f32]
}

/// How near to the light's direction a normal has to be to be in the lit patch,
/// as the cosine of the angle between them: the patch is `PATCH_SIZE` of a
/// radius wide, which on a ball is the cap whose edge leans that far.
pub fn lit_cosine() -> f32 {
    PATCH_SIZE.asin().cos() as f32
}

/// One tree for the GPU, in the order of the vertex attributes of the pipelines.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct TreeInstance {
    /// Where the foot is on the ground: east, north, up.
    pub foot: [f32; 3],
    /// The radius of the crown.
    pub radius: f32,
    /// The height of the crown's middle over the foot: negative for scrub.
    pub crown_middle: f32,
    /// How far the crown reaches up and down from its middle.
    pub crown_half_height: f32,
    pub trunk_radius: f32,
    pub trunk_height: f32,
    /// How far the trunk goes down under the foot, so that it stands in a slope and
    /// does not hang over the downhill side of it: see `trunk_sink`.
    pub trunk_sink: f32,
    pub crown_colour: [u8; 4],
    pub outline_colour: [u8; 4],
    pub trunk_colour: [u8; 4],
    /// How it grows: 0 a crown, 1 a pine, 2 an apple tree, 3 a birch, 4 an alder, 5 and on a species of the reference
    /// sheets, 5 plus its number (`Growth`).
    pub growth: f32,
}

impl TreeInstance {
    /// `tree` standing on ground `ground` metres high at its foot, where the ground
    /// rises `slope` metres to a metre at its steepest.
    pub fn of(tree: &StandingTree, ground: f64, slope: f64) -> TreeInstance {
        let opaque = |[red, green, blue]: [u8; 3]| [red, green, blue, 255];
        TreeInstance {
            foot: [tree.east() as f32, tree.north() as f32, ground as f32],
            radius: tree.radius() as f32,
            crown_middle: tree.crown_middle() as f32,
            crown_half_height: tree.crown_half_height() as f32,
            trunk_radius: tree.trunk_radius() as f32,
            trunk_height: tree.trunk_height() as f32,
            trunk_sink: trunk_sink(tree.trunk_radius(), slope) as f32,
            crown_colour: opaque(tree.crown_colour()),
            outline_colour: opaque(tree.outline_colour()),
            trunk_colour: opaque(tree.trunk_colour()),
            growth: match tree.growth() {
                Growth::Crown => 0.0,
                Growth::Pine => 1.0,
                Growth::Apple => 2.0,
                Growth::Birch => 3.0,
                Growth::Alder => 4.0,
                Growth::Species(species) => 5.0 + species.index() as f32,
            },
        }
    }
}

/// A tree as a frame judges it, worked out once when its chunk arrives: where it stands, a ball round
/// all of it (crown and trunk) to tell whether any of it is in view, and the sizes its form is picked by.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Standing {
    /// The middle of the ball round all of it, east, north and up, and the ball's radius.
    pub centre: [f64; 3],
    pub radius: f64,
    /// Where its foot is: east, north and up.
    pub foot: [f64; 3],
    /// How high the crown's middle is, and how far the crown reaches from it at most.
    pub crown_middle: f64,
    pub crown_reach: f64,
    pub crown_radius: f64,
    pub crown_half_height: f64,
    pub trunk_radius: f64,
    /// How high its top is over its foot.
    pub top: f64,
}

impl Standing {
    /// `tree` standing with its foot `ground` metres up.
    pub fn of(tree: &StandingTree, ground: f64) -> Standing {
        let (bottom, top) = reach_up(tree);
        let half_height = (top - bottom) / 2.0;
        Standing {
            centre: [tree.east(), tree.north(), ground + bottom + half_height],
            radius: tree.radius().hypot(half_height),
            foot: [tree.east(), tree.north(), ground],
            crown_middle: ground + tree.crown_middle(),
            crown_reach: tree.radius().max(tree.crown_half_height()),
            crown_radius: tree.radius(),
            crown_half_height: tree.crown_half_height(),
            trunk_radius: tree.trunk_radius(),
            top,
        }
    }
}

/// How far down and up from its foot a tree reaches: scrub's crown may lie under the foot.
pub fn reach_up(tree: &StandingTree) -> (f64, f64) {
    let crown_bottom = tree.crown_middle() - tree.crown_half_height();
    let crown_top = tree.crown_middle() + tree.crown_half_height();
    (crown_bottom.min(0.0), crown_top.max(tree.trunk_height()))
}

/// How far under its foot a trunk of `trunk_radius` goes on ground that rises `slope`
/// metres to a metre at its steepest: its base is a flat disc, and on a slope the
/// disc's downhill edge is that far over the ground. Nothing of the trunk's own
/// proportions: this is the ground's.
pub fn trunk_sink(trunk_radius: f64, slope: f64) -> f64 {
    trunk_radius * slope
}

/// A chunk's trees as the renderer takes them: an instance for each tree, and the
/// triangles of their shadows.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stand {
    pub instances: Vec<TreeInstance>,
    pub shadows: Vec<ShadowVertex>,
}

/// A corner of the shadow that the drawing's own light draws under a tree, with what the shader moves it by as the wind
/// moves the crown (`vertex_drawn_shadow` in `trees.wgsl`): it lies on the ground, so it goes along the ground's rise.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct ShadowVertex {
    /// Where it lies with no wind.
    pub position: [f32; 3],
    /// Its colour, already multiplied by its alpha.
    pub colour: [u8; 4],
    /// The tree's foot, east and north, its top and its crown's middle over it, and how it grows (`TreeInstance`).
    pub foot: [f32; 2],
    pub top: f32,
    pub crown_middle: f32,
    pub growth: f32,
    /// How the ground rises here, east and north, in metres to a metre: no more than one, or the edge of a cliff would
    /// throw it down.
    pub rises: [f32; 2],
}

impl Stand {
    /// The trees standing on `terrain`, each with its foot on the surface there
    /// (0, the paper, where there is none).
    ///
    /// They are in the order `StandSizes` counts them in, the widest crowns first, and
    /// the shadows in the same order, so that the first so many of either are the
    /// largest.
    pub fn of(trees: &[StandingTree], terrain: &Terrain) -> Stand {
        let mut stand = Stand {
            instances: Vec::with_capacity(trees.len()),
            shadows: Vec::with_capacity(trees.len() * shadow_triangle_count() * 3),
        };
        for tree in widest_first(trees) {
            let ground = terrain.height_or_paper(tree.east(), tree.north());
            let slope = slope_at(terrain, tree.east(), tree.north());
            let instance = TreeInstance::of(tree, ground, slope);
            shadow(tree, &instance, terrain, &mut stand.shadows);
            stand.instances.push(instance);
        }
        stand
    }
}

/// How steeply the ground rises at a point, in metres to a metre, from the heights half
/// a metre either side of it (a cell is a metre across); 0 where there are none.
fn slope_at(terrain: &Terrain, east: f64, north: f64) -> f64 {
    let step = 0.5;
    let rise = |from: (f64, f64), to: (f64, f64)| match (
        terrain.height(from.0, from.1),
        terrain.height(to.0, to.1),
    ) {
        (Some(low), Some(high)) => (high - low) / (2.0 * step),
        _ => 0.0,
    };
    rise((east - step, north), (east + step, north))
        .hypot(rise((east, north - step), (east, north + step)))
}

/// The shadow of a tree: a soft, leafy round of about its crown's radius on the ground, a little to
/// the south-east, in `SHADOW_COLOUR` at `SHADOW_OPACITY`. Each point of it is
/// lifted `SHADOW_LIFT_METRES` over the ground below it (or the moss clump on it), so that it follows a slope;
/// where there is no ground (a disc reaching over the rim, or over a chunk that has
/// not arrived) it keeps the height of the tree's foot.
fn shadow(
    tree: &StandingTree,
    instance: &TreeInstance,
    terrain: &Terrain,
    into: &mut Vec<ShadowVertex>,
) {
    let (middle_east, middle_north) = (
        tree.east() + SHADOW_OFFSET * tree.radius(),
        tree.north() - SHADOW_OFFSET * tree.radius(),
    );
    // premultiplied, so a ring of less opacity is the whole colour times its share
    let colour = |share: f64| {
        let opacity = SHADOW_OPACITY * share;
        let [red, green, blue] =
            SHADOW_COLOUR.map(|channel| (f64::from(channel) * opacity).round() as u8);
        [red, green, blue, (opacity * 255.0).round() as u8]
    };
    let at = |east: f64, north: f64, share: f64| {
        let height = terrain
            .height(east, north)
            .unwrap_or(f64::from(instance.foot[2]));
        let rise = |east: f64, north: f64| {
            terrain
                .height(east, north)
                .map_or(0.0, |there| (there - height).clamp(-1.0, 1.0) as f32)
        };
        ShadowVertex {
            position: [
                east as f32,
                north as f32,
                (height + SHADOW_LIFT_METRES) as f32,
            ],
            colour: colour(share),
            foot: [instance.foot[0], instance.foot[1]],
            top: instance.crown_middle + instance.crown_half_height,
            crown_middle: instance.crown_middle,
            growth: instance.growth,
            rises: [rise(east + 1.0, north), rise(east, north + 1.0)],
        }
    };
    let ring = |ring: usize| -> [ShadowVertex; SHADOW_SEGMENTS] {
        let (reach, share) = if ring == SHADOW_RINGS {
            (SHADOW_EDGE, 0.0)
        } else {
            (SHADOW_CORE, 1.0)
        };
        std::array::from_fn(|segment| {
            let turn = segment as f64 / SHADOW_SEGMENTS as f64 * std::f64::consts::TAU;
            let lump =
                (turn * SHADOW_LOBES + tree.east() * 3.1 + tree.north() * 1.7).sin() * SHADOW_LUMP;
            let out = tree.radius() * reach * (1.0 + lump);
            at(
                middle_east + out * turn.cos(),
                middle_north + out * turn.sin(),
                share,
            )
        })
    };
    let middle = at(middle_east, middle_north, 1.0);
    let mut inner = ring(1);
    for segment in 0..SHADOW_SEGMENTS {
        into.extend([
            middle,
            inner[segment],
            inner[(segment + 1) % SHADOW_SEGMENTS],
        ]);
    }
    for number in 2..=SHADOW_RINGS {
        let outer = ring(number);
        for segment in 0..SHADOW_SEGMENTS {
            let next = (segment + 1) % SHADOW_SEGMENTS;
            into.extend([
                inner[segment],
                outer[segment],
                outer[next],
                inner[segment],
                outer[next],
                inner[next],
            ]);
        }
        inner = outer;
    }
}

/// A shape every tree shares: points of the unit shape, and the triangles of them.
/// A crown is the unit ball scaled to its radius, half-height and middle; a trunk is
/// the unit cylinder (radius 1, from 0 to 1 up) scaled and put on the foot.
#[derive(Debug, Clone, PartialEq)]
pub struct Shape {
    pub points: Vec<[f32; 3]>,
    pub triangles: Vec<u16>,
}

/// The unit cylinder without its ends: a ring at the foot and one at the top.
/// Triangles run counter-clockwise seen from outside.
pub fn trunk() -> Shape {
    let mut points = Vec::with_capacity(TRUNK_SIDES * 2);
    for up in [0.0_f32, 1.0] {
        for side in 0..TRUNK_SIDES {
            let round = side as f64 / TRUNK_SIDES as f64 * std::f64::consts::TAU;
            points.push([round.cos() as f32, round.sin() as f32, up]);
        }
    }
    let mut triangles = Vec::new();
    for side in 0..TRUNK_SIDES {
        let next = (side + 1) % TRUNK_SIDES;
        let (foot_from, foot_to) = (side as u16, next as u16);
        let (top_from, top_to) = ((TRUNK_SIDES + side) as u16, (TRUNK_SIDES + next) as u16);
        triangles.extend([foot_from, foot_to, top_to, foot_from, top_to, top_from]);
    }
    Shape { points, triangles }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::{started_pieces, started_terrain};

    fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    }

    fn minus(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
        [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
    }

    fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
    }

    /// Every trees of the start map, with the piece each stands on.
    fn all_trees() -> Vec<StandingTree> {
        let pieces = started_pieces();
        pieces
            .fingerprints()
            .flat_map(|(piece, _)| pieces.trees(piece).to_vec())
            .collect()
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn a_chunks_trees_are_in_the_order_their_sizes_are_counted_in() {
        let terrain = started_terrain();
        let pieces = started_pieces();
        let mut several = 0;
        for (piece, _) in pieces.fingerprints() {
            let trees = pieces.trees(piece);
            let stand = Stand::of(trees, terrain);
            assert!(stand
                .instances
                .windows(2)
                .all(|pair| pair[0].radius >= pair[1].radius));
            let sizes = crate::tree_forms::StandSizes::of(trees);
            assert_eq!(sizes.len() as usize, trees.len());
            // the first so many that are at least four metres wide are those of the instances
            let wide = stand
                .instances
                .iter()
                .filter(|instance| 2.0 * f64::from(instance.radius) >= 4.0)
                .count();
            let steps = crate::by_size::Steps {
                thing: 4.0,
                ..crate::by_size::Steps::ALL_IN_FULL
            };
            let drawn = sizes.drawn(1.0, &steps).crowns as usize;
            // a radius is a 32-bit number on the GPU: one that is 4 m to the last bit may differ
            assert!(drawn.abs_diff(wide) <= 1, "{drawn} and {wide}");
            several += usize::from(wide > 0 && wide < trees.len());
        }
        assert!(
            several > 0,
            "some chunk has trees on both sides of four metres"
        );
    }

    #[test]
    fn the_trunk_is_a_ring_at_the_foot_and_one_at_the_top_facing_outwards() {
        let trunk = trunk();
        assert_eq!(trunk.triangles.len() / 3, TRUNK_SIDES * 2);
        assert!(trunk
            .points
            .iter()
            .all(|point| (point[0].hypot(point[1]) - 1.0).abs() < 1e-5));
        assert!(trunk
            .points
            .iter()
            .all(|point| point[2] == 0.0 || point[2] == 1.0));
        for triangle in trunk.triangles.chunks(3) {
            let [a, b, c] = [triangle[0], triangle[1], triangle[2]]
                .map(|index| trunk.points[usize::from(index)]);
            let normal = cross(minus(b, a), minus(c, a));
            let outward = [a[0] + b[0] + c[0], a[1] + b[1] + c[1], 0.0];
            assert!(dot(normal, outward) > 0.0);
        }
    }

    #[test]
    fn the_light_is_towards_the_north_west_and_up_and_the_lit_cap_is_smaller_than_the_crown() {
        let [east, north, up] = light_direction();
        assert!(east < 0.0 && north > 0.0 && up > 0.0);
        assert!((east + north).abs() < 1e-6, "north-west exactly");
        assert!((dot([east, north, up], [east, north, up]) - 1.0).abs() < 1e-5);
        // the patch of the drawing: 0.3 of a radius from the middle towards the light
        assert!((east.hypot(north) - 0.3 * std::f32::consts::SQRT_2).abs() < 1e-5);
        let cosine = lit_cosine();
        assert!(cosine > 0.8 && cosine < 0.9, "{cosine}");
        // the top of the crown is lit, straight down is not, and nor is the north-east side
        assert!(dot([0.0, 0.0, 1.0], [east, north, up]) > cosine);
        assert!(dot([0.0, 0.0, -1.0], [east, north, up]) < cosine);
        assert!(dot([0.7, -0.7, 0.0], [east, north, up]) < cosine);
    }

    #[test]
    fn a_standing_trees_ball_holds_its_crown_and_its_trunk() {
        for tree in all_trees() {
            let ground = 3.0;
            let Standing { centre, radius, .. } = Standing::of(&tree, ground);
            let (bottom, top) = reach_up(&tree);
            // the foot, the crown's widest ring and the top all lie in it
            let inside = |east: f64, north: f64, up: f64| {
                let offset = [east - centre[0], north - centre[1], up - centre[2]];
                (offset[0].powi(2) + offset[1].powi(2) + offset[2].powi(2)).sqrt() <= radius + 1e-9
            };
            assert!(inside(tree.east(), tree.north(), ground + bottom));
            assert!(inside(tree.east(), tree.north(), ground + top));
            assert!(inside(
                tree.east() + tree.radius(),
                tree.north(),
                ground + tree.crown_middle()
            ));
            assert!(top >= tree.trunk_height() && bottom <= 0.0);
        }
    }

    #[test]
    fn a_tree_is_proportioned_by_the_generator_and_stands_where_it_is_put() {
        let trees = all_trees();
        assert!(trees.len() > 50, "{} trees on the start map", trees.len());
        for tree in &trees {
            let instance = TreeInstance::of(tree, 7.5, 0.0);
            assert_eq!(
                instance.foot,
                [tree.east() as f32, tree.north() as f32, 7.5]
            );
            assert_eq!(instance.radius, tree.radius() as f32);
            assert_eq!(instance.crown_middle, tree.crown_middle() as f32);
            assert_eq!(instance.crown_half_height, tree.crown_half_height() as f32);
            assert_eq!(instance.trunk_radius, tree.trunk_radius() as f32);
            assert_eq!(instance.trunk_height, tree.trunk_height() as f32);
            assert_eq!(instance.crown_colour[..3], tree.crown_colour());
            assert_eq!(instance.outline_colour[..3], tree.outline_colour());
            assert_eq!(instance.trunk_colour[..3], tree.trunk_colour());
            assert_eq!(
                [
                    instance.crown_colour[3],
                    instance.outline_colour[3],
                    instance.trunk_colour[3]
                ],
                [255; 3]
            );
            let growth = match tree.growth() {
                Growth::Crown => 0.0,
                Growth::Pine => 1.0,
                Growth::Apple => 2.0,
                Growth::Birch => 3.0,
                Growth::Alder => 4.0,
                Growth::Species(species) => 5.0 + species.index() as f32,
            };
            assert_eq!(instance.growth, growth);
        }
        // the attributes of the pipelines, in order: 3 + 1 + 4 + 1 floats, 3 colours of 4 bytes, 1 float
        assert_eq!(std::mem::size_of::<TreeInstance>(), 52);
    }

    #[test]
    fn the_top_of_a_crown_is_the_trees_height_over_the_foot() {
        for tree in all_trees() {
            let instance = TreeInstance::of(&tree, 3.0, 0.0);
            let top = instance.foot[2] + instance.crown_middle + instance.crown_half_height;
            assert!(
                (f64::from(top) - (3.0 + tree.height())).abs() < 1e-4,
                "{top} for a tree of {}",
                tree.height()
            );
        }
    }

    /// The generator says a tree lower than its crown is high has its crown's middle under the
    /// ground (scrub), and half a ball shows: the instance carries the number as it is, and the
    /// ground hides the rest by the depth test. No map I could lay out has such a tree (the
    /// lowest middle on the 30x26 start map and on one-tile woods is over a metre above the
    /// foot), so the rule is held by this copy alone and was not seen.
    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn a_crown_middle_is_carried_as_it_is_whatever_its_sign() {
        let pieces = crate::fixtures::large_pieces();
        let lowest = pieces
            .fingerprints()
            .flat_map(|(piece, _)| pieces.trees(piece).to_vec())
            .min_by(|a, b| a.crown_middle().total_cmp(&b.crown_middle()))
            .expect("trees");
        assert_eq!(
            TreeInstance::of(&lowest, 2.0, 0.0).crown_middle,
            lowest.crown_middle() as f32
        );
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn trees_stand_on_the_ground_the_terrain_has_at_their_foot() {
        let terrain = started_terrain();
        let pieces = started_pieces();
        let mut raised = 0;
        for (piece, _) in pieces.fingerprints() {
            let trees = pieces.trees(piece);
            let stand = Stand::of(trees, terrain);
            assert_eq!(stand.instances.len(), trees.len());
            for (tree, instance) in widest_first(trees).zip(&stand.instances) {
                let ground = terrain.height_or_paper(tree.east(), tree.north());
                assert_eq!(f64::from(instance.foot[2]), f64::from(ground as f32));
                raised += usize::from(ground > 1.0);
            }
            assert_eq!(
                stand.shadows.len(),
                trees.len() * shadow_triangle_count() * 3
            );
        }
        assert!(raised > 5, "some trees are on a slope or a hill: {raised}");
        assert_eq!(Stand::of(&[], terrain), Stand::default());
    }

    #[test]
    fn a_shadow_lies_over_the_ground_towards_the_south_east_and_follows_it() {
        let terrain = started_terrain();
        let pieces = started_pieces();
        let mut worst: f64 = 0.0;
        let mut checked = 0;
        for (piece, _) in pieces.fingerprints() {
            for tree in pieces.trees(piece).iter().take(40) {
                let mut stand = Vec::new();
                let ground = terrain.height_or_paper(tree.east(), tree.north());
                shadow(
                    tree,
                    &TreeInstance::of(tree, ground, 0.0),
                    terrain,
                    &mut stand,
                );
                let (mut east, mut north) = (0.0, 0.0);
                for vertex in &stand {
                    let (vertex_east, vertex_north) =
                        (f64::from(vertex.position[0]), f64::from(vertex.position[1]));
                    east += vertex_east;
                    north += vertex_north;
                    if let Some(under) = terrain.height(vertex_east, vertex_north) {
                        let over = f64::from(vertex.position[2]) - under;
                        worst = worst.max((over - SHADOW_LIFT_METRES).abs());
                        assert!(over > 0.0, "a vertex under the ground");
                        checked += 1;
                    }
                    // reaches no further than its soft, lobed edge from its middle
                    let from_tree = (vertex_east - tree.east()).hypot(vertex_north - tree.north());
                    let reach = SHADOW_EDGE * (1.0 + SHADOW_LUMP)
                        + SHADOW_OFFSET * std::f64::consts::SQRT_2;
                    assert!(from_tree <= tree.radius() * reach + 1e-4);
                }
                let count = stand.len() as f64;
                assert!(east / count > tree.east() - 1e-6, "towards the east");
                assert!(north / count < tree.north() + 1e-6, "towards the south");
                // the colour is the generator's multiplied by its opacity
                assert_eq!(stand[0].colour[3], 64);
            }
        }
        assert!(checked > 1000);
        assert!(
            worst < 1e-3,
            "a shadow vertex is {worst} from the lift over the ground"
        );
    }

    #[test]
    fn a_shadow_where_the_ground_is_missing_keeps_the_height_of_the_foot() {
        let tree = all_trees()[0];
        let mut stand = Vec::new();
        shadow(
            &tree,
            &TreeInstance::of(&tree, 4.0, 0.0),
            &Terrain::new(),
            &mut stand,
        );
        assert!(stand
            .iter()
            .all(|vertex| (f64::from(vertex.position[2]) - 4.08).abs() < 1e-5));
    }

    #[test]
    fn what_a_tree_costs_in_triangles_is_what_the_detail_chose() {
        // written down so a change of detail is seen
        assert_eq!(crate::tree_forms::FAR_CROWN_TRIANGLES, 2);
        assert_eq!(shadow_triangle_count(), 48);
    }

    #[test]
    fn a_trunk_goes_down_under_its_foot_by_what_the_slope_lifts_its_downhill_edge() {
        assert_eq!(trunk_sink(0.4, 0.5), 0.2);
        assert_eq!(trunk_sink(0.4, 0.0), 0.0);
        let tree = all_trees()[0];
        let instance = TreeInstance::of(&tree, 1.0, 0.8);
        assert!((f64::from(instance.trunk_sink) - tree.trunk_radius() * 0.8).abs() < 1e-6);
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn the_slope_under_a_tree_is_the_grounds_rise_to_a_metre_and_flat_where_there_is_no_ground() {
        let terrain = started_terrain();
        assert_eq!(slope_at(&Terrain::new(), 10.0, 10.0), 0.0);
        let pieces = started_pieces();
        let (mut steepest, mut on_slope) = (0.0_f64, 0);
        for (piece, _) in pieces.fingerprints() {
            for tree in pieces.trees(piece) {
                let slope = slope_at(terrain, tree.east(), tree.north());
                assert!((0.0..3.0).contains(&slope), "{slope}");
                steepest = steepest.max(slope);
                on_slope += usize::from(slope > 0.1);
            }
        }
        assert!(
            steepest > 0.3 && on_slope > 20,
            "steepest {steepest}, {on_slope} trees on a slope"
        );
        // a sink is made for the trees on a slope and never for a flat foot
        let stand = Stand::of(&all_trees(), terrain);
        assert!(stand
            .instances
            .iter()
            .any(|instance| instance.trunk_sink > 0.01));
        assert!(stand
            .instances
            .iter()
            .all(|instance| instance.trunk_sink >= 0.0));
    }
}
