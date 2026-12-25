//! Showers: where of the map it rains, and how hard, at a moment. On a showery day the rain falls in cells some
//! kilometres across that go with the clouds; the state's rain is the mean over them, so cells move the rain about
//! and add none. In a front's steady rain, and on a day a hand holds, it rains everywhere alike.
//!
//! The cells are read from the noise the clouds are made of (`clouds::field`), carried by the same drift, and where a
//! cell is deep the drawn cloud is whole (`CloudWords`), so rain has its cloud over it. `shower.wgsl` is the same
//! arithmetic with the numbers of `constants`. Pure: no graphics type is in the answers (`Showers::rain_at`,
//! `Showers::outflow_at`), which the sound can ask as the drawing does.
//!
//! A thunderstorm is one more cell beside them, heavier and with a place of its own (`thunderstorm.rs`): what is asked
//! here of a place is answered for both.
//!
//! The figures and their sources are in the README, "Showers and wet ground".

use std::sync::LazyLock;

use bytemuck::{Pod, Zeroable};

use super::chance::eased;
use super::thunderstorm::{self, Thunderstorm};
use super::{Quantity, Weather};
use crate::clouds;
use crate::wet_ground;

/// The size of the cells' noise in metres: cells one to four kilometres across.
const CELL_METRES: f64 = 2600.0;
/// Where the second of the two reads of it lies, in pictures: it goes at the fine clouds' drift, so a cell grows and
/// goes in the half hour or so the two take to pass each other.
const SECOND: [f32; 2] = [0.37, 0.61];
/// The share of a showery sky that is in a cell. By eye.
const AREA: f64 = 0.40;
/// How deep in a cell, over its edge, it rains in full: soon at the edge that leads, slowly at the one that trails;
/// and how far each edge is frayed. In the noise's own units, some 100 m to a hundredth. By eye.
const EDGE_LEADS: f32 = 0.03;
const EDGE_TRAILS: f32 = 0.13;
const FRAY_LEADS: f32 = 0.05;
const FRAY_TRAILS: f32 = 0.18;
/// An edge leads where the cell is this much deeper, this far back against the way it goes.
const LOOKED_ALONG: f64 = 220.0;
const SIDE_SOFT: f32 = 0.012;
/// The cloud of a cell begins this far out from its edge, and is whole before any of its rain.
const CLOUD_FROM: f32 = 0.10;
const CLOUD_WHOLE: f32 = 0.04;
/// The showery weather from which all of the rain is in cells.
const ALL_IN_CELLS: f64 = 0.6;
/// From this strength on a thunderstorm's cloud is the one that closes the sky, and no shower's.
const STORM_TAKES_OVER: f64 = 0.3;
/// How much of the sky is cloud between the cells at most (`kinds/showery.rs`'s midday).
const COVER_BETWEEN: f64 = 0.6;

/// The gust ahead of a cell: how much wind it adds at most, in m/s (Kirsch, Ament and Hohenegger 2021, some 3 m/s
/// over 14 years of cold pools at Hamburg), from which rain on, and where it blows round the edge, in the noise's
/// units: about two kilometres, which pass in some minutes.
const OUTFLOW: f64 = 3.0;
const OUTFLOW_FULL_RAIN: f64 = 4.0;
const OUTFLOW_FROM: f32 = 0.20;
const OUTFLOW_FULL: f32 = 0.05;
const OUTFLOW_GONE: f32 = 0.10;

/// Rain falls through wind that is slower than the clouds' own, so a shaft trails behind its cloud: by this much of
/// the wind at 10 m (the clouds' 1.5 of it less the mean under them, some 1.25), over the speed the drops fall at.
const LEFT_BEHIND: f64 = 0.25;
const FALL_METRES_PER_SECOND: f64 = 7.0;

/// The depth over which a place is in a cell, and what the mean rain in one is times the mean over them all.
struct Fitted {
    edge: f32,
    whole: f64,
}

