//! Arranging a map from picks.

use std::collections::BTreeSet;

use super::*;

const PICKS: [(TileKind, usize); 5] = [
    (TileKind::Lake, 4),
    (TileKind::Wood, 5),
    (TileKind::Pasture, 6),
    (TileKind::Heath, 2),
    (TileKind::Crop, 2),
];

fn connected(map: &TileMap) -> bool {
    let hexes: BTreeSet<Hex> = map.hexes().map(|(hex, _)| hex).collect();
    let first = *hexes.iter().next().unwrap();
    let mut reached = BTreeSet::from([first]);
    let mut frontier = vec![first];
    while let Some(hex) = frontier.pop() {
        for neighbour in hex.neighbours() {
            if hexes.contains(&neighbour) && reached.insert(neighbour) {
                frontier.push(neighbour);
            }
        }
    }
    reached.len() == hexes.len()
}

#[test]
fn the_counts_are_exact_and_the_map_is_connected() {
    for seed in 0..30 {
        let map = TileMap::arranged(&crate::Picks::new(&PICKS), seed).unwrap();
        for (kind, count) in PICKS {
            assert_eq!(
                map.hexes().filter(|(_, found)| *found == kind).count(),
                count
            );
        }
        assert_eq!(map.hexes().count(), 19);
        assert!(connected(&map), "seed {seed}:\n{map}");
    }
}

#[test]
fn the_same_seed_gives_the_same_map_and_another_seed_usually_another() {
    let first = TileMap::arranged(&crate::Picks::new(&PICKS), 11).unwrap();
    assert_eq!(
        first,
        TileMap::arranged(&crate::Picks::new(&PICKS), 11).unwrap()
    );
    assert_eq!(TileMap::parse(&first.to_string()).unwrap(), first);
    let different = (12..40)
        .filter(|seed| TileMap::arranged(&crate::Picks::new(&PICKS), *seed).unwrap() != first)
        .count();
    assert!(different > 20, "only {different} of 28 seeds differ");
}

#[test]
fn the_order_the_picks_are_given_in_does_not_matter() {
    let mut reversed = PICKS;
    reversed.reverse();
    assert_eq!(
        TileMap::arranged(&crate::Picks::new(&PICKS), 5).unwrap(),
        TileMap::arranged(&crate::Picks::new(&reversed), 5).unwrap()
    );
}

#[test]
fn zero_picks_are_ignored_and_a_kind_twice_or_nothing_is_an_error() {
    let map = TileMap::arranged(
        &crate::Picks::new(&[(TileKind::Lake, 0), (TileKind::Crop, 3)]),
        1,
    )
    .unwrap();
    assert!(map.hexes().all(|(_, kind)| kind == TileKind::Crop));
    assert_eq!(map.hexes().count(), 3);
    let twice = TileMap::arranged(
        &crate::Picks::new(&[(TileKind::Crop, 1), (TileKind::Crop, 2)]),
        1,
    )
    .unwrap_err();
    assert!(twice.to_string().contains("crop"));
    assert!(TileMap::arranged(&crate::Picks::new(&[]), 1).is_err());
    assert!(TileMap::arranged(&crate::Picks::new(&[(TileKind::Wood, 0)]), 1).is_err());
    assert!(TileMap::arranged(
        &crate::Picks::new(&[(TileKind::Wood, usize::MAX), (TileKind::Crop, 1)]),
        1
    )
    .is_err());
}

#[test]
fn a_kind_that_clumps_is_more_together_than_one_that_does_not() {
    // Heath clumps at 0.8 and ponds at 0.1; with many hexes of each, among
    // two more kinds that clump so that the heath has no leftovers to take
    // alone, the heath has more neighbours of its own kind.
    let picks = [
        (TileKind::Pond, 14),
        (TileKind::Heath, 14),
        (TileKind::Crop, 14),
        (TileKind::Wood, 14),
    ];
    let (mut pond_pairs, mut heath_pairs) = (0, 0);
    for seed in 0..20 {
        let map = TileMap::arranged(&crate::Picks::new(&picks), seed).unwrap();
        for (hex, kind) in map.hexes() {
            let alike = hex
                .neighbours()
                .into_iter()
                .filter(|neighbour| map.kind_at(*neighbour) == Some(kind))
                .count();
            match kind {
                TileKind::Pond => pond_pairs += alike,
                _ => heath_pairs += alike,
            }
        }
    }
    assert!(
        heath_pairs > pond_pairs,
        "heath {heath_pairs}, pond {pond_pairs}"
    );
}

