//! Trees, pools and reeds: what grows where, and what keeps clear of what.

use super::*;
use crate::fixtures::laid_out_by;
use crate::kinds::rules;
use crate::layout::path::CrossingKind;
use crate::layout::TreeClass;
use crate::meet::Border;
use crate::parallel::in_parallel;
use crate::random::cell_unit;

/// A map with every kind that grows trees, holds pools or has water in it.
fn wet_map(seed: u64) -> TileMap {
    TileMap::arranged(
        &crate::Picks::new(&[
            (TileKind::Pasture, 6),
            (TileKind::Wood, 8),
            (TileKind::Orchard, 4),
            (TileKind::Carr, 3),
            (TileKind::Heath, 4),
            (TileKind::Bog, 4),
            (TileKind::Damp, 3),
            (TileKind::Crop, 2),
            (TileKind::Sand, 2),
            (TileKind::Lake, 2),
            (TileKind::Pond, 2),
            (TileKind::Stream, 3),
            (TileKind::Ditch, 3),
            (TileKind::Canal, 2),
            (TileKind::Dike, 3),
        ]),
        seed,
    )
    .unwrap()
}

/// The layout of `wet_map(seed)`, made once for every test that reads it. The twelve seeds are made
/// at the same time, whichever is asked for first.
fn wet_layout(seed: u64) -> &'static Layout {
    let seeds: Vec<u64> = (1..=12).collect();
    in_parallel(&seeds, |seed| wet_layout_of(*seed));
    wet_layout_of(seed)
}

fn wet_layout_of(seed: u64) -> &'static Layout {
    laid_out_by("a map of every wet kind", seed, || {
        Layout::new(&wet_map(seed), seed)
    })
}

/// The bog in pasture with no tile raised or lowered, at seeds 1 to 10, made once and at the same time.
fn plain_bogs() -> Vec<(u64, &'static Layout)> {
    let seeds: Vec<u64> = (1..=10).collect();
    in_parallel(&seeds, |seed| {
        (
            *seed,
            laid_out_by("a bog in pasture", *seed, || {
                Layout::new(&bog_in_pasture(&[]), *seed)
            }),
        )
    })
}

fn region_at(layout: &Layout, point: Point) -> Option<&Region> {
    layout
        .regions
        .iter()
        .find(|region| point.inside(&region.rings))
}

#[test]
fn trees_grow_only_where_the_kind_says_and_keep_clear() {
    let mut seen: BTreeMap<TileKind, usize> = BTreeMap::new();
    for seed in 1..=12 {
        let layout = wet_layout(seed);
        for tree in &layout.trees {
            let region = region_at(layout, tree.point)
                .unwrap_or_else(|| panic!("seed {seed}: a tree outside every region"));
            let tree_rules = rules(region.ground)
                .trees
                .unwrap_or_else(|| panic!("seed {seed}: a tree in {:?}", region.ground));
            *seen.entry(region.ground).or_default() += 1;
            // The crown is in the kind's range: halved in the scrub at the edge
            // of the patch, larger in the core, and a kind with a fringe has
            // trees only within it.
            let depth = layout.surface.depth(tree.point, region.ground);
            let (lowest, highest) = tree_rules.radius;
            let (class, factor) = if depth < tree_rules.scrub {
                (TreeClass::Scrub, 0.5)
            } else if let Some(core) = tree_rules.core.filter(|core| depth >= core.from) {
                (TreeClass::Core, core.scale)
            } else {
                (TreeClass::Plain, 1.0)
            };
            assert_eq!(tree.class, class, "seed {seed}: {tree:?}");
            assert!(
                tree.radius >= lowest * factor - 1e-9 && tree.radius <= highest * factor + 1e-9,
                "seed {seed}: {tree:?}"
            );
            if let Some(fringe) = tree_rules.fringe {
                assert!(depth <= fringe, "seed {seed}: {tree:?} at {depth}");
            }
            // Keep-clear distances.
            if let Some(path) = layout.paths.first() {
                assert!(
                    tree.point.distance_to_line(&path.line, false) > 2.5,
                    "seed {seed}: on the path"
                );
            }
            for line in &layout.lines {
                let wanted = line.width / 2.0 + if line.family.is_walkable() { 1.0 } else { 2.5 };
                assert!(
                    tree.point.distance_to_line(&line.points, line.closed) > wanted,
                    "seed {seed}: too near a {:?}",
                    line.kind
                );
            }
            for pool in layout.ponds.iter().chain(&layout.pools) {
                assert!(
                    tree.point.distance(pool.centre) > pool.radius + 2.5,
                    "seed {seed}: in a pool"
                );
            }
        }
    }
    for kind in [
        TileKind::Wood,
        TileKind::Orchard,
        TileKind::Carr,
        TileKind::Heath,
    ] {
        assert!(
            seen.get(&kind).copied().unwrap_or(0) > 10,
            "{kind:?}: {seen:?}"
        );
    }
}

