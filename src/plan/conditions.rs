//! The place's conditions: a few slow values every sound can follow.

use atrium_core::commands::SynthParam;

/// A condition of the place, from 0 to 1. Changes in a place have a cause
/// because sounds follow these instead of changing each by itself: the birds
/// fall silent because the rain comes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Condition {
    Wind,
    Rain,
    Storm,
    Daylight,
}

impl Condition {
    pub const ALL: [Condition; 4] = [
        Condition::Wind,
        Condition::Rain,
        Condition::Storm,
        Condition::Daylight,
    ];

    /// The name a file uses.
    pub fn name(self) -> &'static str {
        match self {
            Condition::Wind => "wind",
            Condition::Rain => "rain",
            Condition::Storm => "storm",
            Condition::Daylight => "daylight",
        }
    }

    /// The condition a file names, if there is one.
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|condition| condition.name() == name)
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// The wind (m/s at 10 m) that is a condition of 0, and the span up to 1.
///
/// The field wind's preset follows the condition with its speed ceiling:
/// `max_speed` from 2 to 9 m/s over 0 to 0.7. With 0 at 2 m/s and 1 at
/// 12 m/s that ceiling is the wind given, from 2 to 9 m/s, and above that the
/// breeze stays a breeze (a storm brings its own wind). The same shares drive
/// the other followers of wind, such as how often waves break. 12 m/s is a
/// strong breeze (Beaufort 6 begins at 10.8).
const CALM_WIND: f32 = 2.0;
const STRONG_WIND_ABOVE_CALM: f32 = 10.0;

/// The rain (mm an hour) that is a condition of 1: heavy rain, by choice
/// (the usual classes call 2.5 to 7.6 moderate and more heavy). The rain
/// generators follow it with their intensity, linearly.
const HEAVY_RAIN: f32 = 10.0;

/// The wind and rain conditions, 0 to 1, of weather measured in real units:
/// the wind's speed in m/s at 10 m and the rain in mm an hour. A speed or
/// rate that is not a number is none.
pub fn conditions_of_weather(wind_speed: f32, rain_rate: f32) -> (f32, f32) {
    let share = |value: f32| {
        if value.is_finite() {
            value.clamp(0.0, 1.0)
        } else {
            0.0
        }
    };
    (
        share((wind_speed - CALM_WIND) / STRONG_WIND_ABOVE_CALM),
        share(rain_rate / HEAVY_RAIN),
    )
}

/// Every condition's value at one moment.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Conditions([f32; Condition::ALL.len()]);

impl Conditions {
    pub fn get(&self, condition: Condition) -> f32 {
        self.0[condition.index()]
    }

    pub fn set(&mut self, condition: Condition, value: f32) {
        self.0[condition.index()] = value.clamp(0.0, 1.0);
    }
}

/// What follows a condition.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    /// How often a sound with takes sounds, 0 (never) to 1 (as its rests
    /// say). Several links multiply.
    Activity,
    /// How much louder or softer a sound with takes is (dB). Several add up.
    Level,
    /// One of a generator's own settings, such as rain intensity.
    Setting(SynthParam),
}

/// A setting tied to a condition: `from` when the condition is 0, `to` when
/// it is 1, a straight line between.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Follow {
    pub condition: Condition,
    pub target: Target,
    pub from: f32,
    pub to: f32,
    /// The part of the condition over which the setting moves: below it the
    /// setting is `from`, above it `to`.
    pub over: (f32, f32),
}

impl Follow {
    /// A link as a file writes it, with the names checked against what the
    /// sound has: `takes` to follow with activity or level (a recording, or
    /// thunder), `settings` to follow with a generator's own settings.
    pub fn named(
        condition: &str,
        setting: &str,
        from: f32,
        to: f32,
        takes: bool,
        settings: bool,
    ) -> Result<Self, String> {
        let condition = Condition::named(condition).ok_or_else(|| {
            format!("`{condition}` is not a condition; use wind, rain, storm or daylight")
        })?;
        let target = match setting {
            "activity" | "level" if !takes => {
                return Err(format!(
                    "this sound has no takes, so it cannot follow with `{setting}`; follow with one of its own settings, such as `master_gain`"
                ))
            }
            "activity" => Target::Activity,
            "level" => Target::Level,
            other => Target::Setting(SynthParam::named(other).ok_or_else(|| {
                format!("`{other}` is not a setting; use activity, level or a generator's setting such as intensity")
            })?),
        };
        if matches!(target, Target::Setting(_)) && !settings {
            return Err(format!(
                "`{setting}` is a generator's setting, and this sound is a recording; follow with activity or level"
            ));
        }
        if !(from.is_finite() && to.is_finite()) {
            return Err("`from` and `to` must be numbers".into());
        }
        Ok(Self {
            condition,
            target,
            from,
            to,
            over: (0.0, 1.0),
        })
    }

    /// The setting's value under `conditions`.
    pub fn value(&self, conditions: &Conditions) -> f32 {
        let (low, high) = self.over;
        let along = ((conditions.get(self.condition) - low) / (high - low)).clamp(0.0, 1.0);
        self.from + (self.to - self.from) * along
    }

