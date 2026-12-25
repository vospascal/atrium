//! Lightning and its thunder. The flashes of a stretch of time are worked out from the seed and that time alone: when
//! each comes, where in the storm's cell, whether it reaches the ground and when each of its strokes is. Thunder is
//! an event that follows from a flash and a listener's place. Nothing of it is drawn or heard here.
//!
//! The time is the world's own in seconds (`clock.rs`), not the day's: a flash lasts as long as it does however fast
//! the day's clock runs.

use std::fmt::Write;

use super::bolt::{self, Bolt};
use super::chance::{eased, Chance};
use super::thunderstorm::{Thunderstorm, BURST, MEASURED_FROM};
use super::Weather;
use crate::wind::Wind;

/// The speed of sound that thunder is timed by, and how far it is heard (NWS), in metres.
const SOUND_METRES_PER_SECOND: f64 = 343.0;
pub const HEARD_METRES: f64 = 16_000.0;

/// The flashes a minute of the lightest storm that has any, and of the heaviest. **Not a confirmed figure**: the
/// research gives 1 to 10 for an ordinary storm of north-west Europe from general knowledge, with no source.
pub const FLASHES_A_MINUTE: [f64; 2] = [1.0, 10.0];
/// A storm less heavy than this, one that grows or dies, has none.
const FLASHES_FROM: f64 = 0.3;
/// In each of these many seconds of time there is one flash or none: more often than the most there are.
const TURN: f64 = 3.0;
/// The share of the flashes that reach the ground, at about 53 degrees north: a quarter over the world and half
/// near 60 degrees.
const REACH_THE_GROUND: f64 = 0.5;

/// How many return strokes a flash has: 3 or 4 as a rule. The share of the flashes with 2, 3, 4 and 5 of them, by eye.
const STROKES: [(usize, f64); 4] = [(2, 0.12), (3, 0.40), (4, 0.36), (5, 0.12)];
const MOST_STROKES: usize = 5;
/// The time from one stroke to the next, and from the first to the end of the last one's light, in seconds.
const STROKES_APART: [f64; 2] = [0.040, 0.050];
const LASTS: [f64; 2] = [0.2, 0.5];
/// The least of its light that a flash's last stroke is given.
const LAST_STROKE: f64 = 0.04;
/// A stroke's light is down to 1/e in this many seconds: the stroke itself is some 65 millionths of one, which no
/// frame shows; what is seen is the channel and the eye's own time. By eye.
const DIES_IN: f64 = 0.055;

/// Flashes are from this far ahead of the rain's edge to the burst's end, more of them towards the front, and this
/// far to either side of the middle line, in metres. By eye.
const AHEAD: f64 = 800.0;
const ASIDE: f64 = 3800.0;
/// How high a flash that stays in the cloud is, in metres. By eye: the charges lie at some kilometres.
const IN_THE_CLOUD: f64 = 2500.0;

/// What is kept of the flashes that were: until the last thunder of them is past its limit.
const KEPT_SECONDS: f64 = HEARD_METRES / SOUND_METRES_PER_SECOND + 1.0;

/// The most seconds of flashes to come that `lightning_to_come` tells.
pub const MOST_TOLD_SECONDS: f64 = 3600.0;

/// A flash of lightning.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flash {
    /// When its first stroke is, in seconds of the world's time.
    pub at: f64,
    /// Where it is, metres east and north.
    pub place: [f64; 2],
    /// Whether it reaches the ground. One that does not lights the cloud from inside.
    pub to_the_ground: bool,
    /// How long it is seen, in seconds.
    pub lasts: f64,
    /// Its own number, for its shape.
    pub number: u64,
    strokes: [(f64, f64); MOST_STROKES],
    count: usize,
}

/// The thunder of a flash as a listener hears it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Thunder {
    /// When its first sound arrives, in seconds of the world's time, and how long after the flash.
    pub at: f64,
    pub delay: f64,
    /// How far off the flash was, in metres, and the compass bearing it is heard from.
    pub distance: f64,
    pub bearing_degrees: f64,
}

