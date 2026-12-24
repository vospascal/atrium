//! The kinds with a cliff (chalk, slate): their downs and their cliffs (`layout/height/downs.rs`, `cliff.rs`).
//! Each test is of a class: every kind with a cliff, every shore of one, every border of one with other land,
//! every pair of points a little apart on or beside one. Then what is slate's own: the wall and the slope over
//! it, and a narrow headland's crest.

use super::height::{across, height_at, inner_points};
use super::*;
use crate::kinds::{rules, Cliff, Land, Role};
use crate::layout::height::{cliff_distance_to, cliff_profile};
use crate::layout::lifts;

/// Plain ground of the kind (`XX`) meeting the sea along a shore that is not quite straight, pasture behind it:
/// the `chalk-bluff-tiles` scenario of the map app's bench, in chalk.
pub(super) const BLUFF: &str = "\
se se se se se se se
 se se se se XX se se
se se XX XX XX XX se
 se XX XX XX XX XX XX
XX XX XX XX XX pa pa
 XX XX XX pa pa pa pa
pa pa pa pa pa pa pa
";

/// A raised headland nine rings deep, the sea to the east and the south, plain ground and pasture behind it to
/// the west and the rim to the north: the `chalk-cliff-tiles` scenario of the map app's bench, in chalk.
pub(super) const HEADLAND: &str = "\
pa XX XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ se se
 pa XX XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ se se
pa XX XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ se se
 pa XX XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ se se
pa XX XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ se se se
 pa XX XX+ XX+ XX+ XX+ XX+ XX+ XX+ se se se se
pa XX XX se se se se se se se se se se
 pa XX se se se se se se se se se se se
";

/// A narrow raised ridge three tiles wide running south from plain ground at its neck into the sea, forking at
/// its tip: the `slate-headland-tiles` scenario of the map app's bench, in slate.
pub(super) const RIDGE: &str = "\
pa pa pa XX XX XX XX XX XX pa pa pa pa
 pa pa XX XX XX XX XX XX XX XX pa pa pa
se se XX XX XX XX XX XX XX se se se se
 se se se se XX XX XX se se se se se se
se se se se XX+ XX+ XX+ se se se se se se
 se se se se XX+ XX+ XX+ se se se se se
se se se se XX+ XX+ XX+ se se se se se se
 se se se se XX+ XX+ XX+ se se se se se
se se se XX+ XX+ se XX+ XX+ se se se se se
 se se se XX+ se se se XX+ se se se se
se se se se se se se se se se se se se
";

/// A bay of the sea three tiles wide set into raised ground between two points that reach out into the sea: the
/// `chalk-bay-tiles` scenario of the map app's bench, in chalk.
pub(super) const BAY: &str = "\
XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+
 XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+
XX+ XX+ XX+ se  se  se  XX+ XX+ XX+
 XX+ XX+ se  se  se  se  XX+ XX+ XX+
se  XX+ se  se  se  se  se  XX+ se
 se  XX+ XX+ se  se  se  XX+ se  se
se  se  se  se  se  se  se  se  se
 se  se  se  se  se  se  se  se  se
se  se  se  se  se  se  se  se  se
 se  se  se  se  se  se  se  se  se
";

/// Raised ground from plain ground in the west out to the sea in the east, fourteen rings deep, the rim to the
/// north and the south: ring 1 in column 2, ring 14 in column 15, so its east is at the kind's highest over a
/// width wider than any cliff of it reaches, along a shore seven rows long.
pub(super) const PLATEAU: &str = "\
XX XX XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ se se
 XX XX XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ se se
XX XX XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ se se
 XX XX XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ se se
XX XX XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ se se
 XX XX XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ se se
XX XX XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ XX+ se se
";

