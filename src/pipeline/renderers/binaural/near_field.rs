//! Which correction each ear gets for a source close to the head.
//!
//! The direct sound's HRIRs were measured at one distance. For a source
//! nearer than that, each ear's response is corrected by the sphere's
//! distance variation function (`crate::audio::near_field`), at the angle
//! between the direction to the source and that ear. This decides the two
//! corrections from where the source is and how the head is turned; it does
//! nothing to a sound, so it is tested without a device.

use std::sync::OnceLock;

use atrium_core::listener::Listener;
use atrium_core::types::Vec3;

use super::direction::to_sofa_coords;
use crate::audio::near_field::{EarCorrection, NearFieldTable, HEAD_RADIUS_METRES};

/// The distance the shipped HRIRs were measured at (m), from the head's
/// centre: the MIT KEMAR set (Gardner and Martin, 1994). Every one of the
/// 710 `SourcePosition` entries in `assets/hrtf/default.sofa` is at 1.4 m;
/// the SOFA reader does not expose them, so it is written here.
pub(super) const MEASURED_DISTANCE_METRES: f32 = 1.4;

/// From this distance on the correction is out of the signal (m). Relative
/// to 1.4 m, the sphere changes no ear by more than 0.22 dB at any frequency
/// from 20 Hz to 20 kHz and any angle here, and the ears' level difference
/// by no more than 0.32 dB: under the half decibel that is about the
/// smallest interaural level change anyone hears. At 1 m it is still 0.53
/// and 0.76 dB, so the correction stays in up to here.
pub(super) const SWITCH_OUT_DISTANCE_METRES: f32 = 1.2;

/// How far behind the line through the head's centre each ear sits, from
/// straight to the side: Duda and Martens' "set back about 10 degrees", the
/// ears at ±100° their interaural figures use, as do Spagnol et al.'s.
const EAR_SET_BACK_DEGREES: f32 = 10.0;

/// The direction from the head's centre through an ear, in SOFA
/// coordinates (forward, left, up): `side` is 1 for the left ear and −1 for
/// the right. Each ear points 100° from straight ahead, level with the
/// centre: (cos 100°, ±sin 100°, 0). The head is a sphere of
/// [`HEAD_RADIUS_METRES`], so the ear sits `HEAD_RADIUS_METRES` along this
/// axis; both the corrections here and the lookup directions
/// (`parallax`) take their ears from this one place.
pub(super) fn ear_axis(side: f32) -> [f32; 3] {
    let azimuth = (90.0 + EAR_SET_BACK_DEGREES).to_radians();
    [azimuth.cos(), side * azimuth.sin(), 0.0]
}

/// The corrections for the standard head and the shipped HRIRs, fitted the
/// first time they are asked for. They depend on neither the device nor the
/// scene, so every renderer shares them. Asked for when the HRIRs are loaded,
/// never on the audio thread.
pub(super) fn shared_table() -> &'static NearFieldTable {
    static TABLE: OnceLock<NearFieldTable> = OnceLock::new();
    TABLE.get_or_init(|| NearFieldTable::new(HEAD_RADIUS_METRES, MEASURED_DISTANCE_METRES))
}

/// The two ears' corrections.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct EarCorrections {
    pub(super) left: EarCorrection,
    pub(super) right: EarCorrection,
}

/// A source as the head sees it: its direction and distance from the
/// head's centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct HeadRelativeSource {
    /// The unit direction from the head's centre, in SOFA coordinates. A
    /// source at the centre has no direction; straight ahead is as good as
    /// any, and gives both ears the same.
    pub(super) direction: [f32; 3],
    /// The distance from the head's centre (m).
    pub(super) distance: f32,
}

/// Where `source_position` is relative to `listener`'s head, at any
/// distance.
pub(super) fn head_relative_source(
    source_position: Vec3,
    listener: &Listener,
) -> HeadRelativeSource {
    let (forward, left, up) = to_sofa_coords(source_position, listener);
    let distance = (forward * forward + left * left + up * up).sqrt();
    let direction = if distance > 1e-6 {
        [forward / distance, left / distance, up / distance]
    } else {
        [1.0, 0.0, 0.0]
    };
    HeadRelativeSource {
        direction,
        distance,
    }
}

/// Where `source_position` is relative to `listener`'s head, or `None` from
/// [`SWITCH_OUT_DISTANCE_METRES`] on, where nothing near-field is in the
/// signal.
fn near_source(source_position: Vec3, listener: &Listener) -> Option<HeadRelativeSource> {
    let source = head_relative_source(source_position, listener);
    (source.distance < SWITCH_OUT_DISTANCE_METRES.min(MEASURED_DISTANCE_METRES)).then_some(source)
}

/// The corrections for a source at `source_position` heard by `listener`,
/// from `table`; `None` from [`SWITCH_OUT_DISTANCE_METRES`] on, where the
/// correction is not in the signal. A source nearer than the table's nearest
/// distance, inside the head or touching it, is taken at that distance.
pub(super) fn near_field_corrections(
    source_position: Vec3,
    listener: &Listener,
    table: &NearFieldTable,
) -> Option<EarCorrections> {
    let source = near_source(source_position, listener)?;
    // The angle to the source is the arc cosine of the dot product of its
    // direction and the ear's axis.
    let incidence = |side: f32| {
        let axis = ear_axis(side);
        let [forward, left, up] = source.direction;
        (forward * axis[0] + left * axis[1] + up * axis[2])
            .clamp(-1.0, 1.0)
            .acos()
    };
    Some(EarCorrections {
        left: table.correction(incidence(1.0), source.distance),
        right: table.correction(incidence(-1.0), source.distance),
    })
}

#[cfg(test)]
mod tests;
