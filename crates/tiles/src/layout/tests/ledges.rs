//! Slipped ground: chalk lowered at the sea stands as a landslip coast, a sea cliff and grassy ledges under the high
//! cliff (`layout/height/ledges.rs`). Each test is of a class: every line square to the shore, every width of strip, every
//! height of the ground behind it.

use super::*;
use crate::kinds::rules;
use crate::layout::lifts;
use crate::lift::Lift;
use crate::place::Place;

/// How far apart the lines square to the shore are, in metres.
const LINE_APART: f64 = 10.0;
/// How far apart the samples along a line are, in metres.
const STEP: f64 = 1.0;
/// How far the ground may fall inland over slipped ground, in metres: the tread's own rise is 1 in 20 and nothing
/// of the down's wander falls faster.
const MOST_FALL: f64 = 0.3;
/// How much steeper than the figure the ground may be behind the sea cliff, for the rounding of a sample's step.
const SLOPE_TOLERANCE: f64 = 0.03;
/// How far from the shore the sea cliff is over, in metres: its 8 m at the figure's slope on a foot of 4 m end at 6 m.
const SEA_CLIFF_ENDS: f64 = 12.0;

/// A coast facing the sea to the north, 21 tiles wide: three rows of sea, `strip` rows of lowered chalk, `raised` rows of
/// raised chalk, two of plain chalk, and pasture.
pub(super) fn coast(strip: usize, raised: usize) -> String {
    let mut text = String::new();
    for row in 0..(3 + strip + raised + 3) {
        if row % 2 == 1 {
            text.push(' ');
        }
        let cell = match row {
            0..=2 => "se",
            _ if row - 3 < strip => "ch-",
            _ if row - 3 - strip < raised => "ch+",
            _ if row - 3 - strip - raised < 2 => "ch",
            _ => "pa",
        };
        text += &vec![cell; 21].join(" ");
        text.push('\n');
    }
    text
}

/// A coast of lowered chalk on the west half of the shore and plain chalk on the east half, raised chalk behind both.
fn coast_half_slipped() -> String {
    let mut text = String::new();
    for row in 0..11 {
        if row % 2 == 1 {
            text.push(' ');
        }
        let cells: Vec<&str> = (0..21)
            .map(|column| match row {
                0..=2 => "se",
                3..=4 if column < 10 => "ch-",
                3..=4 => "ch",
                5..=6 => "ch+",
                _ => "pa",
            })
            .collect();
        text += &cells.join(" ");
        text.push('\n');
    }
    text
}

/// What a line square to the shore finds: from the sea's shore south, a sample every `STEP` metres, with how far it
/// is from the shore, its height, and whether it stands in a lowered tile (slipped ground) and in chalk.
struct Sample {
    distance: f64,
    height: f64,
    slipped: bool,
    chalk: bool,
}

fn line(layout: &Layout, map: &TileMap, east: f64) -> Vec<Sample> {
    let (_, high) = layout.bounds;
    let mut north = high.y;
    // down to the sea, then down to its shore
    while layout.surface.ground(Point::new(east, north)) != Some(TileKind::Sea) {
        north -= 0.25;
    }
    while layout.surface.ground(Point::new(east, north)) == Some(TileKind::Sea) {
        north -= 0.25;
    }
    let mut samples = Vec::new();
    let mut distance = 0.0;
    while let Some(height) = layout.surface.height(Point::new(east, north - distance)) {
        let point = Point::new(east, north - distance);
        let tile = map.tile_at(Hex::containing(point));
        samples.push(Sample {
            distance,
            height,
            slipped: tile.is_some_and(|tile| tile.lift == Some(Lift::Lowered)),
            chalk: tile.is_some_and(|tile| tile.kind == TileKind::Chalk),
        });
        distance += STEP;
    }
    samples
}