    /// The same link, changing only while the condition goes from `low` to
    /// `high`. Refused unless 0 ≤ low < high ≤ 1.
    pub fn over(self, low: f32, high: f32) -> Result<Self, String> {
        let in_order = (0.0..1.0).contains(&low) && high > low && high <= 1.0;
        if !in_order {
            return Err(format!(
                "`over: [{low}, {high}]` must run from low to high, inside 0 to 1"
            ));
        }
        Ok(Self {
            over: (low, high),
            ..self
        })
    }
}

/// How often a sound with takes sounds under `conditions`, 0 to 1.
pub fn activity(follows: &[Follow], conditions: &Conditions) -> f32 {
    follows
        .iter()
        .filter(|follow| follow.target == Target::Activity)
        .map(|follow| follow.value(conditions).clamp(0.0, 1.0))
        .product()
}

/// How many dB louder or softer a sound with takes is under `conditions`.
pub fn level_db(follows: &[Follow], conditions: &Conditions) -> f32 {
    follows
        .iter()
        .filter(|follow| follow.target == Target::Level)
        .map(|follow| follow.value(conditions))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn under(pairs: &[(Condition, f32)]) -> Conditions {
        let mut conditions = Conditions::default();
        for (condition, value) in pairs {
            conditions.set(*condition, *value);
        }
        conditions
    }

    /// A bird that stops in the rain and sings more by day: both links
    /// together, and each by itself.
    #[test]
    fn activity_follows_every_link_together() {
        let follows = [
            Follow::named("rain", "activity", 1.0, 0.0, true, false).expect("rain"),
            Follow::named("daylight", "activity", 0.2, 1.0, true, false).expect("daylight"),
        ];
        assert!((activity(&follows, &under(&[(Condition::Daylight, 1.0)])) - 1.0).abs() < 1e-6);
        assert!(
            activity(
                &follows,
                &under(&[(Condition::Daylight, 1.0), (Condition::Rain, 1.0)])
            ) < 1e-6
        );
        assert!(
            (activity(&follows, &under(&[])) - 0.2).abs() < 1e-6,
            "at night, a little"
        );
        assert!(
            (activity(&[], &under(&[])) - 1.0).abs() < 1e-6,
            "no links: as its rests say"
        );
    }

    /// Birds that stop as soon as it really rains: at full song through a
    /// drizzle, silent from a third of the way up, half way between.
    #[test]
    fn a_link_changes_only_over_its_part_of_the_condition() {
        let birds = Follow::named("rain", "activity", 1.0, 0.0, true, false)
            .and_then(|follow| follow.over(0.05, 0.35))
            .expect("a link over part of the rain");
        let at = |rain| birds.value(&under(&[(Condition::Rain, rain)]));
        assert_eq!(at(0.0), 1.0);
        assert_eq!(at(0.05), 1.0);
        assert!((at(0.2) - 0.5).abs() < 1e-5);
        assert_eq!(at(0.35), 0.0);
        assert_eq!(at(0.9), 0.0);
        assert!(birds.over(0.5, 0.2).is_err());
        assert!(birds.over(0.0, 1.5).is_err());
    }

    /// Real units: the field wind's ceiling is the wind given while it is a
    /// breeze, and both conditions stop at their ends.
    #[test]
    fn real_weather_becomes_conditions() {
        let field_wind_ceiling = Follow::named("wind", "max_speed", 2.0, 9.0, false, true)
            .and_then(|follow| follow.over(0.0, 0.7))
            .expect("the field wind's link");
        for speed in [2.0, 4.0, 6.0, 9.0] {
            let (wind, _) = conditions_of_weather(speed, 0.0);
            let ceiling = field_wind_ceiling.value(&under(&[(Condition::Wind, wind)]));
            assert!((ceiling - speed).abs() < 1e-4, "{speed}: {ceiling}");
        }
        assert_eq!(conditions_of_weather(0.0, 0.0), (0.0, 0.0));
        assert_eq!(conditions_of_weather(30.0, 80.0), (1.0, 1.0));
        assert_eq!(conditions_of_weather(f32::NAN, f32::NAN), (0.0, 0.0));
        assert_eq!(conditions_of_weather(7.0, 5.0), (0.5, 0.5));
    }

    #[test]
    fn level_links_add_up_in_db() {
        let follows = [
            Follow::named("wind", "level", 0.0, -6.0, true, false).expect("wind"),
            Follow::named("rain", "level", 0.0, -6.0, true, false).expect("rain"),
        ];
        let level = level_db(
            &follows,
            &under(&[(Condition::Wind, 0.5), (Condition::Rain, 1.0)]),
        );
        assert!((level + 9.0).abs() < 1e-5);
    }

    /// A file's names are checked, and each kind of sound only follows with
    /// what it has.
    #[test]
    fn a_link_must_name_what_the_sound_has() {
        assert!(Follow::named("fog", "activity", 0.0, 1.0, true, false).is_err());
        assert!(Follow::named("rain", "loudness", 0.0, 1.0, true, false).is_err());
        assert!(
            Follow::named("rain", "activity", 0.0, 1.0, false, true).is_err(),
            "a generator has no takes"
        );
        assert!(
            Follow::named("rain", "intensity", 0.0, 1.0, true, false).is_err(),
            "a recording has no intensity"
        );
        let rain =
            Follow::named("rain", "intensity", 0.0, 1.0, false, true).expect("rain makes rain");
        assert!(
            Follow::named("storm", "activity", 0.0, 1.0, true, true).is_ok(),
            "thunder has both"
        );
        assert_eq!(rain.target, Target::Setting(SynthParam::Intensity));
    }
}
