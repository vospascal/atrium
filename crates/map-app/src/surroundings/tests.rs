//! What must hold for the land past every map a person can start: no hole in it, nothing of it over the map, and past
//! each side what stands along it.

use std::collections::HashMap;

use atrium_tiles::{Coast, Heights, Layout, Piece, Pieces, Start, TileKind, TileMap};

use super::land::Land;
use super::noise::chance;
use super::outline::Outline;
use super::*;

const TONES: Tones = Tones {
    sea: [0.5, 0.65, 0.66],
};

/// The surface of a map's pieces, off their samples alone: a `Terrain` lays out the trees too.
fn surface_of(pieces: &Pieces) -> impl Fn(f64, f64) -> Option<f64> + '_ {
    move |east, north| {
        let on = |piece: Piece| {
            let heights = pieces.heights(piece)?;
            let (west, top) = piece.corner();
            let last = (Heights::ACROSS - 1) as f64;
            let across = ((east - west) / Heights::STEP).round().clamp(0.0, last);
            let down = ((top - north) / Heights::STEP).round().clamp(0.0, last);
            heights.at(across as usize, down as usize).map(f64::from)
        };
        on(Piece::at(east, north))
    }
}

struct Made {
    name: String,
    land: Land,
    triangles: Vec<[FarVertex; 3]>,
    sides: Vec<Side>,
}

fn made(coast: Coast, (columns, rows): (usize, usize), seed: u64) -> Made {
    let start = Start::new(columns, rows)
        .expect("a size the start allows")
        .with_coast(coast);
    let map = TileMap::started(&start, seed);
    let pieces = Layout::new(&map, seed).pieces();
    let sides = crate::rim::of(&map);
    let surface = surface_of(&pieces);
    let outline = Outline::of(&sides, &surface).expect("a map has an outline");
    Made {
        name: format!("{} {columns}x{rows} seed {seed}", coast.name()),
        land: Land::new(outline, Country::of(&sides), seed),
        triangles: triangles(&sides, &surface, seed, TONES)
            .as_chunks()
            .0
            .to_vec(),
        sides,
    }
}

/// The triangles over each square of a lattice, to ask what lies at a point.
struct Seen<'a> {
    made: &'a Made,
    squares: HashMap<(i32, i32), Vec<u32>>,
}

const SQUARE: f32 = 100.0;
/// Asked within this of the map's origin; the largest map's far corner is some 4000 m from it.
const ASKED_WITHIN: f32 = 5500.0;

