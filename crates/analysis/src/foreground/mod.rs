//! What stands out over the bed: notes struck and ringing out (a bell, a
//! ping), swells of noise in a band (a hush, a swoosh), and the note that
//! leads in each octave. The other measures describe the whole sound; these
//! find what sits on top of it, also when it is 20 dB under.
//!
//! Each works on the channels' mean, one file per measure. Each began as a
//! hand-written scan while Astral Ambience "Calm" was rebuilt as a recipe
//! (crates/recipe/README.md, rounds 4 to 6).

mod leading;
mod noise_swells;
mod strikes;

use crate::report::Foreground;

/// The foreground of `channels` (each the same length).
pub(crate) fn foreground(channels: &[Vec<f32>], sample_rate: u32) -> Foreground {
    let mixed = mean_of(channels);
    Foreground {
        strikes: strikes::strikes(&mixed, sample_rate),
        noise_swells: noise_swells::noise_swells(&mixed, sample_rate),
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
