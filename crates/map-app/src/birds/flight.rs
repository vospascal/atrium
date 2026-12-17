//! Where a bird is at a time. One way of flying, a gull's over land: it soars in circles over a place without a
//! wingbeat, carried along by the wind as the air it circles in is, then flies a straight leg flapping to a
//! second place (or, with one place, back up the wind to where it began), soars there, and flies back. Pure: a
//! function of the two places, the wind and the time.
//!
//! The bird flies through the air and the air moves over the ground: every leg is flown at the bird's own speed
//! through the air on a heading held, and the wind is added to where that takes it. So on a straight leg across
//! the wind its bill points up the wind of where it goes, as a real bird's does.

use std::f64::consts::{FRAC_PI_2, TAU};

/// The pull of the earth, in metres a second each second.
const GRAVITY: f64 = 9.81;

/// How long a bird takes to roll into a circle and stop flapping, and to roll out and flap again, in seconds
/// (by eye: shorter and the wings jump, longer and it circles flapping for a quarter of a turn).
const CHANGE: f64 = 0.8;

/// The most of a bird's own speed on a straight leg the wind carries it with: in more wind than this a gull
/// does not circle and come back, it hangs on the wind or goes with it, which this way of flying does not have.
/// The path is flown as in a wind this strong (by eye).
const MOST_WIND: f64 = 0.6;

/// How short a way is, in metres, to be none: two places this near are one.
const NO_WAY: f64 = 1e-6;

/// A bird that soars over two places turn about (the same place twice is one) and flies between them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Soaring {
    /// The two places, in metres east and north: where the middle of its circles is as it starts to soar.
    pub places: [[f64; 2]; 2],
    /// How high it flies, in the map's metres up.
    pub up: f64,
    /// The radius of its circles, in metres.
    pub radius: f64,
    /// How many times it goes round over a place before it leaves, at least.
    pub turns: f64,
    /// How fast it flies through the air, circling and on a straight leg, in metres a second.
    pub soars_at: f64,
    pub travels_at: f64,
    /// The wind: how far the air moves east and north, in metres a second.
    pub wind: [f64; 2],
}

/// A bird at a moment of its flight.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flying {
    /// Where the middle of the bird is: metres east, north and up.
    pub at: [f64; 3],
    /// The way its bill points, as an angle from east, counter-clockwise seen from above.
    pub heading: f64,
    /// How far it is rolled about the way it flies, the right wing up when over nothing: the bank of a turn to
    /// the left.
    pub bank: f64,
    /// How much of its pose is the wingbeat's, from 0 (gliding) to 1 (flapping).
    pub flapping: f64,
}

/// One round of a flight, worked out: for each place the heading the bird comes to it on, how long it circles
/// there, and how long the straight leg from it to the other place takes on which heading; and the wind the
/// path is flown in.
struct Round {
    comes_on: [f64; 2],
    circles: [f64; 2],
    leaves_on: [f64; 2],
    travels: [f64; 2],
    wind: [f64; 2],
}

impl Round {
    /// How long the round takes, in seconds.
    fn seconds(&self) -> f64 {
        self.circles.iter().chain(&self.travels).sum()
    }
}