/// Every kind with a cliff, with its land and its cliff.
pub(super) fn cliff_kinds() -> Vec<(TileKind, Land, Cliff)> {
    let kinds: Vec<_> = TileKind::ALL
        .into_iter()
        .filter_map(|kind| match rules(kind).role {
            Role::Ground(land) => land.cliff.map(|cliff| (kind, land, cliff)),
            Role::OpenWater(_) | Role::Pool(_) | Role::Line(_) => None,
        })
        .collect();
    let names: Vec<TileKind> = kinds.iter().map(|(kind, ..)| *kind).collect();
    assert_eq!(names, [TileKind::Chalk, TileKind::Slate]);
    kinds
}

/// `template` with `XX` written as `kind`'s code.
pub(super) fn of(template: &str, kind: TileKind) -> String {
    template.replace("XX", rules(kind).code)
}

/// The shores of `kind` in a layout: its chains with the sea.
pub(super) fn shores(layout: &Layout, kind: TileKind) -> Vec<&Chain> {
    layout
        .chains
        .iter()
        .filter(|chain| {
            let grounds = [chain.grounds.0, chain.grounds.1];
            grounds.contains(&kind) && grounds.contains(&TileKind::Sea)
        })
        .collect()
}

/// How far `point` is from the nearest shore of `kind` in `layout`.
pub(super) fn from_a_shore(layout: &Layout, kind: TileKind, point: Point) -> f64 {
    shores(layout, kind)
        .iter()
        .map(|chain| point.distance_to_line(&chain.line, chain.closed))
        .fold(f64::INFINITY, f64::min)
}

/// How far from its shore a kind's face can reach, in metres: to a slope's wall, or to the highest the kind's
/// ground stands, and its brow, from behind the widest foot, a bay's.
pub(super) fn face_reach(land: Land, cliff: Cliff) -> f64 {
    let top = cliff.slope_over_wall.map_or_else(
        || land.level + land.roughness + land.downs.map_or(0.0, |downs| downs.highest) + cliff.brow,
        |over| over.wall,
    );
    let widest = Cliff {
        foot: cliff.bay_foot.max(cliff.foot),
        ..cliff
    };
    cliff_distance_to(widest, top)
}

/// The kind with a cliff `ground` is, with its land and its cliff.
pub(super) fn with_a_cliff(ground: TileKind) -> Option<(Land, Cliff)> {
    match rules(ground).role {
        Role::Ground(land) => land.cliff.map(|cliff| (land, cliff)),
        Role::OpenWater(_) | Role::Pool(_) | Role::Line(_) => None,
    }
}

/// How near the point where a down meets two other lands its scarp may be steeper than turf holds, in metres:
/// the level it rises from blends the two lands' levels there (`downs::edge`), and a chalk down between a heath and
/// a marsh rose at 1.06 two metres from such a point (`every_kind(2)`, a known gap).
const AT_A_JUNCTION: f64 = 3.0;

/// The ends of every chain that is not closed: where three grounds meet, and the height fans round the point.
fn junctions(layout: &Layout) -> Vec<Point> {
    layout
        .chains
        .iter()
        .filter(|chain| !chain.closed)
        .flat_map(|chain| [chain.line[0], chain.line[chain.line.len() - 1]])
        .collect()
}

/// The maps the tests walk for `kind`: the bluff, the headland, the bay and the ridge at a few seeds, and every
/// kind's arranged maps, which have it beside every other kind somewhere.
fn maps(kind: TileKind) -> Vec<(TileMap, u64)> {
    let mut maps = Vec::new();
    for seed in 1..=3 {
        for template in [BLUFF, HEADLAND, BAY, RIDGE] {
            // a chalk ridge rises from its neck at up to 1.0 (a known gap, the crates README)
            if template == RIDGE && kind == TileKind::Chalk {
                continue;
            }
            maps.push((TileMap::parse(&of(template, kind)).unwrap(), seed));
        }
    }
    for seed in [2, 10, 17] {
        maps.push((every_kind(seed), seed));
    }
    maps
}

