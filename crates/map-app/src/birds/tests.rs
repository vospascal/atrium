use super::*;

const STILL: [f64; 2] = [0.0, 0.0];

fn gull(text: &str) -> Bird {
    Bird::parse(text).unwrap()
}

#[test]
fn a_bird_is_read_from_its_line_and_a_line_that_is_not_one_is_refused_with_why() {
    let bird = gull("herring-gull at=30,-20 up=25 radius=40");
    assert_eq!(bird.species, Species::HerringGull);
    assert_eq!(bird.place, [30.0, -20.0]);
    assert_eq!((bird.up, bird.radius), (25.0, 40.0));
    for (line, why) in [
        ("", "species"),
        ("albatross at=0,0 up=5 radius=9", "herring-gull"),
        ("herring-gull up=5 radius=9", "at="),
        ("herring-gull at=0,0 radius=9", "up="),
        ("herring-gull at=0,0 up=5", "radius="),
        ("herring-gull at=0,0 up=5 radius=0", "over 0"),
        ("herring-gull at=0 up=5 radius=9", "east,north"),
        ("herring-gull at=0,0 up=5 radius=9 speed=3", "speed"),
    ] {
        let refused = Bird::parse(line).unwrap_err();
        assert!(refused.contains(why), "`{line}`: {refused}");
    }
}

/// The moments a bird's visits are checked at: as it comes, circling, rolling out, flying on, half gone.
fn moments(bird: &Bird, wind: [f64; 2]) -> Vec<(f64, flight::Flying)> {
    (0..20_000)
        .map(|tenth| f64::from(tenth) * 0.1 + 0.05)
        .filter_map(|seconds| Some((seconds, bird.at(seconds, wind)?.0)))
        .collect()
}

/// The triangles of birds put there by hand, under an empty sky.
fn by_hand(birds: &[Bird], seconds: f64, wind: [f64; 2]) -> Vec<(Species, Arc<[ModelledVertex]>)> {
    flying(birds, &Sky::default(), &[], seconds, wind).drawn
}

/// How many times life size a gull put there by hand is drawn: the middle of its species' sizes.
const DRAWN: f64 = 2.5;

#[test]
fn a_bird_in_sight_is_its_whole_model_where_its_flight_puts_it_at_the_size_it_is_drawn() {
    let bird = gull("herring-gull at=100,-50 up=30 radius=40");
    let rigged = rigged(Species::HerringGull);
    for wind in [STILL, [3.0, -2.0]] {
        let moments = moments(&bird, wind);
        assert!(moments.len() > 1500, "{}", moments.len());
        for (seconds, now) in moments.into_iter().step_by(37) {
            let flown = by_hand(&[bird], seconds, wind);
            assert_eq!(flown.len(), 1);
            let triangles = &flown[0].1;
            assert_eq!(triangles.len(), rigged.model.triangles.len() * 3);
            // every point within a wing's length of where the bird is: a gull's wingspan is 1.36 m, and
            // one put there by hand is drawn two and a half times life size
            let farthest = triangles
                .iter()
                .map(|vertex| {
                    (0..3)
                        .map(|axis| (f64::from(vertex.position[axis]) - now.at[axis]).powi(2))
                        .sum::<f64>()
                        .sqrt()
                })
                .fold(0.0, f64::max);
            assert!(
                (0.55..0.8).contains(&(farthest / DRAWN)),
                "{seconds}: {farthest}"
            );
            // and as much of it is seen as its flight says, every point alike
            let seen = (now.seen * 255.0).round() as u8;
            assert!(triangles.iter().all(|vertex| vertex.colour[3] == seen));
        }
    }
}

