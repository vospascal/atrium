//! What must hold of the feet of every animal of `tests.rs`' maps, at every moment: what stands or walks has them on the
//! ground or on the bed, in water no deeper than its kind goes into, and what swims floats at its waterline.

use std::collections::BTreeMap;
use std::sync::Mutex;

use atrium_tiles::Heights;

use super::behaviour::{self, State};
use super::habitat::{DRY_DEPTH, HAUL, WADE, WADE_DEPTH};
use super::herds::{Herd, Member};
use super::species::{Home, Species, ALL};
use super::tests::{over_every_map, Peopled};
use super::view;

/// How often the animals are looked at and for how long, in seconds: more than two rounds of the slowest.
const STEP: usize = 7;
const FOR: usize = 600;

/// How far off the bed feet may seem to be, in metres: the ground is drawn in triangles and the depth kept in centimetres.
const NEAR: f64 = 0.03;

/// Whether the sea's tide decides what there is of it (`behaviour::presence`): its sand is drawn at high water's level.
fn hauls_out(species: &Species) -> bool {
    matches!(species.home, Home::Territory { ground: HAUL, .. })
}

/// How deep the water may be that an animal stands or walks in: a swimmer's until it floats.
fn deepest(member: &Member) -> f64 {
    let species = ALL[member.species];
    match species.name {
        "heron" => f64::from(WADE_DEPTH),
        _ if species.swims() => f64::from(species.measures().waterline * member.size),
        _ => f64::from(DRY_DEPTH),
    }
}

/// Where an animal's feet are at a moment, and what is wrong with it.
pub(super) struct Feet {
    /// How deep the water is there, and how far under the drawn ground they are.
    water: f64,
    sunk: f64,
    /// It stands on the water, or in it higher than the bed and than it floats.
    on_top: bool,
    /// It walks under the bed.
    under: bool,
    /// It stands or walks where it is too deep for it.
    too_deep: bool,
}

impl Feet {
    pub fn of(map: &Peopled, herd: &Herd, index: usize, state: &State) -> Feet {
        let member = &herd.members[index];
        let species = ALL[member.species];
        let water = map.water_over(state.east, state.north);
        let sunk = f64::from(view::sunk(herd, member, state));
        let float = if species.swims() {
            f64::from(species.measures().waterline * member.size)
        } else {
            f64::MAX
        };
        let tide = hauls_out(species);
        Feet {
            water,
            sunk,
            on_top: !tide && sunk < water.min(float) - NEAR,
            under: !tide && state.wet == 0.0 && sunk > water + NEAR,
            too_deep: !tide && state.wet < 0.5 && water > deepest(member) + NEAR,
        }
    }

    /// What is wrong, in words.
    pub fn wrong(&self) -> Option<String> {
        (self.on_top || self.under || self.too_deep).then(|| self.told())
    }

    fn told(&self) -> String {
        let (sunk, water) = (self.sunk, self.water);
        format!("has its feet {sunk:.2} m down in {water:.2} m of water")
    }
}

/// Of each kind: the animals, those ever in water, those that stood on its surface, in the bed and too deep.
type Tally = BTreeMap<&'static str, [usize; 5]>;

fn misstepping(map: &Peopled, tally: &Mutex<Tally>) -> Vec<String> {
    let mut wrong = Vec::new();
    let mut counts = Tally::new();
    for herd in &map.herds {
        for (index, member) in herd.members.iter().enumerate() {
            let species = ALL[member.species];
            if hauls_out(species) {
                continue;
            }
            let mut faults: [Option<String>; 4] = [const { None }; 4];
            for time in (0..=FOR).step_by(STEP) {
                let state = behaviour::state(herd, index, time as f64);
                let feet = Feet::of(map, herd, index, &state);
                let found = [feet.water > NEAR, feet.on_top, feet.under, feet.too_deep];
                for (fault, found) in faults.iter_mut().zip(found) {
                    if found && fault.is_none() {
                        *fault = Some(format!(
                            "a {} at {:.1},{:.1} at {time} s ({:?}, wet {:.2}) {}",
                            species.name,
                            state.east,
                            state.north,
                            state.clip,
                            state.wet,
                            feet.told()
                        ));
                    }
                }
            }
            let held = counts.entry(species.name).or_default();
            held[0] += 1;
            for (count, fault) in held[1..].iter_mut().zip(&faults) {
                *count += usize::from(fault.is_some());
            }
            wrong.extend(faults.into_iter().skip(1).flatten());
        }
    }
    let mut tally = tally.lock().unwrap();
    for (name, counted) in counts {
        let held = tally.entry(name).or_default();
        for (count, more) in held.iter_mut().zip(counted) {
            *count += more;
        }
    }
    wrong
}

/// The ground a wader lives on and each wild species flees over, whatever sends it: nowhere on it is the water too deep.
fn too_deep_to_flee(map: &Peopled) -> Vec<String> {
    let mut wrong = Vec::new();
    for species in ALL {
        let ground = match species.home {
            _ if species.swims() || hauls_out(species) => continue,
            Home::Territory { ground: WADE, .. } => WADE,
            // the others keep off the rim of their home by the room they need: `reaction_tests.rs` sees them flee
            Home::Territory { .. } => 0,
            _ => continue,
        };
        let wades = species.name == "heron";
        let most = f64::from(if wades { WADE_DEPTH } else { DRY_DEPTH });
        let (mut count, mut first) = (0, None);
        for (corner, cells) in map.cells_of(ground | species.wary.over) {
            let across = Heights::ACROSS as u32;
            for cell in cells {
                let (east, north) = (
                    corner.0 + f64::from(cell % across),
                    corner.1 - f64::from(cell / across),
                );
                // the ground nearest this sample is a square, and the water over it deepest at a corner or a side's middle
                let deep = (0..9)
                    .map(|at| (f64::from(at % 3 - 1) * 0.499, f64::from(at / 3 - 1) * 0.499))
                    // not over the chunk's side: it keeps to its own chunk
                    .filter(|(over, up)| {
                        (cell % across > 0 || *over >= 0.0) && (cell / across > 0 || *up <= 0.0)
                    })
                    .map(|(over, up)| map.water_over(east + over, north + up))
                    .fold(0.0, f64::max);
                if deep > most + NEAR {
                    count += 1;
                    first.get_or_insert((east, north, deep));
                }
            }
        }
        if let Some((east, north, deep)) = first {
            wrong.push(format!(
                "{count} samples a {} may be on are too deep, the first {deep:.2} m at {east},{north}",
                species.name
            ));
        }
    }
    wrong
}

#[test]
#[ignore = "lays 160 maps out with the generator, minutes: cargo test --release -p atrium-map -- --ignored"]
fn every_animal_stands_on_the_ground_or_the_bed_and_floats_where_it_swims() {
    let tally = Mutex::new(Tally::new());
    let checked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        over_every_map(|map| {
            let mut wrong = too_deep_to_flee(map);
            wrong.extend(misstepping(map, &tally));
            wrong
        })
    }));
    for (name, [animals, water, surface, bed, deep]) in tally.into_inner().unwrap() {
        println!(
            "{name}: {animals}, in water {water}, on its surface {surface}, in the bed {bed}, too deep {deep}"
        );
    }
    if let Err(why) = checked {
        std::panic::resume_unwind(why);
    }
}