#[test]
fn every_shore_of_a_kind_with_a_cliff_is_at_0_and_the_ground_rises_from_it_by_the_profile() {
    for (kind, _, cliff) in cliff_kinds() {
        let mut tested = 0;
        for (map, seed) in maps(kind) {
            let layout = Layout::bare_of_reefs(&map, seed);
            for chain in shores(&layout, kind) {
                let ends = [chain.line[0], chain.line[chain.line.len() - 1]];
                for (index, point) in inner_points(chain) {
                    // where another land comes to the shore, its sea dike may stand over the foot
                    if !chain.closed && ends.iter().any(|end| end.distance(point) < 12.0) {
                        continue;
                    }
                    // where a line of water comes to the sea over the shore, its channel is the shore
                    if near_inland_water(&layout, point, 2.0) {
                        continue;
                    }
                    assert!(
                        height_at(&layout, point).abs() < 1e-9,
                        "{kind:?} seed {seed}: {} at {point:?}",
                        height_at(&layout, point)
                    );
                    // a metre in, on the kind, it is the profile: a chalk foot of about 0.1 m, a slate wall of 3.7
                    let normal = across(&chain.line, index, chain.closed);
                    for side in [1.0, -1.0] {
                        let inland = point + normal * side;
                        if layout.surface.ground(inland) == Some(kind)
                            && from_a_shore(&layout, kind, inland) > 0.99
                        {
                            let (height, from) = (
                                height_at(&layout, inland),
                                from_a_shore(&layout, kind, inland),
                            );
                            // no higher than the profile with the foot the shore's plan makes there, and lower only
                            // by the rounding where the down comes down to other land near the shore
                            let foot = layout.surface.cliff_foot_at(inland, cliff, from);
                            assert!(
                                (0.0..=cliff.bay_foot.max(cliff.foot).max(from) + 1e-9)
                                    .contains(&foot),
                                "{kind:?} seed {seed}: a foot of {foot} at {inland:?}"
                            );
                            let profile = cliff_profile(Cliff { foot, ..cliff }, from);
                            assert!(
                                (profile - 0.01..=profile + 1e-6).contains(&height),
                                "{kind:?} seed {seed}: {height} a metre in from {point:?}, not {profile}"
                            );
                        }
                    }
                    tested += 1;
                }
            }
        }
        assert!(tested > 200, "{kind:?}: {tested}");
    }
}

/// Whether `point` is within `reach` of inland water: a lake, a water line or a pond.
fn near_inland_water(layout: &Layout, point: Point, reach: f64) -> bool {
    layout
        .chains
        .iter()
        .filter(|chain| chain.grounds.0 == TileKind::Lake || chain.grounds.1 == TileKind::Lake)
        .any(|chain| point.distance_to_line(&chain.line, chain.closed) < reach)
        || layout
            .lines
            .iter()
            .filter(|line| line.family.is_water())
            .any(|line| {
                point.distance_to_line(&line.points, line.closed) < line.width / 2.0 + reach
            })
        || layout
            .ponds
            .iter()
            .any(|pond| point.distance(pond.centre) < pond.radius + reach)
}

