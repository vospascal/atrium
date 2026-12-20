//! Where the tide reaches the land, and where the sea's salt water does.
//!
//! The tide and the salt are two things. The tide rises and falls a long way up a river whose water is fresh:
//! the Dutch tidal rivers are lined with reed and willow, and common reed grows up the Fal. What keeps reed and
//! alders away, makes a marsh a salt marsh and lets an oak wood come down to the water is the sea's water.
//!
//! The tide: a shore is tidal where the tide falls at least `TIDAL_FROM` of its range there
//! (`bed::Mouth::tide_share`), every shore of the sea and a river's up from its mouth until the tide's share is
//! under that, stretch by stretch. It runs up a water line (a stream, a marsh's creek) from where it ends in tidal
//! water, as up a river: its share of the tide's fall there, less the farther up along a smoothstep, to none
//! `bed::TIDE_REACH` metres from that end (`line_share`). As the tide falls the line's water falls with it, down
//! to `TRICKLE` over the floor of its channel, and its banks lie bare (`water.rs`, `Water::fall_at_most`).
//!
//! The salt: a shore of the sea is salt (`salt_shores`); a river's is not, as the sea's share of its water is
//! under a half from the border of its mouth up (the bed's and the map app's mix of the two waters across a
//! mouth, `bed.rs`, `MOUTH_BLEND_METRES`). Up a line salt water comes from where it ends in the sea or on a salt
//! shore, as the tide does, and it is salt as far as that share is `SALT_FROM` or more (`line_salt_share`). What
//! follows from it, each a rule of its own elsewhere:
//! - a marsh on a salt shore is a salt marsh (`salt_marsh`): salt meadow and no reed, with mud below it, as a
//!   slufter's meadow is (`slufter.rs`), but with none of the sea's sand;
//! - a chain on a salt shore has no border of alders (`svg/layers.rs`), and no reed grows within a metre of it
//!   nor up a line as far as it is salt (`scatter/reeds.rs`);
//! - where a salt shore is sheltered from the open sea (`shelter.rs`), as a ria's creeks are, a wood comes down to
//!   the high-water line and its crowns hang over the water (`scatter/trees.rs`), near it is a low oak wood
//!   (`species.rs`), a strand of shale and shingle lies between the trees and the water (`Surface::strand`), and
//!   the bed the tide uncovers is mud (`Surface::sea_mud`). On an open coast the waves and the salt wind keep a wood
//!   back behind its beach or its cliff, and work the bed to sand.

use crate::kinds::{rules, Role, TileKind};
use crate::layout::chains::Chain;
use crate::layout::index::{segments_of, Segment, SegmentIndex};
use crate::layout::lines::{Line, Origin};
use crate::layout::regions::Region;
use crate::point::Point;

use super::arrivals::Arrival;
use super::bed::{tide_share_up, TIDE_REACH};
use super::locate::Locator;
use super::shelter;
use super::ChainField;

/// The least share of the tide's range that falls at a shore for it to be tidal: 0.1 m of the 1.4 m range.
/// By eye: the tide's share up a river (`bed::TIDE_REACH`) is itself by eye, and this only keeps the last
/// centimetres of its fade from making a shore 240 m up the river salt.
pub(crate) const TIDAL_FROM: f64 = 0.07;

/// How deep a water line's water stands over the floor of its channel when the tide is out, in metres: a
/// trickle down the middle of the mud. By eye: a tidal creek at low water drains to a thin stream in its bed.
pub(crate) const TRICKLE: f64 = 0.1;

/// How near the end of a water line is to another line for it to run into it, in metres.
const JOINS: f64 = 3.0;

/// The share of the sea's salt water up a line from where it ends in the sea at or over which the line is salt: a
/// half, "mostly the sea's", as the map app's mix of the two waters across a mouth says of a sample.
pub(crate) const SALT_FROM: f64 = 0.5;

/// How far a strand of shale, shingle and weed reaches up from the high-water line of a sheltered salt shore with
/// a wood on it, and down it, in metres, and over how much its edges fade (`Surface::strand`). By eye from the
/// photographs of the Helford's creeks (`docs/coast-look-references.md`, section 10): a strand a few metres wide
/// between the first trunks and the mud; the row of the wood's first trunks stands from one to about three metres up
/// from the line (`scatter/trees.rs`), so the strand fades out under it into the wood's floor.
pub(super) const STRAND_UP: f64 = 2.0;
pub(super) const STRAND_DOWN: f64 = 3.0;
pub(super) const STRAND_EDGE: f64 = 1.0;