#[test]
fn no_tree_stands_in_pasture_crop_or_sand() {
    let map = TileMap::parse("pa pa cr cr sa sa\n pa pa cr cr sa sa\npa pa cr cr sa sa\n").unwrap();
    for seed in 1..=5 {
        assert!(Layout::new(&map, seed).trees.is_empty());
    }
}

#[test]
fn orchard_trees_stand_in_rows_within_eight_percent_of_their_cell_centre() {
    let map = surrounded(&[(Hex::new(0, 0), TileKind::Orchard)]).0;
    let mut count = 0;
    for seed in 1..=8 {
        let layout = Layout::new(&map, seed);
        for tree in &layout.trees {
            count += 1;
            let cell = 7.0;
            let middle = Point::new(
                ((tree.point.x / cell).floor() + 0.5) * cell,
                ((tree.point.y / cell).floor() + 0.5) * cell,
            );
            assert!(
                tree.point.distance(middle) <= 0.08 * cell,
                "seed {seed}: {} from the middle of its cell",
                tree.point.distance(middle)
            );
            // A full crown right to the edge: no scrub halving in an orchard.
            assert!((2.2 - 1e-9..=2.6 + 1e-9).contains(&tree.radius));
        }
    }
    assert!(count > 20, "only {count} orchard trees");
}

#[test]
fn wood_trees_are_where_their_cell_puts_them_whatever_the_map() {
    let mut woods = 0;
    for seed in 1..=6 {
        let layout = wet_layout(seed);
        for tree in &layout.trees {
            let Some(region) = region_at(layout, tree.point) else {
                continue;
            };
            if region.ground != TileKind::Wood {
                continue;
            }
            woods += 1;
            let across = (tree.point.x / 4.5).floor() as i64;
            let up = (tree.point.y / 4.5).floor() as i64;
            let expected = Point::new(
                (across as f64 + cell_unit(seed, across, up, 0x7472_6565_0001)) * 4.5,
                (up as f64 + cell_unit(seed, across, up, 0x7472_6565_0002)) * 4.5,
            );
            assert!(tree.point.distance(expected) < 1e-9);
            // Scrub at the edge is half a crown, the core is a third larger.
            assert!((1.0..5.2 + 1e-9).contains(&tree.radius));
        }
    }
    assert!(woods > 100, "only {woods} wood trees");
}

#[test]
fn the_same_cell_gives_the_same_tree_in_a_bigger_map() {
    let small = TileMap::parse("wo wo\n wo wo\n").unwrap();
    let big = TileMap::parse("wo wo wo wo\n wo wo wo wo\nwo wo wo wo\n").unwrap();
    let small_layout = Layout::new(&small, 3);
    let big_layout = Layout::new(&big, 3);
    // The maps are drawn from the same origin, so the same cells lie in both:
    // trees of the small map are in the big one too, point for point.
    let found = small_layout
        .trees
        .iter()
        .filter(|tree| {
            big_layout
                .trees
                .iter()
                .any(|other| other.point == tree.point)
        })
        .count();
    assert!(found > 0);
}

#[test]
fn every_bog_and_damp_pool_is_inside_its_kind_clear_of_the_path_and_the_trees() {
    let (mut bog_pools, mut damp_pools) = (0, 0);
    for seed in 1..=12 {
        let layout = wet_layout(seed);
        for pool in &layout.pools {
            match pool.source {
                TileKind::Bog => bog_pools += 1,
                TileKind::Damp => damp_pools += 1,
                other => panic!("seed {seed}: a pool made by {other:?}"),
            }
            let pool_rules = rules(pool.source).pools.unwrap();
            // A round pool has the kind's radius; a long pool (damp ground by open water) has
            // half its length for a radius, and its length is the kind's, or 4.5 times its width.
            let round =
                (pool_rules.radius.0 - 1e-9..=pool_rules.radius.1 + 1e-9).contains(&pool.radius);
            let long = pool_rules.troughs.is_some_and(|troughs| {
                let longest = troughs.length.1.max(4.5 * troughs.width.1);
                (troughs.length.0 / 2.0 - 1e-9..=longest / 2.0 + 1e-9).contains(&pool.radius)
            });
            assert!(
                round || long,
                "seed {seed}: a pool of radius {}",
                pool.radius
            );
            assert!(
                layout
                    .regions
                    .iter()
                    .any(|region| region.ground == pool.source && pool.centre.inside(&region.rings)),
                "seed {seed}: a {:?} pool outside its region",
                pool.source
            );
            if let Some(path) = layout.paths.first() {
                assert!(
                    pool.centre.distance_to_line(&path.line, false) >= 2.5 + pool.radius - 1e-9,
                    "seed {seed}: a pool on the path"
                );
            }
            for tree in &layout.trees {
                assert!(
                    tree.point.distance(pool.centre) > pool.radius,
                    "seed {seed}"
                );
            }
        }
    }
    assert!(bog_pools > 5, "only {bog_pools} bog pools");
    assert!(damp_pools > 5, "only {damp_pools} damp puddles");
}