#[test]
fn a_bird_casts_the_shadow_of_its_own_shape_and_none_when_it_is_drawn_as_large_as_a_tree() {
    use crate::shadow_bar::Ways;
    for species in Species::ALL {
        let in_sight = |size: f64| InSight {
            species,
            flying: flight::Flying {
                at: [10.0, -20.0, 30.0],
                heading: 0.7,
                bank: 0.3,
                seen: 0.5,
                flapping: 1.0,
                spread: 0.0,
                beat: 0.2,
            },
            into: 3.0,
            size,
            afoot: outing::Afoot::default(),
            coat: 1.0,
        };
        let (mut triangles, mut casting) = (Vec::new(), Vec::new());
        placed(&in_sight(1.0), &mut triangles, &mut casting);
        assert!(!casting.is_empty() && casting.iter().all(|bar| bar.strength == 0.5));
        for (degrees, turn) in [(59.0_f32, 80.0_f32), (40.0, 250.0)] {
            let (up, level) = degrees.to_radians().sin_cos();
            let (sin, cos) = turn.to_radians().sin_cos();
            let ways = Ways::of([cos * level, sin * level, up]);
            let bars: Vec<_> = casting
                .iter()
                .map(|bar| bar.seen(&ways, 0.0, |_| 0.0))
                .collect();
            let corners: Vec<[f32; 2]> = triangles
                .iter()
                .map(|vertex| ways.across(vertex.position))
                .collect();
            let (differ, taken) = crate::shadow_bar::outlines_apart(&corners, &bars, 0.01);
            assert!(differ < 0.3 * taken, "{species:?}: {differ} of {taken}");
        }
        casting.clear();
        placed(&in_sight(2.0 * DRAWN_AT[1]), &mut triangles, &mut casting);
        assert!(casting.is_empty());
    }
}

#[test]
fn a_gull_is_in_sight_for_twenty_to_forty_five_seconds_and_flies_no_slower_than_a_gull_does() {
    // Pascal: "leave them like 20~45 sec"; round the circle a gull flies in the sky over the map
    let form = Species::HerringGull.form();
    let Habit::Visits { manner, radius } = form.habit else {
        panic!("a gull visits");
    };
    let once = std::f64::consts::TAU * radius / manner.soars_at;
    let longest = manner.longest(radius);
    assert!((44.0..45.5).contains(&longest), "{longest}");
    let shortest = longest - (manner.turns[1] - manner.turns[0]) * once;
    assert!((19.5..21.0).contains(&shortest), "{shortest}");
    // and each visit is one of those lengths
    for number in 0..200 {
        let own = |salt: u64| flight::chance([0.0, 0.0], number, salt);
        let visit = flight::Visit::new([0.0, 0.0], 30.0, radius, &manner, [own(1), own(2), own(3)]);
        assert!(
            (shortest..=longest).contains(&visit.lasts()),
            "{}",
            visit.lasts()
        );
    }
    // a herring gull soars at 8 m/s or more and flaps along at 10 or more
    assert!(manner.soars_at >= 8.0 && manner.travels_at >= 10.0);
    assert!(manner.soars_at <= manner.travels_at);
}

#[test]
fn out_of_sight_a_bird_draws_nothing() {
    let bird = gull("herring-gull at=100,-50 up=30 radius=40");
    let away = (0..4000)
        .map(|tenth| f64::from(tenth) * 0.1)
        .find(|seconds| bird.at(*seconds, STILL).is_none())
        .expect("a bird is out of sight between two visits");
    assert!(by_hand(&[bird], away, STILL).is_empty());
    assert!(by_hand(&[], 3.0, STILL).is_empty());
}