/// How far out from a sheltered stretch of the sea's shore its bed is mud, in metres, fading over the last half
/// (`Surface::sea_mud`). By eye: a ria's creeks are a few hundred metres across.
pub(super) const MUD_REACH: f64 = 300.0;
/// Over how far either side of where a sheltered and an exposed stretch of the sea's shore are as near the sea's
/// bed turns from mud to sand, in metres (`Surface::sea_mud`). By eye: a ria's mud gives way to the sand of its
/// mouth over a few tens of metres.
pub(super) const MUD_BLEND: f64 = 30.0;

/// How far apart along a salt shore its shelter is asked, in metres: each stretch takes the nearest asking's.
const SHELTER_EVERY: f64 = 10.0;

/// How far off a salt shore its shelter is asked, into the water, in metres.
const ASKED_OFF: f64 = 2.0;

/// The tidal shores, the salt shores and the salt marshes of a surface.
#[derive(Debug)]
pub(super) struct Tidal {
    /// The stretches of the shores of the sea, each owned by its chain.
    pub(super) salt_shores: SegmentIndex,
    /// The stretches of them sheltered from the open sea (`shelter.rs`), and the rest.
    pub(super) sheltered_shores: SegmentIndex,
    pub(super) exposed_shores: SegmentIndex,
    /// The sheltered stretches with a wood on their land side.
    pub(super) wooded_shores: SegmentIndex,
    /// For each chain, a print of which of its stretches are sheltered: 0 for a chain with none.
    pub(super) sheltered_prints: Vec<u64>,
    /// For each region, whether it is a salt marsh: a ground that grows tidal creeks (a marsh) on a salt
    /// shore. A slufter is one too, and is answered by its zwin.
    pub(super) salt: Vec<bool>,
    /// The box round each salt marsh.
    pub(super) salt_boxes: Vec<(Point, Point)>,
    /// Where a water line ends in tidal water, and the share of the tide's range that falls there.
    pub(super) line_ends: Vec<(Point, f64)>,
    /// Where a water line ends in the sea's water, and the share of the sea's water there.
    pub(super) salt_ends: Vec<(Point, f64)>,
}

