//! What must hold of every animal's skin and legs in every pose that is drawn: the skin is closed and stays so, none of
//! it is drawn out into a web between parts that move apart, and every joint of a leg bends the way the animal's does.

use std::collections::HashMap;

use super::pose::share_of;
use super::species::{Clip, Species, ALL};
use crate::skeleton::{Pose, Rigged};

/// Both models of every species, with what to call them in a report.
fn models() -> impl Iterator<Item = (&'static Species, String, Rigged)> {
    ALL.into_iter().flat_map(|species| {
        [("near", species.near), ("far", species.far)].map(|(form, bytes)| {
            let rigged = Rigged::read(bytes).expect(species.name);
            (species, format!("{} {form}", species.name), rigged)
        })
    })
}

/// Every pose a model is drawn in, with its loop and number.
fn poses(rigged: &Rigged) -> impl Iterator<Item = (Clip, u32, Pose)> + '_ {
    Clip::ALL.into_iter().flat_map(move |clip| {
        let made = rigged.clip(clip.name());
        (0..clip.keys()).filter_map(move |key| {
            let made = made?;
            Some((
                clip,
                key,
                rigged.pose(made, share_of(clip, key) * made.seconds()),
            ))
        })
    })
}

/// A model's skin with the points that lie in one place, along the seams of its picture, as one.
struct Skin {
    /// A point of the model at each place.
    points: Vec<usize>,
    /// The place of each point of the model.
    place_of: Vec<usize>,
    /// How many triangles meet at the edge between two places, the lower first.
    edges: HashMap<(usize, usize), usize>,
}

fn skin_of(rigged: &Rigged) -> Skin {
    let mut places = HashMap::new();
    let mut points = Vec::new();
    let place_of: Vec<usize> = rigged
        .model
        .points
        .iter()
        .enumerate()
        .map(|(index, point)| {
            *places
                .entry(point.position.map(|part| (part * 1e4).round() as i32))
                .or_insert_with(|| {
                    points.push(index);
                    points.len() - 1
                })
        })
        .collect();
    let mut edges = HashMap::new();
    for triangle in &rigged.model.triangles {
        let [a, b, c] = triangle.map(|point| place_of[point as usize]);
        for (one, other) in [(a, b), (b, c), (c, a)] {
            *edges.entry((one.min(other), one.max(other))).or_insert(0) += 1;
        }
    }
    Skin {
        points,
        place_of,
        edges,
    }
}

fn apart(one: [f32; 3], other: [f32; 3]) -> f32 {
    (0..3)
        .map(|axis| (one[axis] - other[axis]).powi(2))
        .sum::<f32>()
        .sqrt()
}

/// How far a pose may draw out an edge of the skin, as a share of the animal's length. Above the common one: a heron's
/// neck lies folded against its shoulders and is stretched out as it strikes; a hare sits on its hind feet, and a
/// stork's thighs lie against its tail, so the scan has them as one skin.
fn most_drawn_out(species: &Species) -> f32 {
    match species.name {
        "heron" => 0.52,
        "hare" => 0.42,
        "stork" => 0.38,
        _ => 0.27,
    }
}

/// The skin is one closed surface without a tunnel through it: every edge has two triangles, and points less edges plus
/// triangles is 2. A tunnel between a neck and a shoulder is a slit one looks through, an open edge a crack.
#[test]
fn every_skin_is_closed() {
    let mut wrong = Vec::new();
    for (_, name, rigged) in models() {
        let skin = skin_of(&rigged);
        let open = skin.edges.values().filter(|count| **count != 2).count();
        let whole =
            (skin.points.len() + rigged.model.triangles.len()) as i64 - skin.edges.len() as i64;
        if open > 0 || whole != 2 {
            wrong.push(format!(
                "{name}: {open} open edges, {whole} for a closed skin's 2"
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn no_pose_opens_a_seam_or_draws_the_skin_out() {
    let mut wrong = Vec::new();
    for (species, name, rigged) in models() {
        let skin = skin_of(&rigged);
        let rest = &rigged.model.points;
        let mut opened: Option<(f32, String)> = None;
        let mut drawn: Option<(f32, String)> = None;
        for (clip, key, pose) in poses(&rigged) {
            let now = rigged.skinned(&pose);
            let keep = |worst: &mut Option<(f32, String)>, much: f32, at: [f32; 3]| {
                if worst.as_ref().is_none_or(|(most, _)| much > *most) {
                    *worst = Some((much, format!("{clip:?} {key} at {at:.2?}")));
                }
            };
            for (point, place) in now.iter().zip(&skin.place_of) {
                let first = skin.points[*place];
                keep(
                    &mut opened,
                    apart(point.position, now[first].position),
                    rest[first].position,
                );
            }
            for (one, other) in skin.edges.keys() {
                let (one, other) = (skin.points[*one], skin.points[*other]);
                let longer = apart(now[one].position, now[other].position)
                    - apart(rest[one].position, rest[other].position);
                keep(&mut drawn, longer / species.length, rest[one].position);
            }
        }
        let (opened, drawn) = (opened.expect("it has poses"), drawn.expect("it has poses"));
        if opened.0 > 1e-3 {
            wrong.push(format!(
                "{name}: a seam opens {:.3} m, {}",
                opened.0, opened.1
            ));
        }
        if drawn.0 > most_drawn_out(species) {
            wrong.push(format!(
                "{name}: the skin is drawn out {:.2} of its length, {}",
                drawn.0, drawn.1
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Which way the lower of two bones folds at a joint, 1 with its far end forward: an elbow, a hock and a wading bird's
/// ankle do; a stifle and a wrist fold it back. `long_foot` says the leg has a wrist or hock of its own below the joint.
fn folds(bone: &str, long_foot: bool) -> Option<f32> {
    let front = bone.starts_with("Front");
    if bone.contains("Cannon") {
        Some(if front { -1.0 } else { 1.0 })
    } else if bone.starts_with("LegLower") {
        Some(1.0)
    } else if bone.contains("Lower") {
        // of a leg of two bones it is the wrist or hock itself
        Some(if front == long_foot { 1.0 } else { -1.0 })
    } else {
        None
    }
}

#[test]
fn every_joint_of_a_leg_bends_the_right_way() {
    let slant = |way: [f32; 3]| way[1].atan2(-way[2]).to_degrees();
    let mut wrong = Vec::new();
    for (_, name, rigged) in models() {
        let mut worst: HashMap<String, (f32, f32, String)> = HashMap::new();
        for (clip, key, pose) in poses(&rigged) {
            let bones = rigged.bones(&pose);
            let long_foot = bones.iter().any(|(bone, ..)| bone.contains("Cannon"));
            for (bone, parent, way) in &bones {
                let Some(forward) = folds(bone, long_foot) else {
                    continue;
                };
                let above = bones
                    .iter()
                    .find(|(other, ..)| Some(*other) == *parent)
                    .expect("a lower bone hangs from an upper one");
                // from the leg straight, 0, to folded shut, 180; a wrist gives a little the other way under weight
                let fold =
                    (forward * (slant(*way) - slant(above.2)) + 90.0).rem_euclid(360.0) - 90.0;
                let beyond = (-18.0 - fold).max(fold - 178.0);
                if beyond > 0.0 && worst.get(*bone).is_none_or(|(most, ..)| beyond > *most) {
                    worst.insert(
                        (*bone).to_owned(),
                        (beyond, fold, format!("{clip:?} {key}")),
                    );
                }
            }
        }
        for (bone, (_, fold, at)) in worst {
            wrong.push(format!("{name}: {bone} is folded {fold:.0} degrees, {at}"));
        }
    }
    wrong.sort();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
