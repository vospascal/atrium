//! The clouds over the map: where they are, how they drift and what their shadow does to the light. A
//! field of noise in world metres at the clouds' base, drifting with the wind, over a threshold that
//! leaves as much of the sky cloud as the weather says (`weather/`). The shader is `cloud.wgsl`, the
//! same arithmetic; nothing is stored in a texture, so a change of wind or cover writes a few numbers.
//!
//! **Physics and the eye.** Sizes, heights and the light under an overcast sky are from the figures in the
//! README ("Weather and clouds"); what is by eye is marked so.

use std::sync::LazyLock;

use bytemuck::{Pod, Zeroable};

use crate::sun::{self, Light};
use crate::weather::Weather;
use crate::wind::Wind;

/// The clouds drift faster than the wind at 10 m that the map says, by this much: the ground's friction
/// slows the wind under them. By eye.
const WIND_ALOFT: f64 = 1.5;

/// The fine part of the field drifts past the broad one at this speed across the wind, in m/s, so a cloud
/// changes its shape as it goes, over a few minutes. By eye.
const EVOLVE_METRES_PER_SECOND: f64 = 1.2;

/// The sizes of the noise's cells in metres: the broad one makes clouds about half a kilometre to a
/// kilometre across and about as far apart, the fine one their lumpy shape, the fray (a third of the fine)
/// their ragged edges.
const BROAD_METRES: f64 = 850.0;
const FINE_METRES: f64 = 330.0;
/// How much of the field each of the three is. They sum to 1.
const WEIGHTS: [f64; 3] = [0.60, 0.29, 0.11];
/// The noise is made once, into a picture that repeats (`noise_map`): the broad part in its first channel,
/// this many cells across, and the fine part with the fray in its second, that many fine cells across, so
/// that the clouds come again every 54 km and their lumps every 11 km. A shader reads two texels where it
/// would have worked out three noises.
pub const BROAD_CELLS: u32 = 64;
pub const FINE_CELLS: u32 = 32;
/// The picture's side in texels: 16 to a broad cell and more than 10 to a fray cell.
pub const MAP_SIDE: u32 = 1024;
/// Half the width of a shadow's edge, in the field's units: about 40 m, the ragged edge of a cumulus. By eye.
pub const SOFTNESS: f64 = 0.025;

/// From this cover on the sun is lost all over, and by `OVERCAST_FULL` the light is that of an overcast sky.
const OVERCAST_FROM: f64 = 0.75;
const OVERCAST_FULL: f64 = 0.98;
/// How much darker the clouds of an overcast sky are seen than a fair-weather cloud. By eye.
const SEEN_OVERCAST: f32 = 0.82;
/// The colour of deep cloud, by day; `CloudWords::look` is what the light makes of it. By eye.
const GREY: [f32; 3] = [0.76, 0.79, 0.83];
/// Walking, and from above, the clouds are seen: from above only from this far over their base.
const SEEN_FROM_OVER_THE_BASE: f64 = 50.0;
/// A view of the map from under this height has no cloud before it, however low the clouds are, in metres: what is
/// looked at is never behind one.
const KEPT_CLEAR_METRES: f64 = 900.0;

/// Whether the clouds of `words` can be seen from an eye `up` metres high: in the sky of a walk, or over the
/// land from above them.
pub fn seen(words: &CloudWords, walking: bool, up: f64) -> bool {
    words.look[3] > 0.0
        && (walking
            || up > f64::from(words.field[2]).max(KEPT_CLEAR_METRES) + SEEN_FROM_OVER_THE_BASE)
}

/// The colour of an overcast sky's light against a clear one's: a little cool. By eye.
const OVERCAST_COLOUR: [f64; 3] = [0.98, 1.0, 1.03];

/// The clouds take nothing while the sun is down, and all of what they take from this sine of its height on (10
/// degrees): else a covered sky goes dark in one jump as the sun comes up and light again as it sets. By eye.
const SHADE_WHOLE_FROM: f32 = 0.17;