#[test]
fn a_pool_is_a_warped_circle_like_a_pond() {
    let layout = wet_layout(2);
    let pool = layout.pools.first().expect("a pool");
    let nearest_to_centre = pool
        .outline
        .iter()
        .map(|point| point.distance(pool.centre))
        .fold(f64::INFINITY, f64::min);
    let farthest = pool
        .outline
        .iter()
        .map(|point| point.distance(pool.centre))
        .fold(0.0, f64::max);
    // Warped, but still about a circle of its radius (the warp is a few metres).
    assert!(nearest_to_centre > pool.radius - 1.5, "{nearest_to_centre}");
    assert!(farthest < pool.radius + 1.5, "{farthest}");
}

#[test]
fn every_reed_clump_stands_by_water_and_clear_of_the_path_and_the_bridges() {
    let mut reeds = 0;
    for seed in 1..=12 {
        let layout = wet_layout(seed);
        for reed in &layout.reeds {
            reeds += 1;
            let by_line = layout
                .lines
                .iter()
                .filter(|line| line.family.is_water())
                .any(|line| {
                    reed.distance_to_line(&line.points, line.closed) <= line.width / 2.0 + 1.5
                });
            let by_pond = layout
                .ponds
                .iter()
                .any(|pond| reed.distance_to_line(&pond.outline, true) <= 1.5);
            let by_shore = layout
                .chains
                .iter()
                .filter(|chain| chain.border == Some(Border::Reeds))
                .any(|chain| reed.distance_to_line(&chain.line, chain.closed) <= 1.5);
            assert!(
                by_line || by_pond || by_shore,
                "seed {seed}: {reed:?} is by no water"
            );
            if let Some(path) = layout.paths.first() {
                assert!(
                    reed.distance_to_line(&path.line, false) >= 2.0,
                    "seed {seed}"
                );
                for crossing in &path.crossings {
                    if matches!(crossing.kind, CrossingKind::Bridge { .. }) {
                        assert!(reed.distance(crossing.point) >= 3.0, "seed {seed}");
                    }
                }
            }
            assert!(
                !layout.regions.iter().any(|region| {
                    region.ground == TileKind::Lake && reed.inside(&region.rings)
                }),
                "seed {seed}: reeds in a lake"
            );
        }
    }
    assert!(reeds > 50, "only {reeds} reed clumps");
}

#[test]
fn a_map_with_no_water_has_no_reeds_and_a_lake_alone_has_reeds_on_its_shore() {
    let dry = TileMap::parse("pa he\n wo cr\n").unwrap();
    assert!(Layout::new(&dry, 1).reeds.is_empty());
    let (map, _) = surrounded(&[(Hex::new(0, 0), TileKind::Lake)]);
    let layout = Layout::new(&map, 1);
    assert_eq!(layout.chains[0].border, Some(Border::Reeds));
    assert!(layout.reeds.len() > 10);
}

#[test]
fn a_tree_is_as_tall_as_its_crown_is_big_within_the_height_of_its_kind() {
    // The heights the vocabulary gives each kind that grows trees, in metres.
    for (kind, height) in [
        (TileKind::Wood, (10.0, 18.0)),
        (TileKind::Carr, (8.0, 12.0)),
        (TileKind::Orchard, (5.5, 6.5)),
        (TileKind::Heath, (6.0, 9.0)),
        (TileKind::Bog, (6.0, 9.0)),
    ] {
        assert_eq!(rules(kind).trees.unwrap().height, height, "{kind:?}");
    }
    let (mut scrub, mut core, mut plain, mut row) = (0, 0, 0, 0);
    for seed in 1..=12 {
        let layout = wet_layout(seed);
        for tree in &layout.trees {
            if tree.class == TreeClass::Row {
                assert_eq!(tree.height, 4.0, "a pollard willow");
                row += 1;
                continue;
            }
            let region = region_at(layout, tree.point).unwrap();
            let tree_rules = rules(region.ground).trees.unwrap();
            // The crown, and the height with it, as the kind's cell value puts it
            // between its two ends, then scaled the way the class of tree scales both.
            let factor = match tree.class {
                TreeClass::Scrub => 0.5,
                TreeClass::Core => tree_rules.core.unwrap().scale,
                TreeClass::Plain => 1.0,
                TreeClass::Row => unreachable!(),
            };
            let (smallest, largest) = tree_rules.radius;
            let place = (tree.radius / factor - smallest) / (largest - smallest);
            let (shortest, tallest) = tree_rules.height;
            let share = match tree.class {
                TreeClass::Scrub => 0.4,
                _ => factor,
            };
            let expected = (shortest + place * (tallest - shortest)) * share;
            assert!(
                (tree.height - expected).abs() < 1e-9,
                "seed {seed}: {tree:?} should be {expected}"
            );
            match tree.class {
                TreeClass::Scrub => scrub += 1,
                TreeClass::Core => core += 1,
                TreeClass::Plain => plain += 1,
                TreeClass::Row => {}
            }
        }
    }
    // The maps hold every sort of tree, or the test would say nothing of it.
    assert!(scrub > 0 && core > 0 && plain > 0, "{scrub} {core} {plain}");
    let (map, _) = surrounded(&[
        (Hex::new(0, 0), TileKind::Willows),
        (Hex::new(1, 0), TileKind::Willows),
    ]);
    row += Layout::new(&map, 1)
        .trees
        .iter()
        .filter(|tree| tree.class == TreeClass::Row)
        .count();
    assert!(row > 0);
}

