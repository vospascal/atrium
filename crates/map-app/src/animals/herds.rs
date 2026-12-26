//! Which animals live where: from the habitats of the map's pieces, the herds of each piece. Pure, and the same
//! every time for the same ground.
//!
//! A field or a water that runs over several pieces is one (`join`): which species a field holds, and whether a
//! water has swans, is picked for the whole of it, by the name it keeps (`habitat::Part::key`). Each piece holds
//! its own share of the animals on its own part, so a painted piece changes only its herds and those of fields
//! that run into it.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use atrium_tiles::Piece;

use super::behaviour::{Kept, HOMEWARD, PADDLE_REACH};
use super::habitat::{mix, place_hash, Habitat, Part, ACROSS, EDGE, GRAZE, SWIM, WADE, WATERSIDE};
use super::route::Route;
use super::species::{Clip, Home, Species, ALL};

/// Square metres a field's part needs before anything lives on it.
const LEAST_FIELD: u32 = 1500;
/// A part of a field smaller than this many square metres (three or four sheep's ground, two cows') keeps no
/// animals of its own: its share goes to the field's largest part, so that no sliver over a piece's side has a
/// lone sheep standing apart from its flock.
const LEAST_SHARE: u32 = 3500;
/// Square metres of water a group of water birds needs.
const LEAST_WATER: u32 = 40;
/// How near two of a group stand at the nearest, as a share of the species' spacing.
const NEAREST: f64 = 0.75;
/// How much room two herds' disks keep between them, in metres.
const APART: f32 = 0.6;

/// What one field or water is, over all the pieces it runs over.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Whole {
    pub samples: u32,
    pub key: u64,
    /// The part with the most of it: what lives once in the whole lives there.
    pub largest: (Piece, u16),
    /// For a field: the samples of the largest water beside it.
    pub water_beside: u32,
    /// The samples of the other parts too small to keep animals of their own (`LEAST_SHARE`).
    pub lent: u32,
}

/// The fields and waters of the map, each part's whole.
#[derive(Debug, Default)]
pub struct Joined {
    fields: HashMap<(Piece, u16), Whole>,
    waters: HashMap<(Piece, u16), Whole>,
}

impl Joined {
    pub fn field(&self, piece: Piece, label: u16) -> Option<Whole> {
        self.fields.get(&(piece, label)).copied()
    }

    pub fn water(&self, piece: Piece, label: u16) -> Option<Whole> {
        self.waters.get(&(piece, label)).copied()
    }

    /// What the herds of `piece` are made from, beside its own habitat: a change of it remakes them.
    pub fn signature(&self, piece: Piece, habitat: &Habitat) -> u64 {
        let mut signature = 0;
        let mut take = |whole: Option<Whole>| {
            if let Some(whole) = whole {
                for part in [
                    whole.key,
                    u64::from(whole.samples),
                    u64::from(whole.water_beside),
                    u64::from(whole.lent),
                    u64::from(whole.largest.0 == piece),
                ] {
                    signature = mix(signature ^ part);
                }
            }
        };
        for label in 1..=habitat.fields.parts.len() {
            take(self.field(piece, label as u16));
        }
        for label in 1..=habitat.waters.parts.len() {
            take(self.water(piece, label as u16));
        }
        signature
    }
}

/// The parts of every piece joined where they meet across a side.
pub fn join(habitats: &BTreeMap<Piece, Arc<Habitat>>) -> Joined {
    let waters = join_parts(habitats, |habitat| &habitat.waters);
    let fields = join_parts(habitats, |habitat| &habitat.fields);
    let mut joined = Joined { fields, waters };
    // the water beside a field, over every part of the field
    let mut beside: HashMap<u64, u32> = HashMap::new();
    for (&piece, habitat) in habitats {
        for (index, part) in habitat.fields.parts.iter().enumerate() {
            let Some(whole) = joined.field(piece, index as u16 + 1) else {
                continue;
            };
            let most = part
                .beside
                .iter()
                .filter_map(|&label| joined.water(piece, label))
                .map(|water| water.samples)
                .max()
                .unwrap_or(0);
            let held = beside.entry(whole.key).or_default();
            *held = (*held).max(most);
        }
    }
    for whole in joined.fields.values_mut() {
        whole.water_beside = beside.get(&whole.key).copied().unwrap_or(0);
    }
    joined
}

