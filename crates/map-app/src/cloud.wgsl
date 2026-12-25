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
    // towards the sun, and in w how far the clouds of the showers' cells have closed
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

// How much cloud there is at `point` of the base: higher where there is more. `cloud_map` (declared by each
// shader this is part of) is the noise, made once (`clouds::noise_map`).
fn cloud_field(point: vec2<f32>, drift: vec4<f32>) -> f32 {
    let broad = textureSampleLevel(cloud_map, cloud_sampler, (point - drift.xy) / CLOUD_BROAD_ACROSS, 0.0).x;
    let detail = textureSampleLevel(cloud_map, cloud_sampler, (point - drift.zw) / CLOUD_DETAIL_ACROSS, 0.0).y;
    return CLOUD_WEIGHTS.x * broad + CLOUD_WEIGHTS.y * detail;
}

// What the field must be over to be cloud at `point`: less in a shower's cell, where the cloud is whole.
fn cloud_threshold(point: vec2<f32>, clouds: Clouds) -> f32 {
    if (clouds.sun.w == 0.0) {
        return clouds.field.x;
    }
    return mix(clouds.field.x, CLOUD_WHOLE_FROM, clouds.sun.w * cell_cloud(point, clouds.drift));
}

// The share of the sun the point `world` loses to the clouds, 0 to 1: the cloud on the way to the sun at
// the base's height.
fn cloud_lost(world: vec3<f32>, clouds: Clouds) -> f32 {
    if (clouds.field.w == 0.0) {
        return 0.0;
    }
    let way = max(clouds.field.z - world.z, 0.0) / max(clouds.sun.z, CLOUD_LOWEST_SUN);
    let above = world.xy + clouds.sun.xy * way;
    let value = cloud_field(above, clouds.drift);
    let threshold = cloud_threshold(above, clouds);
    return smoothstep(threshold - clouds.field.y, threshold + clouds.field.y, value);
}

// What the colour at `world` is multiplied by under the clouds.
fn cloud_shade(world: vec3<f32>, clouds: Clouds) -> vec3<f32> {
    return mix(vec3<f32>(1.0), clouds.shade.rgb, cloud_lost(world, clouds));
}
