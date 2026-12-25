//! The values the weather is made of: what each is called, between what it lies and what it is on the map's plain
//! day, the one every picture was drawn on before the weather moved.

/// A value of the weather, which a hand can hold by its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quantity {
    WindSpeed,
    WindFrom,
    Gustiness,
    CloudCover,
    CloudBase,
    CloudHeaped,
    Rain,
    Showery,
    Thunder,
    StormFront,
    StormFrom,
    Temperature,
    Humidity,
    Visibility,
    FogDepth,
    SeaFog,
    FogFront,
    Dew,
    ShadeDew,
    Wetness,
}

impl Quantity {
    pub const COUNT: usize = 20;

    pub const ALL: [Quantity; Quantity::COUNT] = [
        Quantity::WindSpeed,
        Quantity::WindFrom,
        Quantity::Gustiness,
        Quantity::CloudCover,
        Quantity::CloudBase,
        Quantity::CloudHeaped,
        Quantity::Rain,
        Quantity::Showery,
        Quantity::Thunder,
        Quantity::StormFront,
        Quantity::StormFrom,
        Quantity::Temperature,
        Quantity::Humidity,
        Quantity::Visibility,
        Quantity::FogDepth,
        Quantity::SeaFog,
        Quantity::FogFront,
        Quantity::Dew,
        Quantity::ShadeDew,
        Quantity::Wetness,
    ];

    /// What follows from the others and is worked out from them unless a hand holds it.
    pub const DERIVED: [Quantity; 5] = [
        Quantity::Visibility,
        Quantity::FogDepth,
        Quantity::Dew,
        Quantity::ShadeDew,
        Quantity::Wetness,
    ];

