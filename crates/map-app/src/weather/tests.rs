//! The weather over many days of many seeds: that its parts agree, that nothing in it is outside what is
//! published, and that nothing jumps.

use super::kinds::Kind;
use super::over_time::NO_RAIN_UNDER;
use super::*;
use crate::extent::page_of;
use crate::geometry::MetreRect;
use atrium_tiles::TileMap;

const SEEDS: u64 = 40;
const DAYS: u32 = 30;

fn at(seed: u64, day: u32, hour: f64) -> Weather {
    weather_at(Moment { seed, day, hour }, &Pins::default(), A_USUAL_MAP)
}

/// Every hour of the days, one after the other, seed by seed.
fn courses() -> impl Iterator<Item = (u64, Vec<Weather>)> {
    (0..SEEDS).map(|seed| {
        let hours = (0..DAYS * 24)
            .map(|hour| at(seed, hour / 24, f64::from(hour % 24)))
            .collect();
        (seed, hours)
    })
}

#[test]
fn the_parts_of_the_weather_agree_at_every_hour() {
    let (mut hours, mut raining, mut foggy, mut dewy) = (0, 0, 0, 0);
    for (seed, course) in courses() {
        for (hour, weather) in course.iter().enumerate() {
            let when = format!(
                "seed {seed}, day {}, {}:00: {weather:?}",
                hour / 24,
                hour % 24
            );
            hours += 1;
            if weather.rain() > 0.0 {
                raining += 1;
                assert!(
                    weather.cover() > NO_RAIN_UNDER,
                    "rain from too little cloud, {when}"
                );
            }
            if weather.fog_depth() > 0.0 || weather.fog_extinction() > 0.0 {
                assert!(weather.wind().speed() < 4.0, "fog in a wind, {when}");
                assert!(weather.spread() < 2.5, "fog in dry air, {when}");
            }
            foggy += usize::from(weather.fog_extinction() > 0.0 && weather.visibility() < 1000.0);
            dewy += usize::from(weather.dew() > 0.01);
        }
    }
    println!("{hours} hours: {raining} with rain, {foggy} with fog, {dewy} with dew");
    // each is there, and none of them most of the time
    for (count, least, most) in [(raining, 0.05, 0.3), (foggy, 0.02, 0.2), (dewy, 0.05, 0.3)] {
        let share = f64::from(count as u32) / f64::from(hours);
        assert!((least..most).contains(&share), "{share}");
    }
}

#[test]
fn there_is_no_dew_after_an_overcast_or_a_windy_night() {
    let (mut nights, mut with_dew, mut most) = (0, 0, 0.0f64);
    for seed in 0..SEEDS {
        for day in 1..DAYS {
            let night: Vec<Weather> = (0..32)
                .map(|quarter| {
                    Moment {
                        seed,
                        day: day - 1,
                        hour: 20.0,
                    }
                    .later(0.25 * f64::from(quarter))
                })
                .map(|moment| weather_at(moment, &Pins::default(), A_USUAL_MAP))
                .collect();
            let sunrise = night[night.len() - 1];
            nights += 1;
            with_dew += usize::from(sunrise.dew() > 0.02);
            most = most.max(sunrise.dew());
            let covered = night.iter().all(|weather| weather.cover() > 0.8);
            let windy = night.iter().all(|weather| weather.wind().speed() > 4.0);
            if covered || windy {
                assert!(
                    sunrise.dew() < 1.0e-9,
                    "seed {seed}, day {day}: {}",
                    sunrise.dew()
                );
            }
            // and a morning's sun takes it all
            assert!(at(seed, day, 14.0).dew() < 1.0e-9, "seed {seed}, day {day}");
        }
    }
    println!("{nights} nights: {with_dew} with dew at sunrise, the most {most:.2} mm");
    // over 0.5 mm is rare (`docs/realistic-weather-research.md`)
    assert!(with_dew > nights / 10 && most < 0.5);
}