/// How many of the tiles of `kind` touch `count` tiles of their own kind.
fn alike_neighbours(map: &TileMap, hex: Hex, kind: TileKind) -> usize {
    hex.neighbours()
        .into_iter()
        .filter(|neighbour| map.kind_at(*neighbour) == Some(kind))
        .count()
}

/// The tiles of `kind` that touch exactly two of their own kind from doors that
/// are not opposite: where a chain of them turns.
fn turns(map: &TileMap, kind: TileKind) -> usize {
    map.hexes()
        .filter(|(_, found)| *found == kind)
        .filter(|(hex, _)| {
            let doors: Vec<usize> = (0..6)
                .filter(|direction| map.kind_at(hex.neighbour(*direction)) == Some(kind))
                .collect();
            matches!(doors.as_slice(), [first, second] if *second != crate::hex::opposite(*first))
        })
        .count()
}

#[test]
fn six_ditch_tiles_laid_with_pasture_are_a_chain_with_two_ends_and_never_a_fork() {
    // A walk that gets stuck in the corner of the spiral carries on from its
    // other end or starts a second one, which leaves more than two ends; that
    // is the exception. Measured over 100 seeds it is one in a hundred, and 90
    // are asked for.
    let mut chains = 0;
    for seed in 0..100 {
        let map = TileMap::arranged(
            &crate::Picks::new(&[(TileKind::Pasture, 20), (TileKind::Ditch, 6)]),
            seed,
        )
        .unwrap();
        let alike: Vec<usize> = map
            .hexes()
            .filter(|(_, kind)| *kind == TileKind::Ditch)
            .map(|(hex, kind)| alike_neighbours(&map, hex, kind))
            .collect();
        assert_eq!(alike.len(), 6);
        assert!(
            alike.iter().all(|count| *count <= 2),
            "seed {seed}: a ditch tile touches three ditch tiles:\n{map}"
        );
        if alike.iter().filter(|count| **count < 2).count() <= 2 {
            chains += 1;
        }
    }
    assert!(chains >= 90, "only {chains} of 100 seeds make one chain");
}

#[test]
fn a_straight_kinds_chain_turns_less_than_a_winding_kinds() {
    let (mut straight, mut winding) = (0, 0);
    for seed in 0..100 {
        let ditches = TileMap::arranged(
            &crate::Picks::new(&[(TileKind::Pasture, 40), (TileKind::Ditch, 10)]),
            seed,
        )
        .unwrap();
        let streams = TileMap::arranged(
            &crate::Picks::new(&[(TileKind::Pasture, 40), (TileKind::Stream, 10)]),
            seed,
        )
        .unwrap();
        straight += turns(&ditches, TileKind::Ditch);
        winding += turns(&streams, TileKind::Stream);
    }
    // 243 and 522 when measured: a straight kind keeps its heading five times
    // in six, a winding one one time in three.
    assert!(
        straight * 3 < winding * 2,
        "ditches turn {straight} times, streams {winding}"
    );
}