#[test]
fn its_bill_points_the_way_it_flies_and_its_inner_wing_is_the_lower() {
    let bird = gull("herring-gull at=0,0 up=30 radius=40");
    let (mut to_the_left, mut to_the_right) = (0, 0);
    for (seconds, now) in moments(&bird, STILL).into_iter().step_by(53) {
        let flown = by_hand(&[bird], seconds, STILL);
        let triangles = &flown[0].1;
        // along the way its bill points, and to its left, each point of it measured from its middle
        let (sin, cos) = now.heading.sin_cos();
        let measured: Vec<[f64; 3]> = triangles
            .iter()
            .map(|vertex| {
                let from: [f64; 3] = std::array::from_fn(|axis| {
                    (f64::from(vertex.position[axis]) - now.at[axis]) / DRAWN
                });
                [
                    from[0] * cos + from[1] * sin,
                    from[1] * cos - from[0] * sin,
                    from[2],
                ]
            })
            .collect();
        let most = |axis: usize, sign: f64| {
            measured
                .iter()
                .copied()
                .reduce(|one, other| {
                    if sign * other[axis] > sign * one[axis] {
                        other
                    } else {
                        one
                    }
                })
                .unwrap()
        };
        // the model is 0.75 m long from bill to tail, and its bill is on its middle line
        let (bill, tail) = (most(0, 1.0), most(0, -1.0));
        assert!((bill[0] - tail[0] - 0.75).abs() < 0.05, "{seconds}");
        assert!(bill[1].abs() < 0.05, "{seconds}: {bill:?}");
        let (left_tip, right_tip) = (most(1, 1.0), most(1, -1.0));
        if now.flapping == 0.0 {
            // soaring: the wing on the side it turns to is the lower by a good part of its span
            if now.bank > 0.0 {
                to_the_left += 1;
                assert!(left_tip[2] < right_tip[2] - 0.2, "{seconds}");
            } else {
                to_the_right += 1;
                assert!(right_tip[2] < left_tip[2] - 0.2, "{seconds}");
            }
        }
    }
    assert!(
        to_the_left > 3 && to_the_right > 3,
        "{to_the_left} {to_the_right}"
    );
}

/// How finely a flight is looked at, in seconds, and how many visits of each species.
const FINELY: f64 = 0.05;
const VISITS: i64 = 200;

/// The speeds a species is seen to fly at, in metres a second: from the slowest it circles at to the mean and
/// one standard deviation of its cruising flight in Alerstam and others (2007), e197.
fn speeds(species: Species) -> [f64; 2] {
    match species {
        Species::HerringGull => [8.0, 14.6],
        Species::Buzzard => [8.0, 14.3],
        Species::CarrionCrow => [10.9, 16.1],
        Species::WhiteStork => [9.5, 16.0],
    }
}

/// The visits of a species, each as it is flown and, every other one, made to leave part way.
fn visits(species: Species) -> impl Iterator<Item = flight::Flight> {
    let habit = species.form().habit;
    let radius = habit.circles_round().unwrap_or(0.0);
    let place = [f64::from(species as u8) * 17.0, -4.0];
    (0..VISITS).map(move |number| {
        let own = |salt| flight::chance(place, number, salt);
        let flight = habit.by_hand(place, 30.0, radius, None, own);
        if number % 2 == 0 {
            flight
        } else {
            flight.leaving_from(own(900) * flight.lasts())
        }
    })
}

/// A flight's moments, `FINELY` apart, in still air.
fn flown(flight: &flight::Flight) -> Vec<flight::Flying> {
    (0..)
        .map(|step| f64::from(step) * FINELY + 0.01)
        .map_while(|seconds| flight.at(seconds, STILL))
        .collect()
}

#[test]
fn every_bird_flies_bill_first_at_its_own_speed_and_banks_as_its_turn_asks() {
    for species in Species::ALL {
        let [slowest, fastest] = speeds(species);
        for (number, flight) in visits(species).enumerate() {
            for three in flown(&flight).windows(3) {
                let [before, now, after] = [three[0], three[1], three[2]];
                let east = (after.at[0] - before.at[0]) / (2.0 * FINELY);
                let north = (after.at[1] - before.at[1]) / (2.0 * FINELY);
                let speed = east.hypot(north);
                let said = || format!("{species:?} visit {number}: {speed} m/s, {now:?}");
                assert!(
                    (slowest - 0.05..fastest + 0.05).contains(&speed),
                    "{}",
                    said()
                );
                // the way it goes is the way its bill points: never sideways, never backwards
                let (sin, cos) = now.heading.sin_cos();
                assert!((east * cos + north * sin) / speed > 0.999, "{}", said());
                // a gull rolls level in the last second of its circle, before its turn has stopped
                let rolling_out = |now: &flight::Flying| now.flapping > 0.0 && now.flapping < 1.0;
                if species == Species::HerringGull && three.iter().any(rolling_out) {
                    continue;
                }
                let turn = (after.heading - before.heading) / (2.0 * FINELY);
                let asked = (speed * turn / flight::GRAVITY).atan();
                assert!((now.bank - asked).abs() < 0.06, "{asked}: {}", said());
                assert!(now.bank.abs() < 35_f64.to_radians(), "{}", said());
                // it rolls into a turn and out of it
                assert!((after.bank - now.bank).abs() < FINELY, "{}", said());
            }
        }
    }
}