#[test]
fn a_clear_calm_night_gives_dew_that_the_sun_takes_in_the_morning_and_shade_keeps() {
    let (mut nights, mut dewed, mut all, mut in_shade_at_six) = (0u32, 0u32, 0.0f64, 0u32);
    for seed in 0..SEEDS {
        for day in 1..DAYS {
            let calm_and_clear = (0..16).all(|quarter| {
                let moment = Moment {
                    seed,
                    day: day - 1,
                    hour: 23.0,
                }
                .later(0.25 * f64::from(quarter + 4));
                let weather = weather_at(moment, &Pins::default(), A_USUAL_MAP);
                weather.cover() < 0.2 && weather.wind().speed() < 2.0
            });
            // (the first of June's sun rises at about 3:50)
            let sunrise = at(seed, day, 4.0);
            if !calm_and_clear || sunrise.rain() > 0.0 {
                continue;
            }
            nights += 1;
            dewed += u32::from(sunrise.dew() >= 0.05);
            all += sunrise.dew();
            in_shade_at_six += u32::from(at(seed, day, 6.0).shade_dew() >= 0.02);
            // the sun has taken it within three hours of rising, and no sooner than one
            assert!(at(seed, day, 7.0).dew() < 0.02, "seed {seed}, day {day}");
            // a thin dew of a dry night is soon gone
            assert!(
                sunrise.dew() < 0.08 || at(seed, day, 4.75).dew() >= 0.5 * sunrise.dew(),
                "seed {seed}, day {day}"
            );
        }
    }
    let mean = all / f64::from(nights);
    println!(
        "{nights} clear calm nights: {dewed} with 0.05 mm or more at sunrise, {mean:.3} mm on average, \
         {in_shade_at_six} still with dew in shade at six"
    );
    assert!(f64::from(dewed) > 0.6 * f64::from(nights));
    // the mean measured on grass is 0.14 mm (Jacobs and others 2006; HESS 23, 1179)
    assert!((0.06..0.22).contains(&mean), "{mean}");
    assert!(f64::from(in_shade_at_six) > 0.6 * f64::from(nights));
}

#[test]
fn shade_keeps_at_least_the_dew_the_sun_has_left() {
    for (seed, course) in courses() {
        for (hour, weather) in course.iter().enumerate() {
            assert!(
                weather.shade_dew() >= weather.dew(),
                "seed {seed}, hour {hour}: {weather:?}"
            );
        }
    }
}

/// The most a value changes from one hour to the next, each named with what makes it.
const MOST_AN_HOUR: [(Quantity, f64); 15] = [
    // a cold front's squall, a shower's gust and a thunderstorm's gust front
    (Quantity::WindSpeed, 7.0),
    (Quantity::Gustiness, 0.9),
    // a shower's cloud comes over
    (Quantity::CloudCover, 0.75),
    // the sky lowering ahead of a warm front
    (Quantity::CloudBase, 1000.0),
    (Quantity::CloudHeaped, 0.7),
    // a thunderstorm's burst
    (Quantity::Rain, 50.0),
    // it comes from beyond the horizon and is gone there
    (Quantity::Thunder, 1.0),
    (Quantity::Showery, 1.0),
    // a thunderstorm's cold air, late on a hot day
    (Quantity::Temperature, 9.0),
    (Quantity::Humidity, 0.4),
    // the day of sea fog joined to another, and the bank coming in or going out
    (Quantity::SeaFog, 0.6),
    (Quantity::FogFront, 4000.0),
    (Quantity::Dew, 0.25),
    (Quantity::ShadeDew, 0.25),
    // dry land is wet through within two minutes of a thunderstorm's burst
    (Quantity::Wetness, 1.5),
];

#[test]
fn every_value_is_in_its_range_and_none_jumps() {
    let mut most = [0.0f64; Quantity::COUNT];
    let mut turned = 0.0f64;
    for (seed, course) in courses() {
        for (hour, weather) in course.iter().enumerate() {
            let when = format!("seed {seed}, hour {hour}");
            for quantity in Quantity::ALL {
                let value = weather.value(quantity);
                assert_eq!(quantity.checked(value), Ok(value), "{when}: {quantity:?}");
            }
            // an early summer on the Dutch coast, with a hot day now and then
            assert!((7.0..=30.0).contains(&weather.temperature()), "{when}");
            assert!(weather.wind().speed() < 20.0, "{when}: {}", weather.wind());
            assert!(
                weather.rain_beside_the_storm() < 18.5,
                "{when}: {}",
                weather.rain()
            );
            assert!(
                weather.visibility() >= 90.0,
                "{when}: {}",
                weather.visibility()
            );
            let Some(next) = course.get(hour + 1) else {
                continue;
            };
            for quantity in Quantity::ALL {
                let change = (next.value(quantity) - weather.value(quantity)).abs();
                most[quantity as usize] = most[quantity as usize].max(change);
            }
            let blows = [weather, next].map(|weather| {
                let wind = weather.wind();
                wind.towards().map(|part| part * wind.speed())
            });
            turned = turned.max((blows[0][0] - blows[1][0]).hypot(blows[0][1] - blows[1][1]));
        }
    }
    for (quantity, bound) in MOST_AN_HOUR {
        let change = most[quantity as usize];
        println!(
            "{:<12} changes by at most {change:.2} an hour",
            quantity.name()
        );
        assert!(change <= bound, "{} by {change}", quantity.name());
    }
    println!("the wind, its turn and its speed together, by at most {turned:.1} m/s an hour");
    // the veer at a cold front, or at a gust front
    assert!(turned < 17.0, "{turned}");
}