/// How many flashes a minute a storm of `strength` has.
pub(super) fn flashes_a_minute(strength: f64) -> f64 {
    if strength < FLASHES_FROM {
        return 0.0;
    }
    let [least, most] = FLASHES_A_MINUTE;
    least + (most - least) * ((strength - FLASHES_FROM) / (1.0 - FLASHES_FROM)).min(1.0)
}

/// The flashes of `storm` in the world of `seed` that begin after `from` and no later than `to`, in order.
pub(super) fn flashes(
    seed: u64,
    storm: &Thunderstorm,
    from: f64,
    to: f64,
) -> impl Iterator<Item = Flash> {
    let storm = *storm;
    let chance = Chance::new(seed).of(-7);
    let turns = (from / TURN).floor() as i64..=(to / TURN).floor() as i64;
    let share = flashes_a_minute(storm.strength) * TURN / 60.0;
    turns
        .filter_map(move |turn| {
            let own = chance.of(turn);
            // (a flash is over before the next can begin)
            let at = TURN * turn as f64 + own.between(0.0, TURN - LASTS[1], 1);
            (own.share(0) < share).then(|| flash(own, turn, at, &storm))
        })
        .filter(move |flash| flash.at > from && flash.at <= to)
}

fn flash(own: Chance, turn: i64, at: f64, storm: &Thunderstorm) -> Flash {
    let mut left = own.share(2);
    let count = STROKES
        .iter()
        .find(|(_, share)| {
            left -= share;
            left < 0.0
        })
        .map_or(3, |(count, _)| *count);
    let mut strokes = [(0.0, 0.0); MOST_STROKES];
    let mut when = 0.0;
    for (index, stroke) in strokes.iter_mut().enumerate().take(count) {
        let salt = 10 + index as i64;
        if index > 0 {
            when += own.of(salt).between(STROKES_APART[0], STROKES_APART[1], 0);
        }
        // the first is the brightest
        let bright = if index == 0 {
            1.0
        } else {
            own.of(salt).between(0.55, 0.9, 1)
        };
        *stroke = (when, bright);
    }
    let least = (when + LAST_STROKE).max(LASTS[0]);
    let ahead = AHEAD - (AHEAD + BURST) * own.share(4).powf(1.4);
    // more of them near the middle line
    let aside = ASIDE * (own.share(5) + own.share(6) - 1.0);
    Flash {
        at,
        place: storm.place([ahead, aside]),
        to_the_ground: own.share(3) < REACH_THE_GROUND,
        lasts: own.between(least, LASTS[1], 7),
        number: (turn as u64) ^ 0x5bd1_e995,
        strokes,
        count,
    }
}

impl Flash {
    /// When each of its strokes is, in seconds after the first.
    #[cfg(test)]
    pub fn strokes(&self) -> impl Iterator<Item = f64> + '_ {
        self.strokes[..self.count].iter().map(|(when, _)| *when)
    }

    /// How bright its light is at `seconds` of the world's time, 0 to 1: up at once with each stroke and dying away,
    /// so a stroke that falls between two frames is still seen in the second.
    pub fn light_at(&self, seconds: f64) -> f64 {
        let since = seconds - self.at;
        if !(0.0..self.lasts).contains(&since) {
            return 0.0;
        }
        let light = self.strokes[..self.count]
            .iter()
            .filter(|(when, _)| since >= *when)
            .map(|(when, bright)| bright * (-(since - when) / DIES_IN).exp())
            .fold(0.0, f64::max);
        // gone by its end and not cut off there
        light * (1.0 - eased(self.lasts - 0.5 * LAST_STROKE, self.lasts, since))
    }

    /// Its channel from the cloud's `base` to the `ground` under it, both heights in metres; none if it stays in the
    /// cloud.
    pub fn channel(&self, base: f64, ground: f64) -> Option<Bolt> {
        let [east, north] = self.place;
        self.to_the_ground
            .then(|| bolt::channel(self.number, [east, north, ground], base))
    }

    /// Its height over the ground where its sound comes from, in metres.
    pub fn height(&self) -> f64 {
        if self.to_the_ground {
            0.0
        } else {
            IN_THE_CLOUD
        }
    }

    /// Its thunder for a listener at a place, metres east and north; none too far off to be heard.
    pub fn thunder_at(&self, listener: [f64; 2]) -> Option<Thunder> {
        let [east, north] = [0, 1].map(|part| self.place[part] - listener[part]);
        let distance = east.hypot(north).hypot(self.height());
        let delay = distance / SOUND_METRES_PER_SECOND;
        (distance <= HEARD_METRES).then(|| Thunder {
            at: self.at + delay,
            delay,
            distance,
            bearing_degrees: east.atan2(north).to_degrees().rem_euclid(360.0),
        })
    }
}