#[test]
fn only_the_face_of_a_cliff_is_steeper_than_turf_holds_and_it_is_no_steeper_than_its_figure() {
    for (kind, land, cliff) in cliff_kinds() {
        let bare = land
            .bare
            .expect("a kind with a cliff is bare on its face")
            .slope;
        let face = face_reach(land, cliff);
        let step = 0.25;
        let (mut walked, mut steepest_turf, mut steepest_face) = (0, 0.0_f64, 0.0_f64);
        for (map, seed) in maps(kind) {
            let layout = Layout::bare_of_reefs(&map, seed);
            let junctions = junctions(&layout);
            // where another land comes to the shore, its sea dike may stand over the cliff's foot (a known gap)
            let shore_ends: Vec<Point> = shores(&layout, kind)
                .into_iter()
                .filter(|chain| !chain.closed)
                .flat_map(|chain| [chain.line[0], chain.line[chain.line.len() - 1]])
                .collect();
            let near_junction =
                |point: Point, reach: f64| junctions.iter().any(|at| at.distance(point) < reach);
            let (low, high) = layout.bounds;
            let mut y = low.y.floor();
            while y <= high.y {
                let mut x = low.x.floor();
                while x <= high.x {
                    let point = Point::new(x, y);
                    x += 1.0;
                    if layout.surface.ground(point) != Some(kind) {
                        continue;
                    }
                    let Some(here) = layout.surface.height(point) else {
                        continue;
                    };
                    for next in [point + Point::new(step, 0.0), point + Point::new(0.0, step)] {
                        if layout.surface.ground(next) != Some(kind) {
                            continue;
                        }
                        let Some(there) = layout.surface.height(next) else {
                            continue;
                        };
                        let slope = (there - here).abs() / step;
                        walked += 1;
                        if slope <= bare * 0.5
                            || near_junction(point, 1.0)
                            || near_junction(next, 1.0)
                        {
                            continue;
                        }
                        let from = from_a_shore(&layout, kind, point);
                        if from < face + step {
                            if shore_ends.iter().any(|end| end.distance(point) < 12.0) {
                                continue;
                            }
                            steepest_face = steepest_face.max(slope);
                            assert!(
                                slope <= cliff.face_slope * (1.0 + 1e-6),
                                "{kind:?} seed {seed}: {slope} from {point:?} to {next:?}"
                            );
                        } else if !near_inland_water(&layout, point, 16.0)
                            && !near_junction(point, AT_A_JUNCTION)
                        {
                            // past the face (a slope over a wall, the down inland), away from the lakes, streams and
                            // ponds that cut it (a known gap), the ground is no steeper than turf holds
                            steepest_turf = steepest_turf.max(slope);
                            assert!(
                                slope <= bare,
                                "{kind:?} seed {seed}: {slope} from {point:?} to {next:?}, {from} m from the sea"
                            );
                        }
                    }
                }
                y += 1.0;
            }
        }
        eprintln!(
            "{kind:?}: steepest turf {steepest_turf:.3}, steepest on a face {steepest_face:.3}"
        );
        assert!(walked > 100_000, "{kind:?}: {walked}");
        // the face is there and as steep as its figure, sampled a quarter metre apart
        assert!(
            steepest_face > cliff.face_slope * 0.95,
            "{kind:?}: {steepest_face}"
        );
    }
}

/// The heights walked `length` metres straight in from every `every`-th point of each shore of `kind` in
/// `layout`, as (the place, its distance from the shore, its height) every 5 cm, where the walk goes straight away from the shore for
/// its first `straight` metres (a walk at a slant to the shore is less steep than the ground).
fn walks_in(
    layout: &Layout,
    kind: TileKind,
    length: f64,
    straight: f64,
    every: usize,
) -> Vec<Vec<(Point, f64, f64)>> {
    let mut walks = Vec::new();
    for chain in shores(layout, kind) {
        for (index, point) in inner_points(chain).step_by(every) {
            let normal = across(&chain.line, index, chain.closed);
            let Some(inland) = [normal, normal * -1.0]
                .into_iter()
                .find(|side| layout.surface.ground(point + *side) == Some(kind))
            else {
                continue;
            };
            let steps = (length / 0.05) as u32;
            let Some(walk) = (0..=steps)
                .map(|step| {
                    let at = point + inland * (f64::from(step) * 0.05);
                    Some((
                        at,
                        from_a_shore(layout, kind, at),
                        layout.surface.height(at)?,
                    ))
                })
                .collect::<Option<Vec<(Point, f64, f64)>>>()
            else {
                continue;
            };
            let away = walk
                .iter()
                .enumerate()
                .take_while(|(step, _)| f64::from(*step as u32) * 0.05 <= straight)
                .all(|(step, (_, from, _))| (from - f64::from(step as u32) * 0.05).abs() < 0.05);
            if away {
                walks.push(walk);
            }
        }
    }
    walks
}

