//! Where a bird sits and when it flies on: decided ahead, like its takes.
//!
//! A bird that perches holds the spots of the features it perches on. It
//! stays on one for a while, then flies to another and sings there. Which
//! spot and when come from a generator of their own, so a bird that does not
//! perch decides exactly what it decided before, and the same seed flies the
//! same flights.
//!
//! The rules, each a value a test holds it to:
//!
//! - **Stay.** From landing, a time drawn from `stay`.
//! - **Take-off.** When the stay is over it waits until the utterance it is in
//!   has ended, then a pause of 0.5 to 2 s, then flies.
//! - **Where.** A spot of another feature, each weighted 1 / its distance, so
//!   nearer ones are likelier; or, with about a quarter of the chance, another
//!   spot of the same feature. Never the spot it sits on.
//! - **How.** Along an arc ([`FlightPath`]) at `speed`, so the flight lasts
//!   the arc's length divided by the speed.
//! - **Quiet in the air.** The next utterance starts after landing plus a
//!   settle of 0.5 to 1.5 s, never during a flight.

use atrium_core::flight::FlightPath;
use atrium_core::types::Vec3;

/// How long a bird waits between the end of its utterance (or of its stay)
/// and taking off, fewest and most (s).
const TAKE_OFF_PAUSE_SECONDS: (f32, f32) = (0.5, 2.0);

/// How long after landing before it sings again, fewest and most (s).
const SETTLE_SECONDS: (f32, f32) = (0.5, 1.5);

/// The chance, of all its flights, that a bird hops to another spot of the
/// feature it is on when a spot of another feature is also open to it.
const SAME_FEATURE_CHANCE: f32 = 0.25;

/// The shortest and longest a stay may be asked to be (s); the shortest is
/// longer than a settle, so a bird sings at least a little between flights.
pub const STAY_LIMITS_SECONDS: (f32, f32) = (2.0, 3600.0);

/// The slowest and fastest a bird may be asked to fly (m/s).
pub const SPEED_LIMITS: (f32, f32) = (0.5, 30.0);

/// One spot to sit on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// Which of the features the bird perches on it belongs to, counted in
    /// the order the bird names them.
    pub feature: usize,
    /// Where it is, in the world.
    pub position: Vec3,
}

/// What a plan needs to know to let a bird hop between perches.
#[derive(Clone, Debug, PartialEq)]
pub struct Perching {
    /// Every spot of every feature it perches on.
    pub spots: Vec<Spot>,
    /// The spot it sits on at the start.
    pub start: usize,
    /// Shortest and longest stay on one perch (s), from landing.
    pub stay_seconds: (f32, f32),
    /// How fast it flies (m/s, along its path).
    pub speed: f32,
}

/// A flight decided for one voice, in seconds on the session's clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlannedFlight {
    /// From spot to spot.
    pub path: FlightPath,
    /// When it takes off (s).
    pub at: f64,
    /// How long it lasts (s): the arc's length over the speed. 0 puts the
    /// bird on its spot at once.
    pub seconds: f64,
    /// How far into the flight it starts (s): more than 0 only for a scene
    /// moved into the middle of one.
    pub skip: f64,
}

impl PlannedFlight {
    /// The bird put on `position` at `at` without a flight: how a scene
    /// moved to another moment sets a bird down where it then is.
    pub(super) fn set_down(position: Vec3, at: f64) -> Self {
        Self {
            path: FlightPath {
                from: position,
                to: position,
            },
            at,
            seconds: 0.0,
            skip: 0.0,
        }
    }

    /// When it has landed (s).
    pub fn lands_at(&self) -> f64 {
        self.at + self.seconds
    }
}

/// Where a perching voice sits, and when it will leave.
#[derive(Clone, Debug)]
pub(super) struct Perched {
    perching: Perching,
    /// The generator all its flights come from.
    random: u64,
    /// The spot it sits on, or flies to, as decided so far.
    at: usize,
    /// When its stay on that spot is over (s).
    stay_until: f64,
    /// When it takes off, once decided (s).
    leaves_at: Option<f64>,
}