#[test]
fn a_second_later_is_nearly_the_same_through_every_join() {
    let second = 1.0 / 3600.0;
    for seed in 0..8 {
        for step in 1..DAYS * 24 * 6 {
            let now = Moment {
                seed,
                day: 0,
                hour: 0.0,
            }
            .later(f64::from(step) / 6.0 - second / 2.0 + second);
            let [here, next] = [now.later(-second), now]
                .map(|moment| weather_at(moment, &Pins::default(), A_USUAL_MAP));
            for (quantity, bound) in MOST_AN_HOUR {
                let change = (next.value(quantity) - here.value(quantity)).abs();
                // a shower comes in minutes, so for that while faster than its hour's change
                assert!(
                    change <= bound / 100.0,
                    "seed {seed}, {now:?}: {} by {change} in a second",
                    quantity.name()
                );
            }
        }
    }
}

#[test]
fn each_kind_of_day_comes_and_follows_as_the_sequence_says() {
    let mut days = [0; 5];
    for seed in 0..SEEDS {
        assert_eq!(
            sequence::around(seed, 0).map(|day| day.kind)[..2],
            [Kind::CalmHigh; 2]
        );
        for day in 0..i64::from(DAYS) {
            let [_, today, tomorrow] = sequence::around(seed, day);
            days[today.kind as usize] += 1;
            assert_eq!(
                sequence::around(seed, day + 1)[1],
                tomorrow,
                "a day is the same seen from the next"
            );
            let allowed = sequence::followed_by(today.kind)
                .iter()
                .any(|(kind, _)| *kind == tomorrow.kind);
            let same_spell = today.kind == tomorrow.kind && today.spell == tomorrow.spell;
            assert!(
                allowed || same_spell,
                "seed {seed}, day {day}: {today:?} {tomorrow:?}"
            );
        }
    }
    println!(
        "of {} days: {days:?} (high, depression, showery, sea fog, hot)",
        SEEDS * u64::from(DAYS)
    );
    // (a hot day is a rarer thing in an early summer on the coast)
    let [others @ .., hot] = days;
    assert!(
        others.iter().all(|count| *count > 80) && hot > 40,
        "{days:?}"
    );
}

#[test]
fn a_pinned_value_is_exactly_what_was_pinned() {
    for seed in 0..6 {
        for hour in 0..24 * 10 {
            let moment = Moment {
                seed,
                day: hour / 24,
                hour: f64::from(hour % 24),
            };
            for (index, quantity) in Quantity::ALL.into_iter().enumerate() {
                let [least, most] = match quantity {
                    Quantity::WindFrom | Quantity::StormFrom => [0.0, 359.0],
                    other => other.range(),
                };
                let share = 0.05 + 0.9 * index as f64 / Quantity::COUNT as f64;
                let value = least + (most - least) * share;
                let pins = Pins::default().with(quantity, value).unwrap();
                assert_eq!(
                    weather_at(moment, &pins, A_USUAL_MAP).value(quantity),
                    value
                );
            }
            let whole = weather_at(moment, &Pins::default(), A_USUAL_MAP);
            assert_eq!(weather_at(moment, &Pins::of(&whole), A_USUAL_MAP), whole);
        }
    }
}

#[test]
fn a_held_rain_closes_the_sky_and_a_held_clear_sky_lets_none_fall() {
    let raining = Pins::parse("rain=4").unwrap();
    let clear = Pins::parse("cloud_cover=0.2").unwrap();
    for hour in 0..24 * 12 {
        let moment = Moment {
            seed: 3,
            day: hour / 24,
            hour: f64::from(hour % 24),
        };
        assert_eq!(weather_at(moment, &raining, A_USUAL_MAP).cover(), 1.0);
        assert_eq!(weather_at(moment, &clear, A_USUAL_MAP).rain(), 0.0);
    }
}