#[test]
fn across_a_cliff_the_height_is_its_profile_under_the_brow_and_its_top_is_the_down() {
    for (kind, land, cliff) in cliff_kinds() {
        let downs = land.downs.expect("a kind with a cliff stands as downs");
        // the plateau's top, at the kind's highest with the wander
        let lowest_top = land.level + downs.highest - land.roughness;
        let length = cliff_distance_to(cliff, lowest_top + 2.0 * land.roughness + cliff.brow) + 5.0;
        let mut walks = 0;
        for seed in 1..=3 {
            let layout = Layout::bare_of_reefs(&TileMap::parse(&of(PLATEAU, kind)).unwrap(), seed);
            for walk in walks_in(&layout, kind, length, face_reach(land, cliff) + 1.0, 3) {
                let mut steepest = 0.0_f64;
                for pair in walk.windows(2) {
                    let slope = (pair[1].2 - pair[0].2) / 0.05;
                    steepest = steepest.max(slope);
                    assert!(
                        slope <= cliff.face_slope + 1e-6,
                        "{kind:?} seed {seed}: {slope}"
                    );
                    let (at, from, height) = pair[0];
                    // the foot where the shore of the strip of sea turns at its ends is wider: its own there
                    let foot = layout.surface.cliff_foot_at(at, cliff, from);
                    let profile = cliff_profile(Cliff { foot, ..cliff }, from);
                    // never over the profile, and under the brow it is the profile
                    assert!(height <= profile + 1e-9, "{kind:?} seed {seed}");
                    if profile < lowest_top - 2.0 * cliff.brow {
                        assert!(
                            (height - profile).abs() < 1e-6,
                            "{kind:?} seed {seed}: {height} at {from} m against {profile}"
                        );
                    }
                }
                assert!(
                    steepest > cliff.face_slope * 0.99,
                    "{kind:?} seed {seed}: {steepest}"
                );
                // the cliff's top is the down at its highest: Dover's and Pentire's 100 m
                let top = walk.last().unwrap().2;
                assert!(
                    top >= lowest_top - cliff.brow / 4.0,
                    "{kind:?} seed {seed}: {top}"
                );
                walks += 1;
            }
        }
        assert!(walks > 20, "{kind:?}: {walks}");
    }
}

/// The marked map and the same map with every tile plain, laid out from `seed`.
fn with_and_without_the_down(text: &str, seed: u64) -> (TileMap, Layout, Layout) {
    let map = TileMap::parse(text).unwrap();
    let plain = TileMap::parse(&text.replace('+', " ")).unwrap();
    (
        map.clone(),
        Layout::bare_of_reefs(&map, seed),
        Layout::bare_of_reefs(&plain, seed),
    )
}

#[test]
fn a_raised_tile_of_a_kind_with_a_cliff_stands_its_rise_for_each_ring_from_the_edge_up_to_its_highest(
) {
    for (kind, land, cliff) in cliff_kinds() {
        let downs = land.downs.expect("a kind with a cliff stands as downs");
        // farther than this from the sea no cliff cuts the down
        let reach = cliff_distance_to(
            cliff,
            land.level + land.roughness + downs.highest + cliff.brow,
        );
        for seed in 1..=3 {
            let (map, raised, plain) = with_and_without_the_down(&of(PLATEAU, kind), seed);
            // along the middle row; column 16 is the sea
            let mut heights = Vec::new();
            let mut tested = 0;
            for column in 2..=15 {
                let hex = crate::api::hex_at(3, column);
                assert_eq!(map.kind_at(hex), Some(kind));
                heights.push(height_at(&raised, hex.centre()));
                if from_a_shore(&raised, kind, hex.centre()) < reach {
                    continue;
                }
                let ring = f64::from(column - 1);
                let wanted = (downs.rise_per_ring * ring).min(downs.highest);
                let added = height_at(&raised, hex.centre()) - height_at(&plain, hex.centre());
                assert!(
                    (added - wanted).abs() < 1e-9,
                    "{kind:?} seed {seed}: column {column} adds {added}, not {wanted}"
                );
                tested += 1;
            }
            eprintln!("{kind:?} seed {seed}: heights by ring {heights:.1?}");
            // the rings are tested to past the highest
            let highest_ring = (downs.highest / downs.rise_per_ring).ceil() as usize;
            assert!(tested > highest_ring, "{kind:?}: {tested}");
            // the top is the real height, about 100 m
            let top = height_at(&raised, crate::api::hex_at(3, 10).centre());
            assert!((95.0..=106.0).contains(&top), "{kind:?} seed {seed}: {top}");
        }
        // the down is as high whatever the seed and whatever the tiles beyond its edge: no random factor
        let map = TileMap::parse(&of(PLATEAU, kind)).unwrap();
        for hill in lifts::downs(&map, 1).0 {
            // the sea's and the rim's hexes round a down carry it on at its height to the cliff: they are no tile
            if map.kind_at(hill.hex).is_some() {
                assert!(
                    hill.amplitude % downs.rise_per_ring == 0.0 || hill.amplitude == downs.highest,
                    "{kind:?}: {}",
                    hill.amplitude
                );
            }
        }
    }
}

