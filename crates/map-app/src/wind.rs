//! The wind: a state of the world, one for the whole map. Its speed (m/s at 10 m above the
//! water, which is where wind speeds are quoted) and the compass direction it comes from. The
//! sea, the swell and the ripples of every water are made from it (`waves.rs`), and nothing
//! about them is a fixed look.
//!
//! It is held where the scene's clock is held (`Screen`), changed by keys and by `--wind`, and
//! reaches the shader as numbers in a uniform: a change of wind rewrites a few hundred bytes and
//! rebuilds no pipeline and no texture.

use std::fmt;

/// The wind the map starts with: a light breeze, Beaufort 3, from the south-west, which is the
/// Netherlands' prevailing wind and a middling speed for it.
pub const DEFAULT_SPEED_METRES_PER_SECOND: f64 = 4.0;
pub const DEFAULT_FROM_DEGREES: f64 = 225.0;

/// The strongest wind the map takes, in m/s: a storm (Beaufort 10 begins at 24.5). Beyond it the
/// relations of `waves.rs` are not meant to be used.
pub const MAXIMUM_SPEED_METRES_PER_SECOND: f64 = 30.0;

/// How far a turning key turns the wind, in degrees: sixteen points of the compass.
pub const TURN_DEGREES: f64 = 22.5;

/// The upper edge of each Beaufort force from 0 to 7, in m/s at 10 m: the WMO table's, the same in
/// the Met Office's and in the US National Weather Service's. Force 8 is everything above the last.
const FORCE_UPPER_EDGES: [f64; 8] = [0.2, 1.5, 3.3, 5.4, 7.9, 10.7, 13.8, 17.1];

/// The middle speed of each force from 0 to 8, in m/s, which is the speed a key steps to. Force 0
/// is a calm, the sea a mirror, and its middle is a calm. Force 8 runs from 17.2 to 20.7.
const FORCE_MIDDLES: [f64; 9] = [0.0, 0.9, 2.45, 4.45, 6.65, 9.35, 12.25, 15.45, 18.95];

/// What a key does to the wind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindStep {
    /// To the middle speed of the next Beaufort force up.
    Stronger,
    /// To the middle speed of the next Beaufort force down.
    Weaker,
    /// The direction it comes from turns clockwise by `TURN_DEGREES`.
    Clockwise,
    Anticlockwise,
}

/// A wind: how fast and where from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wind {
    speed: f64,
    from_degrees: f64,
}

impl Default for Wind {
    fn default() -> Wind {
        Wind {
            speed: DEFAULT_SPEED_METRES_PER_SECOND,
            from_degrees: DEFAULT_FROM_DEGREES,
        }
    }
}

impl Wind {
    /// A wind of `speed` m/s from `from_degrees` of the compass (clockwise from north, so 270 is a wind
    /// from the west). Any direction is turned into 0 to 360.
    pub fn new(speed: f64, from_degrees: f64) -> Result<Wind, String> {
        if !speed.is_finite() || !(0.0..=MAXIMUM_SPEED_METRES_PER_SECOND).contains(&speed) {
            return Err(format!(
                "a wind speed is from 0 to {MAXIMUM_SPEED_METRES_PER_SECOND} m/s, not {speed}"
            ));
        }
        if !from_degrees.is_finite() {
            return Err(format!("a wind direction is degrees, not {from_degrees}"));
        }
        Ok(Wind {
            speed,
            from_degrees: from_degrees.rem_euclid(360.0),
        })
    }

    /// Speed in m/s at 10 m.
    pub fn speed(self) -> f64 {
        self.speed
    }

    /// The compass direction the wind comes from, from 0 up to 360.
    pub fn bearing_degrees(self) -> f64 {
        self.from_degrees
    }

    /// The words the shaders are given: the speed in m/s, the way the wind goes, east and north, and how far its
    /// air has gone in metres (`Travel`).
    pub fn words(self, travelled: f32) -> [f32; 4] {
        let [east, north] = self.towards();
        [self.speed() as f32, east as f32, north as f32, travelled]
    }

    /// The direction the wind goes in, east and north components of a unit vector.
    pub fn towards(self) -> [f64; 2] {
        crate::waves::towards(self.from_degrees)
    }

