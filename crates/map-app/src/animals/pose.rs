//! A species' poses, baked once from its rigged model: the loops sampled at a few key poses, which the vertex
//! shader blends between. Skinning every animal on the processor every frame would not do for a few hundred of
//! them; blending two baked poses in the shader costs nothing to speak of. Pure: a function of the model's bytes.

use super::species::Clip;
use crate::image::Image;
use crate::skeleton::Rigged;

/// Texels a point takes in a row of poses: its place and its normal.
pub const TEXELS_A_POINT: u32 = 2;

/// The share of the way from the middle to the nose, or to the tail, from which a point bends with a turn's
/// head or hindquarters, and from which it goes the whole way with them (by eye: about the shoulders and hips).
const BENDS_FROM: f32 = 0.3;
const BENDS_WHOLE: f32 = 0.85;

/// Where the poses of a loop begin among all of them.
pub fn first_key(clip: Clip) -> u32 {
    Clip::ALL
        .iter()
        .take_while(|other| **other != clip)
        .map(|other| other.keys())
        .sum()
}

/// How many poses a species has in all.
pub fn key_count() -> u32 {
    Clip::ALL.iter().map(|clip| clip.keys()).sum()
}

/// The two baked poses `phase` of a loop lies between, and how far from the first to the second.
pub fn keys_at(clip: Clip, phase: f32) -> (u16, u16, f32) {
    let keys = clip.keys();
    let first = first_key(clip);
    let at = if clip.once() {
        phase.clamp(0.0, 1.0) * (keys - 1) as f32
    } else {
        phase.rem_euclid(1.0) * keys as f32
    };
    let before = (at.floor() as u32).min(keys - 1);
    let after = if clip.once() {
        (before + 1).min(keys - 1)
    } else {
        (before + 1) % keys
    };
    (
        (first + before) as u16,
        (first + after) as u16,
        (at - before as f32).clamp(0.0, 1.0),
    )
}

/// A species' model ready to be drawn instanced.
pub struct Baked {
    /// Where on the picture each point is.
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    pub colour: Image,
    /// A row of `TEXELS_A_POINT` texels a point for every pose: the point's place and then its normal, in the
    /// animal's own right, forward and up, in metres.
    pub poses: Vec<[f32; 4]>,
}

impl Baked {
    pub fn points(&self) -> u32 {
        self.uvs.len() as u32
    }
}