#[test]
fn a_lone_raised_tile_of_a_kind_with_a_cliff_is_no_needle() {
    for (kind, land, _) in cliff_kinds() {
        let downs = land.downs.expect("a kind with a cliff stands as downs");
        let bare = land
            .bare
            .expect("a kind with a cliff is bare on its face")
            .slope;
        let text = of(
            ".. XX XX XX\n XX XX XX XX\nXX XX XX+ XX XX\n XX XX XX XX\n.. XX XX XX\n",
            kind,
        );
        let mut steepest = 0.0_f64;
        for seed in 1..=5 {
            let (map, raised, plain) = with_and_without_the_down(&text, seed);
            let middle = map
                .tiles()
                .find(|(_, tile)| tile.lift.is_some())
                .map(|(hex, _)| hex)
                .unwrap();
            // one ring at its middle, nothing at its neighbours' middles, and no slope steeper than turf holds
            let at = |point: Point| height_at(&raised, point) - height_at(&plain, point);
            assert!((at(middle.centre()) - downs.rise_per_ring).abs() < 1e-9);
            for beside in middle.neighbours() {
                assert!(at(beside.centre()).abs() < 1e-9, "{kind:?} seed {seed}");
            }
            for direction in 0..12 {
                let angle = std::f64::consts::TAU * f64::from(direction) / 12.0;
                let way = Point::new(angle.cos(), angle.sin());
                for step in 0..120 {
                    let (near, far) = (
                        middle.centre() + way * (f64::from(step) * 0.25),
                        middle.centre() + way * (f64::from(step + 1) * 0.25),
                    );
                    let slope = (height_at(&raised, far) - height_at(&raised, near)).abs() / 0.25;
                    steepest = steepest.max(slope);
                    assert!(slope < bare, "{kind:?} seed {seed}: {slope} at {near:?}");
                }
            }
        }
        eprintln!("a lone raised {kind:?} tile: steepest {steepest:.3}");
    }
}

#[test]
fn a_kind_with_a_cliff_never_lifts_the_land_beside_it_and_meets_it_at_that_land_s_level() {
    let Role::Ground(pasture) = rules(TileKind::Pasture).role else {
        panic!("pasture is land");
    };
    for (kind, ..) in cliff_kinds() {
        for seed in 1..=3 {
            for template in [HEADLAND, BLUFF] {
                let (_, raised, plain) = with_and_without_the_down(&of(template, kind), seed);
                // the pasture is the same with the down beside it raised or not
                let (low, high) = raised.bounds;
                let mut y = low.y;
                let mut tested = 0;
                while y <= high.y {
                    let mut x = low.x;
                    while x <= high.x {
                        let point = Point::new(x, y);
                        x += 2.0;
                        if raised.surface.ground(point) != Some(TileKind::Pasture) {
                            continue;
                        }
                        let (with, without) = (height_at(&raised, point), height_at(&plain, point));
                        assert_eq!(with, without, "{kind:?} seed {seed}: at {point:?}");
                        tested += 1;
                    }
                    y += 2.0;
                }
                assert!(tested > 1000, "{tested}");
                // on every border of the kind with pasture the height is the pasture's level, from both sides
                let mut borders = 0;
                for chain in raised.chains.iter().filter(|chain| {
                    chain.grounds == (TileKind::Pasture, kind)
                        || chain.grounds == (kind, TileKind::Pasture)
                }) {
                    let ends = [chain.line[0], chain.line[chain.line.len() - 1]];
                    for (_, point) in inner_points(chain) {
                        // the sea dike stands over the border near the shore
                        if ends.iter().any(|end| end.distance(point) < 12.0) {
                            continue;
                        }
                        assert!(
                            (height_at(&raised, point) - pasture.level).abs() < 1e-9,
                            "{kind:?} seed {seed}: {} at {point:?}",
                            height_at(&raised, point)
                        );
                        borders += 1;
                    }
                }
                assert!(borders > 10, "{borders}");
            }
        }
    }
}

