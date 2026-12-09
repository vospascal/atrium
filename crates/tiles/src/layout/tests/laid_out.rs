//! Laid-out borders: a field of one or two tiles is a patch and not a polygon
//! (in another field, or on a shore), and the stretches of a fence run through
//! the nodes it ends on.
//!
//! A border between two fields runs in straight stretches (`chains/straight.rs`).
//! Three things looked wrong in the drawings: a lone tile of one field in another
//! came out a hexagon with the tile's exact shape, a fence that ended on a
//! hex corner ended with a short hook onto its stretch, and one that came too
//! near a ditch or a pond went back to the zigzag of the doors.

use super::borders::{cases, patch_of};
use super::*;
use crate::api::hex_at;
use crate::fixtures::in_parallel;
use crate::hex::Hex;
use crate::layout::chains::Drawn;
use crate::meet::is_laid_out;

/// How far a point may be off the chord of a stretch and the stretch still be
/// straight, in metres: a turn of under 5 degrees in 10 m, which the eye does
/// not see. The warp wobbles every border by metres, so a grown border is
/// never straighter than this for long.
const STRAIGHT: f64 = 0.1;
/// How far each way along a border the two chords of a corner reach, in metres.
const CORNER_REACH: f64 = 3.0;
/// The sharpest corner a patch grown from a lone tile may have, in degrees: the
/// turn between the chord 3 m before a point and the chord 3 m after it. The
/// hexagon of a laid-out lone tile turns 60 at each corner; the six patches
/// measured turn 20 to 24. With the whole warp they turned 34 to 50: the warp
/// is the wobble of a shore, and the fence round a lone field takes a third of
/// it (`chains::settle::FIELD_WOBBLE`).
const SHARPEST_PATCH_CORNER: f64 = 30.0;
/// The longest straight stretch a patch grown from a lone tile may have, in
/// metres. The six patches measured have 6 to 10; the sides of the hexagon
/// are 17.
const LONGEST_PATCH_STRETCH: f64 = 10.0;
/// The sharpest corner a patch grown from two tiles may have, in degrees: well
/// under the 60 of a hexagon's. The six measured turn 20 to 30, and with the
/// whole warp they turned 31 to 56.
const SHARPEST_PAIR_CORNER: f64 = 35.0;
/// The longest straight stretch a patch grown from two tiles may have, in
/// metres: it is an oval whose two long sides are nearly straight. The twelve
/// measured have 8 to 16; the sides of the octagon laid out are over 29.
const LONGEST_PAIR_STRETCH: f64 = 20.0;
/// A chain longer than this has a first and a last stretch worth looking at, in metres.
const LONG: f64 = 60.0;
/// The shortest first or last stretch of a laid-out chain that is long, in metres.
const SHORTEST_END_STRETCH: f64 = 20.0;

/// The length of `points`, a ring when `closed`.
fn length(points: &[Point], closed: bool) -> f64 {
    let open: f64 = points
        .windows(2)
        .map(|pair| pair[0].distance(pair[1]))
        .sum();
    if closed {
        open + points[points.len() - 1].distance(points[0])
    } else {
        open
    }
}

/// How long the longest stretch of the ring `points` is that is straight to
/// within `STRAIGHT`: the longest chord that every point between its ends is
/// within `STRAIGHT` of.
fn longest_straight(points: &[Point]) -> f64 {
    let count = points.len();
    let at = |index: usize| points[index % count];
    let mut longest = 0.0_f64;
    for first in 0..count {
        let mut last = first + 1;
        while last < first + count {
            let straight = (first + 1..last)
                .all(|between| at(between).distance_to_segment(at(first), at(last)) <= STRAIGHT);
            if !straight {
                break;
            }
            longest = longest.max(at(first).distance(at(last)));
            last += 1;
        }
    }
    longest
}

/// The point `along` metres from the start of the ring `points`, wrapping.
fn on_ring(points: &[Point], along: f64) -> Point {
    let mut remaining = along.rem_euclid(length(points, true));
    for index in 0..points.len() {
        let (from, to) = (points[index], points[(index + 1) % points.len()]);
        let step = from.distance(to);
        if remaining <= step {
            return from + (to - from) * (remaining / step.max(1e-12));
        }
        remaining -= step;
    }
    points[0]
}

/// The sharpest turn of the ring `points`, in degrees, measured at every point
/// between the chords `CORNER_REACH` before and after it.
fn sharpest_corner(points: &[Point]) -> f64 {
    let mut along = 0.0;
    let mut sharpest = 0.0_f64;
    for index in 0..points.len() {
        let here = points[index];
        let before = on_ring(points, along - CORNER_REACH);
        let after = on_ring(points, along + CORNER_REACH);
        let (incoming, outgoing) = (here - before, after - here);
        let cosine = (incoming.x * outgoing.x + incoming.y * outgoing.y)
            / (incoming.length() * outgoing.length()).max(1e-12);
        sharpest = sharpest.max(cosine.clamp(-1.0, 1.0).acos().to_degrees());
        along += here.distance(points[(index + 1) % points.len()]);
    }
    sharpest
}