#[test]
fn no_bird_pops_or_snaps_from_one_way_of_flying_to_another() {
    for species in Species::ALL {
        for (number, flight) in visits(species).enumerate() {
            let flown = flown(&flight);
            let (first, last) = (flown[0], flown[flown.len() - 1]);
            assert!(first.seen < 0.1 && last.seen < 0.1, "{species:?} {number}");
            for two in flown.windows(2) {
                let [now, next] = [two[0], two[1]];
                let said = || format!("{species:?} visit {number}: {now:?} {next:?}");
                assert!((next.seen - now.seen).abs() < 0.1, "{}", said());
                // the wingbeat is taken up and let go, and the wing spread, over a few tenths of a second
                assert!((next.flapping - now.flapping).abs() < 0.35, "{}", said());
                assert!((next.spread - now.spread).abs() < 0.1, "{}", said());
                assert!((next.at[2] - now.at[2]).abs() < 2.0 * FINELY, "{}", said());
                // while the wings beat they keep their own time
                if now.flapping.min(next.flapping) > 0.05 {
                    assert!((next.beat - now.beat - FINELY).abs() < 1e-6, "{}", said());
                }
            }
        }
    }
}

#[test]
fn a_wingbeat_is_as_fast_as_the_birds_own() {
    // wingbeats a second: the gull's counted in the field (The Condor 50), the crow's the rook's (Ling and
    // others 2018, 3.4 ± 0.4), the buzzard's and the stork's by Pennycuick's equation; see the README
    for (species, rate) in [
        (Species::HerringGull, 2.5),
        (Species::Buzzard, 3.4),
        (Species::CarrionCrow, 3.4),
        (Species::WhiteStork, 2.9),
    ] {
        let beat = rigged(species).clip("Flap").unwrap().seconds();
        assert!((1.0 / beat - rate).abs() < 0.1, "{species:?}: {beat}");
    }
}

/// Of a flight as it is first flown: the share of it the wings beat, and the share they are spread in.
fn shares(flown: &[flight::Flying]) -> [f64; 2] {
    let many = flown.len() as f64;
    [
        flown.iter().filter(|now| now.flapping > 0.5).count() as f64 / many,
        flown.iter().filter(|now| now.spread > 0.5).count() as f64 / many,
    ]
}

#[test]
fn a_buzzard_and_a_stork_soar_a_crow_and_a_leaving_gull_beat_their_way() {
    for species in Species::ALL {
        for (number, flight) in visits(species).step_by(2).enumerate() {
            let flown = flown(&flight);
            let [beating, spread] = shares(&flown);
            let round = flown[flown.len() - 1].heading - flown[0].heading;
            let highest = flown.iter().map(|now| now.at[2]).fold(f64::MIN, f64::max);
            let said = || format!("{species:?} {number}: {beating} {spread} {round}");
            match species {
                Species::HerringGull => {}
                Species::Buzzard | Species::WhiteStork => {
                    let Habit::Soars(soaring) = species.form().habit else {
                        panic!("it soars");
                    };
                    // round and round, then away
                    assert!(
                        round.abs() > 0.9 * soaring.turns[0] * std::f64::consts::TAU,
                        "{}",
                        said()
                    );
                    assert!(spread > 0.4, "{}", said());
                    // hardly a wingbeat for a buzzard; a stork takes a few between thermals
                    let most = if species == Species::Buzzard {
                        0.1
                    } else {
                        0.2
                    };
                    assert!(beating < most, "{}", said());
                    // it climbs as it circles and comes down as it glides off
                    assert!(highest > flown[0].at[2] + 5.0, "{}", said());
                    assert!(highest > flown[flown.len() - 1].at[2] + 3.0, "{}", said());
                }
                Species::CarrionCrow => {
                    // it never soars, and holds its way with small changes of course
                    assert!(beating > 0.98 && spread == 0.0, "{}", said());
                    for now in &flown {
                        assert!((now.heading - flown[0].heading).abs() < 0.65, "{}", said());
                        assert!((now.at[2] - flown[0].at[2]).abs() < 1e-9, "{}", said());
                    }
                }
            }
        }
    }
}

