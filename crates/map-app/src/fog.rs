//! The air as it is seen through: haze and fog, one rule for both (`fog.wgsl` does the same for every pixel of the
//! frame, in the pass that composes it).
//!
//! What is seen through air of optical depth `τ` keeps `exp(-τ)` of its own colour and is the air's colour for the
//! rest; air in which one sees `V` metres takes 3.912 / V out of the light a metre (Koschmieder, the contrast a
//! black thing has left at V is 2 %). Fog is thinner the higher over the ground it is: its density falls as
//! `exp(-height / scale)`, where `scale` is the weather's fog depth, over the ground smoothed over some tens of
//! metres (`fog_field.rs`), so it lies in hollows and ditches and a dike stands out of it; and it is denser and deeper
//! where the ground is low and wet (`on`). A bank off the sea is even up to a level top, with a front. Along a straight
//! way the integral of both is closed (`profile_mean`), so nothing is marched.

use bytemuck::{Pod, Zeroable};

use crate::look::Look;
use crate::sun::Light;
use crate::weather::{Quantity, Weather};

/// The contrast at which a thing is lost in the air, 2 %: `ln(1 / 0.02)` (Koschmieder).
pub const LOST_AT: f64 = 3.912;

/// The share of its height over which a sea bank ends at its top. In a deep, mixed fog the water does not thin upward
/// but drops at the top: from 215 m to the top at 255 in the SOFOG3D campaign's deep case (Atmos. Chem. Phys. 25,
/// 6539, 2025). In a thin fog, under 50 m, there is most at the ground and less upward, as `exp(-height / scale)` has.
const TOP_FALLS: f64 = 0.15;
/// How wide a sea bank's front is from clear air to whole fog, and how far it billows, as shares of its height. **No
/// source was found for either**: that they go with the height is since the largest eddies of a mixed layer are as
/// large as it is high; twice the top's share is by eye, and the billows.
const FRONT_SOFT: f64 = 0.3;
const FRONT_BILLOWS: f64 = 0.8;
/// How much deeper than on ordinary ground a fog of the land stands over the lowest and wettest, as a share; and how
/// much shallower at most over the driest. By eye.
const DEEPER: f64 = 0.5;

/// What a dense fog takes out of the light a metre (the weather's densest, 100 m of sight), against which a thinner fog
/// is measured.
const DENSE_EXTINCTION: f64 = LOST_AT / 100.0;
/// Under the first of these depths in metres a fog is taken as just formed, over the second its depth does not matter.
/// By eye.
const SHALLOW: [f64; 2] = [2.0, 12.0];

/// The elevation of the sun in degrees under which the fog has its low sun's colours and over which its high sun's.
const LOW_SUN: [f64; 2] = [5.0, 30.0];

pub fn extinction(visibility: f64) -> f64 {
    LOST_AT / visibility
}

/// How far one sees in metres through air that takes out `extinction` a metre.
pub fn visibility_of(extinction: f64) -> f64 {
    LOST_AT / extinction
}

/// The share of its own colour that is kept through air of `optical_depth`.
#[cfg(test)]
pub fn kept(optical_depth: f64) -> f64 {
    (-optical_depth).exp()
}

/// The integral from 0 to `height` (over the ground) of the density of a fog of the land, `exp(-max(h, 0) / scale)`,
/// or of a `sea` bank `scale` metres high; both are that of the ground at and under it.
#[cfg(test)]
fn integral(height: f64, scale: f64, sea: bool) -> f64 {
    if height < 0.0 {
        height
    } else if sea {
        let falls = TOP_FALLS * scale;
        let into = (height - (scale - falls)).clamp(0.0, falls);
        height.min(scale) - 0.5 * into * into / falls
    } else {
        scale * (1.0 - (-height / scale).exp())
    }
}

/// The mean density, as a share of that at the ground, along a straight way whose height over the ground goes
/// from `from` to `to` metres.
#[cfg(test)]
pub fn profile_mean(from: f64, to: f64, scale: f64, sea: bool) -> f64 {
    let (from, to) = if (to - from).abs() < 1e-6 {
        (from - 1e-4, to + 1e-4)
    } else {
        (from, to)
    };
    (integral(to, scale, sea) - integral(from, scale, sea)) / (to - from)
}

/// How much denser than on ordinary ground and how much deeper a fog of the land is on ground as `low` as the fog's
/// ground says (`fog_field.rs`), when it `keeps_off` dry ground by so much: `fog_on` in `fog.wgsl`.
#[cfg(test)]
fn on(low: f64, keeps_off: f64, denser: f64) -> [f64; 2] {
    let lean = 2.0 * low - 1.0;
    let (dry, wet) = (keeps_off * lean.min(0.0), lean.max(0.0));
    [1.0 + dry + denser * wet, 1.0 + DEEPER * (dry + wet)]
}

