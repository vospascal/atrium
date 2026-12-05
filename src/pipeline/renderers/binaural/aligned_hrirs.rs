//! The direct sound's HRIRs, time-aligned so that blending them keeps the
//! treble.
//!
//! A source between two measured directions needs a response between theirs.
//! The SOFA reader makes it by adding the neighbouring responses sample by
//! sample, and the shipped set stores its delays as zero: each response's
//! onset is inside it, and two neighbours' onsets differ by a fraction of a
//! sample or more. Added, two responses that start at different times cancel
//! at the frequencies where that difference is half a period. Measured on the
//! shipped set against the nearest measured response: −0.6 dB at 8 kHz and
//! −2.5 dB at 16 kHz on the horizon, 1–4 dB at 8 kHz above and below it, and
//! 3–8 dB from 2 kHz up at 45° elevation, where the measurements are furthest
//! apart (`docs/near-field-open-ends-plan.md`, section 3).
//!
//! So: **align, then blend** (Wenzel and Foster 1993). Once, when the HRIRs
//! are loaded, each measured response becomes its minimum-phase version and
//! a delay (`minimum_phase`), and every minimum-phase version is moved to
//! start at the same sample, the delays kept beside them. A lookup blends the
//! aligned responses of the triangle of measured directions around the
//! source (`triangulation`) and blends their delays with the same weights.
//! The renderer convolves with the blended response and puts each ear's
//! blended delay back, in the ITD delay line. The time difference between
//! the ears is that delay, no longer something a blend of responses smears.
//!
//! Minimum phase rather than the measured waveforms moved to a common onset:
//! the waveforms still carry the pinna's reflections at delays that differ
//! from one direction to the next, and summed they cancel where those meet
//! out of phase. With a row of the shipped set left out and answered from
//! the rows either side, the measured waveforms aligned and blended came
//! within 2.2 dB RMS of what was measured there (2–16 kHz, mean of the rows)
//! and 8.0 dB at worst; the minimum-phase versions within 2.1 and 6.3.
//!
//! Where the set has no measurement at a pole, the lookup would have to
//! cross a hole; there the pole is given the mean of the measured ring
//! nearest to it, aligned (the shipped set stops at −40° elevation, with
//! nothing below).

mod hull;
mod measured;
mod minimum_phase;
mod triangulation;

use std::sync::{Arc, Mutex, OnceLock};

use sofar::reader::{Filter, Sofar};

use super::parallax::EarDirections;
use measured::measured_directions;
use minimum_phase::MinimumPhase;
use triangulation::Triangulation;

/// A pole with no measurement within this many degrees gets a response of
/// its own, from the nearest ring of measurements (see the module notes).
const POLE_GAP_DEGREES: f32 = 1.0;

/// What a lookup hands the convolver and the delay lines: both ears'
/// blended aligned responses, and the delay each ear's line must add to give
/// the onset back, in samples.
pub(super) struct BlendedHrir {
    pub(super) left: Vec<f32>,
    pub(super) right: Vec<f32>,
    pub(super) left_delay_samples: f32,
    pub(super) right_delay_samples: f32,
}

impl BlendedHrir {
    pub(super) fn new(filter_length: usize) -> Self {
        Self {
            left: vec![0.0; filter_length],
            right: vec![0.0; filter_length],
            left_delay_samples: 0.0,
            right_delay_samples: 0.0,
        }
    }
}

pub(super) struct AlignedHrirs {
    filter_length: usize,
    /// The responses of every vertex, one after another, each moved to start
    /// at `common_onset_samples`.
    left: Vec<f32>,
    right: Vec<f32>,
    /// Where each vertex's minimum-phase responses start, in samples, for
    /// them to line up with the measured ones.
    left_onsets: Vec<f32>,
    right_onsets: Vec<f32>,
    /// Where every aligned response starts, a whole number of samples. Below
    /// the earliest delay by at least what the delay lines cannot do
    /// without, so that every delay asked of them is one they can give.
    common_onset_samples: f32,
    triangulation: Triangulation,
}

