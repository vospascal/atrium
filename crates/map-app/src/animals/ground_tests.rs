//! What must hold of every animal that stands, looks about, lies down, sits or lies: none of it is in the ground, and
//! what lies rests on the ground and does not hover over it. What is drawn between two poses is a mix of them, so it is
//! no lower than the lower of the two.

use super::habitat::WADE_DEPTH;
use super::pose::share_of;
use super::species::{Clip, Species, ALL};
use crate::model::ModelPoint;
use crate::skeleton::Rigged;

/// How far a part may be in the ground, and a lying body over it, in metres: grass and wool give as much.
const IN_THE_GROUND: f32 = 0.02;
const OVER_THE_GROUND: f32 = 0.03;
/// The loops of an animal that stays where it is with its head up. The muzzle of a grazing one is in the grass, and the
/// feet of a walking one are for the checks of `pose.rs`.
const AT_REST: [Clip; 4] = [Clip::Stand, Clip::Look, Clip::LieDown, Clip::Lie];

/// Whether a bone is one of the body, neck and head, which a lying animal rests on, and not of a leg, tail or ear.
fn is_trunk(bone: &str) -> bool {
    !["Front", "Hind", "Leg", "Tail", "Ear", "Flip", "Flukes"]
        .iter()
        .any(|limb| bone.starts_with(limb))
}

/// The lowest point of each bone's skin in each pose of a loop: how high it is, the bone, and how far through the loop. A
/// loop that goes from one stance to another is looked at in every frame the model has of it.
fn lowest(rigged: &Rigged, clip: Clip) -> Vec<(f32, &str, f64)> {
    let Some(made) = rigged.clip(clip.name()) else {
        return Vec::new();
    };
    let followed = rigged.followed();
    let shares: Vec<f64> = if clip.once() {
        let frames = (made.seconds() * 30.0).round() as u32;
        (0..=frames)
            .map(|frame| f64::from(frame) / f64::from(frames) * 0.9999)
            .collect()
    } else {
        (0..clip.keys()).map(|key| share_of(clip, key)).collect()
    };
    let mut found: Vec<(f32, &str, f64)> = Vec::new();
    for share in shares {
        let pose = rigged.pose(made, share * made.seconds());
        let first = found.len();
        for (bone, point) in followed.iter().zip(rigged.skinned(&pose)) {
            let height = point.position[1];
            match found[first..].iter_mut().find(|(_, held, _)| held == bone) {
                Some(held) => held.0 = held.0.min(height),
                None => found.push((height, bone, share)),
            }
        }
    }
    found
}

/// What `wrong` says of both models of every species, several at once.
fn of_every_model(wrong: impl Fn(&Rigged) -> Vec<String> + Sync) -> Vec<String> {
    std::thread::scope(|scope| {
        let models = ALL.into_iter().flat_map(|species| {
            [("near", species.near), ("far", species.far)].map(|(form, bytes)| {
                let wrong = &wrong;
                scope.spawn(move || {
                    let rigged = Rigged::read(bytes).expect(species.name);
                    wrong(&rigged)
                        .into_iter()
                        .map(|why| format!("{} {form}: {why}", species.name))
                        .collect::<Vec<_>>()
                })
            })
        });
        let running: Vec<_> = models.collect();
        running
            .into_iter()
            .flat_map(|model| model.join().expect("a model is read"))
            .collect()
    })
}

#[test]
fn no_part_of_an_animal_at_rest_is_in_the_ground() {
    let wrong = of_every_model(|rigged| {
        AT_REST
            .into_iter()
            .filter_map(|clip| {
                let (height, bone, share) = lowest(rigged, clip)
                    .into_iter()
                    .min_by(|one, other| one.0.total_cmp(&other.0))?;
                (height < -IN_THE_GROUND).then(|| {
                    format!(
                        "{bone} is {:.3} m in the ground, {clip:?} {share:.2}",
                        -height
                    )
                })
            })
            .collect()
    });
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_heron_in_the_deepest_water_it_wades_in_has_its_body_dry() {
    let heron = Species::named("heron").map(|index| ALL[index]).unwrap();
    let rigged = Rigged::read(heron.near).unwrap();
    let smallest = 1.0 - heron.size_spread;
    let followed = rigged.followed();
    for clip in [Clip::Stand, Clip::Look, Clip::Sleep, Clip::GrazeWalk] {
        let made = rigged.clip(clip.name()).unwrap();
        for key in 0..clip.keys() {
            let pose = rigged.pose(made, share_of(clip, key) * made.seconds());
            let body = followed.iter().zip(rigged.skinned(&pose));
            let body: Vec<f32> = body
                .filter(|(bone, _)| **bone == "Body")
                .map(|(_, point)| point.position[1] * smallest)
                .collect();
            let wet = body.iter().filter(|height| **height < WADE_DEPTH).count();
            // the tips of its plumes hang lower
            assert!(
                wet * 50 <= body.len(),
                "{wet} points of {}, {clip:?} {key}",
                body.len()
            );
        }
    }
}

#[test]
fn a_lying_animal_rests_on_the_ground() {
    let wrong = of_every_model(|rigged| {
        let trunk: Vec<_> = lowest(rigged, Clip::Lie)
            .into_iter()
            .filter(|(_, bone, _)| is_trunk(bone))
            .collect();
        let highest = trunk
            .chunk_by(|one, other| one.2 == other.2)
            .filter_map(|pose| pose.iter().min_by(|one, other| one.0.total_cmp(&other.0)))
            .max_by(|one, other| one.0.total_cmp(&other.0));
        highest
            .filter(|(height, ..)| *height > OVER_THE_GROUND)
            .map(|(height, bone, share)| {
                format!("its lowest, {bone}, is {height:.3} m over the ground, {share:.2}")
            })
            .into_iter()
            .collect()
    });
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// How far a point of the skin goes at the most from one frame to the next while an animal lies down or gets up, as a share of
/// its length: a leg that flipped to its other way of bending went five times as far.
const MOST_IN_A_FRAME: f32 = 0.03;

#[test]
fn nothing_snaps_while_an_animal_lies_down() {
    let wrong = of_every_model(|rigged| {
        let Some(made) = rigged.clip(Clip::LieDown.name()) else {
            return Vec::new();
        };
        let nose_to_tail = rigged.model.points.iter().map(|point| point.position[2]);
        let length =
            nose_to_tail.clone().fold(f32::MIN, f32::max) - nose_to_tail.fold(f32::MAX, f32::min);
        let frames = (made.seconds() * 30.0).round() as u32;
        let skin = |frame: u32| {
            let share = f64::from(frame) / f64::from(frames) * 0.9999;
            rigged.skinned(&rigged.pose(made, share * made.seconds()))
        };
        let followed = rigged.followed();
        let worst = (0..frames)
            .flat_map(|frame| {
                let (now, next) = (skin(frame), skin(frame + 1));
                let moved = |(now, next): (&ModelPoint, &ModelPoint)| {
                    (0..3)
                        .map(|axis| (now.position[axis] - next.position[axis]).powi(2))
                        .sum::<f32>()
                        .sqrt()
                };
                let far: Vec<f32> = now.iter().zip(&next).map(moved).collect();
                let followed = &followed;
                far.into_iter()
                    .enumerate()
                    .map(move |(at, far)| (far / length, followed[at], frame))
            })
            .max_by(|one, other| one.0.total_cmp(&other.0));
        worst
            .filter(|(far, ..)| *far > MOST_IN_A_FRAME)
            .map(|(far, bone, frame)| {
                format!("{bone} goes {far:.3} of its length in frame {frame}")
            })
            .into_iter()
            .collect()
    });
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
