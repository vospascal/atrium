//! How loudly each sound reaches the listener, as a meter shows it: the level
//! the sound has at the listener now, with an instant attack, a release of
//! 20 dB a second and a peak held for 2 s (SoundCraft's conventions,
//! `docs/ui-lessons-from-craft.md`, idea 8).
//!
//! This is control-thread work. The audio thread already reports, for every
//! voice, the gain from the source to the listener and the short-time RMS of
//! the source against its calibration; this turns those into dB SPL and gives
//! them ballistics when `Engine::latest_telemetry` reads a frame. It is done
//! here, once, so the app, the command line and the agents read the same
//! meter and none of them has a release of its own.
//!
//! Time is the audio clock's: each frame carries the clock's seconds, and a
//! meter releases for the time between the frame read now and the frame read
//! last, not for the wall-clock time between two calls. A reader that comes
//! back after a long advance (or a long idle) therefore finds a meter that has
//! had all of it to fall in, and one that comes every display frame finds the
//! meter it always did.

use std::collections::HashMap;

use crate::api::SourceTelemetry;

/// What a sound that cannot be heard reads (dB SPL): the threshold of hearing.
pub(crate) const SILENT_LEVEL_DB: f32 = 0.0;

/// How fast a falling meter, and a peak after its hold, drop (dB a second).
const RELEASE_DB_PER_SECOND: f32 = 20.0;

/// How long a peak stays where it was reached before it falls (s).
const PEAK_HOLD_SECONDS: f32 = 2.0;

/// The level a sound has at the listener from one frame (dB SPL): its level at
/// the reference distance, `spl`, plus the gain from there to the listener
/// (distance and directivity; none for a field, which is as loud everywhere),
/// plus how far its short-time RMS stands from its calibration, which is how
/// a loop's quiet stretches and a wind's gusts show. It is the direct sound,
/// with no reverb, no ground and no air in it, and does not depend on the
/// master volume: it is a measure of the scene and not of the output.
///
/// A sound that is silenced, resting between two takes or measuring nothing
/// reads [`SILENT_LEVEL_DB`]. A source that reports no signal reads its steady
/// level, `spl` plus gain.
pub(crate) fn heard_level_db(spl: f32, source: &SourceTelemetry) -> f32 {
    if source.muted || source.take.is_none() {
        return SILENT_LEVEL_DB;
    }
    let relative_db = match &source.signal {
        None => 0.0,
        Some(signal) if signal.relative_rms > 0.0 => 20.0 * signal.relative_rms.log10(),
        Some(_) => return SILENT_LEVEL_DB,
    };
    let level = spl + source.gain_db + relative_db;
    if level.is_finite() {
        level.max(SILENT_LEVEL_DB)
    } else {
        SILENT_LEVEL_DB
    }
}

/// One sound's meter: what it shows and the peak it holds.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Ballistics {
    level_db: f32,
    held_db: f32,
    hold_left: f32,
}

impl Ballistics {
    const SILENT: Self = Self {
        level_db: SILENT_LEVEL_DB,
        held_db: SILENT_LEVEL_DB,
        hold_left: 0.0,
    };

    /// `seconds` later, the sound reads `input_db`: up at once, down at the
    /// release. The held peak stays for what is left of the hold, then falls
    /// at the same rate until it meets the level, so the same time gives the
    /// same meter however it is split into readings.
    fn feed(&mut self, input_db: f32, seconds: f32) {
        let released = (self.level_db - RELEASE_DB_PER_SECOND * seconds).max(SILENT_LEVEL_DB);
        self.level_db = released.max(input_db);
        if input_db >= self.held_db {
            self.held_db = input_db;
            self.hold_left = PEAK_HOLD_SECONDS;
        } else {
            let held_for = self.hold_left.min(seconds);
            self.hold_left -= held_for;
            let falling_for = seconds - held_for;
            self.held_db = (self.held_db - RELEASE_DB_PER_SECOND * falling_for).max(self.level_db);
        }
    }
}

/// The meters of the scene's sounds, by sound id, and the audio-clock time
/// (s) of the frame they were last fed.
#[derive(Debug, Default)]
pub(crate) struct LevelMeters {
    meters: HashMap<String, Ballistics>,
    last: Option<f64>,
}

impl LevelMeters {
    /// Feed every sound of `sources` its level at `clock_seconds`, the audio
    /// clock's time of the frame they come from, and write what its meter
    /// shows into `level_db` and `peak_held_db`. `spl_of` gives a sound's level
    /// at its reference distance by id; a voice that is none of the scene's
    /// sounds (the audition) has no meter and reads silent. While `paused` every
    /// sound reads silent, as the scene stands still. A sound that is gone from
    /// `sources` loses its meter, so one that comes back starts from silence.
    /// A clock that is behind the last frame's (a new place starts its own)
    /// has had no time pass.
    pub(crate) fn update(
        &mut self,
        sources: &mut [SourceTelemetry],
        spl_of: impl Fn(&str) -> Option<f32>,
        paused: bool,
        clock_seconds: f64,
    ) {
        let seconds = self
            .last
            .map_or(0.0, |last| (clock_seconds - last).max(0.0) as f32);
        self.last = Some(clock_seconds);
        let mut seen = Vec::with_capacity(sources.len());
        for source in sources.iter_mut() {
            let reading = source
                .sound
                .as_deref()
                .and_then(|sound| spl_of(sound).map(|spl| (sound, spl)));
            let Some((sound, spl)) = reading else {
                source.level_db = SILENT_LEVEL_DB;
                source.peak_held_db = SILENT_LEVEL_DB;
                continue;
            };
            let input_db = if paused {
                SILENT_LEVEL_DB
            } else {
                heard_level_db(spl, source)
            };
            let meter = self
                .meters
                .entry(sound.to_owned())
                .or_insert(Ballistics::SILENT);
            meter.feed(input_db, seconds);
            source.level_db = meter.level_db;
            source.peak_held_db = meter.held_db;
            seen.push(sound.to_owned());
        }
        self.meters.retain(|sound, _| seen.contains(sound));
    }
}

#[cfg(test)]
mod tests;