impl Soaring {
    /// The round this flight goes through again and again. A circle is left where the bird's heading is the
    /// next leg's, so a circle is `turns` whole times round and the part of a turn from the heading it came on
    /// to that; and a leg's heading is the one on which, in this wind, the bird gets from where the circle it
    /// left has drifted to, to where the next begins. Each depends on the other: found by going round the
    /// two a few times, which settles at once as the wind moves a circle little in a part of a turn.
    fn round(&self) -> Round {
        let speed = self.wind[0].hypot(self.wind[1]);
        let most = MOST_WIND * self.travels_at;
        let wind = if speed > most {
            self.wind.map(|part| part * most / speed)
        } else {
            self.wind
        };
        let whole = self.turns * TAU * self.radius / self.soars_at;
        let mut round = Round {
            comes_on: [FRAC_PI_2; 2],
            circles: [whole; 2],
            leaves_on: [FRAC_PI_2; 2],
            travels: [0.0; 2],
            wind,
        };
        for _ in 0..12 {
            for from in 0..2 {
                let to = 1 - from;
                // from where the circle over `from` has drifted to, to the other place
                let way: [f64; 2] = std::array::from_fn(|axis| {
                    self.places[to][axis]
                        - self.places[from][axis]
                        - wind[axis] * round.circles[from]
                });
                let far = way[0].hypot(way[1]);
                if far < NO_WAY {
                    // nowhere to go: it circles on, on the heading it came
                    round.travels[from] = 0.0;
                    round.leaves_on[from] = round.comes_on[from];
                    round.circles[from] = whole;
                } else {
                    // the time at which the bird's own way, `way - wind * time`, is as long as it flies in it
                    let along = way[0] * wind[0] + way[1] * wind[1];
                    let slower =
                        wind[0] * wind[0] + wind[1] * wind[1] - self.travels_at * self.travels_at;
                    let time = (along - (along * along - slower * far * far).sqrt()) / slower;
                    round.travels[from] = time;
                    round.leaves_on[from] =
                        (way[1] - wind[1] * time).atan2(way[0] - wind[0] * time);
                    let turned = (round.leaves_on[from] - round.comes_on[from]).rem_euclid(TAU);
                    round.circles[from] = whole + turned * self.radius / self.soars_at;
                }
                round.comes_on[to] = round.leaves_on[from];
            }
        }
        round
    }

