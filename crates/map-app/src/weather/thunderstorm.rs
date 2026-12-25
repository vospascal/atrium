//! The cell of a thunderstorm: a shower's cell of a heavier kind, some kilometres across, that crosses the map once.
//! What a place has of it follows from how far it is ahead of the edge of its rain: first the sky darkens, then its
//! cold air comes as a gust front, then the burst, then lighter rain, and it clears. `Showers` adds it to the
//! day's other rain, and `shower.wgsl` is the same arithmetic with the numbers of `constants`.
//!
//! A shower's place comes from the clouds' noise and their drift. This one's is a value of the weather
//! (`Quantity::StormFront`), so the hour a forecast says it comes, the ground's water and the picture agree, and a
//! hand can hold it where it is.
//!
//! The figures and their sources are in the README, "The thunderstorm".

use super::chance::eased;
use super::kinds::Air;
use super::{Quantity, Weather};
use crate::geometry::MetreRect;

/// The place the storm's way is measured from, metres east and north: about the middle of a map of the usual size,
/// whose north west corner is the origin.
pub(super) const MEASURED_FROM: [f64; 2] = [500.0, -400.0];
/// A map of the usual size, 30 by 26 tiles: what the weather is over where nobody says over which map it is.
pub const A_USUAL_MAP: MetreRect = MetreRect {
    west: -21.0,
    south: -660.0,
    east: 890.0,
    north: 23.0,
};
/// The storm of a day with none, or long before or after one: this far off, in metres.
pub(super) const FAR: f64 = 100_000.0;
/// Where a storm that a hand holds stands if its place is not said: its burst has just come over the map.
const HELD_AT: f64 = -1500.0;

/// The rain in the burst of the heaviest storm, in mm an hour: "violent" begins at 50. By eye within the classes.
const BURST_RAIN: f64 = 50.0;
/// Of that, the lighter rain behind it.
const LIGHTER: f64 = 0.04;
/// How long the burst is, in metres: 10 to 20 minutes at the 8 to 13 m/s a storm goes at.
pub(super) const BURST: f64 = 9500.0;
/// And the lighter rain behind it: the half hour to two hours of the research.
const TRAILS: f64 = 30_000.0;
/// The rain's edge comes in over this many metres, and wanders this far to either side. By eye.
const EDGE: f64 = 260.0;
const EDGE_WANDERS: f64 = 450.0;
/// Half the way over a map with what the edge wanders, in metres.
const OVER_A_MAP: f64 = 1000.0;
/// The rain over the map while only a corner of it may have any, as a share of the burst's: no more than says that
/// it rains.
const FIRST_DROPS: f64 = 0.002;
/// The burst eases into the lighter rain over this many metres either side of its end, and that rain ends over this.
const EASES: f64 = 1200.0;
const ENDS_OVER: f64 = 6000.0;

/// The cloud ahead is whole from this far before the rain, and behind the rain begins to break this far past its end;
/// further on a map whose corners have rain for longer (`Thunderstorm::rains`): none falls from an open sky. By eye.
const CLOUD_WHOLE: f64 = 4050.0;
/// It closes over so many metres, and breaks over so many.
const CLOUD_CLOSES: f64 = 3500.0;
const CLOUD_OPENS: f64 = 5000.0;
/// How far off its rain is seen, `VEIL_FAR` of `passes.wgsl`, and the least it is told of from.
const SEEN_FROM: f64 = 4500.0;
const TOLD_FROM: f64 = 9000.0;
/// It is darkest from here (metres ahead of the rain) on, all through the burst, and this share as dark behind it.
/// By eye.
const DARK_FROM: f64 = 4500.0;
const DARKEST: f64 = 200.0;
const DARK_BEHIND: f64 = 0.35;

/// The gust front: the cold air comes this far ahead of the rain, three to six minutes, sharply; it is spent this far
/// into the rain.
pub(super) const GUST_FRONT: f64 = 3000.0;
const GUST_RISES: f64 = 500.0;
const GUST_SPENT: f64 = 2500.0;
/// The wind it adds at its edge in the heaviest storm, in m/s: gusts of 3 to 22 were measured. By eye within that.
const GUST: f64 = 10.0;