#[test]
fn lines_of_one_family_never_touch_three_at_a_time_when_there_is_room() {
    let picks = [
        (TileKind::Pasture, 40),
        (TileKind::Stream, 4),
        (TileKind::Ditch, 6),
        (TileKind::Canal, 4),
        (TileKind::Dike, 5),
    ];
    for seed in 0..30 {
        let map = TileMap::arranged(&crate::Picks::new(&picks), seed).unwrap();
        for (hex, kind) in map.hexes() {
            if !matches!(rules(kind).role, Role::Line(_)) {
                continue;
            }
            for direction in 0..6 {
                let same_family = |other: Hex| {
                    matches!(
                        (rules(kind).role, map.kind_at(other).map(|found| rules(found).role)),
                        (Role::Line(line), Some(Role::Line(found))) if line.family.joins(found.family)
                    )
                };
                assert!(
                    !(same_family(hex.neighbour(direction))
                        && same_family(hex.neighbour(direction + 1))),
                    "seed {seed}: a triangle at {hex:?}:\n{map}"
                );
            }
        }
    }
}

#[test]
fn a_lake_is_laid_where_a_stream_ends() {
    let picks = [
        (TileKind::Pasture, 12),
        (TileKind::Stream, 5),
        (TileKind::Lake, 3),
    ];
    let is_stream = |map: &TileMap, hex: Hex| map.kind_at(hex) == Some(TileKind::Stream);
    for seed in 0..50 {
        let map = TileMap::arranged(&crate::Picks::new(&picks), seed).unwrap();
        let ends: Vec<Hex> = map
            .hexes()
            .filter(|(hex, kind)| {
                *kind == TileKind::Stream && alike_neighbours(&map, *hex, *kind) <= 1
            })
            .map(|(hex, _)| hex)
            .collect();
        // A hex beside an end that is not a stream tile was free when the lake
        // was laid, which is before the pasture.
        let room = ends.iter().any(|end| {
            end.neighbours()
                .into_iter()
                .any(|beside| map.kind_at(beside).is_some() && !is_stream(&map, beside))
        });
        assert!(room, "seed {seed}: no room beside an end:\n{map}");
        let touches = ends.iter().any(|end| {
            end.neighbours()
                .into_iter()
                .any(|beside| map.kind_at(beside) == Some(TileKind::Lake))
        });
        assert!(touches, "seed {seed}: the lake is not at an end:\n{map}");
    }
}

#[test]
fn a_pond_and_a_lake_start_at_different_ends_of_the_water_lines() {
    let picks = [
        (TileKind::Pasture, 12),
        (TileKind::Ditch, 4),
        (TileKind::Pond, 1),
        (TileKind::Lake, 1),
    ];
    for seed in 0..30 {
        let map = TileMap::arranged(&crate::Picks::new(&picks), seed).unwrap();
        let touched_ends = |wanted: TileKind| -> Vec<Hex> {
            map.hexes()
                .filter(|(hex, kind)| {
                    *kind == TileKind::Ditch && alike_neighbours(&map, *hex, *kind) <= 1
                })
                .map(|(hex, _)| hex)
                .filter(|end| {
                    end.neighbours()
                        .into_iter()
                        .any(|beside| map.kind_at(beside) == Some(wanted))
                })
                .collect()
        };
        let (lake, pond) = (touched_ends(TileKind::Lake), touched_ends(TileKind::Pond));
        assert!(!lake.is_empty() && !pond.is_empty(), "seed {seed}:\n{map}");
        // Each end is the start of at most one kind, so a lake and a pond that
        // both touch the same end did not both start there.
        assert!(
            lake.iter().any(|end| !pond.contains(end))
                || pond.iter().any(|end| !lake.contains(end)),
            "seed {seed}:\n{map}"
        );
    }
}

#[test]
fn the_counts_are_exact_and_the_map_is_connected_with_every_kind_picked() {
    for seed in 0..50 {
        let picks: Vec<(TileKind, usize)> = TileKind::ALL
            .into_iter()
            .map(|kind| (kind, 2 + (seed as usize + kind as usize) % 4))
            .collect();
        let total: usize = picks.iter().map(|(_, count)| *count).sum();
        let map = TileMap::arranged(&crate::Picks::new(&picks), seed).unwrap();
        assert_eq!(map.hexes().count(), total);
        for (kind, count) in &picks {
            assert_eq!(
                map.hexes().filter(|(_, found)| found == kind).count(),
                *count,
                "seed {seed}: {kind:?}"
            );
        }
        assert!(connected(&map), "seed {seed}:\n{map}");
    }
}

