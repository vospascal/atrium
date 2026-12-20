//! The pocket beach (`height/pocket.rs`): a short shore of sand held between two shoulders of higher ground has a
//! beach up to a berm and no foredune, no bar and no muis; a coast that goes on keeps its foredune, and where sand
//! fronts both the height does not step.

use super::*;
use crate::fixtures::{laid_out_by, started_layouts};
use crate::kinds::{rules, Role};
use crate::layout::height::BERM;

/// The cove of the bench's `pocket-beach-tiles`: four tiles of sand between two shoulders of raised heath that
/// reach out into the sea, a lowered valley of pasture behind.
const COVE: &str = "
he+ he+ he+ pa- pa- pa- he+ he+ he+
 he+ he+ he+ pa- pa- he+ he+ he+ he+
he+ he+ he+ sa  sa  sa  he+ he+ he+
 he+ he+ sa  sa  sa  sa  he+ he+ he+
se  he+ sa  se  se  se  sa  he+ se
 se  he+ he+ se  se  se  he+ se  se
se  se  se  se  se  se  se  se  se
 se  se  se  se  se  se  se  se  se
se  se  se  se  se  se  se  se  se
 se  se  se  se  se  se  se  se  se
";

/// A coast of sand that runs off the map to the west, a shoulder of raised heath, and east of it a cove; the sand
/// of the two is one behind the shoulder, so the sand between them fronts both.
const COAST_AND_COVE: &str = "
sa  sa  sa  sa  sa  sa  sa  sa  sa  he+ he+
 sa  sa  sa  sa  sa  sa  sa  sa  sa  he+ he+
sa  sa  sa  sa  sa  he+ sa  sa  sa  he+ he+
 sa  sa  sa  sa  he+ sa  sa  sa  sa  he+ he+
se  se  se  se  he+ se  se  se  se  he+ he+
 se  se  se  se  he+ se  se  se  se  he+ se
se  se  se  se  se  se  se  se  se  se  se
 se  se  se  se  se  se  se  se  se  se  se
se  se  se  se  se  se  se  se  se  se  se
 se  se  se  se  se  se  se  se  se  se  se
";

fn laid(key: &'static str, text: &'static str, seed: u64) -> &'static Layout {
    laid_out_by(key, seed, || {
        Layout::new(&TileMap::parse(text).expect("a map"), seed)
    })
}

/// The chains that are a shore of the sea and of sand, each with its pocket share.
fn sandy_shores(layout: &Layout) -> Vec<(&Chain, f64)> {
    let shares = layout.surface.pocket_shares();
    layout
        .chains
        .iter()
        .enumerate()
        .filter(|(_, chain)| {
            let (first, second) = chain.grounds;
            (first == TileKind::Sea && second == TileKind::Sand)
                || (first == TileKind::Sand && second == TileKind::Sea)
        })
        .map(|(index, chain)| (chain, shares.map_or(0.0, |shares| shares[index])))
        .collect()
}

/// Every point of `layout` on a grid `spacing` metres apart, with its ground and height.
fn grid(layout: &Layout, spacing: f64) -> Vec<(Point, TileKind, f64)> {
    let (low, high) = layout.bounds;
    let mut found = Vec::new();
    let mut north = low.y;
    while north <= high.y {
        let mut east = low.x;
        while east <= high.x {
            let point = Point::new(east, north);
            if let (Some(ground), Some(height)) =
                (layout.surface.ground(point), layout.surface.height(point))
            {
                found.push((point, ground, height));
            }
            east += spacing;
        }
        north += spacing;
    }
    found
}

#[test]
fn a_cove_s_sand_rises_to_its_berm_and_no_higher_unless_the_land_beside_it_is_that_high() {
    for seed in 1..=3 {
        let layout = laid("a cove between raised heath", COVE, seed);
        let shores = sandy_shores(layout);
        assert!(!shores.is_empty(), "seed {seed}");
        assert!(
            shores.iter().all(|(_, share)| *share == 1.0),
            "seed {seed}: every shore of sand is the cove's"
        );
        let shore_lines: Vec<&Chain> = shores.iter().map(|(chain, _)| *chain).collect();
        let samples = grid(layout, 2.0);
        // the land that is not sand nor water, which may lift the sand beside it by its border and its hills
        let land: Vec<(Point, f64)> = samples
            .iter()
            .filter(|(_, ground, _)| {
                *ground != TileKind::Sand && matches!(rules(*ground).role, Role::Ground(_))
            })
            .map(|(point, _, height)| (*point, *height))
            .collect();
        let (mut beach, mut highest_middle) = (0, 0.0_f64);
        for (point, ground, height) in &samples {
            if *ground != TileKind::Sand {
                continue;
            }
            let from_shore = shore_lines
                .iter()
                .map(|chain| point.distance_to_line(&chain.line, false))
                .fold(f64::INFINITY, f64::min);
            if from_shore >= 45.0 {
                continue;
            }
            beach += 1;
            // the hills of the shoulders reach 29.44 m, a border's pull 14 m
            let beside = land
                .iter()
                .filter(|(other, _)| other.distance(*point) < 30.0)
                .map(|(_, height)| *height)
                .fold(f64::NEG_INFINITY, f64::max);
            assert!(
                *height <= BERM.max(beside) + 1e-6,
                "seed {seed}: {height} m at {point:?}, {from_shore} m from the water, the land beside at {beside}"
            );
            if beside == f64::NEG_INFINITY {
                highest_middle = highest_middle.max(*height);
            }
        }
        assert!(beach > 100, "seed {seed}: {beach} samples of beach");
        // the beach's middle, out of reach of the shoulders and the valley, is the berm and no foredune
        assert!(
            highest_middle > BERM - 0.05 && highest_middle <= BERM + 1e-6,
            "seed {seed}: the middle of the beach is at most {highest_middle} m"
        );
    }
}