#[test]
fn a_bird_that_is_made_to_leave_flies_as_it_did_until_then() {
    for species in Species::ALL {
        let flight = visits(species).next().unwrap();
        for share in [0.05, 0.4, 0.7, 0.95] {
            let into = share * flight.lasts();
            let leaving = flight.leaving_from(into);
            for step in 0..20 {
                let seconds = into * f64::from(step) / 20.0;
                let [was, is] = [&flight, &leaving].map(|flight| flight.at(seconds, STILL));
                let (was, is) = (was.unwrap(), is.unwrap());
                let apart = (was.at[0] - is.at[0]).hypot(was.at[1] - is.at[1]);
                assert!(apart < 0.05, "{species:?} {share} {seconds}: {apart}");
            }
        }
    }
}

#[test]
fn a_birds_model_is_light_and_as_wide_as_the_living_bird() {
    for species in Species::ALL {
        let form = species.form();
        let rigged = rigged(species);
        assert!(rigged.model.triangles.len() <= 800, "{species:?}");
        assert!(
            form.model.len() < 500_000,
            "{species:?}: {}",
            form.model.len()
        );
        let across = rigged.model.points.iter().map(|point| point.position[0]);
        let width = across.clone().fold(f32::MIN, f32::max) - across.fold(f32::MAX, f32::min);
        assert!(
            (f64::from(width) / form.span - 1.0).abs() < 0.03,
            "{species:?}: {width}"
        );
        let soars = matches!(form.habit, Habit::Soars(_));
        assert_eq!(rigged.clip("Soar").is_some(), soars, "{species:?}");
    }
}

#[test]
fn a_stork_put_up_on_open_ground_runs_lifts_off_into_the_wind_and_stands_on_its_place_again() {
    const FROM: [f64; 3] = [3.0, 4.0, 2.0];
    const STEP: f64 = 0.05;
    // still air, and a wind from the north
    for wind in [STILL, [0.0, -5.0]] {
        let wish = outing::Wish {
            from: FROM,
            places: &[[20.0, -10.0, 2.0]],
            wind,
            person: Some([3.0, -30.0]),
            size: 1.0,
            higher: 0.0,
            firm: &|_| true,
            over: &|_| [2.0, 0.0],
            free: &|_, _| true,
        };
        let outing =
            outing::Outing::plan(Species::WhiteStork, &wish).expect("nothing is in its way");
        assert_eq!((outing.leaves(), outing.lands()), (FROM, wish.places[0]));
        if wind != STILL {
            let off_the_wind = (outing.leaves_on().sin()).acos().to_degrees();
            assert!(
                off_the_wind < 46.0,
                "it runs off {off_the_wind} degrees off the wind"
            );
        }
        let lasts = outing.asks_at(0) + outing.comes_down_in();
        let mut before = outing.at(0.0, 0);
        assert_eq!((before.feet, before.standing), (FROM, 1.0));
        let mut highest: f64 = 0.0;
        for step in 1..=(lasts / STEP) as usize {
            let into = step as f64 * STEP;
            let now = outing.at(into, 0);
            let [east, north, up] = [0, 1, 2].map(|axis| now.feet[axis] - before.feet[axis]);
            assert!(
                east.hypot(north) < 17.0 * STEP && up.abs() < 2.6 * STEP,
                "{into}"
            );
            assert!(now.standing.max(now.flying.seen) == 1.0, "{into}");
            highest = highest.max(now.feet[2]);
            if now.afoot.runs == 1.0 && now.flying.seen > 0.0 {
                // its soles are on the ground, or a foot of a stride off it
                let aloft = Aloft {
                    species: Species::WhiteStork,
                    moment: now,
                    into,
                    size: 1.0,
                    coat: 1.0,
                };
                let drawn = flying(&[], &Sky::default(), &[aloft], into, wind).drawn;
                let lowest = drawn[0]
                    .1
                    .iter()
                    .map(|point| point.position[2])
                    .fold(f32::MAX, f32::min);
                assert!((1.9..2.15).contains(&lowest), "{lowest} at {into}");
            }
            before = now;
        }
        assert!(highest > 12.0, "it climbs to {highest}");
        let down = outing.at(lasts, 0);
        assert_eq!((down.feet, down.standing), (outing.lands(), 1.0));
    }
}

