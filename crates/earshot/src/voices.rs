//! Which creatures are heard: the loudest that the beds do not cover, and those heard before for as long as they are
//! nearly that.

use crate::air::shadow_decibels;
use crate::api::{Air, Caller, Listener, Voice, VoiceKind};
use crate::bearings::bearing;
use crate::calls::call;
use crate::choice::HOLD_DECIBELS;
use crate::earshot::LEAST_LEVEL_DECIBELS;

/// The most voices at once: the engine's sixteen sources less a place for each kind of bed.
pub const MOST_VOICES: usize = 10;

/// A call this far under all the beds together is not heard. A tone is heard over a noise when it stands some 20 dB
/// over the noise in one hertz at 3 kHz (the critical ratio, Hawkins and Stevens 1950), and a noise spread over the
/// ten kilohertz one hears has 40 dB less in each hertz than in all.
pub(crate) const COVERED_DECIBELS: f64 = 20.0;

/// Two of one kind that stand closer together than this, as the listener sees them, are one voice, the louder; one
/// that was not heard comes in only past the second. By choice.
pub(crate) const ONE_VOICE_DEGREES: f64 = 10.0;
pub(crate) const TWO_VOICES_DEGREES: f64 = 15.0;

/// Who was heard at the last asking, and which kinds the weather had silenced.
#[derive(Debug, Clone, Default)]
pub struct HeldVoices {
    heard: Vec<(VoiceKind, u64)>,
    silenced: [bool; VoiceKind::ALL.len()],
}

/// `caller` as the listener would hear it over open ground. The ground takes nothing from a call: over grass ISO
/// 9613-2 (7.3.1) has 0 dB from 2 kHz up.
pub(crate) fn voice(caller: Caller, listener: Listener, air: Air) -> Voice {
    let call = call(caller.kind);
    let (east, north) = (caller.east - listener.east, caller.north - listener.north);
    let away = east.hypot(north);
    let distance = away.hypot(caller.height - listener.height).max(1.0);
    let toward_listener = if away > 0.0 {
        (-east / away, -north / away)
    } else {
        (0.0, 0.0)
    };
    let at_one_metre = call.level
        - shadow_decibels(
            distance,
            caller.height,
            listener.height,
            toward_listener,
            air,
        );
    Voice {
        caller,
        bearing_degrees: bearing(east, north),
        distance_metres: distance,
        level_db_spl: at_one_metre - 20.0 * distance.log10() - call.absorption_per_metre * distance,
        at_one_metre_db_spl: at_one_metre,
    }
}

/// How far apart two are as the listener sees them, in degrees, as if they stood across from each other: the way
/// between them against how far the nearer is. One close by that is passed does not come in line with one far behind.
pub(crate) fn seen_apart_degrees(one: &Voice, other: &Voice) -> f64 {
    let between = (one.caller.east - other.caller.east)
        .hypot(one.caller.north - other.caller.north)
        .hypot(one.caller.height - other.caller.height);
    between
        .atan2(one.distance_metres.min(other.distance_metres))
        .to_degrees()
}

/// The voices of `callers` that are heard over beds of these levels, the loudest first.
pub(crate) fn heard<'a>(
    callers: impl Iterator<Item = &'a Caller>,
    listener: Listener,
    air: Air,
    sun_degrees: f64,
    beds: impl Iterator<Item = f64>,
    held: &mut HeldVoices,
) -> Vec<Voice> {
    let calls = VoiceKind::ALL
        .map(|kind| call(kind).calls(air, sun_degrees, &mut held.silenced[kind as usize]));
    let beds: f64 = beds.map(|level| 10f64.powf(level / 10.0)).sum();
    let least = LEAST_LEVEL_DECIBELS.max(10.0 * beds.log10() - COVERED_DECIBELS);
    // One that was heard is taken for as much louder as it is held on to.
    let mut candidates: Vec<(f64, bool, Voice)> = callers
        .filter(|caller| calls[caller.kind as usize])
        .map(|caller| {
            let voice = voice(*caller, listener, air);
            let was_heard = held.heard.contains(&(caller.kind, caller.name));
            let hold = if was_heard { HOLD_DECIBELS } else { 0.0 };
            (voice.level_db_spl + hold, was_heard, voice)
        })
        .filter(|(weight, ..)| *weight >= least)
        .collect();
    candidates.sort_by(|one, other| {
        let name = |voice: &Voice| (voice.caller.kind as u8, voice.caller.name);
        (other.0.total_cmp(&one.0)).then_with(|| name(&one.2).cmp(&name(&other.2)))
    });
    let mut chosen: Vec<Voice> = Vec::new();
    for (_, was_heard, voice) in candidates {
        let apart = if was_heard {
            ONE_VOICE_DEGREES
        } else {
            TWO_VOICES_DEGREES
        };
        let one_with_another = chosen.iter().any(|louder| {
            louder.caller.kind == voice.caller.kind && seen_apart_degrees(louder, &voice) < apart
        });
        if !one_with_another {
            chosen.push(voice);
        }
        if chosen.len() == MOST_VOICES {
            break;
        }
    }
    held.heard = chosen
        .iter()
        .map(|voice| (voice.caller.kind, voice.caller.name))
        .collect();
    chosen.sort_by(|one, other| other.level_db_spl.total_cmp(&one.level_db_spl));
    chosen
}