#[test]
fn the_first_day_is_calm_and_fair() {
    for seed in 0..SEEDS {
        let noon = at(seed, 0, 12.0);
        assert!(
            noon.rain() == 0.0 && noon.cover() < 0.65,
            "seed {seed}: {noon}"
        );
        assert!(
            noon.wind().speed() < 6.5 && noon.visibility() > 9000.0,
            "seed {seed}: {noon:?}"
        );
    }
}

#[test]
fn fog_is_there_at_dawn_and_the_morning_burns_it_off_under_a_high() {
    let mut foggy = 0;
    for seed in 0..SEEDS {
        for day in (0..DAYS)
            .filter(|day| sequence::around(seed, i64::from(*day))[1].kind == Kind::CalmHigh)
        {
            let dawn = at(seed, day, 4.5);
            foggy += usize::from(dawn.visibility() < 1000.0);
            assert!(
                at(seed, day, 10.0).visibility() > 2000.0,
                "seed {seed}, day {day}"
            );
        }
    }
    println!("{foggy} mornings with fog under a high");
    assert!(foggy > 20);
}

#[test]
fn radiation_fog_is_thickest_after_sunrise_and_mostly_gone_within_hours_of_it() {
    // a June sun rises at 3:50 solar time
    let (mut mornings, mut at_sunrise, mut two_hours_on, mut four_hours_on) = (0, 0.0, 0.0, 0.0);
    for seed in 0..SEEDS {
        for day in (0..DAYS)
            .filter(|day| sequence::around(seed, i64::from(*day))[1].kind == Kind::CalmHigh)
        {
            let seen = |hour: f64| at(seed, day, hour).fog_extinction();
            let most = seen(4.5).max(seen(4.0));
            if most < 0.01 {
                continue;
            }
            mornings += 1;
            at_sunrise += most;
            two_hours_on += seen(6.0);
            four_hours_on += seen(8.0);
        }
    }
    let [sunrise, two, four] =
        [at_sunrise, two_hours_on, four_hours_on].map(|sum| sum / f64::from(mornings));
    println!("{mornings} foggy mornings: {sunrise:.4}, {two:.4} two hours on, {four:.4} four on");
    assert!(mornings > 20);
    assert!(
        two < 0.8 * sunrise && four < 0.15 * sunrise,
        "{sunrise} {two} {four}"
    );
}

#[test]
fn a_bank_off_the_sea_stays_into_the_morning_and_stands_off_the_coast_by_afternoon() {
    let mut days = 0;
    let mut morning = 0;
    for seed in 0..SEEDS {
        for day in
            (1..DAYS).filter(|day| sequence::around(seed, i64::from(*day))[1].kind == Kind::SeaFog)
        {
            let at_eight = at(seed, day, 8.0);
            let at_three = at(seed, day, 15.0);
            assert_eq!(
                (
                    at_eight.value(Quantity::SeaFog),
                    at_three.value(Quantity::SeaFog)
                ),
                (1.0, 1.0)
            );
            assert!(at_eight.value(Quantity::FogFront) > at_three.value(Quantity::FogFront));
            days += 1;
            morning += usize::from(at_eight.visibility() < 1000.0);
        }
    }
    println!("{days} days of fog off the sea, {morning} still foggy at 8");
    assert!(days > 30 && morning * 2 > days);
}

#[test]
fn a_thunderstorm_comes_at_a_cold_front_or_on_a_hot_damp_day_and_from_no_other() {
    let (mut storms, mut hot) = (0, 0);
    for (seed, course) in courses() {
        for (hour, weather) in course.iter().enumerate() {
            if weather.value(Quantity::Thunder) == 0.0 {
                continue;
            }
            let [_, today, _] = sequence::around(seed, (hour / 24) as i64);
            assert!(
                matches!(today.kind, Kind::Depression | Kind::HotAndHumid),
                "seed {seed}, hour {hour}: {today:?}"
            );
            assert!(today.storm().is_some());
            // its burst falls from a whole sky and through no fog
            let front = weather.value(Quantity::StormFront);
            if (-thunderstorm::BURST..0.0).contains(&front) {
                assert!(
                    weather.cover() > 0.95 && weather.fog_extinction() == 0.0,
                    "{weather:?}"
                );
            }
        }
        for day in 0..i64::from(DAYS) {
            let today = sequence::around(seed, day)[1];
            storms += usize::from(today.storm().is_some());
            hot += usize::from(today.storm().is_some() && today.kind == Kind::HotAndHumid);
        }
    }
    let days = SEEDS as f64 * f64::from(DAYS);
    println!("{storms} storms in {days} days, {hot} of them on a hot day");
    assert!((0.05..0.25).contains(&(storms as f64 / days)) && hot * 4 > storms);
}