/// The flight of a stork put up on open ground, in a wind, if there is one.
fn put_up(wind: [f64; 2], place: [f64; 3]) -> Option<Outing> {
    let wish = outing::Wish {
        from: [0.0; 3],
        places: &[place],
        wind,
        person: None,
        size: 1.0,
        higher: 0.0,
        firm: &|_| true,
        over: &|_| [0.0, 0.0],
        free: &|_, _| true,
    };
    Outing::plan(Species::WhiteStork, &wish)
}

/// Every flight's bill points the way the bird goes through the air: with no wind along its way over the ground, and in a
/// wind off it by the angle whose sine is the wind across its way over its speed through the air.
#[test]
fn a_stork_points_as_far_into_a_crosswind_as_holds_it_on_its_way() {
    const STEP: f64 = 0.05;
    let grounded = Species::WhiteStork.form().grounded.unwrap();
    let mut across_most: f64 = 0.0;
    for speed in [0.0, 4.0, 8.0] {
        for part in 0..12 {
            let blows = f64::from(part) / 12.0 * std::f64::consts::TAU;
            let wind = [speed * blows.cos(), speed * blows.sin()];
            let outing = put_up(wind, [15.0, -10.0, 0.0]).expect("nothing is in its way");
            let rounds = part % 3;
            let lasts = outing.asks_at(rounds) + outing.comes_down_in();
            let mut last = outing.at(0.0, rounds).flying.heading;
            for step in 1..(lasts / STEP) as usize {
                let into = step as f64 * STEP;
                let [before, now, after] =
                    [-0.01, 0.0, 0.01].map(|off| outing.at(into + off, rounds));
                let way = [0, 1].map(|axis| after.feet[axis] - before.feet[axis]);
                let goes = way[1].atan2(way[0]);
                let off = turned(goes, now.flying.heading);
                let what = format!("wind {speed} to {blows:.1}, at {into:.2} s: {off:.3}");
                assert!(
                    turned(last, now.flying.heading).abs() < 75f64.to_radians() * STEP,
                    "spins, {what}"
                );
                last = now.flying.heading;
                let flies = [-2.1, 2.1].map(|off| outing.flies(into + off, rounds));
                if !outing.flies(into, rounds) || speed == 0.0 {
                    // on its feet, or in still air
                    let still = way[0].hypot(way[1]) < 1e-3;
                    assert!(still || off.abs() < 0.01, "{what}");
                } else if flies == [true, true] {
                    let across = wind[0] * goes.sin() - wind[1] * goes.cos();
                    // at one of its speeds through the air, from a circle's to a climb's, or changing between them
                    let [most, least] = [grounded.circles_at, grounded.climbs_at]
                        .map(|air| (across.abs() / air).asin());
                    assert!(
                        (least - 0.03..most + 0.03).contains(&(off * across.signum())),
                        "{across:.2} m/s across it, {least:.3} to {most:.3}, {what}"
                    );
                    if across.abs() > 7.9 && now.flying.bank.abs() < 0.01 {
                        across_most = across_most.max(off.abs().to_degrees());
                    }
                }
            }
        }
    }
    // 8 m/s straight across a bird that flies at 11
    let worked_out = (8.0f64 / 11.0).asin().to_degrees();
    assert!(
        (across_most - worked_out).abs() < 1.5,
        "{across_most} degrees"
    );
}

/// The turn from one heading to another the short way round, in radians.
fn turned(from: f64, to: f64) -> f64 {
    use std::f64::consts::{PI, TAU};
    (to - from + PI).rem_euclid(TAU) - PI
}
