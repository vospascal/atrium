//! The back wall: where raised rock stands behind a sand beach at the sea, it ends in a cliff at the back of
//! the beach and not in a scarp (README, "Raised rock behind a sand beach").
//!
//! It is decided for each stretch of a border between a ground with a cliff and a ground with a foredune: the
//! stretch is a wall where the down adds `RAISED` or more on it and a shore of the sea and of sand is within
//! `AT_THE_SEA`, whichever way it faces, so a sea cliff turns the corner and runs on behind the beach. A wall's
//! border is first moved in and out (`cut`), then left out of the scarps (`downs.rs`); it cuts the rock as a
//! cliff (`cliff.rs`, `behind_a_beach`), holds the foredune off the beach in front of it (`foredune.rs`), lets the
//! rock's wander run to it (`land.rs`) and has what has fallen off it at its foot.

use std::collections::BTreeSet;

use crate::kinds::{rules, Blocks, Land, Role, TileKind};
use crate::layout::chains::Chain;
use crate::layout::index::{segments_of, Segment, SegmentIndex};
use crate::point::{smoothstep, Point};
use crate::random::value_noise;

use super::hills::Hills;
use super::{blocks, reefs};

/// How far from a shore of the sea and of sand a border is at most to be the back of a beach, in metres: a
/// beach up to four tiles deep. Farther back the dunes stand between the sea and the rock. By eye.
const AT_THE_SEA: f64 = 120.0;
/// How much the down adds on a border at least for the rock to be raised there, in metres: under the first
/// ring of raised chalk (12 m a ring) and slate (10 m), over what reaches a plain tile beside them.
const RAISED: f64 = 2.5;
/// From a wall to how far the sand has no foredune at all, and from how far it has the whole of it, in metres:
/// the crest stands 28 to 42 m from the water, so the beach under a wall is clear of it. By eye.
const CLEAR: (f64, f64) = (40.0, 80.0);
/// The shortest wall, in metres. By eye.
const SHORTEST: f64 = 24.0;
/// How far apart the points of a wall's border are before it is moved, in metres.
const STEP: f64 = 3.0;
/// How far the border of a wall moves in and out, and how long its buttresses and bays are, in metres: two
/// sizes, together gentle enough that the line never folds over itself. By eye.
const SWINGS: [(f64, f64); 2] = [(9.0, 32.0), (3.0, 13.0)];
/// Over how many points either way the movement comes in where a wall begins, and over how many metres from a
/// chain's end, so that the ends stay where the other chains meet them.
const EASE_POINTS: usize = 4;
const FROM_AN_END: f64 = 14.0;
/// How far out from a wall the ground is its rock, in metres: more than a sample of the mesh.
const TOE: f64 = 1.5;
/// How far out from a wall its cobbles lie, in metres, over what length of wall a patch of them runs, and the
/// noise over which there is one: a thin line in places. By eye.
const COBBLES: f64 = 4.0;
const COBBLE_PATCH: f64 = 22.0;
const COBBLES_FROM: f64 = 0.1;
/// Fallen blocks under a wall: a heap about every 45 m under a face of 20 m, closer than under a sea cliff
/// (`kinds::Blocks`), where the sea takes the small ones away. By eye.
const HEAPS_APART: f64 = 45.0;
const HEAPS_UNDER: f64 = 20.0;
/// Boulders gathered under a wall of a rock with reefs (slate): how far out, one place every so many metres,
/// the length of a gathering and the noise over which there is one, and their radius and height. By eye.
const BOULDERS: f64 = 7.0;
const BOULDERS_APART: f64 = 7.0;
const GATHERING: f64 = 22.0;
const GATHERED_FROM: f64 = 0.0;
const BOULDER_RADIUS: (f64, f64) = (2.6, 4.0);
const BOULDER_TOP: (f64, f64) = (1.4, 2.6);

const SALT_EAST: u64 = 0x6261_636b_0001;
const SALT_NORTH: u64 = 0x6261_636b_0002;
const SALT_COBBLES: u64 = 0x6261_636b_0003;
const SALT_GATHERED: u64 = 0x6261_636b_0004;
const SALT_BOULDER: u64 = 0x6261_636b_0005;
/// The side of a bucket of the index, in metres.
const BUCKET: f64 = 64.0;