impl Tidal {
    /// The tidal and the salt shores among `chains`, of which `chain_field` says which are shores of open water
    /// that land lies across and the tide its mouth sends up a river, and the regions that are salt marshes.
    pub(super) fn new(
        regions: &[Region],
        chains: &[Chain],
        chain_field: &ChainField,
        locator: &Locator,
        arrivals: &[Arrival],
        lines: &[Line],
        bounds: (Point, Point),
    ) -> Tidal {
        let land_shore = |chain: usize| chain_field.is_land_shore(chain);
        let mouth = chain_field.mouth.as_ref();
        let sea = |ground: TileKind| matches!(rules(ground).role, Role::OpenWater(bed) if bed.sea);
        let sea_shore = |chain: usize| sea(chains[chain].grounds.0) || sea(chains[chain].grounds.1);
        let open_water = |ground: TileKind| matches!(rules(ground).role, Role::OpenWater(_));
        // the share of the tide's range that falls at `point` on the shore numbered `number`: up a river by how far
        // it is from the river's border with the sea, asked of the border's own segments, a hundred or so, which
        // is twenty times quicker than the index's rings out to `TIDE_REACH` for each of the shores' segments
        let borders: &[Segment] = mouth.map_or(&[], |mouth| mouth.borders.segments());
        let (low, high) = borders.iter().fold(
            (
                Point::new(f64::INFINITY, f64::INFINITY),
                Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
            ),
            |(low, high), segment| {
                (
                    Point::new(
                        low.x.min(segment.start.x.min(segment.end.x)),
                        low.y.min(segment.start.y.min(segment.end.y)),
                    ),
                    Point::new(
                        high.x.max(segment.start.x.max(segment.end.x)),
                        high.y.max(segment.start.y.max(segment.end.y)),
                    ),
                )
            },
        );
        let tide_at = |number: usize, point: Point| {
            if !land_shore(number) || borders.is_empty() && !sea_shore(number) {
                return 0.0;
            }
            if sea_shore(number) {
                return 1.0;
            }
            let outside = Point::new(
                (low.x - point.x).max(point.x - high.x).max(0.0),
                (low.y - point.y).max(point.y - high.y).max(0.0),
            );
            if outside.length() >= TIDE_REACH {
                return 0.0;
            }
            tide_share_up(
                borders
                    .iter()
                    .map(|segment| segment.distance(point))
                    .fold(TIDE_REACH, f64::min),
            )
        };
        // the stretches of the shores the tide reaches, segment by segment: up a river a shore is tidal only as far
        // as the tide comes up it
        let tidal_segments: Vec<Segment> = chains
            .iter()
            .enumerate()
            .filter(|(number, _)| land_shore(*number))
            .flat_map(|(number, chain)| segments_of(&chain.line, chain.closed, number))
            .filter(|segment| {
                tide_at(segment.owner, (segment.start + segment.end) * 0.5) >= TIDAL_FROM
            })
            .collect();
        let tidal_shores = SegmentIndex::new(bounds, tidal_segments);
        // the shores of the sea, and how sheltered each stretch is: asked every `SHELTER_EVERY` metres along a chain,
        // `ASKED_OFF` metres into the water
        let water = |point: Point| locator.ground(point).map(open_water);
        let mut salt_segments = Vec::new();
        let mut sheltered = Vec::new();
        let mut sheltered_prints = vec![0_u64; chains.len()];
        for (number, chain) in chains.iter().enumerate() {
            if !(land_shore(number) && sea_shore(number)) {
                continue;
            }
            let segments = segments_of(&chain.line, chain.closed, number);
            let mut along = 0.0;
            let mut asked: Option<(f64, bool)> = None;
            let mut print = 0xcbf2_9ce4_8422_2325_u64;
            for (index, segment) in segments.iter().enumerate() {
                let length = segment.start.distance(segment.end);
                let middle = (segment.start + segment.end) * 0.5;
                if asked.is_none_or(|(at, _)| along + 0.5 * length - at >= SHELTER_EVERY)
                    && length > 0.0
                {
                    let side = Point::new(
                        -(segment.end.y - segment.start.y) / length,
                        (segment.end.x - segment.start.x) / length,
                    );
                    let facing = if water(middle + side * ASKED_OFF) == Some(true) {
                        side
                    } else {
                        side * -1.0
                    };
                    let openness = shelter::openness(middle + facing * ASKED_OFF, facing, &water);
                    asked = Some((along + 0.5 * length, openness < shelter::SHELTERED_BELOW));
                }
                along += length;
                let is_sheltered = asked.is_some_and(|(_, sheltered)| sheltered);
                sheltered.push(is_sheltered);
                if is_sheltered {
                    print = (print ^ index as u64).wrapping_mul(0x0000_0100_0000_01b3);
                }
                salt_segments.push(*segment);
            }
            if print != 0xcbf2_9ce4_8422_2325 {
                sheltered_prints[number] = print;
            }
        }
        let pick = |keep: &dyn Fn(usize) -> bool| -> Vec<Segment> {
            salt_segments
                .iter()
                .enumerate()
                .filter(|(index, _)| keep(*index))
                .map(|(_, segment)| *segment)
                .collect()
        };
        let wooded = |chain: usize| {
            chains[chain].grounds.0 == TileKind::Wood || chains[chain].grounds.1 == TileKind::Wood
        };
        let sheltered_shores = SegmentIndex::new(bounds, pick(&|index| sheltered[index]));
        let exposed_shores = SegmentIndex::new(bounds, pick(&|index| !sheltered[index]));
        let wooded_shores = SegmentIndex::new(
            bounds,
            pick(&|index| sheltered[index] && wooded(salt_segments[index].owner)),
        );
        // a marsh is salt when a salt stretch has it on one side: asked a metre to each side of its middle
        let mut salt = vec![false; regions.len()];
        let grows_creeks = |ground: TileKind| rules(ground).creeks.is_some();
        for segment in &salt_segments {
            let grounds = chains[segment.owner].grounds;
            let length = segment.start.distance(segment.end);
            if !(grows_creeks(grounds.0) || grows_creeks(grounds.1)) || length == 0.0 {
                continue;
            }
            let (from, to) = (segment.start, segment.end);
            let middle = (from + to) * 0.5;
            let side = Point::new(-(to.y - from.y) / length, (to.x - from.x) / length);
            for point in [middle + side, middle - side] {
                let marsh = locator.ground(point).is_some_and(grows_creeks);
                if let Some(region) = locator.region(point).filter(|_| marsh) {
                    salt[region] = true;
                }
            }
        }
        let salt_boxes = regions
            .iter()
            .zip(&salt)
            .filter(|(_, salt)| **salt)
            .map(|(region, _)| {
                region.rings.iter().flatten().fold(
                    (
                        Point::new(f64::INFINITY, f64::INFINITY),
                        Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
                    ),
                    |(low, high), point| {
                        (
                            Point::new(low.x.min(point.x), low.y.min(point.y)),
                            Point::new(high.x.max(point.x), high.y.max(point.y)),
                        )
                    },
                )
            })
            .collect();
        let salt_shores = SegmentIndex::new(bounds, salt_segments);
        // where the water lines end: in open water, with its tide and its salt there
        let ends_in_water: Vec<(Point, f64, f64)> = arrivals
            .iter()
            .filter(|arrival| arrival.in_open_water)
            .map(|arrival| {
                let end = arrival.end();
                match locator.ground(end).map(|ground| rules(ground).role) {
                    Some(Role::OpenWater(bed)) if bed.sea => (end, 1.0, 1.0),
                    Some(Role::OpenWater(_)) => (
                        end,
                        mouth.map_or(0.0, |mouth| mouth.tide_share(end, false)),
                        0.0,
                    ),
                    _ => (end, 0.0, 0.0),
                }
            })
            .collect();
        // or on a shore and not in its water (a marsh's creek at its mouth, the door of the shore), with the tide
        // and the salt of the water across that shore
        let tide_lines: Vec<&Line> = lines
            .iter()
            .filter(|line| takes_the_tide(line) && !line.closed && line.points.len() >= 2)
            .collect();
        let mut ends_on_shores = Vec::new();
        for line in &tide_lines {
            for end in [line.points[0], line.points[line.points.len() - 1]] {
                if ends_in_water.iter().any(|(at, _, _)| *at == end) {
                    continue;
                }
                let mut tide: f64 = 0.0;
                tidal_shores.within(end, JOINS, |segment| {
                    if segment.distance(end) <= JOINS {
                        tide = tide.max(if sea_shore(segment.owner) {
                            1.0
                        } else {
                            mouth.map_or(0.0, |mouth| mouth.tide_share(end, false))
                        });
                    }
                });
                let salt = if salt_shores.clear_by(end, JOINS) {
                    0.0
                } else {
                    1.0
                };
                ends_on_shores.push((end, tide, salt));
            }
        }
        let first = |of: &dyn Fn(&(Point, f64, f64)) -> f64, from: f64| -> Vec<(Point, f64)> {
            ends_in_water
                .iter()
                .chain(&ends_on_shores)
                .map(|end| (end.0, of(end)))
                .filter(|(_, share)| *share >= from)
                .collect()
        };
        let line_ends = up_the_forks(first(&|end| end.1, TIDAL_FROM), &tide_lines, TIDAL_FROM);
        let salt_ends = up_the_forks(first(&|end| end.2, SALT_FROM), &tide_lines, SALT_FROM);
        Tidal {
            salt_shores,
            sheltered_shores,
            exposed_shores,
            wooded_shores,
            sheltered_prints,
            salt,
            salt_boxes,
            line_ends,
            salt_ends,
        }
    }