#[test]
fn a_cove_has_no_bar_no_mui_no_groyne_and_no_post_and_its_bed_shelves_evenly() {
    for seed in 1..=3 {
        let layout = laid("a cove between raised heath", COVE, seed);
        assert!(layout.surface.beach_muis().is_empty(), "seed {seed}");
        assert!(layout.surface.beach_groynes().is_empty(), "seed {seed}");
        let barred = grid(layout, 2.0)
            .into_iter()
            .filter(|(point, ground, _)| {
                *ground == TileKind::Sea && layout.surface.on_a_beach_bar(*point)
            })
            .count();
        assert_eq!(barred, 0, "seed {seed}");
    }
}

#[test]
fn where_sand_fronts_a_coast_and_a_cove_the_coast_keeps_its_foredune_and_the_height_never_steps() {
    for seed in 1..=3 {
        let layout = laid("a coast and a cove", COAST_AND_COVE, seed);
        let shores = sandy_shores(layout);
        assert!(
            shores.iter().any(|(_, share)| *share == 0.0)
                && shores.iter().any(|(_, share)| *share == 1.0),
            "seed {seed}: {:?}",
            shores.iter().map(|(_, share)| share).collect::<Vec<_>>()
        );
        let spacing = 0.5;
        let samples = grid(layout, spacing);
        // the coast still has its ridge
        let highest = samples
            .iter()
            .filter(|(_, ground, _)| *ground == TileKind::Sand)
            .map(|(_, _, height)| *height)
            .fold(0.0, f64::max);
        assert!(
            highest > 6.0,
            "seed {seed}: the highest sand is {highest} m"
        );
        // and on a grid half a metre apart no two neighbours of sand differ by more than a hill's slope makes,
        // away from where the sand meets another ground: where sand, heath and the sea meet, the border's pull is
        // as steep as 1 in 0.4 with or without a pocket beach (measured, 2026-12-19), which is not this rule's
        let borders: Vec<&Chain> = layout
            .chains
            .iter()
            .filter(|chain| {
                let (first, second) = chain.grounds;
                (first == TileKind::Sand) != (second == TileKind::Sand)
                    && first != TileKind::Sea
                    && second != TileKind::Sea
            })
            .collect();
        let at: std::collections::HashMap<(i64, i64), (TileKind, f64)> = samples
            .iter()
            .filter(|(point, _, _)| {
                borders
                    .iter()
                    .all(|chain| point.distance_to_line(&chain.line, chain.closed) > 6.0)
            })
            .map(|(point, ground, height)| {
                (
                    (
                        (point.x / spacing).round() as i64,
                        (point.y / spacing).round() as i64,
                    ),
                    (*ground, *height),
                )
            })
            .collect();
        let mut steepest = 0.0_f64;
        for ((column, row), (ground, height)) in &at {
            if *ground != TileKind::Sand {
                continue;
            }
            for neighbour in [(column + 1, *row), (*column, row + 1)] {
                if let Some((TileKind::Sand, other)) = at.get(&neighbour) {
                    steepest = steepest.max((other - height).abs() / spacing);
                }
            }
        }
        // no steeper than a lone hill of 10 m (0.72, `height/hills.rs`): 0.50 to 0.56 on seeds 1 to 3, where the
        // same sand with a foredune on both shores was 0.64 to 0.72
        assert!(
            steepest < 0.75,
            "seed {seed}: a slope of {steepest} on the sand"
        );
    }
}

#[test]
fn the_start_maps_with_a_pocket_beach_are_known_and_the_others_are_laid_out_as_before() {
    // with no shore's share above 0 every height, bed, bar and print is made by the code it was made by before
    // there were pocket beaches (`height/pocket.rs`: `shares` is `None`). Of the 36 start maps one has a short
    // shore of sand between two of raised heath: 44 by 36, seed 11, 72 m (and the 70 by 70 of seed 1, not laid
    // out here, one of 17 m). Its sand there stands up to 1.5 m lower and its bar is gone; left for the owner to
    // decide (2026-12-19).
    let with: Vec<(usize, usize, u64)> = started_layouts()
        .iter()
        .filter(|started| started.layout.surface.pocket_shares().is_some())
        .map(|started| (started.columns, started.rows, started.seed))
        .collect();
    assert_eq!(with, vec![(44, 36, 11)]);
}
