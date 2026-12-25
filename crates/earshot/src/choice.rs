//! Which of the beds of one sort is heard: the loudest that the rest does not cover, and the one that was heard
//! before for as long as it is nearly that.

use atrium_tiles::Place;

use crate::api::{Bed, BedKind};
use crate::earshot::LEAST_LEVEL_DECIBELS;

/// How much louder another has to be than the one heard before to take its place, and how far under the limits
/// that one may fall before it goes, in dB. By choice: a little more than the ear's smallest step.
pub(crate) const HOLD_DECIBELS: f64 = 3.0;

/// A bed this far under all the others together is not heard: vegetation noise covered a steady broad-band sound
/// at a signal to noise ratio of about -10 dB (Bolin, Nilsson and Khan 2010, as their abstract is quoted).
const COVERED_DECIBELS: f64 = 10.0;

/// One wood, one reed bed, one stream, as it would be heard.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Candidate {
    pub(crate) name: Place,
    pub(crate) bed: Bed,
}

/// What was heard at the last asking: keep it from one asking to the next, and one wood does not take turns with
/// another as the listener walks between them.
#[derive(Debug, Clone, Default)]
pub struct Held {
    pub(crate) plants: Option<(BedKind, Place)>,
    pub(crate) water: Option<(BedKind, Place)>,
}

/// The candidate that is heard over `others`, and `held` says so.
pub(crate) fn choose(
    held: &mut Option<(BedKind, Place)>,
    candidates: impl Iterator<Item = Candidate>,
    others: &[Bed],
) -> Option<Bed> {
    let others: f64 = others
        .iter()
        .map(|bed| 10f64.powf(bed.level_db_spl / 10.0))
        .sum();
    // Nothing else sounds: minus infinity, which covers nothing.
    let least = LEAST_LEVEL_DECIBELS.max(10.0 * others.log10() - COVERED_DECIBELS);
    // The one held is taken for as much louder as it is held on to.
    let weight = |candidate: &Candidate| {
        let was_heard = *held == Some((candidate.bed.kind, candidate.name));
        candidate.bed.level_db_spl + if was_heard { HOLD_DECIBELS } else { 0.0 }
    };
    let chosen = candidates
        .filter(|candidate| weight(candidate) >= least)
        .max_by(|first, second| weight(first).total_cmp(&weight(second)));
    *held = chosen.map(|candidate| (candidate.bed.kind, candidate.name));
    chosen.map(|candidate| candidate.bed)
}