    /// The Beaufort force of the speed, 0 to 8, where 8 is 17.2 m/s and more.
    pub fn force(self) -> usize {
        FORCE_UPPER_EDGES
            .iter()
            .filter(|edge| self.speed > **edge)
            .count()
    }

    /// The wind a key makes of this one.
    pub fn stepped(self, step: WindStep) -> Wind {
        let force = self.force();
        match step {
            WindStep::Stronger => Wind {
                speed: FORCE_MIDDLES[(force + 1).min(FORCE_MIDDLES.len() - 1)],
                ..self
            },
            // from the middle of a force the next one down, and from a speed above the middle of its
            // force that force's own middle is nearer, but a key is to change the wind
            WindStep::Weaker => Wind {
                speed: FORCE_MIDDLES[force.saturating_sub(1)],
                ..self
            },
            WindStep::Clockwise => Wind {
                from_degrees: (self.from_degrees + TURN_DEGREES).rem_euclid(360.0),
                ..self
            },
            WindStep::Anticlockwise => Wind {
                from_degrees: (self.from_degrees - TURN_DEGREES).rem_euclid(360.0),
                ..self
            },
        }
    }

    /// The name of the point of the compass nearest the direction the wind comes from.
    pub fn compass_point(self) -> &'static str {
        const POINTS: [&str; 16] = [
            "N", "NNE", "NE", "ENE", "E", "ESE", "SE", "SSE", "S", "SSW", "SW", "WSW", "W", "WNW",
            "NW", "NNW",
        ];
        POINTS[((self.from_degrees / TURN_DEGREES).round() as usize) % 16]
    }

    /// `--wind <speed>,<from degrees>`.
    pub fn parse(text: &str) -> Result<Wind, String> {
        let wrong =
            || format!("--wind wants <speed in m/s>,<from degrees>, as 8,225, not `{text}`");
        let (speed, from) = text.split_once(',').ok_or_else(wrong)?;
        let speed = speed.trim().parse::<f64>().map_err(|_| wrong())?;
        let from = from.trim().parse::<f64>().map_err(|_| wrong())?;
        Wind::new(speed, from)
    }
}

impl fmt::Display for Wind {
    /// As the window's title shows it.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "wind {:.1} m/s (Bft {}{}) from {} ({:.0} degrees)",
            self.speed,
            self.force(),
            if self.speed > FORCE_UPPER_EDGES[FORCE_UPPER_EDGES.len() - 1] {
                "+"
            } else {
                ""
            },
            self.compass_point(),
            self.from_degrees
        )
    }
}

/// How far the air has gone over the map, in metres: the wind's speed added up over the world's time, which is
/// what the gusts on land are carried by. A speed times the time would move every gust somewhere else when the
/// speed changes; this only goes on from where it is, faster or slower.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Travel {
    /// The metres gone at `since_seconds`, when the wind last changed.
    metres: f64,
    since_seconds: f64,
}

impl Travel {
    /// The metres gone by `seconds` of the world's time, with `wind` blowing since it last changed.
    pub fn metres(self, wind: Wind, seconds: f64) -> f64 {
        self.metres + wind.speed() * (seconds - self.since_seconds)
    }