/// A map of ten by ten pasture hexes with the crop field `tiles` in it.
fn crop_in_pasture(tiles: &[Hex]) -> TileMap {
    patch_of(10, 10, |q, r| {
        if tiles.contains(&Hex::new(q, r)) {
            TileKind::Crop
        } else {
            TileKind::Pasture
        }
    })
}

/// The layouts of the crop field `tiles` in pasture at the seeds 1 to 6, made at the same time.
fn patches(tiles: &[Hex]) -> Vec<(u64, Layout)> {
    let map = crop_in_pasture(tiles);
    let seeds: Vec<u64> = (1..=6).collect();
    seeds
        .iter()
        .copied()
        .zip(in_parallel(&seeds, |seed| Layout::new(&map, *seed)))
        .collect()
}

/// The one closed chain of a map with one island in it.
fn the_island(layout: &Layout) -> &Chain {
    let islands: Vec<&Chain> = layout
        .chains
        .iter()
        .filter(|chain| chain.closed && chain.border.is_some())
        .collect();
    assert_eq!(islands.len(), 1, "{} islands", islands.len());
    islands[0]
}

/// The field is a rounded patch: grown, with no straight stretch longer than
/// `longest_stretch` and no corner sharper than `SHARPEST_PATCH_CORNER`.
fn assert_is_a_patch(tiles: &[Hex], longest_stretch: f64, sharpest_corner_allowed: f64) {
    for (seed, layout) in patches(tiles) {
        let island = the_island(&layout);
        assert!(is_laid_out(island.grounds.0, island.grounds.1));
        assert_eq!(island.drawn, None, "seed {seed}: laid out");
        let stretch = longest_straight(&island.line);
        let corner = sharpest_corner(&island.line);
        assert!(
            stretch <= longest_stretch,
            "seed {seed}: a straight stretch of {stretch:.1} m"
        );
        assert!(
            corner <= sharpest_corner_allowed,
            "seed {seed}: a corner of {corner:.1} degrees"
        );
    }
}

#[test]
fn a_lone_crop_tile_in_pasture_is_a_rounded_patch_with_no_straight_stretch_or_corner() {
    assert_is_a_patch(
        &[hex_at(4, 4)],
        LONGEST_PATCH_STRETCH,
        SHARPEST_PATCH_CORNER,
    );
}

#[test]
fn two_crop_tiles_in_pasture_are_a_rounded_patch_too() {
    let first = hex_at(4, 4);
    assert_is_a_patch(
        &[first, first.neighbour(0)],
        LONGEST_PAIR_STRETCH,
        SHARPEST_PAIR_CORNER,
    );
}

/// A lake of seven tiles in pasture, ten by ten, with hay on `hay`.
fn hay_by_a_lake(hay: &[Hex]) -> TileMap {
    let centre = hex_at(4, 4);
    patch_of(10, 10, |q, r| {
        let hex = Hex::new(q, r);
        if hex == centre || centre.neighbours().contains(&hex) {
            TileKind::Lake
        } else if hay.contains(&hex) {
            TileKind::Hay
        } else {
            TileKind::Pasture
        }
    })
}

/// The chains of `layout` with hay on one side and pasture on the other.
fn hay_fences(layout: &Layout) -> Vec<&Chain> {
    layout
        .chains
        .iter()
        .filter(|chain| {
            matches!(
                chain.grounds,
                (TileKind::Hay, TileKind::Pasture) | (TileKind::Pasture, TileKind::Hay)
            )
        })
        .collect()
}

#[test]
fn a_lone_hay_tile_on_a_lake_shore_is_a_rounded_lobe_and_not_a_spike() {
    // The six tiles of the second ring that touch two lake tiles each: laid
    // out, each was a triangle with its point away from the water, and six of
    // them round a lake were a star (the start maps' smaller peat lake).
    let centre = hex_at(4, 4);
    let around: Vec<Hex> = (0..6)
        .map(|direction| centre.neighbour(direction).neighbour((direction + 1) % 6))
        .collect();
    let map = hay_by_a_lake(&around);
    for seed in 1..=3 {
        let layout = Layout::new(&map, seed);
        let fences = hay_fences(&layout);
        assert_eq!(fences.len(), 6, "seed {seed}");
        for fence in fences {
            assert!(is_laid_out(fence.grounds.0, fence.grounds.1));
            assert_eq!(fence.drawn, None, "seed {seed}: laid out");
            assert!(!fence.closed);
            // Laid out, its two sides were straight for 30 m and more each.
            let stretch = longest_straight_of_open(&fence.line);
            assert!(
                stretch <= LONGEST_PAIR_STRETCH,
                "seed {seed}: a straight stretch of {stretch:.1} m"
            );
        }
    }
}

/// `longest_straight` for a chain that is not a ring: no chord joins its ends.
fn longest_straight_of_open(points: &[Point]) -> f64 {
    let mut longest = 0.0_f64;
    for first in 0..points.len() {
        for last in first + 1..points.len() {
            let straight = (first + 1..last).all(|between| {
                points[between].distance_to_segment(points[first], points[last]) <= STRAIGHT
            });
            if !straight {
                break;
            }
            longest = longest.max(points[first].distance(points[last]));
        }
    }
    longest
}

