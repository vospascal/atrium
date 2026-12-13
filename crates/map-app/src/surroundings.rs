//! What lies past the map's edge, seen from eye height: the sea goes on where the map ends in sea, and low
//! land where it ends in land, out to where a walker's sight ends. From above the map is a slab on its paper;
//! walking, the edge of the slab against the sky's haze was a line round the world (Pascal, 2026-12-13).
//!
//! Each outer side of the rim (`rim.rs`) is the near edge of one flat quad; its far edge is the side's two
//! ends carried straight out from the middle of the map to `REACH`. Carried from one point, the quads of
//! neighbouring sides share their edges and leave no gap, as long as every outer side can be seen from the
//! middle (a map whose outline is star-shaped from there, as the generator's rectangles of tiles are).
//! A side whose way out across it crosses another side faces a hole in the map or a deep bay, and has no
//! quad: from a hole the sky's haze is seen, as before.
//!
//! The near edge is just under the surface along the side, following it at every bend as the wall's top
//! does (`walls::bends`), so the slab's wall meets it under the ground; from
//! there the land comes down to 0, the sea's level and about the polders', within `FALLS_WITHIN`, and stays
//! there to the far edge. A corner where the surface is at 0 is the
//! sea's colour, any other the land's (`frame.look`, `surroundings_sea` and `surroundings_land`), so a
//! side where the shore meets the rim blends from one to the other. They are flat tones, as the drawing's
//! far fields are; the haze (`passes.wgsl`) does the rest. Pure: a function of the rim and the heights.

use crate::camera::WALK_FAR_METRES;
use crate::rim::Side;
use crate::terrain::{Terrain, WorldVertex};
use crate::walls;

/// How far past the map's middle the quads reach, beyond the furthest corner of its outline: as far as
/// a walker on the edge sees.
const REACH: f64 = WALK_FAR_METRES;

/// How far out from the rim the land comes down to the sea's level, in metres: a dune or a dike at the
/// edge falls away to the polder over this, as the land past a dune does. By eye.
const FALLS_WITHIN: f64 = 150.0;

/// How far under the surface at the rim the near edge lies, in metres: under it, so the wall stands over
/// the joint and no hair of sky shows, and too little to be seen from eye height.
const UNDER_THE_SURFACE: f64 = 0.05;

/// A corner of the rim whose surface is under this, in metres, is the sea's (as the walls take it).
const SEA_UNDER: f64 = 0.01;

/// The quads past the map's edge, for the outline `sides` over `terrain`.
pub fn triangles(
    sides: &[Side],
    terrain: &Terrain,
    land: [f32; 3],
    sea: [f32; 3],
) -> Vec<WorldVertex> {
    let Some(middle) = middle(sides) else {
        return Vec::new();
    };
    let furthest = sides
        .iter()
        .flat_map(|side| [side.from, side.to])
        .map(|corner| distance(middle, corner))
        .fold(0.0, f64::max);
    let reach = furthest + REACH;
    let colour = |colour: [f32; 3]| {
        let [red, green, blue] =
            colour.map(|channel| (channel.clamp(0.0, 1.0) * 255.0).round() as u8);
        [red, green, blue, 255]
    };
    let (land, sea) = (colour(land), colour(sea));
    let mut vertices = Vec::new();
    // a point carried out from the middle by `out` metres more, at the sea's level
    let carried = |point: (f64, f64), out: f64, colour: [u8; 4]| {
        let away = distance(middle, point).max(1e-9);
        let along = (away + out) / away;
        WorldVertex {
            position: [
                (middle.0 + (point.0 - middle.0) * along) as f32,
                (middle.1 + (point.1 - middle.1) * along) as f32,
                0.0,
            ],
            colour,
        }
    };
    for side in sides.iter().filter(|side| outer(side, sides)) {
        let point = |at: f64| {
            (
                side.from.0 + (side.to.0 - side.from.0) * at,
                side.from.1 + (side.to.1 - side.from.1) * at,
            )
        };
        // the near edge follows the surface at every bend of it along the side, as the wall does: between
        // two corners a dune can dip by metres, and a straight edge over the dip leaves a window of sky
        let near: Vec<WorldVertex> = walls::bends(side)
            .into_iter()
            .map(|at| {
                let (east, north) = point(at);
                let surface = terrain.height(east, north).unwrap_or(0.0);
                WorldVertex {
                    position: [
                        east as f32,
                        north as f32,
                        (surface - UNDER_THE_SURFACE).max(0.0) as f32,
                    ],
                    colour: if surface < SEA_UNDER { sea } else { land },
                }
            })
            .collect();
        let at =
            |vertex: &WorldVertex| (f64::from(vertex.position[0]), f64::from(vertex.position[1]));
        for pair in near.windows(2) {
            let (from, to) = (pair[0], pair[1]);
            let (fallen_from, fallen_to) = (
                carried(at(&from), FALLS_WITHIN, from.colour),
                carried(at(&to), FALLS_WITHIN, to.colour),
            );
            vertices.extend([from, fallen_from, fallen_to, from, fallen_to, to]);
        }
        // past the fall the land is flat to the far edge: one quad a side
        let (first, last) = (near[0], near[near.len() - 1]);
        let (fallen_from, fallen_to) = (
            carried(at(&first), FALLS_WITHIN, first.colour),
            carried(at(&last), FALLS_WITHIN, last.colour),
        );
        let (far_from, far_to) = (
            carried(
                at(&first),
                reach - distance(middle, at(&first)),
                first.colour,
            ),
            carried(at(&last), reach - distance(middle, at(&last)), last.colour),
        );
        vertices.extend([
            fallen_from,
            far_from,
            far_to,
            fallen_from,
            far_to,
            fallen_to,
        ]);
    }
    vertices
}

