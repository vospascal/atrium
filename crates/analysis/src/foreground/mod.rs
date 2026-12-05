//! What stands out over the bed: notes struck and ringing out (a bell, a
//! ping), swells of noise in a band (a hush, a swoosh), the clicks of a
//! crackle, and the note that leads in each octave. The other measures
//! describe the whole sound; these find what sits on top of it, also when it
//! is 20 dB under.
//!
//! Each works on the channels' mean, one file per measure, except the clicks,
//! which are measured per channel: a crackle's ears are independent, and
//! that is the point of it. Each began as a
//! hand-written scan while Astral Ambience "Calm" was rebuilt as a recipe
//! (crates/recipe/README.md, rounds 4 to 6).

mod clicks;
mod leading;
mod noise_swells;
mod strikes;

use crate::report::Foreground;

/// The foreground of `channels` (each the same length).
/// `pair` is the ears or L and R, as for the space measures.
pub(crate) fn foreground(
    channels: &[Vec<f32>],
    sample_rate: u32,
    pair: Option<(usize, usize)>,
) -> Foreground {
    let mixed = mean_of(channels);
    Foreground {
        strikes: strikes::strikes(&mixed, sample_rate),
        noise_swells: noise_swells::noise_swells(&mixed, sample_rate),
        clicks: clicks::clicks(channels, sample_rate, pair),
        leading_notes: leading::leading_notes(&mixed, sample_rate),
    }
}

/// The channels' mean, sample by sample. What stands out in one ear stands
/// out in the mean, 6 dB lower at most; the measures here are all relative.
fn mean_of(channels: &[Vec<f32>]) -> Vec<f32> {
    let Some(first) = channels.first() else {
        return Vec::new();
    };
    let scale = 1.0 / channels.len() as f32;
    let mut mixed = vec![0.0f32; first.len()];
    for channel in channels {
        for (sum, sample) in mixed.iter_mut().zip(channel) {
            *sum += sample * scale;
        }
    }
    mixed
}