impl<'a> Seen<'a> {
    fn of(made: &'a Made) -> Seen<'a> {
        let mut squares: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
        for (at, corners) in made.triangles.iter().enumerate() {
            let range = |axis: usize| {
                let of = corners.map(|corner| corner.position[axis]);
                let low = of
                    .iter()
                    .copied()
                    .fold(f32::MAX, f32::min)
                    .max(-ASKED_WITHIN);
                let high = of
                    .iter()
                    .copied()
                    .fold(f32::MIN, f32::max)
                    .min(ASKED_WITHIN);
                (low / SQUARE).floor() as i32..=(high / SQUARE).floor() as i32
            };
            for column in range(0) {
                for row in range(1) {
                    squares.entry((column, row)).or_default().push(at as u32);
                }
            }
        }
        Seen { made, squares }
    }

    /// The highest surface at a point.
    fn top(&self, point: (f64, f64)) -> Option<f64> {
        let square = (
            (point.0 as f32 / SQUARE).floor() as i32,
            (point.1 as f32 / SQUARE).floor() as i32,
        );
        self.squares
            .get(&square)?
            .iter()
            .filter_map(|at| over(&self.made.triangles[*at as usize], point))
            .max_by(f64::total_cmp)
    }
}

/// How high a triangle stands at a point it is over.
fn over(corners: &[FarVertex; 3], point: (f64, f64)) -> Option<f64> {
    let [a, b, c] = corners.map(|corner| corner.position.map(f64::from));
    let whole = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
    if whole.abs() < 1e-3 {
        return None;
    }
    let second = ((point.0 - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (point.1 - a[1])) / whole;
    let third = ((b[0] - a[0]) * (point.1 - a[1]) - (point.0 - a[0]) * (b[1] - a[1])) / whole;
    (second >= -1e-6 && third >= -1e-6 && second + third <= 1.0 + 1e-6)
        .then(|| a[2] + second * (b[2] - a[2]) + third * (c[2] - a[2]))
}

/// The outline of a square, `size` metres across, all of one kind.
fn square(size: f64, kind: TileKind) -> Vec<Side> {
    let corners = [(0.0, 0.0), (size, 0.0), (size, size), (0.0, size)];
    (0..4)
        .map(|at| Side {
            from: corners[at],
            to: corners[(at + 1) % 4],
            kind,
        })
        .collect()
}

const COASTS: [Coast; 3] = [Coast::Dutch, Coast::Chalk, Coast::Cornish];

/// What is wrong past one map, each fault once.
fn faults(made: &Made) -> Vec<String> {
    let mut faults = Vec::new();
    let mut fault = |what: String| faults.push(format!("{}: {what}", made.name));
    let land = &made.land;
    let seen = Seen::of(made);

    // no hole, and no ground far under where the land is said to stand (a crack between two parts)
    for at in 0..500 {
        let angle = chance(9, at, 0, 1) * std::f64::consts::TAU;
        let out = 1.0 + 1200.0 * chance(9, at, 0, 2).powi(2);
        let point = land.outline.point(angle, out);
        let inland = land.shores.by(point).inland;
        let ground = land.height(point) - land.curved_away(point);
        match seen.top(point) {
            None => fault(format!("nothing at {point:.0?}, {out:.0} m out")),
            Some(top) if inland > 25.0 && top < ground - UNDER_AT_MOST => fault(format!(
                "{:.1} m too low at {point:.0?}, {out:.0} m out and {inland:.0} m inland",
                ground - top
            )),
            Some(_) => {}
        }
    }

    // nothing over the map: in the picture it would stand before the map's own land
    let inside = OVER_THE_RIM;
    for corners in &made.triangles {
        for corner in corners {
            let (point, angle) = {
                let point = (f64::from(corner.position[0]), f64::from(corner.position[1]));
                (point, land.outline.angle_of(point))
            };
            let away = (point.0 - land.outline.middle.0).hypot(point.1 - land.outline.middle.1);
            // (past the innermost of the rim's steps the exact test is the outline's own)
            if away < land.outline.reach(angle) - 60.0 && in_the_map(&made.sides, point, inside) {
                fault(format!("a corner over the map at {point:.0?}"));
                return faults;
            }
        }
    }

    // what stands just past a side is what stands along it
    for step in 0..90 {
        let angle = f64::from(step) / 90.0 * std::f64::consts::TAU;
        let rim = land.outline.kind(angle);
        let past = land
            .field(angle, 40.0, chance(9, i64::from(step), 1, 3))
            .kind;
        let water = matches!(
            rim,
            TileKind::Ditch | TileKind::Canal | TileKind::Dike | TileKind::Pond | TileKind::Stream
        );
        let farmed_down = matches!(rim, TileKind::Chalk | TileKind::Slate)
            && matches!(past, TileKind::Pasture | TileKind::Crop);
        let shore = matches!(rim, TileKind::Sand | TileKind::Marsh) || rim.is_sea();
        if past != rim && !water && !farmed_down && !shore {
            fault(format!("{past:?} past a side of {rim:?}"));
        }
    }

    // a polder's horizon is flat, and a rock coast's is not
    let highest = made
        .triangles
        .iter()
        .flatten()
        .map(|corner| corner.position[2])
        .fold(0.0, f32::max);
    let low = land.country == Country::Low;
    if low && highest > POLDER_AT_MOST || !low && highest < 60.0 {
        fault(format!("its highest point stands at {highest:.0} m"));
    }
    faults
}

/// How far the drawn ground may lie under the land it is drawn from, in metres: its triangles cut the tops off.
const UNDER_AT_MOST: f64 = 6.0;
/// The tallest tower with its spire, 66 m, on ground of a few metres.
const POLDER_AT_MOST: f32 = 74.0;
/// How far inside the outline a corner may lie, in metres.
const OVER_THE_RIM: f64 = 3.0;

/// Whether a point is inside the outline by more than `by` metres.
fn in_the_map(sides: &[Side], point: (f64, f64), by: f64) -> bool {
    let crossed = sides
        .iter()
        .filter(|side| {
            let (from, to) = (side.from, side.to);
            (from.1 > point.1) != (to.1 > point.1)
                && point.0 < from.0 + (point.1 - from.1) / (to.1 - from.1) * (to.0 - from.0)
        })
        .count();
    crossed % 2 == 1
        && sides.iter().all(|side| {
            let along = (side.to.0 - side.from.0, side.to.1 - side.from.1);
            let off = (point.0 - side.from.0, point.1 - side.from.1);
            let share = ((off.0 * along.0 + off.1 * along.1)
                / (along.0 * along.0 + along.1 * along.1))
                .clamp(0.0, 1.0);
            (off.0 - share * along.0).hypot(off.1 - share * along.1) > by
        })
}

/// The maps of a size and some seeds of every coast, looked at some at a time: laying one out takes several cores itself.
fn assert_no_faults(sizes: &[(usize, usize)], seeds: &std::ops::RangeInclusive<u64>) {
    let maps: Vec<(Coast, (usize, usize), u64)> = COASTS
        .into_iter()
        .flat_map(|coast| sizes.iter().map(move |size| (coast, *size)))
        .flat_map(|(coast, size)| seeds.clone().map(move |seed| (coast, size, seed)))
        .collect();
    let threads = 4;
    let next = std::sync::atomic::AtomicUsize::new(0);
    let faults: Vec<String> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut found = Vec::new();
                    while let Some((coast, size, seed)) =
                        maps.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                    {
                        found.extend(faults(&made(*coast, *size, *seed)));
                    }
                    found
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().expect("a map is looked at"))
            .collect()
    });
    assert!(
        faults.is_empty(),
        "{} faults over {} maps, the first of them:\n{}",
        faults.len(),
        maps.len(),
        faults[..faults.len().min(40)].join("\n")
    );
}

