//! What has gone by with the wind since the world began: the air over the land, the clouds, the waves of the sea. Each
//! is added up over the world's time, so that a wind that changes carries it on from where it is, faster, slower or
//! another way. A speed times the time would put every gust, cloud and wave somewhere else at each change, and the
//! weather changes the wind all day. Under a wind that never changed it is that speed times that time.
//!
//! What lies in rows down the wind (gusts, streaks, the sea's plane waves) would turn about the map's origin with
//! the wind, metres at a time where one is looking. So a change is made about a point, the middle of the view: there
//! the rows stay, and they turn round it. The shaders are given `CarriedWords` (`Carried` in `wind.wgsl`).

use bytemuck::{Pod, Zeroable};

use crate::clouds;
use crate::waves;
use crate::wind::Wind;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Carried {
    wind: Wind,
    /// The sea that wind and the last storm's swell make: its period, and the length of its waves in open water.
    sea_period: f64,
    sea_length: f64,
    /// When the wind last changed, in seconds of the world's time, and what had gone by then.
    since: f64,
    gone: Gone,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Gone {
    /// Metres of air.
    metres: f64,
    /// The seconds the wind has blown, along its way: east and north.
    way_seconds: [f64; 2],
    /// Waves of the sea.
    waves: f64,
    /// How far the air near the ground has gone, east and north, in metres: what the fog's banks drift by.
    air: [f64; 2],
    /// The clouds' drift (`clouds::carried_by`).
    clouds: [f64; 4],
    /// What the changes about a point took off a place's metres down the wind and across it, and the waves they put
    /// on the plane wave's own.
    shift: [f64; 2],
    waves_shift: f64,
}

impl Carried {
    /// `wind` has blown since the world began, over a sea with the swell of a storm `days_since_storm` ago.
    pub fn since_the_start(wind: Wind, days_since_storm: Option<u32>) -> Carried {
        let sea = waves::with_swell(
            waves::sea_state(wind.speed(), waves::sea_fetch(wind.bearing_degrees())),
            waves::storm_swell(days_since_storm),
        );
        Carried {
            wind,
            sea_period: sea.period,
            sea_length: waves::wavelength(waves::TABLE_DEPTH_METRES, sea.period),
            since: 0.0,
            gone: Gone::default(),
        }
    }

    pub fn wind(&self) -> Wind {
        self.wind
    }

    /// From `seconds` of the world's time on it is `wind` that blows. What lies down the wind is turned about
    /// `about`, metres east and north.
    pub fn changed(
        self,
        wind: Wind,
        days_since_storm: Option<u32>,
        seconds: f64,
        about: [f64; 2],
    ) -> Carried {
        let next = Carried::since_the_start(wind, days_since_storm);
        let mut gone = self.gone_by(seconds);
        let [before, after] = [self.wind, wind].map(|wind| down_wind(wind, about));
        for way in 0..2 {
            gone.shift[way] += after[way] - before[way];
        }
        gone.waves_shift += after[0] / next.sea_length - before[0] / self.sea_length;
        Carried {
            since: seconds,
            gone,
            ..next
        }
    }

    /// The clouds go on for `seconds` more than the world's own time does: the day's clock runs ahead of it.
    pub fn clouds_ahead(mut self, seconds: f64) -> Carried {
        for (sum, rate) in self
            .gone
            .clouds
            .iter_mut()
            .zip(clouds::carried_by(self.wind))
        {
            *sum += rate * seconds;
        }
        self
    }

    fn gone_by(&self, seconds: f64) -> Gone {
        let passed = seconds - self.since;
        let mut gone = self.gone;
        gone.metres += self.wind.speed() * passed;
        for (sum, way) in gone.air.iter_mut().zip(self.wind.towards()) {
            *sum += way * self.wind.speed() * passed;
        }
        for (sum, way) in gone.way_seconds.iter_mut().zip(self.wind.towards()) {
            *sum += way * passed;
        }
        gone.waves += passed / self.sea_period;
        for (sum, rate) in gone.clouds.iter_mut().zip(clouds::carried_by(self.wind)) {
            *sum += rate * passed;
        }
        gone
    }

    /// The wind's words for the shaders at `seconds`: its speed, its way and the metres its air has gone.
    pub fn wind_words(&self, seconds: f64) -> [f32; 4] {
        self.wind.words(self.gone_by(seconds).metres as f32)
    }

    /// How far the air near the ground has gone, east and north.
    pub fn air(&self, seconds: f64) -> [f32; 2] {
        self.gone_by(seconds).air.map(|part| part as f32)
    }

    /// How far the clouds have drifted (`clouds::field`).
    pub fn clouds(&self, seconds: f64) -> [f32; 4] {
        self.gone_by(seconds).clouds.map(|part| part as f32)
    }

    pub fn words(&self, seconds: f64) -> CarriedWords {
        let gone = self.gone_by(seconds);
        CarriedWords {
            shift: gone.shift.map(|part| part as f32),
            way_seconds: gone.way_seconds.map(|part| part as f32),
            waves: gone.waves as f32,
            waves_shift: gone.waves_shift as f32,
            padding: [0.0; 2],
        }
    }
}

/// A place as metres down `wind` and across it (`down_wind` in the shaders).
fn down_wind(wind: Wind, place: [f64; 2]) -> [f64; 2] {
    let [east, north] = wind.towards();
    [
        place[0] * east + place[1] * north,
        place[1] * east - place[0] * north,
    ]
}

/// `Carried` in `wind.wgsl`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default, Pod, Zeroable)]
pub struct CarriedWords {
    /// What is taken off a place's metres down the wind and across it.
    pub shift: [f32; 2],
    /// The seconds the wind has blown, along its way: east and north.
    pub way_seconds: [f32; 2],
    /// The waves of the sea that have gone by.
    pub waves: f32,
    /// What is added to the waves of the plane wave of open water.
    pub waves_shift: f32,
    /// To the next whole `vec4`.
    pub padding: [f32; 2],
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOOKED_AT: [f64; 2] = [310.0, -240.0];

    fn wind(speed: f64, from: f64) -> Wind {
        Wind::new(speed, from).unwrap()
    }

    /// Where in the rows down the wind, in the plane wave and in the gusts `place` is.
    fn rows(carried: &Carried, seconds: f64, place: [f64; 2]) -> [f64; 4] {
        let gone = carried.gone_by(seconds);
        let [along, across] = down_wind(carried.wind, place);
        [
            along - gone.shift[0],
            across - gone.shift[1],
            gone.waves + gone.waves_shift - along / carried.sea_length,
            gone.metres,
        ]
    }

    #[test]
    fn under_a_constant_wind_it_is_the_speed_times_the_time() {
        let carried = Carried::since_the_start(wind(6.0, 200.0), None);
        let [east, north] = carried.wind.towards();
        let words = carried.words(50.0);
        assert_eq!(carried.wind_words(50.0)[3], 300.0);
        assert_eq!(
            words.way_seconds,
            [(east * 50.0) as f32, (north * 50.0) as f32]
        );
        assert_eq!(words.waves, (50.0 / carried.sea_period) as f32);
        assert_eq!((words.shift, words.waves_shift), ([0.0; 2], 0.0));
    }

    #[test]
    fn a_change_of_wind_moves_nothing_where_one_looks_and_little_near_it() {
        let mut carried = Carried::since_the_start(wind(4.0, 225.0), None);
        let mut seconds = 100.0;
        for (speed, from) in [
            (4.1, 225.0),
            (4.1, 226.0),
            (9.0, 300.0),
            (0.0, 300.0),
            (3.0, 10.0),
        ] {
            let next = carried.changed(wind(speed, from), None, seconds, LOOKED_AT);
            let [before, after] = [carried, next].map(|carried| rows(&carried, seconds, LOOKED_AT));
            for (part, (before, after)) in before.into_iter().zip(after).enumerate() {
                assert!((before - after).abs() < 1e-6, "{part}: {before} {after}");
            }
            let [before, after] = [carried, next].map(|carried| carried.clouds(seconds));
            assert_eq!(before, after);
            assert_eq!(carried.air(seconds), next.air(seconds));
            carried = next;
            seconds += 40.0;
        }
        // a step of the weather's wind, thirty metres from there: under a metre
        let near = [LOOKED_AT[0] + 30.0, LOOKED_AT[1]];
        let first = Carried::since_the_start(wind(4.0, 225.0), None);
        let turned = first.changed(wind(4.1, 226.0), None, 100.0, LOOKED_AT);
        let [before, after] = [first, turned].map(|carried| rows(&carried, 100.0, near));
        assert!((before[0] - after[0]).hypot(before[1] - after[1]) < 1.0);
    }
}