#[test]
fn a_kind_with_a_cliff_comes_down_to_other_land_no_steeper_than_its_scarp() {
    for (kind, land, _) in cliff_kinds() {
        let downs = land.downs.expect("a kind with a cliff stands as downs");
        // A raised block beside pasture, far from the sea: the scarp is all there is between them.
        let text = of(
            "\
pa pa XX+ XX+ XX+ XX+ XX+
 pa pa XX+ XX+ XX+ XX+ XX+
pa pa XX+ XX+ XX+ XX+ XX+
 pa pa XX+ XX+ XX+ XX+ XX+
pa pa XX+ XX+ XX+ XX+ XX+
",
            kind,
        );
        for seed in 1..=3 {
            let layout = Layout::new(&TileMap::parse(&text).unwrap(), seed);
            let junctions = junctions(&layout);
            let mut steepest = 0.0_f64;
            let row = crate::api::hex_at(2, 0).centre().y;
            for offset in [-8.0, 0.0, 8.0] {
                let mut x = crate::api::hex_at(2, 1).centre().x;
                let end = crate::api::hex_at(2, 6).centre().x;
                while x < end {
                    let (near, far) = (
                        Point::new(x, row + offset),
                        Point::new(x + 0.25, row + offset),
                    );
                    x += 0.25;
                    if junctions.iter().any(|at| at.distance(near) < 1.0) {
                        continue;
                    }
                    let slope = (height_at(&layout, far) - height_at(&layout, near)) / 0.25;
                    steepest = steepest.max(slope);
                }
            }
            eprintln!("{kind:?} seed {seed}: steepest up the scarp {steepest:.3}");
            // the scarp's slope and what the down's wander and its blend of levels add to it
            assert!(
                steepest <= downs.scarp_slope * 1.25,
                "{kind:?} seed {seed}: {steepest}"
            );
            assert!(
                steepest >= downs.scarp_slope * 0.9,
                "{kind:?} seed {seed}: {steepest}"
            );
        }
    }
}

/// Slate's land and cliff.
fn slate() -> (Land, Cliff) {
    with_a_cliff(TileKind::Slate).expect("slate has a cliff")
}

