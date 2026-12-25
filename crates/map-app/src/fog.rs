//! The air as it is seen through: haze and fog, one rule for both (`fog.wgsl` does the same for every pixel of the
//! frame, in the pass that composes it).
//!
//! What is seen through air of optical depth `τ` keeps `exp(-τ)` of its own colour and is the air's colour for the
//! rest; air in which one sees `V` metres takes 3.912 / V out of the light a metre (Koschmieder, the contrast a
//! black thing has left at V is 2 %). Fog is thinner the higher over the ground it is: its density falls as
//! `exp(-height / scale)`, where `scale` is the weather's fog depth, over the ground smoothed over some tens of
//! metres (`fog_field.rs`), so it lies in hollows and ditches and a dike stands out of it. Along a straight way
//! the integral of that is closed (`profile_mean`), so nothing is marched.

use bytemuck::{Pod, Zeroable};

use crate::look::Look;
use crate::sun::Light;
use crate::weather::{Quantity, Weather};

/// The contrast at which a thing is lost in the air, 2 %: `ln(1 / 0.02)` (Koschmieder).
pub const LOST_AT: f64 = 3.912;

/// What a dense fog takes out of the light a metre (the weather's densest, 100 m of sight), against which the
/// patches of a thinner fog are measured.
const DENSE_EXTINCTION: f64 = LOST_AT / 100.0;
/// Under the first of these depths in metres a fog is all patches, over the second its depth does not matter. By eye.
const SHALLOW: [f64; 2] = [2.0, 12.0];

/// The elevation of the sun in degrees under which the fog has its low sun's colours and over which its high sun's.
const LOW_SUN: [f64; 2] = [5.0, 30.0];

pub fn extinction(visibility: f64) -> f64 {
    LOST_AT / visibility
}

/// The share of its own colour that is kept through air of `optical_depth`.
#[cfg(test)]
pub fn kept(optical_depth: f64) -> f64 {
    (-optical_depth).exp()
}

/// The integral from 0 to `height` (over the ground) of the density `exp(-max(h, 0) / scale)`, which is that of
/// the ground at and under it.
#[cfg(test)]
fn integral(height: f64, scale: f64) -> f64 {
    if height < 0.0 {
        height
    } else {
        scale * (1.0 - (-height / scale).exp())
    }
}

/// The mean density, as a share of that at the ground, along a straight way whose height over the ground goes
/// from `from` to `to` metres.
#[cfg(test)]
pub fn profile_mean(from: f64, to: f64, scale: f64) -> f64 {
    if (to - from).abs() < 1e-6 {
        (-from.max(0.0) / scale).exp()
    } else {
        (integral(to, scale) - integral(from, scale)) / (to - from)
    }
}

/// The optical depth of a way of `length` metres through fog that takes `extinction` a metre at the ground.
#[cfg(test)]
pub fn path_depth(extinction: f64, scale: f64, from: f64, to: f64, length: f64) -> f64 {
    extinction * length * profile_mean(from, to, scale)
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
    /// How far the fog's banks have drifted, east and north in metres, the share of it in patches, and the share
    /// of it that is a bank off the sea.
    pub drift: [f32; 4],
    /// The front of that bank in metres downwind past the coast's middle, the size of the fog's patches as a share
    /// of a deep one's, how much denser it is where the cold air collects, and its ground under the eye.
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

/// The share of a deep fog's banks' size that the patches of a fog `depth` metres high are: from a third. By eye.
fn patch_size(depth: f64) -> f64 {
    0.3 + 0.7 * smooth(SHALLOW[0], 30.0, depth)
}

/// The share of the fog that is in banks and thin places when it takes `extinction` a metre and stands `depth`
/// metres high: a thin fog lies all in patches and a shallow one a little more than a deep one; a dense, deep one only for the share
/// `least`.
fn patchiness(extinction: f64, depth: f64, least: f64) -> f64 {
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
            patchiness(
                fog,
                weather.fog_depth(),
                f64::from(look.scalar("fog_patches")),
            ) as f32,
            weather.value(Quantity::SeaFog) as f32,
        ],
        front: [
            weather.value(Quantity::FogFront) as f32,
            patch_size(weather.fog_depth()) as f32,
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
            let steps = 100_000;
            let summed: f64 = (0..steps)
                .map(|step| {
                    let height = from + (to - from) * (f64::from(step) + 0.5) / f64::from(steps);
                    (-height.max(0.0) / 15.0).exp()
                })
                .sum::<f64>()
                / f64::from(steps);
            assert!(
                (profile_mean(from, to, 15.0) - summed).abs() < 1e-6,
                "{from} {to}"
            );
        }
    }

    #[test]
    fn a_dike_top_stands_out_of_a_shallow_fog_and_a_ditch_is_in_it() {
        let above = |height: f64| path_depth(extinction(200.0), 2.0, height, height, 100.0);
        assert!(above(4.0) < 0.3 * above(0.0));
        assert_eq!(above(-1.0), above(0.0));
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
    fn a_thin_fog_is_more_in_patches_than_a_dense_one() {
        let at = |seen, depth| patchiness(extinction(seen), depth, 0.4);
        assert!(at(100.0, 50.0) < at(2000.0, 50.0));
        assert!(at(100.0, 2.0) > at(100.0, 50.0));
    }
}
