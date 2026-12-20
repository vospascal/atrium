//! The low-water channel of a creek of the sea sheltered from the open sea (`height/low_water.rs`): a line that ends
//! in a sheltered creek keeps water down a channel through its mud to where the sea keeps water at low tide, the
//! channel's bed has no step, it stays in the creek, it is the same after an edit away from it, and a map with no
//! sheltered creek has none. Held on the bench's Cornish creek, on a sheltered lagoon deep enough to keep water in
//! its middle at low tide, and on every sketch, demo and start map (`borders::cases`).

use super::borders::{cases, Case};
use super::*;
use crate::fixtures::laid_out;
use crate::kinds::{LineFamily, TIDE_RANGE_METRES};
use crate::layout::height::TRICKLE;
use crate::layout::lines::{Flow, Origin};
use crate::parallel::in_parallel;
use crate::place::Place;

/// The Cornish creek of the map app's bench (`tidal-creek-at-low-tide-tiles`), as `tide_reaches.rs` has it: a ria
/// winding in from a narrow mouth at the south-east, a stream and a marsh's creek ending in its head, and a blind arm
/// to the south-west.
const RIA: &str = "\
he+ he+ he+ wo+ wo+ wo  wo  wo  wo  st  wo  wo+
 he+ he+ wo+ wo+ wo  wo  wo  wo  st  wo  wo+ wo+
he+ he  wo+ wo  wo  wo  wo  wo  st  wo  wo  wo+
 he  wo  wo  wo  wo  wo  wo  st  wo  wo  wo  wo+
wo  wo  wo  wo  wo  ma  ma  st  wo  wo  wo  wo
 wo  wo  se  se  ma  ma  st  wo  wo  wo  wo  wo
wo+ wo  se  se  se  se  se  se  wo  wo  wo  wo
 wo+ wo  se  se  wo  wo  se  se  se  wo  wo  wo
he+ wo+ wo  se  wo+ wo  wo  wo  se  se  se  wo
 he+ he+ wo+ wo  wo+ wo  wo+ wo+ wo  se  se  se
";

/// The same creek with eight rows of pasture to the north, the stream coming down through them: room for an edit
/// farther from the creek than anything it reads.
const RIA_INLAND: &str = "\
pa  pa  pa  pa  pa  pa  pa  pa  pa  st  pa  pa
 pa  pa  pa  pa  pa  pa  pa  pa  pa  st  pa  pa
pa  pa  pa  pa  pa  pa  pa  pa  pa  st  pa  pa
 pa  pa  pa  pa  pa  pa  pa  pa  pa  st  pa  pa
pa  pa  pa  pa  pa  pa  pa  pa  pa  st  pa  pa
 pa  pa  pa  pa  pa  pa  pa  pa  pa  st  pa  pa
pa  pa  pa  pa  pa  pa  pa  pa  pa  st  pa  pa
 pa  pa  pa  pa  pa  pa  pa  pa  pa  st  pa  pa
he+ he+ he+ wo+ wo+ wo  wo  wo  wo  st  wo  wo+
 he+ he+ wo+ wo+ wo  wo  wo  wo  st  wo  wo+ wo+
he+ he  wo+ wo  wo  wo  wo  wo  st  wo  wo  wo+
 he  wo  wo  wo  wo  wo  wo  st  wo  wo  wo  wo+
wo  wo  wo  wo  wo  ma  ma  st  wo  wo  wo  wo
 wo  wo  se  se  ma  ma  st  wo  wo  wo  wo  wo
wo+ wo  se  se  se  se  se  se  wo  wo  wo  wo
 wo+ wo  se  se  wo  wo  se  se  se  wo  wo  wo
he+ wo+ wo  se  wo+ wo  wo  wo  se  se  se  wo
 he+ he+ wo+ wo  wo+ wo  wo+ wo+ wo  se  se  se
";

/// A lagoon among woods, some 270 by 180 m, open to the sea through a channel a hex wide to the east: its middle is
/// deep enough to keep water at low tide, and a stream comes into it from the north.
const LAGOON: &str = "\
wo  wo  wo  wo  wo  wo  wo  st  wo  wo  wo  wo  wo  wo
 wo  wo  wo  wo  wo  wo  wo  st  wo  wo  wo  wo  wo  wo
