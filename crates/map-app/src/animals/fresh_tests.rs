//! What must hold for every mallard, swan and goose of `tests.rs`' maps: none is on water the sea's comes into, nor
//! nearer to it than `FROM_THE_SEA`, where it is put or anywhere it can get to.

use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;

use atrium_tiles::{Heights, Piece, Pieces, WaterKind};

use super::behaviour;
use super::brackish::FROM_THE_SEA;
use super::habitat::{SHORE, SWIM, WATERSIDE};
use super::species::ALL;
use super::tests::{over_every_map, Peopled};

/// How often the birds are looked at and for how long, in seconds: some seven rounds.
const STEP: usize = 15;
const FOR: usize = 600;

/// The side of the squares the sea's water is looked up in, in metres.
const SQUARE: f64 = FROM_THE_SEA;

type Sample = (i64, i64);

/// The metres of a map with water the sea's comes into.
pub(super) struct Salt {
    /// All of them, by chunk, row by row from the north west.
    by_piece: BTreeMap<Piece, Vec<bool>>,
    /// Those with one beside them that is not, by square: the nearest to a place off that water is among them.
    rim: HashMap<(i64, i64), Vec<Sample>>,
}

fn square(east: f64, north: f64) -> (i64, i64) {
    (
        (east / SQUARE).floor() as i64,
        (north / SQUARE).floor() as i64,
    )
}

impl Salt {
    pub fn of(pieces: &Pieces) -> Salt {
        let across = Heights::ACROSS;
        let mut by_piece = BTreeMap::new();
        let mut rim: HashMap<(i64, i64), Vec<Sample>> = HashMap::new();
        for (piece, _) in pieces.fingerprints() {
            let Some(water) = pieces.water(piece) else {
                continue;
            };
            let salt: Vec<bool> = (0..across * across)
                .map(|index| {
                    let (column, row) = (index % across, index / across);
                    let kind = water.kind(column, row);
                    matches!(
                        kind,
                        Some(WaterKind::Sea | WaterKind::Creek | WaterKind::Slufter)
                    ) || kind.is_some() && water.tide(column, row) > 0.0
                })
                .collect();
            for index in (0..salt.len()).filter(|index| salt[*index]) {
                let (column, row) = (index % across, index / across);
                let inside = (1..across - 1).contains(&column)
                    && (1..across - 1).contains(&row)
                    && [index - 1, index + 1, index - across, index + across]
                        .iter()
                        .all(|beside| salt[*beside]);
                if !inside {
                    let (east, north) = (
                        piece.corner().0 + column as f64,
                        piece.corner().1 - row as f64,
                    );
                    let held = rim.entry(square(east, north)).or_default();
                    held.push((east as i64, north as i64));
                }
            }
            by_piece.insert(piece, salt);
        }
        Salt { by_piece, rim }
    }

    /// How far a place is from the nearest of that water, if that is nearer than `FROM_THE_SEA`.
    fn near(&self, (east, north): (f64, f64)) -> Option<f64> {
        let piece = Piece::at(east, north);
        let (column, row) = (
            (east - piece.corner().0).round() as usize,
            (piece.corner().1 - north).round() as usize,
        );
        if (self.by_piece.get(&piece)).is_some_and(|salt| salt[row * Heights::ACROSS + column]) {
            return Some(0.0);
        }
        let (over, up) = square(east, north);
        (-1..=1)
            .flat_map(|across| (-1..=1).map(move |along| (over + across, up + along)))
            .filter_map(|square| self.rim.get(&square))
            .flatten()
            .map(|&(x, y)| (x as f64 - east).hypot(y as f64 - north))
            .min_by(f64::total_cmp)
            .filter(|far| *far < FROM_THE_SEA)
    }
}

/// Of each kind: the birds, those put down on the sea's water, those put down too near it, and those that got on it or
/// too near it later.
type Tally = BTreeMap<&'static str, [usize; 4]>;

fn astray(map: &Peopled, tally: &Mutex<Tally>) -> Vec<String> {
    let mut wrong = Vec::new();
    for herd in &map.herds {
        for (index, member) in herd.members.iter().enumerate() {
            let species = ALL[member.species];
            if !species.swims() {
                continue;
            }
            // a goose grazes beside any water, but swims on none of the sea's
            let near = |time: usize| {
                let state = behaviour::state(herd, index, time as f64);
                let at = (state.east, state.north);
                let far = map.salt.near(at)?;
                (herd.at_home_on_water() || state.wet > 0.0 || far == 0.0).then_some((at, far))
            };
            let mut tally = tally.lock().unwrap();
            let held = tally.entry(species.name).or_default();
            held[0] += 1;
            let found = near(0);
            match found {
                Some((_, 0.0)) => held[1] += 1,
                Some(_) => held[2] += 1,
                None => {}
            }
            let later = || (STEP..=FOR).step_by(STEP).find_map(near);
            if let Some((at, far)) = found.or_else(later) {
                held[3] += usize::from(found.is_none());
                wrong.push(format!(
                    "a {} at {:.0},{:.0} is {far:.0} m from the sea's water",
                    species.name, at.0, at.1
                ));
            }
        }
    }
    wrong
}

/// The ground a water bird can flee over, whatever sends it: none of it is the sea's water or near it.
fn open_to_them(map: &Peopled) -> Vec<String> {
    let mut wrong = Vec::new();
    for (corner, cells) in map.cells_of(SWIM | WATERSIDE | SHORE) {
        let across = Heights::ACROSS as u32;
        let salted = cells
            .iter()
            .map(|cell| {
                (
                    corner.0 + f64::from(cell % across),
                    corner.1 - f64::from(cell / across),
                )
            })
            .filter(|&at| map.salt.near(at).is_some());
        let count = salted.clone().count();
        if let Some(at) = { salted }.next() {
            wrong.push(format!(
                "{count} samples of the chunk at {corner:?} are a water bird's, the first at {at:?}"
            ));
        }
    }
    wrong
}

#[test]
#[ignore = "lays 160 maps out with the generator, minutes: cargo test --release -p atrium-map -- --ignored"]
fn no_waterfowl_is_on_the_seas_water_or_near_it() {
    let tally = Mutex::new(Tally::new());
    let checked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        over_every_map(|map| {
            let mut wrong = astray(map, &tally);
            wrong.extend(open_to_them(map));
            wrong
        })
    }));
    for (name, [birds, on, near, later]) in tally.into_inner().unwrap() {
        println!(
            "{name}: {birds}, put on the sea's water {on}, near it {near}, there later {later}"
        );
    }
    if let Err(why) = checked {
        std::panic::resume_unwind(why);
    }
}
