//! The weather of a world as time goes on: its moment, what a hand holds, and the ground a changed rain found.

use super::{weather_at, wetting, Moment, Pins, Quantity, Weather};

/// Closer than this the ground's wetness is what the model says it is.
const THE_SAME_WETNESS: f64 = 0.005;

#[derive(Debug, Clone, PartialEq)]
pub struct Running {
    moment: Moment,
    pins: Pins,
    /// How wet the ground is where a hand changed the rain over it: it goes on from what it was, until it is what
    /// the weather would have made it.
    ground: Option<f64>,
    now: Weather,
}

impl Running {
    /// The weather from `moment` on, with what `pins` holds held.
    pub fn from(moment: Moment, pins: Pins) -> Running {
        Running {
            moment,
            pins,
            ground: None,
            now: weather_at(moment, &pins),
        }
    }

    /// The weather a picture or a headless world asks for: that of the time `at` with `pins` held, or without one
    /// the plain day of the world of `seed`, which stands still but for what a hand changes.
    pub fn asked_for(seed: u64, at: Option<Moment>, pins: &Pins) -> Running {
        match at {
            Some(moment) => Running::from(moment, *pins),
            None => Running::from(Moment::start_of(seed), Pins::plain().under(pins)),
        }
    }

    pub fn now(&self) -> &Weather {
        &self.now
    }

    pub fn moment(&self) -> Moment {
        self.moment
    }

    pub fn pins(&self) -> &Pins {
        &self.pins
    }

    /// Another time, set and not lived through: the ground is as that time has it.
    pub fn set_moment(&mut self, moment: Moment) {
        if moment != self.moment {
            self.moment = moment;
            self.ground = None;
            self.work_out();
        }
    }

    /// `hours` of the day go by.
    pub fn pass(&mut self, hours: f64) {
        self.moment = self.moment.later(hours);
        self.work_out();
        self.ground_after(hours);
    }

    /// `hours` go by for the ground alone, while the day stands still: under a rain that a hand started it
    /// goes on getting wet, and it dries when a hand stopped one.
    pub fn ground_after(&mut self, hours: f64) {
        let Some(wetness) = self.ground else {
            return;
        };
        let wetness = wetting::after(wetness, self.now.rain(), hours);
        let own = weather_at(self.moment, &self.pins).wetness();
        self.ground = ((wetness - own).abs() > THE_SAME_WETNESS).then_some(wetness);
        self.now.set(Quantity::Wetness, self.ground.unwrap_or(own));
    }

    /// Holds what `pins` holds besides what is held already. With `keeps_ground` the land is as wet as it was,
    /// and gets wet or dries from there; without, it is at once what this weather makes of it.
    pub fn pin(&mut self, pins: &Pins, keeps_ground: bool) {
        self.change(self.pins.under(pins), keeps_ground);
    }

    /// Lets go of `quantities`, which follow the model again. The ground goes on from what it was if
    /// `keeps_ground`.
    pub fn release(&mut self, quantities: &[Quantity], keeps_ground: bool) {
        let mut pins = self.pins;
        pins.release(quantities);
        self.change(pins, keeps_ground);
    }

    fn change(&mut self, pins: Pins, keeps_ground: bool) {
        let was = self.now.wetness();
        self.pins = pins;
        self.ground = (keeps_ground && pins.get(Quantity::Wetness).is_none()).then_some(was);
        self.work_out();
        self.ground_after(0.0);
    }

    fn work_out(&mut self) {
        self.now = weather_at(self.moment, &self.pins);
        if let Some(wetness) = self.ground {
            self.now.set(Quantity::Wetness, wetness);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOON: Moment = Moment {
        seed: 1,
        day: 0,
        hour: 12.0,
    };

    #[test]
    fn a_pin_stays_as_time_goes_and_the_rest_goes_on_until_it_is_released() {
        let mut free = Running::from(NOON, Pins::default());
        let mut held = free.clone();
        held.pin(&Pins::parse("cloud_cover=0.9").unwrap(), true);
        for _ in 0..100 {
            held.pass(0.7);
            free.pass(0.7);
            assert_eq!(held.now().cover(), 0.9);
            assert_eq!(held.now().wind(), free.now().wind());
            assert_eq!(held.now().temperature(), free.now().temperature());
        }
        held.release(&Quantity::ALL, false);
        assert_eq!(held, free);
    }

    #[test]
    fn the_ground_goes_on_from_what_it_was_under_a_rain_a_hand_started_and_stopped() {
        let mut world = Running::from(NOON, Pins::plain());
        world.pin(&Pins::parse("rain=30").unwrap(), true);
        assert_eq!(world.now().wetness(), 0.0);
        world.ground_after(0.03);
        assert!(world.now().wetness() > 0.8);
        world.pin(&Pins::parse("rain=0").unwrap(), true);
        let wet = world.now().wetness();
        world.pass(1.0);
        assert!((world.now().wetness() - (wet - 0.5)).abs() < 1e-9);
        world.ground_after(2.0);
        assert_eq!(world.now().wetness(), 0.0);
        // where it is not to be waited for, it is at once what the rain makes it
        world.pin(&Pins::parse("rain=30").unwrap(), false);
        assert_eq!(world.now().wetness(), 1.0);
    }

    #[test]
    fn the_plain_day_stands_still() {
        let mut world = Running::from(NOON, Pins::plain());
        for _ in 0..50 {
            assert_eq!(*world.now(), Weather::default());
            world.pass(1.3);
        }
    }
}