/// The poses of a rigged model.
pub fn bake(bytes: &[u8]) -> Result<Baked, String> {
    let rigged = Rigged::read(bytes)?;
    let points = rigged.model.points.len();
    let mut poses = Vec::with_capacity(key_count() as usize * points * TEXELS_A_POINT as usize);
    for clip in Clip::ALL {
        // a species has the loops of what it does; one it has not is its standing pose, never asked for
        let made = rigged
            .clip(clip.name())
            .or_else(|| rigged.clip(Clip::Stand.name()))
            .ok_or("it has no loop")?;
        for key in 0..clip.keys() {
            let share = if clip.once() {
                // just short of the end, past which a loop starts again
                f64::from(key) / f64::from(clip.keys() - 1) * 0.9999
            } else {
                f64::from(key) / f64::from(clip.keys())
            };
            let pose = rigged.pose(made, share * made.seconds());
            for point in rigged.skinned(&pose) {
                // glTF's y is up and an animal faces -z
                let turned = |of: [f32; 3]| [of[0], -of[2], of[1], 0.0];
                poses.push(turned(point.position));
                poses.push(turned(point.normal));
            }
        }
    }
    // how far each point turns with the head (above 0) or with the hindquarters (below 0), and about where
    // along it: from where it stands, the same in every pose
    let standing: Vec<f32> = poses[..points * TEXELS_A_POINT as usize]
        .chunks_exact(TEXELS_A_POINT as usize)
        .map(|texels| texels[0][1])
        .collect();
    let nose = standing.iter().fold(0.0f32, |most, y| most.max(*y));
    let tail = standing.iter().fold(0.0f32, |least, y| least.min(*y));
    for (point, forward) in standing.iter().enumerate() {
        let (end, sign) = if *forward >= 0.0 {
            (nose, 1.0)
        } else {
            (tail, -1.0)
        };
        let share = ((forward / end.abs().max(1e-3) * sign - BENDS_FROM)
            / (BENDS_WHOLE - BENDS_FROM))
            .clamp(0.0, 1.0);
        let weight = share * share * (3.0 - 2.0 * share);
        poses[point * TEXELS_A_POINT as usize][3] = sign * weight;
        poses[point * TEXELS_A_POINT as usize + 1][3] = BENDS_FROM * end;
    }
    Ok(Baked {
        uvs: rigged.model.points.iter().map(|point| point.uv).collect(),
        indices: rigged.model.triangles.iter().flatten().copied().collect(),
        colour: rigged.model.colour,
        poses,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animals::habitat::HAUL;
    use crate::animals::species::Home;
    use crate::animals::species::{Species, ALL};

    /// The places of a pose's points.
    fn places(baked: &Baked, key: u16) -> Vec<[f32; 3]> {
        let row = baked.points() as usize * TEXELS_A_POINT as usize;
        baked.poses[usize::from(key) * row..][..row]
            .chunks_exact(TEXELS_A_POINT as usize)
            .map(|texels| [texels[0][0], texels[0][1], texels[0][2]])
            .collect()
    }

    #[test]
    fn keys_go_round_a_loop_and_stop_at_the_end_of_one_played_once() {
        let (before, after, share) = keys_at(Clip::Walk, 0.999);
        assert_eq!(u32::from(after), first_key(Clip::Walk));
        assert!(share > 0.9 && u32::from(before) == first_key(Clip::Walk) + 11);
        let (before, after, _) = keys_at(Clip::LieDown, 1.0);
        assert_eq!(before, after);
        assert_eq!(u32::from(after), first_key(Clip::LieDown) + 11);
    }

    fn check(species: &Species) {
        for bytes in [species.near, species.far] {
            let baked = bake(bytes).expect(species.name);
            assert!(baked.points() < 2000, "{}", baked.points());
            assert_eq!(
                baked.poses.len() as u32,
                key_count() * baked.points() * TEXELS_A_POINT
            );
            // standing: about as long as the species says, on its feet, facing forward
            let standing = places(&baked, keys_at(Clip::Stand, 0.0).0);
            let span = |axis: usize| {
                let (low, high) = standing
                    .iter()
                    .fold((f32::MAX, f32::MIN), |(low, high), p| {
                        (low.min(p[axis]), high.max(p[axis]))
                    });
                (low, high)
            };
            let (back, front) = span(1);
            assert!(
                (front - back - species.length).abs() < 0.3 * species.length,
                "{}: {} long",
                species.name,
                front - back
            );
            assert!(
                span(2).0.abs() < 0.03,
                "{}: feet at {}",
                species.name,
                span(2).0
            );
        }
    }

    #[test]
    fn every_species_bakes_standing_on_its_feet() {
        for species in ALL {
            check(species);
        }
    }

    /// The soles of each foot: the points that stand at the very ground, parted by the side they are on and, for
    /// four legs, fore from hind.
    fn feet(baked: &Baked, two_legs: bool) -> Vec<Vec<usize>> {
        let standing = places(baked, keys_at(Clip::Stand, 0.0).0);
        let soles: Vec<usize> = (0..standing.len())
            .filter(|&at| standing[at][2] < DOWN)
            .collect();
        let (hind, fore) = soles.iter().fold((f32::MAX, f32::MIN), |(low, high), &at| {
            (low.min(standing[at][1]), high.max(standing[at][1]))
        });
        let mut feet = vec![Vec::new(); 4];
        for at in soles {
            let ahead = !two_legs && standing[at][1] > (hind + fore) / 2.0;
            feet[usize::from(standing[at][0] > 0.0) * 2 + usize::from(ahead)].push(at);
        }
        feet.retain(|foot| !foot.is_empty());
        feet
    }

    /// The most a foot slides in `clip` while it is down, in metres: how far the middle of its sole moves in the
    /// world, the body going on a `stride` in the loop, over each run of poses it is down in. A heel or a toe
    /// rolling up takes the middle off the ground, and ends the run.
    fn most_slid(baked: &Baked, clip: Clip, stride: f32, feet: &[Vec<usize>]) -> f32 {
        let keys = clip.keys();
        let standing = places(baked, keys_at(Clip::Stand, 0.0).0);
        let middle = |pose: &[[f32; 3]], foot: &[usize], axis: usize| {
            foot.iter().map(|&at| pose[at][axis]).sum::<f32>() / foot.len() as f32
        };
        let loop_of: Vec<Vec<[f32; 3]>> = (0..keys)
            .map(|key| places(baked, (first_key(clip) + key) as u16))
            .collect();
        let mut most = 0.0f32;
        for foot in feet {
            let down = middle(&standing, foot, 2) + DOWN;
            let mut run: Option<(f32, f32)> = None;
            // twice round, so that a foot down over the loop's end is one run
            for step in 0..keys * 2 {
                let pose = &loop_of[(step % keys) as usize];
                if middle(pose, foot, 2) < down {
                    let world = middle(pose, foot, 1) + stride * step as f32 / keys as f32;
                    let (low, high) = run.map_or((world, world), |(low, high)| {
                        (low.min(world), high.max(world))
                    });
                    most = most.max(high - low);
                    run = Some((low, high));
                } else {
                    run = None;
                }
            }
        }
        most
    }

    /// How high a sole may be over where it stands and still be down, in metres.
    const DOWN: f32 = 0.008;

    #[test]
    fn no_planted_foot_slides_more_than_a_few_centimetres() {
        let mut slid = Vec::new();
        // a seal heaves itself along on its belly and plants no foot
        let walkers = ALL
            .into_iter()
            .filter(|species| !matches!(species.home, Home::Territory { ground: HAUL, .. }));
        for species in walkers.filter(|species| species.walk_speed > 0.0) {
            let baked = bake(species.near).expect(species.name);
            let feet = feet(&baked, species.bird);
            let measures = species.measures();
            for (clip, stride) in [
                (Clip::Walk, measures.stride_walk),
                (Clip::GrazeWalk, measures.stride_graze),
                (Clip::Run, measures.stride_run),
            ] {
                if clip == Clip::GrazeWalk && !species.grazes() || stride == 0.0 {
                    continue;
                }
                let most = most_slid(&baked, clip, stride, &feet);
                // a foot that runs lands or leaves within one pose
                let allowed = if clip == Clip::Run {
                    stride / clip.keys() as f32
                } else {
                    0.04
                };
                slid.push((
                    species.name,
                    clip,
                    (most * 1000.0).round() / 1000.0,
                    allowed,
                ));
            }
        }
        let worst: Vec<_> = slid
            .iter()
            .filter(|(.., most, allowed)| most > allowed)
            .collect();
        assert!(worst.is_empty(), "soles slide: {worst:?} of {slid:?}");
    }

    /// A walking foot on the ground goes back under the body by a stride as the body goes on by one.
    #[test]
    fn walking_feet_do_not_slide() {
        // but a seal, which heaves itself along on its belly, plants no foot
        let walkers = ALL
            .into_iter()
            .filter(|species| !matches!(species.home, Home::Territory { ground: HAUL, .. }));
        for species in walkers.filter(|species| species.walk_speed > 0.0) {
            let baked = bake(species.near).expect(species.name);
            let stride = species.measures().stride_walk;
            let keys = Clip::Walk.keys();
            // the points at the very ground are the soles
            let soles: Vec<usize> = {
                let standing = places(&baked, keys_at(Clip::Stand, 0.0).0);
                (0..standing.len())
                    .filter(|&at| standing[at][2] < 0.012)
                    .collect()
            };
            assert!(!soles.is_empty(), "{}", species.name);
            let mut slid = Vec::new();
            for key in 0..keys {
                let now = places(&baked, (first_key(Clip::Walk) + key) as u16);
                let next = places(&baked, (first_key(Clip::Walk) + (key + 1) % keys) as u16);
                for &at in &soles {
                    // on the ground in both poses
                    if now[at][2] < 0.012 && next[at][2] < 0.012 {
                        let gone = next[at][1] - now[at][1] + stride / keys as f32;
                        slid.push(gone.abs() / (stride / keys as f32));
                    }
                }
            }
            slid.sort_by(f32::total_cmp);
            assert!(!slid.is_empty(), "{}: no foot stays down", species.name);
            // the middle of them: a heel or a toe rolling is not the foot sliding
            let middle = slid[slid.len() / 2];
            assert!(
                middle < 0.3,
                "{}: a sole slides {middle} of a step",
                species.name
            );
        }
    }
}
