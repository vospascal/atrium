//! What must hold of the pose of every animal from one frame to the next, a long life through: it changes no more than its
//! fastest loop moves it, and what it goes over from to another loop does so in the time that is given for it. A loop cut
//! short before it had taken over from the last showed as a twitch.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use atrium_tiles::Piece;

use super::behaviour::{self, State, CROSSFADE};
use super::habitat::{Habitat, Sample, GRAZE, LAND, MEADOW, OPEN, WATERSIDE};
use super::herds::Herd;
use super::pose::{bake, first_key, keys_at, TEXELS_A_POINT};
use super::reaction_tests::shown;
use super::species::{Clip, Deed, Home, Species, ALL};
use super::tests::over_every_map;
use super::Animals;

const FRAME: f64 = 1.0 / 30.0;
/// About how many points of a model are looked at.
const LOOKED_AT: usize = 40;

type Points = Vec<[f32; 3]>;

/// Some points of a species' model in every baked pose, and the most any of them moves in a frame of a loop.
struct Moves {
    poses: Vec<Points>,
    fastest: f32,
}

fn furthest(one: &Points, other: &Points) -> f32 {
    one.iter()
        .zip(other)
        .map(|(a, b)| (0..3).map(|axis| (a[axis] - b[axis]).powi(2)).sum::<f32>())
        .fold(0.0, f32::max)
        .sqrt()
}

fn mixed(one: &Points, other: &Points, share: f32) -> Points {
    one.iter()
        .zip(other)
        .map(|(a, b)| [0, 1, 2].map(|axis| a[axis] + (b[axis] - a[axis]) * share))
        .collect()
}

impl Moves {
    fn of(species: &Species) -> Moves {
        let baked = bake(species.far).expect(species.name);
        let points = baked.points() as usize;
        let every = points.div_ceil(LOOKED_AT);
        let poses: Vec<Points> = baked
            .poses
            .chunks_exact(points * TEXELS_A_POINT as usize)
            .map(|row| {
                row.chunks_exact(TEXELS_A_POINT as usize)
                    .step_by(every)
                    .map(|texels| [texels[0][0], texels[0][1], texels[0][2]])
                    .collect()
            })
            .collect();
        let measures = species.measures();
        let faster = match species.home {
            Home::Territory { deeds, .. } => deeds
                .iter()
                .filter_map(|(_, deed)| match deed {
                    Deed::Move(_, _, faster) => Some(*faster),
                    _ => None,
                })
                .fold(1.0, f32::max),
            _ => 1.0,
        };
        let fastest = Clip::ALL
            .into_iter()
            .filter(|clip| *clip != Clip::Run)
            .map(|clip| {
                let rounds = match clip {
                    Clip::Walk => species.walk_speed * faster / measures.stride_walk,
                    Clip::GrazeWalk => species.graze_speed * faster / measures.stride_graze,
                    clip => 1.0 / clip.period() as f32,
                };
                let first = first_key(clip) as usize;
                let (keys, steps) = (clip.keys() as usize, clip.keys() - u32::from(clip.once()));
                let most = (0..steps as usize)
                    .map(|key| furthest(&poses[first + key], &poses[first + (key + 1) % keys]))
                    .fold(0.0, f32::max);
                most * steps as f32 * rounds * FRAME as f32
            })
            .fold(0.0, f32::max);
        Moves { poses, fastest }
    }

    fn pose(&self, clip: Clip, phase: f32) -> Points {
        let (before, after, share) = keys_at(clip, phase);
        mixed(
            &self.poses[usize::from(before)],
            &self.poses[usize::from(after)],
            share,
        )
    }

    /// The pose as it is drawn, and how far apart the two it is mixed of are.
    fn drawn(&self, state: &State) -> (Points, f32) {
        let (from, to) = (
            self.pose(state.from, state.from_phase),
            self.pose(state.clip, state.phase),
        );
        (mixed(&from, &to, state.blend), furthest(&from, &to))
    }
}

/// Of a kind of animal: how many were followed, how often a pose jumped and how far at the most, and how often a loop was
/// broken off.
#[derive(Debug, Default, Clone, Copy)]
struct Tallied {
    followed: usize,
    jumps: usize,
    furthest: f32,
    broken: usize,
}

type Tally = Mutex<BTreeMap<&'static str, Tallied>>;