/// Each storm of the days minute by minute, over the place its way is measured from.
#[test]
fn a_storm_passes_in_order_with_the_figures_that_were_measured() {
    let (mut passed, mut coolest, mut warmest) = (0, f64::INFINITY, 0.0_f64);
    for seed in 0..SEEDS {
        for day in 0..DAYS {
            let Some(storm) = sequence::around(seed, i64::from(day))[1].storm() else {
                continue;
            };
            let minutes: Vec<Weather> = (0..240)
                .map(|minute| {
                    Moment {
                        seed,
                        day,
                        hour: storm.hour,
                    }
                    .later((f64::from(minute) - 60.0) / 60.0)
                })
                .map(|moment| weather_at(moment, &Pins::default(), A_USUAL_MAP))
                .collect();
            let when = format!("seed {seed}, day {day}");
            let front = |weather: &Weather| weather.value(Quantity::StormFront);
            let gust = minutes
                .iter()
                .position(|now| front(now) < thunderstorm::GUST_FRONT)
                .unwrap();
            let rain = minutes.iter().position(|now| front(now) < 0.0).unwrap();
            assert!((3..=7).contains(&(rain - gust)), "{when}: {gust} {rain}");
            // the wind has jumped and veered and the air cooled when the rain comes
            let [before, after] = [&minutes[gust - 1], &minutes[rain + 2]];
            let drop = before.temperature() - after.temperature();
            (coolest, warmest) = (coolest.min(drop), warmest.max(drop));
            assert!((2.0..=8.0).contains(&drop), "{when}: {drop}");
            assert!(after.wind().speed() > before.wind().speed(), "{when}");
            let heavy = 0.5 * 50.0 * storm.strength;
            let burst = minutes.iter().filter(|now| now.rain() > heavy).count();
            assert!((10..=21).contains(&burst), "{when}: {burst}");
            let later = &minutes[rain + burst + 10];
            assert!(
                later.rain() > 0.0 && later.rain() < heavy,
                "{when}: {later}"
            );
            passed += 1;
        }
    }
    println!("{passed} storms, the air {coolest:.1} to {warmest:.1} degrees cooler");
    assert!(passed > 50);
}

#[test]
fn a_held_storm_brings_its_own_sky_and_a_held_sky_keeps_the_storm_away() {
    let held = Pins::parse("thunder=1").unwrap();
    let clear = Pins::parse("cloud_cover=0.1").unwrap();
    for hour in 0..24 * 12 {
        let moment = Moment {
            seed: 3,
            day: hour / 24,
            hour: f64::from(hour % 24),
        };
        let storm = weather_at(moment, &held, A_USUAL_MAP);
        assert!(
            storm.cover() == 1.0 && storm.rain() > 40.0 && storm.value(Quantity::Showery) == 1.0
        );
        let calm = weather_at(moment, &clear, A_USUAL_MAP);
        assert_eq!((calm.value(Quantity::Thunder), calm.rain()), (0.0, 0.0));
    }
    let raining = Pins::parse("rain=2,cloud_cover=1,showery=0").unwrap();
    assert_eq!(raining.under(&held), held);
    let ended = held.under(&clear).still();
    assert_eq!((ended.value(Quantity::Thunder), ended.cover()), (0.0, 0.1));
}

/// The ground of a map of so many tiles, which is not laid out.
fn ground_of([columns, rows]: [usize; 2]) -> MetreRect {
    let text = vec![vec!["pa"; columns].join(" "); rows].join("\n");
    page_of(&TileMap::parse(&text).unwrap())
}

/// Maps of many sizes: a usual one, the largest square one that can be started, the longest ones, and one larger than
/// any that is started.
fn grounds() -> [MetreRect; 6] {
    [
        [30, 26],
        [100, 100],
        [200, 50],
        [20, 500],
        [1000, 10],
        [200, 200],
    ]
    .map(ground_of)
}