#[derive(Debug)]
pub(crate) struct BackWalls {
    /// The walls; a segment's owner is its chain.
    index: SegmentIndex,
    /// What each chain's walls are made of; `None` for a chain with no rock beside sand.
    sides: Vec<Option<Side>>,
    /// The ends of every wall segment, to the bit.
    held: BTreeSet<[u64; 4]>,
    /// The walls with fallen blocks, as shores for `blocks.rs`.
    fallen: Vec<blocks::Shore>,
}

/// The two sides of a chain with rock beside sand.
#[derive(Debug, Clone, Copy)]
struct Side {
    /// The sand's level, which the wall stands on.
    level: f64,
    kind: TileKind,
    rock: Land,
    rock_on_the_left: bool,
}

/// The ends of a segment, to the bit.
fn key(segment: &Segment) -> [u64; 4] {
    [
        segment.start.x.to_bits(),
        segment.start.y.to_bits(),
        segment.end.x.to_bits(),
        segment.end.y.to_bits(),
    ]
}

fn land(kind: TileKind) -> Option<Land> {
    match rules(kind).role {
        Role::Ground(land) => Some(land),
        Role::OpenWater(_) | Role::Pool(_) | Role::Line(_) => None,
    }
}

fn side((first, second): (TileKind, TileKind)) -> Option<Side> {
    let rock = |kind| land(kind).filter(|land| land.cliff.is_some());
    let sand = |kind| land(kind).filter(|land| land.foredune);
    let (kind, rock, sand, rock_on_the_left) =
        match (rock(first), sand(second), sand(first), rock(second)) {
            (Some(rock), Some(sand), _, _) => (first, rock, sand, true),
            (_, _, Some(sand), Some(rock)) => (second, rock, sand, false),
            _ => return None,
        };
    Some(Side {
        level: sand.level,
        kind,
        rock,
        rock_on_the_left,
    })
}

/// The points of `line` with no two neighbours farther apart than `STEP`, the first again at the end of a ring.
fn fine(line: &[Point], closed: bool) -> Vec<Point> {
    let mut points = vec![line[0]];
    let back = closed.then_some(line[0]);
    for next in line[1..].iter().copied().chain(back) {
        let last = points[points.len() - 1];
        let steps = (last.distance(next) / STEP).ceil().max(1.0) as usize;
        points.extend((1..=steps).map(|step| last + (next - last) * (step as f64 / steps as f64)));
    }
    points
}

/// How far the place `point` of a wall's border is moved, a smooth field of the world and the seed, as the warp
/// is: a line moved by it cannot cross itself.
fn swing(seed: u64, point: Point) -> Point {
    SWINGS
        .iter()
        .fold(Point::new(0.0, 0.0), |sum, &(reach, length)| {
            let at = |salt| value_noise(seed, point.x / length, point.y / length, salt);
            sum + Point::new(at(SALT_EAST), at(SALT_NORTH)) * reach
        })
}

/// `points` of a wall or partly a wall, moved in and out where `walled` says each stretch between them is one.
fn moved(seed: u64, points: &[Point], closed: bool, walled: &[bool]) -> Vec<Point> {
    let mut along = vec![0.0];
    for pair in points.windows(2) {
        along.push(along[along.len() - 1] + pair[0].distance(pair[1]));
    }
    let length = along[along.len() - 1];
    points
        .iter()
        .enumerate()
        .map(|(index, &point)| {
            let low = index.saturating_sub(EASE_POINTS);
            let high = (index + EASE_POINTS).min(walled.len());
            let share = walled[low..high].iter().filter(|walled| **walled).count() as f64
                / (high - low).max(1) as f64;
            let ends = if closed {
                1.0
            } else {
                smoothstep(0.0, FROM_AN_END, along[index].min(length - along[index]))
            };
            point + swing(seed, point) * (share * ends)
        })
        .collect()
}