/// The cell is this far to either side of its middle line, and its edges to the side come in over this.
const HALF_WIDE: f64 = 4500.0;
const SIDE_SOFT: f64 = 1500.0;
/// Its front is bowed: an arc of this radius, the middle ahead. By eye.
const BOWED: f64 = 8000.0;

/// The storm's thunder and rain are there between these, metres before the map and after it: it grows and goes far
/// from it, so that nothing jumps.
const GROWS: [f64; 2] = [32_000.0, 22_000.0];
const GOES: [f64; 2] = [-42_000.0, -52_000.0];

/// How far `value` is from `from` to `to`, whichever is the larger, 0 to 1.
fn between(from: f64, to: f64, value: f64) -> f64 {
    if from < to {
        eased(from, to, value)
    } else {
        1.0 - eased(to, from, value)
    }
}

/// A storm of a day: how heavy, how fast it goes and when the edge of its rain is over the map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Passing {
    /// 0 to 1.
    pub strength: f64,
    pub metres_per_second: f64,
    /// The compass bearing it comes from: the wind of the middle heights, not the one at the ground.
    pub from_degrees: f64,
    pub hour: f64,
    /// How much of its cold air is still there hours later: behind a cold front the day has its own.
    pub stays_cool: f64,
}

impl Passing {
    /// `air` at `hour` as this storm leaves it: its own values, and what its cold air does to the day's. (The sky and
    /// the rain it brings are worked out from its place, so that a storm a hand holds brings them too.)
    pub fn over(&self, mut air: Air, hour: f64) -> Air {
        let front = ((self.hour - hour) * 3600.0 * self.metres_per_second).clamp(-FAR, FAR);
        air.storm_front = front;
        air.storm_from = self.from_degrees;
        air.thunder = self.strength
            * between(GROWS[0], GROWS[1], front)
            * (1.0 - between(GOES[0], GOES[1], front));
        // the cold air is there from the gust front on, and some of it for the rest of the day
        let cold = between(GUST_FRONT, 0.0, front);
        let left = 1.0 - (1.0 - self.stays_cool) * between(-20_000.0, -FAR, front);
        // 2 to 8 degrees at the storms measured
        let cooler = (2.5 + 4.0 * self.strength) * left;
        air.temperature -= cooler * cold;
        // it is damp while it rains; what comes after holds less water than the air before it
        air.dew_point -= 0.8 * cooler * between(-5000.0, -40_000.0, front);
        let blows = cold * (1.0 - between(-8000.0, -30_000.0, front));
        air.speed += 3.0 * self.strength * blows;
        air.gustiness += 0.5 * self.strength * blows;
        // the wind veers to the storm's own way and past it
        let (sine, cosine) = (self.from_degrees + 25.0).to_radians().sin_cos();
        let turned = 0.85 * blows;
        air.from = [
            air.from[0] + (sine - air.from[0]) * turned,
            air.from[1] + (cosine - air.from[1]) * turned,
        ];
        air
    }
}

/// The thunderstorm of a moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Thunderstorm {
    /// How heavy it is, 0 to 1.
    pub strength: f64,
    /// How many metres the edge of its rain has still to go to the place it is measured from.
    front: f64,
    /// The way it goes, east and north.
    way: [f64; 2],
    /// Before the first of these and past the second, as `front` counts, none of its rain falls on the map.
    rains: [f64; 2],
}

/// Where the rain ends, in metres ahead of its edge.
const ENDS: f64 = -BURST - TRAILS;

/// How much of the rain there is `ahead` metres before its edge (less than 0 is in it), of the burst's.
fn rain_along(ahead: f64) -> f64 {
    between(0.0, -EDGE, ahead)
        * burst_or_lighter(ahead)
        * (1.0 - between(ENDS + ENDS_OVER, ENDS, ahead))
}

fn burst_or_lighter(ahead: f64) -> f64 {
    let burst = 1.0 - between(EASES - BURST, -EASES - BURST, ahead);
    LIGHTER + (1.0 - LIGHTER) * burst
}

