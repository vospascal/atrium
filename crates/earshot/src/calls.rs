//! What each kind's call is: how loud, how the air takes it, and when it calls. The sources are in the README.

use crate::api::{Air, VoiceKind};

/// The hours a kind calls at, by the sun's height over the horizon in degrees.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Hours {
    Always,
    SunOver(f64),
    SunUnder(f64),
}

/// A kind's call.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Call {
    /// A-weighted, at 1 m while it calls, in dB SPL: the preset's own level, which is unweighted, with the weighting
    /// of its recordings.
    pub(crate) level: f64,
    /// What the air takes at the middle of its spectrum: ISO 9613-1 at 10 °C and 80 %, as `air`'s at 1 kHz.
    pub(crate) absorption_per_metre: f64,
    hours: Hours,
    /// The rain, in mm an hour, and the mean wind, in m/s, from which it is silent.
    most_rain: f64,
    most_wind: f64,
}

/// A kind that fell silent in the rain or the wind calls again under this share of what silenced it. By choice.
const CALLS_AGAIN_UNDER: f64 = 0.8;

/// A songbird's: they stop in this much rain (their presets' own rule: silent from 0.35 of 10 mm/h), and in a strong
/// breeze (Beaufort 6 begins at 10.8 m/s; the presets are down to a fifth of their song at 11).
fn song(level: f64, absorption_per_metre: f64, sun_over: f64) -> Call {
    Call {
        level,
        absorption_per_metre,
        hours: Hours::SunOver(sun_over),
        most_rain: 3.5,
        most_wind: 11.0,
    }
}

pub(crate) fn call(kind: VoiceKind) -> Call {
    match kind {
        // 1.25 kHz. A gale (Beaufort 8) silences it, as the map's own birds sit one out; the rain does not.
        VoiceKind::Gull => Call {
            level: 70.6,
            absorption_per_metre: 0.0046,
            hours: Hours::Always,
            most_rain: f64::INFINITY,
            most_wind: 17.2,
        },
        // 2.2 kHz; from 53 minutes before sunrise.
        VoiceKind::Blackbird => song(79.2, 0.0102, -6.4),
        // 3.8 kHz; from 58 minutes before sunrise.
        VoiceKind::Robin => song(77.8, 0.0264, -6.9),
        // 5.5 kHz; from 16 minutes before sunrise.
        VoiceKind::BlueTit => song(74.3, 0.0523, -2.6),
        // 5 kHz; no time was found for it, so the blackbird's.
        VoiceKind::Dunnock => song(74.5, 0.0437, -6.4),
        // 2 kHz; its preset is silent from 8.5 mm/h and 9.5 m/s.
        VoiceKind::Frog => Call {
            level: 66.0,
            absorption_per_metre: 0.0088,
            hours: Hours::Always,
            most_rain: 8.5,
            most_wind: 9.5,
        },
        // 5 kHz; its preset is silent from 4 mm/h and quietest from 11 m/s.
        VoiceKind::Cricket => Call {
            level: 66.6,
            absorption_per_metre: 0.0437,
            hours: Hours::SunUnder(0.0),
            most_rain: 4.0,
            most_wind: 11.0,
        },
    }
}

impl Call {
    /// Whether the kind calls now; `silenced` says whether the weather had silenced it, and is told whether it does.
    pub(crate) fn calls(&self, air: Air, sun_degrees: f64, silenced: &mut bool) -> bool {
        let share = if *silenced { CALLS_AGAIN_UNDER } else { 1.0 };
        *silenced = air.rain >= share * self.most_rain || air.wind_speed >= share * self.most_wind;
        let hour = match self.hours {
            Hours::Always => true,
            Hours::SunOver(least) => sun_degrees >= least,
            Hours::SunUnder(most) => sun_degrees < most,
        };
        hour && !*silenced
    }
}