wo  wo  wo  se  se  se  se  se  se  se  se  wo  wo  wo
 wo  wo  se  se  se  se  se  se  se  se  se  wo  wo  wo
wo  wo  se  se  se  se  se  se  se  se  se  wo  wo  wo
 wo  wo  se  se  se  se  se  se  se  se  se  wo  wo  wo
wo  wo  se  se  se  se  se  se  se  se  se  wo  wo  wo
 wo  wo  se  se  se  se  se  se  se  se  se  se  se  se
wo  wo  wo  se  se  se  se  se  se  se  wo  wo  wo  wo
 wo  wo  wo  wo  wo  wo  wo  wo  wo  wo  wo  wo  wo  wo
";

/// How far from a line's end its channel may hold less than half the line's trickle at low tide, in metres: where the
/// channel's sides rise to the shore at 1 in 5 (`drainage::STEEPEST_SIDE`), less than the 3 m a channel keeps off the
/// land (`low_water::KEEP_OFF`).
const HEAD: f64 = 3.0;

/// How far apart the channels are walked and their beds read, in metres.
const STEP: f64 = 0.5;

/// The steepest the bed is between two samples `STEP` apart over and round a channel: its sides at 1 in 5
/// (`drainage::STEEPEST_SIDE`) and the sea's bed under it at up to 1 in 50, with a margin for the reading between
/// the carved bed's cells of a metre. A step is many times that.
const STEEPEST: f64 = 0.3;

fn case(name: &str, map: &'static str) -> Case {
    Case {
        name: name.to_owned(),
        map: Box::leak(Box::new(TileMap::parse(map).unwrap())),
        seed: 1,
        layout: laid_out(map, 1),
    }
}

/// The channels of `layout`, each the points of its line from its head down, with half its floor's width and how
/// deep its water stands on its floor at low tide at each stretch.
fn channels(layout: &Layout) -> Vec<Vec<(Point, f64, f64)>> {
    let mut channels: Vec<Vec<(Point, f64, f64)>> = Vec::new();
    for (from, to, _, half, water) in layout.surface.low_water_stretches() {
        match channels.last_mut() {
            Some(channel) if channel.last().is_some_and(|last| last.0 == from) => {
                channel.push((to, half, water));
            }
            _ => channels.push(vec![(from, half, water), (to, half, water)]),
        }
    }
    channels
}

/// The points `STEP` apart along `channel`.
fn along(channel: &[(Point, f64, f64)]) -> Vec<(Point, f64, f64)> {
    let mut points = Vec::new();
    for pair in channel.windows(2) {
        let (from, to) = (pair[0].0, pair[1].0);
        let steps = (from.distance(to) / STEP).ceil().max(1.0) as usize;
        for step in 0..steps {
            points.push((
                from + (to - from) * (step as f64 / steps as f64),
                pair[0].1,
                pair[0].2,
            ));
        }
    }
    points.extend(channel.last().copied());
    points
}

/// How deep the water is at `point` at low tide, in metres: the bed's depth less how far the water falls there.
fn at_low_water(layout: &Layout, point: Point) -> f64 {
    let depth = -layout.surface.height(point).unwrap_or(0.0);
    depth
        - layout
            .surface
            .fall_at_most(point, depth)
            .min(TIDE_RANGE_METRES)
}

/// Whether `point` is within `reach` metres of the map's rim, looked for in eight ways.
fn near_the_rim(layout: &Layout, point: Point, reach: f64) -> bool {
    (0..8).any(|way| {
        let angle = std::f64::consts::TAU * f64::from(way) / 8.0;
        layout
            .surface
            .ground(point + Point::new(angle.cos(), angle.sin()) * reach)
            .is_none()
    })
}

/// The ends of the water lines of `layout` that the tide comes up (a stream or a marsh's creek) and that end in a
/// sheltered creek's mud: in the sea, its bed all but all mud there.
fn ends_in_a_sheltered_creek(layout: &Layout) -> Vec<Point> {
    layout
        .lines
        .iter()
        .filter(|line| {
            matches!(line.family, LineFamily::Water(_))
                && !line.closed
                && (line.origin == Origin::Creek || line.kind == TileKind::Stream)
        })
        .filter_map(|line| match line.flow? {
            Flow::Forward => line.points.last().copied(),
            Flow::Backward => line.points.first().copied(),
        })
        .filter(|end| {
            layout.surface.ground(*end) == Some(TileKind::Sea)
                && layout.surface.sea_mud(*end) >= 0.75
        })
        .collect()
}