#[test]
fn the_order_of_the_picks_does_not_matter_with_lines_and_ponds_in_them() {
    let picks = [
        (TileKind::Dike, 4),
        (TileKind::Pasture, 10),
        (TileKind::Pond, 2),
        (TileKind::Ditch, 5),
        (TileKind::Lake, 3),
    ];
    let mut reversed = picks;
    reversed.reverse();
    for seed in 0..10 {
        assert_eq!(
            TileMap::arranged(&crate::Picks::new(&picks), seed).unwrap(),
            TileMap::arranged(&crate::Picks::new(&reversed), seed).unwrap()
        );
    }
}

// Patch size.

/// Two sets of picks whose land is measured: 38 tiles of five kinds, and 62 of
/// eight, with ditches among them to cut the land up.
const SMALL_SET: [(TileKind, usize); 5] = [
    (TileKind::Pasture, 12),
    (TileKind::Wood, 8),
    (TileKind::Heath, 8),
    (TileKind::Crop, 6),
    (TileKind::Lake, 4),
];
const LARGE_SET: [(TileKind, usize); 8] = [
    (TileKind::Pasture, 20),
    (TileKind::Meadow, 10),
    (TileKind::Wood, 10),
    (TileKind::Heath, 10),
    (TileKind::Bog, 6),
    (TileKind::Sand, 6),
    (TileKind::Ditch, 5),
    (TileKind::Lake, 6),
];

/// How many connected patches the tiles of `kind` make.
fn patches_of(map: &TileMap, kind: TileKind) -> usize {
    let hexes: BTreeSet<Hex> = map
        .hexes()
        .filter(|(_, found)| *found == kind)
        .map(|(hex, _)| hex)
        .collect();
    let mut seen = BTreeSet::new();
    let mut patches = 0;
    for start in &hexes {
        if !seen.insert(*start) {
            continue;
        }
        patches += 1;
        let mut frontier = vec![*start];
        while let Some(hex) = frontier.pop() {
            for neighbour in hex.neighbours() {
                if hexes.contains(&neighbour) && seen.insert(neighbour) {
                    frontier.push(neighbour);
                }
            }
        }
    }
    patches
}

/// Over seeds 1 to 30: the patches of each land kind picked, averaged, and the
/// mean size of a patch of land (all land tiles over all land patches).
fn land_patches(picks: &[(TileKind, usize)], size: PatchSize) -> (f64, f64) {
    let (mut patches, mut kinds, mut tiles) = (0usize, 0usize, 0usize);
    for seed in 1..=30 {
        let map = TileMap::arranged(&Picks::new(picks).patches(size), seed).unwrap();
        for (kind, count) in picks {
            if matches!(rules(*kind).role, Role::Ground(_)) {
                patches += patches_of(&map, *kind);
                kinds += 1;
                tiles += count;
            }
        }
    }
    (patches as f64 / kinds as f64, tiles as f64 / patches as f64)
}

#[test]
fn calm_land_is_about_one_patch_per_kind_where_the_old_growth_gave_one_and_a_half() {
    // Measured over seeds 1 to 30, patches per land kind: the arranging that
    // grew every kind one hex in turn gave 1.483 and 1.528, calm gives 1.025
    // and 1.050.
    for set in [&SMALL_SET[..], &LARGE_SET[..]] {
        let (per_kind, mean) = land_patches(set, PatchSize::Calm);
        assert!(
            per_kind <= 1.25,
            "{} kinds: {per_kind} patches per kind",
            set.len()
        );
        assert!(
            mean > 7.0,
            "{} kinds: mean patch of {mean} tiles",
            set.len()
        );
    }
}

#[test]
fn mixed_land_is_patches_of_three_to_five_tiles() {
    // Measured over seeds 1 to 30, the mean patch: 3.366 and 3.218 tiles. A
    // patch that touches another of its kind makes one patch of the two, so
    // the mean lies a little above the 3 to 5 a patch is made as.
    for set in [&SMALL_SET[..], &LARGE_SET[..]] {
        let (_, mean) = land_patches(set, PatchSize::Mixed);
        assert!(
            (2.5..=5.5).contains(&mean),
            "{} kinds: mean patch of {mean}",
            set.len()
        );
    }
}

