//! What of the animals a frame draws: the herds in view, each animal large enough on the screen, as instances of
//! its species' near or far form with the poses it is between. An animal too small to see is not drawn, and it
//! fades out as it gets there rather than popping. Pure.

use bytemuck::{Pod, Zeroable};

use super::behaviour::{Sky, State};
use super::herds::{Herd, Member};
use super::pose;
use super::reactions::Reactions;
use super::species::{Clip, ALL};
use crate::birds::Aloft;
use crate::by_size::Steps;
use crate::camera::Eye;

/// From this many pixels nose to tail the near form is drawn.
const NEAR_FROM: f64 = 45.0;
/// From this many pixels an animal has its shadow.
const SHADOW_FROM: f64 = 5.0;
/// How many of its lengths a bird's wing reaches, and from how high up its soft shadow is gone, in metres (by eye).
const WINGS: f64 = 1.5;
const SHADOW_UP_TO: f64 = 3.0;
/// How far round a herd's reach its animals' bodies go, in metres.
const BODY: f64 = 3.0;

/// One animal as the GPU is given it.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Instance {
    /// East, north and up of its feet.
    pub position: [f32; 3],
    /// Radians counter-clockwise from east.
    pub heading: f32,
    /// The poses it is coming from and going to, two of each.
    pub keys: [u16; 4],
    /// How far between each two, how far from the first pair to the second, and how much of it is drawn.
    pub mix: [u8; 4],
    /// Its size (`size_byte`) and how light its coat is.
    pub look: [u8; 4],
}

/// The soft shadow under an animal.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Shadow {
    pub position: [f32; 3],
    pub heading: f32,
    /// Half its length and half its width.
    pub size: [f32; 2],
    pub strength: f32,
    /// How high it stands now.
    pub height: f32,
}

/// Where in [`Drawing::batches`] an animal is: by species, then near or far, then its own coat or the other.
pub fn batch(species: usize, far: bool, other_coat: bool) -> usize {
    species * 4 + usize::from(far) * 2 + usize::from(other_coat)
}

/// The animals of a frame: for each species its near and far instances in each coat, and the shadows of all.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Drawing {
    /// By [`batch`].
    pub batches: Vec<Vec<Instance>>,
    pub shadows: Vec<Shadow>,
    /// Those in the air, which are drawn as the birds of the sky are (`birds::flying`).
    pub aloft: Vec<Aloft>,
}

impl Drawing {
    pub fn is_empty(&self) -> bool {
        self.batches.iter().all(Vec::is_empty) && self.shadows.is_empty()
    }
}

/// An animal's size as a byte, sizes from 0.8 to 1.2.
pub fn size_byte(size: f32) -> u8 {
    ((size - 0.8) / 0.4 * 255.0).round().clamp(0.0, 255.0) as u8
}