fn join_parts(
    habitats: &BTreeMap<Piece, Arc<Habitat>>,
    parts_of: impl Fn(&Habitat) -> &super::habitat::Parts,
) -> HashMap<(Piece, u16), Whole> {
    // every part of every piece, then those that share a sample of a side made one
    let mut number: HashMap<(Piece, u16), usize> = HashMap::new();
    let mut keys = Vec::new();
    for (&piece, habitat) in habitats {
        for (index, _) in parts_of(habitat).parts.iter().enumerate() {
            number.insert((piece, index as u16 + 1), keys.len());
            keys.push((piece, index as u16 + 1));
        }
    }
    let mut parent: Vec<usize> = (0..keys.len()).collect();
    fn root(parent: &mut [usize], mut at: usize) -> usize {
        while parent[at] != at {
            parent[at] = parent[parent[at]];
            at = parent[at];
        }
        at
    }
    for (&piece, habitat) in habitats {
        let parts = parts_of(habitat);
        for (column_step, row_step) in [(1, 0), (0, 1)] {
            let next = Piece::new(piece.column() + column_step, piece.row() + row_step);
            let Some(other) = habitats.get(&next) else {
                continue;
            };
            let other = parts_of(other);
            for along in 0..ACROSS {
                let (here, there) = if column_step == 1 {
                    (parts.label(ACROSS - 1, along), other.label(0, along))
                } else {
                    (parts.label(along, ACROSS - 1), other.label(along, 0))
                };
                if here != 0 && there != 0 {
                    let a = root(&mut parent, number[&(piece, here)]);
                    let b = root(&mut parent, number[&(next, there)]);
                    parent[a.max(b)] = a.min(b);
                }
            }
        }
    }
    let part_of = |key: &(Piece, u16)| -> &Part {
        &parts_of(&habitats[&key.0]).parts[usize::from(key.1) - 1]
    };
    let mut wholes: HashMap<usize, (Whole, u32)> = HashMap::new();
    for (index, key) in keys.iter().enumerate() {
        let part = part_of(key);
        let top = root(&mut parent, index);
        let (whole, most) = wholes.entry(top).or_insert((
            Whole {
                samples: 0,
                key: u64::MAX,
                largest: *key,
                water_beside: 0,
                lent: 0,
            },
            0,
        ));
        whole.samples += part.samples;
        whole.key = whole.key.min(part.key);
        if part.samples > *most {
            *most = part.samples;
            whole.largest = *key;
        }
    }
    for (index, key) in keys.iter().enumerate() {
        let samples = part_of(key).samples;
        let top = root(&mut parent, index);
        if let Some((whole, _)) = wholes.get_mut(&top) {
            if samples < LEAST_SHARE && whole.largest != *key {
                whole.lent += samples;
            }
        }
    }
    keys.iter()
        .enumerate()
        .map(|(index, key)| (*key, wholes[&root(&mut parent, index)].0))
        .collect()
}

/// An animal of a herd.
#[derive(Debug, Clone, PartialEq)]
pub struct Member {
    /// Its index in `species::ALL`.
    pub species: usize,
    /// Its place in the group, from the herd's origin, in metres east and north.
    pub home: (f64, f64),
    pub seed: u64,
    /// How large it is, about 1.
    pub size: f32,
    /// How light its coat is, -1 to 1.
    pub tint: f32,
    /// Whether it has its species' other coat (`Species::other_coat`).
    pub other_coat: bool,
}

/// Somewhere the whole group goes: how far from its home, and whether that is on the water.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Station {
    pub shift: (f64, f64),
    pub water: bool,
}

/// A flock, a herd, or a few birds on a water.
#[derive(Debug, Clone)]
pub struct Herd {
    /// What its animals are doing this round, worked out once (`behaviour.rs`).
    pub(super) kept: Kept,
    pub habitat: Option<Arc<Habitat>>,
    pub origin: (f64, f64),
    pub members: Vec<Member>,
    /// Home first.
    pub stations: Vec<Station>,
    pub seed: u64,
    /// How far from the origin any of it gets.
    pub reach: f32,
    /// How far the group may paddle off together from its places, clear of the other groups.
    pub room: f32,
    /// The way along an edge it keeps to, if it is one that does (`route.rs`).
    pub(super) route: Option<Route>,
    /// What it does instead of living: one loop, facing one way (an `animal:` line of a scenario).
    pub fixed: Option<(Clip, f32)>,
}

