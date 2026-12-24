//! The brow of a cliff along the coast: where the face ends and the down begins, walked along the shore. A coast of
//! downs is level over long stretches, climbs and falls slowly, and is cut by dry valleys that differ (the Seven
//! Sisters, Old Harry), not a saw of equal humps.

use super::cliffs::cliff_kinds;
use super::*;
use crate::kinds::rules;

/// How far apart the brow is measured along the shore, in metres.
const STATION: f64 = 10.0;

/// How steep the ground over a cliff is at the most where the cliff has ended, walking inland: by eye, steeper than
/// a ring of the down or a valley's side and gentler than a face or the slope over a wall.
const TOP: f64 = 0.6;

/// The brow along the sea shore of `kind` facing north, from west to east: at every `STATION` metres of east,
/// walking south from the sea, the height where the cliff ends: the first place past the face where the ground is
/// no steeper than `TOP`.
fn brow(layout: &Layout, kind: TileKind) -> Vec<(f64, f64)> {
    let (low, high) = layout.bounds;
    let mut profile = Vec::new();
    // a hex in from the east and the west, where every row has its tiles
    let mut x = low.x + crate::hex::SPACING;
    while x < high.x - crate::hex::SPACING {
        let mut on_the_face = false;
        let mut top = None;
        let mut step = 0.0;
        while step < high.y - low.y {
            step += 0.25;
            let here = Point::new(x, high.y - step);
            let ground = layout.surface.ground(here);
            if !on_the_face && ground != Some(kind) {
                continue;
            }
            if ground != Some(kind) {
                break;
            }
            let (Some(height), Some(before)) = (
                layout.surface.height(here),
                layout.surface.height(here + Point::new(0.0, 0.25)),
            ) else {
                break;
            };
            let slope = (height - before) / 0.25;
            if slope > 2.0 * TOP {
                on_the_face = true;
            } else if on_the_face && slope <= TOP {
                top = Some(height);
                break;
            }
        }
        if let Some(top) = top {
            profile.push((x, top));
        }
        x += STATION;
    }
    profile
}

/// The dips of a brow: every lowest place of it from which the brow rises by `DEEPEST_BUMP` or more on both sides,
/// as (east, depth to the lower of the two sides' tops, width where it is half as deep). A side's top is the highest
/// the brow reaches going that way before it falls by `DEEPEST_BUMP` from it or comes lower than the dip: the
/// sister beside it, and not a bump of the wander on its way up.
fn dips(profile: &[(f64, f64)]) -> Vec<(f64, f64, f64)> {
    let heights: Vec<f64> = profile.iter().map(|(_, height)| *height).collect();
    let mut found = Vec::new();
    for (index, height) in heights.iter().enumerate() {
        // a floor of several stations at one height is one dip, at its first
        if index == 0 || heights[index - 1] <= *height {
            continue;
        }
        let side = |way: &mut dyn Iterator<Item = &f64>| -> Option<f64> {
            let mut highest = *height;
            for other in way {
                if other < height {
                    return (highest > *height).then_some(highest);
                }
                if *other < highest - DEEPEST_BUMP {
                    break;
                }
                highest = highest.max(*other);
            }
            Some(highest)
        };
        let (Some(west), Some(east)) = (
            side(&mut heights[..index].iter().rev()),
            side(&mut heights[index + 1..].iter()),
        ) else {
            continue;
        };
        let depth = west.min(east) - height;
        if depth < DEEPEST_BUMP {
            continue;
        }
        let half = height + depth / 2.0;
        let westward = heights[..index]
            .iter()
            .rev()
            .take_while(|other| **other < half)
            .count();
        let eastward = heights[index + 1..]
            .iter()
            .take_while(|other| **other < half)
            .count();
        let width = (westward + eastward + 1) as f64 * STATION;
        found.push((profile[index].0, depth, width));
    }
    found
}

/// How far the brow rises on both sides of a dip at the least, in metres: by eye, more than the wander.
const DEEPEST_BUMP: f64 = 4.0;

/// How many rows from the shore are raised in each column of `varied_coast`, from the west: low ground at both
/// ends; a long stretch three rings deep; a slow climb to five; a narrow valley; a deep stretch of six; a slow
/// descent to two; a wide valley three tiles across; a low stretch; two valleys close together; a long stretch of
/// four with no valley; and a slow descent to the low ground. Nothing at an even pitch.
const DEPTHS: [usize; 54] = [
    0, 0, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 4, 4, 5, 5, 0, 6, 6, 6, 6, 6, 6, 5, 4, 3, 2, 2, 0,
    0, 0, 2, 2, 2, 0, 3, 3, 0, 4, 4, 4, 4, 4, 4, 4, 4, 3, 2, 1, 0, 0,
];