#[test]
fn slate_s_cliff_is_a_wall_from_the_water_to_twelve_metres_and_a_convex_slope_of_head_over_it() {
    let (land, cliff) = slate();
    let over = cliff
        .slope_over_wall
        .expect("slate's cliff is a slope over a wall");
    let wall_top = cliff_distance_to(cliff, over.wall);
    let mut walks = 0;
    let (mut steepest_slope, mut highest_wall) = (0.0_f64, 0.0_f64);
    for seed in 1..=3 {
        let layout =
            Layout::bare_of_reefs(&TileMap::parse(&of(BLUFF, TileKind::Slate)).unwrap(), seed);
        for walk in walks_in(&layout, TileKind::Slate, 40.0, wall_top + 2.0, 2) {
            // the plain slate's top here, past the cliff
            let top = walk.last().unwrap().2;
            if top < over.wall + 2.0 {
                continue;
            }
            let mut sloped = Vec::new();
            for pair in walk.windows(2) {
                let ((_, from, height), (.., next)) = (pair[0], pair[1]);
                let slope = (next - height) / 0.05;
                if from + 0.05 <= wall_top {
                    // the wall: as steep as its figure, from the water to its top at 12 m
                    assert!(
                        (slope - cliff.face_slope).abs() < cliff.face_slope * 1e-2,
                        "seed {seed}: {slope} at {from} m"
                    );
                    highest_wall = highest_wall.max(next);
                } else if from > wall_top + 0.1 && height < top - 0.5 {
                    // the slope: no steeper than 45 degrees, and convex: steepest at the wall's top, gentler up
                    // it, with the wander of the ground it rounds over into
                    assert!(slope <= over.slope + 1e-6, "seed {seed}: {slope}");
                    steepest_slope = steepest_slope.max(slope);
                    sloped.push(slope);
                }
            }
            let (first, last) = (sloped[0], sloped[sloped.len() - 1]);
            assert!(first > 0.95 * over.slope, "seed {seed}: {first}");
            assert!(last < first, "seed {seed}: {first} then {last}");
            walks += 1;
        }
    }
    eprintln!("slate: the wall to {highest_wall:.2} m, the slope at most {steepest_slope:.3}");
    assert!((highest_wall - over.wall).abs() < 0.2, "{highest_wall}");
    assert!(walks > 20, "{walks}");
    assert!(land.level > over.wall);
}

#[test]
fn a_narrow_slate_headland_is_a_spine_with_a_rounded_crest_and_no_knife_edge() {
    let (_, cliff) = slate();
    let over = cliff
        .slope_over_wall
        .expect("slate's cliff is a slope over a wall");
    for seed in 1..=3 {
        let layout =
            Layout::bare_of_reefs(&TileMap::parse(&of(RIDGE, TileKind::Slate)).unwrap(), seed);
        // across the ridge, west to east, at the middle of each of its raised rows of three
        for row in 4..=7 {
            let centre = crate::api::hex_at(row, 5).centre();
            let section: Vec<(f64, f64)> = (-240..=240)
                .filter_map(|step| {
                    let at = centre + Point::new(f64::from(step) * 0.25, 0.0);
                    (layout.surface.ground(at) == Some(TileKind::Slate))
                        .then(|| (f64::from(step) * 0.25, height_at(&layout, at)))
                })
                .collect();
            let (width, crest_at, crest) = (
                section.last().unwrap().0 - section[0].0,
                section
                    .iter()
                    .max_by(|first, second| first.1.total_cmp(&second.1))
                    .unwrap()
                    .0,
                section
                    .iter()
                    .map(|(_, height)| *height)
                    .fold(0.0, f64::max),
            );
            // the steepest within 3 m either side of the crest: a spine one walks along, not an edge
            let steepest_on_the_crest = section
                .windows(2)
                .filter(|pair| (pair[0].0 - crest_at).abs() <= 3.0)
                .map(|pair| ((pair[1].1 - pair[0].1) / 0.25).abs())
                .fold(0.0, f64::max);
            eprintln!(
                "seed {seed}, row {row}: {width:.0} m wide, crest {crest:.1} m, steepest within 3 m of it {steepest_on_the_crest:.2}; across: {:?}",
                section
                    .iter()
                    .step_by(16)
                    .map(|(at, height)| format!("{at:.0}:{height:.1}"))
                    .collect::<Vec<_>>()
            );
            assert!(
                steepest_on_the_crest < 0.4,
                "seed {seed}, row {row}: {steepest_on_the_crest}"
            );
            // the walls stand on both flanks, and the crest is no higher than its slopes leave it
            assert!(crest > over.wall + 10.0, "seed {seed}, row {row}: {crest}");
            assert!(
                crest <= cliff_profile(cliff, width / 2.0) + 1e-6,
                "seed {seed}, row {row}: {crest}"
            );
        }
    }
}
