//! The birds and the animals of the map as the sound has them, and which of them has a voice.

use atrium_earshot::{Caller, VoiceKind};

use crate::birds::{self, Bird};
use crate::creature::Creature;

/// How far off a creature is asked for, in metres: past it the loudest of those drawn, a gull, is under 20 dB(A).
pub(crate) const REACH_METRES: f64 = 300.0;

/// The voice of a species, for those that have a recording. The README lists the others.
pub(crate) fn voice_of(species: &str) -> Option<VoiceKind> {
    (species == birds::Species::HerringGull.name()).then_some(VoiceKind::Gull)
}

/// A creature that has a voice, as `atrium-earshot` takes it.
pub(crate) fn caller(creature: &Creature) -> Option<Caller> {
    Some(Caller {
        kind: voice_of(creature.species)?,
        name: creature.name,
        east: creature.east,
        north: creature.north,
        height: creature.height,
    })
}

/// Those there are about a listener: the birds as they fly on from now, and the animals where they are now, which is
/// enough while none of them has a voice.
#[derive(Debug, Clone, Default)]
pub(crate) struct Creatures {
    pub birds: Vec<Bird>,
    pub sky: birds::Sky,
    pub animals: Vec<Creature>,
    /// The height of the ground at the listener, in the map's metres up.
    pub ground: f64,
}

impl Creatures {
    /// Everyone within reach of `at` at the world's `seconds`, in a wind (the air's movement, metres a second east and
    /// north).
    pub(crate) fn near(&self, at: (f64, f64), seconds: f64, wind: [f64; 2]) -> Vec<Creature> {
        let here = [at.0, at.1, self.ground];
        let mut near =
            birds::within_earshot(&self.birds, &self.sky, seconds, wind, here, REACH_METRES);
        near.extend_from_slice(&self.animals);
        near
    }
}
