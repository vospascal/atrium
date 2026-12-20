//! The foot of a cliff follows the shore's plan: wide in a bay, the kind's own width along a straight shore,
//! none at a point.
//!
//! A chalk shore had one foot everywhere, 4 m of beach under the face. On the chalk coast the beach is "missing at
//! headlands" and "collects in bays at cut-off valley mouths" (GCR28, `docs/chalk-coast-figures.md` section 6):
//! at the South Foreland and Beachy Head the sea reaches the face at high tide, in a bay a strip of shingle stays
//! dry (`docs/coast-look-references.md` section 3; the cove from above and Old Harry Rocks in section 6a). So the
//! foot's width is a rule of the shore's shape.
//!
//! *How far a place lies back in a bay against how far it stands out* is measured as the share of water in a
//! disc of `AROUND` metres round it: a half on a straight shore, less where the land wraps round the place (a bay's
//! head), more where the water does (a point). Beyond the map's rim the ground goes on as it is at the rim: left
//! out, the land behind a bay's head two rows from the rim was half missing and the head read as straight. It is
//! measured on the map's own grounds (`Locator`) at stations
//! every `STATION` metres along each shore of a kind with a cliff, and read between them, so it moves smoothly
//! along the shore; the disc is wider than a hex, so the zigzag of a shore of hexes is a straight shore. The share
//! gives the width (`width`), and the width the face's place (`Feet::face_distance`): the face begins where the
//! distance to a shore point, less that point's foot, is least. That is a smallest of continuous functions of the
//! point, so the face's foot line has no step where the nearest shore point changes, however the width changes
//! along the shore.
//!
//! What it reads: the chains of the sea's shores of kinds with a cliff and the grounds within `AROUND` of them,
//! both of which the prints note (`prints.rs`: the edges, and every segment of the feet with its widths over all
//! it reaches), and no more than `AROUND` plus a face's reach from where it is read, which is under `REACH`.

use crate::kinds::{rules, Cliff, Land, Role, TileKind};
use crate::layout::chains::Chain;
use crate::layout::index::{Segment, SegmentIndex};
use crate::point::{smoothstep, Point};

use super::blocks;
use super::cliff::distance_to;
use super::locate::Locator;

/// The radius of the disc round a point of the shore whose share of water says how far it lies back or stands
/// out, in metres: two tiles, wider than the zigzag of a shore of hexes (a side is 17 m) and as wide as the
/// smallest bay the person can paint, a sea hex set into the land. By eye.
const AROUND: f64 = 60.0;

/// How many rings and how many ways round the disc is sampled at: the rings at equal areas, so each sample stands
/// for as much of the disc.
const RINGS: usize = 8;
const WAYS: usize = 32;

/// How far inside the map's bounds a sample beyond them is read, in metres.
const RIM_IN: f64 = 0.5;

/// How far apart the stations along a shore are where the share is measured, in metres; between them it is read
/// along the shore.
const STATION: f64 = 6.0;

/// The share of water at which a shore lies back in a bay wholly, and from which it is a straight shore; and the
/// share from which it begins to stand out, and at which it is a point wholly. A straight shore of hexes measures
/// 0.48 to 0.52 (its zigzag), the head of a bay three tiles wide and deep 0.38 to 0.44, a sea hex set into the
/// land 0.2 to 0.3, a tile standing out into the sea 0.75 to 0.85 at its tip. By eye from those.
const BAY: f64 = 0.4;
const STRAIGHT_FROM: f64 = 0.46;
const STRAIGHT_TO: f64 = 0.54;
const POINT: f64 = 0.66;

/// The width of the foot of a cliff with the figures `cliff` at a point of the shore whose share of water is
/// `share`: `bay_foot` in a bay, `foot` along a straight shore, none at a point, and smoothly between.
pub(super) fn width(cliff: Cliff, share: f64) -> f64 {
    let into_bay = smoothstep(STRAIGHT_FROM, BAY, share);
    let out_to_point = smoothstep(STRAIGHT_TO, POINT, share);
    cliff.foot + (cliff.bay_foot - cliff.foot) * into_bay - cliff.foot * out_to_point
}