    /// How much of the tide's fall reaches `point` on the water line whose points are `line`: from where it
    /// ends in tidal water, less the farther from that end, along a smoothstep, to none `TIDE_REACH` metres
    /// from it. The distance is straight, not along the line: a creek winds little over that.
    pub(super) fn line_share(&self, line: &[Point], point: Point) -> f64 {
        share_up(&self.line_ends, line, point)
    }

    /// How much of the water at `point` on the water line whose points are `line` is the sea's, the same way
    /// from where it ends in the sea's water.
    pub(super) fn line_salt(&self, line: &[Point], point: Point) -> f64 {
        share_up(&self.salt_ends, line, point)
    }
}

/// The ends of `starts` and, up a line of `lines` that ends on one of them (a side creek at its fork), from that
/// line's share there, as long as it is `from` or more: a round for each fork up from the water, as many as there
/// are lines at the most.
fn up_the_forks(mut ends: Vec<(Point, f64)>, lines: &[&Line], from: f64) -> Vec<(Point, f64)> {
    for _ in 0..lines.len() {
        let mut found = Vec::new();
        for line in lines {
            for end in [line.points[0], line.points[line.points.len() - 1]] {
                if ends.iter().any(|(at, _)| *at == end) {
                    continue;
                }
                let share = lines
                    .iter()
                    .filter(|other| !std::ptr::eq(**other, *line))
                    .filter(|other| end.distance_to_line(&other.points, false) <= JOINS)
                    .map(|other| share_up(&ends, &other.points, end))
                    .fold(0.0, f64::max);
                if share >= from {
                    found.push((end, share));
                }
            }
        }
        if found.is_empty() {
            break;
        }
        ends.extend(found);
    }
    ends
}

/// Whether the tide runs up `line` from where it ends in tidal water: a stream and a marsh's creek, which are
/// open to it, and not a ditch or a canal, which are dug to drain or to carry and meet tidal water through a
/// sluice or a lock that keeps the tide out (as every polder's ditches and the North Holland Canal at Den Helder).
pub(super) fn takes_the_tide(line: &Line) -> bool {
    line.origin == Origin::Creek || line.kind == TileKind::Stream
}

/// How much of the tide's fall reaches `point` on the water line whose points are `line`, of `line_ends`, where
/// lines end in tidal water with their share there (`Tidal::line_share`).
fn share_up(line_ends: &[(Point, f64)], line: &[Point], point: Point) -> f64 {
    let ends = [line.first(), line.last()];
    line_ends
        .iter()
        .filter(|(end, _)| ends.contains(&Some(end)))
        .map(|(end, share)| share * tide_share_up(end.distance(point)))
        .fold(0.0, f64::max)
}
