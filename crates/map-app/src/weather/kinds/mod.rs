//! The kinds of day an early summer has in north-west Europe. Each is worked out in its own file, from what the
//! day and its spell leave to chance; here is only which file a kind is.

mod calm_high;
mod depression;
mod sea_fog;
mod showery;

use super::chance::{eased, Chance};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// A high over or near the land: calm nights, fair-weather clouds by day.
    CalmHigh,
    /// A low passes to the north: a warm front, the warm air behind it and a cold front.
    Depression,
    /// Cool air from the sea behind a front, with showers.
    Showery,
    /// Warm damp air drifting in over the cold sea.
    SeaFog,
}

impl Kind {
    /// What a forecast calls it.
    pub fn name(self) -> &'static str {
        match self {
            Kind::CalmHigh => "calm, under a high",
            Kind::Depression => "a depression passes",
            Kind::Showery => "a showery westerly",
            Kind::SeaFog => "fog off the sea",
        }
    }
}

/// A day of the weather: its kind and its chances.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Day {
    pub kind: Kind,
    /// The day's own.
    pub own: Chance,
    /// Those of the spell of days it is in, the same for each of them.
    pub spell: Chance,
}

/// The air over the map at a moment, as a kind of day makes it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Air {
    /// The wind at 10 m in m/s, and where it comes from, east and north. (Not a unit vector between two days.)
    pub speed: f64,
    pub from: [f64; 2],
    pub gustiness: f64,
    pub cover: f64,
    pub base: f64,
    /// 0 a layer of cloud, 1 heaps.
    pub heaped: f64,
    pub rain: f64,
    pub showery: f64,
    pub temperature: f64,
    pub dew_point: f64,
    /// 0 fog that forms over the land, 1 a bank off the sea; and how far in from the coast its front stands, m.
    pub sea_fog: f64,
    pub fog_front: f64,
}

impl Air {
    /// The way from this air to `other`, `share` of it.
    pub fn towards(self, other: Air, share: f64) -> Air {
        let mix = |from: f64, to: f64| from + (to - from) * share;
        Air {
            speed: mix(self.speed, other.speed),
            from: [0, 1].map(|way| mix(self.from[way], other.from[way])),
            gustiness: mix(self.gustiness, other.gustiness),
            cover: mix(self.cover, other.cover),
            base: mix(self.base, other.base),
            heaped: mix(self.heaped, other.heaped),
            rain: mix(self.rain, other.rain),
            showery: mix(self.showery, other.showery),
            temperature: mix(self.temperature, other.temperature),
            dew_point: mix(self.dew_point, other.dew_point),
            sea_fog: mix(self.sea_fog, other.sea_fog),
            fog_front: mix(self.fog_front, other.fog_front),
        }
    }
}

impl Day {
    /// The air at an hour of the day, from a few hours before its midnight to a few after the next: there it
    /// is mixed with its neighbour's.
    pub fn air(&self, hour: f64) -> Air {
        match self.kind {
            Kind::CalmHigh => calm_high::air(self, hour),
            Kind::Depression => depression::air(self, hour),
            Kind::Showery => showery::air(self, hour),
            Kind::SeaFog => sea_fog::air(self, hour),
        }
    }
}

/// Where a wind from `degrees` of the compass comes from, east and north.
fn from(degrees: f64) -> [f64; 2] {
    let (sine, cosine) = degrees.to_radians().sin_cos();
    [sine, cosine]
}

/// A value that goes gently from each of `points` (an hour and a value, in order) to the next.
fn track<const POINTS: usize>(points: [(f64, f64); POINTS], hour: f64) -> f64 {
    let mut value = points[0].1;
    for pair in points.windows(2) {
        let [(from, here), (to, next)] = [pair[0], pair[1]];
        if hour <= from {
            break;
        }
        value = here + (next - here) * eased(from, to, hour);
    }
    value
}

/// The hours of the least and the most warmth of a clear day: about sunrise, and mid-afternoon.
const COOLEST_AT: f64 = 4.5;
const WARMEST_AT: f64 = 15.0;

/// The temperature of a day that is `coolest` degrees at dawn and `warmest` in the afternoon. It falls fast in
/// the evening and slower through the night.
fn daily(coolest: f64, warmest: f64, hour: f64) -> f64 {
    let hour = if hour < COOLEST_AT { hour + 24.0 } else { hour };
    if hour <= WARMEST_AT {
        return coolest + (warmest - coolest) * eased(COOLEST_AT, WARMEST_AT, hour);
    }
    let left = 1.0 - (hour - WARMEST_AT) / (COOLEST_AT + 24.0 - WARMEST_AT);
    coolest + (warmest - coolest) * left.max(0.0).powf(1.8)
}
