//! Where a bird is at a time. A flight is a gull's visit to a place (`Visit`, here) or a course of legs
//! (`course.rs`: a buzzard's and a stork's thermal and glide, a crow's way across). A gull's visit: the bird comes into
//! sight circling over the place, to the left or to the right, soars there on still wings while the wind
//! carries it along as it does the air it circles in, then rolls level and flies straight on, flapping, and
//! goes out of sight. It does not come from anywhere or go anywhere: it fades in and it fades out (Pascal,
//! 2026-12-17: "the bird it self can fade in and out and pop up", "Like fly for 15 sec or so"), so each visit
//! has its own way round, heading to come on and heading to leave on. Pure: a function of the visit, the wind
//! and the time.
//!
//! The bird flies through the air and the air moves over the ground: it flies at its own speed through the air
//! the way its bill points, and the wind is added to where that takes it.

use std::f64::consts::TAU;

use super::course::Course;

/// The pull of the earth, in metres a second each second.
pub const GRAVITY: f64 = 9.81;

/// How long a bird takes to roll out of its circle and begin to flap, in seconds (by eye: shorter and the
/// wings jump, longer and it circles flapping for a quarter of a turn).
const CHANGE: f64 = 0.8;

/// How long a bird takes to come into sight and to go out of it, in seconds (by eye).
pub const FADE: f64 = 1.5;

/// How long a bird that comes again and again to one place is out of sight between two visits, in seconds, at
/// least (by eye).
pub const AWAY: f64 = 4.0;

/// How a species flies a visit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Manner {
    /// How fast it flies through the air, circling and flying straight on, in metres a second.
    pub soars_at: f64,
    pub travels_at: f64,
    /// How many times it goes round before it flies on, at least and at most; each visit has its own number
    /// between the two.
    pub turns: [f64; 2],
    /// For how many seconds it flies straight on before it is out of sight.
    pub leaves_for: f64,
}

/// One visit of a bird to a place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Visit {
    /// The place, in metres east and north: the middle of its circle as it comes into sight.
    place: [f64; 2],
    /// How high it flies, in the map's metres up.
    up: f64,
    /// The radius of its circle, in metres.
    radius: f64,
    soars_at: f64,
    travels_at: f64,
    /// The heading it comes into sight on, as an angle from east, counter-clockwise seen from above.
    comes_on: f64,
    /// Which way round it circles: 1 to the left, counter-clockwise seen from above, -1 to the right.
    side: f64,
    /// For how many seconds it circles, and then for how many it flies straight on.
    circles: f64,
    leaves_for: f64,
    /// How many times life size its flight is: its circle and its speeds are so many times its species'
    /// (`flown_larger`), and it banks as the life-size flight does.
    larger: f64,
}

/// A bird at a moment of its flight.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flying {
    /// Where the middle of the bird is: metres east, north and up.
    pub at: [f64; 3],
    /// The way its bill points, as an angle from east, counter-clockwise seen from above.
    pub heading: f64,
    /// How far it is rolled about the way it flies, the right wing up when over nothing: the bank of a turn to
    /// the left, and under nothing in a turn to the right.
    pub bank: f64,
    /// How much of its pose is the wingbeat's, from 0 (gliding) to 1 (flapping).
    pub flapping: f64,
    /// How far into its wingbeat it is, in seconds of the `Flap` clip: a burst of beats begins at the
    /// clip's beginning.
    pub beat: f64,
    /// How much of its gliding pose is the soaring one, from 0 (wings for going somewhere) to 1 (wings and
    /// tail spread to circle on). A species with no `Soar` clip has 0 throughout.
    pub spread: f64,
    /// How much of it is seen, from 0 (not yet, or no more) to 1.
    pub seen: f64,
}