/// How overcast the sky is, 0 to 1: the share of the sun's direct light lost all over, where the clouds
/// no longer stand apart. 0 up to a broken sky.
pub fn overcast(cover: f64) -> f64 {
    let along = ((cover - OVERCAST_FROM) / (OVERCAST_FULL - OVERCAST_FROM)).clamp(0.0, 1.0);
    along * along * (3.0 - 2.0 * along)
}

/// A number from 0 to 1 belonging to a cell and a salt (`cloud_hash` in `cloud.wgsl`).
fn hash(cell: [i32; 2], salt: u32) -> f32 {
    let mut value = (cell[0] as u32).wrapping_mul(1597334677)
        ^ (cell[1] as u32).wrapping_mul(3812015801)
        ^ salt.wrapping_mul(2798796415);
    value = (value ^ (value >> 16)).wrapping_mul(2246822519);
    value = (value ^ (value >> 13)).wrapping_mul(3266489917);
    value ^= value >> 16;
    (value >> 8) as f32 / 16777216.0
}

/// Smooth value noise from 0 to 1 at `at`, in cells, repeating every `cells` of them.
fn noise(at: [f32; 2], salt: u32, cells: u32) -> f32 {
    let cell = [at[0].floor() as i32, at[1].floor() as i32];
    let part = [at[0] - at[0].floor(), at[1] - at[1].floor()];
    let blend = part.map(|part| part * part * (3.0 - 2.0 * part));
    let mix = |from: f32, to: f32, share: f32| from + (to - from) * share;
    let corner = |east: i32, north: i32| {
        let wrapped = [cell[0] + east, cell[1] + north].map(|part| part.rem_euclid(cells as i32));
        hash(wrapped, salt)
    };
    let south = mix(corner(0, 0), corner(1, 0), blend[0]);
    let north = mix(corner(0, 1), corner(1, 1), blend[0]);
    mix(south, north, blend[1])
}

/// The clouds' noise as a picture of `MAP_SIDE` texels a side, two bytes a texel, row by row: the broad part,
/// and the fine part with the fray. What the shaders and `field` read.
pub fn noise_map() -> &'static [u8] {
    static MAP: LazyLock<Vec<u8>> = LazyLock::new(|| {
        let [_, fine_weight, fray_weight] = WEIGHTS.map(|weight| weight as f32);
        let byte = |value: f32| (value * 255.0).round() as u8;
        let mut map = Vec::with_capacity((2 * MAP_SIDE * MAP_SIDE) as usize);
        for row in 0..MAP_SIDE {
            for column in 0..MAP_SIDE {
                let at = |cells: u32| {
                    [column, row].map(|texel| (texel as f32 + 0.5) * cells as f32 / MAP_SIDE as f32)
                };
                let broad = noise(at(BROAD_CELLS), 3001, BROAD_CELLS);
                let fine = noise(at(FINE_CELLS), 3002, FINE_CELLS);
                let fray = noise(at(3 * FINE_CELLS), 3003, 3 * FINE_CELLS);
                map.push(byte(broad));
                map.push(byte(
                    (fine_weight * fine + fray_weight * fray) / (fine_weight + fray_weight),
                ));
            }
        }
        map
    });
    &MAP
}

/// A channel of `noise_map` at `at`, in pictures across, read as the shader's sampler reads it: the four
/// texels round the point, the picture repeating.
pub fn read(channel: usize, at: [f32; 2]) -> f32 {
    let map = noise_map();
    let side = MAP_SIDE as i32;
    let texel = at.map(|part| part * MAP_SIDE as f32 - 0.5);
    let first = texel.map(|part| part.floor());
    let part = [texel[0] - first[0], texel[1] - first[1]];
    let value = |east: i32, north: i32| {
        let column = (first[0] as i32 + east).rem_euclid(side);
        let row = (first[1] as i32 + north).rem_euclid(side);
        f32::from(map[2 * (row * side + column) as usize + channel]) / 255.0
    };
    let mix = |from: f32, to: f32, share: f32| from + (to - from) * share;
    mix(
        mix(value(0, 0), value(1, 0), part[0]),
        mix(value(0, 1), value(1, 1), part[0]),
        part[1],
    )
}

