// The clouds: the field of noise they are, and how much of the sun a place loses to them. The numbers are
// `clouds.rs`'s, which does the same arithmetic in Rust and tests it. Part of every shader of the map and
// of the passes over the frame, so that all surfaces are shaded by one cloud.

struct Clouds {
    // from a pixel of the world's picture to the way to what it shows: (x * ray_x + y * ray_y + ray_base) * depth
    ray_x: vec4<f32>,
    ray_y: vec4<f32>,
    ray_base: vec4<f32>,
    // the threshold, the softness of an edge, the height of the base, and 1 when a shadow is to be seen
    field: vec4<f32>,
    // how far the broad (xy) and the fine (zw) noise have drifted, m
    drift: vec4<f32>,
    // towards the sun
    sun: vec4<f32>,
    // what a colour in a cloud's shadow is multiplied by
    shade: vec4<f32>,
    // for the clouds that are seen: what the light makes of their colour, and 1 when there is cloud
    look: vec4<f32>,
}

fn cloud_hash(cell: vec2<i32>, salt: u32) -> f32 {
    var value = bitcast<u32>(cell.x) * 1597334677u ^ bitcast<u32>(cell.y) * 3812015801u ^ salt * 2798796415u;
    value = (value ^ (value >> 16u)) * 2246822519u;
    value = (value ^ (value >> 13u)) * 3266489917u;
    value = value ^ (value >> 16u);
    return f32(value >> 8u) / 16777216.0;
}

fn cloud_noise(at: vec2<f32>, salt: u32) -> f32 {
    let cell = vec2<i32>(floor(at));
    let part = fract(at);
    let blend = part * part * (3.0 - 2.0 * part);
    let south = mix(cloud_hash(cell, salt), cloud_hash(cell + vec2<i32>(1, 0), salt), blend.x);
    let north = mix(cloud_hash(cell + vec2<i32>(0, 1), salt), cloud_hash(cell + vec2<i32>(1, 1), salt), blend.x);
    return mix(south, north, blend.y);
}

// How much cloud there is at `point` of the base: higher where there is more.
fn cloud_field(point: vec2<f32>, drift: vec4<f32>) -> f32 {
    let broad = cloud_noise((point - drift.xy) / CLOUD_BROAD, 3001u);
    let fine = cloud_noise((point - drift.zw) / CLOUD_FINE, 3002u);
    let fray = cloud_noise((point - drift.zw) / CLOUD_FRAY, 3003u);
    return CLOUD_WEIGHTS.x * broad + CLOUD_WEIGHTS.y * fine + CLOUD_WEIGHTS.z * fray;
}

// The share of the sun the point `world` loses to the clouds, 0 to 1: the cloud on the way to the sun at
// the base's height.
fn cloud_lost(world: vec3<f32>, clouds: Clouds) -> f32 {
    if (clouds.field.w == 0.0) {
        return 0.0;
    }
    let way = max(clouds.field.z - world.z, 0.0) / max(clouds.sun.z, CLOUD_LOWEST_SUN);
    let value = cloud_field(world.xy + clouds.sun.xy * way, clouds.drift);
    return smoothstep(clouds.field.x - clouds.field.y, clouds.field.x + clouds.field.y, value);
}

// What the colour at `world` is multiplied by under the clouds.
fn cloud_shade(world: vec3<f32>, clouds: Clouds) -> vec3<f32> {
    return mix(vec3<f32>(1.0), clouds.shade.rgb, cloud_lost(world, clouds));
}