/// A number from 0 up to 1 that belongs to a place, a number and a salt: the same whenever it is asked.
pub fn chance(place: [f64; 2], number: i64, salt: u64) -> f64 {
    let mut hash = place[0].to_bits().wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ place[1].to_bits().wrapping_mul(0xc2b2_ae3d_27d4_eb4f)
        ^ (number as u64).wrapping_mul(0xd6e8_feb8_6659_fd93)
        ^ salt.wrapping_mul(0xa076_1d64_78bd_642f);
    hash ^= hash >> 31;
    hash = hash.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    hash ^= hash >> 29;
    hash = hash.wrapping_mul(0x94d0_49bb_1331_11eb);
    hash ^= hash >> 32;
    (hash >> 11) as f64 / (1u64 << 53) as f64
}

pub fn eased(share: f64) -> f64 {
    let share = share.clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

impl Manner {
    /// How long once round a circle of `radius` metres takes, in seconds.
    fn once(&self, radius: f64) -> f64 {
        TAU * radius / self.soars_at
    }

    /// The longest a visit in this manner round a circle of `radius` metres is in sight, in seconds.
    pub fn longest(&self, radius: f64) -> f64 {
        self.turns[1] * self.once(radius) + self.leaves_for
    }
}

impl Visit {
    /// A visit to `place` at `up` metres, round a circle of `radius` metres, flown in a species' manner. Its
    /// own are three numbers from 0 up to 1: the heading it comes on (as a share of all the way round), which
    /// way round it goes (under a half to the left), and how far from its least turns to its most it circles.
    pub fn new(place: [f64; 2], up: f64, radius: f64, manner: &Manner, own: [f64; 3]) -> Visit {
        Visit {
            place,
            up,
            radius,
            soars_at: manner.soars_at,
            travels_at: manner.travels_at,
            comes_on: own[0] * TAU,
            side: if own[1] < 0.5 { 1.0 } else { -1.0 },
            circles: (manner.turns[0] + (manner.turns[1] - manner.turns[0]) * own[2])
                * manner.once(radius),
            leaves_for: manner.leaves_for,
            larger: 1.0,
        }
    }

    /// The same visit flown `times` as large: round a circle so many times as wide at so many times the
    /// speeds, so it takes as long and, seen from so many times as far, looks the same.
    pub fn flown_larger(self, times: f64) -> Visit {
        Visit {
            radius: self.radius * times,
            soars_at: self.soars_at * times,
            travels_at: self.travels_at * times,
            larger: self.larger * times,
            ..self
        }
    }

    /// How many times life size its flight is.
    pub fn larger(&self) -> f64 {
        self.larger
    }

    /// For how many seconds the bird is in sight.
    pub fn lasts(&self) -> f64 {
        self.circles + self.leaves_for
    }

    /// The visit with the bird flying on from `into` seconds into it, if it still circled then: it rolls out
    /// of its circle at once, and flies straight on as long as it would have.
    pub fn leaving_from(self, into: f64) -> Visit {
        Visit {
            circles: self.circles.min(into.max(0.0) + CHANGE),
            ..self
        }
    }

    /// The bird `into` seconds into the visit, in a wind (how far the air moves east and north, in metres a
    /// second); nothing before it comes into sight and after it has gone out of it. Circling, its bank is the
    /// one at which the lift of its wings carries its weight and turns it, whose tangent is its speed squared
    /// over the radius times the pull of the earth, its inner wing the lower. Flying straight on it is level
    /// and flaps.
    pub fn at(&self, into: f64, wind: [f64; 2]) -> Option<Flying> {
        if !(0.0..self.lasts()).contains(&into) {
            return None;
        }
        // where on its circle it is, the circle's middle gone with the wind: the middle is at the bird's left
        // in a turn to the left
        let circled = into.min(self.circles);
        let heading = self.comes_on + self.side * self.soars_at * circled / self.radius;
        let (sin, cos) = heading.sin_cos();
        let out = self.side * self.radius;
        let on_circle = [
            self.place[0] + wind[0] * circled + out * sin,
            self.place[1] + wind[1] * circled - out * cos,
        ];
        if into < self.circles {
            let soaring = eased((self.circles - into) / CHANGE);
            let banked =
                (self.soars_at * self.soars_at / (self.radius * GRAVITY * self.larger)).atan();
            return Some(Flying {
                at: [on_circle[0], on_circle[1], self.up],
                heading,
                bank: self.side * banked * soaring,
                flapping: 1.0 - soaring,
                beat: into,
                spread: 0.0,
                seen: eased(into / FADE),
            });
        }
        let straight = into - self.circles;
        Some(Flying {
            at: [
                on_circle[0] + (self.travels_at * cos + wind[0]) * straight,
                on_circle[1] + (self.travels_at * sin + wind[1]) * straight,
                self.up,
            ],
            heading,
            bank: 0.0,
            flapping: 1.0,
            beat: into,
            spread: 0.0,
            seen: eased(into / FADE).min(eased((self.leaves_for - straight) / FADE)),
        })
    }
}

/// A bird's flight: a gull's visit, or a course of legs.
#[derive(Debug, Clone, PartialEq)]
pub enum Flight {
    Visit(Visit),
    Course(Course),
}

impl Flight {
    /// The bird `into` seconds into its flight, in a wind; nothing before it comes into sight and after it
    /// has gone out of it.
    pub fn at(&self, into: f64, wind: [f64; 2]) -> Option<Flying> {
        match self {
            Flight::Visit(visit) => visit.at(into, wind),
            Flight::Course(course) => course.at(into, wind),
        }
    }

    /// For how many seconds the bird is in sight.
    pub fn lasts(&self) -> f64 {
        match self {
            Flight::Visit(visit) => visit.lasts(),
            Flight::Course(course) => course.lasts(),
        }
    }

    /// How many times life size its flight is.
    pub fn larger(&self) -> f64 {
        match self {
            Flight::Visit(visit) => visit.larger(),
            Flight::Course(course) => course.larger(),
        }
    }

    /// The flight with the bird making off from `into` seconds into it.
    pub fn leaving_from(&self, into: f64) -> Flight {
        match self {
            Flight::Visit(visit) => Flight::Visit(visit.leaving_from(into)),
            Flight::Course(course) => Flight::Course(course.leaving_from(into)),
        }
    }
}

/// A bird that comes to one place again and again: a bird put there by hand (a scenario's). Each time it
/// flies a flight of its own, made from the numbers of that visit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Returning {
    pub place: [f64; 2],
    /// From one coming into sight to the next, in seconds: the same for every visit, so which visit a moment
    /// is in is a division. A visit that lasts less is out of sight the longer.
    pub period: f64,
}