/// How whole the cloud is that is so from `whole` until `breaks`.
fn cloud_along(ahead: f64, [whole, breaks]: [f64; 2]) -> f64 {
    between(whole + CLOUD_CLOSES, whole, ahead)
        * (1.0 - between(breaks, breaks - CLOUD_OPENS, ahead))
}

fn gust_along(ahead: f64) -> f64 {
    between(GUST_FRONT, GUST_FRONT - GUST_RISES, ahead) * (1.0 - between(0.0, -GUST_SPENT, ahead))
}

impl Thunderstorm {
    /// The thunderstorm of `weather`, if there is one.
    pub fn of(weather: &Weather) -> Option<Thunderstorm> {
        let strength = weather.value(Quantity::Thunder);
        let (sine, cosine) = weather.value(Quantity::StormFrom).to_radians().sin_cos();
        let way = [-sine, -cosine];
        let leans = weather.trails() * weather.cloud_base();
        (strength > 0.0).then(|| Thunderstorm {
            strength,
            front: weather.value(Quantity::StormFront),
            way,
            rains: Thunderstorm::rains(way, weather.over(), leans),
        })
    }

    /// Between which places of its edge a storm that goes `way` may rain on some place of `map`, when its drops lean at
    /// most so many metres on their way down: by the map's corners, for a storm of any strength.
    fn rains(way: [f64; 2], map: MetreRect, leans: f64) -> [f64; 2] {
        let [mut nearest, mut furthest, mut most_aside] = [f64::INFINITY, f64::NEG_INFINITY, 0.0];
        for east in [map.west, map.east] {
            for north in [map.south, map.north] {
                let [east, north] = [east - MEASURED_FROM[0], north - MEASURED_FROM[1]];
                let along = east * way[0] + north * way[1];
                nearest = along.min(nearest);
                furthest = along.max(furthest);
                most_aside = (north * way[0] - east * way[1]).abs().max(most_aside);
            }
        }
        // (the front is bowed, so its sides come later, and past them there is none of it)
        let aside = (most_aside + leans).min(HALF_WIDE + SIDE_SOFT);
        let later = aside * aside / (2.0 * BOWED);
        let about = EDGE_WANDERS + leans;
        [about - nearest, ENDS - furthest - later - about]
    }

    /// Where the storm stands of which a hand holds only how heavy it is.
    pub fn held_at() -> f64 {
        HELD_AT
    }

    /// How far a place is ahead of the edge of the rain in metres, less than 0 in it, and how far to the side of the
    /// storm's middle line.
    pub fn edge_distance(&self, place: [f64; 2]) -> [f64; 2] {
        let [east, north] = [0, 1].map(|part| place[part] - MEASURED_FROM[part]);
        let aside = east * -self.way[1] + north * self.way[0];
        [
            east * self.way[0] + north * self.way[1] + self.front + aside * aside / (2.0 * BOWED),
            aside,
        ]
    }

    /// The place that is `ahead` metres before the edge of the rain and `aside` to the side of the middle line.
    pub fn place(&self, [ahead, aside]: [f64; 2]) -> [f64; 2] {
        let along = ahead - self.front - aside * aside / (2.0 * BOWED);
        [
            MEASURED_FROM[0] + along * self.way[0] - aside * self.way[1],
            MEASURED_FROM[1] + along * self.way[1] + aside * self.way[0],
        ]
    }

    /// How much of the storm there is `aside` metres from its middle line.
    fn across(aside: f64) -> f64 {
        1.0 - eased(HALF_WIDE, HALF_WIDE + SIDE_SOFT, aside.abs())
    }

    /// The most it rains in it, in mm an hour.
    pub fn heaviest(&self) -> f64 {
        BURST_RAIN * self.strength
    }

    /// The rain at a place, whose edge `wanders` there (-1 to 1), in mm an hour.
    pub fn rain_at(&self, place: [f64; 2], wanders: f64) -> f64 {
        let [ahead, aside] = self.edge_distance(place);
        self.heaviest() * rain_along(ahead + EDGE_WANDERS * wanders) * Thunderstorm::across(aside)
    }

