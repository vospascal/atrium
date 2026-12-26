//! What must hold for every map: where the animals are, how many, and how they move. Over four sizes and forty
//! seeds, the three coasts in turn.

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use atrium_tiles::{Coast, Heights, Layout, Piece, Pieces, PropKind, Start, TileMap};

use super::behaviour::{self, Sky, State};
use super::fresh_tests::Salt;
use super::habitat::{Habitat, Sample, ACROSS, GRAZE, HAUL, SWIM, WATERSIDE};
use super::herds::{self, Herd, Joined};
use super::reactions::{Around, Reactions};
use super::species::{Clip, Deed, Home, Species, ALL};
use super::wing::Country;

const SIZES: [(usize, usize); 4] = [(20, 16), (30, 26), (44, 36), (70, 70)];
const SEEDS: u64 = 40;
const COASTS: [Coast; 3] = [Coast::Dutch, Coast::Chalk, Coast::Cornish];

/// The animals of one map.
pub(super) struct Peopled {
    pub name: String,
    habitats: BTreeMap<Piece, Arc<Habitat>>,
    joined: Joined,
    pub herds: Vec<Herd>,
    /// The fences, gates and stiles, each from one end to the other.
    pub fences: Vec<Line>,
    heights: BTreeMap<Piece, Heights>,
    /// How deep the water is over each sample of the chunks that have any.
    depths: BTreeMap<Piece, Vec<f32>>,
    pub salt: Salt,
    /// The trees and landmarks by the chunk they stand on or near.
    standing: BTreeMap<Piece, Vec<Standing>>,
}

/// A thing that stands: where its foot is, how wide it is and how high.
type Standing = ((f64, f64), f64, f64);

pub(super) type Line = ((f64, f64), (f64, f64));

impl Peopled {
    fn of(name: String, pieces: &Pieces) -> Peopled {
        let habitats: BTreeMap<Piece, Arc<Habitat>> = pieces
            .fingerprints()
            .filter_map(|(piece, _)| Some((piece, super::habitat_of(pieces, piece)?)))
            .collect();
        let joined = herds::join(&habitats);
        let herds = habitats
            .iter()
            .flat_map(|(&piece, habitat)| herds::of_piece(piece, habitat, &joined))
            .collect();
        let fences = pieces
            .fingerprints()
            .flat_map(|(piece, _)| pieces.props(piece))
            .filter(|prop| !matches!(prop.kind(), PropKind::Bridge | PropKind::PlankBridge))
            .map(|prop| (prop.from(), prop.to()))
            .collect();
        let mut heights = BTreeMap::new();
        let mut depths = BTreeMap::new();
        let mut standing: BTreeMap<Piece, Vec<Standing>> = BTreeMap::new();
        for (piece, _) in pieces.fingerprints() {
            heights.extend(pieces.heights(piece).map(|held| (piece, held.clone())));
            depths.extend(pieces.water(piece).map(|water| {
                let samples = 0..ACROSS * ACROSS;
                let depth = |index| water.depth(index % ACROSS, index / ACROSS);
                (piece, samples.map(depth).collect())
            }));
            let trees = pieces.trees(piece).iter();
            let trees =
                trees.map(|tree| ((tree.east(), tree.north()), tree.radius(), tree.height()));
            let marks = pieces.landmarks(piece).iter().map(|mark| {
                let height = crate::landmarks::height(mark.kind());
                ((mark.east(), mark.north()), 1.3, height)
            });
            for thing in trees.chain(marks) {
                for column in -1..=1 {
                    for row in -1..=1 {
                        let near = Piece::new(piece.column() + column, piece.row() + row);
                        standing.entry(near).or_default().push(thing);
                    }
                }
            }
        }
        Peopled {
            name,
            habitats,
            joined,
            herds,
            fences,
            heights,
            depths,
            salt: Salt::of(pieces),
            standing,
        }
    }

