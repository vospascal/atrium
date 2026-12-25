//! The sun of the map: where it stands at an hour of the day, and the light it gives then.
//!
//! The drawing has a light of its own, which is a convention of maps and not a sun: from the
//! north-west and high, where the sun never is at this latitude. That light is what is drawn until
//! an hour is asked for (`Screen::set_hour`); from then on the light is the sun's at that hour.
//!
//! **What is physics here, and what is the eye's.** Where the sun stands (`Sun::at`) and the colour
//! of its direct light (`direct`) are published formulas, tested against known figures. How bright
//! the picture is shown is not: light on the ground at noon is a hundred million times that of a
//! moonless night and the eye follows nearly all of it, so the screen cannot show the real ratio
//! and how much of it is shown (`ADAPTED`, `DUSK`, `NIGHT`, `NIGHT_COLOUR`) is by eye.
//!
//! **The picture's colours are encoded, the light is not.** A colour of the picture is a byte in the
//! sRGB encoding, which is close to the light's share raised to 1/2.2, so a share of light is
//! raised to that (`encoded`) before a colour is multiplied by it or mixed with it. Without it the
//! evening's ground, which has a tenth less blue than noon's, came out pink.
//!
//! **Light on flat ground at a low sun is not golden.** The simple clear-sky model here
//! (`on_the_ground`) says what the real sky does: as the direct light reddens, the blue sky's
//! share of the light on the ground grows, and the two come out near neutral. What is golden in
//! the evening is what faces the sun, so the direct light's colour goes to what is lit (the lit
//! patch of a crown, the tip of a tuft) and the ground is only less bright.

use std::f64::consts::TAU;

/// The latitude of the map, in degrees north: the Wadden coast (Texel is at 53.1).
pub const LATITUDE_DEGREES: f64 = 53.1;

/// The day of the year the map is drawn on, counted from 1 January as 1: the first of June, a
/// choice, when the meadows flower and the hay stands.
pub const DAY_OF_YEAR: f64 = 152.0;

/// Where the sun stands, in radians: how high over the horizon (under it when negative), and its
/// bearing, clockwise from north.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sun {
    pub elevation: f64,
    pub bearing: f64,
}

/// The sun's declination on a day of the year, in radians (Cooper 1969): 23.45 degrees times the
/// sine of the day's place in the year, zero at the equinoxes.
pub fn declination(day_of_year: f64) -> f64 {
    23.45_f64.to_radians() * (TAU * (284.0 + day_of_year) / 365.0).sin()
}

impl Sun {
    /// The sun at an hour of local solar time (12 is the sun due south) on a day of the year at
    /// a latitude: the altitude and azimuth of the astronomical triangle.
    pub fn on(day_of_year: f64, hour: f64, latitude_degrees: f64) -> Sun {
        let latitude = latitude_degrees.to_radians();
        let declination = declination(day_of_year);
        let hour_angle = (hour - 12.0) * (TAU / 24.0);
        let sine = latitude.sin() * declination.sin()
            + latitude.cos() * declination.cos() * hour_angle.cos();
        let east = -declination.cos() * hour_angle.sin();
        let north = declination.sin() * latitude.cos()
            - declination.cos() * latitude.sin() * hour_angle.cos();
        Sun {
            elevation: sine.clamp(-1.0, 1.0).asin(),
            bearing: east.atan2(north).rem_euclid(TAU),
        }
    }

    /// The sun of the map at an hour of its day.
    pub fn at(hour: f64) -> Sun {
        Sun::on(DAY_OF_YEAR, hour, LATITUDE_DEGREES)
    }

    /// The direction from a point towards the sun: east, north, up.
    pub fn direction(self) -> [f64; 3] {
        [
            self.bearing.sin() * self.elevation.cos(),
            self.bearing.cos() * self.elevation.cos(),
            self.elevation.sin(),
        ]
    }
}

/// How many atmospheres the sun's light crosses at an elevation, in radians (Kasten and Young
/// 1989): 1 straight up, about 38 at the horizon.
pub fn air_mass(elevation: f64) -> f64 {
    let degrees = elevation.to_degrees().max(0.0);
    1.0 / (elevation.max(0.0).sin() + 0.50572 * (degrees + 6.07995).powf(-1.6364))
}

/// The wavelengths the three colours of the screen stand for, in micrometres: red, green, blue.
const WAVELENGTHS: [f64; 3] = [0.612, 0.549, 0.465];