impl AlignedHrirs {
    /// The aligned set for the file at `path`, whose responses `sofa` gives
    /// at `sample_rate`, built the first time it is asked for. It depends on
    /// nothing else, so every renderer of that file at that rate shares it:
    /// finding 1,420 onsets takes a quarter of a second, once. Called when
    /// the HRIRs are loaded, never on the audio thread.
    pub(super) fn shared(
        path: &str,
        sofa: &Sofar,
        sample_rate: f32,
        smallest_delay_samples: f32,
    ) -> Result<Arc<Self>, String> {
        type Built = Vec<(String, u32, u32, Arc<AlignedHrirs>)>;
        static BUILT: OnceLock<Mutex<Built>> = OnceLock::new();
        let mut built = BUILT
            .get_or_init(|| Mutex::new(Vec::new()))
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let (rate, smallest) = (sample_rate.to_bits(), smallest_delay_samples.to_bits());
        if let Some((_, _, _, hrirs)) =
            built
                .iter()
                .find(|(built_path, built_rate, built_smallest, _)| {
                    built_path == path && *built_rate == rate && *built_smallest == smallest
                })
        {
            return Ok(hrirs.clone());
        }
        let hrirs = Arc::new(Self::load(path, sofa, sample_rate, smallest_delay_samples)?);
        built.push((path.to_owned(), rate, smallest, hrirs.clone()));
        Ok(hrirs)
    }

    fn load(
        path: &str,
        sofa: &Sofar,
        sample_rate: f32,
        smallest_delay_samples: f32,
    ) -> Result<Self, String> {
        let measured = measured_directions(path)?;
        let filter_length = sofa.filter_len();
        let mut splitter = MinimumPhase::new(filter_length);
        let mut filter = Filter::new(filter_length);
        let mut minimum = vec![0.0f32; filter_length];

        let mut left = Vec::with_capacity((measured.len() + 2) * filter_length);
        let mut right = Vec::with_capacity((measured.len() + 2) * filter_length);
        let mut left_onsets = Vec::with_capacity(measured.len() + 2);
        let mut right_onsets = Vec::with_capacity(measured.len() + 2);
        for direction in &measured {
            sofa.filter_nointerp(direction[0], direction[1], direction[2], &mut filter);
            // Each response as its minimum-phase version and the delay at
            // which that lines up with it (`minimum_phase`). The file's own
            // delays, which the shipped set leaves at zero, are part of when
            // the sound reaches each ear.
            let lag = splitter.split(&filter.left[..filter_length], &mut minimum);
            left.extend_from_slice(&minimum);
            left_onsets.push(lag + filter.ldelay * sample_rate);
            let lag = splitter.split(&filter.right[..filter_length], &mut minimum);
            right.extend_from_slice(&minimum);
            right_onsets.push(lag + filter.rdelay * sample_rate);
        }

        let earliest_onset = left_onsets
            .iter()
            .chain(&right_onsets)
            .copied()
            .fold(f32::INFINITY, f32::min);
        // Whole samples: a minimum-phase response starts at full strength on
        // its first sample, and moving it by a fraction would ring before it.
        let common_onset_samples = (earliest_onset - smallest_delay_samples).max(0.0).floor();
        let shift = common_onset_samples as usize;
        // Every minimum-phase response starts at its first sample; each is
        // moved to start at the common one, and its delay line gives it the
        // rest of its own.
        for responses in [&mut left, &mut right] {
            for response in responses.chunks_exact_mut(filter_length) {
                response.copy_within(..filter_length - shift, shift);
                response[..shift].fill(0.0);
            }
        }

        let mut directions = measured;
        for pole in [[0.0, 0.0, 1.0f32], [0.0, 0.0, -1.0]] {
            let measured_count = directions.len();
            let angle = |direction: &[f32; 3]| {
                (direction[0] * pole[0] + direction[1] * pole[1] + direction[2] * pole[2])
                    .clamp(-1.0, 1.0)
                    .acos()
                    .to_degrees()
            };
            let nearest = directions.iter().map(angle).fold(f32::INFINITY, f32::min);
            if nearest <= POLE_GAP_DEGREES {
                continue;
            }
            let ring: Vec<usize> = (0..measured_count)
                .filter(|&index| angle(&directions[index]) <= nearest + POLE_GAP_DEGREES)
                .collect();
            let mean = |values: &[f32], span: usize| -> Vec<f32> {
                let mut sum = vec![0.0f32; span];
                for &index in &ring {
                    for (total, value) in sum.iter_mut().zip(&values[index * span..][..span]) {
                        *total += value;
                    }
                }
                sum.iter().map(|total| total / ring.len() as f32).collect()
            };
            let left_mean = mean(&left, filter_length);
            let right_mean = mean(&right, filter_length);
            left.extend_from_slice(&left_mean);
            right.extend_from_slice(&right_mean);
            left_onsets.push(mean(&left_onsets, 1)[0]);
            right_onsets.push(mean(&right_onsets, 1)[0]);
            directions.push(pole);
        }

        Ok(Self {
            filter_length,
            left,
            right,
            left_onsets,
            right_onsets,
            common_onset_samples,
            triangulation: Triangulation::of(&directions),
        })
    }