    /// The samples of `mask` of each chunk, with its corner.
    pub fn cells_of(&self, mask: u16) -> impl Iterator<Item = ((f64, f64), Vec<u32>)> + '_ {
        let habitats = self.habitats.values();
        habitats.map(move |habitat| (habitat.corner(), habitat.cells_of(mask)))
    }

    /// How high the ground is at a point, or the water where it is over the ground, which is at 0.
    pub fn ground(&self, east: f64, north: f64) -> f64 {
        let piece = Piece::at(east, north);
        self.heights.get(&piece).map_or(0.0, |heights| {
            let at = |column, row| f64::from(heights.at(column, row).unwrap_or(0.0));
            mixed(piece, (east, north), at)
        })
    }

    /// How far the bed is under the ground as it is drawn at a point, which over water is high water's surface: 0 on land.
    pub fn water_over(&self, east: f64, north: f64) -> f64 {
        let piece = Piece::at(east, north);
        self.depths.get(&piece).map_or(0.0, |depths| {
            let at = |column: usize, row: usize| f64::from(depths[row * ACROSS + column]);
            mixed(piece, (east, north), at)
        })
    }

    /// The trees and landmarks of the chunk a point is on and of those round it.
    pub fn standing_near(&self, at: (f64, f64)) -> &[Standing] {
        self.standing
            .get(&Piece::at(at.0, at.1))
            .map_or(&[], Vec::as_slice)
    }

    /// Follows one herd, in sight, to `time`.
    pub fn follow(
        &self,
        reactions: &mut Reactions,
        time: f64,
        herd: &Herd,
        around: impl Fn(f64) -> Around,
    ) {
        let country = Country {
            ground: &|east, north| self.ground(east, north),
            stands: &|east, north| super::stands(&self.habitats, east, north),
        };
        reactions.follow(
            time,
            || std::iter::once(herd),
            around,
            &country,
            |_, _| true,
        );
    }

    pub fn new(columns: usize, rows: usize, coast: Coast, seed: u64) -> Peopled {
        let start = Start::new(columns, rows).unwrap().with_coast(coast);
        let pieces = Layout::new(&TileMap::started(&start, seed), seed).pieces();
        Peopled::of(
            format!("{} {columns}x{rows} seed {seed}", coast.name()),
            &pieces,
        )
    }

    /// Whether the ground under a point is of `mask`.
    pub fn is(&self, east: f64, north: f64, mask: u16) -> bool {
        self.habitats
            .get(&Piece::at(east, north))
            .is_some_and(|habitat| habitat.at(east, north, mask))
    }

    fn animals(&self) -> impl Iterator<Item = (&Herd, usize)> {
        self.herds
            .iter()
            .flat_map(|herd| (0..herd.members.len()).map(move |member| (herd, member)))
    }
}

/// What the samples of a chunk say at a point, mixed between the four round it.
fn mixed(piece: Piece, (east, north): (f64, f64), at: impl Fn(usize, usize) -> f64) -> f64 {
    let last = (ACROSS - 2) as f64;
    let (across, down) = (east - piece.corner().0, piece.corner().1 - north);
    let (left, top) = (
        across.floor().clamp(0.0, last),
        down.floor().clamp(0.0, last),
    );
    let (column, row) = (left as usize, top as usize);
    let (x, y) = (across - left, down - top);
    let north_side = at(column, row) * (1.0 - x) + at(column + 1, row) * x;
    let south_side = at(column, row + 1) * (1.0 - x) + at(column + 1, row + 1) * x;
    north_side * (1.0 - y) + south_side * y
}

/// Runs `check` on every map of the sizes and seeds, several at once, and fails with what the first of
/// them said.
pub(super) fn over_every_map(check: impl Fn(&Peopled) -> Vec<String> + Sync) -> usize {
    let maps: Vec<(usize, usize, Coast, u64)> = SIZES
        .iter()
        .flat_map(|&(columns, rows)| {
            (1..=SEEDS).map(move |seed| (columns, rows, COASTS[seed as usize % 3], seed))
        })
        .collect();
    let next = AtomicUsize::new(0);
    let wrong = Mutex::new(Vec::new());
    let animals = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(4, |count| count.get().min(8));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| loop {
                let Some(&(columns, rows, coast, seed)) =
                    maps.get(next.fetch_add(1, Ordering::Relaxed))
                else {
                    return;
                };
                let map = Peopled::new(columns, rows, coast, seed);
                animals.fetch_add(map.animals().count(), Ordering::Relaxed);
                let found = check(&map);
                wrong
                    .lock()
                    .unwrap()
                    .extend(found.into_iter().map(|why| format!("{}: {why}", map.name)));
            });
        }
    });
    let wrong = wrong.into_inner().unwrap();
    assert!(
        wrong.is_empty(),
        "{} faults, among them:\n{}",
        wrong.len(),
        wrong[..wrong.len().min(20)].join("\n")
    );
    animals.into_inner()
}