/// The optical depth of a way of `length` metres through fog that takes `extinction` a metre at the ground.
#[cfg(test)]
pub fn path_depth(extinction: f64, scale: f64, from: f64, to: f64, length: f64) -> f64 {
    extinction * length * profile_mean(from, to, scale, false)
}

/// The haze of the damp air that a clear day of `clear_visibility` metres does not have, taken out a metre.
pub fn haze_excess(weather: &Weather, clear_visibility: f64) -> f64 {
    (weather.haze_extinction() - extinction(clear_visibility)).max(0.0)
}

/// What the passes over the frame are given of the fog (`Fog` in `fog.wgsl`): all noughts is none.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default, Pod, Zeroable)]
pub struct FogWords {
    /// What the fog takes out a metre at the ground and the height it thins over, and the same of the damp's
    /// haze.
    pub layer: [f32; 4],
    /// How far the fog's banks have drifted, east and north in metres, how far it keeps off dry ground, and the
    /// share of it that is a bank off the sea.
    pub drift: [f32; 4],
    /// The front of that bank in metres downwind past the coast's middle, the size of the fog's banks as a share
    /// of a deep one's, how much denser it is where the cold air collects, and the ground under the eye that it is
    /// measured from.
    pub front: [f32; 4],
    /// The coast's middle (east, north) and the way downwind.
    pub coast: [f32; 4],
    /// The fog's ground (`fog_field.rs`): the west and north of its first cell, a cell's size, and 1 when it is
    /// given.
    pub place: [f32; 4],
    /// The way to the sun and 1 when it is up.
    pub sun: [f32; 4],
    /// The fog's colour towards the sun and away from it.
    pub towards: [f32; 4],
    pub away: [f32; 4],
}

impl FogWords {
    /// Whether there is anything to draw: a fog, or a haze that is not the clear day's.
    pub fn any(&self) -> bool {
        self.layer[0] > 0.0 || self.layer[2] > 0.0
    }
}

fn smooth(from: f64, to: f64, value: f64) -> f64 {
    let along = ((value - from) / (to - from)).clamp(0.0, 1.0);
    along * along * (3.0 - 2.0 * along)
}

/// The most a light's tint reaches in the night and by day, between which a fog goes from being lit as the land is to
/// being as pale as it is by day.
const LIT: [f64; 2] = [0.425, 0.50];

/// The fog's colours towards the sun and away from it in `light`, from `frame.look`. By day, and in the twilight, a
/// fog is pale whatever the hour: it takes only a little of the light's colour, not its dimness; in the night it is
/// as dark as the land.
pub fn colours(light: Option<&Light>, look: &Look) -> [[f32; 3]; 2] {
    let [white, warm, cool] =
        ["fog_white", "fog_warm", "fog_cool"].map(|key| look.colour(key).map(f64::from));
    let Some(light) = light else {
        return [white.map(|part| part as f32); 2];
    };
    // the sun down is as low as it can be
    let low = light.towards.map_or(1.0, |towards| {
        let elevation = f64::from(towards[2]).clamp(-1.0, 1.0).asin().to_degrees();
        1.0 - smooth(LOW_SUN[0], LOW_SUN[1], elevation)
    });
    let warm = if light.towards.is_some() { warm } else { cool };
    let taken = f64::from(look.scalar("fog_tint"));
    let tint = light.tint.map(f64::from);
    let day = smooth(LIT[0], LIT[1], tint.into_iter().fold(0.0, f64::max));
    let mean = tint.iter().sum::<f64>() / 3.0;
    [warm, cool].map(|colour| {
        [0, 1, 2].map(|at| {
            let shown = white[at] + (colour[at] - white[at]) * low;
            let hue = 1.0 + (tint[at] / mean - 1.0) * taken;
            (shown * (tint[at] + (hue - tint[at]) * day)).min(1.0) as f32
        })
    })
}

/// The share of a deep fog's banks' size that the banks of a fog `depth` metres high are: from a third. By eye.
fn bank_size(depth: f64) -> f64 {
    0.3 + 0.7 * smooth(SHALLOW[0], 30.0, depth)
}