/// The lines square to the shore every `LINE_APART` metres over the middle of the coast, clear of the ends of the
/// strip (which `coast` runs to the rim of the map on both sides).
fn lines(layout: &Layout, map: &TileMap) -> Vec<Vec<Sample>> {
    let (low, high) = layout.bounds;
    let width = high.x - low.x;
    let mut east = low.x + 0.25 * width;
    let mut found = Vec::new();
    while east < high.x - 0.25 * width {
        found.push(line(layout, map, east));
        east += LINE_APART;
    }
    found
}

/// The coasts of the class: strips one, two and three tiles wide, with raised chalk one, two and three rings behind.
fn coasts() -> Vec<(usize, usize, TileMap, Layout)> {
    let mut made = Vec::new();
    for strip in 1..=3 {
        for raised in 1..=3 {
            let map = TileMap::parse(&coast(strip, raised)).unwrap();
            let layout = Layout::new(&map, 1);
            made.push((strip, raised, map, layout));
        }
    }
    made
}

/// The slipped ground of a line, a sample at a time, from the sea cliff's end to the end of the chalk.
fn behind_the_sea_cliff(samples: &[Sample]) -> impl Iterator<Item = &Sample> {
    samples
        .iter()
        .filter(|sample| sample.distance >= SEA_CLIFF_ENDS && sample.chalk)
}

#[test]
fn every_tile_of_a_painted_strip_at_the_sea_is_slipped_and_takes_no_hollow() {
    for (strip, _, map, _) in coasts() {
        let slipped = lifts::slipped(&map);
        // the strip's tiles are 21 a row
        assert_eq!(slipped.len(), 21 * strip, "{strip}");
    }
    // a lowered tile that is not connected to the sea is a hollow, and so is lowered slate at the sea
    let inland = TileMap::parse(&coast(1, 1).replace("ch+", "ch-")).unwrap();
    assert_eq!(lifts::slipped(&inland).len(), 42);
    let away = TileMap::parse("se se se se\n ch ch ch ch\nch ch ch- ch\n ch ch ch ch\n").unwrap();
    assert!(lifts::slipped(&away).is_empty());
    let slate = TileMap::parse(&coast(1, 1).replace("ch-", "sl-")).unwrap();
    assert!(lifts::slipped(&slate).is_empty());
}

#[test]
fn along_every_line_square_to_the_shore_the_ground_never_falls_inland_over_slipped_ground() {
    for (strip, raised, map, layout) in coasts() {
        for samples in lines(&layout, &map) {
            let mut highest = 0.0_f64;
            for sample in samples.iter().filter(|sample| sample.slipped) {
                assert!(
                    sample.height >= highest - MOST_FALL,
                    "strip {strip}, raised {raised}: {:.1} m at {:.0} m from the shore, {:.1} m before",
                    sample.height,
                    sample.distance,
                    highest
                );
                highest = highest.max(sample.height);
            }
        }
    }
}

#[test]
fn slipped_ground_is_nowhere_steeper_than_the_face_and_behind_the_sea_cliff_nowhere_than_a_riser() {
    let slips = TileKind::Chalk.slips().expect("chalk slips");
    let face = match rules(TileKind::Chalk).role {
        crate::kinds::Role::Ground(land) => land.cliff.expect("a cliff").face_slope,
        _ => unreachable!(),
    };
    let mut steepest_behind = 0.0_f64;
    for (strip, raised, map, layout) in coasts() {
        for samples in lines(&layout, &map) {
            for pair in samples.windows(2) {
                let slope = ((pair[1].height - pair[0].height) / STEP).abs();
                if pair[0].slipped {
                    assert!(
                        slope <= face + SLOPE_TOLERANCE,
                        "strip {strip} raised {raised}: {slope}"
                    );
                }
            }
            for pair in behind_the_sea_cliff(&samples)
                .collect::<Vec<_>>()
                .windows(2)
            {
                let slope = ((pair[1].height - pair[0].height)
                    / (pair[1].distance - pair[0].distance))
                    .abs();
                steepest_behind = steepest_behind.max(slope);
                assert!(
                    slope <= slips.riser_slope + SLOPE_TOLERANCE,
                    "strip {strip} raised {raised}: {slope} at {:.0} m",
                    pair[0].distance
                );
            }
        }
    }
    // and the risers are steep enough to be risers: 45 degrees or more
    assert!(steepest_behind > 1.0, "{steepest_behind}");
}