impl Herd {
    /// One animal put down somewhere to do one thing.
    pub fn placed(species: usize, at: (f64, f64), heading: f32, clip: Clip, seed: u64) -> Herd {
        Herd {
            kept: Kept::default(),
            habitat: None,
            origin: at,
            members: vec![Member {
                species,
                home: (0.0, 0.0),
                seed,
                size: 1.0,
                tint: 0.0,
                other_coat: false,
            }],
            stations: vec![Station {
                shift: (0.0, 0.0),
                water: matches!(clip, Clip::Swim | Clip::Float | Clip::Dabble | Clip::Sleep)
                    && ALL[species].swims(),
            }],
            seed,
            reach: 1.0,
            room: 0.0,
            route: None,
            fixed: Some((clip, heading)),
        }
    }

    /// Whether it never leaves the water.
    pub fn swimmers(&self) -> bool {
        self.stations.iter().all(|station| station.water)
    }

    /// Whether its home is on the water, though it may walk ashore.
    pub fn at_home_on_water(&self) -> bool {
        self.stations[0].water
    }

    /// The station where birds of the water go ashore, the last of theirs.
    pub fn ashore(&self) -> Option<usize> {
        let last = self.stations.len() - 1;
        (self.at_home_on_water() && !self.stations[last].water).then_some(last)
    }
}

/// A source of numbers for one herd's making.
pub(super) struct Random(pub u64);

impl Random {
    pub(super) fn unit(&mut self) -> f64 {
        self.0 = mix(self.0);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.unit()
    }
}

/// A number in [0, 1) of a name and what it is asked for.
pub(super) fn unit(key: u64, salt: u64) -> f64 {
    Random(key ^ salt.wrapping_mul(0xD6E8_FEB8_6659_FD93)).unit()
}

/// `value` rounded down or up, up as often as its part over the whole says.
fn rounded(value: f64, chance: f64) -> usize {
    value.floor() as usize + usize::from(chance < value.fract())
}

/// The way of one animal from its home to one of its stations (a spot, for home itself), and how far round it
/// must be clear.
type Way = ((f64, f64), (f64, f64), f32);
/// The ways of the animals of the piece, which others keep out of.
type Taken = Vec<Way>;

fn keeps_off(taken: &Taken, from: (f64, f64), to: (f64, f64), radius: f32) -> bool {
    taken.iter().all(|&(theirs_from, theirs_to, other)| {
        between_ways((from, to), (theirs_from, theirs_to)) >= f64::from(radius + other + APART)
    })
}

/// How near two straight ways come to each other.
fn between_ways(one: ((f64, f64), (f64, f64)), other: ((f64, f64), (f64, f64))) -> f64 {
    // which side of the way from `from` to `to` a point is on
    let side = |from: (f64, f64), to: (f64, f64), at: (f64, f64)| {
        (to.0 - from.0) * (at.1 - from.1) - (to.1 - from.1) * (at.0 - from.0)
    };
    let crosses = side(one.0, one.1, other.0) * side(one.0, one.1, other.1) < 0.0
        && side(other.0, other.1, one.0) * side(other.0, other.1, one.1) < 0.0;
    if crosses {
        return 0.0;
    }
    off_way(one.0, other.0, other.1)
        .min(off_way(one.1, other.0, other.1))
        .min(off_way(other.0, one.0, one.1))
        .min(off_way(other.1, one.0, one.1))
}