/// How much the air itself scatters out of a beam through one atmosphere at a wavelength, as an
/// optical depth (Leckner 1978, as in Bird and Riordan 1986).
fn air_depth(wavelength: f64) -> f64 {
    0.008735 * wavelength.powf(-4.08)
}

/// How much the haze takes out of a beam through one atmosphere (Ångström's law), for clear
/// country air: a turbidity of 0.1 and an exponent of 1.3.
fn haze_depth(wavelength: f64) -> f64 {
    0.1 * wavelength.powf(-1.3)
}

/// The share of what the haze takes out that it scatters and does not absorb (Bird and Riordan
/// 1986, rural air).
const HAZE_SCATTERS: f64 = 0.945;

/// How much of the sun's direct light arrives at an elevation, for red, green and blue: what the
/// air and the haze leave of a beam through that much air.
fn direct_arriving(elevation: f64) -> [f64; 3] {
    let mass = air_mass(elevation);
    WAVELENGTHS.map(|wavelength| (-(air_depth(wavelength) + haze_depth(wavelength)) * mass).exp())
}

/// The light on level ground at an elevation of the sun, for red, green and blue, as shares of
/// the sun's light above the air: the direct beam and the light of the sky, after the simple
/// clear-sky model of Bird and Riordan (1986) without its absorbers (ozone, water vapour), which
/// matter least in these three colours by day. Nothing once the sun is down: the twilight is not
/// in this model.
pub fn on_the_ground(elevation: f64) -> [f64; 3] {
    let (beam, sky) = beam_and_sky(elevation);
    [0, 1, 2].map(|colour| beam[colour] + sky[colour])
}

/// The share of the light on level ground that is left in the shadow of a thing, for red, green
/// and blue: the sky's light alone of the beam's and the sky's together. It is the sky's that
/// lights a shadow, so a shadow is bluer than the ground round it, and as the sun sinks the beam
/// weakens and the shadows fade. 1 once the sun is down.
pub fn in_shade(elevation: f64) -> [f64; 3] {
    let (beam, sky) = beam_and_sky(elevation);
    [0, 1, 2].map(|colour| {
        let all = beam[colour] + sky[colour];
        if all > 0.0 {
            sky[colour] / all
        } else {
            1.0
        }
    })
}

/// The sky's share of the light on level ground, as one number: its green's (`in_shade`). A face of the
/// ground turned from the sun keeps this much of level ground's light, and one turned to it gets the
/// sky's and more of the beam's.
pub fn sky_share(elevation: f64) -> f64 {
    in_shade(elevation)[1]
}

/// What the picture shows of a share of light on level ground, against the clear noon's: the power and the
/// share of the real fall that a shadow is shown by (`SHADE_SHOWN`).
pub fn shown_of_share(share: f64) -> f64 {
    1.0 - SHADE_SHOWN * (1.0 - encoded(share))
}

/// What a colour in the shadow of a thing is multiplied by at an elevation of the sun, for red, green and
/// blue (`Light::shade`).
pub fn shade_shown(elevation: f64) -> [f64; 3] {
    in_shade(elevation).map(shown_of_share)
}

/// The direct beam's light on level ground, and the sky's, for red, green and blue (`on_the_ground`).
fn beam_and_sky(elevation: f64) -> ([f64; 3], [f64; 3]) {
    if elevation <= 0.0 {
        return ([0.0; 3], [0.0; 3]);
    }
    let mass = air_mass(elevation);
    let up = elevation.sin();
    // the share of the haze's scattering that goes on downwards (their F_s, for an asymmetry of 0.65)
    let forward = 1.0 - 0.5 * ((-1.834 + 0.1762 * up) * up).exp();
    let parts = WAVELENGTHS.map(|wavelength| {
        let (air, haze) = (air_depth(wavelength), haze_depth(wavelength));
        let through_air = (-air * mass).exp();
        let not_absorbed = (-(1.0 - HAZE_SCATTERS) * haze * mass).exp();
        let not_scattered = (-HAZE_SCATTERS * haze * mass).exp();
        let direct = through_air * (-haze * mass).exp();
        let from_the_air = 0.5 * not_absorbed * (1.0 - through_air.powf(0.95));
        let from_the_haze = through_air.powf(1.5) * not_absorbed * (1.0 - not_scattered) * forward;
        (up * direct, up * (from_the_air + from_the_haze))
    });
    (
        [0, 1, 2].map(|colour| parts[colour].0),
        [0, 1, 2].map(|colour| parts[colour].1),
    )
}