    /// The bird `seconds` into its flight, which begins as it starts to circle over its first place. It
    /// circles counter-clockwise seen from above, so it turns to the left: its bank is the one at which the
    /// lift of its wings carries its weight and turns it, whose tangent is its speed squared over the radius
    /// times the pull of the earth. On a straight leg it is level and flaps.
    pub fn at(&self, seconds: f64) -> Flying {
        let round = self.round();
        let mut into = seconds.rem_euclid(round.seconds());
        let eased = |share: f64| {
            let share = share.clamp(0.0, 1.0);
            share * share * (3.0 - 2.0 * share)
        };
        let left = |heading: f64| [-heading.sin(), heading.cos()];
        let banked = (self.soars_at * self.soars_at / (self.radius * GRAVITY)).atan();
        let travels_at_all = round.travels.iter().any(|leg| *leg > 0.0);
        for from in 0..2 {
            let (circles, travels) = (round.circles[from], round.travels[from]);
            // the middle of the circle as it has drifted, and where on it the bird is
            let drifted = into.min(circles);
            let middle: [f64; 2] =
                std::array::from_fn(|axis| self.places[from][axis] + round.wind[axis] * drifted);
            let heading = round.comes_on[from] + self.soars_at * drifted / self.radius;
            let on_circle: [f64; 2] =
                std::array::from_fn(|axis| middle[axis] - self.radius * left(heading)[axis]);
            if into < circles {
                // soaring but for the moments after it came and before it leaves
                let soaring = if travels_at_all {
                    let change = CHANGE.min(circles / 2.0);
                    eased(into / change).min(eased((circles - into) / change))
                } else {
                    1.0
                };
                return Flying {
                    at: [on_circle[0], on_circle[1], self.up],
                    heading,
                    bank: banked * soaring,
                    flapping: 1.0 - soaring,
                };
            }
            into -= circles;
            if into < travels {
                let heading = round.leaves_on[from];
                let (sin, cos) = heading.sin_cos();
                return Flying {
                    at: [
                        on_circle[0] + (self.travels_at * cos + round.wind[0]) * into,
                        on_circle[1] + (self.travels_at * sin + round.wind[1]) * into,
                        self.up,
                    ],
                    heading,
                    bank: 0.0,
                    flapping: 1.0,
                };
            }
            into -= travels;
        }
        // `into` was the round's whole length but for the rounding of the sums: the round begins again
        self.at(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A gull that soars over a place and over another 120 m east of it, in still air.
    const GULL: Soaring = Soaring {
        places: [[100.0, -50.0], [220.0, -50.0]],
        up: 30.0,
        radius: 25.0,
        turns: 2.0,
        soars_at: 10.0,
        travels_at: 12.0,
        wind: [0.0, 0.0],
    };

    fn in_wind(wind: [f64; 2]) -> Soaring {
        Soaring { wind, ..GULL }
    }

    /// The flights the rules are checked on: still air, a breeze along the way between the places, one across
    /// it, one against it, a gale no gull circles in, and one place in a breeze.
    fn flights() -> Vec<Soaring> {
        vec![
            GULL,
            in_wind([4.0, 0.0]),
            in_wind([0.0, -5.0]),
            in_wind([-3.0, 3.0]),
            in_wind([20.0, 9.0]),
            Soaring {
                places: [[100.0, -50.0]; 2],
                wind: [2.8, 2.8],
                ..GULL
            },
        ]
    }

    #[test]
    fn it_flies_without_a_jump_and_is_back_where_it_was_after_a_round() {
        for flight in flights() {
            let round = flight.round().seconds();
            assert!(round.is_finite() && round > 10.0, "{flight:?}: {round}");
            let step = 0.01;
            let mut last = flight.at(0.0);
            for hundredth in 1..=(round / step).ceil() as usize + 5 {
                let now = flight.at(hundredth as f64 * step);
                let moved = (now.at[0] - last.at[0]).hypot(now.at[1] - last.at[1]);
                // no faster over the ground than its own speed and the wind's together
                let most = flight.travels_at + flight.wind[0].hypot(flight.wind[1]);
                assert!(
                    moved <= most * step * 1.01,
                    "{flight:?} at {hundredth}: {moved}"
                );
                let turned = (now.heading - last.heading).sin().abs();
                assert!(turned < 0.01, "{flight:?} at {hundredth}: turned {turned}");
                assert!(
                    (now.bank - last.bank).abs() < 0.02
                        && (now.flapping - last.flapping).abs() < 0.04
                );
                assert!(now.at[2] == flight.up);
                last = now;
            }
            for seconds in [0.0, 3.3, round * 0.4, round * 0.9] {
                let (now, later) = (flight.at(seconds), flight.at(seconds + round));
                let apart = (now.at[0] - later.at[0]).hypot(now.at[1] - later.at[1]);
                assert!(apart < 1e-6, "{flight:?} at {seconds}: {apart}");
            }
        }
    }

    #[test]
    fn it_flies_through_the_air_at_its_own_speeds_with_its_bill_the_way_it_flies_through_it() {
        for flight in flights() {
            // the wind the path is flown in is the wind, or the most a gull circles in
            let round = flight.round();
            let step = 1e-4;
            for part in 0..400 {
                let seconds = round.seconds() * f64::from(part) / 400.0 + 0.003;
                let (now, soon) = (flight.at(seconds), flight.at(seconds + step));
                let through_air = [
                    (soon.at[0] - now.at[0]) / step - round.wind[0],
                    (soon.at[1] - now.at[1]) / step - round.wind[1],
                ];
                let speed = through_air[0].hypot(through_air[1]);
                // (a step across the join of a circle and a leg is between the two speeds)
                assert!(
                    speed > flight.soars_at - 0.01 && speed < flight.travels_at + 0.01,
                    "{flight:?} at {seconds}: {speed}"
                );
                let pointing = through_air[1].atan2(through_air[0]);
                assert!(
                    (pointing - now.heading).sin().abs() < 0.01,
                    "{flight:?} at {seconds}"
                );
            }
        }
    }

    #[test]
    fn it_soars_in_circles_without_a_wingbeat_and_flaps_on_a_straight_leg() {
        let round = GULL.round();
        // in the middle of its circles over the first place: gliding, banked as the turn asks, on the circle
        let soaring = GULL.at(round.circles[0] / 2.0);
        assert_eq!(soaring.flapping, 0.0);
        // 10 m/s round 25 m pulls 4 m/s² to the middle: a bank of 22.2 degrees
        let bank = soaring.bank.to_degrees();
        assert!((bank - 22.18).abs() < 0.05, "{bank}");
        let out = (soaring.at[0] - 100.0).hypot(soaring.at[1] + 50.0);
        assert!((out - 25.0).abs() < 1e-9, "{out}");
        // in the middle of the leg to the second place: flapping, level, heading east, between the two
        let travelling = GULL.at(round.circles[0] + round.travels[0] / 2.0);
        assert_eq!((travelling.flapping, travelling.bank), (1.0, 0.0));
        assert!(travelling.heading.sin().abs() < 1e-9 && travelling.heading.cos() > 0.0);
        assert!(travelling.at[0] > 125.0 && travelling.at[0] < 195.0);
        // and over the second place it circles again
        let there = GULL.at(round.circles[0] + round.travels[0] + round.circles[1] / 2.0);
        let out = (there.at[0] - 220.0).hypot(there.at[1] + 50.0);
        assert!(there.flapping == 0.0 && (out - 25.0).abs() < 1e-9, "{out}");
        // it goes round at least its turns over each place, and less than one more
        let once = TAU * 25.0 / 10.0;
        assert!(round
            .circles
            .iter()
            .all(|circles| *circles >= 2.0 * once && *circles < 3.0 * once));
    }

    #[test]
    fn a_circle_drifts_with_the_wind_and_the_bird_flies_back_up_it() {
        // one place, a wind to the east: while it circles the middle of its circle goes east with the air,
        // and the straight leg after takes it back west against the wind, its bill to the west
        let flight = Soaring {
            places: [[0.0, 0.0]; 2],
            wind: [4.0, 0.0],
            ..GULL
        };
        let round = flight.round();
        for seconds in [5.0, 12.0, 20.0] {
            let now = flight.at(seconds);
            let out = (now.at[0] - 4.0 * seconds).hypot(now.at[1]);
            assert!((out - 25.0).abs() < 1e-9, "{seconds}: {out}");
        }
        assert!(round.travels[0] > 5.0, "{}", round.travels[0]);
        let back = flight.at(round.circles[0] + round.travels[0] / 2.0);
        assert!(back.heading.cos() < -0.999 && back.flapping == 1.0);
        let later = flight.at(round.circles[0] + round.travels[0] / 2.0 + 1.0);
        // 12 m/s through air that goes 4 m/s the other way: 8 m/s over the ground
        assert!((later.at[0] - back.at[0] + 8.0).abs() < 1e-9);
    }

    #[test]
    fn across_the_wind_its_bill_points_up_the_wind_of_where_it_goes() {
        // a wind to the south: on the leg to the second place the bird goes over the ground one way and its
        // bill points north of that, by the angle whose sine is the wind across its way over its own speed
        let flight = in_wind([0.0, -5.0]);
        let round = flight.round();
        let middle = round.circles[0] + round.travels[0] / 2.0;
        let (now, soon) = (flight.at(middle), flight.at(middle + 0.1));
        let over_ground = (soon.at[1] - now.at[1]).atan2(soon.at[0] - now.at[0]);
        let crabbed = (now.heading - over_ground).sin();
        assert!(crabbed > 0.05, "{crabbed}");
        let across = -5.0 * over_ground.cos();
        assert!((crabbed + across / 12.0).abs() < 1e-6, "{crabbed} {across}");
    }

    #[test]
    fn over_one_place_in_still_air_it_only_circles() {
        let flight = Soaring {
            places: [[100.0, -50.0]; 2],
            ..GULL
        };
        for second in 0..80 {
            let now = flight.at(f64::from(second));
            let out = (now.at[0] - 100.0).hypot(now.at[1] + 50.0);
            assert!(now.flapping == 0.0 && now.bank > 0.3 && (out - 25.0).abs() < 1e-9);
        }
    }

    #[test]
    fn in_a_gale_it_is_flown_as_in_the_most_wind_a_gull_circles_in() {
        let wind = in_wind([20.0, 9.0]).round().wind;
        assert!((wind[0].hypot(wind[1]) - 0.6 * 12.0).abs() < 1e-9);
        // the same way as the gale blows
        assert!((wind[1] / wind[0] - 9.0 / 20.0).abs() < 1e-9 && wind[0] > 0.0);
    }
}