impl Perched {
    /// A bird on its start spot from `from` (s), whose choices follow from
    /// `seed` alone.
    pub(super) fn new(perching: Perching, seed: u64, from: f64) -> Self {
        let mut random = (seed ^ 0xA076_1D64_78BD_642F).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let stay = between(&mut random, perching.stay_seconds);
        Self {
            at: perching.start,
            perching,
            random,
            stay_until: from + stay as f64,
            leaves_at: None,
        }
    }

    /// Where it sits on the spot it started on.
    pub(super) fn start_position(&self) -> Vec3 {
        self.perching.spots[self.perching.start].position
    }

    /// When it takes off, if it will before it next utters at `next_at`,
    /// which `last_end` is the end of the last utterance before.
    ///
    /// It is decided once its stay is over and the next utterance has not
    /// come first, and kept until it flies.
    pub(super) fn leaves_at(&mut self, next_at: f64, last_end: f64) -> Option<f64> {
        if self.perching.spots.len() < 2 {
            return None;
        }
        if self.leaves_at.is_none() && next_at >= self.stay_until {
            let pause = between(&mut self.random, TAKE_OFF_PAUSE_SECONDS);
            self.leaves_at = Some(self.stay_until.max(last_end) + pause as f64);
        }
        self.leaves_at
    }

    /// Fly: choose where, work out how long it takes, and say when it can
    /// sing again. Only after [`Self::leaves_at`] gave a moment.
    pub(super) fn fly(&mut self) -> (PlannedFlight, f64) {
        let leaves_at = self
            .leaves_at
            .take()
            .expect("it flies only once its take-off is decided");
        let to = self.choose_target();
        let path = FlightPath {
            from: self.perching.spots[self.at].position,
            to: self.perching.spots[to].position,
        };
        let seconds = (path.length() / self.perching.speed) as f64;
        let lands_at = leaves_at + seconds;
        let settle = between(&mut self.random, SETTLE_SECONDS);
        let stay = between(&mut self.random, self.perching.stay_seconds);
        self.at = to;
        self.stay_until = lands_at + stay as f64;
        (
            PlannedFlight {
                path,
                at: leaves_at,
                seconds,
                skip: 0.0,
            },
            lands_at + settle as f64,
        )
    }

    /// A spot other than the one it sits on: of another feature with the
    /// weight 1 / distance of each, or with about a quarter of the chance of
    /// the same feature, weighted the same way.
    fn choose_target(&mut self) -> usize {
        let here = self.perching.spots[self.at];
        let weight = |spot: &Spot| 1.0 / here.position.distance_to(spot.position).max(1.0);
        let candidates = |same_feature: bool| -> Vec<(usize, f32)> {
            self.perching
                .spots
                .iter()
                .enumerate()
                .filter(|(index, spot)| {
                    *index != self.at && (spot.feature == here.feature) == same_feature
                })
                .map(|(index, spot)| (index, weight(spot)))
                .collect()
        };
        let (same, other) = (candidates(true), candidates(false));
        let pool = match (same.is_empty(), other.is_empty()) {
            (false, false) if unit_random(&mut self.random) < SAME_FEATURE_CHANCE => same,
            (false, false) => other,
            (true, _) => other,
            (false, true) => same,
        };
        let total: f32 = pool.iter().map(|(_, weight)| weight).sum();
        let mut pick = unit_random(&mut self.random) * total;
        for (index, weight) in &pool {
            pick -= weight;
            if pick < 0.0 {
                return *index;
            }
        }
        pool.last()
            .expect("a perching bird has another spot to fly to")
            .0
    }
}

/// A number from `range`, from the generator `state`.
fn between(state: &mut u64, range: (f32, f32)) -> f32 {
    range.0 + unit_random(state) * (range.1 - range.0).max(0.0)
}