/// Nineteen tiles of bog (rows of 3, 4, 5, 4 and 3) in a ring of pasture, with
/// `marks` written on the bog: the first nineteen hexes of the spiral are the
/// bog, the next eighteen the pasture.
fn bog_in_pasture(marks: &[(usize, crate::lift::Lift)]) -> TileMap {
    let tiles: std::collections::BTreeMap<Hex, crate::api::Tile> = crate::hex::spiral(37)
        .into_iter()
        .enumerate()
        .map(|(index, hex)| {
            let kind = if index < 19 {
                TileKind::Bog
            } else {
                TileKind::Pasture
            };
            let lift = marks
                .iter()
                .find(|(marked, _)| *marked == index)
                .map(|(_, lift)| *lift);
            (hex, crate::api::Tile { kind, lift })
        })
        .collect();
    TileMap::from_tiles(tiles)
}

#[test]
fn a_bogs_pools_are_in_the_middle_of_it_and_a_large_bog_has_as_many_as_before() {
    let (mut total, mut deep) = (0, 0);
    for (seed, layout) in plain_bogs() {
        for pool in layout
            .pools
            .iter()
            .filter(|pool| pool.source == TileKind::Bog)
        {
            let depth = layout.surface.depth(pool.centre, TileKind::Bog);
            assert!(depth >= 3.0, "seed {seed}: a pool {depth} m from the edge");
            // The pool lies wholly inside the bog, with ground round it.
            assert!(
                depth >= pool.radius + 1.0,
                "seed {seed}: {depth} for a radius of {}",
                pool.radius
            );
            total += 1;
            deep += usize::from(depth > 8.0);
        }
    }
    // Measured over these ten seeds: 264 pools when they lay anywhere in the
    // bog at a chance of 0.35 (195 deeper than 8 m, 24 nearer than 3 m), and 268
    // at 0.47 scaled by a smoothstep of the depth to 12 m (252 deeper than 8 m, none nearer than 3 m).
    assert!((220..=320).contains(&total), "{total} pools");
    assert!(
        deep * 10 >= total * 7,
        "{deep} of {total} are deeper than 8 m"
    );
}

#[test]
fn a_pool_lies_level_on_ground_that_is_raised_and_lowered() {
    use crate::lift::Lift;
    // Raised bog tiles beside plain ones, and lowered, with the ground sloping between.
    let marks: Vec<(usize, Lift)> = (0..19)
        .filter(|index| index % 3 != 0)
        .map(|index| {
            (
                index,
                if index % 2 == 0 {
                    Lift::Raised
                } else {
                    Lift::Lowered
                },
            )
        })
        .collect();
    let (mut marked_pools, mut plain_pools, mut checked) = (0, 0, 0);
    let seeds: Vec<u64> = (1..=10).collect();
    let marked_layouts = in_parallel(&seeds, |seed| Layout::new(&bog_in_pasture(&marks), *seed));
    for ((seed, plain), marked) in plain_bogs().into_iter().zip(&marked_layouts) {
        plain_pools += plain.pools.len();
        marked_pools += marked.pools.len();
        for pool in &marked.pools {
            let middle = marked.surface.height_near(pool.centre);
            for point in &pool.outline {
                let span = (marked.surface.height_near(*point) - middle).abs();
                assert!(span <= 0.3 + 1e-9, "seed {seed}: a pool spans {span} m");
                checked += 1;
            }
        }
    }
    assert!(checked > 500, "{checked}");
    // The slopes cost pools: some places are not level.
    assert!(
        marked_pools < plain_pools,
        "{marked_pools} against {plain_pools}"
    );
}