/// The flashes that have been, as a world goes through its time: each is worked out once, when its moment comes, and
/// stands from then on where it was, for its light and for the thunder that is still on its way.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct Struck {
    until: Option<f64>,
    flashes: Vec<Flash>,
}

impl Struck {
    /// The world's time is now `seconds`, under `storm`. Time that was not lived through, back or far on, or of a
    /// world just made, is worked out from the storm as it is now.
    pub fn follow(&mut self, seed: u64, storm: Option<&Thunderstorm>, seconds: f64) {
        let lived = self
            .until
            .filter(|until| (seconds - KEPT_SECONDS..=seconds).contains(until));
        if lived.is_none() {
            self.flashes.clear();
        }
        self.until = Some(seconds);
        if let Some(storm) = storm {
            let from = lived.unwrap_or(seconds - KEPT_SECONDS);
            self.flashes.extend(flashes(seed, storm, from, seconds));
        }
        self.flashes
            .retain(|flash| flash.at > seconds - KEPT_SECONDS);
    }

    /// What has been is another storm's.
    pub fn forget(&mut self) {
        *self = Struck::default();
    }

    /// The flash that is alight at the time it has followed to, and how bright: the brightest where there are two.
    pub fn alight(&self) -> Option<(&Flash, f64)> {
        let now = self.until?;
        self.flashes
            .iter()
            .map(|flash| (flash, flash.light_at(now)))
            .filter(|(_, light)| *light > 0.0)
            .max_by(|one, other| one.1.total_cmp(&other.1))
    }

    /// The flashes whose thunder has not come to `listener` yet, with it.
    pub fn on_its_way(&self, listener: [f64; 2]) -> impl Iterator<Item = (&Flash, Thunder)> {
        let now = self.until.unwrap_or(f64::INFINITY);
        self.flashes.iter().filter_map(move |flash| {
            let thunder = flash.thunder_at(listener)?;
            (thunder.at > now).then_some((flash, thunder))
        })
    }
}

/// The flashes of `weather` in the world of `seed` in the `span` seconds after `seconds`, as text, each with its
/// thunder at `listener`; before them those that have been and are still to be heard.
pub(super) fn told(
    seed: u64,
    weather: &Weather,
    struck: &Struck,
    seconds: f64,
    span: f64,
    listener: [f64; 2],
) -> String {
    let [east, north] = listener;
    let Some(storm) = Thunderstorm::of(weather) else {
        return "no thunderstorm\n".into();
    };
    // (from the moment the flashes that have been were worked out to)
    let seconds = struck.until.unwrap_or(seconds);
    let mut text = format!(
        "{}, {:.1} flashes a minute, heard at {east:.0},{north:.0}, as it stands at {seconds:.1} s\n    time   flash to     strokes  where             off      bearing  thunder after\n",
        super::forecast::storm(weather),
        flashes_a_minute(storm.strength),
    );
    let mut line = |flash: &Flash| {
        let [east, north] = flash.place;
        let thunder = match flash.thunder_at(listener) {
            Some(thunder) => format!(
                "{:>4.1} km  {:>3.0} {:<3}  {:>5.1} s, at {:.1}",
                thunder.distance / 1000.0,
                thunder.bearing_degrees,
                Wind::new(1.0, thunder.bearing_degrees)
                    .unwrap_or_default()
                    .compass_point(),
                thunder.delay,
                thunder.at
            ),
            None => "too far to be heard".into(),
        };
        let _ = writeln!(
            text,
            "{:>8.2}   {:<11}  {:>5}    {:<16}  {thunder}",
            flash.at,
            if flash.to_the_ground {
                "the ground"
            } else {
                "the cloud"
            },
            flash.count,
            format!("{east:.0},{north:.0}"),
        );
    };
    for (flash, _) in struck.on_its_way(listener) {
        line(flash);
    }
    for flash in flashes(seed, &storm, seconds, seconds + span) {
        line(&flash);
    }
    text
}

