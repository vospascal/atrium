//! The weather at a time: the kinds of day joined to one course, what a hand holds put over it, and what follows
//! from the rest worked out. Pure, and it allocates nothing: it is asked every frame while the day's clock runs.

use super::chance::{eased, Chance};
use super::kinds::{Air, Day};
use super::thunderstorm::Thunderstorm;
use super::{damp, dew, fog, sequence, sight, wetting, Pins, Quantity, Weather};
use crate::geometry::MetreRect;
use crate::sun::{self, Sun};

/// The last day there is weather for: ten years. After it the last day goes on.
pub const LAST_DAY: u32 = 3650;

/// Two days are joined over this many hours either side of midnight.
const JOINED_OVER: f64 = 3.0;

/// Rain falls only out of a sky with more than this share of cloud, and all that the air has to give from the
/// second. By eye, up to the cover the map's rain is drawn under.
pub(super) const NO_RAIN_UNDER: f64 = 0.88;
const ALL_RAIN_FROM: f64 = 0.96;

/// The wind and the heaps of cloud are never quite the hour's own: they wander over some hours, the wind by this
/// share and by so many degrees, the cover by this share of the sky. By eye.
const WIND_WANDERS: f64 = 0.15;
const TURN_WANDERS: f64 = 9.0;
const COVER_WANDERS: f64 = 0.08;

/// The hour of the evening before from which the dew is followed: the last night's is long gone.
const DEW_FROM: f64 = 18.0;
/// How long the ground remembers rain: wet through, it is dry two hours after.
const WETNESS_HOURS: f64 = 6.0;
/// The steps the two are followed in, in hours.
const DEW_STEP: f64 = 0.25;
const WETNESS_STEP: f64 = 0.1;

/// A time of a world: its seed, the day from its first (0) and the hour of that day.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moment {
    pub seed: u64,
    pub day: u32,
    pub hour: f64,
}

impl Moment {
    /// When a world of `seed` begins: its first day, a calm and fair one, at the hour the drawing's light is of.
    pub fn start_of(seed: u64) -> Moment {
        Moment {
            seed,
            day: 0,
            hour: crate::daytime::FROM_DRAWN,
        }
    }

    /// `<seed>,<day>,<hour>`, as `7,3,14.5`.
    pub fn parse(text: &str) -> Result<Moment, String> {
        let wrong =
            || format!("a time of the weather is <seed>,<day>,<hour>, as 7,3,14.5, not `{text}`");
        let parts: Vec<&str> = text.split(',').map(str::trim).collect();
        let [seed, day, hour] = parts[..] else {
            return Err(wrong());
        };
        Moment {
            seed: seed.parse().map_err(|_| wrong())?,
            day: day.parse().map_err(|_| wrong())?,
            hour: hour.parse().map_err(|_| wrong())?,
        }
        .checked()
    }

    pub fn checked(self) -> Result<Moment, String> {
        if self.day > LAST_DAY {
            return Err(format!(
                "a day of the weather is from 0 to {LAST_DAY}, not {}",
                self.day
            ));
        }
        sun::refusal(self.hour).map_or(Ok(self), Err)
    }

    /// The time `hours` later, or earlier. Before the first day it is the first again, and after the last the last,
    /// each at its own hour, so that the hour is always the one the light has.
    pub fn later(self, hours: f64) -> Moment {
        let hour = self.hour + hours;
        let days = f64::from(self.day) + (hour / 24.0).floor();
        Moment {
            day: days.clamp(0.0, f64::from(LAST_DAY)) as u32,
            hour: hour.rem_euclid(24.0),
            ..self
        }
    }
}

/// The whole weather at `moment` over the ground of a map, with what `pins` holds as it is held.
pub fn weather_at(moment: Moment, pins: &Pins, over: MetreRect) -> Weather {
    let day = i64::from(moment.day);
    Course {
        seed: moment.seed,
        first: day - 1,
        days: sequence::around(moment.seed, day),
        pins,
        over,
    }
    .weather(24.0 + moment.hour)
}

/// The kind of day `day` is, in words, for a forecast.
pub(super) fn called(seed: u64, day: u32) -> &'static str {
    sequence::around(seed, i64::from(day))[1].kind.name()
}

/// Three days on end, over which the weather of the middle one is worked out. Its hours count from the midnight
/// the first of them begins at.
struct Course<'a> {
    seed: u64,
    first: i64,
    days: [Day; 3],
    pins: &'a Pins,
    over: MetreRect,
}