    /// The travel when the wind `before` gives way to another at `seconds`.
    pub fn changed(self, before: Wind, seconds: f64) -> Travel {
        Travel {
            metres: self.metres(before, seconds),
            since_seconds: seconds,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_map_starts_with_a_light_breeze_from_the_south_west() {
        let wind = Wind::default();
        assert_eq!((wind.speed(), wind.bearing_degrees()), (4.0, 225.0));
        assert_eq!(wind.force(), 3);
        assert_eq!(wind.compass_point(), "SW");
        // it blows to the north east
        let [east, north] = wind.towards();
        assert!((east - 0.5f64.sqrt()).abs() < 1e-12 && (north - 0.5f64.sqrt()).abs() < 1e-12);
    }

    #[test]
    fn the_beaufort_force_of_a_speed_is_the_wmo_tables() {
        let force = |speed| Wind::new(speed, 0.0).unwrap().force();
        assert_eq!(force(0.0), 0);
        assert_eq!(force(0.2), 0);
        assert_eq!(force(0.3), 1);
        assert_eq!(force(1.5), 1);
        assert_eq!(force(1.6), 2);
        assert_eq!(force(4.0), 3);
        assert_eq!(force(5.5), 4);
        assert_eq!(force(8.0), 5);
        assert_eq!(force(12.0), 6);
        assert_eq!(force(17.0), 7);
        assert_eq!(force(17.2), 8);
        assert_eq!(force(30.0), 8);
    }

    #[test]
    fn every_middle_speed_is_inside_its_own_force() {
        for (force, middle) in FORCE_MIDDLES.iter().enumerate() {
            let wind = Wind::new(*middle, 0.0).unwrap();
            assert_eq!(wind.force(), force, "{middle} m/s");
        }
    }

    #[test]
    fn the_stronger_key_walks_up_the_beaufort_scale_to_force_8_and_stops() {
        let mut wind = Wind::default();
        let mut speeds = vec![];
        for _ in 0..8 {
            wind = wind.stepped(WindStep::Stronger);
            speeds.push(wind.speed());
        }
        // from 4 m/s (force 3) the first step is the middle of force 4
        assert_eq!(
            speeds,
            [6.65, 9.35, 12.25, 15.45, 18.95, 18.95, 18.95, 18.95]
        );
        assert_eq!(
            wind.bearing_degrees(),
            225.0,
            "the direction is not touched"
        );
    }

    #[test]
    fn the_weaker_key_walks_down_to_a_calm_and_stops() {
        let mut wind = Wind::default();
        let mut speeds = vec![];
        for _ in 0..5 {
            wind = wind.stepped(WindStep::Weaker);
            speeds.push(wind.speed());
        }
        assert_eq!(speeds, [2.45, 0.9, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn the_turning_keys_go_round_the_compass_in_22_and_a_half_degrees() {
        let wind = Wind::default();
        assert_eq!(
            wind.stepped(WindStep::Clockwise).bearing_degrees(),
            247.5,
            "WSW"
        );
        assert_eq!(
            wind.stepped(WindStep::Anticlockwise).bearing_degrees(),
            202.5
        );
        let mut turned = Wind::new(4.0, 0.0).unwrap();
        turned = turned.stepped(WindStep::Anticlockwise);
        assert_eq!(turned.bearing_degrees(), 337.5, "past north it wraps");
        let mut round = Wind::default();
        for _ in 0..16 {
            round = round.stepped(WindStep::Clockwise);
        }
        assert_eq!(round, Wind::default(), "sixteen steps are a full turn");
    }

    #[test]
    fn a_wind_is_checked_and_its_direction_is_made_a_compass_one() {
        assert!(Wind::new(-1.0, 0.0).is_err());
        assert!(Wind::new(31.0, 0.0).is_err());
        assert!(Wind::new(f64::NAN, 0.0).is_err());
        assert!(Wind::new(4.0, f64::INFINITY).is_err());
        assert_eq!(Wind::new(4.0, -90.0).unwrap().bearing_degrees(), 270.0);
        assert_eq!(Wind::new(4.0, 720.0).unwrap().bearing_degrees(), 0.0);
    }

    #[test]
    fn the_command_line_form_is_speed_comma_direction() {
        assert_eq!(Wind::parse("8,90").unwrap(), Wind::new(8.0, 90.0).unwrap());
        assert_eq!(
            Wind::parse(" 12.5 , 292.5 ").unwrap(),
            Wind::new(12.5, 292.5).unwrap()
        );
        for wrong in ["8", "8,", ",90", "fast,90", "8,east", "99,90", "-1,0"] {
            assert!(Wind::parse(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn a_changed_wind_carries_the_air_on_from_where_it_is() {
        let breeze = Wind::default();
        let fresh = Wind::new(10.0, 225.0).unwrap();
        let travel = Travel::default();
        // a wind that has always blown: speed times time
        assert_eq!(travel.metres(breeze, 30.0), 120.0);
        let changed = travel.changed(breeze, 30.0);
        // nothing moves at the change, and then the air goes at the new speed
        assert_eq!(changed.metres(fresh, 30.0), 120.0);
        assert_eq!(changed.metres(fresh, 32.0), 140.0);
    }

    #[test]
    fn the_title_says_the_wind_in_words() {
        assert_eq!(
            Wind::default().to_string(),
            "wind 4.0 m/s (Bft 3) from SW (225 degrees)"
        );
        assert_eq!(
            Wind::new(18.0, 270.0).unwrap().to_string(),
            "wind 18.0 m/s (Bft 8+) from W (270 degrees)"
        );
    }
}