fn share_byte(share: f32) -> u8 {
    (share.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// How much of an animal `pixels` long is drawn.
pub fn seen(steps: &Steps, pixels: f64) -> f32 {
    let share =
        ((pixels - steps.detail_from) / (steps.detail_full - steps.detail_from)).clamp(0.0, 1.0);
    (share * share * (3.0 - 2.0 * share)) as f32
}

/// The depth of a herd's near side, if it is in view and its largest animal would be drawn there. Its animals are at
/// most `reach` metres from its origin.
pub fn herd_seen(
    herd: &Herd,
    reach: f32,
    eye: &Eye,
    steps: &Steps,
    ground: &impl Fn(f64, f64) -> f64,
) -> Option<f64> {
    let (east, north) = herd.origin;
    let reach = f64::from(reach) + BODY;
    let depth = eye.depth_of_ball([east, north, ground(east, north)], reach)?;
    // nothing of it can be larger on the screen than at its near side
    let longest = herd
        .members
        .iter()
        .map(|member| ALL[member.species].length)
        .fold(0.0, f32::max);
    let near = (depth - reach).max(1.0);
    (f64::from(longest) * eye.pixels_per_metre_at(near) > steps.detail_from).then_some(near)
}

/// The frame's animals at `time`: of `herds`, what `eye` sees, on the ground `ground` says.
pub fn frame<'a>(
    herds: impl Iterator<Item = &'a Herd>,
    reactions: &Reactions,
    time: f64,
    eye: &Eye,
    steps: &Steps,
    ground: impl Fn(f64, f64) -> f64,
    sky: Sky,
) -> Drawing {
    let mut drawing = Drawing {
        batches: vec![Vec::new(); ALL.len() * 4],
        shadows: Vec::new(),
        aloft: Vec::new(),
    };
    for herd in herds {
        if herd_seen(herd, reactions.reach(herd), eye, steps, &ground).is_none() {
            continue;
        }
        for member in 0..herd.members.len() {
            let (state, present) = reactions.state(herd, member, time, sky);
            let aloft = reactions.aloft(herd, member, time);
            let member = &herd.members[member];
            let species = ALL[member.species];
            let surface = ground(state.east, state.north);
            let length = species.length * member.size;
            let feet = aloft.map_or(surface, |up| up.moment.feet[2]);
            let ball = f64::from(length) * if aloft.is_some() { WINGS } else { 1.0 };
            let Some(depth) = eye.depth_of_ball([state.east, state.north, feet], ball) else {
                continue;
            };
            let pixels = f64::from(length) * eye.pixels_per_metre_at(depth.max(1.0));
            let large = seen(steps, pixels);
            let mut dark = large * present;
            if let Some(mut up) = aloft {
                let flying = &mut up.moment.flying;
                // its shadow goes with its height
                let low = 1.0 - (up.moment.feet[2] - surface) / SHADOW_UP_TO;
                dark = large * present.max(flying.seen as f32) * low.clamp(0.0, 1.0) as f32;
                flying.seen *= f64::from(large);
                if flying.seen > 0.0 {
                    drawing.aloft.push(up);
                }
            }
            let alpha = large * present;
            if alpha <= 0.0 && dark <= 0.0 {
                continue;
            }
            let position = [
                state.east as f32,
                state.north as f32,
                surface as f32 - sunk(herd, member, &state),
            ];
            let far = pixels < NEAR_FROM;
            if alpha > 0.0 {
                drawing.batches[batch(member.species, far, member.other_coat)].push(instance(
                    &state,
                    position,
                    member.size,
                    member.tint,
                    alpha,
                ));
            }
            if pixels >= SHADOW_FROM && state.wet < 1.0 {
                drawing.shadows.push(Shadow {
                    position: [position[0], position[1], surface as f32],
                    heading: state.heading,
                    size: species.shadow.map(|half| half * member.size),
                    strength: dark * (1.0 - state.wet),
                    height: species.measures().height * member.size * posture(&state),
                });
            }
        }
    }
    drawing
}

/// How far under the ground as it is drawn, over water the water, an animal's feet are, in metres: on the bed, or as deep as
/// it floats. Beside the water the drawn ground slopes from the bank to the water's surface, and the bed is under it by the
/// depth mixed as its height is.
pub(super) fn sunk(herd: &Herd, member: &Member, state: &State) -> f32 {
    let species = ALL[member.species];
    let depth =
        (herd.habitat.as_ref()).map_or(0.0, |habitat| habitat.depth(state.east, state.north));
    if species.swims() {
        let afloat = species.measures().waterline * member.size;
        let walking = depth.min(afloat);
        walking + (afloat - walking) * state.wet
    } else {
        depth
    }
}

/// How high it is in what it does, as a share of its standing height: lying it is half as high.
fn posture(state: &State) -> f32 {
    let of = |clip: Clip, phase: f32| match clip {
        Clip::Lie | Clip::Sleep => 0.5,
        Clip::LieDown => 1.0 - 0.5 * phase,
        _ => 1.0,
    };
    let (from, to) = (
        of(state.from, state.from_phase),
        of(state.clip, state.phase),
    );
    from + (to - from) * state.blend
}

/// An angle of bending as the shader reads it: 128 is straight, a step `BEND_STEP` radians (`animals.wgsl`).
fn bend_byte(angle: f32) -> u8 {
    (angle / BEND_STEP + 128.0).round().clamp(1.0, 255.0) as u8
}

const BEND_STEP: f32 = 1.6 / 127.0;

fn instance(state: &State, position: [f32; 3], size: f32, tint: f32, alpha: f32) -> Instance {
    let (from_first, from_second, from_share) = pose::keys_at(state.from, state.from_phase);
    let (first, second, share) = pose::keys_at(state.clip, state.phase);
    Instance {
        position,
        heading: state.heading,
        keys: [from_first, from_second, first, second],
        mix: [
            share_byte(from_share),
            share_byte(share),
            share_byte(state.blend),
            share_byte(alpha),
        ],
        look: [
            size_byte(size),
            share_byte(tint * 0.5 + 0.5),
            bend_byte(state.bend[0]),
            bend_byte(state.bend[1]),
        ],
    }
}