impl BackWalls {
    /// The walls of a map of `chains` with the downs of `hills`, or `None` where it has none. The border of each
    /// chain that has one is moved in and out first: the rock and the sand both follow it, so this comes before
    /// anything is made of the chains.
    pub(crate) fn cut(
        chains: &mut [Chain],
        hills: &Hills,
        seed: u64,
        bounds: (Point, Point),
    ) -> Option<BackWalls> {
        let sea = |kind: TileKind| matches!(rules(kind).role, Role::OpenWater(bed) if bed.sea);
        let sand = |kind: TileKind| land(kind).is_some_and(|land| land.foredune);
        let beaches: Vec<Segment> = chains
            .iter()
            .enumerate()
            .filter(|(_, chain)| {
                let (first, second) = chain.grounds;
                (sea(first) && sand(second)) || (sea(second) && sand(first))
            })
            .flat_map(|(owner, chain)| segments_of(&chain.line, chain.closed, owner))
            .collect();
        if beaches.is_empty() {
            return None;
        }
        let beaches = SegmentIndex::with_buckets(bounds, beaches, BUCKET);
        let mut sides = vec![None; chains.len()];
        let mut walls = Vec::new();
        let mut fallen = Vec::new();
        for (owner, chain) in chains.iter_mut().enumerate() {
            let Some(side) = side(chain.grounds) else {
                continue;
            };
            if chain.line.len() < 2 {
                continue;
            }
            let mut points = fine(&chain.line, chain.closed);
            let mut walled: Vec<bool> = points
                .windows(2)
                .map(|pair| {
                    let middle = pair[0] + (pair[1] - pair[0]) * 0.5;
                    hills.down(middle) >= RAISED
                        && beaches.nearest(middle, AT_THE_SEA, |_| true) < AT_THE_SEA
                })
                .collect();
            leave_the_short(&points, &mut walled);
            if !walled.contains(&true) {
                continue;
            }
            points = moved(seed, &points, chain.closed, &walled);
            sides[owner] = Some(side);
            let mut run: Vec<Point> = Vec::new();
            for (pair, &wall) in points.windows(2).zip(&walled) {
                if wall {
                    if run.is_empty() {
                        run.push(pair[0]);
                    }
                    run.push(pair[1]);
                    walls.push(Segment {
                        start: pair[0],
                        end: pair[1],
                        owner,
                    });
                } else {
                    shore_of(&mut run, side, &mut fallen);
                }
            }
            shore_of(&mut run, side, &mut fallen);
            if chain.closed {
                points.pop();
            }
            chain.line = points;
        }
        if walls.is_empty() {
            return None;
        }
        Some(BackWalls {
            held: walls.iter().map(key).collect(),
            index: SegmentIndex::with_buckets(bounds, walls, BUCKET),
            sides,
            fallen,
        })
    }

    /// Whether `segment`, of a chain, is a wall.
    pub(super) fn holds(&self, segment: &Segment) -> bool {
        self.held.contains(&key(segment))
    }

    /// How far `point` is from the nearest wall nearer than `reach`, and the level of the sand it stands on.
    pub(super) fn nearest(&self, point: Point, reach: f64) -> Option<(f64, f64)> {
        self.nearest_side(point, reach)
            .map(|(distance, side)| (distance, side.level))
    }

    fn nearest_side(&self, point: Point, reach: f64) -> Option<(f64, Side)> {
        let mut found: Option<(f64, Side)> = None;
        self.index.within(point, reach, |segment| {
            let distance = segment.distance(point);
            if distance < reach && found.is_none_or(|(nearest, _)| distance < nearest) {
                found = self.sides[segment.owner].map(|side| (distance, side));
            }
        });
        found
    }

    /// The kind of rock of the wall whose foot, or whose boulder, `point`, on the sand, is at. The mesh's triangles
    /// up a wall or a boulder from a sample of the sand are drawn by that sample, so without this they stand in
    /// teeth of sand: the samples round them are rock too.
    pub(super) fn at_the_foot(&self, seed: u64, point: Point) -> Option<TileKind> {
        if let Some((_, side)) = self.nearest_side(point, TOE) {
            return Some(side.kind);
        }
        let on_a_boulder = [(0.0, 0.0), (1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)]
            .iter()
            .any(|&(east, north)| self.boulder(seed, point + Point::new(east, north)) > 0.2);
        if on_a_boulder {
            self.nearest_side(point, BOULDERS + TOE)
                .map(|(_, side)| side.kind)
        } else {
            None
        }
    }

    /// How much the sand at `point` is the beach under a wall, which has no foredune: 0 to 1.
    pub(super) fn beach(&self, point: Point) -> f64 {
        self.nearest(point, CLEAR.1).map_or(0.0, |(distance, _)| {
            1.0 - smoothstep(CLEAR.0, CLEAR.1, distance)
        })
    }