/// The ground an animal may be on: a grazer's is grass, a water bird's is water and the bank it can go ashore on, and
/// one that is both (a goose wades between them, and floats against a steep bank) has either.
fn ground_of(herd: &Herd, home: &Home) -> u16 {
    match home {
        _ if herd.ashore().is_some() => SWIM | WATERSIDE,
        Home::Pasture { .. } => GRAZE,
        Home::Pairs { .. } | Home::Flocks { .. } | Home::Mate => SWIM,
        Home::Waterside { .. } => GRAZE | SWIM,
        Home::Territory { ground, .. } => *ground,
    }
}

/// How far a point is from a fence's line.
fn off_line(point: (f64, f64), (from, to): Line) -> f64 {
    let along = (to.0 - from.0, to.1 - from.1);
    let length = along.0 * along.0 + along.1 * along.1;
    let share = if length > 0.0 {
        (((point.0 - from.0) * along.0 + (point.1 - from.1) * along.1) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (point.0 - from.0 - along.0 * share).hypot(point.1 - from.1 - along.1 * share)
}

/// Whether the step from `before` to `now` goes over a fence's line.
pub(super) fn goes_over(before: (f64, f64), now: (f64, f64), (from, to): Line) -> bool {
    let side = |from: (f64, f64), to: (f64, f64), at: (f64, f64)| {
        (to.0 - from.0) * (at.1 - from.1) - (to.1 - from.1) * (at.0 - from.0)
    };
    side(before, now, from) * side(before, now, to) < 0.0
        && side(from, to, before) * side(from, to, now) < 0.0
}

type Squares = Vec<(f64, f64, f32)>;

/// Where the animals of a map are at `time`, and those of them that are where they may not be.
fn misplaced(map: &Peopled, time: f64) -> Vec<String> {
    let mut wrong = Vec::new();
    // the animals seen so far, in squares of 4 m: where each is and how broad
    let mut at: HashMap<(i64, i64), Squares> = HashMap::new();
    for (herd, index) in map.animals() {
        let state = behaviour::state(herd, index, time);
        let species = ALL[herd.members[index].species];
        let what = || {
            format!(
                "a {} at {:.1},{:.1} at {time} s ({:?}, wet {:.2})",
                species.name, state.east, state.north, state.clip, state.wet
            )
        };
        if !map.is(state.east, state.north, ground_of(herd, &species.home)) {
            wrong.push(format!("{} is off its ground", what()));
        }
        let pure = match species.home {
            Home::Pasture { .. } | Home::Territory { .. } => Some(state.wet == 0.0),
            _ if herd.ashore().is_some() => None,
            Home::Pairs { .. } | Home::Flocks { .. } | Home::Mate => Some(state.wet == 1.0),
            Home::Waterside { .. } => None,
        };
        if pure == Some(false) {
            wrong.push(format!("{} is out of its element", what()));
        }
        // none inside another: their middles no nearer than the two are broad
        let broad = species.shadow[1];
        let here = (state.east, state.north);
        if state.wet == 0.0
            && map.fences.iter().any(|&line| {
                (line.0 .0 - here.0).abs() < 8.0 && off_line(here, line) < f64::from(broad)
            })
        {
            wrong.push(format!("{} stands in a fence", what()));
        }
        let cell = (
            (state.east / 4.0).floor() as i64,
            (state.north / 4.0).floor() as i64,
        );
        for column in cell.0 - 1..=cell.0 + 1 {
            for row in cell.1 - 1..=cell.1 + 1 {
                for &(east, north, other) in at.get(&(column, row)).into_iter().flatten() {
                    let apart = (state.east - east).hypot(state.north - north);
                    if apart < f64::from(broad + other) {
                        wrong.push(format!("{} is {apart:.2} m into another", what()));
                    }
                }
            }
        }
        at.entry(cell)
            .or_default()
            .push((state.east, state.north, broad));
    }
    wrong
}

#[test]
#[ignore = "lays 160 maps out with the generator, minutes: cargo test --release -p atrium-map -- --ignored"]
fn every_animal_of_every_map_is_on_its_own_ground_and_in_nobody() {
    let animals = over_every_map(|map| {
        [0.0, 37.0, 133.3, 291.0, 604.5, 1500.0, 7201.0, 86_417.0]
            .into_iter()
            .flat_map(|time| misplaced(map, time))
            .collect()
    });
    assert!(animals > 1000, "only {animals} animals on all the maps");
}

#[test]
#[ignore = "lays 160 maps out with the generator, minutes: cargo test --release -p atrium-map -- --ignored"]
fn the_wild_animals_are_few() {
    // the most of each kind on a map of the size of the start map (30 by 26 tiles, 40 ha) and on the largest
    let most = |name: &str| match name {
        "fox" => (1, 8),
        "heron" => (3, 14),
        "stork" => (4, 16),
        "hare" => (10, 60),
        "roe-deer" => (6, 25),
        "grey-seal" => (18, 90),
        _ => (usize::MAX, usize::MAX),
    };
    let largest = Mutex::new([[0usize; ALL.len()]; 2]);
    over_every_map(|map| {
        let mut counts = [0usize; ALL.len()];
        for (herd, index) in map.animals() {
            counts[herd.members[index].species] += 1;
        }
        let size = if map.name.contains("70x70") { 1 } else { 0 };
        let small = map.name.contains("30x26") || map.name.contains("20x16");
        let mut wrong = Vec::new();
        for (index, species) in ALL.iter().enumerate() {
            let (some, all) = most(species.name);
            let limit = if small { some } else { all };
            if counts[index] > limit {
                wrong.push(format!("{} {}", counts[index], species.name));
            }
            let held = &mut largest.lock().unwrap()[size][index];
            *held = (*held).max(counts[index]);
        }
        wrong
    });
    let largest = largest.into_inner().unwrap();
    for (index, species) in ALL.iter().enumerate() {
        println!(
            "{}: at most {} below 70x70, {} on 70x70",
            species.name, largest[0][index], largest[1][index]
        );
    }
}

/// A seal or a fox put down to live, not to hold one pose, on a ground that is all the animal's.
fn living(name: &str, covered: f32) -> Herd {
    let habitat = Habitat::new((0.0, 0.0), |_, _| Sample {
        wild: HAUL,
        covered,
        ..Sample::default()
    });
    let species = Species::named(name).unwrap();
    let mut herd = Herd::placed(species, (60.0, -60.0), 0.0, Clip::Stand, 5);
    herd.fixed = None;
    herd.habitat = Some(Arc::new(habitat));
    herd
}

#[test]
fn a_seal_is_gone_while_the_tide_covers_its_bank() {
    let herd = living("grey-seal", 0.6);
    let state = behaviour::state(&herd, 0, 10.0);
    let at = |fall| behaviour::presence(&herd, &state, Sky { fall, hour: None });
    assert_eq!(at(0.0), 0.0);
    assert_eq!(at(0.55), 0.0);
    assert_eq!(at(1.4), 1.0);
    let beach = living("grey-seal", 0.0);
    assert_eq!(behaviour::presence(&beach, &state, Sky::default()), 1.0);
}

#[test]
fn every_fox_is_out_at_dusk_and_about_one_in_three_at_noon() {
    let mut herd = living("fox", 0.0);
    let state = behaviour::state(&herd, 0, 10.0);
    let mut out = [0.0f32; 2];
    for seed in 0..600 {
        herd.seed = super::habitat::mix(seed);
        for (held, hour) in out.iter_mut().zip([13.0, 20.5]) {
            let sky = Sky {
                fall: 0.0,
                hour: Some(hour),
            };
            *held += behaviour::presence(&herd, &state, sky);
        }
    }
    assert!((out[0] / 600.0 - 0.35).abs() < 0.07, "{}", out[0]);
    assert_eq!(out[1], 600.0);
}

/// The field (by the whole's name) and species of an animal that lives on a field, from its home.
fn field_of(map: &Peopled, herd: &Herd, index: usize) -> Option<(u64, u32, usize)> {
    if herd.at_home_on_water() {
        return None;
    }
    let member = &herd.members[index];
    if matches!(ALL[member.species].home, Home::Territory { .. }) {
        return None;
    }
    let (east, north) = (herd.origin.0 + member.home.0, herd.origin.1 + member.home.1);
    let piece = Piece::at(east, north);
    let habitat = map.habitats.get(&piece)?;
    let (west, top) = habitat.corner();
    let column = ((east - west).round() as usize).min(ACROSS - 1);
    let row = ((top - north).round() as usize).min(ACROSS - 1);
    let whole = map.joined.field(piece, habitat.fields.label(column, row))?;
    Some((whole.key, whole.samples, member.species))
}

#[test]
#[ignore = "lays 160 maps out with the generator, minutes: cargo test --release -p atrium-map -- --ignored"]
fn a_field_holds_one_kind_at_the_published_stocking() {
    let seen = Mutex::new([0.0f64; ALL.len()]);
    let room = Mutex::new([0.0f64; ALL.len()]);
    over_every_map(|map| {
        let mut fields: HashMap<u64, (u32, BTreeMap<usize, usize>)> = HashMap::new();
        for (herd, index) in map.animals() {
            if let Some((key, samples, species)) = field_of(map, herd, index) {
                let held = fields.entry(key).or_insert((samples, BTreeMap::new()));
                *held.1.entry(species).or_default() += 1;
            }
        }
        let mut wrong = Vec::new();
        for (key, (samples, kinds)) in fields {
            if kinds.len() > 1 {
                wrong.push(format!("field {key:x} holds {kinds:?}"));
                continue;
            }
            for (species, count) in kinds {
                let (Home::Pasture { per_hectare, .. } | Home::Waterside { per_hectare, .. }) =
                    ALL[species].home
                else {
                    wrong.push(format!("a {} lives on a field", ALL[species].name));
                    continue;
                };
                let hectares = f64::from(samples) / 10_000.0;
                // a part of a piece rounds up or down by chance
                let most = hectares * f64::from(per_hectare[1]) + 3.0 + hectares;
                if count as f64 > most {
                    wrong.push(format!("{count} {} on {hectares:.2} ha", ALL[species].name));
                }
                if hectares >= 1.0 {
                    seen.lock().unwrap()[species] += count as f64;
                    room.lock().unwrap()[species] += hectares;
                }
            }
        }
        wrong
    });
    let (seen, room) = (seen.into_inner().unwrap(), room.into_inner().unwrap());
    for (index, species) in ALL.iter().enumerate() {
        let (Home::Pasture { per_hectare, .. } | Home::Waterside { per_hectare, .. }) =
            species.home
        else {
            continue;
        };
        let rate = seen[index] / room[index];
        println!(
            "{}: {rate:.1} a hectare over {:.0} ha",
            species.name, room[index]
        );
        assert!(
            rate >= f64::from(per_hectare[0]) * 0.8 && rate <= f64::from(per_hectare[1]) * 1.1,
            "{}: {rate:.1} a hectare, {per_hectare:?} published",
            species.name
        );
    }
}

#[test]
#[ignore = "lays 160 maps out with the generator, minutes: cargo test --release -p atrium-map -- --ignored"]
fn every_kind_of_animal_lives_on_some_map() {
    let seen = Mutex::new([0usize; ALL.len()]);
    over_every_map(|map| {
        for (herd, index) in map.animals() {
            seen.lock().unwrap()[herd.members[index].species] += 1;
        }
        Vec::new()
    });
    let seen = seen.into_inner().unwrap();
    for (species, count) in ALL.iter().zip(seen) {
        println!("{}: {count} on 160 maps", species.name);
        // the wild ones are seldom seen, but on some map
        let least = match species.home {
            Home::Territory { .. } => 10,
            _ => 40,
        };
        assert!(count > least, "{}: {count} on 160 maps", species.name);
    }
}

/// The maps the movement is followed on, one of each coast and one more.
pub(super) fn followed() -> impl Iterator<Item = Peopled> {
    [
        (30, 26, Coast::Dutch, 1),
        (30, 26, Coast::Dutch, 7),
        (30, 26, Coast::Chalk, 2),
        (30, 26, Coast::Cornish, 3),
    ]
    .into_iter()
    .map(|(columns, rows, coast, seed)| Peopled::new(columns, rows, coast, seed))
}

#[test]
#[ignore = "lays maps out with the generator: cargo test --release -p atrium-map -- --ignored"]
fn nothing_jumps_spins_or_slides() {
    const STEP: f64 = 0.2;
    let mut wrong = Vec::new();
    for map in followed() {
        assert!(
            !map.fences.is_empty(),
            "{} has no fence to keep to",
            map.name
        );
        for (herd, index) in map.animals() {
            let member = &herd.members[index];
            let species = ALL[member.species];
            let measures = species.measures();
            // the fastest of its deeds is a run
            let run = match species.home {
                Home::Territory { deeds, .. } => deeds
                    .iter()
                    .filter_map(|(_, deed)| match deed {
                        Deed::Move(_, _, faster) => Some(*faster),
                        _ => None,
                    })
                    .fold(1.0, f32::max),
                _ => 1.0,
            };
            let fastest = f64::from((species.walk_speed * run).max(species.swim_speed));
            let mut before = behaviour::state(herd, index, 0.0);
            // twenty minutes, several rounds of every herd
            for tick in 1..6000 {
                let time = f64::from(tick) * STEP;
                let now = behaviour::state(herd, index, time);
                let moved = (now.east - before.east).hypot(now.north - before.north);
                let turned = (now.heading - before.heading).to_degrees();
                let turned = (turned + 540.0).rem_euclid(360.0) - 180.0;
                let what = format!(
                    "{}: a {} at {time:.1} s, {:?} after {:?}",
                    map.name, species.name, now.clip, before.clip
                );
                if now.wet == 0.0
                    && map.fences.iter().any(|&line| {
                        (line.0 .0 - now.east).abs() < 8.0
                            && goes_over((before.east, before.north), (now.east, now.north), line)
                    })
                {
                    wrong.push(format!("{what} went through a fence"));
                }
                if moved > fastest * STEP * 1.1 + 0.005 {
                    wrong.push(format!("{what} moved {moved:.2} m in {STEP} s"));
                }
                if f64::from(turned.abs()) > f64::from(species.turn_rate) * STEP * 1.3 + 1.0 {
                    wrong.push(format!("{what} turned {turned:.0} degrees in {STEP} s"));
                }
                // feet do not slide: what a walking animal covers is what its steps cover
                let stride = match now.clip {
                    Clip::Walk => measures.stride_walk,
                    Clip::GrazeWalk => measures.stride_graze,
                    _ => 0.0,
                };
                if stride > 0.0 && now.clip == before.clip && now.blend >= 1.0 && now.wet == 0.0 {
                    let steps = (now.phase - before.phase).rem_euclid(1.0);
                    let covered = f64::from(steps * stride * member.size);
                    // a turn on the spot steps without covering ground; a run covers more than a stride from
                    // one look to the next, so only what is over the whole strides counts
                    let whole = f64::from(stride * member.size);
                    let over = (covered - moved).rem_euclid(whole);
                    if moved > 0.001 && over.min(whole - over) > moved * 0.15 + 0.01 {
                        wrong.push(format!(
                            "{what} covered {moved:.3} m with steps of {covered:.3} m"
                        ));
                    }
                }
                before = now;
            }
        }
    }
    let mut kinds: HashMap<String, usize> = HashMap::new();
    for why in &wrong {
        let kind = why
            .split(": a ")
            .nth(1)
            .unwrap_or("")
            .split(" at ")
            .next()
            .unwrap_or("");
        let what = why
            .split(" s, ")
            .nth(1)
            .unwrap_or("")
            .split(' ')
            .take(4)
            .collect::<Vec<_>>()
            .join(" ");
        *kinds.entry(format!("{kind} {what}")).or_default() += 1;
    }
    eprintln!("KINDS {kinds:?}");
    assert!(
        wrong.is_empty(),
        "{} faults, among them:\n{}",
        wrong.len(),
        wrong[..wrong.len().min(20)].join("\n")
    );
}

#[test]
#[ignore = "lays 160 maps out with the generator, minutes: cargo test --release -p atrium-map -- --ignored"]
fn groups_with_room_on_the_water_paddle_somewhere() {
    let groups = AtomicUsize::new(0);
    let still = Mutex::new(Vec::new());
    over_every_map(|map| {
        for (herd, index) in map.animals() {
            let species = ALL[herd.members[index].species];
            // one of each group that lives on the water and has a few metres to go
            if index != 0 || herd.room < 2.0 || !herd.stations[0].water {
                continue;
            }
            groups.fetch_add(1, Ordering::Relaxed);
            let start = behaviour::state(herd, index, 0.0);
            let far = (1..300)
                .map(|step| behaviour::state(herd, index, f64::from(step * 6)))
                .map(|state| (state.east - start.east).hypot(state.north - start.north))
                .fold(0.0, f64::max);
            if far < 1.0 {
                let why = format!("{}: a {} got {far:.2} m", map.name, species.name);
                still.lock().unwrap().push(why);
            }
        }
        Vec::new()
    });
    let (groups, still) = (groups.into_inner(), still.into_inner().unwrap());
    println!("{} of {groups} groups stayed put", still.len());
    assert!(groups > 1000, "{groups} groups with room");
    // those have room in the way they do not go: in a ditch, or between two banks
    assert!(
        still.len() * 15 <= groups,
        "{} of {groups} groups stayed put, among them: {:?}",
        still.len(),
        &still[..still.len().min(10)]
    );
}

#[test]
#[ignore = "lays maps out with the generator: cargo test --release -p atrium-map -- --ignored"]
fn the_same_map_and_time_give_the_same_animals() {
    let states = || -> Vec<State> {
        followed()
            .flat_map(|map| {
                map.animals()
                    .map(|(herd, index)| behaviour::state(herd, index, 432.1))
                    .collect::<Vec<_>>()
            })
            .collect()
    };
    let first = states();
    assert!(!first.is_empty());
    assert_eq!(first, states());
}

#[test]
#[ignore = "lays 160 maps out with the generator, minutes: cargo test --release -p atrium-map -- --ignored"]
fn one_cow_in_six_is_brown_and_herds_are_mixed() {
    // cows, brown ones, herds of at least eight, those of them with both coats
    let counts = [const { AtomicUsize::new(0) }; 4];
    over_every_map(|map| {
        for herd in &map.herds {
            let cows = |brown: bool| {
                let of = |member: &&herds::Member| {
                    ALL[member.species].other_coat.is_some() && member.other_coat == brown
                };
                herd.members.iter().filter(of).count()
            };
            let (brown, black) = (cows(true), cows(false));
            let large = usize::from(brown + black >= 8);
            let both = large * usize::from(brown > 0 && black > 0);
            for (count, more) in counts.iter().zip([brown + black, brown, large, both]) {
                count.fetch_add(more, Ordering::Relaxed);
            }
        }
        Vec::new()
    });
    let [cows, brown, herds, mixed] = counts.map(AtomicUsize::into_inner);
    println!("{cows} cows, {brown} brown; {herds} herds of eight and more, {mixed} mixed");
    let share = brown as f64 / cows as f64;
    assert!((0.13..0.19).contains(&share), "{brown} of {cows} are brown");
    assert!(mixed * 2 > herds, "{mixed} of {herds} herds are mixed");
}

#[test]
fn an_animal_line_says_a_species_a_place_and_if_it_wants_what_it_does() {
    let placed = super::Placed::parse("sheep at=10,-4").unwrap();
    assert_eq!(placed.at, (10.0, -4.0));
    assert_eq!(placed.doing, Clip::Stand);
    // a compass' east is a heading of 0
    assert_eq!(placed.heading, 0.0);
    let placed = super::Placed::parse("swan at=1,2 heading=0 doing=dabble").unwrap();
    assert_eq!(placed.doing, Clip::Dabble);
    assert!((placed.heading - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
    assert_eq!(
        super::Placed::parse("goose at=1,2 doing=graze-walk")
            .unwrap()
            .doing,
        Clip::GrazeWalk
    );
    for wrong in [
        "",
        "wolf at=1,2",
        "sheep",
        "sheep at=1",
        "sheep at=1,2 doing=flying",
        "sheep at=1,2 colour=red",
    ] {
        assert!(super::Placed::parse(wrong).is_err(), "{wrong}");
    }
}

#[test]
fn a_scenario_sends_a_walker_from_one_place_to_another_at_a_pace() {
    let walk = super::Walk::parse("from=0,0 to=30,40 speed=2 at=5").unwrap();
    assert_eq!(walk.at(4.0).at, (0.0, 0.0));
    assert_eq!(walk.at(4.0).goes, (0.0, 0.0));
    let between = walk.at(10.0);
    assert!((between.at.0 - 6.0).abs() < 1e-9 && (between.at.1 - 8.0).abs() < 1e-9);
    assert!((between.goes.0.hypot(between.goes.1) - 2.0).abs() < 1e-9);
    assert_eq!(walk.at(100.0).at, (30.0, 40.0));
    assert_eq!(walk.at(100.0).goes, (0.0, 0.0));
    for wrong in [
        "from=0,0",
        "from=0 to=1,1",
        "from=0,0 to=1,1 speed=0",
        "to=1,1 from=0,0 by=2",
    ] {
        assert!(super::Walk::parse(wrong).is_err(), "{wrong}");
    }
}