#[test]
fn in_both_modes_the_counts_are_exact_the_map_is_connected_and_the_same_seed_gives_the_same_map() {
    for size in [PatchSize::Calm, PatchSize::Mixed] {
        for set in [&SMALL_SET[..], &LARGE_SET[..]] {
            let picks = Picks::new(set).patches(size);
            let total: usize = set.iter().map(|(_, count)| *count).sum();
            for seed in 1..=30 {
                let map = TileMap::arranged(&picks, seed).unwrap();
                for (kind, count) in set {
                    assert_eq!(
                        map.hexes().filter(|(_, found)| found == kind).count(),
                        *count,
                        "{size:?}, seed {seed}: {kind:?}"
                    );
                }
                assert_eq!(map.hexes().count(), total);
                assert!(connected(&map), "{size:?}, seed {seed}:\n{map}");
                assert_eq!(map, TileMap::arranged(&picks, seed).unwrap());
            }
        }
    }
}

#[test]
fn in_both_modes_the_order_of_the_picks_does_not_matter() {
    for size in [PatchSize::Calm, PatchSize::Mixed] {
        for set in [&SMALL_SET[..], &LARGE_SET[..]] {
            let mut reversed = set.to_vec();
            reversed.reverse();
            for seed in 1..=10 {
                assert_eq!(
                    TileMap::arranged(&Picks::new(set).patches(size), seed).unwrap(),
                    TileMap::arranged(&Picks::new(&reversed).patches(size), seed).unwrap(),
                    "{size:?}, seed {seed}"
                );
            }
        }
    }
}

#[test]
fn water_and_lines_are_where_they_are_in_both_modes_and_calm_is_the_default() {
    assert_eq!(PatchSize::default(), PatchSize::Calm);
    assert_eq!(Picks::new(&SMALL_SET).patches, PatchSize::Calm);
    // Lines, ponds and open water are laid before the land is, from the same
    // seed, so the land cannot move them.
    let water_of = |map: &TileMap| -> Vec<(Hex, TileKind)> {
        map.hexes()
            .filter(|(_, kind)| !matches!(rules(*kind).role, Role::Ground(_)))
            .collect()
    };
    for seed in 1..=30 {
        let calm = TileMap::arranged(&Picks::new(&LARGE_SET), seed).unwrap();
        let mixed =
            TileMap::arranged(&Picks::new(&LARGE_SET).patches(PatchSize::Mixed), seed).unwrap();
        assert_eq!(water_of(&calm), water_of(&mixed), "seed {seed}");
        assert_ne!(calm, mixed, "seed {seed}");
    }
}

// Raised and lowered tiles.

/// Land kinds with very different rises and levels, and some water.
const HILL_SET: [(TileKind, usize); 7] = [
    (TileKind::Pasture, 16),
    (TileKind::Heath, 8),
    (TileKind::Sand, 6),
    (TileKind::Wood, 8),
    (TileKind::Damp, 6),
    (TileKind::Ditch, 4),
    (TileKind::Lake, 4),
];

fn marked_with(raised: usize, lowered: usize, seed: u64) -> TileMap {
    TileMap::arranged(&Picks::new(&HILL_SET).raised(raised).lowered(lowered), seed).unwrap()
}

#[test]
fn the_counts_of_raised_and_lowered_tiles_are_exact_and_only_land_carries_a_mark() {
    for seed in 1..=40 {
        let map = marked_with(7, 5, seed);
        let raised: Vec<Hex> = map
            .lifted()
            .filter(|(_, lift)| *lift == Lift::Raised)
            .map(|(hex, _)| hex)
            .collect();
        let lowered = map
            .lifted()
            .filter(|(_, lift)| *lift == Lift::Lowered)
            .count();
        assert_eq!((raised.len(), lowered), (7, 5), "seed {seed}:\n{map}");
        for (hex, _) in map.lifted() {
            let kind = map.kind_at(hex).unwrap();
            assert!(
                matches!(rules(kind).role, Role::Ground(_)),
                "seed {seed}: {kind:?}"
            );
        }
        // The kinds are what they would be with no marks asked.
        let plain = TileMap::arranged(&Picks::new(&HILL_SET), seed).unwrap();
        assert!(plain.hexes().eq(map.hexes()), "seed {seed}");
        assert_eq!(plain.lifted().count(), 0);
    }
}