impl Returning {
    /// Which visit a moment is in and how far into it, in seconds since the bird first came into sight.
    pub fn now(&self, seconds: f64) -> (i64, f64) {
        let number = (seconds / self.period).floor();
        (number as i64, seconds - number * self.period)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STILL: [f64; 2] = [0.0, 0.0];

    /// How a gull flies, and one that comes to soar over a place.
    #[derive(Debug, Clone, Copy)]
    struct Over {
        place: [f64; 2],
        up: f64,
        radius: f64,
    }

    impl Over {
        fn returning(&self) -> Returning {
            Returning {
                place: self.place,
                period: MANNER.longest(self.radius) + AWAY,
            }
        }

        fn visit(&self, number: i64) -> Visit {
            let own = [1, 2, 3].map(|salt| chance(self.place, number, salt));
            Visit::new(self.place, self.up, self.radius, &MANNER, own)
        }

        fn period(&self) -> f64 {
            self.returning().period
        }

        fn at(&self, seconds: f64, wind: [f64; 2]) -> Option<(Flying, f64)> {
            let (number, into) = self.returning().now(seconds);
            Some((self.visit(number).at(into, wind)?, into))
        }
    }

    const MANNER: Manner = Manner {
        soars_at: 10.0,
        travels_at: 12.0,
        turns: [0.5, 1.0],
        leaves_for: 6.0,
    };
    const GULL: Over = Over {
        place: [100.0, -50.0],
        up: 30.0,
        radius: 25.0,
    };

    /// The flights the rules are checked on, each with its wind: still air, a breeze, a gale, another place.
    fn flights() -> Vec<(Over, [f64; 2])> {
        vec![
            (GULL, STILL),
            (GULL, [4.0, 0.0]),
            (GULL, [-3.0, 3.0]),
            (GULL, [20.0, 9.0]),
            (
                Over {
                    place: [-640.5, 311.25],
                    radius: 40.0,
                    ..GULL
                },
                [0.0, -5.0],
            ),
        ]
    }

    #[test]
    fn a_visit_begins_and_ends_unseen_and_between_two_the_bird_is_out_of_sight() {
        for (flight, wind) in flights() {
            for number in -3..40 {
                let (begins, visit) = (number as f64 * flight.period(), flight.visit(number));
                let lasts = visit.lasts();
                assert!(visit.at(1e-6, wind).unwrap().seen < 1e-9);
                assert!(visit.at(lasts - 1e-6, wind).unwrap().seen < 1e-9);
                assert_eq!(visit.at(-0.001, wind), None);
                assert_eq!(visit.at(lasts, wind), None);
                // all of it is seen from a moment after it came to a moment before it goes
                for share in [0.1, 0.5, 0.9] {
                    let into = FADE + (lasts - 2.0 * FADE) * share;
                    assert_eq!(visit.at(into, wind).unwrap().seen, 1.0);
                    // and the bird that comes again is in that visit then, as long into it
                    let (now, been) = flight.at(begins + into, wind).unwrap();
                    assert!((been - into).abs() < 1e-6);
                    assert!((now.at[0] - visit.at(into, wind).unwrap().at[0]).abs() < 1e-3);
                }
                let away = flight.period() - lasts;
                assert!(away >= AWAY - 1e-9, "{away}");
                for share in [0.001, 0.5, 0.999] {
                    assert_eq!(flight.at(begins + lasts + away * share, wind), None);
                }
            }
        }
    }

    #[test]
    fn in_sight_it_flies_without_a_jump() {
        for (flight, wind) in flights() {
            for number in [0, 1, 7] {
                let visit = flight.visit(number);
                let step = 0.01;
                let mut last = visit.at(0.0, wind).unwrap();
                for hundredth in 1..(visit.lasts() / step) as usize {
                    let now = visit.at(hundredth as f64 * step, wind).unwrap();
                    let moved = (now.at[0] - last.at[0]).hypot(now.at[1] - last.at[1]);
                    // no faster over the ground than its own speed and the wind's together
                    let most = MANNER.travels_at + wind[0].hypot(wind[1]);
                    assert!(
                        moved <= most * step * 1.01,
                        "{flight:?} at {hundredth}: {moved}"
                    );
                    assert!((now.heading - last.heading).abs() < 0.01);
                    assert!((now.bank - last.bank).abs() < 0.02);
                    assert!((now.flapping - last.flapping).abs() < 0.04);
                    assert!((now.seen - last.seen).abs() < 0.02);
                    assert!(now.at[2] == flight.up);
                    last = now;
                }
            }
        }
    }

    #[test]
    fn it_flies_through_the_air_at_its_own_speeds_the_way_its_bill_points() {
        for (flight, wind) in flights() {
            for number in [0, 1, 2, 3] {
                let visit = flight.visit(number);
                let step = 1e-4;
                for part in 0..200 {
                    let into = (visit.lasts() - 0.01) * f64::from(part) / 200.0 + 0.003;
                    let (now, soon) = (
                        visit.at(into, wind).unwrap(),
                        visit.at(into + step, wind).unwrap(),
                    );
                    let through_air = [
                        (soon.at[0] - now.at[0]) / step - wind[0],
                        (soon.at[1] - now.at[1]) / step - wind[1],
                    ];
                    let speed = through_air[0].hypot(through_air[1]);
                    let wanted = if into + step < visit.circles {
                        MANNER.soars_at
                    } else if into > visit.circles {
                        MANNER.travels_at
                    } else {
                        continue;
                    };
                    assert!(
                        (speed - wanted).abs() < 0.01,
                        "{flight:?} at {into}: {speed}"
                    );
                    let pointing = through_air[1].atan2(through_air[0]);
                    assert!(
                        (pointing - now.heading).sin().abs() < 0.01
                            && (pointing - now.heading).cos() > 0.0
                    );
                }
            }
        }
    }

    #[test]
    fn it_soars_on_still_wings_banked_into_its_turn_and_flaps_level_as_it_flies_on() {
        for (flight, wind) in flights() {
            for number in 0..30 {
                let visit = flight.visit(number);
                // in the middle of its circling: gliding, banked as the turn asks to the side it turns to
                let middle = visit.circles / 2.0;
                let (soaring, soon) = (
                    visit.at(middle, wind).unwrap(),
                    visit.at(middle + 0.1, wind).unwrap(),
                );
                assert_eq!(soaring.flapping, 0.0);
                let banked = (MANNER.soars_at.powi(2) / (flight.radius * GRAVITY)).atan();
                assert!((soaring.bank.abs() - banked).abs() < 1e-12);
                let turns_left = soon.heading > soaring.heading;
                assert_eq!(turns_left, soaring.bank > 0.0);
                assert_eq!(turns_left, visit.side > 0.0);
                // and it is on its circle, which has gone with the wind
                let out = (soaring.at[0] - flight.place[0] - wind[0] * middle)
                    .hypot(soaring.at[1] - flight.place[1] - wind[1] * middle);
                assert!((out - flight.radius).abs() < 1e-9, "{out}");
                // flying on: flapping, level, on the heading its circle ended on
                let (leaving, later) = (
                    visit.at(visit.circles + 2.0, wind).unwrap(),
                    visit.at(visit.circles + 4.0, wind).unwrap(),
                );
                assert_eq!((leaving.flapping, leaving.bank), (1.0, 0.0));
                assert_eq!(leaving.heading, later.heading);
                let ended = visit.at(visit.circles - 1e-9, wind).unwrap();
                assert!((ended.heading - leaving.heading).abs() < 1e-8);
            }
        }
        // 10 m/s round 25 m pulls 4 m/s² to the middle: a bank of 22.2 degrees
        let bank = GULL
            .visit(0)
            .at(4.0, STILL)
            .unwrap()
            .bank
            .abs()
            .to_degrees();
        assert!((bank - 22.18).abs() < 0.05, "{bank}");
    }

    #[test]
    fn a_visit_flown_larger_is_the_same_flight_so_many_times_as_wide_and_fast() {
        let visit = Visit::new([10.0, -20.0], 30.0, 18.0, &MANNER, [0.3, 0.7, 0.4]);
        let large = visit.flown_larger(4.0);
        assert_eq!((large.lasts(), large.larger()), (visit.lasts(), 4.0));
        for tenth in 0..(visit.lasts() * 10.0) as u32 {
            let into = f64::from(tenth) / 10.0;
            let (small, big) = (
                visit.at(into, STILL).unwrap(),
                large.at(into, STILL).unwrap(),
            );
            for way in 0..2 {
                let (from, wide) = (
                    small.at[way] - visit.place[way],
                    big.at[way] - visit.place[way],
                );
                assert!((wide - 4.0 * from).abs() < 1e-9, "{into}");
            }
            assert_eq!(
                (big.heading, big.flapping, big.seen),
                (small.heading, small.flapping, small.seen)
            );
            assert!((big.bank - small.bank).abs() < 1e-12, "{into}");
        }
    }

    #[test]
    fn a_bird_circles_either_way_and_no_two_visits_are_alike() {
        for (flight, _) in flights() {
            let visits: Vec<Visit> = (0..64).map(|number| flight.visit(number)).collect();
            let to_the_left = visits.iter().filter(|visit| visit.side > 0.0).count();
            assert!((16..=48).contains(&to_the_left), "{to_the_left} of 64");
            // each goes round its half turn and up to a half more, and comes on a heading of its own
            let once = MANNER.once(flight.radius);
            for visit in &visits {
                assert!(visit.circles >= 0.5 * once && visit.circles < once);
                assert!((0.0..TAU).contains(&visit.comes_on));
            }
            for quarter in 0..4 {
                let from = f64::from(quarter) * TAU / 4.0;
                let comes =
                    |visit: &&Visit| visit.comes_on >= from && visit.comes_on < from + TAU / 4.0;
                let leaves = |visit: &&Visit| {
                    let heading = visit.comes_on
                        + visit.side * MANNER.soars_at * visit.circles / flight.radius;
                    let heading = heading.rem_euclid(TAU);
                    heading >= from && heading < from + TAU / 4.0
                };
                assert!(visits.iter().filter(comes).count() >= 6);
                assert!(visits.iter().filter(leaves).count() >= 6);
            }
        }
        // and two birds over two places do not fly alike
        let other = Over {
            place: [101.0, -50.0],
            ..GULL
        };
        let alike = (0..64)
            .filter(|number| GULL.visit(*number).side == other.visit(*number).side)
            .count();
        assert!((16..=48).contains(&alike), "{alike} of 64");
    }

    #[test]
    fn a_circle_drifts_with_the_wind() {
        // a wind to the east: while it circles, the middle of its circle goes east with the air, and flying
        // on it goes over the ground as fast as it flies and the wind blows, together
        let wind = [4.0, 0.0];
        let visit = Visit::new([0.0, 0.0], 30.0, 25.0, &MANNER, [0.3, 0.2, 0.9]);
        for into in [2.0, 7.0, 12.0] {
            let now = visit.at(into, wind).unwrap();
            let out = (now.at[0] - 4.0 * into).hypot(now.at[1]);
            assert!((out - 25.0).abs() < 1e-9, "{into}: {out}");
        }
        let (now, later) = (
            visit.at(visit.circles + 2.0, wind).unwrap(),
            visit.at(visit.circles + 3.0, wind).unwrap(),
        );
        let over_ground = [later.at[0] - now.at[0], later.at[1] - now.at[1]];
        assert!((over_ground[0] - 12.0 * now.heading.cos() - 4.0).abs() < 1e-9);
        assert!((over_ground[1] - 12.0 * now.heading.sin()).abs() < 1e-9);
    }

    #[test]
    fn told_to_leave_a_circling_bird_rolls_out_at_once_and_flies_on_without_a_jump() {
        let visit = Visit::new([0.0, 0.0], 30.0, 25.0, &MANNER, [0.3, 0.7, 0.9]);
        let told = 3.0;
        assert!(told + CHANGE < visit.circles);
        let leaving = visit.leaving_from(told);
        // up to that moment nothing is otherwise, and from it the bird is where it was and as it was
        let (before, after) = (
            visit.at(told, STILL).unwrap(),
            leaving.at(told, STILL).unwrap(),
        );
        assert_eq!(before, after);
        assert_eq!(leaving.circles, told + CHANGE);
        let flying_on = leaving.at(told + CHANGE + 1.0, STILL).unwrap();
        assert_eq!((flying_on.flapping, flying_on.bank), (1.0, 0.0));
        assert_eq!(leaving.lasts(), told + CHANGE + MANNER.leaves_for);
        // a bird that flies on already is left as it is
        let late = visit.circles + 1.0;
        assert_eq!(visit.leaving_from(late), visit);
    }
}