/// A number from 0 up to, not including, 1, from the generator `state`.
fn unit_random(state: &mut u64) -> f32 {
    // xorshift64*, as the voice's own generator.
    *state ^= *state >> 12;
    *state ^= *state << 25;
    *state ^= *state >> 27;
    let bits = state.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40;
    bits as f32 / (1u64 << 24) as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::voice::VoicePlan;
    use crate::plan::{
        Condition, Due, Follow, Plan, Planned, Rests, Rhythm, Story, TakeRhythm, Weather,
    };

    fn spot(feature: usize, x: f32, y: f32, z: f32) -> Spot {
        Spot {
            feature,
            position: Vec3::new(x, y, z),
        }
    }

    /// Two trees 40 m apart, two spots on the first and one on a hedge 10 m
    /// from it.
    fn garden() -> Vec<Spot> {
        vec![
            spot(0, 0.0, 0.0, 8.0),
            spot(0, 2.0, 1.0, 9.0),
            spot(1, 40.0, 0.0, 8.0),
            spot(2, -10.0, 0.0, 2.0),
        ]
    }

    fn perching(spots: Vec<Spot>, stay_seconds: (f32, f32)) -> Perching {
        Perching {
            spots,
            start: 0,
            stay_seconds,
            speed: 8.0,
        }
    }

    fn song(perching: Option<Perching>) -> Rhythm {
        Rhythm {
            takes: (0..3)
                .map(|index| TakeRhythm {
                    seconds: 1.0 + index as f32 * 0.25,
                    chance: 1.0,
                })
                .collect(),
            rests: Rests {
                pitch_variation_cents: 20.0,
                level_variation_db: 2.0,
                ..Rests::plain(2.0, 6.0)
            },
            perching,
        }
    }

    /// What a plan hands over for one voice from 0 to `seconds`, a second at
    /// a time, as the planner does: its utterances and its flights.
    fn session(
        rhythm: Rhythm,
        follows: Vec<Follow>,
        weather: Option<Weather>,
        seed: u64,
        seconds: u32,
    ) -> (Vec<Planned>, Vec<PlannedFlight>) {
        let mut plan = Plan::new(seed);
        if weather.is_some() {
            plan.set_weather(weather);
        }
        plan.add_voice(0, "blackbird", Some(rhythm), follows, 0.0);
        let (mut utterances, mut flights) = (Vec::new(), Vec::new());
        for second in 1..=seconds {
            for due in plan.take_due(second as f64) {
                match due {
                    Due::Utter(_, planned) => utterances.push(planned),
                    Due::Fly(_, flight) => flights.push(flight),
                    _ => {}
                }
            }
        }
        (utterances, flights)
    }

    const HOUR: u32 = 3600;

    /// A 20 m hop at 8 m/s: the straight line takes 2.5 s, the arc a little
    /// more (it rises 2 m over the 20), so the flight lasts the arc's
    /// length over the speed.
    #[test]
    fn a_twenty_metre_hop_lasts_the_arcs_length_over_the_speed() {
        let two = perching(
            vec![spot(0, 0.0, 0.0, 5.0), spot(1, 20.0, 0.0, 5.0)],
            (5.0, 10.0),
        );
        let (_, flights) = session(song(Some(two)), Vec::new(), None, 4, 600);
        assert!(flights.len() > 20);
        for flight in &flights {
            assert!((flight.path.from.distance_to(flight.path.to) - 20.0).abs() < 1e-4);
            assert!(
                (flight.seconds - flight.path.length() as f64 / 8.0).abs() < 1e-5,
                "the arc's length over the speed"
            );
            assert!(
                (2.5..2.6).contains(&flight.seconds),
                "2.5 s straight, a little more along the arc: {}",
                flight.seconds
            );
        }
    }

    /// The point of the plan: over an hour, no utterance begins or ends in a
    /// flight, none begins before the bird has settled (at least 0.5 s after
    /// landing), and it never takes off before the utterance it is in has
    /// ended and a pause of at least 0.5 s.
    #[test]
    fn it_never_utters_during_a_flight() {
        let (utterances, flights) = session(
            song(Some(perching(garden(), (5.0, 15.0)))),
            Vec::new(),
            None,
            11,
            HOUR,
        );
        assert!(utterances.len() > 400, "{} utterances", utterances.len());
        assert!(flights.len() > 150, "{} flights", flights.len());
        for flight in &flights {
            for utterance in &utterances {
                let (starts, ends) = (utterance.at, utterance.at + utterance.seconds);
                assert!(
                    ends <= flight.at || starts >= flight.lands_at(),
                    "utterance {starts:.2}–{ends:.2} meets flight {:.2}–{:.2}",
                    flight.at,
                    flight.lands_at()
                );
                if starts >= flight.lands_at() && starts < flight.lands_at() + 0.5 {
                    panic!("sings {:.2} s after landing", starts - flight.lands_at());
                }
                if ends <= flight.at && ends > flight.at - 0.5 {
                    panic!("takes off {:.2} s after singing", flight.at - ends);
                }
            }
        }
    }

    /// Each stay lasts at least the shortest stay from landing, and no
    /// longer than the longest plus what waiting out an utterance and the
    /// take-off pause add (the longest take, then 2 s).
    #[test]
    fn it_stays_within_its_stay() {
        let (_, flights) = session(
            song(Some(perching(garden(), (20.0, 60.0)))),
            Vec::new(),
            None,
            5,
            HOUR,
        );
        assert!(flights.len() > 40);
        let mut landed = 0.0;
        for flight in &flights {
            let stayed = flight.at - landed;
            assert!(stayed >= 20.0, "stayed {stayed:.1} s");
            assert!(
                stayed <= 60.0 + 1.5 * 1.02 + 2.0 + 1e-6,
                "stayed {stayed:.1} s"
            );
            landed = flight.lands_at();
        }
    }

    /// It never flies to the spot it is on; each flight starts where the
    /// last landed, and the first from its start spot.
    #[test]
    fn it_never_flies_to_the_spot_it_is_on() {
        let spots = garden();
        let (_, flights) = session(
            song(Some(perching(spots.clone(), (3.0, 8.0)))),
            Vec::new(),
            None,
            23,
            HOUR,
        );
        assert!(flights.len() > 200);
        let mut at = spots[0].position;
        for flight in &flights {
            assert_eq!(flight.path.from, at, "it leaves where it landed");
            assert_ne!(flight.path.to, flight.path.from);
            assert!(spots.iter().any(|spot| spot.position == flight.path.to));
            at = flight.path.to;
        }
    }

    /// Nearer spots are likelier (weight 1 / distance), and a spot of the
    /// same feature has about a quarter of the chance in all: from the
    /// first tree's first spot, the hedge 10 m off and the other tree 40 m
    /// off share three quarters as 1/10 to 1/40, so 60 % and 15 %.
    #[test]
    fn it_prefers_a_nearer_feature_and_sometimes_hops_within_one() {
        let spots = garden();
        let (mut same, mut hedge, mut far) = (0, 0, 0);
        let seeds = 3000;
        for seed in 0..seeds {
            let mut perched = Perched::new(perching(spots.clone(), (5.0, 10.0)), seed, 0.0);
            perched.leaves_at(1.0e9, 0.0);
            let (flight, _) = perched.fly();
            match flight.path.to {
                to if to == spots[1].position => same += 1,
                to if to == spots[3].position => hedge += 1,
                to if to == spots[2].position => far += 1,
                _ => unreachable!("a spot of the garden"),
            }
        }
        let share = |count: i32| count as f64 / seeds as f64;
        assert!(
            (share(same) - 0.25).abs() < 0.03,
            "same feature {}",
            share(same)
        );
        assert!(
            (share(hedge) - 0.60).abs() < 0.04,
            "near feature {}",
            share(hedge)
        );
        assert!(
            (share(far) - 0.15).abs() < 0.03,
            "far feature {}",
            share(far)
        );
    }

    /// The same seed flies the same flights; another seed flies others.
    #[test]
    fn a_seed_decides_every_flight() {
        let fly = |seed| {
            session(
                song(Some(perching(garden(), (5.0, 15.0)))),
                Vec::new(),
                None,
                seed,
                600,
            )
        };
        assert_eq!(fly(8), fly(8));
        assert_ne!(fly(8).1, fly(9).1);
    }

    /// Moved to any moment, the bird is where the plan says it is then:
    /// in the air partway along the flight under way, or set down on the
    /// spot it landed on, and the flights after are those it would have
    /// flown.
    #[test]
    fn a_restarted_plan_replays_the_flights() {
        let rhythm = || song(Some(perching(garden(), (5.0, 15.0))));
        let (_, flights) = session(rhythm(), Vec::new(), None, 31, 900);
        let flight = flights[20];
        let in_the_air = flight.at + flight.seconds / 2.0;
        let on_the_ground = flight.lands_at() + 1.0;

        for (moment, in_flight) in [(in_the_air, true), (on_the_ground, false)] {
            let mut plan = Plan::new(31);
            plan.add_voice(0, "blackbird", Some(rhythm()), Vec::new(), 0.0);
            plan.take_due(100.0);
            plan.seek(moment);
            let due = plan.take_due(moment + 300.0);
            assert_eq!(due[0], Due::Cancel(0), "first, forget the old moment");
            let Due::Fly(0, resumed) = due[1] else {
                panic!("then where the bird is: {:?}", due[1])
            };
            assert_eq!(resumed.at, moment);
            if in_flight {
                assert_eq!(resumed.path, flight.path);
                assert!((resumed.skip - flight.seconds / 2.0).abs() < 1e-9);
                assert_eq!(resumed.seconds, flight.seconds);
            } else {
                assert_eq!(resumed.path.to, flight.path.to, "on the spot it landed on");
                assert_eq!(resumed.seconds, 0.0, "set down at once");
            }
            let after: Vec<PlannedFlight> = due[2..]
                .iter()
                .filter_map(|due| match due {
                    Due::Fly(_, flight) => Some(*flight),
                    _ => None,
                })
                .collect();
            let expected: Vec<PlannedFlight> = flights
                .iter()
                .filter(|flight| flight.at >= moment && flight.at < moment + 300.0)
                .copied()
                .collect();
            assert_eq!(after, expected);
        }
    }

    /// Perching changes where it sings, not what: the same bird without
    /// perches, from the same seed, makes the same choices, and one given
    /// perches draws its takes, levels and pitches from the same stream.
    #[test]
    fn a_sound_without_perches_decides_exactly_what_it_decided_before() {
        let decide = |perching: Option<Perching>| {
            let mut voice = VoicePlan::new(song(perching), 77, 0.0);
            (0..200).map(|_| voice.next()).collect::<Vec<_>>()
        };
        assert_eq!(
            decide(None),
            decide(Some(perching(garden(), (5.0, 15.0)))),
            "the perching generator is its own"
        );

        // And through the plan: the takes, levels and pitches a perching bird
        // sings are the first of those the same bird sings standing still.
        let choices = |utterances: &[Planned]| {
            utterances
                .iter()
                .map(|planned| (planned.take, planned.gain, planned.rate))
                .collect::<Vec<_>>()
        };
        let (still, _) = session(song(None), Vec::new(), None, 3, 600);
        let (hopping, flights) = session(
            song(Some(perching(garden(), (5.0, 15.0)))),
            Vec::new(),
            None,
            3,
            600,
        );
        assert!(!flights.is_empty());
        let (still, hopping) = (choices(&still), choices(&hopping));
        assert!(hopping.len() > 50);
        assert_eq!(hopping[..], still[..hopping.len()]);
    }

    /// A bird that is silent because of rain still stays and flies by its
    /// own rule: the conditions damp its song, not its flights.
    #[test]
    fn a_bird_silenced_by_rain_still_hops() {
        let mut bands = [(0.0, 0.0); 4];
        bands[Condition::Rain as usize] = (1.0, 1.0);
        bands[Condition::Daylight as usize] = (1.0, 1.0);
        let weather = Weather::new(Story::Held, bands, 1);
        let rain = vec![Follow::named("rain", "activity", 1.0, 0.0, true, false).expect("rain")];
        let (utterances, flights) = session(
            song(Some(perching(garden(), (20.0, 60.0)))),
            rain,
            Some(weather),
            6,
            HOUR,
        );
        assert!(utterances.is_empty(), "it sang in a downpour");
        assert!(flights.len() > 40, "{} flights in the rain", flights.len());
    }
}