    /// The rain over the map as a whole: its edge takes a while from the one side of a map to the other, so this comes
    /// in more slowly than the rain of a place. It is only nothing while no place of a map has any of the storm's rain.
    pub fn rain(&self) -> f64 {
        let [first, last] = self.rains;
        let come = between(OVER_A_MAP, -OVER_A_MAP, self.front)
            .max(FIRST_DROPS * between(first.max(OVER_A_MAP + EDGE), OVER_A_MAP, self.front));
        self.heaviest()
            * come
            * burst_or_lighter(self.front.min(0.0) - EDGE)
            * (1.0 - between(ENDS + ENDS_OVER, last, self.front))
    }

    /// How whole its cloud is over the map, 0 to 1.
    pub fn cloud(&self) -> f64 {
        let [first, last] = self.rains;
        let whole = [first.max(CLOUD_WHOLE), last.min(ENDS - CLOUD_WHOLE)];
        cloud_along(self.front, whole)
    }

    /// Whether any of its rain can be seen from the map.
    pub fn rains_near(&self) -> bool {
        let [first, last] = self.rains;
        let from = (first + SEEN_FROM).max(TOLD_FROM);
        let until = (last - SEEN_FROM).min(ENDS - TOLD_FROM);
        (until..from).contains(&self.front)
    }

    /// The wind its cold air adds at a place, in m/s east and north: outwards from the arc of its front, ahead of the
    /// rain.
    pub fn outflow_at(&self, place: [f64; 2]) -> [f64; 2] {
        let [ahead, aside] = self.edge_distance(place);
        let blows = self.gust() * gust_along(ahead) * Thunderstorm::across(aside);
        let turned = aside / BOWED;
        let long = 1.0_f64.hypot(turned);
        let [along, across] = [blows / long, blows * turned / long];
        [
            along * self.way[0] - across * self.way[1],
            along * self.way[1] + across * self.way[0],
        ]
    }

    /// The most wind it adds, in m/s.
    pub fn gust(&self) -> f64 {
        GUST * self.strength
    }

    /// `storm` of `Shower` in the shaders: the way it goes, how far the edge of its rain has still to go,
    /// and how heavy it is.
    pub fn words(&self) -> [f32; 4] {
        let [east, north] = self.way;
        [
            east as f32,
            north as f32,
            self.front as f32,
            self.strength as f32,
        ]
    }
}

