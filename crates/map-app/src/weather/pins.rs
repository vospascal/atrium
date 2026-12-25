//! The values a hand holds: each stays what it was set to until it is let go, and the rest follows the model.

use std::fmt;

use super::{weather_at, Moment, Quantity, Weather, A_USUAL_MAP};
use crate::geometry::MetreRect;
use crate::wind::Wind;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Pins {
    held: [Option<f64>; Quantity::COUNT],
}

impl Pins {
    /// Every value of the plain day held but for what follows from the others: a world that stands still until
    /// a hand changes it, which is what a picture and a headless world are.
    pub fn plain() -> Pins {
        let mut pins = Pins::of(&Weather::default());
        pins.release(&Quantity::DERIVED);
        pins
    }

    /// Every value of `weather` held.
    pub fn of(weather: &Weather) -> Pins {
        Pins {
            held: Quantity::ALL.map(|quantity| Some(weather.value(quantity))),
        }
    }

    /// The weather of the plain day with these values held as they are: what a picture that is to stand still is of.
    pub fn still(&self) -> Weather {
        self.still_over(A_USUAL_MAP)
    }

    /// The same over the ground of a map.
    pub(super) fn still_over(&self, over: MetreRect) -> Weather {
        weather_at(Moment::start_of(0), &Pins::plain().under(self), over)
    }

    /// The same with `quantity` held at `value`, if it can be that.
    pub fn with(mut self, quantity: Quantity, value: f64) -> Result<Pins, String> {
        self.hold(quantity, quantity.checked(value)?);
        Ok(self)
    }

    pub(super) fn hold(&mut self, quantity: Quantity, value: f64) {
        self.held[quantity as usize] = Some(value);
    }

    /// The same with the wind held.
    pub fn with_wind(mut self, wind: Wind) -> Pins {
        self.hold(Quantity::WindSpeed, wind.speed());
        self.hold(Quantity::WindFrom, wind.bearing_degrees());
        self
    }

    /// The same with what `over` holds held as it says. A thunderstorm brings its own sky and rain, so one that `over`
    /// holds lets go of those held before it; and a sky or a rain held after a storm ends it.
    pub fn under(mut self, over: &Pins) -> Pins {
        let storm = |pins: &Pins| pins.get(Quantity::Thunder).filter(|held| *held > 0.0);
        let sky = [Quantity::CloudCover, Quantity::Rain];
        if storm(over).is_some() {
            self.release(&Quantity::A_STORM_BRINGS);
        } else if storm(&self).is_some() && sky.iter().any(|held| over.get(*held).is_some()) {
            self.hold(Quantity::Thunder, 0.0);
            self.release(&[Quantity::StormFront, Quantity::StormFrom]);
        }
        for (held, over) in self.held.iter_mut().zip(over.held) {
            *held = over.or(*held);
        }
        self
    }

    pub fn release(&mut self, quantities: &[Quantity]) {
        for quantity in quantities {
            self.held[*quantity as usize] = None;
        }
    }

    pub fn get(&self, quantity: Quantity) -> Option<f64> {
        self.held[quantity as usize]
    }

    /// What is held, and at what.
    pub fn held(&self) -> impl Iterator<Item = (Quantity, f64)> + '_ {
        Quantity::ALL
            .into_iter()
            .filter_map(|quantity| Some((quantity, self.get(quantity)?)))
    }

    pub fn is_empty(&self) -> bool {
        self.held().next().is_none()
    }

    /// `<cover>[,<rain in mm an hour>[,<wetness>]]`, as `0.4`, `1,3` or `0,0,0.8` (wet after rain): the cover and
    /// the rain are held (no rain if none is said), and the wetness if it is said.
    pub fn parse_sky(text: &str) -> Result<Pins, String> {
        let parts: Vec<&str> = text.split(',').collect();
        if parts.len() > 3 {
            return Err(format!("weather has at most three numbers, not `{text}`"));
        }
        let numbers = parts
            .iter()
            .map(|part| part.trim().parse::<f64>())
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| {
                format!("weather is <cloud cover>[,<rain mm an hour>[,<wetness>]], not `{text}`")
            })?;
        let pins = Pins::default()
            .with(Quantity::CloudCover, numbers[0])?
            .with(Quantity::Rain, numbers.get(1).copied().unwrap_or(0.0))?;
        match numbers.get(2) {
            Some(wetness) => pins.with(Quantity::Wetness, *wetness),
            None => Ok(pins),
        }
    }

    /// `<name>=<value>[,<name>=<value>...]`, as `temperature=9,humidity=1`.
    pub fn parse(text: &str) -> Result<Pins, String> {
        text.split(',').try_fold(Pins::default(), |pins, part| {
            let (name, value) = part
                .split_once('=')
                .ok_or_else(|| format!("a value is held as <name>=<number>, not `{part}`"))?;
            let quantity = Quantity::from_name(name.trim()).ok_or_else(|| {
                format!(
                    "`{}` is not a value of the weather ({})",
                    name.trim(),
                    Quantity::names()
                )
            })?;
            let value = value
                .trim()
                .parse()
                .map_err(|_| format!("{} is a number, not `{value}`", quantity.name()))?;
            pins.with(quantity, value)
        })
    }
}

impl fmt::Display for Pins {
    /// As `parse` reads it.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, (quantity, value)) in self.held().enumerate() {
            let comma = if index == 0 { "" } else { "," };
            write!(formatter, "{comma}{}={value}", quantity.name())?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_line_s_weather_holds_the_cover_and_the_rain() {
        let pins = Pins::parse_sky(" 1 , 2.5 ").unwrap();
        assert_eq!(pins.to_string(), "cloud_cover=1,rain=2.5");
        assert_eq!(
            Pins::parse_sky("0.5").unwrap().to_string(),
            "cloud_cover=0.5,rain=0"
        );
        let wet = Pins::parse_sky("0,0,0.8").unwrap();
        assert_eq!(wet.get(Quantity::Wetness), Some(0.8));
        for wrong in ["", "cloudy", "0.5,", "2", "0.5,wet", "0,1,2", "0,0,0,0"] {
            assert!(Pins::parse_sky(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn a_still_is_the_plain_day_but_for_what_is_held() {
        assert_eq!(Pins::default().still(), Weather::default());
        let rain = Pins::parse_sky("0.5,2").unwrap().still();
        assert_eq!(rain, Weather::of_sky(0.5, 2.0));
        assert_eq!(Pins::parse_sky("0,0,0.8").unwrap().still().wetness(), 0.8);
    }

    #[test]
    fn pins_are_read_by_name_and_written_as_they_are_read() {
        let text = "wind_from=350,temperature=9.5,humidity=1";
        let pins = Pins::parse(text).unwrap();
        assert_eq!(pins.to_string(), text);
        assert_eq!(
            Pins::parse("wind_from=-10")
                .unwrap()
                .get(Quantity::WindFrom),
            Some(350.0)
        );
        for wrong in ["", "rain", "rain=wet", "snow=1", "humidity=2", "rain=1,"] {
            assert!(Pins::parse(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn a_later_pin_goes_over_an_earlier_one_and_a_released_one_is_gone() {
        let first = Pins::parse("rain=1,dew=0.2").unwrap();
        let mut both = first.under(&Pins::parse("rain=5").unwrap());
        assert_eq!(both.to_string(), "rain=5,dew=0.2");
        both.release(&[Quantity::Rain]);
        assert_eq!(both.to_string(), "dew=0.2");
        both.release(&Quantity::ALL);
        assert!(both.is_empty());
    }
}