/// A share of light as the share of an encoded colour: the sRGB encoding is near a power of 1/2.2.
fn encoded(share: f64) -> f64 {
    share.max(0.0).powf(1.0 / 2.2)
}

/// How much of the real fall of the light the picture shows, as the power the light's share of
/// noon's is raised to. By eye: the eye follows most of it.
const ADAPTED: f64 = 0.12;
/// How bright the picture is with the sun on the horizon, and in the night, as shares of noon's.
/// By eye.
const DUSK: f64 = 0.55;
const NIGHT: f64 = 0.42;
/// The colour the night gives the picture. By eye: the blue of a night seen by eyes used to it.
const NIGHT_COLOUR: [f64; 3] = [0.62, 0.76, 1.0];
/// Where the twilight has gone and the night is all there is, as the sun's elevation in degrees:
/// the end of nautical twilight.
const NIGHT_FROM_DEGREES: f64 = -12.0;

/// Where a lighthouse's lamp comes on and where its light has its whole strength in the dark, as the sun's
/// elevation in degrees: a light is switched on by a sensor of the daylight as the sun sets, and its beams show
/// as the sky darkens, whole at the end of civil twilight. By eye.
const LAMPS_ON_FROM_DEGREES: f64 = 1.0;
const LAMPS_WHOLE_FROM_DEGREES: f64 = -6.0;

/// How much of the real darkening of a shadow (`in_shade`) the picture shows. By eye: at noon a
/// shadow is then about as dark as the drawing's own (a dark green over the ground at a quarter),
/// and the drawn map keeps its light shadows; all of it would make them nearly half as bright as
/// the ground.
const SHADE_SHOWN: f64 = 0.5;

/// A shadow that changes a colour by less than this share is not drawn: it cannot be seen, and
/// at a low sun it is hundreds of metres long.
const SHADE_SEEN_FROM: f64 = 0.01;

/// The sun's angular radius, in degrees: half the 0.533 degrees it is across. A shadow's edge is
/// soft over the width this makes at its distance from what casts it, the penumbra.
pub const ANGULAR_RADIUS_DEGREES: f64 = 0.2665;

/// The elevation of the sun, in degrees, from which its direct light lights what faces it wholly. Under the
/// horizon there is no direct light at all, and in the first degrees over it the beam through 26 air masses
/// (`air_mass`) is a hundredth of noon's and the sky's light is what colours a thing. By eye: whole from four
/// degrees, some twenty-five minutes after sunrise in June, inside the golden hour.
const BEAM_WHOLE_FROM_DEGREES: f64 = 4.0;

/// How much of the direct light's colour lights what faces the sun, from 0 (the sun down: none, so nothing is
/// warmed in the twilight) to 1.
pub fn beam(elevation: f64) -> f64 {
    smoothstep(0.0, BEAM_WHOLE_FROM_DEGREES, elevation.to_degrees())
}

/// The light of an hour, as the shaders are given it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Light {
    /// The direction from a point towards the sun (east, north, up), or `None` when it is down
    /// and nothing is lit by it.
    pub towards: Option<[f32; 3]>,
    /// The colour of the sun's direct light, as shares of noon's with the largest 1: what is lit
    /// by it is mixed with this where the drawing mixes with white.
    pub direct: [f32; 3],
    /// How much of `direct` lights what faces the sun (`beam`): 0 when the sun is down.
    pub beam: f32,
    /// What the finished picture of the world is multiplied by: 1 at noon.
    pub tint: [f32; 3],
    /// What a colour in the shadow of a thing is multiplied by, for red, green and blue, or `None`
    /// when there are no shadows to see (the sun down, or too low for them to show).
    pub shade: Option<[f32; 3]>,
    /// The sky's share of the light on level ground (`sky_share`): 1 when the sun is down.
    pub sky_share: f32,
    /// How much the lamps of the lighthouses show, from 0 by day to 1 in the dark (`LAMPS_ON_FROM_DEGREES`).
    pub lamps: f32,
}

impl Light {
    /// The light at an hour of the map's day.
    pub fn at(hour: f64) -> Light {
        Light::of(Sun::at(hour), Sun::at(12.0))
    }