/// How far a fog that takes `extinction` a metre and stands `depth` metres high keeps off dry ground: a thin one, which
/// has just formed or nearly gone, lies only on low and wet ground, where a fog forms first (at Cabauw "along the
/// ground and in the small waterways": Izett and others 2019); a shallow one keeps off a little more than a deep
/// one; a dense, deep one only for the share `least`.
fn keeps_off_dry_ground(extinction: f64, depth: f64, least: f64) -> f64 {
    let thin = 1.0 - smooth(0.1, 0.5, extinction / DENSE_EXTINCTION);
    let shallow = 1.0 - smooth(SHALLOW[0], SHALLOW[1], depth);
    least + (1.0 - least) * thin.max(0.25 * shallow)
}

/// What the passes are given of the air of `weather` under `light`, looking as `look` (`frame.look`) says. The haze
/// of a clear day (`haze_visibility`) is the walk's own, and is not drawn from above.
pub fn words(weather: &Weather, light: Option<&Light>, look: &Look) -> FogWords {
    let clear_visibility = f64::from(look.scalar("haze_visibility")) * 1000.0;
    let fog = weather.fog_extinction();
    let haze = haze_excess(weather, clear_visibility);
    if fog <= 0.0 && haze <= 0.0 {
        return FogWords::default();
    }
    // the wind comes from `WindFrom` and goes the other way
    let from = weather.value(Quantity::WindFrom).to_radians();
    let [towards, away] = colours(light, look).map(|[red, green, blue]| [red, green, blue, 0.0]);
    FogWords {
        layer: [
            fog as f32,
            weather.fog_depth().max(0.1) as f32,
            haze as f32,
            look.scalar("fog_haze_metres"),
        ],
        drift: [
            0.0,
            0.0,
            keeps_off_dry_ground(
                fog,
                weather.fog_depth(),
                f64::from(look.scalar("fog_off_dry_ground")),
            ) as f32,
            weather.value(Quantity::SeaFog) as f32,
        ],
        front: [
            weather.value(Quantity::FogFront) as f32,
            bank_size(weather.fog_depth()) as f32,
            // the cold air collects under a fog of the land, not under one off the sea
            look.scalar("fog_low") * (1.0 - weather.value(Quantity::SeaFog) as f32),
            0.0,
        ],
        coast: [0.0, 0.0, -from.sin() as f32, -from.cos() as f32],
        place: [0.0; 4],
        sun: light
            .and_then(|light| light.towards)
            .map_or([0.0; 4], |[east, north, up]| [east, north, up, 1.0]),
        towards,
        away,
    }
}