/// The field at a point of the cloud base, in metres east and north, drifted by `drift`
/// (`cloud_field`): higher where there is more cloud.
pub fn field(point: [f64; 2], drift: [f32; 4]) -> f32 {
    let [east, north] = point.map(|part| part as f32);
    let broad_across = (BROAD_METRES * f64::from(BROAD_CELLS)) as f32;
    let broad = read(
        0,
        [
            (east - drift[0]) / broad_across,
            (north - drift[1]) / broad_across,
        ],
    );
    let [wa, wb, wc] = WEIGHTS.map(|weight| weight as f32);
    wa * broad + (wb + wc) * detail(point, drift)
}

/// The fine part of the field with its fray, 0 to 1, at a point as `field` has it.
pub fn detail(point: [f64; 2], drift: [f32; 4]) -> f32 {
    let fine_across = (FINE_METRES * f64::from(FINE_CELLS)) as f32;
    let [east, north] = point.map(|part| part as f32);
    read(
        1,
        [
            (east - drift[2]) / fine_across,
            (north - drift[3]) / fine_across,
        ],
    )
}

/// The field's values over a wide area, sorted: what the threshold for a cover is read from.
static VALUES: LazyLock<Vec<f32>> = LazyLock::new(|| {
    // 90 000 points 137 m apart, well off the noise's own lattices
    let mut values: Vec<f32> = (0..300)
        .flat_map(|row| {
            (0..300).map(move |column| {
                field(
                    [f64::from(column) * 137.3, f64::from(row) * 141.9],
                    [0.0; 4],
                )
            })
        })
        .collect();
    values.sort_by(f32::total_cmp);
    values
});

/// What the field must be over to be cloud, so that `cover` of the sky is: a cover of 1 is under every
/// value, and of 0 over every one, each by the softness of the edge.
pub fn threshold(cover: f64) -> f32 {
    let soft = SOFTNESS as f32;
    if cover >= 1.0 {
        return -soft - 1.0e-3;
    }
    if cover <= 0.0 {
        return 1.0 + soft;
    }
    let values = &*VALUES;
    values[((1.0 - cover) * (values.len() - 1) as f64).round() as usize]
}

/// How fast `wind` carries the broad and the fine part of the field, in m/s east and north: what `field`'s drift is
/// added up from (`carried.rs`).
pub fn carried_by(wind: Wind) -> [f64; 4] {
    let [east, north] = wind.towards();
    let speed = wind.speed() * WIND_ALOFT;
    // the fine part goes across the wind too, so the shapes change even as they go
    [
        east * speed,
        north * speed,
        east * speed - north * EVOLVE_METRES_PER_SECOND,
        north * speed + east * EVOLVE_METRES_PER_SECOND,
    ]
}

/// The constants `cloud.wgsl` reads, as WGSL.
pub fn constants() -> String {
    let [a, b, c] = WEIGHTS;
    let broad = BROAD_METRES * f64::from(BROAD_CELLS);
    let detail = FINE_METRES * f64::from(FINE_CELLS);
    let rest = b + c;
    let whole = threshold(1.0);
    let [red, green, blue] = GREY;
    format!(
        "// the clouds' noise (`clouds.rs`): how many metres each channel of its picture is across and the share of each, the lowest sine of the sun's height the way to the cloud is followed at, and the threshold of a whole sky\nconst CLOUD_BROAD_ACROSS: f32 = {broad:?};\nconst CLOUD_DETAIL_ACROSS: f32 = {detail:?};\nconst CLOUD_WEIGHTS: vec2<f32> = vec2<f32>({a:?}, {rest:?});\nconst CLOUD_LOWEST_SUN: f32 = {LOWEST_SUN:?};\nconst CLOUD_WHOLE_FROM: f32 = {whole:?};\n// under this height the map is seen with no cloud before it, m\nconst CLOUD_KEPT_CLEAR: f32 = {KEPT_CLEAR_METRES:?};\n// the colour of deep cloud\nconst CLOUD_GREY: vec3<f32> = vec3<f32>({red:?}, {green:?}, {blue:?});\n"
    )
}