impl Course<'_> {
    fn weather(&self, hours: f64) -> Weather {
        let mut weather = self.at_the_moment(hours);
        let held = self.pins.get(Quantity::Dew);
        let dew = held.unwrap_or_else(|| self.dew(hours, false));
        weather.set(Quantity::Dew, dew);
        // a held dew is held in shade too; in shade it stays longer than in the sun, never shorter
        let shaded = self
            .pins
            .get(Quantity::ShadeDew)
            .unwrap_or_else(|| held.unwrap_or_else(|| self.dew(hours, true).max(dew)));
        weather.set(Quantity::ShadeDew, shaded);
        // the fog there has been is still there, thinned by what the sun has taken of it since
        let held = [Quantity::FogDepth, Quantity::Visibility].map(|held| self.pins.get(held));
        if held.iter().any(Option::is_none) {
            let (amount, age) = self.fog(hours);
            self.set_fog(&mut weather, amount, age);
        }
        let wetness = self.pins.get(Quantity::Wetness);
        weather.set(
            Quantity::Wetness,
            wetness.unwrap_or_else(|| self.wetness(hours)),
        );
        weather
    }

    /// The air as the days have it.
    fn air(&self, hours: f64) -> Air {
        let day = (hours / 24.0).floor().clamp(0.0, 2.0);
        let hour = hours - 24.0 * day;
        let index = day as usize;
        let own = self.days[index].air(hour);
        let mut air = if hour < JOINED_OVER && index > 0 {
            let before = self.days[index - 1].air(hour + 24.0);
            before.towards(own, eased(-JOINED_OVER, JOINED_OVER, hour))
        } else if hour > 24.0 - JOINED_OVER && index < 2 {
            let after = self.days[index + 1].air(hour - 24.0);
            own.towards(after, eased(-JOINED_OVER, JOINED_OVER, hour - 24.0))
        } else {
            own
        };
        let along = 24.0 * self.first as f64 + hours;
        let chance = Chance::new(self.seed);
        air.speed *= 1.0 + WIND_WANDERS * chance.of(-2).wander(along / 1.7);
        let turned = (TURN_WANDERS * chance.of(-3).wander(along / 2.3)).to_radians();
        let [east, north] = air.from;
        air.from = [
            east * turned.cos() + north * turned.sin(),
            north * turned.cos() - east * turned.sin(),
        ];
        // a broken sky's heaps come and go; a clear sky stays clear and a closed one closed
        let broken = 4.0 * air.cover * (1.0 - air.cover) * air.heaped;
        air.cover += COVER_WANDERS * broken * chance.of(-4).wander(along / 1.3);
        air
    }

    /// The weather but for what has a past: the dew and the ground's wetness.
    fn at_the_moment(&self, hours: f64) -> Weather {
        let air = self.air(hours);
        let mut weather = Weather::plain_over(self.over);
        let set = |weather: &mut Weather, quantity: Quantity, value: f64| {
            let [least, most] = quantity.range();
            let value = self
                .pins
                .get(quantity)
                .unwrap_or_else(|| value.clamp(least, most));
            weather.set(quantity, value);
            value
        };
        let speed = set(&mut weather, Quantity::WindSpeed, air.speed);
        let degrees = air.from[0].atan2(air.from[1]).to_degrees();
        set(&mut weather, Quantity::WindFrom, degrees.rem_euclid(360.0));
        set(&mut weather, Quantity::Gustiness, air.gustiness);
        set(&mut weather, Quantity::CloudBase, air.base);
        set(&mut weather, Quantity::CloudHeaped, air.heaped);
        set(&mut weather, Quantity::Showery, air.showery);
        set(&mut weather, Quantity::SeaFog, air.sea_fog);
        set(&mut weather, Quantity::FogFront, air.fog_front);
        let temperature = set(&mut weather, Quantity::Temperature, air.temperature);
        let dew_point = air.dew_point.min(air.temperature);
        set(
            &mut weather,
            Quantity::Humidity,
            damp::humidity(temperature, dew_point),
        );
        let storm = self.storm(&mut weather, &air);
        let (cloud, burst) = storm.map_or((0.0, 0.0), |storm| (storm.cloud(), storm.rain()));
        // rain needs the cloud it falls from: too little of it lets none fall, and a rain that is held closes the sky
        let cover = set(&mut weather, Quantity::CloudCover, air.cover);
        let falls = air.rain * eased(NO_RAIN_UNDER, ALL_RAIN_FROM, cover);
        set(&mut weather, Quantity::Rain, falls + burst);
        if self.pins.get(Quantity::CloudCover).is_none() {
            weather.set(Quantity::CloudCover, weather.sky_cover().max(cloud));
        }
        let amount = fog::amount(weather.spread(), speed);
        // as deep as this fog gets: how long it has stood is followed by `fog`
        self.set_fog(&mut weather, amount, f64::INFINITY);
        weather
    }

    /// Puts the day's thunderstorm in `weather`, or the one a hand holds. A hand that holds the sky or the rain and
    /// no storm keeps the day's away: it would bring its own.
    fn storm(&self, weather: &mut Weather, air: &Air) -> Option<Thunderstorm> {
        let held = self.pins.get(Quantity::Thunder);
        let kept_away = [Quantity::CloudCover, Quantity::Rain]
            .iter()
            .any(|sky| self.pins.get(*sky).is_some());
        let strength = held.unwrap_or(if kept_away { 0.0 } else { air.thunder });
        let (front, from) = if held.is_some_and(|held| held > 0.0) {
            // one that is held and does not say where is over the map, and comes with the wind
            (Thunderstorm::held_at(), weather.value(Quantity::WindFrom))
        } else {
            (air.storm_front, air.storm_from)
        };
        let front = self.pins.get(Quantity::StormFront).unwrap_or(front);
        let from = self.pins.get(Quantity::StormFrom).unwrap_or(from);
        weather.set(Quantity::Thunder, strength);
        weather.set(Quantity::StormFront, front);
        weather.set(Quantity::StormFrom, from);
        if held.is_some_and(|held| held > 0.0) && self.pins.get(Quantity::Showery).is_none() {
            weather.set(Quantity::Showery, 1.0);
        }
        Thunderstorm::of(weather)
    }

    /// The fog of `amount` (`fog::amount`) in `weather` that has stood `age` hours: how high it stands and how far
    /// one sees through it.
    fn set_fog(&self, weather: &mut Weather, amount: f64, age: f64) {
        let depth = fog::depth(
            amount,
            weather.value(Quantity::WindSpeed),
            age,
            weather.value(Quantity::SeaFog),
        );
        let seen = sight::visibility(weather.humidity(), weather.rain(), fog::extinction(amount));
        for (quantity, value) in [(Quantity::FogDepth, depth), (Quantity::Visibility, seen)] {
            let [least, most] = quantity.range();
            let value = self
                .pins
                .get(quantity)
                .unwrap_or_else(|| value.clamp(least, most));
            weather.set(quantity, value);
        }
    }

    /// The fog's amount at `hours` and how many hours it has stood, followed from the evening before: it is there
    /// as soon as the air allows it, and what was there goes as the sun burns it off (`fog::after`).
    fn fog(&self, hours: f64) -> (f64, f64) {
        let evening = (hours - DEW_FROM).div_euclid(24.0) * 24.0 + DEW_FROM;
        let (followed, age) = self.followed(
            evening,
            hours,
            DEW_STEP,
            (0.0, 0.0),
            |(amount, age), weather, at, step| {
                let after = fog::after(
                    amount,
                    weather,
                    Sun::at(at.rem_euclid(24.0)).elevation,
                    step,
                );
                (after, fog::age(age, after, step))
            },
        );
        // the last step ends at the middle of its own: what the air allows at the very moment is never less
        let now = self.at_the_moment(hours);
        (fog::after(followed, &now, 0.0, 0.0), age)
    }

    /// The dew at `hours` in the sun or in shade, followed from the evening before.
    fn dew(&self, hours: f64, in_shade: bool) -> f64 {
        let evening = (hours - DEW_FROM).div_euclid(24.0) * 24.0 + DEW_FROM;
        self.followed(evening, hours, DEW_STEP, 0.0, |dew, weather, at, step| {
            let elevation = Sun::at(at.rem_euclid(24.0)).elevation;
            dew::after(dew, weather, elevation, step, in_shade)
        })
    }

    /// How wet the land is at `hours`, followed from when no rain before is left of.
    fn wetness(&self, hours: f64) -> f64 {
        // from a whole step, so that the steps stay where they are as time goes on
        let from = ((hours - WETNESS_HOURS) / WETNESS_STEP).floor() * WETNESS_STEP;
        let first = wetting::settled(self.at_the_moment(from).rain());
        self.followed(from, hours, WETNESS_STEP, first, |wet, weather, _, step| {
            wetting::after(wet, weather.rain(), step)
        })
    }

    /// A value that `next` changes from step to step, from its `first` at `from` to `hours`: each step is
    /// taken in the weather of its middle.
    fn followed<Value: Copy>(
        &self,
        from: f64,
        hours: f64,
        step: f64,
        first: Value,
        next: impl Fn(Value, &Weather, f64, f64) -> Value,
    ) -> Value {
        let mut value = first;
        let mut at = from;
        while at < hours - 1.0e-9 {
            let long = step.min(hours - at);
            let middle = at + long / 2.0;
            value = next(value, &self.at_the_moment(middle), middle, long);
            at += step;
        }
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_goes_on_over_midnight_and_stops_at_the_first_and_the_last_day() {
        let evening = Moment::parse("7, 3, 22.5").unwrap();
        let later = evening.later(4.0);
        assert_eq!((later.day, later.hour), (4, 2.5));
        assert_eq!(later.later(-4.0), evening);
        assert_eq!(evening.later(-1000.0).day, 0);
        assert_eq!(evening.later(1.0e7).day, LAST_DAY);
        for wrong in [
            "", "7,3", "7,3,24", "7,-1,3", "7,9999,3", "a,1,2", "7,3,2,1",
        ] {
            assert!(Moment::parse(wrong).is_err(), "{wrong}");
        }
    }
}