/// The constants `fog.wgsl` reads, as WGSL.
pub fn constants() -> String {
    let lobes = crate::clouds::FINE_CELLS as f32;
    format!(
        "// the fog (`fog.rs`): over what share of its height a sea bank ends at its top, how wide its front is and how far it billows in shares of its height, how many billows the clouds' noise has across, and how much deeper a fog of the land is on the lowest ground\nconst FOG_TOP_FALLS: f32 = {TOP_FALLS:?};\nconst FOG_FRONT_SOFT: f32 = {FRONT_SOFT:?};\nconst FOG_FRONT_BILLOWS: f32 = {FRONT_BILLOWS:?};\nconst FOG_LOBES: f32 = {lobes:?};\nconst FOG_DEEPER: f32 = {DEEPER:?};\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::FRAME;
    use crate::weather::Pins;

    #[test]
    fn a_black_thing_at_the_visibility_keeps_two_per_cent_of_its_contrast() {
        assert!((kept(extinction(2000.0) * 2000.0) - 0.02).abs() < 1e-4);
    }

    #[test]
    fn looking_down_through_15_m_of_fog_of_200_m_takes_a_quarter_of_the_contrast() {
        let depth = path_depth(extinction(200.0), 15.0, 1000.0, 0.0, 1000.0);
        let lost = 1.0 - kept(depth);
        assert!((lost - 0.254).abs() < 0.01, "{lost}");
    }

    #[test]
    fn the_closed_integral_is_the_sum_of_many_short_steps() {
        for (from, to) in [
            (1.7, 0.0),
            (0.0, 40.0),
            (-1.0, 4.0),
            (500.0, -0.5),
            (3.0, 3.0),
        ] {
            for sea in [false, true] {
                let steps = 100_000;
                let summed: f64 = (0..steps)
                    .map(|step| {
                        let along = (f64::from(step) + 0.5) / f64::from(steps);
                        let height = (from + (to - from) * along).max(0.0);
                        if sea {
                            ((15.0 - height) / (TOP_FALLS * 15.0)).clamp(0.0, 1.0)
                        } else {
                            (-height / 15.0).exp()
                        }
                    })
                    .sum::<f64>()
                    / f64::from(steps);
                assert!(
                    (profile_mean(from, to, 15.0, sea) - summed).abs() < 1e-4,
                    "{from} {to} {sea}"
                );
            }
        }
    }

    #[test]
    fn a_sea_bank_has_a_top_over_which_there_is_none_and_under_which_it_is_whole() {
        let at = |height| profile_mean(height, height, 50.0, true);
        assert!((at(5.0) - 1.0).abs() < 1e-6 && (at(40.0) - 1.0).abs() < 1e-6);
        assert!(at(50.5) < 1e-6);
        // a wall: 40 m of the bank of the scenario behind its front hide two thirds of what is there
        assert!(kept(extinction(160.0) * 40.0) < 0.4);
    }

    #[test]
    fn a_fog_lies_first_and_deepest_on_low_wet_ground_and_evens_out_as_it_thickens() {
        // the optical depth over a place, against that over a pasture
        let column = |low, seen: f64, depth| {
            let look = FRAME.defaults();
            let least = f64::from(look.scalar("fog_off_dry_ground"));
            let keeps_off = keeps_off_dry_ground(extinction(seen), depth, least);
            let [denser, deeper] = on(low, keeps_off, f64::from(look.scalar("fog_low")));
            denser * deeper
        };
        for (seen, depth) in [(1000.0, 0.8), (200.0, 5.0), (40.0, 1.8), (100.0, 50.0)] {
            assert_eq!(column(0.5, seen, depth), 1.0);
            let steps: Vec<f64> = (0..=20)
                .map(|step| column(f64::from(step) / 20.0, seen, depth))
                .collect();
            assert!(steps.windows(2).all(|pair| pair[0] < pair[1]), "{steps:?}");
            assert!(*steps.last().unwrap() > 2.5, "{steps:?}");
        }
        // a first mist leaves the dry sand clear, a dense, deep fog does not
        assert!(column(0.0, 1000.0, 0.8) < 0.05);
        assert!(column(0.0, 100.0, 50.0) > 0.4);
    }

    #[test]
    fn a_dike_top_stands_out_of_a_shallow_fog_and_a_ditch_is_in_it() {
        let above = |height: f64| path_depth(extinction(200.0), 2.0, height, height, 100.0);
        assert!(above(4.0) < 0.3 * above(0.0));
        assert!((above(-1.0) / above(0.0) - 1.0).abs() < 1e-4);
    }

    #[test]
    fn the_plain_day_has_no_fog_and_no_haze_of_its_own() {
        let plain = Weather::default();
        assert!(!words(&plain, None, &FRAME.defaults()).any());
    }

    #[test]
    fn a_damp_day_is_hazed_and_a_fog_is_a_layer_of_its_own() {
        let damp = Pins::parse("humidity=0.98").unwrap().still();
        let haze = words(&damp, None, &FRAME.defaults());
        assert!(haze.layer[0] == 0.0 && haze.layer[2] > 0.0 && haze.any());
        let foggy = Pins::parse("visibility=200,fog_depth=15").unwrap().still();
        let fog = words(&foggy, None, &FRAME.defaults());
        assert!(fog.layer[0] > 0.015 && fog.layer[1] == 15.0, "{fog:?}");
    }

    #[test]
    fn a_low_sun_warms_the_fog_towards_it_and_cools_it_away_and_it_stays_pale() {
        let look = FRAME.defaults();
        let lightness = |colour: [f32; 3]| colour.into_iter().sum::<f32>() / 3.0;
        let [towards, away] = colours(Some(&Light::at(4.5)), &look);
        assert!(towards[0] / towards[2] > away[0] / away[2]);
        for hour in [3.0, 4.0, 4.5, 8.0, 12.0, 20.0] {
            for colour in colours(Some(&Light::at(hour)), &look) {
                assert!(
                    (0.84..=1.0).contains(&lightness(colour)),
                    "{hour} {colour:?}"
                );
            }
        }
        let [night, _] = colours(Some(&Light::at(0.0)), &look);
        assert!(lightness(night) < 0.7, "{night:?}");
        let [towards, away] = colours(Some(&Light::at(12.0)), &look);
        assert!((towards[0] - away[0]).abs() < 1e-3);
    }

    #[test]
    fn a_thin_fog_keeps_off_dry_ground_more_than_a_dense_one() {
        let at = |seen, depth| keeps_off_dry_ground(extinction(seen), depth, 0.4);
        assert!(at(100.0, 50.0) < at(2000.0, 50.0));
        assert!(at(100.0, 2.0) > at(100.0, 50.0));
    }
}