    /// How much of the sand at `point` is cobbles lying against a wall with no reefs (chalk's flints and
    /// rubble), in patches, 0 to 1.
    pub(super) fn cobbles(&self, seed: u64, point: Point) -> f64 {
        let patch = value_noise(
            seed,
            point.x / COBBLE_PATCH,
            point.y / COBBLE_PATCH,
            SALT_COBBLES,
        );
        if patch <= COBBLES_FROM {
            return 0.0;
        }
        match self.nearest_side(point, COBBLES) {
            Some((distance, side))
                if side.rock.cliff.is_some_and(|cliff| cliff.reefs.is_none()) =>
            {
                smoothstep(COBBLES_FROM, COBBLES_FROM + 0.2, patch)
                    * (1.0 - smoothstep(0.6 * COBBLES, COBBLES, distance))
            }
            _ => 0.0,
        }
    }

    /// Whether the box from `low` to `high` may hold cobbles.
    pub(super) fn reaches(&self, low: Point, high: Point) -> bool {
        let middle = (low + high) * 0.5;
        let reach = (high - low).length() * 0.5 + COBBLES;
        self.index.nearest(middle, reach, |_| true) < reach
    }

    /// How high a boulder stands on the sand at `point` under a wall of a rock with reefs, in metres over the
    /// sand: a few, larger than a cove's, gathered against the wall and nowhere else.
    pub(super) fn boulder(&self, seed: u64, point: Point) -> f64 {
        let gathered = value_noise(
            seed,
            point.x / GATHERING,
            point.y / GATHERING,
            SALT_GATHERED,
        );
        if gathered <= GATHERED_FROM {
            return 0.0;
        }
        match self.nearest_side(point, BOULDERS) {
            Some((distance, side))
                if side.rock.cliff.is_some_and(|cliff| cliff.reefs.is_some()) =>
            {
                reefs::hump(
                    seed,
                    SALT_BOULDER,
                    (point.x, point.y),
                    BOULDERS_APART,
                    1.0 - 0.5 * distance / BOULDERS,
                    BOULDER_RADIUS,
                    BOULDER_TOP,
                    0.0,
                )
            }
            _ => 0.0,
        }
    }

    /// The walls with fallen blocks, each as a shore (`blocks.rs`).
    pub(super) fn fallen(&self) -> &[blocks::Shore] {
        &self.fallen
    }

    /// Each wall, for the prints (`prints.rs`).
    pub(super) fn segments(&self) -> &[Segment] {
        self.index.segments()
    }
}

/// Takes the walls shorter than `SHORTEST` out of `walled`, which says of each stretch between `points` whether it
/// is one: a few metres of bare rock read as a fault, so it stays a slope.
fn leave_the_short(points: &[Point], walled: &mut [bool]) {
    let mut start = 0;
    while start < walled.len() {
        let end = start
            + walled[start..]
                .iter()
                .take_while(|wall| **wall == walled[start])
                .count();
        let length: f64 = points[start..=end]
            .windows(2)
            .map(|pair| pair[0].distance(pair[1]))
            .sum();
        if walled[start] && length < SHORTEST {
            walled[start..end].fill(false);
        }
        start = end;
    }
}

/// Makes a shore of `run`, a wall's stretch, if its rock sheds blocks, and empties it.
fn shore_of(run: &mut Vec<Point>, side: Side, fallen: &mut Vec<blocks::Shore>) {
    let points = std::mem::take(run);
    let Some(figures) = side.rock.cliff.and_then(|cliff| cliff.blocks) else {
        return;
    };
    if points.len() >= 2 {
        let widths = vec![0.0; points.len()];
        let figures = Blocks {
            spacing: HEAPS_APART,
            face: HEAPS_UNDER,
            ..*figures
        };
        fallen.push(blocks::Shore::new(
            points,
            widths,
            side.rock_on_the_left,
            figures,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wall_of_a_few_metres_stays_a_slope() {
        let points: Vec<Point> = (0..=20)
            .map(|step| Point::new(f64::from(step) * 3.0, 0.0))
            .collect();
        // 9 m of wall, 6 m of none, 30 m of wall
        let mut walled: Vec<bool> = (0..20).map(|at| at < 3 || (5..15).contains(&at)).collect();
        leave_the_short(&points, &mut walled);
        let expected: Vec<bool> = (0..20).map(|at| (5..15).contains(&at)).collect();
        assert_eq!(walled, expected);
    }
}