    fn of(sun: Sun, noon: Sun) -> Light {
        let largest = |colour: [f64; 3]| colour.into_iter().fold(f64::MIN_POSITIVE, f64::max);
        let direct = {
            let (now, then) = (
                direct_arriving(sun.elevation),
                direct_arriving(noon.elevation),
            );
            let shares = [0, 1, 2].map(|colour| now[colour] / then[colour]);
            shares.map(|share| encoded(share / largest(shares)))
        };
        // the ground's light as shares of noon's: its colour, and how bright it is shown
        let (now, then) = (on_the_ground(sun.elevation), on_the_ground(noon.elevation));
        let shares = [0, 1, 2].map(|colour| now[colour] / then[colour]);
        let brightest = largest(shares);
        let by_day = shares.map(|share| encoded(share / brightest));
        // from the horizon down to the end of twilight the day's colour gives way to the night's
        let day = smoothstep(NIGHT_FROM_DEGREES, 0.0, sun.elevation.to_degrees());
        let colour = [0, 1, 2].map(|at| {
            let day_colour = if sun.elevation > 0.0 { by_day[at] } else { 1.0 };
            NIGHT_COLOUR[at] + (day_colour - NIGHT_COLOUR[at]) * day
        });
        let shown = brightest
            .min(1.0)
            .powf(ADAPTED)
            .max(NIGHT + (DUSK - NIGHT) * day);
        let shade = shade_shown(sun.elevation);
        let seen = shade.iter().any(|share| 1.0 - share >= SHADE_SEEN_FROM);
        Light {
            towards: (sun.elevation > 0.0).then(|| sun.direction().map(|part| part as f32)),
            direct: direct.map(|share| share as f32),
            beam: beam(sun.elevation) as f32,
            tint: colour.map(|share| (share * shown) as f32),
            shade: (sun.elevation > 0.0 && seen).then(|| shade.map(|share| share as f32)),
            sky_share: sky_share(sun.elevation) as f32,
            lamps: (1.0
                - smoothstep(
                    LAMPS_WHOLE_FROM_DEGREES,
                    LAMPS_ON_FROM_DEGREES,
                    sun.elevation.to_degrees(),
                )) as f32,
        }
    }
}

fn smoothstep(from: f64, to: f64, value: f64) -> f64 {
    let along = ((value - from) / (to - from)).clamp(0.0, 1.0);
    along * along * (3.0 - 2.0 * along)
}

/// The `H` key: the hour after `hour`, noon when the light was the drawing's own; `back_to_drawn`
/// (with shift) is the drawing's own light again.
pub fn hour_after(hour: Option<f64>, back_to_drawn: bool) -> Option<f64> {
    match (back_to_drawn, hour) {
        (true, _) => None,
        (false, None) => Some(12.0),
        (false, Some(hour)) => Some((hour.floor() + 1.0).rem_euclid(24.0)),
    }
}

