//! Where each ear looks a very near source up in the measured HRIRs.
//!
//! The HRIRs were measured for sources on a sphere of
//! [`MEASURED_DISTANCE_METRES`] round the head's centre, and are indexed by
//! the direction from that centre. For a far source each ear sees nearly the
//! centre's direction. For a near one the ears, 8.75 cm either side of the
//! centre, see it at different angles (acoustic parallax), and the response
//! that belongs to what an ear sees is the one measured for the point where
//! that ear's own line of sight meets the measured sphere. This is the
//! cross-ear parallax correction of the 3D Tune-In Toolkit (Cuevas-Rodriguez
//! et al. 2019, PLoS ONE 14(3): e0211899, "Anechoic path: HRIR selection and
//! interpolation"), after Romblom and Cook: "the projection of the vector
//! from the ear to the source on the HRTF sphere".
//!
//! This decides the two lookup directions from where the source is and how
//! the head is turned; it does nothing to a sound, so it is tested without
//! a device. It uses the ears the near-field corrections use
//! (`near_field::ear_axis`).
//!
//! It holds at every distance, not only near the head. The measured
//! responses already hold the parallax of a source 1.4 m away; a source at
//! another distance needs the one its own lines of sight meet. At exactly
//! 1.4 m the projection is the centre's direction; farther away it moves the
//! other way, by asin(a / R) = 3.6° at most for a source very far off (the
//! two ears' lines of sight are then parallel, each 8.75 cm off the
//! centre's, and meet the sphere 3.6° from it), 1.9° at 3 m. Stopping at
//! some distance would leave every source beyond it a few degrees off what
//! the same toolkit gives, and a step where it stopped.
//!
//! Near the head the other way: a projection from an ear through a point
//! inside the head, or touching it, has no physical meaning, and a source
//! that passes through the head swings its direction wildly. From 2 head
//! radii (17.5 cm) in, each ear's direction is moved to the centre's,
//! reached at the near-field table's nearest distance (1.15 head radii,
//! 10 cm) and kept inside it: there the lookup is what it was before
//! parallax.

use atrium_core::listener::Listener;
use atrium_core::types::Vec3;

use super::near_field::{ear_axis, head_relative_source, MEASURED_DISTANCE_METRES};
use crate::audio::near_field::{HEAD_RADIUS_METRES, NEAREST_NORMALISED_DISTANCE};

/// From this many head radii out (17.5 cm) each ear looks up its own
/// projection in full; inward it is blended toward the centre's direction,
/// which it is at the nearest distance (1.15 head radii) and inside.
const FULL_PARALLAX_HEAD_RADII: f32 = 2.0;

/// The two ears' lookup directions, unit vectors in SOFA coordinates
/// (forward, left, up).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct EarDirections {
    pub(super) left: [f32; 3],
    pub(super) right: [f32; 3],
}

/// The directions to look each ear's HRIR up at for a source at
/// `source_position` heard by `listener`. A source at the near-field
/// table's nearest distance or inside it, in the head or touching it, gets
/// the centre's direction for both ears.
pub(super) fn parallax_directions(source_position: Vec3, listener: &Listener) -> EarDirections {
    let source = head_relative_source(source_position, listener);
    let nearest = NEAREST_NORMALISED_DISTANCE * HEAD_RADIUS_METRES;
    let position = source
        .direction
        .map(|axis| axis * source.distance.max(nearest));
    // How much of the projection each ear looks up: 1 from the full-parallax
    // distance out, 0 at the nearest distance and inside it, linear in
    // distance between.
    let share = ((source.distance - nearest)
        / (FULL_PARALLAX_HEAD_RADII * HEAD_RADIUS_METRES - nearest))
        .clamp(0.0, 1.0);
    let direction_for = |side: f32| {
        let ear = ear_axis(side).map(|axis| axis * HEAD_RADIUS_METRES);
        let projected = projected_direction(ear, position, MEASURED_DISTANCE_METRES);
        let mut blended = [0.0; 3];
        for axis in 0..3 {
            blended[axis] =
                source.direction[axis] + share * (projected[axis] - source.direction[axis]);
        }
        unit(blended)
    };
    EarDirections {
        left: direction_for(1.0),
        right: direction_for(-1.0),
    }
}

/// The direction from the head's centre to where the line from `ear` through
/// `source` leaves the sphere of `radius` round the centre. The ear is
/// inside the sphere, so the line leaves it exactly once: with `u` the unit
/// vector from the ear toward the source, the point is `ear + t·u` with
/// `t = −ear·u + √((ear·u)² − |ear|² + radius²)`. A source on the sphere
/// projects to its own direction, whichever ear looks.
fn projected_direction(ear: [f32; 3], source: [f32; 3], radius: f32) -> [f32; 3] {
    let toward = unit([source[0] - ear[0], source[1] - ear[1], source[2] - ear[2]]);
    let along = dot(ear, toward);
    let reach = -along + (along * along - dot(ear, ear) + radius * radius).sqrt();
    unit([
        ear[0] + reach * toward[0],
        ear[1] + reach * toward[1],
        ear[2] + reach * toward[2],
    ])
}

fn dot(first: [f32; 3], second: [f32; 3]) -> f32 {
    first[0] * second[0] + first[1] * second[1] + first[2] * second[2]
}

fn unit(vector: [f32; 3]) -> [f32; 3] {
    let length = dot(vector, vector).sqrt();
    vector.map(|axis| axis / length)
}

#[cfg(test)]
mod tests;