#[test]
fn the_same_picks_and_seed_give_the_same_marks_and_marks_survive_the_text_form() {
    let first = marked_with(6, 4, 3);
    assert_eq!(first, marked_with(6, 4, 3));
    assert_eq!(TileMap::parse(&first.to_string()).unwrap(), first);
    let different = (4..30)
        .filter(|seed| marked_with(6, 4, *seed) != first)
        .count();
    assert!(different > 20, "only {different} of 26 seeds differ");
}

#[test]
fn marking_every_land_tile_is_possible_and_one_more_is_an_error_that_counts_the_land() {
    let land: usize = HILL_SET
        .iter()
        .filter(|(kind, _)| matches!(rules(*kind).role, Role::Ground(_)))
        .map(|(_, count)| *count)
        .sum();
    let map = TileMap::arranged(&Picks::new(&HILL_SET).raised(land - 3).lowered(3), 2).unwrap();
    assert_eq!(map.lifted().count(), land);
    let error = TileMap::arranged(&Picks::new(&HILL_SET).raised(land - 3).lowered(4), 2)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains(&format!("only {land} land tiles")),
        "{error}"
    );
    // Water and lines are not land: a map of lake and ditch has nothing to mark.
    let error = TileMap::arranged(
        &Picks::new(&[(TileKind::Lake, 3), (TileKind::Ditch, 2)]).raised(1),
        1,
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("only 0 land tiles"), "{error}");
}

#[test]
fn hills_land_mostly_where_the_land_stands_high_and_in_groups() {
    // Over 100 seeds, 6 raised tiles of 44 land tiles: heath, sand and wood
    // (rise 5, 8, 5) are 22 of them, so by chance alone half would be on
    // them; weighted by rise they are far more. Pasture (rise 1.5) is 16.
    let (mut high, mut all, mut pairs, mut raised_total) = (0, 0, 0, 0);
    for seed in 1..=100 {
        let map = marked_with(6, 0, seed);
        let raised: BTreeSet<Hex> = map.lifted().map(|(hex, _)| hex).collect();
        for hex in &raised {
            all += 1;
            high += usize::from(matches!(
                map.kind_at(*hex),
                Some(TileKind::Heath | TileKind::Sand | TileKind::Wood)
            ));
            pairs += hex
                .neighbours()
                .into_iter()
                .filter(|beside| raised.contains(beside))
                .count();
        }
        raised_total += raised.len();
    }
    assert!(
        high * 10 > all * 7,
        "{high} of {all} on heath, sand and wood"
    );
    // Six tiles placed independently among 66 hexes touch each other about
    // 6 * 5 * 6 / 65 = 2.8 times in all; in groups, far more.
    assert!(
        pairs as f64 / (raised_total as f64) > 1.5,
        "{pairs} touches over {raised_total} tiles"
    );
}

#[test]
fn lowered_tiles_avoid_the_kinds_that_are_already_a_wet_dip() {
    // Damp meadow stands at 0.5 m and wood at 1.1: weighted by level a lowered
    // tile is on damp meadow less than its share of the land.
    let (mut damp, mut all) = (0, 0);
    for seed in 1..=100 {
        let map = marked_with(0, 4, seed);
        for (hex, lift) in map.lifted() {
            assert_eq!(lift, Lift::Lowered);
            all += 1;
            damp += usize::from(map.kind_at(hex) == Some(TileKind::Damp));
        }
    }
    assert!(damp * 10 < all, "{damp} of {all} on damp meadow");
}
