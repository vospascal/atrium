//! The pocket beach: a short shore of sand held between two shores of higher ground (a cove), which has a
//! beach up to a berm and no foredune, no bar and no muis.
//!
//! What sand does by the sea was the Dutch barrier coast's everywhere: a beach, then a foredune 7 to 10 m
//! high 28 to 42 m from the water (`foredune.rs`), and off it a bar, a trough and muis (`beach.rs`). A cove's
//! sand is not that: it lies between two shoulders, rises from the water as a beach to a berm a little above
//! the highest water and meets the ground behind at that ground's own height (Cornwall and Isles of Scilly
//! SMP2, PDZ9: the West Penwith coves are where "small streams enter the sea through steep sided valleys", the
//! beaches "constrained by high cliffs and hard geology", and named with streams and valleys, not dunes;
//! `docs/cornwall-coast-figures.md` sections 5 and 6; for chalk, `docs/chalk-coast-figures.md` section 6: the
//! beach "collects in bays at cut-off valley mouths").
//!
//! It is found from the shore alone, and no kind is named: a *run* is the sea's shores of a ground with a
//! foredune joined end to end, and it is *held* when at each of its two ends the sea's shore goes on as land
//! of another ground that stands at least as high as the berm (its level, the hill of a raised tile there and
//! a sea dike's crest: `shoulder`). The map's rim, a river's mouth or low ground (a marsh, a meadow) at an end
//! leaves the run open, a coast that goes on. How much a held run is a pocket beach goes by its length
//! (`share`): wholly up to `FULL` metres, not at all from `NONE`, smoothly between, so the foredune grows back
//! as a bay gets longer and does not appear at a length as a wall.
//!
//! The profile (`profile`) is the foredune's beach, 1 in 10 from the water, whose slope falls to nothing over
//! `BERM_RAMP` under the berm's crest, `BERM` over high water; the berm runs on level and, if the sand reaches
//! that far, rises to the sand's own level from `BACK.0` to `BACK.1` metres from the water, as the foredune's lee
//! ends there, so the sand beyond the reach of the sea's shore does not step.

use std::collections::BTreeMap;

use crate::kinds::{rules, Role, TileKind};
use crate::point::{smoothstep, Point};

use super::foredune::BEACH_SLOPE;
use super::Surface;

/// How high the berm's crest stands over high water, in metres. The berm is built by the swash at high water, so
/// its crest stands about the run-up over it: the 2 per cent run-up of Stockdon et al. (2006, Coastal Engineering
/// 53, the form usually quoted, the paper not opened here), `1.1 (0.35 b sqrt(H L) + sqrt(H L (0.563 b^2 + 0.004)) / 2)`
/// with a beach face `b` of 1 in 10, is 0.9 m for the map's ordinary sea of a metre at 8 s and 1.6 m for
/// Penwith's sea of one year in ten, 2 to 2.5 m at 10 s (SMP2). By eye between them, nearer the larger seas,
/// which build it.
pub(crate) const BERM: f64 = 1.5;

/// Over how many metres the beach's slope falls to nothing under the berm's crest. By eye: a berm's crest is
/// rounded, not a corner.
const BERM_RAMP: f64 = 4.0;

/// From and to how many metres from the water the berm rises to the sand's own level where the sand reaches so
/// far back: as the foredune's lee ends, short of its reach (`foredune::REACH`), so the sand beyond the reach of
/// the sea's shore is at its level on both sides of it.
const BACK: (f64, f64) = (45.0, 72.0);

/// How long a held run of sand is at most to be wholly a pocket beach, and at least to be wholly a barrier coast
/// with its foredune, in metres. A pocket beach is short: the West Penwith coves are a few hundred metres, and a bay
/// of a few kilometres has dunes (towans "well developed around St Ives Bay, and less so at Whitesand Bay", BGS
/// Penzance memoir, about 6 and 2 km of shore). A bar stretch is at least 300 m (`beach::BAR_STRETCH`). By eye.
const FULL: f64 = 400.0;
const NONE: f64 = 800.0;

/// How much farther than the nearest shore of sand the shore of another run may be and still count towards how
/// much of a pocket beach a point of sand is, in metres (`across_from`). Where sand fronts both a coast and a cove
/// (round the back of a shoulder) the profile goes from a foredune to a berm, some 6 m in height: over the
/// foredune's 6 m blend (`foredune::BLEND`) that was a wall of 1 in 1, over 40 m it comes down as a lee does. By eye.
const ACROSS: f64 = 40.0;