/// The middle of the outline's bounds, or `None` without one.
fn middle(sides: &[Side]) -> Option<(f64, f64)> {
    let corners = sides.iter().flat_map(|side| [side.from, side.to]);
    let (mut west, mut south, mut east, mut north) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    let mut any = false;
    for (x, y) in corners {
        any = true;
        (west, south, east, north) = (west.min(x), south.min(y), east.max(x), north.max(y));
    }
    any.then(|| ((west + east) / 2.0, (south + north) / 2.0))
}

fn distance(from: (f64, f64), to: (f64, f64)) -> f64 {
    (to.0 - from.0).hypot(to.1 - from.1)
}

/// Whether a side is on the outside of the map: the way from its middle straight out of its tile crosses no
/// other side. A side runs from one corner of its tile to the next counter-clockwise (`rim::of`), so out of
/// the tile is to its right. A side of a hole fails, as every way out from inside the map crosses its outline.
fn outer(side: &Side, sides: &[Side]) -> bool {
    let start = (
        (side.from.0 + side.to.0) / 2.0,
        (side.from.1 + side.to.1) / 2.0,
    );
    let along = (side.to.0 - side.from.0, side.to.1 - side.from.1);
    let length = along.0.hypot(along.1).max(1e-9);
    let end = (
        start.0 + along.1 / length * 1e6,
        start.1 - along.0 / length * 1e6,
    );
    !sides
        .iter()
        .filter(|other| !std::ptr::eq(*other, side))
        .any(|other| crosses(start, end, other.from, other.to))
}