/// The risers on a line from the sea cliff's end: each where the ground rises at 0.5 or more for 2 m or more, with
/// where it starts and where it ends, in metres from the shore.
fn risers(samples: &[Sample]) -> Vec<(f64, f64)> {
    let mut found = Vec::new();
    let mut start: Option<usize> = None;
    let behind: Vec<&Sample> = behind_the_sea_cliff(samples).collect();
    for (index, pair) in behind.windows(2).enumerate() {
        let steep = (pair[1].height - pair[0].height) / STEP >= 0.5;
        match (steep, start) {
            (true, None) => start = Some(index),
            (false, Some(first)) => {
                if behind[index].height - behind[first].height >= 2.0 {
                    found.push((behind[first].distance, behind[index].distance));
                }
                start = None;
            }
            _ => {}
        }
    }
    found
}

#[test]
fn where_the_land_behind_stands_20_m_or_more_there_are_risers_over_the_tread() {
    let mut counted = 0;
    for (strip, raised, map, layout) in coasts() {
        for samples in lines(&layout, &map) {
            let highest = samples
                .iter()
                .filter(|sample| sample.chalk)
                .map(|sample| sample.height)
                .fold(0.0, f64::max);
            if highest < 20.0 {
                continue;
            }
            counted += 1;
            let found = risers(&samples);
            // the sea cliff is the first rise of the coast; behind it a strip of two tiles or more has two risers, one of
            // the ledges and the high cliff the ground joins the land behind by, and a strip of one tile, whose first
            // tread is longer than it is wide, the high cliff alone
            let wanted = if strip == 1 { 1 } else { 2 };
            assert!(
                found.len() >= wanted,
                "strip {strip} raised {raised}: {found:?}"
            );
        }
    }
    assert!(counted > 100, "{counted}");
}

#[test]
fn the_treads_and_the_risers_differ_from_step_to_step_and_from_line_to_line() {
    // a strip three tiles wide has two treads and the high cliff on every line
    let map = TileMap::parse(&coast(3, 3)).unwrap();
    let layout = Layout::new(&map, 1);
    let all = lines(&layout, &map);
    let mut tread_widths = Vec::new();
    let mut first_risers = Vec::new();
    for samples in &all {
        let found = risers(samples);
        assert!(found.len() >= 2, "{found:?}");
        // from the sea cliff's end to the first riser, and from each riser to the next
        let mut from = SEA_CLIFF_ENDS;
        for (start, end) in &found {
            tread_widths.push(start - from);
            from = *end;
        }
        first_risers.push(found[0].0);
    }
    let spread = |values: &[f64]| {
        values.iter().copied().fold(f64::NEG_INFINITY, f64::max)
            - values.iter().copied().fold(f64::INFINITY, f64::min)
    };
    // not all alike, and not a ruler's line: the first riser's place moves along the shore by more than a sample, and not
    // by the same step from each line to the next
    assert!(spread(&tread_widths) > 3.0, "{tread_widths:?}");
    assert!(spread(&first_risers) > 1.5, "{first_risers:?}");
    let steps: Vec<f64> = first_risers
        .windows(2)
        .map(|pair| pair[1] - pair[0])
        .collect();
    assert!(spread(&steps) > 0.5, "{steps:?}");
    // the treads are the figure's 18 to 30 m, give or take the sample's step and the foot, where the ground stands
    // under its cap (the tread's whole width is seen)
    let wide = tread_widths.iter().filter(|width| **width > 8.0).count();
    assert!(wide > tread_widths.len() / 2, "{tread_widths:?}");
}