/// How much of a pocket beach a held run of shore `length` metres long is, 0 to 1.
fn share(length: f64) -> f64 {
    1.0 - smoothstep(FULL, NONE, length)
}

/// Whether a shore whose pocket share is `share` is more a pocket beach than a coast: it has no bar, no muis, no
/// groynes and no beach posts, which are a long coast's (`beach.rs`).
pub(super) fn is_pocket(share: f64) -> bool {
    share >= 0.5
}

/// The integral of a smoothstep ramp over `0..=fraction` of its length, in units of that length.
fn ramp_area(fraction: f64) -> f64 {
    fraction.powi(3) - fraction.powi(4) / 2.0
}

/// The height of a pocket beach `distance` metres from the water, in metres, on sand whose own level is `level`:
/// the beach's slope up to the berm, rounded off under its crest, level, and back up to `level` far behind.
pub(super) fn profile(distance: f64, level: f64) -> f64 {
    let ramp_start = (BERM - BEACH_SLOPE * BERM_RAMP / 2.0) / BEACH_SLOPE;
    let berm = if distance <= ramp_start {
        BEACH_SLOPE * distance
    } else if distance <= ramp_start + BERM_RAMP {
        let along = distance - ramp_start;
        BEACH_SLOPE * (distance - BERM_RAMP * ramp_area(along / BERM_RAMP))
    } else {
        BERM
    };
    berm + (level - BERM) * smoothstep(BACK.0, BACK.1, distance)
}

/// What the sand's own wander is multiplied by on a pocket beach `distance` metres from the water: nothing on the
/// beach and the berm, which the sea keeps smooth, all of it where the sand is back at its own level.
pub(super) fn calm(distance: f64) -> f64 {
    smoothstep(BACK.0, BACK.1, distance)
}

/// How much of a pocket beach the sand at `point` is, `distance` metres from the nearest shore of the sea `shore`
/// accepts: each such chain within `ACROSS` of that counts with the weight `(1 - farther / ACROSS)^2`, its share
/// (`shares`, each chain's) by how much farther it is than the nearest. So it does not step where the nearest
/// shore changes from one run to another, and it is a single run's share everywhere else.
pub(super) fn across_from(
    surface: &Surface,
    point: Point,
    distance: f64,
    shares: &[f64],
    shore: impl Fn(usize) -> bool,
) -> f64 {
    // each chain's nearest, once
    let mut nearest: Vec<(usize, f64)> = Vec::new();
    surface
        .chains
        .index
        .near(point, distance + ACROSS, |segment| {
            if !shore(segment.owner) {
                return;
            }
            let from = segment.distance(point);
            match nearest
                .iter_mut()
                .find(|(chain, _)| *chain == segment.owner)
            {
                Some((_, least)) => *least = least.min(from),
                None => nearest.push((segment.owner, from)),
            }
        });
    let (mut weighted, mut weights) = (0.0, 0.0);
    for (chain, from) in nearest {
        let farther = (from - distance).max(0.0);
        if farther < ACROSS {
            let weight = (1.0 - farther / ACROSS).powi(2);
            weighted += weight * shares[chain];
            weights += weight;
        }
    }
    if weights > 0.0 {
        weighted / weights
    } else {
        0.0
    }
}

/// The key of an end of a chain: the ends of chains that meet are the same node, to the bit.
fn key(point: Point) -> (u64, u64) {
    (point.x.to_bits(), point.y.to_bits())
}