/// Why an hour is refused, if it is: it is a number from 0 up to 24.
pub fn refusal(hour: f64) -> Option<String> {
    (!(0.0..24.0).contains(&hour))
        .then(|| format!("an hour of the day is from 0 up to 24 (local solar time), not {hour}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    /// A bearing due south.
    const SOUTH: f64 = PI;

    fn degrees(radians: f64) -> f64 {
        radians.to_degrees()
    }

    #[test]
    fn the_sun_stands_where_the_almanac_has_it() {
        // the declination: zero at the equinoxes, 23.45 degrees at the solstices
        assert!(degrees(declination(81.0)).abs() < 0.3);
        assert!((degrees(declination(172.0)) - 23.45).abs() < 0.01);
        assert!((degrees(declination(355.0)) + 23.45).abs() < 0.01);
        // at noon it is due south and 90 degrees less the latitude plus the declination high
        let noon = Sun::on(172.0, 12.0, 53.1);
        assert!((degrees(noon.elevation) - (90.0 - 53.1 + 23.45)).abs() < 0.01);
        assert!((noon.bearing - SOUTH).abs() < 1e-9);
        // at midnight in June it is due north and 13.45 degrees under the horizon there
        let midnight = Sun::on(172.0, 0.0, 53.1);
        assert!((degrees(midnight.elevation) + (90.0 - 53.1 - 23.45)).abs() < 0.01);
        assert!(midnight.bearing.min(TAU - midnight.bearing) < 1e-6);
        // at an equinox it rises due east at six and sets due west at eighteen, everywhere
        let (rise, set) = (Sun::on(81.0, 6.0, 53.1), Sun::on(81.0, 18.0, 53.1));
        assert!(degrees(rise.elevation).abs() < 0.3 && degrees(set.elevation).abs() < 0.3);
        assert!((degrees(rise.bearing) - 90.0).abs() < 0.5, "{rise:?}");
        assert!((degrees(set.bearing) - 270.0).abs() < 0.5, "{set:?}");
        // the longest day at 53.1 north is 16.7 hours from the sun's centre on the horizon to its centre
        // there again, without the air's bending of the light (which adds ten minutes or so)
        let half_day = (-(53.1_f64.to_radians().tan() * declination(172.0).tan())).acos();
        let hours = 2.0 * half_day * 24.0 / TAU;
        assert!((hours - 16.7).abs() < 0.05, "{hours}");
        let at_rise = Sun::on(172.0, 12.0 - hours / 2.0, 53.1);
        assert!(degrees(at_rise.elevation).abs() < 1e-6);
        // in the morning the sun is in the east, in the evening in the west, and the direction is a unit
        let (morning, evening) = (Sun::at(8.0).direction(), Sun::at(18.0).direction());
        assert!(morning[0] > 0.0 && evening[0] < 0.0);
        for part in [morning, evening] {
            assert!((part.iter().map(|one| one * one).sum::<f64>() - 1.0).abs() < 1e-12);
        }
    }

    #[test]
    fn the_air_between_is_one_atmosphere_overhead_and_thirty_eight_at_the_horizon() {
        assert!((air_mass(PI / 2.0) - 1.0).abs() < 0.001);
        assert!((air_mass(30.0_f64.to_radians()) - 2.0).abs() < 0.01);
        assert!((air_mass(0.0) - 38.0).abs() < 0.3, "{}", air_mass(0.0));
    }

    #[test]
    fn the_direct_light_reddens_as_the_sun_sinks_and_the_ground_s_light_stays_near_neutral() {
        let noon = Light::at(12.0);
        assert_eq!(noon.direct, [1.0; 3]);
        assert_eq!(noon.tint, [1.0; 3]);
        assert!(noon.towards.is_some());
        // an hour before sunset the direct light is orange: red whole, less green, little blue
        let low = Light::of(
            Sun {
                elevation: 5.0_f64.to_radians(),
                bearing: 5.0,
            },
            Sun::at(12.0),
        );
        let [red, green, blue] = low.direct;
        assert!(
            red == 1.0 && green < 0.85 && blue < 0.5 && blue < green,
            "{:?}",
            low.direct
        );
        // while the light on the ground, with the sky's in it, is within a twentieth of neutral
        let [red, green, blue] = low.tint;
        let most = red.max(green).max(blue);
        assert!(
            [red, green, blue].iter().all(|part| *part > 0.95 * most),
            "{:?}",
            low.tint
        );
        // more blue reaches the ground from the sky than from the sun at any height
        for elevation in [5.0_f64, 20.0, 58.0] {
            let ground = on_the_ground(elevation.to_radians());
            let direct = direct_arriving(elevation.to_radians());
            let up = elevation.to_radians().sin();
            assert!(ground[2] > up * direct[2] && ground[2] > 0.0, "{elevation}");
        }
    }

    #[test]
    fn the_picture_is_whole_at_noon_and_never_brighter_and_the_night_is_blue_and_unlit() {
        let mut last = 0.0;
        for hour in [0.0, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0, 12.0] {
            let light = Light::at(hour);
            assert!(
                light.tint.iter().all(|part| (0.0..=1.0).contains(part)),
                "{hour}"
            );
            // the green is as good a measure as any of how bright it is
            assert!(light.tint[1] >= last - 1e-6, "{hour}: {:?}", light.tint);
            last = light.tint[1];
        }
        // the afternoon is the morning turned round
        for hours in [1.0, 4.0, 7.5] {
            let (before, after) = (Light::at(12.0 - hours), Light::at(12.0 + hours));
            for colour in 0..3 {
                assert!((before.tint[colour] - after.tint[colour]).abs() < 1e-5);
            }
        }
        // midnight in June here is still twilight (the sun is 15 degrees down at most), winter's is not
        let night = Light::of(Sun::on(355.0, 0.0, 53.1), Sun::at(12.0));
        assert_eq!(night.towards, None);
        let expected = NIGHT_COLOUR.map(|part| (part * NIGHT) as f32);
        assert_eq!(night.tint, expected);
        assert!(night.tint[2] > night.tint[0]);
    }

    #[test]
    fn the_lamps_are_off_by_day_and_whole_in_the_dark_and_come_on_as_the_sun_sets() {
        assert_eq!(Light::at(12.0).lamps, 0.0);
        assert_eq!(Light::at(8.0).lamps, 0.0);
        // midnight in June, the sun 13 degrees down
        assert_eq!(Light::at(0.0).lamps, 1.0);
        let mut last = 0.0;
        for hour in [19.0, 20.0, 21.0, 21.5, 22.0, 22.5, 23.0, 24.0] {
            let lamps = Light::at(hour).lamps;
            assert!(lamps >= last, "{hour}: {lamps}");
            last = lamps;
        }
    }

    /// What a lit leaf's colour is multiplied by at most (`trees.wgsl`: towards the direct light's colour by
    /// the beam) and the picture's tint over it: red against green of the light itself.
    fn light_on_a_crown(light: Light) -> [f32; 2] {
        [0, 1].map(|colour| (1.0 + light.beam * (light.direct[colour] - 1.0)) * light.tint[colour])
    }

    #[test]
    fn under_the_horizon_the_light_on_a_crown_is_never_warm() {
        let noon = Sun::at(12.0);
        let mut under = 0;
        for day in 1..=365 {
            for step in 0..24 * 12 {
                let sun = Sun::on(f64::from(day), f64::from(step) / 12.0, LATITUDE_DEGREES);
                if sun.elevation > 0.0 {
                    continue;
                }
                under += 1;
                let light = Light::of(sun, noon);
                let [red, green] = light_on_a_crown(light);
                assert_eq!(light.beam, 0.0, "day {day}, step {step}");
                assert!(red <= green, "day {day}, step {step}: {red} {green}");
            }
        }
        assert!(under > 365 * 60);
        // the beam comes in from the horizon and is whole in the golden hour
        assert_eq!(beam(0.0), 0.0);
        assert!(beam(1.5_f64.to_radians()) < 0.5);
        assert_eq!(beam(4.0_f64.to_radians()), 1.0);
        // and the shaders that warm what faces the sun ask it
        let trees = include_str!("trees.wgsl");
        assert_eq!(trees.matches("view.sun.w").count(), 2);
    }

    #[test]
    fn a_shadow_is_lit_by_the_sky_alone_so_it_is_bluer_and_fades_as_the_sun_sinks() {
        // high sun: the sky gives a fifth to a third of the light on the ground, more of the blue
        let high = in_shade(55_f64.to_radians());
        assert!((0.15..0.25).contains(&high[0]), "{high:?}");
        assert!((0.25..0.4).contains(&high[2]), "{high:?}");
        assert!(high[2] > high[1] && high[1] > high[0]);
        // lower, more of it is the sky's; down, there is no beam to cast a shadow
        let mut last = high;
        for degrees in [40.0, 25.0, 12.0, 6.0, 2.0] {
            let now = in_shade(f64::to_radians(degrees));
            assert!(
                now.iter().zip(last).all(|(now, then)| *now > then),
                "{degrees}: {now:?}"
            );
            last = now;
        }
        assert_eq!(in_shade(-0.01), [1.0; 3]);
        // the picture's shadow: at noon about as dark as the drawing's, which mixes a quarter of a
        // dark green over the ground (about three quarters of a mid green), bluer than it, and none
        // by night
        let noon = Light::at(12.0).shade.unwrap();
        assert!(
            noon.iter().all(|share| (0.68..0.82).contains(share)),
            "{noon:?}"
        );
        assert!(noon[2] > noon[0]);
        assert_eq!(Light::at(0.0).shade, None);
        // an hour before sunset still has shadows, the last minutes before it none to see
        assert!(Light::at(19.0).shade.is_some());
        let sunset = (0..1000)
            .map(|step| 16.0 + f64::from(step) * 0.006)
            .find(|hour| Sun::at(*hour).elevation <= 0.0)
            .unwrap();
        assert_eq!(Light::at(sunset - 0.02).shade, None);
    }

    #[test]
    fn the_key_goes_round_the_day_from_noon_and_shift_goes_back_to_the_drawing() {
        assert_eq!(hour_after(None, false), Some(12.0));
        assert_eq!(hour_after(Some(12.5), false), Some(13.0));
        assert_eq!(hour_after(Some(23.0), false), Some(0.0));
        assert_eq!(hour_after(Some(7.0), true), None);
    }

    #[test]
    fn an_hour_is_from_nought_up_to_twenty_four() {
        assert_eq!(refusal(0.0), None);
        assert_eq!(refusal(23.99), None);
        assert!(refusal(24.0).is_some());
        assert!(refusal(-1.0).is_some());
        assert!(refusal(f64::NAN).is_some());
    }
}