/// While the weather has no rain none falls on any place of the map it is over, and where some falls there is cloud.
/// Says whether there is rain.
fn rain_is_said(weather: &Weather, drifted: f32, when: &dyn Fn() -> String) -> bool {
    let drift = [731.0, -419.0, 877.0, -503.0].map(|metres| metres * drifted);
    let showers = Showers::of(weather, drift);
    let map = weather.over();
    let most = (0..25)
        .map(|at| [at % 5, at / 5].map(|along| f64::from(along) / 4.0))
        .map(|[east, north]| {
            [
                map.west + east * map.width(),
                map.south + north * map.height(),
            ]
        })
        .map(|[east, north]| showers.rain_at([east, north, 0.0]))
        .fold(0.0, f64::max);
    if weather.rain() > 0.0 {
        assert!(
            weather.cover() > NO_RAIN_UNDER || most == 0.0,
            "rain from too little cloud, {}: {weather:?}",
            when()
        );
    } else {
        assert_eq!(most, 0.0, "{}: {weather:?}", when());
    }
    weather.rain() > 0.0
}

/// On the storms of the days, minute by minute from before their gust front until they are gone, and on the days between.
#[test]
fn no_rain_falls_on_a_place_while_the_weather_has_none() {
    let grounds = grounds();
    let mut said = [0, 0];
    for seed in 0..SEEDS {
        for day in 0..DAYS {
            for hour in (0..24).step_by(3) {
                let weather = at(seed, day, f64::from(hour));
                let when = || format!("seed {seed}, day {day}, {hour}:00");
                said[usize::from(rain_is_said(&weather, hour as f32, &when))] += 1;
            }
            let Some(storm) = sequence::around(seed, i64::from(day))[1].storm() else {
                continue;
            };
            for minute in 0..150 {
                let moment = Moment {
                    seed,
                    day,
                    hour: storm.hour,
                }
                .later((f64::from(minute) - 15.0) / 60.0);
                let over = grounds[minute as usize % grounds.len()];
                let weather = weather_at(moment, &Pins::default(), over);
                let when = || format!("{moment:?}");
                said[usize::from(rain_is_said(&weather, minute as f32, &when))] += 1;
            }
        }
    }
    println!("{said:?} moments without rain and with");
    assert!(said.iter().all(|moments| *moments > 3000), "{said:?}");
}

/// On storms that a hand holds on their way from every side, closely where their rain begins and where it ends, in a
/// strong wind that leans the drops far.
#[test]
fn no_rain_falls_on_a_corner_of_a_map_of_any_size_while_the_weather_has_none() {
    let mut said = [0, 0];
    let fronts = || {
        let before = (0..32_000).step_by(500);
        let over = (-36_000..0).step_by(6000);
        before.chain(over).chain((-60_000..-36_000).step_by(500))
    };
    for over in grounds() {
        for from in (15..360).step_by(45) {
            for front in fronts() {
                for rain in ["", ",rain=0"] {
                    if !rain.is_empty() && front % 2000 != 0 {
                        continue;
                    }
                    let pins = format!(
                        "wind_speed=14,cloud_base=1500,thunder=1,storm_front={front},storm_from={from}{rain}"
                    );
                    let weather = Pins::parse(&pins).unwrap().still_over(over);
                    let drifted = front as f32 / 250.0;
                    said[usize::from(rain_is_said(&weather, drifted, &|| pins.clone()))] += 1;
                }
            }
        }
    }
    println!("{said:?} moments without rain and with");
    assert!(said.iter().all(|moments| *moments > 1000), "{said:?}");
}

/// A map whose far corners a storm's rain has not reached is told of none, however large it is: the rain is said from
/// within some kilometres of the first drops.
#[test]
fn the_rain_of_a_storm_is_not_said_long_before_it_falls() {
    for size in [[30, 26], [100, 100], [1000, 10]] {
        let over = ground_of(size);
        let told = |front: i32| {
            let pins = format!("thunder=1,storm_from=270,storm_front={front}");
            Pins::parse(&pins).unwrap().still_over(over).rain() > 0.0
        };
        // from the west the first place is the map's west side
        let first = 500.0 - over.west;
        let said = (0..32_000).rev().step_by(50).find(|front| told(*front));
        let early = f64::from(said.unwrap()) - first;
        assert!((0.0..1500.0).contains(&early), "{size:?}: {early}");
    }
}