static FITTED: LazyLock<Fitted> = LazyLock::new(|| {
    const ALONG: i32 = 400;
    let places = || {
        (0..ALONG * ALONG).map(|place| {
            [
                f64::from(place % ALONG) * 411.3,
                f64::from(place / ALONG) * 407.9,
            ]
        })
    };
    let mut depths: Vec<f32> = places().map(|place| depth(place, [0.0; 4])).collect();
    depths.sort_by(f32::total_cmp);
    let edge = depths[((1.0 - AREA) * (depths.len() - 1) as f64).round() as usize];
    let count = depths.len() as f64;
    // the edges face every way alike, so any way gives the same mean
    let mean = places()
        .map(|place| f64::from(share(place, [1.0, 0.0], [0.0; 4], edge)))
        .sum::<f64>()
        / count;
    Fitted {
        edge,
        whole: 1.0 / mean,
    }
});

/// How deep in the cells a place under the clouds is: higher the deeper.
fn depth(place: [f64; 2], drift: [f32; 4]) -> f32 {
    let across = cells_across();
    let [east, north] = place.map(|part| part as f32);
    let first = [(east - drift[0]) / across, (north - drift[1]) / across];
    let second = [
        (east - drift[2]) / across + SECOND[0],
        (north - drift[3]) / across + SECOND[1],
    ];
    0.5 * (clouds::read(0, first) + clouds::read(0, second))
}

fn cells_across() -> f32 {
    (CELL_METRES * f64::from(clouds::BROAD_CELLS)) as f32
}

fn smooth(from: f32, to: f32, value: f32) -> f32 {
    let along = ((value - from) / (to - from)).clamp(0.0, 1.0);
    along * along * (3.0 - 2.0 * along)
}

/// The share of a cell's full rain at a place under the clouds, for cells that go `way`.
fn share(place: [f64; 2], way: [f64; 2], drift: [f32; 4], edge: f32) -> f32 {
    let here = depth(place, drift);
    if here < edge - 0.5 * FRAY_LEADS {
        return 0.0;
    }
    let ahead = depth(
        [
            place[0] + way[0] * LOOKED_ALONG,
            place[1] + way[1] * LOOKED_ALONG,
        ],
        drift,
    );
    let trails = smooth(-SIDE_SOFT, SIDE_SOFT, ahead - here);
    let fray = FRAY_LEADS + (FRAY_TRAILS - FRAY_LEADS) * trails;
    // (the edge that trails is only cut into, so that no rain is out from under its cloud)
    let from = edge - 0.5 * FRAY_LEADS + fray * clouds::detail(place, drift);
    let soft = EDGE_LEADS + (EDGE_TRAILS - EDGE_LEADS) * trails;
    smooth(from, from + soft, here)
}

/// How far the edge of a thunderstorm's rain wanders at a place, -1 to 1, by the clouds' noise that goes over it.
fn storm_wanders(place: [f64; 2], drift: [f32; 4]) -> f64 {
    let across = cells_across();
    let broad = clouds::read(
        0,
        [0, 1].map(|part| (place[part] as f32 - drift[part]) / across),
    );
    f64::from(1.2 * (broad - 0.5) + 0.8 * (clouds::detail(place, drift) - 0.5))
}

/// The rain of a moment over the whole map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Showers {
    /// The mean rain, in mm an hour, without a thunderstorm's.
    rain: f64,
    /// How much of it falls in cells, 0 to 1.
    in_cells: f64,
    /// The way the clouds go, east and north.
    way: [f64; 2],
    /// How far a shaft trails for each metre under its cloud.
    trails: f64,
    base: f64,
    drift: [f32; 4],
    /// The thunderstorm, while any of it can be seen from the map.
    storm: Option<Thunderstorm>,
}

impl Showers {
    /// The rain of `weather` when its clouds have drifted `drift` (`Carried::clouds`).
    pub fn of(weather: &Weather, drift: [f32; 4]) -> Showers {
        Showers {
            rain: weather.rain_beside_the_storm(),
            in_cells: weather.in_cells(),
            way: weather.wind().towards(),
            trails: weather.trails(),
            base: weather.cloud_base(),
            drift,
            storm: weather.storm_near(),
        }
    }