#[test]
fn where_slipped_ground_ends_along_the_shore_it_joins_the_cliff_beside_it_without_a_wall() {
    let map = TileMap::parse(&coast_half_slipped()).unwrap();
    let layout = Layout::new(&map, 1);
    let (low, high) = layout.bounds;
    let slips = TileKind::Chalk.slips().expect("chalk slips");
    // along the shore, 14 m from it (where the plain cliff is at its top and the ledges' tread is at 8 m)
    let mut steepest = 0.0_f64;
    let mut lowest = f64::INFINITY;
    let mut highest = 0.0_f64;
    let mut before: Option<f64> = None;
    let mut east = low.x + 40.0;
    while east < high.x - 40.0 {
        let height = line(&layout, &map, east)
            .iter()
            .find(|sample| sample.distance >= 14.0)
            .map(|sample| sample.height)
            .unwrap();
        if let Some(before) = before {
            steepest = steepest.max((height - before).abs() / 1.0);
        }
        lowest = lowest.min(height);
        highest = highest.max(height);
        before = Some(height);
        east += 1.0;
    }
    // the coast really does change: the ledges' tread under the plain cliff's top, 14 m over it
    assert!(
        lowest < slips.sea_cliff + 3.0 && highest > 12.0,
        "{lowest} {highest}"
    );
    assert!(
        steepest <= slips.riser_slope + SLOPE_TOLERANCE,
        "{steepest}"
    );
}

#[test]
fn chalk_is_lowered_at_the_sea_and_slate_and_chalk_beside_a_lake_are_refused() {
    let coast_map = TileMap::parse(&coast(1, 1)).unwrap();
    let on_the_shore = Place::new(3, 4);
    assert_eq!(coast_map.kind(on_the_shore), Some(TileKind::Chalk));
    // painted chalk is lowered at the sea
    let plain = TileMap::parse(&coast(1, 1).replace("ch-", "ch")).unwrap();
    let lowered = plain.marked(on_the_shore, Some(Lift::Lowered)).unwrap();
    assert_eq!(lowered.lift(on_the_shore), Some(Lift::Lowered));
    // slate is not
    let slate = TileMap::parse(&coast(1, 1).replace("ch-", "sl")).unwrap();
    assert!(slate.marked(on_the_shore, Some(Lift::Lowered)).is_err());
    // nor is chalk beside a lake
    let lake = TileMap::parse(&coast(1, 1).replace("se", "la").replace("ch-", "ch")).unwrap();
    assert!(lake.marked(on_the_shore, Some(Lift::Lowered)).is_err());
    // nor chalk that touches the sea and a lake
    let both = plain.painted(Place::new(3, 3), TileKind::Lake);
    assert!(both.marked(on_the_shore, Some(Lift::Lowered)).is_err());
}

#[test]
fn a_lowered_chalk_tile_away_from_the_sea_is_the_hollow_it_was() {
    // plain chalk six rows deep behind three of sea, a tile lowered in the fifth
    let mut text = String::new();
    for row in 0..12 {
        if row % 2 == 1 {
            text.push(' ');
        }
        let cells: Vec<&str> = (0..11)
            .map(|column| match row {
                0..=2 => "se",
                8 if column == 5 => "ch-",
                _ => "ch",
            })
            .collect();
        text += &cells.join(" ");
        text.push('\n');
    }
    let lowered = TileMap::parse(&text).unwrap();
    let level = TileMap::parse(&text.replace("ch-", "ch")).unwrap();
    assert!(lifts::slipped(&lowered).is_empty());
    let (hollowed, flat) = (Layout::new(&lowered, 1), Layout::new(&level, 1));
    let centre = crate::api::hex_at(8, 5).centre();
    // the whole hollow at its middle: a lowered tile stands at 0.3 of what it would
    let ratio = hollowed.surface.height(centre).unwrap() / flat.surface.height(centre).unwrap();
    assert!((ratio - 0.3).abs() < 1e-9, "{ratio}");
    // and the ground far from it is the same to the bit
    let far = crate::api::hex_at(4, 1).centre();
    assert_eq!(
        hollowed.surface.height(far).unwrap(),
        flat.surface.height(far).unwrap()
    );
}