/// How far a point is off the straight way from one place to another.
fn off_way(point: (f64, f64), from: (f64, f64), to: (f64, f64)) -> f64 {
    let (along, to_point) = (
        (to.0 - from.0, to.1 - from.1),
        (point.0 - from.0, point.1 - from.1),
    );
    let length = along.0 * along.0 + along.1 * along.1;
    let share = if length > 0.0 {
        ((to_point.0 * along.0 + to_point.1 * along.1) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (to_point.0 - along.0 * share).hypot(to_point.1 - along.1 * share)
}

/// How far round an animal's own place must be clear: what it strays, and half its length on land, where
/// a head over a path or a fence would show; on water its head may reach over the bank.
fn clear_radius(species: &Species, water: bool) -> f32 {
    species.wander + if water { 0.1 } else { species.length * 0.45 }
}

/// How deep a bird that wades likes to stand at least, in metres (by eye).
const IN_THE_SHALLOWS: f32 = 0.08;

/// A bird that wades stands where it can get away from a walker who comes from any side but one, on foot: this many of
/// sixteen ways lead off for so many metres.
const WAYS_OFF: usize = 4;
const OFF_FOR: f64 = 5.0;

/// How many of sixteen ways lead off from a place over ground of `mask`, with room for a bird.
fn ways_off(habitat: &Habitat, at: (f64, f64), mask: u16) -> usize {
    let open = |turn: &i32| {
        let way = f64::from(*turn) * std::f64::consts::FRAC_PI_8;
        let to = |far: f64| (at.0 + way.cos() * far, at.1 + way.sin() * far);
        habitat.corridor(to(1.0), to(OFF_FOR), 0.6, mask) && habitat.clear(at.0, at.1, 0.0, mask)
    };
    (0..16).filter(open).count()
}

/// Up to `count` places in one part, loosely `spacing` apart round one of its samples.
#[allow(clippy::too_many_arguments)]
fn gather(
    habitat: &Habitat,
    cells: &[u32],
    on: impl Fn(usize, usize) -> bool,
    count: usize,
    species: &Species,
    mask: u16,
    taken: &Taken,
    random: &mut Random,
) -> Vec<(f64, f64)> {
    let corner = habitat.corner();
    let wades = mask == WADE;
    let radius = if wades {
        species.wander
    } else {
        clear_radius(species, mask == SWIM)
    };
    let spacing = f64::from(species.spacing);
    let mut best: Vec<(f64, f64)> = Vec::new();
    // a flock that grazes beside water settles near its edge, if it finds room there
    let waterside = matches!(species.home, Home::Waterside { .. });
    // and one that wades stands in the shallows, if there are any with room, or else on the bank
    for attempt in 0..80 {
        let cell = cells[(random.unit() * cells.len() as f64) as usize % cells.len()] as usize;
        let anchor = (
            corner.0 + (cell % ACROSS) as f64,
            corner.1 - (cell / ACROSS) as f64,
        );
        if waterside && attempt < 60 && !by_water(habitat, anchor) {
            continue;
        }
        // thrown down round the anchor one by one, each kept if it has its own room: a flock stands loosely,
        // not in rows
        let across = spacing * (count as f64).sqrt() * 0.68;
        let mut found: Vec<(f64, f64)> = Vec::with_capacity(count);
        for _ in 0..count * 24 {
            if found.len() == count {
                break;
            }
            let way = random.between(0.0, std::f64::consts::TAU);
            let far = random.unit().sqrt() * across;
            let at = (anchor.0 + way.cos() * far, anchor.1 + way.sin() * far);
            let column = (at.0 - corner.0).round();
            let row = (corner.1 - at.1).round();
            let on_it = (0.0..ACROSS as f64).contains(&column)
                && (0.0..ACROSS as f64).contains(&row)
                && on(column as usize, row as usize);
            if on_it
                && !(wades && attempt < 60 && habitat.depth(at.0, at.1) < IN_THE_SHALLOWS)
                && found
                    .iter()
                    .all(|other| (at.0 - other.0).hypot(at.1 - other.1) >= spacing * NEAREST)
                && habitat.clear(at.0, at.1, radius, mask)
                && keeps_off(taken, at, at, radius)
                && (!wades || ways_off(habitat, at, species.wary.over) >= WAYS_OFF)
            {
                found.push(at);
            }
        }
        if found.len() > best.len() {
            best = found;
        }
        if best.len() == count {
            break;
        }
    }
    best
}

/// Whether there is water to swim on within a short walk of a point.
fn by_water(habitat: &Habitat, at: (f64, f64)) -> bool {
    [6.0, 11.0, 16.0].iter().any(|&far| {
        (0..12).any(|turn| {
            let way = f64::from(turn) * std::f64::consts::TAU / 12.0;
            habitat.at(at.0 + way.cos() * far, at.1 + way.sin() * far, SWIM)
        })
    })
}

/// The herd of `homes`, with the places the whole group can go to, and what it takes of the piece.
fn herd_of(
    habitat: &Arc<Habitat>,
    species: &[usize],
    homes: &[(f64, f64)],
    own_mask: u16,
    taken: &mut Taken,
    random: &mut Random,
) -> Herd {
    let main = ALL[species[0]];
    let amphibious = matches!(main.home, Home::Waterside { .. });
    let origin = (
        homes.iter().map(|home| home.0).sum::<f64>() / homes.len() as f64,
        homes.iter().map(|home| home.1).sum::<f64>() / homes.len() as f64,
    );
    let water = own_mask == SWIM;
    let mut stations = vec![Station {
        shift: (0.0, 0.0),
        water,
    }];
    let radius = clear_radius(main, water);
    let (shortest, longest) = if water {
        (f64::from(main.spacing) * 2.0, f64::from(main.spacing) * 7.0)
    } else {
        (f64::from(main.spacing) * 1.5, f64::from(main.spacing) * 4.5)
    };
    // how broad the way between two places has to be: a wild animal sets out from wherever it has strayed to
    let wild = matches!(main.home, Home::Territory { .. });
    let fits = |shift: (f64, f64), mask_at_end: u16, travel: u16| {
        homes.iter().all(|home| {
            let to = (home.0 + shift.0, home.1 + shift.1);
            let radius = clear_radius(main, mask_at_end == SWIM);
            // the way between: a wild animal sets out from wherever it has strayed to, so it has to be broader
            let wide = if wild {
                main.wander + 0.2
            } else {
                radius.min(main.wander * 0.5 + 0.2)
            };
            habitat.clear(to.0, to.1, radius, mask_at_end)
                && habitat.corridor(*home, to, wide, travel)
                && keeps_off(taken, *home, to, radius)
        })
    };
    let mask_travel = if amphibious { GRAZE | SWIM } else { own_mask };
    // a flock or a herd of cows drifts over its field as it grazes: a chain of places, each a little further on
    // than the last, that it goes along and back
    if drifts(main) {
        // its own throw, so that how a flock drifts moves no other animal of the map
        let mut random = Random(mix(
            homes[0].0.to_bits() ^ homes[0].1.to_bits().rotate_left(32)
        ));
        let mut way = random.between(0.0, std::f64::consts::TAU);
        let mut last = (0.0, 0.0);
        for _ in 0..DRIFT_TRIES {
            if stations.len() >= DRIFT_PLACES {
                break;
            }
            way += random.between(-0.7, 0.7);
            let far = random.between(DRIFT_LEAST, DRIFT_MOST);
            let shift: (f64, f64) = (last.0 + way.cos() * far, last.1 + way.sin() * far);
            let free = homes.iter().all(|home| {
                let from = (home.0 + last.0, home.1 + last.1);
                let to = (home.0 + shift.0, home.1 + shift.1);
                habitat.clear(to.0, to.1, radius, own_mask)
                    && habitat.corridor(from, to, radius.min(main.wander * 0.5 + 0.2), own_mask)
                    && keeps_off(taken, from, to, radius)
            });
            if free {
                stations.push(Station {
                    shift,
                    water: false,
                });
                last = shift;
            } else {
                way += 2.1;
            }
        }
    }
    let tries = if amphibious { 96 } else { 24 };
    for _ in 0..tries {
        if stations.len() >= 3 || drifts(main) {
            break;
        }
        let way = random.between(0.0, std::f64::consts::TAU);
        let far = random.between(shortest, longest);
        let shift = (way.cos() * far, way.sin() * far);
        // a flock that swims looks for water to go to, one of them at least
        let wants_water = amphibious && !stations.iter().any(|station| station.water);
        let ends: &[u16] = if amphibious {
            if wants_water {
                &[SWIM]
            } else {
                &[GRAZE]
            }
        } else {
            &[0]
        };
        let end = if ends[0] == 0 { own_mask } else { ends[0] };
        if fits(shift, end, mask_travel) {
            stations.push(Station {
                shift,
                water: end == SWIM,
            });
        }
    }
    let mut reach = 0.0f64;
    for home in homes {
        let mut last = *home;
        for station in &stations {
            let at = (home.0 + station.shift.0, home.1 + station.shift.1);
            reach = reach.max((at.0 - origin.0).hypot(at.1 - origin.1));
            taken.push((if drifts(main) { last } else { *home }, at, radius));
            last = at;
        }
    }
    let members = homes
        .iter()
        .zip(species)
        .map(|(&home, &species)| {
            let seed = mix(random.0 ^ (home.0.to_bits() ^ home.1.to_bits().rotate_left(17)));
            let spread = ALL[species].size_spread;
            Member {
                species,
                home: (home.0 - origin.0, home.1 - origin.1),
                seed,
                size: 1.0 + spread * (unit(seed, 11) as f32 * 2.0 - 1.0),
                tint: unit(seed, 12) as f32 * 2.0 - 1.0,
                other_coat: ALL[species]
                    .other_coat
                    .as_ref()
                    .is_some_and(|coat| (unit(seed, 13) as f32) < coat.share),
            }
        })
        .collect();
    Herd {
        kept: Kept::default(),
        habitat: Some(Arc::clone(habitat)),
        origin,
        members,
        stations,
        seed: mix(random.0),
        reach: reach as f32 + main.length + main.wander,
        room: 0.0,
        route: None,
        fixed: None,
    }
}

/// Whether a herd of this species drifts over its field: sheep and cows. Grazing stock move on as they eat, some
/// kilometres a day on open range; a field's herd goes along its places a round each (README).
pub(super) fn drifts(species: &Species) -> bool {
    matches!(species.home, Home::Pasture { .. })
}

/// The places of a drifting herd: how many at the most, how far apart, and how often one is tried.
const DRIFT_PLACES: usize = 9;
const DRIFT_LEAST: f64 = 3.0;
const DRIFT_MOST: f64 = 5.0;
const DRIFT_TRIES: usize = 60;

/// The species a field holds, if any.
fn field_species(whole: Whole) -> Option<usize> {
    if whole.samples < LEAST_FIELD {
        return None;
    }
    let hectares = whole.samples as f32 / 10_000.0;
    for (index, species) in ALL.iter().enumerate() {
        if let Home::Waterside {
            least_hectares,
            water_square_metres,
            share,
            ..
        } = species.home
        {
            if hectares >= least_hectares
                && whole.water_beside as f32 >= water_square_metres
                && unit(whole.key, 1 + index as u64) < f64::from(share)
            {
                return Some(index);
            }
        }
    }
    let large_enough = |species: &Species| match species.home {
        Home::Pasture {
            least_hectares,
            share,
            ..
        } if hectares >= least_hectares => Some(share),
        _ => None,
    };
    let total: f32 = ALL.iter().filter_map(|species| large_enough(species)).sum();
    let mut at = unit(whole.key, 20) as f32 * total;
    for (index, species) in ALL.iter().enumerate() {
        if let Some(share) = large_enough(species) {
            if at < share {
                return Some(index);
            }
            at -= share;
        }
    }
    None
}

/// How many of a field's species a part of it holds, `largest` for the field's largest part.
fn head_count(species: &Species, whole: Whole, part: &Part, largest: bool) -> usize {
    let (Home::Pasture { per_hectare, .. } | Home::Waterside { per_hectare, .. }) = species.home
    else {
        return 0;
    };
    let rate = f64::from(per_hectare[0])
        + f64::from(per_hectare[1] - per_hectare[0]) * unit(whole.key, 30);
    let samples = match largest {
        true => part.samples + whole.lent,
        false if part.samples < LEAST_SHARE => 0,
        false => part.samples,
    };
    rounded(f64::from(samples) / 10_000.0 * rate, unit(part.key, 31))
}

/// Gives each group on the water its room to paddle off in: half of what parts its places from everywhere the
/// nearest other group gets to, its places and the ways between them, so that two can never meet, and no more
/// than its kind paddles.
fn make_room(herds: &mut [Herd]) {
    // the way of each animal of each group from home to every one of its stations, and how much it takes
    let ways: Vec<Vec<Way>> = herds
        .iter()
        .map(|herd| {
            let radius = clear_radius(ALL[herd.members[0].species], true);
            herd.stations
                .iter()
                .flat_map(|station| {
                    herd.members.iter().map(move |member| {
                        let home = (herd.origin.0 + member.home.0, herd.origin.1 + member.home.1);
                        let there = (home.0 + station.shift.0, home.1 + station.shift.1);
                        (home, there, radius)
                    })
                })
                .collect()
        })
        .collect();
    for (index, herd) in herds.iter_mut().enumerate() {
        let main = ALL[herd.members[0].species];
        if !main.swims() {
            continue;
        }
        let mut room = f64::from(main.wander * PADDLE_REACH);
        for (other, theirs) in ways.iter().enumerate() {
            if other == index {
                continue;
            }
            // a group paddles off only from a station, the far end of a way
            for &(_, mine, radius) in &ways[index] {
                for &(from, to, other_radius) in theirs {
                    let free = off_way(mine, from, to) - f64::from(radius + other_radius + APART);
                    room = room.min((free / 2.0).max(0.0));
                }
            }
        }
        herd.room = room as f32;
        herd.reach += herd.room;
    }
}

/// The herds of a piece.
pub fn of_piece(piece: Piece, habitat: &Arc<Habitat>, joined: &Joined) -> Vec<Herd> {
    let mut herds = Vec::new();
    let mut taken = Taken::new();
    // the fields: those of the waterside flocks first, which take water too
    let mut fields: Vec<(usize, Whole, u16)> = (1..=habitat.fields.parts.len() as u16)
        .filter_map(|label| {
            let whole = joined.field(piece, label)?;
            Some((field_species(whole)?, whole, label))
        })
        .collect();
    fields.sort_by_key(|(species, _, label)| (!ALL[*species].swims(), *label));
    for (species, whole, label) in fields {
        let part = &habitat.fields.parts[usize::from(label) - 1];
        let count = head_count(ALL[species], whole, part, whole.largest == (piece, label));
        if count == 0 {
            continue;
        }
        let mut random = Random(part.key);
        // a large field holds several flocks
        let most = if ALL[species].swims() { 24 } else { 16 };
        let groups = count.div_ceil(most);
        for group in 0..groups {
            let size = count / groups + usize::from(group < count % groups);
            let homes = gather(
                habitat,
                &habitat.fields.parts[usize::from(label) - 1].cells,
                |column, row| habitat.fields.label(column, row) == label,
                size,
                ALL[species],
                GRAZE,
                &taken,
                &mut random,
            );
            if !homes.is_empty() {
                let kinds = vec![species; homes.len()];
                herds.push(herd_of(
                    habitat,
                    &kinds,
                    &homes,
                    GRAZE,
                    &mut taken,
                    &mut random,
                ));
            }
        }
    }
    // the waters: pairs of the large ones first, then the small groups
    for label in 1..=habitat.waters.parts.len() as u16 {
        let Some(whole) = joined.water(piece, label) else {
            continue;
        };
        let part = &habitat.waters.parts[usize::from(label) - 1];
        let mut random = Random(mix(part.key ^ 0x7777));
        for (species, pair) in ALL.iter().enumerate() {
            let Home::Pairs {
                least_square_metres,
                square_metres_a_pair,
                share,
            } = pair.home
            else {
                continue;
            };
            if whole.largest != (piece, label) || (whole.samples as f32) < least_square_metres {
                continue;
            }
            let pairs = usize::from(unit(whole.key, 5) < f64::from(share))
                + ((whole.samples as f32 - least_square_metres) / square_metres_a_pair) as usize;
            for _ in 0..pairs {
                let homes = gather(
                    habitat,
                    &part.cells,
                    |column, row| habitat.waters.label(column, row) == label,
                    2,
                    pair,
                    SWIM,
                    &taken,
                    &mut random,
                );
                if homes.len() == 2 {
                    herds.push(herd_of(
                        habitat,
                        &[species; 2],
                        &homes,
                        SWIM,
                        &mut taken,
                        &mut random,
                    ));
                }
            }
        }
        if part.samples < LEAST_WATER {
            continue;
        }
        for (species, flock) in ALL.iter().enumerate() {
            let Home::Flocks {
                square_metres_a_group,
                most,
                mate,
            } = flock.home
            else {
                continue;
            };
            let groups = rounded(
                f64::from(part.samples) / f64::from(square_metres_a_group),
                unit(part.key, 6),
            );
            for _ in 0..groups {
                // mostly a pair
                let size = 2 + (unit(mix(random.0), 7).powi(3) * f64::from(most - 1)) as usize;
                let homes = gather(
                    habitat,
                    &part.cells,
                    |column, row| habitat.waters.label(column, row) == label,
                    size,
                    flock,
                    SWIM,
                    &taken,
                    &mut random,
                );
                if !homes.is_empty() {
                    let kinds: Vec<usize> = (0..homes.len())
                        .map(|at| if at % 2 == 1 { mate } else { species })
                        .collect();
                    herds.push(herd_of(
                        habitat,
                        &kinds,
                        &homes,
                        SWIM,
                        &mut taken,
                        &mut random,
                    ));
                }
            }
        }
    }
    make_room(&mut herds);
    territories(piece, habitat, &mut taken, &mut herds);
    // last, so that it moves no other animal of the map
    walk_ashore(&mut herds, habitat, &mut taken);
    herds
}

/// How long birds of the water swim and walk to their place ashore at the most, in seconds: under half a round.
const ASHORE_WITHIN: f64 = 35.0;

/// Gives the groups that live on the water a place ashore, the nearest the whole group can go straight to from home,
/// clear of where any other gets. Where the banks are steep, overgrown or too far off, they have none.
fn walk_ashore(herds: &mut [Herd], habitat: &Habitat, taken: &mut Taken) {
    for index in 0..herds.len() {
        let herd = &herds[index];
        let main = ALL[herd.members[0].species];
        if !matches!(main.home, Home::Pairs { .. } | Home::Flocks { .. }) {
            continue;
        }
        let of = |herd: &Herd| -> Vec<(f64, f64)> {
            let origin = herd.origin;
            let home = |member: &Member| (origin.0 + member.home.0, origin.1 + member.home.1);
            herd.members.iter().map(home).collect()
        };
        let homes = of(herd);
        let radius = clear_radius(main, false);
        let wide = main.wander * 0.5 + 0.2;
        let others: Taken = (taken.iter().copied())
            .filter(|(from, _, _)| !homes.contains(from))
            .collect();
        // where the other groups paddle about
        let paddling: Vec<((f64, f64), f64)> = (herds.iter().enumerate())
            .filter(|(other, theirs)| *other != index && theirs.room > 0.0)
            .flat_map(|(_, theirs)| {
                let round = f64::from(theirs.room + clear_radius(main, true) + radius + APART);
                let stations = theirs.stations.iter().filter(|station| station.water);
                stations.flat_map(move |station| {
                    let shift = station.shift;
                    let there = move |home: (f64, f64)| (home.0 + shift.0, home.1 + shift.1);
                    of(theirs).into_iter().map(move |home| (there(home), round))
                })
            })
            .collect();
        let dry = |at: (f64, f64)| {
            (0..8).all(|turn| {
                let way = f64::from(turn) * std::f64::consts::FRAC_PI_4;
                let far = f64::from(radius);
                habitat.depth(at.0 + way.cos() * far, at.1 + way.sin() * far) == 0.0
            })
        };
        let first = unit(herd.seed, 18) * std::f64::consts::TAU;
        let longest = ASHORE_WITHIN * f64::from(main.swim_speed * HOMEWARD);
        let shift = (4..=(longest * 2.0) as u32)
            .flat_map(|half_metres| (0..32).map(move |turn| (half_metres, turn)))
            .map(|(half_metres, turn)| {
                let way = first + f64::from(turn) * std::f64::consts::TAU / 32.0;
                let far = f64::from(half_metres) * 0.5;
                (way.cos() * far, way.sin() * far)
            })
            .find(|shift| {
                homes.iter().all(|&home| {
                    let to = (home.0 + shift.0, home.1 + shift.1);
                    habitat.clear(to.0, to.1, radius, WATERSIDE)
                        && dry(to)
                        && habitat.corridor(home, to, wide, SWIM | WATERSIDE)
                        && keeps_off(&others, home, to, radius)
                        && (paddling.iter()).all(|&(at, round)| off_way(at, home, to) >= round)
                })
            });
        let Some(shift) = shift else { continue };
        let herd = &mut herds[index];
        herd.stations.push(Station {
            shift,
            water: false,
        });
        for home in homes {
            let to = (home.0 + shift.0, home.1 + shift.1);
            taken.push((home, to, radius));
            let far = (to.0 - herd.origin.0).hypot(to.1 - herd.origin.1) as f32;
            herd.reach = herd.reach.max(far + main.length + main.wander);
        }
    }
}

/// Whether `piece` is the one of its `span` by `span` pieces that may hold a species.
fn picked(piece: Piece, span: i32, salt: u64) -> bool {
    let (column, row) = (piece.column(), piece.row());
    let cell = mix(place_hash(
        i64::from(column.div_euclid(span)),
        i64::from(row.div_euclid(span)),
    ) ^ salt);
    let span_of = span as u64;
    column.rem_euclid(span) as u64 == cell % span_of
        && row.rem_euclid(span) as u64 == cell / span_of % span_of
}

/// The animals of a piece that live on their own, on ground of their own (`Home::Territory`).
fn territories(piece: Piece, habitat: &Arc<Habitat>, taken: &mut Taken, herds: &mut Vec<Herd>) {
    for (index, species) in ALL.iter().enumerate() {
        let Home::Territory {
            ground,
            span,
            share,
            group,
            least_samples,
            ..
        } = species.home
        else {
            continue;
        };
        let salt = mix(index as u64 ^ 0x7E99);
        let here = mix(place_hash(i64::from(piece.column()), i64::from(piece.row())) ^ salt);
        if !picked(piece, span, salt) || unit(here, 40) >= f64::from(share) {
            continue;
        }
        let cells = habitat.cells_of(ground);
        if cells.len() < least_samples as usize {
            continue;
        }
        // more often the fewer
        let count = group[0] + (unit(here, 41).powi(2) * f64::from(group[1] - group[0] + 1)) as u32;
        let mut random = Random(here);
        let homes = gather(
            habitat,
            &cells,
            |_, _| true,
            count as usize,
            species,
            ground,
            taken,
            &mut random,
        );
        if !homes.is_empty() {
            let kinds = vec![index; homes.len()];
            let mut herd = herd_of(habitat, &kinds, &homes, ground, taken, &mut random);
            if ground == EDGE {
                if let Some(route) = Route::along_edge(habitat, herd.origin, homes[0]) {
                    herd.reach = herd.reach.max(route.reach() + species.length);
                    herd.route = Some(route);
                }
            }
            herds.push(herd);
        }
    }
}