/// Whether a ground of `kind` has a cliff, and its land and its cliff's figures.
fn cliff_of(kind: TileKind) -> Option<(Land, Cliff)> {
    match rules(kind).role {
        Role::Ground(land) => land.cliff.map(|cliff| (land, cliff)),
        Role::OpenWater(_) | Role::Pool(_) | Role::Line(_) => None,
    }
}

/// Whether a ground is the sea.
fn is_sea(kind: TileKind) -> bool {
    matches!(rules(kind).role, Role::OpenWater(bed) if bed.sea)
}

/// Whether a cliff's foot is not the same width everywhere: it has a foot, and so none at a point.
fn varies(cliff: Cliff) -> bool {
    cliff.foot > 0.0 || cliff.bay_foot > 0.0
}

/// The feet of the cliffs of a map: every segment of a sea's shore of a kind with a cliff, with the width of the
/// foot at its two ends.
#[derive(Debug)]
pub(super) struct Feet {
    /// The segments; a segment's owner is its place in `widths`.
    index: SegmentIndex,
    widths: Vec<[f64; 2]>,
    /// The widest foot of all.
    widest: f64,
    /// How far from a shore a foot may move the face, in metres: to the top of the highest cliff of the map's
    /// kinds with the widest foot, and the widest foot again, as far as `face_distance` looks.
    reach: f64,
    /// The shores of the grounds with fallen blocks, with the foot's width along each (`blocks.rs`). Here because
    /// the shore's feet are read once, and a ground with blocks has a foot (chalk): a map with none has no feet.
    block_shores: Vec<blocks::Shore>,
}

impl Feet {
    /// The feet of a map of `chains` whose grounds `locator` finds, inside `bounds`; `None` when no kind with a
    /// cliff on it has a foot that varies (a map with no chalk), so such a map is as it was.
    pub(super) fn new(chains: &[Chain], locator: &Locator, bounds: (Point, Point)) -> Option<Feet> {
        let shore_of = |chain: &Chain| -> Option<(Land, Cliff)> {
            let (first, second) = chain.grounds;
            if is_sea(first) {
                cliff_of(second)
            } else if is_sea(second) {
                cliff_of(first)
            } else {
                None
            }
        };
        if !chains
            .iter()
            .filter_map(shore_of)
            .any(|(_, cliff)| varies(cliff))
        {
            return None;
        }
        // beyond the map's rim the ground goes on as it is at the rim
        let (low, high) = bounds;
        let inside = |point: Point| {
            Point::new(
                point.x.clamp(low.x + RIM_IN, high.x - RIM_IN),
                point.y.clamp(low.y + RIM_IN, high.y - RIM_IN),
            )
        };
        let is_water = |point: Point| {
            locator
                .ground(inside(point))
                .map(|kind| matches!(rules(kind).role, Role::OpenWater(_)))
        };
        let (mut segments, mut widths) = (Vec::new(), Vec::new());
        let mut block_shores = Vec::new();
        for chain in chains {
            let Some((_, cliff)) = shore_of(chain) else {
                continue;
            };
            let points = closed_round(&chain.line, chain.closed);
            let along = shares_along(&points, &is_water);
            for (pair, shares) in points.windows(2).zip(along.windows(2)) {
                segments.push(Segment {
                    start: pair[0],
                    end: pair[1],
                    owner: widths.len(),
                });
                widths.push([width(cliff, shares[0]), width(cliff, shares[1])]);
            }
            if let Some(figures) = cliff.blocks {
                // the sea is on the first side or on the second: the land is on the other
                let land_on_the_left = is_sea(chain.grounds.1);
                let feet = along.iter().map(|share| width(cliff, *share)).collect();
                block_shores.push(blocks::Shore::new(points, feet, land_on_the_left, *figures));
            }
        }
        let widest = widths.iter().flatten().copied().fold(0.0, f64::max);
        let reach = chains
            .iter()
            .filter_map(shore_of)
            .map(|(land, cliff)| {
                let top = land.level
                    + land.roughness
                    + land.downs.map_or(0.0, |downs| downs.highest)
                    + cliff.brow;
                distance_to(
                    Cliff {
                        foot: widest,
                        ..cliff
                    },
                    top,
                ) + widest
            })
            .fold(0.0, f64::max);
        Some(Feet {
            index: SegmentIndex::new(bounds, segments),
            widths,
            widest,
            reach,
            block_shores,
        })
    }