/// Follows an animal frame by frame, and says where its pose jumped or a loop was broken off.
fn follow(
    moves: &[Moves],
    herd: &Herd,
    index: usize,
    lives_for: f64,
    tally: &Tally,
) -> Vec<String> {
    let species = ALL[herd.members[index].species];
    let moves = &moves[herd.members[index].species];
    let mut wrong = Vec::new();
    let mut before = behaviour::state(herd, index, 0.0);
    let (mut was, mut were_apart) = moves.drawn(&before);
    let (mut worst, mut broken) = (0.0f32, 0);
    for frame in 1..(lives_for / FRAME) as u32 {
        let time = f64::from(frame) * FRAME;
        let state = behaviour::state(herd, index, time);
        let (now, apart) = moves.drawn(&state);
        // a bird that wades goes over from walking to paddling as fast as it comes afloat
        let over = (FRAME as f32 / CROSSFADE).max((state.wet - before.wet).abs());
        let most = moves.fastest + over * apart.max(were_apart);
        let jumped = furthest(&was, &now);
        // and by the shares of the loops it is made of, which finds a small jump that a fast loop could hide
        let shifted = shown(&before)
            .into_iter()
            .zip(shown(&state))
            .map(|(old, new)| (new - old).abs())
            .fold(0.0, f32::max);
        if jumped > most * 1.1 + 0.002 || shifted > over * 1.1 + 0.02 {
            worst = worst.max(jumped);
            wrong.push(format!(
                "a {} at {time:.2} s jumps {jumped:.3} m where {most:.3} is the most, {shifted:.2} of its pose at once: {:?} {:.2} after {:?}, then {:?} {:.2} after {:?}, wet {:.2}",
                species.name, before.clip, before.blend, before.from, state.clip, state.blend, state.from, state.wet
            ));
        }
        // a dip of the head or a stab is not broken off; preening may stop anywhere, and fades
        let whole = matches!(before.clip, Clip::Dabble | Clip::Strike);
        let off = (before.phase - before.phase.round()).abs();
        if whole && state.clip != before.clip && off > 0.02 {
            broken += 1;
            wrong.push(format!(
                "a {} at {time:.2} s breaks {:?} off {:.2} of the way through",
                species.name, before.clip, before.phase
            ));
        }
        (before, was, were_apart) = (state, now, apart);
    }
    let mut tally = tally.lock().unwrap();
    let held = tally.entry(species.name).or_default();
    *held = Tallied {
        followed: held.followed + 1,
        jumps: held.jumps + wrong.len() - broken,
        furthest: held.furthest.max(worst),
        broken: held.broken + broken,
    };
    wrong
}

fn every_species_moves() -> Vec<Moves> {
    std::thread::scope(|scope| {
        let made: Vec<_> = ALL
            .into_iter()
            .map(|species| scope.spawn(move || Moves::of(species)))
            .collect();
        made.into_iter().map(|made| made.join().unwrap()).collect()
    })
}

#[test]
fn no_pose_jumps_on_a_lake_or_a_meadow() {
    let mut animals = Animals::default();
    for at in 0..60 {
        let piece = Piece::new(at % 10, at / 10);
        let habitat = Habitat::new(piece.corner(), |column, _| {
            if column < 32 {
                Sample {
                    swim: true,
                    depth: 0.6,
                    ..Sample::default()
                }
            } else {
                Sample {
                    graze: true,
                    wild: GRAZE | MEADOW | OPEN | LAND | WATERSIDE,
                    ..Sample::default()
                }
            }
        });
        animals.insert(piece, Some(Arc::new(habitat)));
    }
    let made = animals.made();
    let moves = every_species_moves();
    let tally = Tally::default();
    let mut kinds = BTreeSet::new();
    let mut wrong = Vec::new();
    for herd in super::all(&made, &[]) {
        // the first herds of each kind, and of each the first animal
        let kind = herd.members[0].species;
        if (0..3).any(|nth| kinds.insert((kind, nth))) {
            wrong.extend(follow(&moves, herd, 0, 600.0, &tally));
        }
    }
    println!("{:#?}", tally.lock().unwrap());
    assert!(
        wrong.is_empty(),
        "{} faults:\n{}",
        wrong.len(),
        wrong[..wrong.len().min(20)].join("\n")
    );
}

#[test]
#[ignore = "lays 160 maps out with the generator, minutes: cargo test --release -p atrium-map -- --ignored"]
fn no_pose_jumps_on_any_map() {
    let moves = every_species_moves();
    let tally = Tally::default();
    let wrong = Mutex::new(Vec::new());
    over_every_map(|map| {
        let mut followed = BTreeMap::<usize, usize>::new();
        for herd in &map.herds {
            let kind = herd.members[0].species;
            let nth = followed.entry(kind).or_default();
            *nth += 1;
            if *nth <= 2 {
                let last = herd.members.len() - 1;
                let found = follow(&moves, herd, last, 900.0, &tally);
                let found = found.into_iter().map(|why| format!("{}: {why}", map.name));
                wrong.lock().unwrap().extend(found);
            }
        }
        Vec::new()
    });
    println!("{:#?}", tally.into_inner().unwrap());
    let wrong = wrong.into_inner().unwrap();
    let step = (wrong.len() / 25).max(1);
    let some: Vec<&str> = wrong.iter().step_by(step).map(String::as_str).collect();
    assert!(
        wrong.is_empty(),
        "{} faults, among them:\n{}",
        wrong.len(),
        some.join("\n")
    );
}