/// What the shaders are given of the clouds (`Clouds` in `cloud.wgsl`), all nothing under a clear sky.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default, Pod, Zeroable)]
pub struct CloudWords {
    /// From a pixel of the world's picture to the point it shows: the way from the camera is
    /// `(x * ray_x + y * ray_y + ray_base) * depth` (`Camera::view_rows` turned round, `pixel_rays`).
    pub ray_x: [f32; 4],
    pub ray_y: [f32; 4],
    pub ray_base: [f32; 4],
    /// The threshold, the softness, the base's height, and 1 when a shadow is to be seen.
    pub field: [f32; 4],
    /// How far the field has drifted (`Carried::clouds`).
    pub drift: [f32; 4],
    /// Towards the sun, and how far the clouds of the showers' cells have closed (`Weather::cells_closed`).
    pub sun: [f32; 4],
    /// What a colour in the shadow of a cloud is multiplied by.
    pub shade: [f32; 4],
    /// For the clouds that are seen (`passes.wgsl`): what the light of the hour and an overcast sky make of
    /// their colour, and 1 when there is cloud.
    pub look: [f32; 4],
}

impl CloudWords {
    /// The clouds of `weather` when they have drifted `drift`, in `light` (the drawing's own light, whose
    /// sun stands `drawn` towards, when `None`). No shadow with the sun down.
    pub fn of(
        weather: &Weather,
        drift: [f32; 4],
        light: Option<&Light>,
        drawn: [f32; 3],
    ) -> CloudWords {
        let cover = weather.sky_cover();
        if cover == 0.0 {
            return CloudWords::default();
        }
        // on a showery day the sky between the cells is broken, and theirs is whole
        let between = weather.cover_between_cells();
        let closed = weather.cells_closed() as f32;
        let flat = overcast(between) as f32;
        let tint = light.map_or([1.0; 3], |light| light.tint);
        let dull = 1.0 - (1.0 - SEEN_OVERCAST) * flat * weather.cloud_heaviness() as f32;
        // what is seen of the clouds, at any hour
        let seen = CloudWords {
            field: [
                threshold(between),
                SOFTNESS as f32,
                weather.cloud_base() as f32,
                0.0,
            ],
            drift,
            sun: [0.0, 0.0, 0.0, closed],
            look: [tint[0] * dull, tint[1] * dull, tint[2] * dull, 1.0],
            ..CloudWords::default()
        };
        let towards = match light {
            Some(light) => light.towards,
            None => Some(drawn),
        };
        let Some(towards) = towards else {
            return seen;
        };
        // the shadow a thing of the map takes now; the drawing's own light stands as high as its sun
        let thing_shade = match light {
            Some(light) => light.shade.unwrap_or([1.0; 3]),
            None => sun::shade_shown(f64::from(drawn[2]).asin()).map(|share| share as f32),
        };
        let grey = sun::shown_of_share(weather.overcast_light()) as f32;
        let risen = (towards[2] / SHADE_WHOLE_FROM).clamp(0.0, 1.0);
        let shade = [0, 1, 2].map(|colour| {
            let whole = thing_shade[colour]
                + (grey * OVERCAST_COLOUR[colour] as f32 - thing_shade[colour]) * flat;
            1.0 + (whole - 1.0) * risen
        });
        if shade == [1.0; 3] {
            return seen;
        }
        CloudWords {
            field: [seen.field[0], seen.field[1], seen.field[2], 1.0],
            sun: [towards[0], towards[1], towards[2], closed],
            shade: [shade[0], shade[1], shade[2], 0.0],
            ..seen
        }
    }

    /// The colour of deep cloud as it is seen in this light.
    pub fn deep(&self) -> [f32; 3] {
        [0, 1, 2].map(|at| GREY[at] * self.look[at])
    }

    /// The share of the sun a point of the world (east, north, up) loses to the clouds, 0 to 1: the shader's
    /// arithmetic (`cloud_lost` in `cloud.wgsl`), which the tests check.
    #[cfg(test)]
    pub fn lost(&self, world: [f64; 3]) -> f32 {
        let [between, soft, base, on] = self.field;
        if on == 0.0 {
            return 0.0;
        }
        let [east, north, up, closed] = self.sun.map(f64::from);
        let way = (f64::from(base) - world[2]).max(0.0) / up.max(LOWEST_SUN);
        let above = [world[0] + east * way, world[1] + north * way];
        let value = field(above, self.drift);
        let cell = closed as f32 * crate::weather::cell_cloud(above, self.drift);
        let threshold = between + (threshold(1.0) - between) * cell;
        let along = ((value - (threshold - soft)) / (2.0 * soft)).clamp(0.0, 1.0);
        along * along * (3.0 - 2.0 * along)
    }
}