    /// Whether it rains anywhere.
    pub fn any(&self) -> bool {
        self.rain > 0.0 || self.storm.is_some()
    }

    /// Whether the rain is not the same everywhere.
    pub fn uneven(&self) -> bool {
        self.in_showers() || self.storm.is_some()
    }

    fn in_showers(&self) -> bool {
        self.rain > 0.0 && self.in_cells > 0.0
    }

    /// The most it rains anywhere, in mm an hour.
    pub fn heaviest(&self) -> f64 {
        self.rain * (1.0 + self.in_cells * (FITTED.whole - 1.0))
            + self.storm.map_or(0.0, |storm| storm.heaviest())
    }

    /// The rain at a place (metres east, north and up), in mm an hour.
    pub fn rain_at(&self, place: [f64; 3]) -> f64 {
        if !self.uneven() {
            return self.rain;
        }
        // where these drops left the cloud
        let along = self.trails * (self.base - place[2]).max(0.0);
        let above = [
            place[0] + self.way[0] * along,
            place[1] + self.way[1] * along,
        ];
        let showers = if self.in_showers() {
            let share = f64::from(share(above, self.way, self.drift, FITTED.edge));
            self.rain * (1.0 + self.in_cells * (FITTED.whole * share - 1.0))
        } else {
            self.rain
        };
        let storm = self.storm.map_or(0.0, |storm| {
            storm.rain_at(above, storm_wanders(above, self.drift))
        });
        showers + storm
    }

    /// The wind that a cell's cold air adds at a place (metres east and north), in m/s east and north: out from
    /// under the rain, ahead of the edge that leads.
    pub fn outflow_at(&self, place: [f64; 2]) -> [f64; 2] {
        let showers = self.showers_outflow_at(place);
        let storm = self.storm.map_or([0.0; 2], |storm| storm.outflow_at(place));
        [showers[0] + storm[0], showers[1] + storm[1]]
    }

    fn showers_outflow_at(&self, place: [f64; 2]) -> [f64; 2] {
        let most = self.outflow();
        if most == 0.0 {
            return [0.0; 2];
        }
        let edge = FITTED.edge;
        let here = depth(place, self.drift);
        let blows = smooth(edge - OUTFLOW_FROM, edge - OUTFLOW_FULL, here)
            * (1.0 - smooth(edge, edge + OUTFLOW_GONE, here));
        if blows == 0.0 {
            return [0.0; 2];
        }
        let [east, north] = self.way;
        let falls = |way: [f64; 2]| {
            let there = [
                place[0] + way[0] * LOOKED_ALONG,
                place[1] + way[1] * LOOKED_ALONG,
            ];
            here - depth(there, self.drift)
        };
        let (along, aside) = (falls([east, north]), falls([-north, east]));
        let steep = along.hypot(aside).max(1.0e-4);
        let leads = (along / steep).max(0.0);
        let strength = most * f64::from(blows * leads);
        let (along, aside) = (f64::from(along / steep), f64::from(aside / steep));
        [
            strength * (along * east - aside * north),
            strength * (along * north + aside * east),
        ]
    }

    fn outflow(&self) -> f64 {
        OUTFLOW * self.in_cells * (self.rain / OUTFLOW_FULL_RAIN).min(1.0)
    }

    /// What the shaders are given of it, all nothing where it rains alike.
    pub fn words(&self) -> ShowerWords {
        if !self.uneven() {
            return ShowerWords::default();
        }
        ShowerWords {
            rain: [
                self.rain as f32,
                self.in_cells as f32,
                self.trails as f32,
                self.base as f32,
            ],
            way: [
                self.way[0] as f32,
                self.way[1] as f32,
                if self.in_showers() {
                    self.outflow()
                } else {
                    0.0
                } as f32,
                0.0,
            ],
            drift: self.drift,
            ground: [0.0; 4],
            storm: self.storm.map_or([0.0; 4], |storm| storm.words()),
        }
    }
}

impl Weather {
    /// How far a shaft trails for each metre under its cloud.
    pub(super) fn trails(&self) -> f64 {
        LEFT_BEHIND * self.wind().speed() / FALL_METRES_PER_SECOND
    }