    /// The shores of the grounds with fallen blocks.
    pub(super) fn block_shores(&self) -> &[blocks::Shore] {
        &self.block_shores
    }

    /// The widest foot of the map, in metres.
    pub(super) fn widest(&self) -> f64 {
        self.widest
    }

    /// Each segment of a foot with the widths at its ends and how far from it they may move the face, for the
    /// prints.
    pub(super) fn each(&self, mut visit: impl FnMut(&Segment, [f64; 2], f64)) {
        for segment in self.index.segments() {
            visit(segment, self.widths[segment.owner], self.reach);
        }
    }

    /// How far `point` is from the line the faces begin at, in metres, where the nearest shore of a cliff is
    /// `distance` away: the least, over the shores' points, of the distance to the point less the width of its
    /// foot; under 0 on a foot. `None` where every foot within reach is `foot` wide, the kind's own width along a
    /// straight shore, so the face is where it was.
    pub(super) fn face_distance(&self, point: Point, distance: f64, foot: f64) -> Option<f64> {
        let mut least = f64::INFINITY;
        let mut all_the_same = true;
        // a shore point farther than this stands its foot farther off than the nearest shore point does
        self.index.within(point, distance + self.widest, |segment| {
            let [start, end] = self.widths[segment.owner];
            all_the_same &= start == foot && end == foot;
            least = least.min(least_less_width(segment, start, end, point));
        });
        (!all_the_same).then_some(least)
    }
}

/// The points of a chain's line, the first again at the end if it is closed.
fn closed_round(line: &[Point], closed: bool) -> Vec<Point> {
    let mut points = line.to_vec();
    if closed && points.len() > 2 {
        points.push(points[0]);
    }
    points
}

/// The share of water round each of `points`, a line along a shore: measured at stations `STATION` metres apart
/// along it (and at its two ends) and read between them by the distance along.
fn shares_along(points: &[Point], is_water: &dyn Fn(Point) -> Option<bool>) -> Vec<f64> {
    let mut lengths = vec![0.0];
    for pair in points.windows(2) {
        lengths.push(lengths[lengths.len() - 1] + pair[0].distance(pair[1]));
    }
    let total = lengths[lengths.len() - 1];
    let count = ((total / STATION).ceil() as usize).max(1);
    let at = |length: f64| -> Point {
        let index = lengths
            .partition_point(|reached| *reached < length)
            .clamp(1, points.len() - 1);
        let (from, to) = (lengths[index - 1], lengths[index]);
        let share = if to > from {
            (length - from) / (to - from)
        } else {
            0.0
        };
        points[index - 1] + (points[index] - points[index - 1]) * share
    };
    let stations: Vec<f64> = (0..=count)
        .map(|station| share_of_water(at(total * station as f64 / count as f64), is_water))
        .collect();
    lengths
        .iter()
        .map(|length| {
            let place = length / total.max(1e-9) * count as f64;
            let below = (place.floor() as usize).min(count - 1);
            let fraction = place - below as f64;
            stations[below] + (stations[below + 1] - stations[below]) * fraction
        })
        .collect()
}

