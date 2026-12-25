//! The gusts and the lulls: how much louder or softer than in the mean wind the plants are at this moment.

use crate::api::{Air, BedKind};
use crate::{wind, wood};

/// What the wind of the moment adds to a bed's level in the mean wind, in dB. The laws of the grass and the trees are
/// straight in the logarithm of the wind, so a bed's whole level moves by one number. A bed that is not of the wind,
/// the surf's too, does not follow a gust.
pub(crate) fn over_the_mean_decibels(kind: BedKind, air: Air) -> f64 {
    let per_decade = match kind {
        BedKind::Wind | BedKind::Reeds => wind::GRASS_PER_DECADE,
        BedKind::Wood => wood::PER_DECADE,
        BedKind::Surf | BedKind::Rain | BedKind::Stream => return 0.0,
    };
    per_decade * (air.wind_now / air.wind_speed).log10()
}