/// Under this sine of the sun's height the way to the cloud is not followed further (`cloud.wgsl`).
pub const LOWEST_SUN: f64 = 0.15;

/// The rays of `CloudWords` for a camera's `rows` (position, x, y, depth) and a picture `width` by
/// `height` pixels: `off = depth * (column * ray_x + row * ray_y + ray_base)` for the pixel's centre.
pub fn pixel_rays(rows: [[f32; 4]; 3], width: f64, height: f64) -> [[f32; 4]; 3] {
    let [x, y, depth] = rows.map(|row| [f64::from(row[0]), f64::from(row[1]), f64::from(row[2])]);
    let cross = |a: [f64; 3], b: [f64; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let determinant: f64 = x.iter().zip(cross(y, depth)).map(|(a, b)| a * b).sum();
    // for the offset `o` with x.o = w * ndc.x, y.o = w * ndc.y and depth.o = w
    let inverse = [cross(y, depth), cross(depth, x), cross(x, y)]
        .map(|column| column.map(|part| part / determinant));
    let narrow = |vector: [f64; 3]| [vector[0] as f32, vector[1] as f32, vector[2] as f32, 0.0];
    let ray_x = inverse[0].map(|part| part * 2.0 / width);
    let ray_y = inverse[1].map(|part| -part * 2.0 / height);
    let ray_base = [0, 1, 2].map(|at| inverse[2][at] - inverse[0][at] + inverse[1][at]);
    [narrow(ray_x), narrow(ray_y), narrow(ray_base)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weather::Pins;

    /// The base of the plain day's clouds.
    const BASE: f64 = 900.0;

    /// The drift after `seconds` of the wind the map starts with.
    fn drifted(seconds: f64) -> [f32; 4] {
        carried_by(Wind::default()).map(|rate| (rate * seconds) as f32)
    }

    #[test]
    fn the_clouds_cover_as_much_of_the_sky_as_the_weather_says() {
        // over another area than the threshold was read from, and as it has drifted
        for cover in [0.125, 0.25, 0.5, 0.75] {
            let weather = Weather::of_sky(cover, 0.0);
            let words = CloudWords::of(&weather, drifted(500.0), None, [0.0, 0.0, 1.0]);
            let mut lost = 0.0;
            let mut count = 0.0;
            for row in 0..200 {
                for column in 0..200 {
                    let point = [
                        f64::from(column) * 211.0 - 9000.0,
                        f64::from(row) * 197.0 + 4000.0,
                        BASE,
                    ];
                    lost += f64::from(words.lost(point));
                    count += 1.0;
                }
            }
            assert!(
                (lost / count - cover).abs() < 0.03,
                "{cover}: {}",
                lost / count
            );
        }
    }

    /// The rule of the clouds, worked out in full at a point: the three noises without the picture's repeat.
    fn computed(point: [f64; 2], drift: [f32; 4]) -> f32 {
        let [east, north] = point.map(|part| part as f32);
        // cells enough that nothing comes again
        let endless = 1 << 30;
        let part = |metres: f64, west: f32, south: f32, salt| {
            let at = [
                (east - west) / metres as f32,
                (north - south) / metres as f32,
            ];
            noise(at, salt, endless)
        };
        let [broad, fine, fray] = WEIGHTS.map(|weight| weight as f32);
        broad * part(BROAD_METRES, drift[0], drift[1], 3001)
            + fine * part(FINE_METRES, drift[2], drift[3], 3002)
            + fray * part(100.0, drift[2], drift[3], 3003)
    }

    /// What the shadows of `field` are at a cover of 0.45, over many places and moments: the share of the sun
    /// lost, the share of ground in full shadow and at an edge, the width of an edge in metres, and how much
    /// of a picture's worth of ground (860 by 600 m) is in shadow at its 5th, 50th and 95th of a hundred.
    fn shadows(field: &dyn Fn([f64; 2], [f32; 4]) -> f32) -> [f64; 7] {
        let mut values: Vec<f32> = (0..300)
            .flat_map(|row| (0..300).map(move |column| (column, row)))
            .map(|(column, row)| {
                let point = [f64::from(column) * 137.3, f64::from(row) * 141.9];
                field(point, [0.0; 4])
            })
            .collect();
        values.sort_by(f32::total_cmp);
        let threshold = values[(0.55 * (values.len() - 1) as f64).round() as usize];
        let soft = SOFTNESS as f32;
        let (mut lost, mut full, mut edge, mut count) = (0.0, 0.0, 0.0, 0.0);
        let mut slopes = Vec::new();
        let mut windows = Vec::new();
        for moment in 0..20 {
            let drift = drifted(f64::from(moment) * 613.0);
            for (row, column) in (0..30).flat_map(|row| (0..30).map(move |column| (row, column))) {
                let west = f64::from(column) * 1801.0 - 27000.0;
                let south = f64::from(row) * 1777.0 - 26000.0;
                let mut inside = 0.0;
                for (x, y) in (0..16).flat_map(|x| (0..12).map(move |y| (x, y))) {
                    let point = [west + f64::from(x) * 54.0, south + f64::from(y) * 50.0];
                    let value = field(point, drift);
                    let along = ((value - threshold + soft) / (2.0 * soft)).clamp(0.0, 1.0);
                    let share = f64::from(along * along * (3.0 - 2.0 * along));
                    count += 1.0;
                    lost += share;
                    inside += share / 192.0;
                    full += f64::from(share > 0.99);
                    edge += f64::from(share > 0.0 && share < 1.0);
                    if (value - threshold).abs() < 0.25 * soft {
                        let east = field([point[0] + 4.0, point[1]], drift) - value;
                        let north = field([point[0], point[1] + 4.0], drift) - value;
                        slopes.push((east * east + north * north).sqrt() / 4.0);
                    }
                }
                windows.push(inside);
            }
        }
        slopes.sort_by(f32::total_cmp);
        windows.sort_by(f64::total_cmp);
        let window = |share: f64| windows[(share * (windows.len() - 1) as f64) as usize];
        [
            lost / count,
            full / count,
            edge / count,
            f64::from(2.0 * soft / slopes[slopes.len() / 2]),
            window(0.05),
            window(0.5),
            window(0.95),
        ]
    }

    #[test]
    fn the_baked_clouds_cast_the_shadows_the_computed_ones_did() {
        let old = shadows(&computed);
        let baked = shadows(&field);
        let allowed = [0.02, 0.02, 0.015, 8.0, 0.03, 0.03, 0.03];
        for at in 0..7 {
            assert!(
                (old[at] - baked[at]).abs() <= allowed[at],
                "figure {at}: computed {old:?}, baked {baked:?}"
            );
        }
    }

    #[test]
    fn a_clear_sky_and_the_night_cast_nothing_and_an_overcast_one_is_even() {
        let none = CloudWords::of(&Weather::default(), [0.0; 4], None, [0.0, 0.0, 1.0]);
        assert_eq!(none, CloudWords::default());
        let full = Weather::of_sky(1.0, 0.0);
        // by night they cast nothing and are still there to see
        let night = Light::at(0.0);
        let dark = CloudWords::of(&full, [0.0; 4], Some(&night), [0.0; 3]);
        assert_eq!((dark.field[3], dark.look[3]), (0.0, 1.0));
        let words = CloudWords::of(&full, [0.0; 4], Some(&Light::at(12.0)), [0.0; 3]);
        for step in 0..2000 {
            let point = [f64::from(step) * 61.0, f64::from(step % 17) * 83.0, 3.0];
            assert_eq!(words.lost(point), 1.0);
        }
        // even, and a little cooler than grey
        assert!(words.shade[2] > words.shade[0] && words.shade[0] > 0.7);
    }

    #[test]
    fn a_covered_sky_does_not_jump_as_the_sun_rises_and_sets() {
        let full = Weather::of_sky(1.0, 0.0);
        let shade = |minute: i32| {
            let light = Light::at(f64::from(minute) / 60.0);
            let words = CloudWords::of(&full, [0.0; 4], Some(&light), [0.0; 3]);
            [1.0, words.shade[0]][words.field[3] as usize]
        };
        for minute in 0..1439 {
            let step = (shade(minute + 1) - shade(minute)).abs();
            assert!(step < 0.01, "{minute}: {step}");
        }
    }

    #[test]
    fn the_clouds_are_seen_in_a_walk_s_sky_and_from_above_them_and_not_between() {
        let weather = Weather::of_sky(0.5, 0.0);
        let words = CloudWords::of(&weather, [0.0; 4], None, [0.0, 0.0, 1.0]);
        assert!(seen(&words, true, 2.0));
        assert!(!seen(&words, false, 750.0));
        assert!(seen(&words, false, 1500.0));
        assert!(!seen(&CloudWords::default(), true, 2.0));
        // nor before the map when they hang low
        let low = Pins::parse("cloud_cover=0.5,cloud_base=150")
            .unwrap()
            .still();
        let words = CloudWords::of(&low, [0.0; 4], None, [0.0, 0.0, 1.0]);
        assert!(!seen(&words, false, 750.0) && seen(&words, false, 1500.0));
    }

    #[test]
    fn a_shadow_falls_along_the_sun_from_the_base() {
        let towards = [0.6, 0.0, 0.8];
        let weather = Weather::of_sky(0.4, 0.0);
        let words = CloudWords::of(&weather, [0.0; 4], None, towards);
        // a point on the ground is shaded as the cloud base above it is along the sun
        for step in 0..100 {
            let ground = [f64::from(step) * 40.0, 300.0, 0.0];
            let way = BASE / f64::from(towards[2]);
            let above = [ground[0] + way * f64::from(towards[0]), 300.0, BASE];
            assert!((words.lost(ground) - words.lost(above)).abs() < 1e-5);
        }
    }

    #[test]
    fn the_clouds_drift_with_the_wind_and_change_as_they_go() {
        let wind = Wind::new(6.0, 270.0).unwrap();
        let later = carried_by(wind).map(|rate| (rate * 100.0) as f32);
        assert!((later[0] - 900.0).abs() < 1.0 && later[1].abs() < 1.0);
        assert!(
            (later[3] - 120.0).abs() < 1.0,
            "the fine part goes across: {later:?}"
        );
        let weather = Weather::of_sky(0.5, 0.0);
        let (before, after) = (
            CloudWords::of(&weather, [0.0; 4], None, [0.0, 0.0, 1.0]),
            CloudWords::of(&weather, later, None, [0.0, 0.0, 1.0]),
        );
        let carried: f32 = (0..200)
            .map(|step| {
                let at = [f64::from(step) * 53.0, 100.0, BASE];
                (before.lost(at) - after.lost([at[0] + 900.0, at[1], at[2]])).abs()
            })
            .sum::<f32>()
            / 200.0;
        assert!(
            (0.0..0.35).contains(&carried),
            "a cloud is mostly itself 100 s on: {carried}"
        );
    }

    #[test]
    fn the_rays_of_a_pixel_lead_to_the_point_it_shows() {
        // a camera looking down north at 45 degrees from 100 m
        let half = std::f32::consts::FRAC_1_SQRT_2;
        let rows = [
            [1.5, 0.0, 0.0, 0.0],
            [0.0, 2.0 * half, 2.0 * half, 0.0],
            [0.0, half, -half, 0.0],
        ];
        let (width, height) = (800.0, 600.0);
        let [x, y, base] = pixel_rays(rows, width, height);
        for point in [[5.0_f32, 40.0, -60.0], [-20.0, 90.0, -100.0]] {
            let dot = |row: [f32; 4]| row[0] * point[0] + row[1] * point[1] + row[2] * point[2];
            let depth = dot(rows[2]);
            let column = (dot(rows[0]) / depth + 1.0) / 2.0 * width as f32;
            let row = (1.0 - dot(rows[1]) / depth) / 2.0 * height as f32;
            for at in 0..3 {
                let back = depth * (column * x[at] + row * y[at] + base[at]);
                assert!((back - point[at]).abs() < 1e-3, "{back} {}", point[at]);
            }
        }
    }
}