    pub(super) fn filter_length(&self) -> usize {
        self.filter_length
    }

    /// The blend for `direction` (SOFA coordinates, any length but zero),
    /// into `blended`. Allocates nothing: it runs on the audio thread.
    pub(super) fn fill(&self, direction: [f32; 3], blended: &mut BlendedHrir) {
        let blend = self.triangulation.blend(direction);
        let span = self.filter_length;
        blended.left.fill(0.0);
        blended.right.fill(0.0);
        let mut left_onset = 0.0;
        let mut right_onset = 0.0;
        for (corner, weight) in blend.corners.into_iter().zip(blend.weights) {
            if weight == 0.0 {
                continue;
            }
            for (sum, value) in blended
                .left
                .iter_mut()
                .zip(&self.left[corner * span..][..span])
            {
                *sum += weight * value;
            }
            for (sum, value) in blended
                .right
                .iter_mut()
                .zip(&self.right[corner * span..][..span])
            {
                *sum += weight * value;
            }
            left_onset += weight * self.left_onsets[corner];
            right_onset += weight * self.right_onsets[corner];
        }
        blended.left_delay_samples = left_onset - self.common_onset_samples;
        blended.right_delay_samples = right_onset - self.common_onset_samples;
    }
}

impl AlignedHrirs {
    /// The lookup for a source whose direction from the head's centre is
    /// `direction`, into `blended`; with `ears`, a source near enough for
    /// parallax (`parallax`), each ear's response is the one for its own
    /// direction instead. `scratch` is where those lookups pass through.
    /// The onsets are always those of `direction`: the 3D Tune-In Toolkit
    /// takes the time between the ears from the source's own direction,
    /// "without taking into account the acoustic parallax effect"
    /// (Cuevas-Rodriguez et al. 2019, "ITD simulation"). Allocates nothing:
    /// it runs on the audio thread.
    pub(super) fn fill_for_ears(
        &self,
        direction: [f32; 3],
        ears: Option<EarDirections>,
        blended: &mut BlendedHrir,
        scratch: &mut BlendedHrir,
    ) {
        self.fill(direction, blended);
        if let Some(ears) = ears {
            self.fill(ears.left, scratch);
            blended.left.copy_from_slice(&scratch.left);
            self.fill(ears.right, scratch);
            blended.right.copy_from_slice(&scratch.right);
        }
    }
}

#[cfg(test)]
mod tests;