/// How much each chain is a pocket beach's shore, 0 to 1 (`share`): `chains` each with its line, whether it is
/// closed and its two grounds, and `shoulder(chain, end)` how high the land across `chain`, a shore of the sea,
/// stands at `end` (a node it ends at), in metres over high water. 0 for every chain that is not a shore of the
/// sea with a foredune's ground, and for one that is closed (an island); `None` when every chain's is 0, which is
/// every map without a pocket beach.
pub(super) fn shares(
    chains: &[(&[Point], bool, (TileKind, TileKind))],
    shoulder: impl Fn(usize, Point) -> f64,
) -> Option<Vec<f64>> {
    let is_sea = |ground: TileKind| matches!(rules(ground).role, Role::OpenWater(bed) if bed.sea);
    let land = |ground: TileKind| match rules(ground).role {
        Role::Ground(land) => Some(land),
        Role::OpenWater(_) | Role::Pool(_) | Role::Line(_) => None,
    };
    // the land across a chain that is a shore of the sea
    let across_the_sea = |(first, second): (TileKind, TileKind)| {
        if is_sea(first) {
            land(second)
        } else if is_sea(second) {
            land(first)
        } else {
            None
        }
    };
    let duned = |grounds| across_the_sea(grounds).is_some_and(|land| land.foredune);
    let mut shares = vec![0.0; chains.len()];
    // the chains that end at each node, and the shores with a foredune that are not closed
    let mut at_node: BTreeMap<(u64, u64), Vec<usize>> = BTreeMap::new();
    let mut shores = Vec::new();
    for (chain, (line, closed, grounds)) in chains.iter().enumerate() {
        if *closed || line.len() < 2 {
            continue;
        }
        for end in [line[0], line[line.len() - 1]] {
            at_node.entry(key(end)).or_default().push(chain);
        }
        if duned(*grounds) {
            shores.push(chain);
        }
    }
    // the runs: shores with a foredune joined end to end, walked from each one not yet in a run
    let mut in_a_run = vec![false; chains.len()];
    for &start in &shores {
        if in_a_run[start] {
            continue;
        }
        let (mut run, mut waiting) = (Vec::new(), vec![start]);
        in_a_run[start] = true;
        while let Some(chain) = waiting.pop() {
            run.push(chain);
            let line = chains[chain].0;
            for end in [line[0], line[line.len() - 1]] {
                for &other in &at_node[&key(end)] {
                    if !in_a_run[other] && duned(chains[other].2) {
                        in_a_run[other] = true;
                        waiting.push(other);
                    }
                }
            }
        }
        // its ends: the nodes only one of its shores ends at (a node two end at is inside it)
        let mut ends: BTreeMap<(u64, u64), (Point, usize)> = BTreeMap::new();
        for &chain in &run {
            let line = chains[chain].0;
            for end in [line[0], line[line.len() - 1]] {
                ends.entry(key(end)).or_insert((end, 0)).1 += 1;
            }
        }
        let ends: Vec<Point> = ends
            .values()
            .filter(|(_, count)| *count == 1)
            .map(|(end, _)| *end)
            .collect();
        // held at an end where the sea's shore goes on as land of another ground at least as high as the berm
        let held = |end: Point| {
            at_node[&key(end)].iter().any(|&other| {
                across_the_sea(chains[other].2).is_some_and(|land| !land.foredune)
                    && shoulder(other, end) >= BERM
            })
        };
        if ends.len() != 2 || !ends.iter().all(|end| held(*end)) {
            continue;
        }
        let length: f64 = run
            .iter()
            .map(|&chain| {
                chains[chain]
                    .0
                    .windows(2)
                    .map(|pair| pair[0].distance(pair[1]))
                    .sum::<f64>()
            })
            .sum();
        let pocket = share(length);
        for &chain in &run {
            shares[chain] = pocket;
        }
    }
    shares.iter().any(|share| *share > 0.0).then_some(shares)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A straight line from `from` to `to` in steps of a metre or so.
    fn line(from: Point, to: Point) -> Vec<Point> {
        let steps = (from.distance(to).ceil() as usize).max(1);
        (0..=steps)
            .map(|step| from + (to - from) * (step as f64 / steps as f64))
            .collect()
    }

    /// A shore of sand `length` metres long along the x axis, with the sea's shore of `left` before it and of
    /// `right` after it, each 200 m, as (line, closed, grounds) owned.
    fn coast(
        length: f64,
        left: TileKind,
        right: TileKind,
    ) -> Vec<(Vec<Point>, (TileKind, TileKind))> {
        let (start, end) = (Point::new(0.0, 0.0), Point::new(length, 0.0));
        vec![
            (line(Point::new(-200.0, 0.0), start), (TileKind::Sea, left)),
            (line(start, end), (TileKind::Sea, TileKind::Sand)),
            (
                line(end, Point::new(length + 200.0, 0.0)),
                (right, TileKind::Sea),
            ),
            // the borders inland between the sand and the shoulders
            (line(start, Point::new(0.0, 60.0)), (TileKind::Sand, left)),
            (line(end, Point::new(length, 60.0)), (right, TileKind::Sand)),
        ]
    }

    fn shares_of(chains: &[(Vec<Point>, (TileKind, TileKind))], shoulder: f64) -> Vec<f64> {
        let borrowed: Vec<(&[Point], bool, (TileKind, TileKind))> = chains
            .iter()
            .map(|(line, grounds)| (line.as_slice(), false, *grounds))
            .collect();
        shares(&borrowed, |_, _| shoulder).unwrap_or_else(|| vec![0.0; chains.len()])
    }

    #[test]
    fn a_short_shore_of_sand_between_two_shoulders_is_a_pocket_beach_and_nothing_else_is() {
        let cove = shares_of(&coast(120.0, TileKind::Heath, TileKind::Wood), 6.0);
        assert_eq!(cove, vec![0.0, 1.0, 0.0, 0.0, 0.0]);
        // the shoulders lower than the berm: a coast of sand between marshes
        assert_eq!(
            shares_of(&coast(120.0, TileKind::Heath, TileKind::Marsh), 0.5)[1],
            0.0
        );
        // a long bay has its foredune, a bay between has some of it
        assert_eq!(
            shares_of(&coast(NONE + 1.0, TileKind::Heath, TileKind::Heath), 6.0)[1],
            0.0
        );
        let between = shares_of(&coast(600.0, TileKind::Heath, TileKind::Heath), 6.0)[1];
        assert!((0.45..0.55).contains(&between), "{between}");
    }

    #[test]
    fn a_shore_of_sand_open_at_one_end_is_a_coast_that_goes_on() {
        // the second shoulder gone: the shore of sand ends at the map's rim
        let mut chains = coast(120.0, TileKind::Heath, TileKind::Heath);
        chains.truncate(2);
        chains.push((
            line(Point::new(0.0, 0.0), Point::new(0.0, 60.0)),
            (TileKind::Sand, TileKind::Heath),
        ));
        assert_eq!(shares_of(&chains, 6.0)[1], 0.0);
        // a river's mouth at an end is no shoulder either
        let mut mouth = coast(120.0, TileKind::Heath, TileKind::Heath);
        mouth[2].1 = (TileKind::Lake, TileKind::Sea);
        assert_eq!(shares_of(&mouth, 6.0)[1], 0.0);
    }

    #[test]
    fn a_shore_cut_in_two_at_a_node_is_one_run_and_an_island_is_never_a_pocket() {
        let mut chains = coast(300.0, TileKind::Heath, TileKind::Heath);
        let (cut, grounds) = chains.remove(1);
        let middle = cut.len() / 2;
        chains.push((cut[..=middle].to_vec(), grounds));
        chains.push((cut[middle..].to_vec(), grounds));
        let together = shares_of(&chains, 6.0);
        assert_eq!(together[4], together[5]);
        assert!((together[4] - share(300.0)).abs() < 1e-9);
        // round, 120 m of shore: an island, whatever is near it
        let ring: Vec<Point> = (0..40)
            .map(|step| {
                let turn = f64::from(step) / 40.0 * std::f64::consts::TAU;
                Point::new(19.0 * turn.cos(), 19.0 * turn.sin())
            })
            .collect();
        let island = [(ring.as_slice(), true, (TileKind::Sea, TileKind::Sand))];
        assert_eq!(shares(&island, |_, _| 6.0), None);
    }

    #[test]
    fn the_beach_rises_at_one_in_ten_to_the_berm_with_no_corner_and_back_to_the_sand_s_level() {
        assert_eq!(profile(0.0, 3.0), 0.0);
        assert!((profile(10.0, 3.0) - 1.0).abs() < 1e-12);
        assert!((profile(20.0, 3.0) - BERM).abs() < 1e-12);
        assert!((profile(BACK.0, 3.0) - BERM).abs() < 1e-12);
        assert_eq!(profile(BACK.1, 3.0), 3.0);
        let (mut previous, mut slope_before) = (profile(0.0, 3.0), BEACH_SLOPE);
        for step in 1..=1600 {
            let distance = f64::from(step) * 0.05;
            let height = profile(distance, 3.0);
            let slope = (height - previous) / 0.05;
            assert!(
                (slope - slope_before).abs() < 0.01,
                "{distance}: {slope_before} to {slope}"
            );
            if distance < BACK.0 {
                assert!(height <= BERM + 1e-12, "{distance}: {height}");
            }
            (previous, slope_before) = (height, slope);
        }
        assert_eq!(calm(BACK.0), 0.0);
        assert_eq!(calm(BACK.1), 1.0);
    }
}