#[test]
fn the_land_past_a_small_map_of_every_coast_has_no_hole_and_goes_on_from_its_sides() {
    assert_no_faults(&[(20, 16)], &(1..=3));
}

#[test]
#[ignore = "375 maps, some minutes"]
fn the_land_past_every_map_of_forty_seeds_has_no_hole_and_goes_on_from_its_sides() {
    assert_no_faults(&[(20, 16), (30, 26), (44, 36)], &(1..=40));
    // laying one of these out takes longer than all the rest; of forty seeds seed 17 had the only fault
    assert_no_faults(&[(100, 100)], &(14..=18));
}

#[test]
fn the_near_edge_lies_just_under_the_surface_all_round() {
    let sides = crate::rim::of(crate::fixtures::started_map());
    let terrain = crate::fixtures::started_terrain();
    let surface = |east, north| terrain.height(east, north);
    let all = triangles(&sides, &surface, crate::fixtures::SEED, TONES);
    let mut near = 0;
    for vertex in &all {
        let point = (f64::from(vertex.position[0]), f64::from(vertex.position[1]));
        let Some(height) = surface(point.0, point.1) else {
            continue;
        };
        let below = height - f64::from(vertex.position[2]);
        // (a coarse hair of the outline where the sea's bed is under the water's level lies at the water's)
        assert!(
            below > ground::UNDER_THE_SURFACE - 0.045 || vertex.position[2] == 0.0,
            "{below} m under at {point:?}"
        );
        near += 1;
    }
    assert!(near > sides.len(), "{near} points on the rim");
}

#[test]
fn the_same_seed_gives_the_same_land_and_another_seed_another() {
    let sides = square(400.0, TileKind::Pasture);
    let of = |seed| triangles(&sides, &|_, _| Some(1.0), seed, TONES);
    assert_eq!(of(7), of(7));
    assert_ne!(of(7), of(8));
}

#[test]
fn a_hole_in_the_map_adds_nothing() {
    let mut sides = square(100.0, TileKind::Pasture);
    let whole = triangles(&sides, &|_, _| Some(1.0), 1, TONES);
    let hole = [(40.0, 40.0), (60.0, 40.0), (60.0, 60.0), (40.0, 60.0)];
    sides.extend((0..4).map(|at| Side {
        from: hole[(at + 1) % 4],
        to: hole[at],
        kind: TileKind::Pasture,
    }));
    assert!(triangles(&sides, &|_, _| Some(1.0), 1, TONES) == whole);
}

#[test]
fn past_a_map_of_sea_there_is_only_sea() {
    let sea = square(400.0, TileKind::Sea);
    let [red, green, blue] = TONES.sea.map(|part| (part * 255.0).round() as u8);
    assert!(triangles(&sea, &|_, _| None, 1, TONES)
        .iter()
        .all(|vertex| vertex.colour == [red, green, blue, 0]));
}

#[test]
fn the_ground_curves_away_as_far_as_the_horizon_of_an_eye_says() {
    // 3.86 km for an eye of 1 m: seen from there the ground at the horizon is 1 m down
    let outline = Outline::of(&square(2.0, TileKind::Pasture), &|_, _| Some(0.0)).unwrap();
    let land = Land::new(outline, Country::Low, 1);
    assert!((land.curved_away((3860.0, 0.0)) - 1.0).abs() < 0.02);
}

#[test]
fn crossings_count_only_where_two_ways_cross() {
    assert!(crosses((0.0, 0.0), (2.0, 2.0), (0.0, 2.0), (2.0, 0.0)));
    assert!(!crosses((0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)));
    // touching at an end is not crossing
    assert!(!crosses((0.0, 0.0), (1.0, 0.0), (1.0, 0.0), (1.0, 1.0)));
}
