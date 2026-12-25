//! The weather of a world as time goes on: its moment, what a hand holds, and the ground a changed rain found.

use super::lightning::{self, Struck};
use super::thunderstorm::Thunderstorm;
use super::{weather_at, wetting, Flash, Moment, Pins, Quantity, Weather, A_USUAL_MAP};
use crate::clouds;
use crate::geometry::MetreRect;
use crate::wet_ground::{History, Stretch};

/// How long before a moment the ground is worked out from, in hours, and in which steps: after a day of sun and wind
/// nothing is left of an older rain. In the last hour a shower's edge goes no more than some cells of the ground in a
/// step, so the land is wet up to the rain that is seen.
const PAST_HOURS: f64 = 24.0;
const PAST_STEP: f64 = 0.05;
const LAST_HOURS: f64 = 1.0;
const LAST_STEP: f64 = 0.004;
/// A rain that a hand holds has fallen for this long, on dry ground.
const HELD_RAIN_HOURS: f64 = 1.0;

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
    /// The lightning there has been (`strikes_until`).
    struck: Struck,
}

impl Running {
    /// The weather from `moment` on, with what `pins` holds held: over a map of the usual size until it is said over
    /// which (`set_over`).
    pub fn from(moment: Moment, pins: Pins) -> Running {
        Running {
            moment,
            pins,
            ground: None,
            now: weather_at(moment, &pins, A_USUAL_MAP),
            struck: Struck::default(),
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

    /// The ground of the map it is over.
    pub fn over(&self) -> MetreRect {
        self.now.over()
    }

    /// It is over the ground of this map from here on.
    pub fn set_over(&mut self, map: MetreRect) {
        if map != self.over() {
            self.work_out(map);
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

    /// Whether the ground has its own water, place by place (`wet_ground`): not where a hand holds how wet it is, nor
    /// on the plain day of a picture, whose steady rain wets everything alike.
    pub fn wets_the_ground(&self) -> bool {
        self.pins.get(Quantity::Wetness).is_none()
            && self
                .pins
                .get(Quantity::Showery)
                .is_none_or(|showery| showery > 0.0)
    }

    /// The weather of the hours before now, which made the ground what it is, for clouds that have drifted `drift` by
    /// now: they came here with the wind of each hour.
    pub fn past(&self, mut drift: [f32; 4]) -> History {
        let hours = if self.pins.get(Quantity::Rain).is_some() {
            HELD_RAIN_HOURS
        } else {
            PAST_HOURS
        };
        let mut past = Vec::new();
        let mut before = 0.0;
        while before < hours - 1.0e-6 {
            let step = if before < LAST_HOURS - 1.0e-6 {
                LAST_STEP
            } else {
                PAST_STEP
            };
            // the first days have no day before them: the time stands at the first midnight
            let moment = self.moment.later(-(before + 0.5 * step));
            before += step;
            let weather = weather_at(moment, &self.pins, self.over());
            let gone = clouds::carried_by(weather.wind()).map(|rate| (rate * step * 1800.0) as f32);
            let back = |drift: [f32; 4]| [0, 1, 2, 3].map(|part| drift[part] - gone[part]);
            drift = back(drift);
            past.push(Stretch::of(step, &weather, moment.hour, drift));
            drift = back(drift);
        }
        past.reverse();
        past
    }

    /// The world's own time is now `seconds` (`clock.rs`): the lightning of a thunderstorm goes by it, not by the day's
    /// clock.
    pub fn strikes_until(&mut self, seconds: f64) {
        let storm = Thunderstorm::of(&self.now);
        self.struck
            .follow(self.moment.seed, storm.as_ref(), seconds);
    }

    /// The flash of lightning that is alight, and how bright, 0 to 1.
    pub fn flash(&self) -> Option<(&Flash, f64)> {
        self.struck.alight()
    }

    /// The lightning of the `span` seconds after `seconds` as text, each flash with its thunder at `listener` (metres
    /// east and north), after those whose thunder is still on its way there.
    pub fn lightning(&self, seconds: f64, span: f64, listener: [f64; 2]) -> String {
        lightning::told(
            self.moment.seed,
            &self.now,
            &self.struck,
            seconds,
            span,
            listener,
        )
    }

    /// Another time, set and not lived through: the ground is as that time has it.
    pub fn set_moment(&mut self, moment: Moment) {
        if moment != self.moment {
            self.moment = moment;
            self.ground = None;
            self.struck.forget();
            self.work_out(self.over());
        }
    }

    /// `hours` of the day go by.
    pub fn pass(&mut self, hours: f64) {
        self.moment = self.moment.later(hours);
        self.work_out(self.over());
        self.ground_after(hours);
    }

    /// `hours` go by for the ground alone, while the day stands still: under a rain that a hand started it
    /// goes on getting wet, and it dries when a hand stopped one.
    pub fn ground_after(&mut self, hours: f64) {
        let Some(wetness) = self.ground else {
            return;
        };
        let wetness = wetting::after(wetness, self.now.rain(), hours);
        let own = weather_at(self.moment, &self.pins, self.over()).wetness();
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
        self.struck.forget();
        self.ground = (keeps_ground && pins.get(Quantity::Wetness).is_none()).then_some(was);
        self.work_out(self.over());
        self.ground_after(0.0);
    }

    fn work_out(&mut self, over: MetreRect) {
        self.now = weather_at(self.moment, &self.pins, over);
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