/// The share of water in the disc of `AROUND` metres round `centre`, sampled at equal areas; a sample no ground
/// is found at (between the hexes of a ragged rim) is not counted.
fn share_of_water(centre: Point, is_water: &dyn Fn(Point) -> Option<bool>) -> f64 {
    let (mut water, mut counted) = (0usize, 0usize);
    for ring in 0..RINGS {
        let radius = AROUND * ((ring as f64 + 0.5) / RINGS as f64).sqrt();
        for way in 0..WAYS {
            let turn = std::f64::consts::TAU * (way as f64 + 0.5 * (ring % 2) as f64) / WAYS as f64;
            if let Some(wet) = is_water(centre + Point::new(turn.cos(), turn.sin()) * radius) {
                counted += 1;
                water += usize::from(wet);
            }
        }
    }
    if counted == 0 {
        0.5
    } else {
        water as f64 / counted as f64
    }
}

/// The least, along `segment`, of the distance to `point` less the width of the foot there, which goes from
/// `start` at its start to `end` at its end. The distance less a width that changes evenly along is convex along
/// the segment, so its least is where its slope is 0, or at an end.
fn least_less_width(segment: &Segment, start: f64, end: f64, point: Point) -> f64 {
    let along = segment.end - segment.start;
    let length = along.length();
    if length < 1e-9 {
        return point.distance(segment.start) - start.max(end);
    }
    let change = end - start;
    let at =
        |share: f64| (segment.start + along * share).distance(point) - (start + change * share);
    if change >= length {
        return at(1.0);
    }
    if change <= -length {
        return at(0.0);
    }
    let unit = along * (1.0 / length);
    let off = point - segment.start;
    let foot_along = (off.x * unit.x + off.y * unit.y) / length;
    let away = (off.x * unit.y - off.y * unit.x).abs();
    let moved = change * away / (length * (length * length - change * change).sqrt());
    at((foot_along + moved).clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chalk() -> Cliff {
        cliff_of(TileKind::Chalk).expect("chalk has a cliff").1
    }

    #[test]
    fn the_foot_is_the_bay_s_in_a_bay_the_kind_s_on_a_straight_shore_and_none_at_a_point() {
        let cliff = chalk();
        assert_eq!(width(cliff, 0.1), cliff.bay_foot);
        assert_eq!(width(cliff, BAY), cliff.bay_foot);
        assert_eq!(width(cliff, 0.5), cliff.foot);
        assert_eq!(width(cliff, POINT), 0.0);
        assert_eq!(width(cliff, 0.9), 0.0);
        // never wider than a bay's nor under nothing, and never steps
        let mut before = width(cliff, 0.0);
        for step in 1..=1000 {
            let now = width(cliff, f64::from(step) / 1000.0);
            assert!((0.0..=cliff.bay_foot).contains(&now));
            assert!((now - before).abs() < 0.3, "{step}: {before} to {now}");
            before = now;
        }
    }

    #[test]
    fn the_least_of_a_distance_less_a_width_along_a_segment_is_found_wherever_it_is() {
        let segment = Segment {
            start: Point::new(0.0, 0.0),
            end: Point::new(40.0, 0.0),
            owner: 0,
        };
        for (start, end) in [
            (4.0, 4.0),
            (0.0, 15.0),
            (15.0, 0.0),
            (4.0, 60.0),
            (2.0, 2.5),
        ] {
            for point in [
                Point::new(10.0, 8.0),
                Point::new(-5.0, 3.0),
                Point::new(45.0, 20.0),
                Point::new(20.0, 0.0),
                Point::new(30.0, -12.0),
            ] {
                let brute = (0..=40_000)
                    .map(|step| {
                        let share = f64::from(step) / 40_000.0;
                        Point::new(40.0 * share, 0.0).distance(point)
                            - (start + (end - start) * share)
                    })
                    .fold(f64::INFINITY, f64::min);
                let found = least_less_width(&segment, start, end, point);
                assert!(
                    (found - brute).abs() < 1e-3,
                    "{start} {end} {point:?}: {found} against {brute}"
                );
            }
        }
    }
}