#[test]
fn a_ring_of_hay_round_a_lake_is_laid_out_where_it_meets_the_pasture() {
    // All twelve tiles of the second ring: one patch of twelve tiles, and its
    // outer side is a fence in straight stretches.
    let centre = hex_at(4, 4);
    let ring: Vec<Hex> = crate::hex::spiral(19)
        .into_iter()
        .skip(7)
        .map(|offset| Hex::new(centre.q + offset.q, centre.r + offset.r))
        .collect();
    assert_eq!(ring.len(), 12);
    let layout = Layout::new(&hay_by_a_lake(&ring), 1);
    let fences = hay_fences(&layout);
    assert_eq!(fences.len(), 1);
    assert!(fences[0].drawn.is_some(), "grown");
}

#[test]
fn what_a_laid_out_hexagon_would_be_is_over_the_limits_the_patch_is_held_to() {
    // The check bites: the lone tile as it was laid out, the hexagon through
    // the six corners of the tile, is over both limits.
    let corners: Vec<Point> = hex_at(4, 4).corner_points().to_vec();
    assert!(longest_straight(&corners) > LONGEST_PATCH_STRETCH);
    assert!(sharpest_corner(&corners) > SHARPEST_PATCH_CORNER);
}

#[test]
fn a_block_of_seven_crop_tiles_in_pasture_still_has_straight_sides() {
    let centre = hex_at(4, 4);
    let mut block = vec![centre];
    block.extend(centre.neighbours());
    for (seed, layout) in patches(&block) {
        let island = the_island(&layout);
        assert_eq!(island.drawn, Some(Drawn::Straight), "seed {seed}");
        let stretch = longest_straight(&island.line);
        assert!(
            stretch >= 30.0,
            "seed {seed}: the longest side is {stretch:.1} m"
        );
    }
}

#[test]
fn three_crop_tiles_in_pasture_are_the_smallest_block_that_is_laid_out() {
    let centre = hex_at(4, 4);
    let three = [centre, centre.neighbour(0), centre.neighbour(1)];
    for (seed, layout) in patches(&three) {
        let island = the_island(&layout);
        assert!(island.drawn.is_some(), "seed {seed}: grown");
    }
}

#[test]
fn a_long_laid_out_chain_runs_through_its_nodes_with_no_short_step_and_none_is_drawn_door_to_door()
{
    let (mut long, mut straight, mut cornered, mut doors) = (0, 0, 0, 0);
    for case in cases() {
        for chain in &case.layout.chains {
            let Some(drawn) = chain.drawn else { continue };
            if chain.closed || length(&chain.line, false) <= LONG {
                continue;
            }
            long += 1;
            // The nodes are where they were, however the chain is drawn.
            assert_eq!(chain.line[0], chain.control[0], "{}", case.name);
            assert_eq!(chain.line.last(), chain.control.last(), "{}", case.name);
            match drawn {
                Drawn::Straight => straight += 1,
                Drawn::Cornered => cornered += 1,
                Drawn::Doors => {
                    doors += 1;
                    continue;
                }
            }
            let first = chain.line[0].distance(chain.line[1]);
            let last = chain.line[chain.line.len() - 1].distance(chain.line[chain.line.len() - 2]);
            assert!(
                first >= SHORTEST_END_STRETCH && last >= SHORTEST_END_STRETCH,
                "{}: a chain of {:.0} m has end stretches of {first:.1} and {last:.1} m",
                case.name,
                length(&chain.line, false)
            );
        }
    }
    // Nearly every chain is straight through its nodes. The few that were not
    // (a fence that crosses a ditch at a door, a pond close to the stretch) have
    // one corner added (see the README); none was drawn door to door, which shows
    // the grid as a zigzag, over these maps.
    assert!(long > 80, "only {long} long laid-out chains");
    assert!(
        straight * 100 >= long * 90,
        "{straight} of {long} are straight ({cornered} cornered)"
    );
    assert!(
        (1..=long / 10).contains(&cornered),
        "{cornered} of {long} are cornered"
    );
    assert_eq!(doors, 0, "{doors} of {long} are door to door");
}

#[test]
fn a_laid_out_chain_between_two_nodes_with_no_corner_between_them_is_exactly_two_points() {
    let mut straight_ones = 0;
    for case in cases() {
        for chain in &case.layout.chains {
            if chain.closed || chain.drawn != Some(Drawn::Straight) {
                continue;
            }
            let (first, last) = (chain.control[0], *chain.control.last().unwrap());
            // No corner: every door the chain passes is on the line between its ends.
            let no_corner = chain
                .control
                .iter()
                .all(|door| door.distance_to_segment(first, last) <= 0.05);
            if !no_corner {
                continue;
            }
            straight_ones += 1;
            assert_eq!(chain.line, vec![first, last], "{}", case.name);
        }
    }
    assert!(straight_ones >= 10, "only {straight_ones} such chains");
}