/// The same for a world that has gone through no time: what the command line prints. A listener that is not said is
/// at the middle of a map of the usual size.
pub fn lightning_to_come(
    seed: u64,
    weather: &Weather,
    seconds: f64,
    span: f64,
    listener: Option<[f64; 2]>,
) -> String {
    let listener = listener.unwrap_or(MEASURED_FROM);
    told(seed, weather, &Struck::default(), seconds, span, listener)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: f64 = 86_400.0;

    fn storm(strength: f64) -> Thunderstorm {
        Thunderstorm::of(&Weather::of_storm(strength, -1500.0, 240.0)).unwrap()
    }

    fn many() -> Vec<Flash> {
        (0..10)
            .flat_map(|seed| flashes(seed, &storm(1.0), 0.0, 0.25 * DAY))
            .collect()
    }

    #[test]
    fn a_flash_is_in_the_burst_or_just_before_it_and_inside_the_cell() {
        let storm = storm(1.0);
        for flash in many() {
            let [ahead, aside] = storm.edge_distance(flash.place);
            assert!((-BURST - 1e-6..=AHEAD + 1e-6).contains(&ahead), "{ahead}");
            assert!(aside.abs() <= ASIDE + 1e-6, "{aside}");
        }
    }

    #[test]
    fn strokes_their_spacing_and_a_flash_s_length_are_as_published() {
        let flashes = many();
        let mut counts = [0; MOST_STROKES + 1];
        let mut grounded = 0;
        for flash in &flashes {
            let strokes: Vec<f64> = flash.strokes().collect();
            counts[strokes.len()] += 1;
            grounded += usize::from(flash.to_the_ground);
            assert_eq!(strokes[0], 0.0);
            for pair in strokes.windows(2) {
                let apart = pair[1] - pair[0];
                assert!((0.04 - 1e-9..=0.05 + 1e-9).contains(&apart), "{apart}");
            }
            assert!((0.2..=0.5).contains(&flash.lasts), "{}", flash.lasts);
            assert!(strokes[strokes.len() - 1] < flash.lasts);
        }
        let share = |count: usize| count as f64 / flashes.len() as f64;
        println!(
            "{} flashes, strokes {counts:?}, {:.2} to the ground",
            flashes.len(),
            share(grounded)
        );
        assert!(share(counts[3] + counts[4]) > 0.7);
        assert!((0.45..0.55).contains(&share(grounded)));
    }

    #[test]
    fn a_storm_flashes_one_to_ten_times_a_minute_and_a_dying_one_not_at_all() {
        for (strength, a_minute) in [(0.29, 0.0), (0.3, 1.0), (0.65, 5.5), (1.0, 10.0)] {
            let hours = 60.0;
            let count = flashes(4, &storm(strength), 0.0, hours * 3600.0).count() as f64;
            let rate = count / hours / 60.0;
            assert!(
                (rate - a_minute).abs() < 0.05 * a_minute + 1e-9,
                "{strength}: {rate}"
            );
        }
    }

    #[test]
    fn thunder_comes_after_the_way_it_has_to_go_and_is_not_heard_too_far_off() {
        let (mut heard, mut lost) = (0, 0);
        for flash in many() {
            for listener in [[500.0, -400.0], [9000.0, 9000.0]] {
                let [east, north] = [0, 1].map(|part| flash.place[part] - listener[part]);
                let distance = east.hypot(north).hypot(flash.height());
                let Some(thunder) = flash.thunder_at(listener) else {
                    assert!(distance > 16_000.0);
                    lost += 1;
                    continue;
                };
                heard += 1;
                assert!(distance <= 16_000.0);
                assert!((thunder.delay - distance / 343.0).abs() < 1e-9);
                assert!((thunder.at - flash.at - thunder.delay).abs() < 1e-6);
                let (sine, cosine) = thunder.bearing_degrees.to_radians().sin_cos();
                assert!(
                    (sine * north - cosine * east).abs() < 1e-6
                        && sine * east + cosine * north >= 0.0
                );
            }
        }
        assert!(heard > 0 && lost > 0, "{heard} {lost}");
    }

    #[test]
    fn a_stroke_between_two_frames_is_seen_in_the_second_for_as_long_at_any_rate() {
        for flash in many().iter().take(400) {
            for frames_a_second in [30.0_f64, 60.0, 120.0] {
                for stroke in flash.strokes() {
                    let struck = flash.at + stroke;
                    let frame = ((struck * frames_a_second).floor() + 1.0) / frames_a_second;
                    assert!(flash.light_at(frame) > 0.25, "{}", flash.light_at(frame));
                }
                let lit = (0..frames_a_second as u32)
                    .filter(|frame| {
                        flash.light_at(flash.at + f64::from(*frame) / frames_a_second) > 0.0
                    })
                    .count();
                let seen = lit as f64 / frames_a_second;
                assert!((seen - flash.lasts).abs() <= 1.0 / frames_a_second + 1e-9);
            }
            assert!((0..600)
                .all(|step| flash.light_at(flash.at - 0.05 + 0.001 * f64::from(step)) <= 1.0));
            assert_eq!(flash.light_at(flash.at - 1e-3), 0.0);
        }
    }

    #[test]
    fn the_same_seed_and_time_give_the_same_flashes_however_the_time_is_cut() {
        let storm = storm(0.9);
        let whole: Vec<Flash> = flashes(7, &storm, 100.0, 1300.0).collect();
        let cut: Vec<Flash> = (0..12_000)
            .flat_map(|step| {
                let from = 100.0 + 0.1 * f64::from(step);
                flashes(7, &storm, from, 100.0 + 0.1 * f64::from(step + 1))
            })
            .collect();
        assert!(whole.len() > 100);
        assert_eq!(whole, cut);
        assert_ne!(whole, flashes(8, &storm, 100.0, 1300.0).collect::<Vec<_>>());
    }

    #[test]
    fn a_flash_stays_where_it_was_and_its_thunder_comes_once_as_the_storm_goes_on() {
        let listener = [500.0, -400.0];
        let mut struck = Struck::default();
        let (mut waited, mut came) = (Vec::<(f64, Thunder)>::new(), 0);
        for frame in 0..60 * 600 {
            let now = f64::from(frame) / 60.0;
            let moving =
                Thunderstorm::of(&Weather::of_storm(1.0, -1500.0 - 10.0 * now, 240.0)).unwrap();
            struck.follow(5, Some(&moving), now);
            let waiting: Vec<(f64, Thunder)> = struck
                .on_its_way(listener)
                .map(|(flash, thunder)| (flash.at, thunder))
                .collect();
            for was in &waited {
                if !waiting.contains(was) {
                    assert!(was.1.at <= now && was.1.at > now - 1.0 / 60.0 - 1e-6);
                    came += 1;
                }
            }
            waited = waiting;
        }
        println!("{came} thunders in ten minutes");
        assert!(came > 60);
        // a jump of time is worked out anew, and a storm that is let go leaves its last thunder
        struck.follow(5, Some(&storm(1.0)), 50.0);
        let left = struck.on_its_way(listener).count();
        struck.follow(5, None, 50.1);
        assert!(left > 0 && struck.on_its_way(listener).count() + 1 >= left);
    }
}