/// A coast of `kind` as one is painted, facing the sea to the north: three rows of sea, then in each column
/// `DEPTHS` rows of raised `kind`, plain `kind` behind them to the tenth row, and a row of pasture. The
/// `chalk-hanging-valleys-tiles` scenario of the map app's bench is this in chalk.
pub(super) fn varied_coast(kind: TileKind) -> String {
    let code = rules(kind).code;
    let mut text = String::new();
    for row in 0..11 {
        if row % 2 == 1 {
            text.push(' ');
        }
        let cells: Vec<String> = DEPTHS
            .iter()
            .map(|depth| match row {
                0..=2 => "se".to_string(),
                10 => "pa".to_string(),
                _ if row - 3 < *depth => format!("{code}+"),
                _ => code.to_string(),
            })
            .collect();
        text += &cells.join(" ");
        text.push('\n');
    }
    text
}

#[test]
fn along_a_varied_coast_the_brow_has_level_runs_slow_slopes_and_dips_that_differ() {
    for (kind, land, _) in cliff_kinds() {
        let downs = land.downs.expect("a kind with a cliff stands as downs");
        let layout = Layout::bare_of_reefs(&TileMap::parse(&varied_coast(kind)).unwrap(), 1);
        let profile = brow(&layout, kind);
        let shown: Vec<String> = profile
            .iter()
            .map(|(_, height)| format!("{height:.0}"))
            .collect();
        eprintln!(
            "{kind:?}: the brow every {STATION} m from the west: {}",
            shown.join(" ")
        );
        assert!(profile.len() > 100, "{kind:?}: {}", profile.len());
        // level runs: over the middle of the long stretch of thirteen tiles, 200 m or more within two metres and the
        // wander's
        let mut longest = 0.0_f64;
        for start in 0..profile.len() {
            let mut end = start;
            let (mut lowest, mut highest) = (profile[start].1, profile[start].1);
            while end + 1 < profile.len() {
                let next = profile[end + 1].1;
                if next.max(highest) - next.min(lowest) > 2.0 + 2.0 * land.roughness / 4.0 {
                    break;
                }
                lowest = lowest.min(next);
                highest = highest.max(next);
                end += 1;
            }
            longest = longest.max(profile[end].0 - profile[start].0);
        }
        eprintln!("{kind:?}: the longest level run {longest:.0} m");
        assert!(longest >= 200.0, "{kind:?}: {longest}");
        // no slope along the brow steeper than the down's own between its rings (0.41 to 0.47 on chalk) and the
        // wander's, away from the two ends: there the coast comes down to the plain at the sea by the hills' kernel
        // (`hills.rs`), 0.7 on chalk, which a valley does not change
        let down_s_own = downs.rise_per_ring / crate::hex::SPACING * 1.15 + land.roughness / 20.0;
        let (west, east) = (
            layout.bounds.0.x + 3.0 * crate::hex::SPACING,
            layout.bounds.1.x - 3.0 * crate::hex::SPACING,
        );
        // over two stations, as where the ground stops being steep moves a little along a slope over a wall
        let steepest = profile
            .windows(3)
            .filter(|three| three[0].0 > west && three[2].0 < east)
            .map(|three| (three[2].1 - three[0].1).abs() / (three[2].0 - three[0].0))
            .fold(0.0_f64, f64::max);
        eprintln!("{kind:?}: the brow at most {steepest:.2} along the shore, the down's own {down_s_own:.2}");
        assert!(steepest <= down_s_own, "{kind:?}: {steepest}");
        // the dips are not periodic: no two neighbours alike in both width and depth, nor evenly spaced
        let found = dips(&profile);
        eprintln!("{kind:?}: dips (east, depth, width) {found:.0?}");
        assert!(found.len() >= 4, "{kind:?}: {found:?}");
        for pair in found.windows(2) {
            let alike =
                (pair[0].1 - pair[1].1).abs() < 1.0 && (pair[0].2 - pair[1].2).abs() < STATION;
            assert!(!alike, "{kind:?}: {pair:?}");
        }
        let gaps: Vec<f64> = found.windows(2).map(|pair| pair[1].0 - pair[0].0).collect();
        let (shortest, widest) = gaps
            .iter()
            .fold((f64::INFINITY, 0.0_f64), |(low, high), gap| {
                (low.min(*gap), high.max(*gap))
            });
        assert!(widest > 2.0 * shortest, "{kind:?}: {gaps:?}");
    }
}