/// Every line of `case` that ends in a sheltered creek's mud has a channel from its end, and the water stands in it
/// at low tide all the way down to where it joins another channel or comes out where the sea keeps water at low tide
/// or at the map's rim: how many points were walked, or the first that breaks the rule.
fn water_down_to_the_sea(case: &Case) -> Result<usize, String> {
    let layout = case.layout;
    let channels = channels(layout);
    for end in ends_in_a_sheltered_creek(layout) {
        if !channels.iter().any(|channel| channel[0].0 == end) {
            return Err(format!(
                "{}: no channel from the line's end at {end:?}",
                case.name
            ));
        }
    }
    let mut walked = 0;
    for (number, channel) in channels.iter().enumerate() {
        let fed = channel[0].2 > 0.0;
        for (point, _, _) in along(channel).iter().filter(|_| fed) {
            walked += 1;
            let water = at_low_water(layout, *point);
            // the first metres from the line's end, where the channel's sides rise to the shore it comes down, hold
            // a thinner film; below them at least half the line's trickle
            let least = if point.distance(channel[0].0) < HEAD {
                0.01
            } else {
                0.5 * TRICKLE
            };
            if water < least {
                return Err(format!(
                    "{}: {water:.3} m of water at low tide at {point:?} in the channel from {:?}",
                    case.name, channel[0].0
                ));
            }
        }
        let last = channel.last().expect("a channel has points").0;
        let joins = channels.iter().enumerate().any(|(other, points)| {
            other != number
                && along(points)
                    .iter()
                    .any(|(point, ..)| point.distance(last) < STEP)
        });
        let comes_out =
            at_low_water(layout, last) >= TRICKLE - 0.02 || near_the_rim(layout, last, 8.0);
        if !joins && !comes_out {
            return Err(format!(
                "{}: the channel from {:?} ends at {last:?}, in no channel, no water at low tide and not by the rim",
                case.name, channel[0].0
            ));
        }
    }
    Ok(walked)
}

/// Over and round every channel of `case`, where it shapes the sea's bed, the bed has no step, and the channel stays
/// in the sea at least half its width from its shore once it is clear of its head: how many samples were read, or
/// the first that breaks the rule.
fn no_step_and_in_the_creek(case: &Case) -> Result<usize, String> {
    let layout = case.layout;
    let height = |point: Point| layout.surface.height(point);
    let mut read = 0;
    for channel in channels(layout) {
        let head = channel[0].0;
        for (point, half, _) in along(&channel) {
            // along it and across it, each way
            for way in [Point::new(1.0, 0.0), Point::new(0.0, 1.0)] {
                for offset in -8..=8 {
                    let here = point + Point::new(way.y, way.x) * (f64::from(offset) * STEP);
                    let there = here + way * STEP;
                    // where the channel shapes the sea's bed: not a line's own banks on the land
                    let in_the_channel = |point: Point| {
                        layout.surface.ground(point) == Some(TileKind::Sea)
                            && layout.surface.in_a_low_water_channel(point)
                    };
                    if !in_the_channel(here) && !in_the_channel(there) {
                        continue;
                    }
                    let (Some(this), Some(next)) = (height(here), height(there)) else {
                        continue;
                    };
                    read += 1;
                    if (this - next).abs() > STEEPEST {
                        return Err(format!(
                            "{}: the bed steps {:.3} m between {here:?} and the sample {STEP} m on",
                            case.name,
                            (this - next).abs()
                        ));
                    }
                }
            }
            // clear of its head, which is where a line comes down to the shore
            if point.distance(head) < 10.0 {
                continue;
            }
            if layout.surface.ground(point) != Some(TileKind::Sea) {
                return Err(format!(
                    "{}: the channel leaves the sea at {point:?}",
                    case.name
                ));
            }
            let from_land = layout.surface.depth(point, TileKind::Sea);
            if from_land < half {
                return Err(format!(
                    "{}: the channel's floor at {point:?} is {from_land:.2} m from the shore, half its width {half:.2}",
                    case.name
                ));
            }
        }
    }
    Ok(read)
}