/// Whether the segments `a`–`b` and `c`–`d` cross, touching at an end not counted.
fn crosses(a: (f64, f64), b: (f64, f64), c: (f64, f64), d: (f64, f64)) -> bool {
    let turn = |p: (f64, f64), q: (f64, f64), r: (f64, f64)| {
        (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0)
    };
    let (one, two) = (turn(a, b, c), turn(a, b, d));
    let (three, four) = (turn(c, d, a), turn(c, d, b));
    one * two < 0.0 && three * four < 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAND: [f32; 3] = [0.7, 0.75, 0.4];
    const SEA: [f32; 3] = [0.5, 0.65, 0.66];

    /// The outline of a square, `size` metres across, its sides running round it.
    fn square(size: f64) -> Vec<Side> {
        let corners = [(0.0, 0.0), (size, 0.0), (size, size), (0.0, size)];
        (0..4)
            .map(|at| Side {
                from: corners[at],
                to: corners[(at + 1) % 4],
            })
            .collect()
    }

    /// The distinct far corners of the quads, those more than one and a half kilometres from the origin (the
    /// outlines here are within a kilometre of it), as whole centimetres.
    fn far_corners(quads: &[WorldVertex]) -> std::collections::BTreeSet<(i64, i64)> {
        quads
            .iter()
            .filter(|vertex| {
                f64::from(vertex.position[0]).hypot(f64::from(vertex.position[1])) > 1500.0
            })
            .map(|vertex| {
                (
                    (vertex.position[0] * 100.0).round() as i64,
                    (vertex.position[1] * 100.0).round() as i64,
                )
            })
            .collect()
    }

    #[test]
    fn every_side_of_an_outline_reaches_out_past_where_a_walker_on_it_sees_and_neighbours_share_their_corners(
    ) {
        let quads = triangles(&square(100.0), &Terrain::new(), LAND, SEA);
        let far: Vec<&WorldVertex> = quads
            .iter()
            .filter(|vertex| {
                f64::from(vertex.position[0] - 50.0).hypot(f64::from(vertex.position[1] - 50.0))
                    > 1000.0
            })
            .collect();
        assert!(!far.is_empty());
        for vertex in far {
            let from_middle =
                f64::from(vertex.position[0] - 50.0).hypot(f64::from(vertex.position[1] - 50.0));
            assert!(from_middle > WALK_FAR_METRES + 50.0, "{from_middle}");
            assert_eq!(
                vertex.position[2], 0.0,
                "the far edge is at the sea's level"
            );
        }
        // four sides, four far corners: each is shared by the two sides that meet there, so there is no gap
        assert_eq!(far_corners(&quads).len(), 4);
    }

    #[test]
    fn without_ground_the_rim_is_the_seas_and_a_hole_in_the_map_adds_nothing() {
        let quads = triangles(&square(100.0), &Terrain::new(), LAND, SEA);
        let sea = [128, 166, 168, 255];
        assert!(quads.iter().all(|vertex| vertex.colour == sea));
        // a hole in the middle: its sides face inwards, and the way out of each crosses the square's
        let mut sides = square(100.0);
        let hole = [(40.0, 40.0), (60.0, 40.0), (60.0, 60.0), (40.0, 60.0)];
        sides.extend((0..4).map(|at| Side {
            from: hole[(at + 1) % 4],
            to: hole[at],
        }));
        assert_eq!(triangles(&sides, &Terrain::new(), LAND, SEA), quads);
    }

    #[test]
    fn on_the_start_map_the_near_edge_lies_on_the_surface_all_round_and_the_far_edge_closes() {
        let sides = crate::rim::of(crate::fixtures::started_map());
        let terrain = crate::fixtures::started_terrain();
        let quads = triangles(&sides, terrain, LAND, SEA);
        // every side kept: as many far corners as sides, round a closed outline
        assert_eq!(
            far_corners(&quads).len(),
            sides.len(),
            "a side without its quads leaves a gap"
        );
        // every point of the near edge is just under the surface there: a straight edge over a dip in a dune
        // between two corners floated over it, and the sky showed under it
        let mut near = 0;
        for vertex in quads.iter().filter(|vertex| vertex.position[2] > 0.0) {
            let (east, north) = (f64::from(vertex.position[0]), f64::from(vertex.position[1]));
            let surface = terrain.height(east, north).expect("on the rim");
            let below = surface - f64::from(vertex.position[2]);
            assert!(
                (below - UNDER_THE_SURFACE).abs() < 1e-3,
                "{below} m under at {east}, {north}"
            );
            near += 1;
        }
        assert!(
            near > sides.len() * 6,
            "{near} points of the near edge over the land"
        );
        // the sea's and the land's both: the start map ends in sea on one side
        let sea = [128, 166, 168, 255];
        assert!(quads.iter().any(|vertex| vertex.colour == sea));
        assert!(quads.iter().any(|vertex| vertex.colour != sea));
    }

    #[test]
    fn crossings_count_only_where_two_ways_cross() {
        assert!(crosses((0.0, 0.0), (2.0, 2.0), (0.0, 2.0), (2.0, 0.0)));
        assert!(!crosses((0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)));
        // touching at an end is not crossing
        assert!(!crosses((0.0, 0.0), (1.0, 0.0), (1.0, 0.0), (1.0, 1.0)));
    }
}