    /// How much of the rain falls in cells, 0 to 1.
    fn in_cells(&self) -> f64 {
        eased(0.0, ALL_IN_CELLS, self.value(Quantity::Showery))
    }

    /// How much of the sky is the showers' cells' to close, 0 to 1: a thunderstorm's cloud is whole over all of a map.
    pub(super) fn beside_a_storm(&self) -> f64 {
        1.0 - eased(0.0, STORM_TAKES_OVER, self.value(Quantity::Thunder))
    }

    /// The share of the sky that is cloud where no cell is: all of `sky_cover` but on a showery day.
    pub fn cover_between_cells(&self) -> f64 {
        let cover = self.sky_cover();
        cover - self.beside_a_storm() * self.in_cells() * (cover - COVER_BETWEEN).max(0.0)
    }

    /// How far the clouds of the cells have closed, 0 to 1: they carry what of the sky's cover the rest leaves.
    pub fn cells_closed(&self) -> f64 {
        self.beside_a_storm()
            * self.in_cells()
            * ((self.sky_cover() - COVER_BETWEEN) / (1.0 - COVER_BETWEEN)).max(0.0)
    }
}

impl Weather {
    /// The thunderstorm, if any of its rain can be seen from the map. One over a map whose rain a hand holds at none is
    /// dry: only its lightning is there.
    pub(super) fn storm_near(&self) -> Option<Thunderstorm> {
        Thunderstorm::of(self)
            .filter(|storm| storm.rains_near() && (self.rain() > 0.0 || storm.rain() == 0.0))
    }

    /// The rain over the map that is not the thunderstorm's, in mm an hour.
    pub(super) fn rain_beside_the_storm(&self) -> f64 {
        let storm = Thunderstorm::of(self).map_or(0.0, |storm| storm.rain());
        let beside = self.rain() - storm;
        // (what is left of taking the same number off again is no rain)
        if storm > 0.0 && beside < 1.0e-6 {
            0.0
        } else {
            beside
        }
    }
}

/// `Shower` in `shower.wgsl`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default, Pod, Zeroable)]
pub struct ShowerWords {
    /// The mean rain in mm an hour, the share of it in cells (0: it rains alike, and the rest is not read), how far
    /// a shaft trails for each metre under its cloud, and the clouds' base.
    pub rain: [f32; 4],
    /// The way the clouds go, and the most wind a cell adds ahead of it, in m/s.
    pub way: [f32; 4],
    pub drift: [f32; 4],
    /// Where the water on the ground is held (`wet_ground::Seen::placed`): all nothing where the ground is alike.
    pub ground: [f32; 4],
    /// The thunderstorm (`Thunderstorm::words`), all nothing with none near.
    pub storm: [f32; 4],
}

/// The constants `shower.wgsl` reads, as WGSL.
pub fn shower_constants() -> String {
    let Fitted { edge, whole } = &*FITTED;
    let [second_east, second_north] = SECOND;
    format!(
        "// the showers' cells (`weather/shower.rs`): the noise is this many metres across, its second read lies here, a cell is over this depth and rains this many times the mean\n\
         const CELL_ACROSS: f32 = {:?};\n\
         const CELL_SECOND: vec2<f32> = vec2<f32>({second_east:?}, {second_north:?});\n\
         const CELL_EDGE: f32 = {edge:?};\n\
         const CELL_WHOLE: f32 = {:?};\n\
         const CELL_EDGE_SOFT: vec2<f32> = vec2<f32>({EDGE_LEADS:?}, {EDGE_TRAILS:?});\n\
         const CELL_FRAY: vec2<f32> = vec2<f32>({FRAY_LEADS:?}, {FRAY_TRAILS:?});\n\
         const CELL_LOOKED_ALONG: f32 = {LOOKED_ALONG:?};\n\
         const CELL_SIDE_SOFT: f32 = {SIDE_SOFT:?};\n\
         const CELL_CLOUD: vec2<f32> = vec2<f32>({CLOUD_FROM:?}, {CLOUD_WHOLE:?});\n\
         const CELL_OUTFLOW: vec3<f32> = vec3<f32>({OUTFLOW_FROM:?}, {OUTFLOW_FULL:?}, {OUTFLOW_GONE:?});\n\
         // the water on the ground (`wet_ground.rs`): the metres its picture holds, half a cell, and the share of its last word that is how wet it is under a crown\n\
         const WET_ACROSS: f32 = {:?};\n\
         const WET_HALF_CELL: f32 = {:?};\n\
         const WET_UNDER: f32 = {:?};\n",
        cells_across(),
        *whole as f32,
        (f64::from(wet_ground::MOST_ALONG) * wet_ground::CELL) as f32,
        (0.5 * wet_ground::CELL) as f32,
        super::UNDER_WET as f32,
    ) + &thunderstorm::constants()
}

