//! The back wall: where raised rock stands behind a sand beach at the sea, it ends in a cliff at the back of
//! the beach and not in a scarp (README, "Raised rock behind a sand beach").
//!
//! It is decided for each segment of a border between a ground with a cliff and a ground with a foredune: the
//! segment is a wall where the down adds `RAISED` or more on it and a shore of the sea and of sand is within
//! `AT_THE_SEA` and square enough off it (rock beside a beach is no wall behind it). A wall is left out of the scarps (`downs.rs`), cuts the rock as a cliff (`cliff.rs`,
//! `behind_a_beach`) and holds the foredune off the beach in front of it (`foredune.rs`).

use std::collections::BTreeSet;

use crate::kinds::{rules, Land, Role, TileKind};
use crate::layout::chains::Chain;
use crate::layout::index::{segments_of, Segment, SegmentIndex};
use crate::point::{smoothstep, Point};

use super::hills::Hills;
use super::land::nearest_on;

/// How far from a shore of the sea and of sand a border is at most to be the back of a beach, in metres: a
/// beach up to four tiles deep. Farther back the dunes stand between the sea and the rock. By eye.
const AT_THE_SEA: f64 = 120.0;
/// How much the down adds on a border at least for the rock to be raised there, in metres: under the first
/// ring of raised chalk (12 m a ring) and slate (10 m), over what reaches a plain tile beside them.
const RAISED: f64 = 2.5;
/// From a wall to how far the sand has no foredune at all, and from how far it has the whole of it, in metres:
/// the crest stands 28 to 42 m from the water, so the beach under a wall is clear of it. By eye.
const CLEAR: (f64, f64) = (40.0, 80.0);
/// How far either way along a border its run is read, in metres: half a tile.
const ALONG: f64 = 15.0;
/// How square the sea must lie off a border at least for the rock to be behind the beach, as the sine of the
/// angle between the border and the way to the shore: more than 40 degrees off the border. By eye.
const SQUARE: f64 = 0.64;
/// The side of a bucket of the index, in metres.
const BUCKET: f64 = 64.0;

#[derive(Debug)]
pub(super) struct BackWalls {
    /// The walls; a segment's owner is its chain.
    index: SegmentIndex,
    /// Each chain's sand's level, which the wall stands on; 0 where the chain has no sand.
    levels: Vec<f64>,
    /// The ends of every wall segment, to the bit.
    held: BTreeSet<[u64; 4]>,
}

/// The way the border runs at `segments[place]`: the chord over `ALONG` of it either way, so that the warp's
/// wiggles do not turn it.
fn run(segments: &[Segment], place: usize) -> Point {
    let (mut first, mut last) = (place, place);
    let mut length = 0.0;
    while first > 0 && length < ALONG {
        first -= 1;
        length += segments[first].start.distance(segments[first].end);
    }
    length = 0.0;
    while last + 1 < segments.len() && length < ALONG {
        last += 1;
        length += segments[last].start.distance(segments[last].end);
    }
    segments[last].end - segments[first].start
}

/// Whether a border at `point` that runs as `run` has a sand beach at the sea before it: a shore of the sea and
/// of sand within `AT_THE_SEA`, lying square enough off the border that the rock is behind the beach and not
/// beside it.
fn faces_a_beach(beaches: &SegmentIndex, point: Point, run: Point) -> bool {
    let nearest = beaches.nearest(point, AT_THE_SEA, |_| true);
    if nearest >= AT_THE_SEA {
        return false;
    }
    let mut way = None;
    beaches.within(point, nearest, |segment| {
        if segment.distance(point) <= nearest {
            way = Some(nearest_on(segment.start, segment.end, point) - point);
        }
    });
    way.is_some_and(|way| {
        let lengths = way.distance(Point::new(0.0, 0.0)) * run.distance(Point::new(0.0, 0.0));
        (way.x * run.y - way.y * run.x).abs() >= SQUARE * lengths
    })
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

impl BackWalls {
    /// The walls of a map of `chains` with the downs of `hills`, or `None` where it has none.
    pub(super) fn new(
        chains: &[Chain],
        hills: &Hills,
        bounds: (Point, Point),
    ) -> Option<BackWalls> {
        let sea = |kind: TileKind| matches!(rules(kind).role, Role::OpenWater(bed) if bed.sea);
        let sand = |kind: TileKind| land(kind).filter(|land| land.foredune);
        let rock = |kind: TileKind| land(kind).is_some_and(|land| land.cliff.is_some());
        let beaches: Vec<Segment> = chains
            .iter()
            .enumerate()
            .filter(|(_, chain)| {
                let (first, second) = chain.grounds;
                (sea(first) && sand(second).is_some()) || (sea(second) && sand(first).is_some())
            })
            .flat_map(|(owner, chain)| segments_of(&chain.line, chain.closed, owner))
            .collect();
        if beaches.is_empty() {
            return None;
        }
        let beaches = SegmentIndex::with_buckets(bounds, beaches, BUCKET);
        let mut levels = vec![0.0; chains.len()];
        let mut walls = Vec::new();
        for (owner, chain) in chains.iter().enumerate() {
            let (first, second) = chain.grounds;
            let sand_land = match (rock(first), rock(second)) {
                (true, false) => sand(second),
                (false, true) => sand(first),
                (true, true) | (false, false) => None,
            };
            let Some(sand_land) = sand_land else {
                continue;
            };
            levels[owner] = sand_land.level;
            let segments = segments_of(&chain.line, chain.closed, owner);
            for (place, segment) in segments.iter().enumerate() {
                let middle = segment.start + (segment.end - segment.start) * 0.5;
                if hills.down(middle) >= RAISED
                    && faces_a_beach(&beaches, middle, run(&segments, place))
                {
                    walls.push(*segment);
                }
            }
        }
        if walls.is_empty() {
            return None;
        }
        Some(BackWalls {
            held: walls.iter().map(key).collect(),
            index: SegmentIndex::with_buckets(bounds, walls, BUCKET),
            levels,
        })
    }

    /// Whether `segment`, of a chain, is a wall.
    pub(super) fn holds(&self, segment: &Segment) -> bool {
        self.held.contains(&key(segment))
    }

    /// How far `point` is from the nearest wall nearer than `reach`, and the level of the sand it stands on.
    pub(super) fn nearest(&self, point: Point, reach: f64) -> Option<(f64, f64)> {
        let mut found: Option<(f64, f64)> = None;
        self.index.within(point, reach, |segment| {
            let distance = segment.distance(point);
            if distance < reach && found.is_none_or(|(nearest, _)| distance < nearest) {
                found = Some((distance, self.levels[segment.owner]));
            }
        });
        found
    }

    /// How much the sand at `point` is the beach under a wall, which has no foredune: 0 to 1.
    pub(super) fn beach(&self, point: Point) -> f64 {
        self.nearest(point, CLEAR.1).map_or(0.0, |(distance, _)| {
            1.0 - smoothstep(CLEAR.0, CLEAR.1, distance)
        })
    }

    /// Each wall, for the prints (`prints.rs`).
    pub(super) fn segments(&self) -> &[Segment] {
        self.index.segments()
    }
}
