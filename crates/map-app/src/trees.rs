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

use crate::by_size;
use crate::terrain::{Terrain, WorldVertex};
use crate::tree_forms::{
    shadow_triangle_count, widest_first, Ball, SHADOW_RINGS, SHADOW_SEGMENTS, TRUNK_SIDES,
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
    /// How it grows: 0 a crown, 1 a willow, 2 a pine, 3 an apple tree, 4 a birch, 5 an alder, 6 and on a species of the reference sheets, 6
    /// plus its number (`Growth`).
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
                Growth::Willow => 1.0,
                Growth::Pine => 2.0,
                Growth::Apple => 3.0,
                Growth::Birch => 4.0,
                Growth::Alder => 5.0,
                Growth::Species(species) => 6.0 + species.index() as f32,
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
    pub shadows: Vec<WorldVertex>,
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
            stand.instances.push(TreeInstance::of(tree, ground, slope));
            shadow(tree, ground, terrain, &mut stand.shadows);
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

/// The shadow of a tree: a disc of its crown's radius on the ground, a little to
/// the south-east, in `SHADOW_COLOUR` at `SHADOW_OPACITY`. Each point of it is
/// lifted `SHADOW_LIFT_METRES` over the ground below it (or the moss clump on it), so that it follows a slope;
/// where there is no ground (a disc reaching over the rim, or over a chunk that has
/// not arrived) it keeps the height of the tree's foot.
fn shadow(tree: &StandingTree, ground: f64, terrain: &Terrain, into: &mut Vec<WorldVertex>) {
    let (middle_east, middle_north) = (
        tree.east() + SHADOW_OFFSET * tree.radius(),
        tree.north() - SHADOW_OFFSET * tree.radius(),
    );
    let colour = {
        let [red, green, blue] = SHADOW_COLOUR;
        let alpha = (SHADOW_OPACITY * 255.0).round();
        let part = |channel: u8| (f64::from(channel) * SHADOW_OPACITY).round() as u8;
        [part(red), part(green), part(blue), alpha as u8]
    };
    let at = |ring: usize, segment: usize| -> WorldVertex {
        let (east, north) = if ring == 0 {
            (middle_east, middle_north)
        } else {
            let turn = segment as f64 / SHADOW_SEGMENTS as f64 * std::f64::consts::TAU;
            let out = tree.radius() * ring as f64 / SHADOW_RINGS as f64;
            (
                middle_east + out * turn.cos(),
                middle_north + out * turn.sin(),
            )
        };
        let height = terrain.height(east, north).unwrap_or(ground);
        WorldVertex {
            position: [
                east as f32,
                north as f32,
                (height + SHADOW_LIFT_METRES) as f32,
            ],
            colour,
        }
    };
    for segment in 0..SHADOW_SEGMENTS {
        let next = (segment + 1) % SHADOW_SEGMENTS;
        into.extend([at(0, 0), at(1, segment), at(1, next)]);
    }
    for ring in 1..SHADOW_RINGS {
        for segment in 0..SHADOW_SEGMENTS {
            let next = (segment + 1) % SHADOW_SEGMENTS;
            let (inner_from, inner_to) = (at(ring, segment), at(ring, next));
            let (outer_from, outer_to) = (at(ring + 1, segment), at(ring + 1, next));
            into.extend([
                inner_from, outer_from, outer_to, inner_from, outer_to, inner_to,
            ]);
        }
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

/// A form of the unit ball: points on the sphere of radius 1, the top at (0, 0, 1).
/// Triangles run counter-clockwise seen from outside. The poles are rings of
/// coincident points, and the triangles that would have no area there are left out.
///
/// The full form's points are on the sphere. A simpler form's are a little outside it,
/// so that its outline from above and from the side has the area the sphere's has
/// (`by_size::same_area_scale`): a crown of few sides is as large on the screen as it
/// was, and a wood of them as dense.
pub fn ball(form: Ball) -> Shape {
    let (segments, rings) = form.parts();
    let (wider, taller) = match form {
        Ball::Full => (1.0, 1.0),
        _ => (
            by_size::same_area_scale(segments),
            by_size::same_area_scale(2 * rings),
        ),
    };
    let mut points = Vec::with_capacity((rings + 1) * segments);
    for ring in 0..=rings {
        let down = ring as f64 / rings as f64 * std::f64::consts::PI;
        for segment in 0..segments {
            let round = segment as f64 / segments as f64 * std::f64::consts::TAU;
            points.push([
                (wider * down.sin() * round.cos()) as f32,
                (wider * down.sin() * round.sin()) as f32,
                (taller * down.cos()) as f32,
            ]);
        }
    }
    let index = |ring: usize, segment: usize| (ring * segments + segment % segments) as u16;
    let mut triangles = Vec::new();
    for ring in 0..rings {
        for segment in 0..segments {
            let (top_from, top_to) = (index(ring, segment), index(ring, segment + 1));
            let (bottom_from, bottom_to) = (index(ring + 1, segment), index(ring + 1, segment + 1));
            if ring + 1 < rings {
                triangles.extend([top_from, bottom_from, bottom_to]);
            }
            if ring > 0 {
                triangles.extend([top_from, bottom_to, top_to]);
            }
        }
    }
    Shape { points, triangles }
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
    fn the_full_ball_is_on_the_unit_sphere_and_a_simpler_one_a_little_outside_it() {
        for point in &ball(Ball::Full).points {
            assert!((dot(*point, *point) - 1.0).abs() < 1e-5);
        }
        for form in [Ball::Middle, Ball::Simple] {
            let (segments, rings) = form.parts();
            let most = by_size::same_area_scale(segments).max(by_size::same_area_scale(2 * rings));
            for point in &ball(form).points {
                let out = f64::from(dot(*point, *point)).sqrt();
                assert!((1.0 - 1e-5..=most + 1e-5).contains(&out), "{form:?}: {out}");
            }
            // a ring is the widest: seen from above the ball is as wide as its points say
            let widest = ball(form)
                .points
                .iter()
                .map(|point| f64::from(point[0].hypot(point[1])))
                .fold(0.0, f64::max);
            assert!((widest - by_size::same_area_scale(segments)).abs() < 1e-5);
        }
    }

    #[test]
    fn every_triangle_of_every_form_of_the_ball_faces_outwards() {
        for form in Ball::ALL {
            let ball = ball(form);
            assert!(ball.triangles.len().is_multiple_of(3));
            for triangle in ball.triangles.chunks(3) {
                let [a, b, c] = [triangle[0], triangle[1], triangle[2]]
                    .map(|index| ball.points[usize::from(index)]);
                let normal = cross(minus(b, a), minus(c, a));
                let centre = [a[0] + b[0] + c[0], a[1] + b[1] + c[1], a[2] + b[2] + c[2]];
                assert!(dot(normal, normal) > 1e-8, "no triangle without an area");
                assert!(
                    dot(normal, centre) > 0.0,
                    "counter-clockwise from outside: {triangle:?}"
                );
            }
            assert_eq!(ball.triangles.len() / 3, form.triangles());
            assert!(ball.points.len() < usize::from(u16::MAX));
        }
        // written down so a change of a form is seen
        assert_eq!(Ball::ALL.map(Ball::triangles), [440, 168, 80]);
    }

    #[test]
    fn every_form_of_the_ball_reaches_its_poles_and_is_not_open_at_the_seam() {
        for form in Ball::ALL {
            let ball = ball(form);
            let (segments, _) = form.parts();
            let at_a_pole = |point: [f32; 3]| point[0].abs() < 1e-4 && point[1].abs() < 1e-4;
            assert!(ball
                .points
                .iter()
                .any(|point| at_a_pole(*point) && point[2] > 0.999));
            assert!(ball
                .points
                .iter()
                .any(|point| at_a_pole(*point) && point[2] < -0.999));
            // every point of the ball is used by some triangle but the coincident pole ones
            let used: std::collections::BTreeSet<u16> = ball.triangles.iter().copied().collect();
            assert!(used.len() >= ball.points.len() - 2 * (segments - 1));
            // each edge between two points is in two triangles (a closed surface), pole copies aside
            let mut edges = std::collections::BTreeMap::new();
            for triangle in ball.triangles.chunks(3) {
                for (from, to) in [(0, 1), (1, 2), (2, 0)] {
                    let key = |index: u16| {
                        let point = ball.points[usize::from(index)];
                        // pole copies are one point
                        if at_a_pole(point) {
                            [0, 0, point[2].signum() as i32 * 1000]
                        } else {
                            [
                                (point[0] * 1000.0).round() as i32,
                                (point[1] * 1000.0).round() as i32,
                                (point[2] * 1000.0).round() as i32,
                            ]
                        }
                    };
                    let (a, b) = (key(triangle[from]), key(triangle[to]));
                    *edges.entry((a.min(b), a.max(b))).or_insert(0) += 1;
                }
            }
            assert!(edges.values().all(|count| *count == 2), "a closed surface");
        }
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
            let steps = by_size::Steps {
                thing: 4.0,
                ..by_size::Steps::ALL_IN_FULL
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
                Growth::Willow => 1.0,
                Growth::Pine => 2.0,
                Growth::Apple => 3.0,
                Growth::Birch => 4.0,
                Growth::Alder => 5.0,
                Growth::Species(species) => 6.0 + species.index() as f32,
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
                shadow(tree, ground, terrain, &mut stand);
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
                    // reaches no further than the crown's radius from the middle of the disc
                    let from_tree = (vertex_east - tree.east()).hypot(vertex_north - tree.north());
                    assert!(
                        from_tree
                            <= tree.radius() * (1.0 + SHADOW_OFFSET * std::f64::consts::SQRT_2)
                                + 1e-4
                    );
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
        shadow(&tree, 4.0, &Terrain::new(), &mut stand);
        assert!(stand
            .iter()
            .all(|vertex| (f64::from(vertex.position[2]) - 4.08).abs() < 1e-5));
    }

    #[test]
    fn what_a_tree_costs_in_triangles_is_what_the_detail_chose() {
        // the crown twice and the trunk; written down so a change of detail is seen
        assert_eq!(
            crate::tree_forms::triangles_per_tree(),
            2 * 20 * (2 * 12 - 2) + 2 * TRUNK_SIDES
        );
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