/// The constants the shaders read of a storm, as WGSL.
pub(super) fn constants() -> String {
    let [east, north] = MEASURED_FROM;
    format!(
        "// a thunderstorm's cell (`weather/thunderstorm.rs`): the place its way is measured from, then metres along it: its burst, the lighter rain behind it, how far the edges ease and wander, its darkness, its gust front and its sides\n\
         const STORM_FROM: vec2<f32> = vec2<f32>({east:?}, {north:?});\n\
         const STORM_RAIN: f32 = {BURST_RAIN:?};\n\
         const STORM_LIGHTER: f32 = {LIGHTER:?};\n\
         const STORM_BURST: f32 = {BURST:?};\n\
         const STORM_TRAILS: f32 = {TRAILS:?};\n\
         const STORM_EDGE: vec2<f32> = vec2<f32>({EDGE:?}, {EDGE_WANDERS:?});\n\
         const STORM_EASES: vec2<f32> = vec2<f32>({EASES:?}, {ENDS_OVER:?});\n\
         const STORM_DARK: vec3<f32> = vec3<f32>({DARK_FROM:?}, {DARKEST:?}, {DARK_BEHIND:?});\n\
         const STORM_GUST: vec4<f32> = vec4<f32>({GUST_FRONT:?}, {GUST_RISES:?}, {GUST_SPENT:?}, {GUST:?});\n\
         const STORM_SIDE: vec3<f32> = vec3<f32>({HALF_WIDE:?}, {SIDE_SOFT:?}, {BOWED:?});\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weather::{Pins, Showers};

    fn held(strength: f64, front: f64, from: f64) -> Thunderstorm {
        Thunderstorm::of(&Weather::of_storm(strength, front, from)).unwrap()
    }

    /// The order of a passage at a place, by the research's figures, for the slowest and the fastest storm there is.
    #[test]
    fn the_sky_darkens_then_the_gust_comes_then_the_burst_then_lighter_rain() {
        let cloud_along = |ahead| cloud_along(ahead, [CLOUD_WHOLE, ENDS - CLOUD_WHOLE]);
        for metres_per_second in [8.0, 13.0] {
            let minutes = |metres: f64| metres / metres_per_second / 60.0;
            let ahead = (0..60_000).map(|metre| 10_000.0 - f64::from(metre));
            let first = |found: &dyn Fn(f64) -> bool| ahead.clone().find(|ahead| found(*ahead));
            let half = 0.5 * GUST;
            let cloud = first(&|ahead| cloud_along(ahead) > 0.5).unwrap();
            let gust = first(&|ahead| GUST * gust_along(ahead) > half).unwrap();
            let rain = first(&|ahead| rain_along(ahead) > 0.0).unwrap();
            let heavy = first(&|ahead| rain_along(ahead) > 0.5).unwrap();
            let lighter = first(&|ahead| ahead < heavy && rain_along(ahead) < 0.5).unwrap();
            let dry = first(&|ahead| ahead < lighter && rain_along(ahead) <= 0.0).unwrap();
            let clear = first(&|ahead| ahead < lighter && cloud_along(ahead) <= 0.0).unwrap();
            assert!(cloud > gust && gust > rain && rain >= heavy && dry > clear);
            let [before, burst, after] = [gust - rain, heavy - lighter, lighter - dry].map(minutes);
            println!("the gust {before:.1} min before the rain, the burst {burst:.0} min, {after:.0} min after");
            assert!((2.0..7.0).contains(&before));
            assert!((10.0..=20.5).contains(&burst));
            assert!((30.0..120.0).contains(&after));
        }
        assert!((3.0..=22.0).contains(&GUST));
    }

    #[test]
    fn a_place_and_how_far_it_is_from_the_edge_are_found_from_each_other() {
        for from in [0.0, 70.0, 225.0, 310.0] {
            let storm = held(0.8, 2300.0, from);
            for at in [[0.0, 0.0], [800.0, -3000.0], [-5000.0, 3800.0]] {
                let found = storm.edge_distance(storm.place(at));
                assert!((found[0] - at[0]).abs() < 1e-6 && (found[1] - at[1]).abs() < 1e-6);
            }
        }
        // from the west it is the east that still waits for it
        let storm = held(1.0, 0.0, 270.0);
        assert!(storm.edge_distance([3000.0, -400.0])[0] > 2000.0);
    }

    #[test]
    fn the_gust_blows_outwards_ahead_of_the_rain_and_no_harder_than_told() {
        let heaviest = held(1.0, 0.0, 270.0);
        let mut most = 0.0_f64;
        for east in -200..200 {
            for north in -100..100 {
                let place = [f64::from(east) * 80.0, f64::from(north) * 80.0];
                let [along, across] = heaviest.outflow_at(place);
                let [ahead, aside] = heaviest.edge_distance(place);
                most = most.max(along.hypot(across));
                assert!(along >= 0.0 && across * aside > -1e-9);
                assert!(ahead > -GUST_SPENT || along == 0.0);
            }
        }
        assert!((0.95 * GUST..GUST + 1e-9).contains(&most), "{most}");
    }

    /// The rain of a place and the state's own agree while the burst is over the map, and nothing is counted twice.
    #[test]
    fn the_rain_over_the_map_is_the_state_s() {
        let over = Pins::parse("thunder=0.8").unwrap().still();
        let showers = Showers::of(&over, [0.0; 4]);
        for place in [[0.0, 0.0, 0.0], [500.0, -400.0, 0.0], [1000.0, -800.0, 0.0]] {
            let rain = showers.rain_at(place);
            assert!((rain / over.rain() - 1.0).abs() < 0.05, "{rain} {over}");
        }
        assert_eq!(over.cover(), 1.0);
        assert!(over.rain() >= 0.8 * BURST_RAIN * 0.99);
        // one still far off leaves the day as it is
        let far = Pins::parse("thunder=0.8,storm_front=30000,storm_from=270")
            .unwrap()
            .still();
        assert_eq!((far.rain(), far.storm_near()), (0.0, None));
    }
}