/// How whole the cloud of a cell is over a place of the clouds' base, 0 to 1 (`cell_cloud` in `shower.wgsl`).
#[cfg(test)]
pub fn cell_cloud(place: [f64; 2], drift: [f32; 4]) -> f32 {
    let edge = FITTED.edge;
    smooth(edge - CLOUD_FROM, edge - CLOUD_WHOLE, depth(place, drift))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clouds::CloudWords;
    use crate::weather::{weather_at, Moment, Pins, A_USUAL_MAP};

    /// The rain of moments of many days that has cells, each with the clouds somewhere else.
    fn uneven() -> Vec<(Weather, Showers)> {
        let mut found = Vec::new();
        for seed in 0..40 {
            for step in 0..30 * 24 * 4 {
                let moment = Moment {
                    seed,
                    day: step / 96,
                    hour: f64::from(step % 96) / 4.0,
                };
                let weather = weather_at(moment, &Pins::default(), A_USUAL_MAP);
                let gone = (f64::from(step) * 9100.0) as f32;
                let showers = Showers::of(&weather, [gone, 0.3 * gone, gone, 0.4 * gone]);
                // (a thunderstorm's own rain is checked with it)
                if showers.uneven() && showers.storm.is_none() {
                    found.push((weather, showers));
                }
            }
        }
        found
    }

    /// Places over 60 km, off the noise's own lattices.
    fn places(along: i32) -> impl Iterator<Item = [f64; 2]> {
        let apart = 60_000.0 / f64::from(along);
        (0..along * along)
            .map(move |at| [f64::from(at % along), f64::from(at / along)].map(|part| part * apart))
    }

    #[test]
    fn plain_weather_and_steady_rain_fall_alike_everywhere() {
        for rain in [0.0, 0.3, 4.0, 30.0] {
            let weather = Weather::of_sky(1.0, rain);
            let showers = Showers::of(&weather, [500.0, 20.0, 500.0, 90.0]);
            assert_eq!(showers.words(), ShowerWords::default());
            assert_eq!(showers.heaviest(), rain);
            for [east, north] in places(30) {
                assert_eq!(showers.rain_at([east, north, 5.0]), rain);
                assert_eq!(showers.outflow_at([east, north]), [0.0; 2]);
            }
        }
    }

    #[test]
    fn the_mean_over_a_wide_area_is_the_state_s_rain() {
        let found = uneven();
        assert!(found.len() > 100, "{}", found.len());
        let mut worst: f64 = 0.0;
        for (weather, showers) in found.iter().step_by(found.len() / 40) {
            // an hour of drift, over 60 km
            let mut sum = 0.0;
            for minute in [0.0, 20.0, 40.0, 60.0_f32] {
                let gone = 12.0 * 60.0 * minute;
                let mut later = *showers;
                later.drift[0] += gone;
                later.drift[2] += gone;
                later.drift[3] += 72.0 * minute;
                sum += places(120)
                    .map(|[east, north]| later.rain_at([east, north, 0.0]))
                    .sum::<f64>()
                    / 14_400.0
                    / 4.0;
            }
            worst = worst.max((sum / weather.rain() - 1.0).abs());
        }
        println!("off the state's rain by at most {:.0} %", 100.0 * worst);
        assert!(worst < 0.15, "{worst}");
    }

    #[test]
    fn it_rains_only_under_whole_cloud_and_never_less_than_nothing() {
        let found = uneven();
        for (weather, showers) in found.iter().step_by(found.len() / 60) {
            let words = CloudWords::of(weather, showers.drift, None, [0.0, 0.0, 1.0]);
            let all_in_cells = showers.in_cells == 1.0;
            for [east, north] in places(60) {
                let base = [east, north, weather.cloud_base()];
                let rain = showers.rain_at(base);
                assert!((0.0..=showers.heaviest() + 1e-9).contains(&rain), "{rain}");
                if all_in_cells && rain > 0.0 {
                    assert_eq!(cell_cloud([east, north], showers.drift), 1.0);
                    // (while the sky still closes over the first of the rain, nearly whole)
                    let lost = words.lost(base);
                    assert!(
                        lost > 0.9 || weather.sky_cover() < 0.95,
                        "{lost}: {weather}"
                    );
                }
            }
        }
    }

    /// Lines along the way the cells go: how far it rains along each, and over how many metres its rain comes in at
    /// the end that leads and at the one that trails.
    #[test]
    fn a_cell_is_kilometres_long_and_sharp_where_it_leads() {
        let weather = Pins::parse("rain=5,showery=1,wind_from=270,wind_speed=8")
            .unwrap()
            .still();
        let showers = Showers::of(&weather, [0.0; 4]);
        let step = 20.0;
        let (mut long, mut leads, mut trails) = (Vec::new(), Vec::new(), Vec::new());
        for line in 0..200 {
            let north = f64::from(line) * 733.0;
            let shares: Vec<f64> = (0..5000)
                .map(|at| showers.rain_at([f64::from(at) * step, north, 0.0]) / showers.heaviest())
                .collect();
            let mut from = None;
            for at in 1..shares.len() {
                if shares[at] > 0.5 && shares[at - 1] <= 0.5 {
                    from = Some(at);
                } else if shares[at] <= 0.5 && shares[at - 1] > 0.5 {
                    let Some(began) = from.take() else {
                        continue;
                    };
                    // a scrap of rain that a frayed edge leaves is no cell
                    if (at - began) as f64 * step < 300.0 {
                        continue;
                    }
                    long.push((at - began) as f64 * step);
                    let first = (0..began).rev().find(|at| shares[*at] < 0.05);
                    let last = (at..shares.len()).find(|at| shares[*at] < 0.05);
                    if let (Some(first), Some(last)) = (first, last) {
                        trails.push((began - first) as f64 * step);
                        leads.push((last - at) as f64 * step);
                    }
                }
            }
        }
        let middle = |mut values: Vec<f64>| {
            values.sort_by(f64::total_cmp);
            values[values.len() / 2]
        };
        let (long, leads, trails) = (middle(long), middle(leads), middle(trails));
        println!("{long} m of rain, its edge {leads} m before and {trails} m behind");
        assert!((800.0..4000.0).contains(&long));
        assert!(leads * 1.5 < trails);
    }

    #[test]
    fn the_gust_blows_ahead_of_the_rain_outwards_and_no_harder_than_told() {
        let weather = Pins::parse("rain=5,showery=1,wind_from=270,wind_speed=8")
            .unwrap()
            .still();
        let showers = Showers::of(&weather, [0.0; 4]);
        let (mut dry, mut blown, mut most) = (0.0, 0.0, 0.0_f64);
        for place in places(200) {
            let [east, north] = showers.outflow_at(place);
            let speed = east.hypot(north);
            most = most.max(speed);
            assert!(east >= 0.0, "never against the way the cell goes");
            if speed > 1.0 {
                blown += 1.0;
                dry += f64::from(showers.rain_at([place[0], place[1], 0.0]) == 0.0);
            }
        }
        println!(
            "up to {most:.1} m/s, over {:.2} of the land",
            blown / 40_000.0
        );
        assert!((2.0..OUTFLOW + 1.0e-6).contains(&most));
        assert!((0.02..0.25).contains(&(blown / 40_000.0)));
        assert!(dry / blown > 0.5, "{}", dry / blown);
    }
}