#[test]
fn a_line_that_ends_in_a_sheltered_creek_keeps_water_down_its_channel_to_the_sea_at_low_tide() {
    let mut walked = 0;
    for checked in in_parallel(cases(), water_down_to_the_sea) {
        walked += checked.unwrap_or_else(|failure| panic!("{failure}"));
    }
    for (name, map) in [("the ria", RIA), ("the lagoon", LAGOON)] {
        let case = case(name, map);
        // the stream, and on the ria the marsh's creek, end in the creek's mud
        let ends = ends_in_a_sheltered_creek(case.layout);
        assert!(
            !ends.is_empty(),
            "{name}: no line ends in a sheltered creek"
        );
        walked += water_down_to_the_sea(&case).unwrap_or_else(|failure| panic!("{failure}"));
    }
    assert!(walked > 500, "only {walked} points were walked");
    // the lagoon's channel comes out in its own water, which is below low water in its middle, and not at the rim
    let lagoon = laid_out(LAGOON, 1);
    let last = channels(lagoon)[0].last().expect("a channel has points").0;
    assert!(
        at_low_water(lagoon, last) >= TRICKLE - 0.02 && !near_the_rim(lagoon, last, 50.0),
        "the lagoon's channel ends at {last:?}"
    );
}

#[test]
fn a_sheltered_creek_s_channel_bed_has_no_step_and_stays_in_the_creek() {
    let mut read = 0;
    for checked in in_parallel(cases(), no_step_and_in_the_creek) {
        read += checked.unwrap_or_else(|failure| panic!("{failure}"));
    }
    for (name, map) in [("the ria", RIA), ("the lagoon", LAGOON)] {
        read += no_step_and_in_the_creek(&case(name, map))
            .unwrap_or_else(|failure| panic!("{failure}"));
    }
    assert!(read > 10_000, "only {read} samples were read");
}

#[test]
fn the_bench_creek_s_channel_is_a_few_metres_wide_and_winds_and_a_map_with_no_sheltered_creek_has_none(
) {
    // the photographs of the Helford's creeks at low water: one narrow winding channel a few metres wide
    let ria = laid_out(RIA, 1);
    let stretches = ria.surface.low_water_stretches();
    let widest = stretches
        .iter()
        .map(|stretch| 2.0 * stretch.3)
        .fold(0.0, f64::max);
    assert!(
        (2.0..=6.0).contains(&widest),
        "{widest} m across its floor at the widest"
    );
    // and it winds: its line is longer than the way from its head to where it comes out
    let channel = channels(ria)
        .into_iter()
        .max_by(|one, other| one.len().cmp(&other.len()))
        .expect("the ria has a channel");
    let length: f64 = channel
        .windows(2)
        .map(|pair| pair[0].0.distance(pair[1].0))
        .sum();
    let straight = channel[0].0.distance(channel[channel.len() - 1].0);
    assert!(
        length > 1.05 * straight,
        "{length:.0} m long, {straight:.0} m straight"
    );
    // a map whose sea has no sheltered shore has no such channel
    for case in cases() {
        let (low, high) = case.layout.bounds;
        let sheltered = case
            .layout
            .surface
            .distance_to_sheltered_shore((low + high) * 0.5, 1e6)
            < 1e6;
        assert!(
            sheltered || case.layout.surface.low_water_stretches().is_empty(),
            "{}: a creek's channel with no sheltered shore",
            case.name
        );
    }
}

#[test]
fn a_sheltered_creek_s_channel_is_the_same_after_an_edit_away_from_it_and_follows_one_to_its_line()
{
    let map = TileMap::parse(RIA_INLAND).unwrap();
    let before = Layout::new(&map, 1);
    // a tile at the far north-west, some 200 m from the creek and the stream
    let away = Layout::new(&map.painted(Place::new(0, 0), TileKind::Wood), 1);
    assert_eq!(
        format!("{:?}", before.surface.low_water_stretches()),
        format!("{:?}", away.surface.low_water_stretches())
    );
    // the stream's last tile above the creek made wood: the stream ends there, and its channel goes
    let cut = Layout::new(&map.painted(Place::new(13, 6), TileKind::Wood), 1);
    assert_ne!(
        format!("{:?}", before.surface.low_water_stretches()),
        format!("{:?}", cut.surface.low_water_stretches())
    );
}