    /// What a thunderstorm brings with it: where it is, its cloud and its rain. A hand that holds a storm lets go of
    /// these, unless it holds them too (`Pins::under`).
    pub(super) const A_STORM_BRINGS: [Quantity; 5] = [
        Quantity::StormFront,
        Quantity::StormFrom,
        Quantity::CloudCover,
        Quantity::Rain,
        Quantity::Showery,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Quantity::WindSpeed => "wind_speed",
            Quantity::WindFrom => "wind_from",
            Quantity::Gustiness => "gustiness",
            Quantity::CloudCover => "cloud_cover",
            Quantity::CloudBase => "cloud_base",
            Quantity::CloudHeaped => "cloud_heaped",
            Quantity::Rain => "rain",
            Quantity::Showery => "showery",
            Quantity::Thunder => "thunder",
            Quantity::StormFront => "storm_front",
            Quantity::StormFrom => "storm_from",
            Quantity::Temperature => "temperature",
            Quantity::Humidity => "humidity",
            Quantity::Visibility => "visibility",
            Quantity::FogDepth => "fog_depth",
            Quantity::SeaFog => "sea_fog",
            Quantity::FogFront => "fog_front",
            Quantity::Dew => "dew",
            Quantity::ShadeDew => "shade_dew",
            Quantity::Wetness => "wetness",
        }
    }

    pub fn from_name(name: &str) -> Option<Quantity> {
        Quantity::ALL
            .into_iter()
            .find(|quantity| quantity.name() == name)
    }

    /// Every name, for a message.
    pub fn names() -> String {
        Quantity::ALL.map(Quantity::name).join(", ")
    }

    /// What it is, for the tool that sets it.
    pub fn meaning(self) -> &'static str {
        match self {
            Quantity::WindSpeed => "the wind in m/s at 10 m",
            Quantity::WindFrom => {
                "compass degrees the wind comes from: 270 is a west wind"
            }
            Quantity::Gustiness => {
                "how much harder than the mean wind a gust blows: 1 is an even wind, 1.5 usual over land (told, not drawn yet)"
            }
            Quantity::CloudCover => {
                "share of the sky that is cloud: 0 clear, 0.25 few, 0.5 scattered, 0.75 broken, 1 overcast"
            }
            Quantity::CloudBase => "the height of the clouds' base in metres",
            Quantity::CloudHeaped => {
                "0 a layer of cloud to 1 heaps of cloud (told, not drawn yet)"
            }
            Quantity::Rain => "rain in mm an hour",
            Quantity::Showery => "0 steady rain to 1 showers (told, not drawn yet)",
            Quantity::Thunder => {
                "a thunderstorm, 0 none to 1 the heaviest: it brings its own cloud, rain and lightning, and held it stands over the map (storm_front) until it is let go"
            }
            Quantity::StormFront => {
                "how many metres the edge of a thunderstorm's rain has still to go to the map: 3000 its gust front comes, 0 its rain, down to -9500 the burst, to -39500 lighter rain"
            }
            Quantity::StormFrom => {
                "compass degrees a thunderstorm comes from: it goes its own way, not the wind's at the ground"
            }
            Quantity::Temperature => "the air in degrees Celsius",
            Quantity::Humidity => "the air's relative humidity, 0 to 1",
            Quantity::Visibility => {
                "how far one sees near the ground, in metres; held low it is a fog as thick as that wherever fog_depth is more than 0"
            }
            Quantity::FogDepth => "how high the fog stands over the ground, in metres",
            Quantity::SeaFog => {
                "0 fog that forms over the land to 1 a bank that comes in off the sea, with a front (fog_front)"
            }
            Quantity::FogFront => {
                "how many metres in from the coast the front of the bank off the sea stands (sea_fog)"
            }
            Quantity::Dew => "the dew on the grass in the sun, in mm of water (held, it is held in shade too)",
            Quantity::ShadeDew => "the dew on grass in shadow, in mm of water, which stays longer in the morning",
            Quantity::Wetness => {
                "how wet the land is, 0 dry to 1; not held, rain wets it and it dries after the rain (at once in a headless world)"
            }
        }
    }

    /// The least and the most it can be. A direction goes round and has no end: any number of degrees is one.
    pub fn range(self) -> [f64; 2] {
        match self {
            Quantity::WindSpeed => [0.0, crate::wind::MAXIMUM_SPEED_METRES_PER_SECOND],
            Quantity::WindFrom | Quantity::StormFrom => [f64::MIN, f64::MAX],
            Quantity::StormFront => [-super::thunderstorm::FAR, super::thunderstorm::FAR],
            Quantity::Gustiness => [1.0, 3.0],
            Quantity::CloudCover
            | Quantity::CloudHeaped
            | Quantity::Showery
            | Quantity::Thunder
            | Quantity::Humidity
            | Quantity::SeaFog
            | Quantity::Wetness => [0.0, 1.0],
            Quantity::CloudBase => [30.0, 6000.0],
            // twice what counts as a violent shower (the WMO's limit of one is 50 mm an hour)
            Quantity::Rain => [0.0, 100.0],
            Quantity::Temperature => [-20.0, 45.0],
            Quantity::Visibility => [20.0, 100_000.0],
            Quantity::FogDepth => [0.0, 500.0],
            // the Met Office: a fret comes several miles inland
            Quantity::FogFront => [0.0, 100_000.0],
            // the most a night can give is about 0.8 mm
            Quantity::Dew | Quantity::ShadeDew => [0.0, 0.8],
        }
    }

    fn is_a_direction(self) -> bool {
        matches!(self, Quantity::WindFrom | Quantity::StormFrom)
    }

    /// `value` if it can be one, a direction brought into 0 up to 360, or why not.
    pub fn checked(self, value: f64) -> Result<f64, String> {
        let [least, most] = self.range();
        if !value.is_finite() || !(least..=most).contains(&value) {
            return Err(if self.is_a_direction() {
                format!("{} is degrees of the compass, not {value}", self.name())
            } else {
                format!("{} is from {least} to {most}, not {value}", self.name())
            });
        }
        Ok(if self.is_a_direction() {
            value.rem_euclid(360.0)
        } else {
            value
        })
    }

    /// What it is on the plain day: the wind the map starts with, a dry clear sky, an ordinary June afternoon's
    /// air (17 degrees and 60 %, by eye), in which there is no fog and no dew. The clouds' base is the 900 m and
    /// a gust the half more of the wind that the shaders were judged with.
    pub(super) fn plain(self) -> f64 {
        match self {
            Quantity::WindSpeed => crate::wind::DEFAULT_SPEED_METRES_PER_SECOND,
            Quantity::WindFrom => crate::wind::DEFAULT_FROM_DEGREES,
            Quantity::Gustiness => 1.5,
            Quantity::CloudBase => 900.0,
            Quantity::StormFront => super::thunderstorm::FAR,
            Quantity::StormFrom => 225.0,
            Quantity::CloudHeaped => 1.0,
            Quantity::Temperature => 17.0,
            Quantity::Humidity => 0.6,
            Quantity::Visibility => super::sight::visibility(0.6, 0.0, 0.0),
            Quantity::CloudCover
            | Quantity::Rain
            | Quantity::Showery
            | Quantity::Thunder
            | Quantity::FogDepth
            | Quantity::SeaFog
            | Quantity::FogFront
            | Quantity::Dew
            | Quantity::ShadeDew
            | Quantity::Wetness => 0.0,
        }
    }
}
