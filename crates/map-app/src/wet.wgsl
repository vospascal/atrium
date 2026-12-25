// What rain does to a surface: land and what stands on it grow darker and a little richer in colour, and water takes
// rings. Part of every shader of the map. How wet the ground is, `view.weather.w`, is `weather/wetting.rs`'s;
// where each place has its own water it is `wet_ground.rs`'s.

// what stands (plants and trees) takes this share of it
const WET_LEAVES: f32 = 0.65;

// The point of the world a pixel shows: the depth buffer's value is the near distance over its depth.
fn world_of(clip: vec4<f32>) -> vec3<f32> {
    let way = clip.x * view.clouds.ray_x.xyz + clip.y * view.clouds.ray_y.xyz + view.clouds.ray_base.xyz;
    return view.position.xyz + way * (view.position.w / clip.z);
}

// A surface's colour when it is wet, `share` of the whole darkening.
fn wet_colour(colour: vec3<f32>, share: f32, clip: vec4<f32>) -> vec3<f32> {
    if (view.shower.ground.z > 0.0) {
        return wet_look_here(colour, share * ground_water(world_of(clip).xy, view.shower).x);
    }
    let wet = view.weather.w * share;
    if (wet <= 0.0) {
        return colour;
    }
    return wet_look(colour, wet);
}

// The rain at a point of the world now, mm an hour.
fn rain_here(world: vec3<f32>) -> f32 {
    if (view.shower.rain.y == 0.0) {
        return view.weather.y;
    }
    return shower_rain(world, view.shower);
}

// What the colour of a surface of the land is in the weather: wet, and under the clouds.
fn under_the_weather(colour: vec3<f32>, clip: vec4<f32>) -> vec3<f32> {
    return under_the_clouds(wet_colour(colour, 1.0, clip), clip);
}

// The same for what grows.
fn leaves_under_the_weather(colour: vec3<f32>, clip: vec4<f32>) -> vec3<f32> {
    return under_the_clouds(wet_colour(colour, WET_LEAVES, clip), clip);
}

// ---- rings on water ----
//
// A drop on still water leaves a ring that runs out at about the group velocity of capillary-gravity ripples,
// some 0.18 m/s (the phase velocity is at least 0.23 m/s), and is gone within about a second. One drop in a
// cell of two turned lattices, at a new place each time, so that no grid shows; the share of cells with a drop
// grows with the rain (far fewer than fall: only the ones that are seen). The size is real.

const RING_CELL: vec2<f32> = vec2<f32>(0.52, 0.71);
// how long a ring lasts, s, and the width of its crest, m
const RING_LIFE: f32 = 0.9;
const RING_WIDTH: f32 = 0.014;
// the rain, mm an hour, from which every cell has its drop
const RING_FULL_FROM: f32 = 30.0;
// what a detail this big is seen as: about the width of a ring as a whole
const RING_SEEN: f32 = 0.2;

fn ring_line(off: f32, width: f32) -> f32 {
    let part = off / width;
    return exp(-part * part);
}

// The colour of water `colour` with the rings of `rain` on it at `point`, a pixel `footprint` metres across.
fn rain_on_water(colour: vec3<f32>, point: vec2<f32>, footprint: f32, rain: f32) -> vec3<f32> {
    if (rain <= 0.0) {
        return colour;
    }
    let share = sqrt(min(rain / RING_FULL_FROM, 1.0));
    let seen = detail_seen(RING_SEEN, footprint);
    // too far to see: a slightly greyer, lighter water
    var result = mix(colour, colour * 0.95 + vec3<f32>(0.045), share * (1.0 - seen));
    if (seen <= 0.0) {
        return result;
    }
    let time = view.water.x;
    // a narrow line a pixel wide is seen at a part of its strength, not made to shimmer
    let width = max(RING_WIDTH, 0.6 * footprint);
    let strength = seen * min(1.6 * RING_WIDTH / width, 1.0);
    var ripple = 0.0;
    for (var layer = 0u; layer < 2u; layer += 1u) {
        let size = select(RING_CELL.x, RING_CELL.y, layer == 1u);
        let turned = select(vec2<f32>(0.8 * point.x + 0.6 * point.y, 0.8 * point.y - 0.6 * point.x),
            vec2<f32>(0.34 * point.x - 0.94 * point.y, 0.34 * point.y + 0.94 * point.x), layer == 1u);
        let cell = vec2<i32>(floor(turned / size));
        let turn = time / RING_LIFE + cloud_hash(cell, 4101u + layer);
        let cycle = u32(floor(turn) % 997.0);
        if (cloud_hash(cell, 4111u + layer + 8u * cycle) > share) {
            continue;
        }
        let age = fract(turn);
        let at = vec2<f32>(cloud_hash(cell, 4121u + layer + 8u * cycle), cloud_hash(cell, 4131u + layer + 8u * cycle));
        let centre = (vec2<f32>(cell) + 0.34 + 0.32 * at) * size;
        let radius = mix(0.015, 0.33 * size, age);
        let off = length(turned - centre) - radius;
        let fade = (1.0 - age) * (1.0 - age);
        ripple += fade * (ring_line(off, width) - 0.7 * ring_line(off + 1.7 * width, width));
    }
    result += vec3<f32>(0.26) * ripple * strength;
    return saturate(result);
}
