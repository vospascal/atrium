// The fog and the damp's haze (`fog.rs`, which tests the same arithmetic): a layer of density
// exp(-height / scale) over the ground smoothed over some tens of metres (`fog_field.rs`), integrated in closed
// form along the way from the eye to what a pixel shows. Part of the passes over the frame.

struct Fog {
    // the fog's extinction a metre at the ground and the height it thins over; the damp's haze's the same
    layer: vec4<f32>,
    // how far its banks have drifted, east and north; the share of it in patches; the share that is a sea bank
    drift: vec4<f32>,
    // the sea bank's front, metres downwind past the coast's middle; the size of the patches as a share of a deep
    // fog's; how much denser it is where the cold air collects; the fog's ground under the eye
    front: vec4<f32>,
    // the coast's middle (east, north) and the way downwind
    coast: vec4<f32>,
    // the field's: west and north of the middle of its first cell, a cell's size, and 1 when it is given
    place: vec4<f32>,
    // the way to the sun, and 1 when it is up
    sun: vec4<f32>,
    // the fog's colour towards the sun (and in w whether the air is measured to the plants) and away from it
    towards: vec4<f32>,
    away: vec4<f32>,
}

// how many metres the clouds' noise is repeated over for the banks, broad and fine: its features are then some 125 m
// and 50 m across; how far the sea bank's front is soft and wavers; and the optical depth under which the noise is
// not read, as it could not be seen. By eye.
const FOG_BANKS: f32 = 8000.0;
const FOG_WISPS: f32 = 1600.0;
const FOG_FRONT_SOFT: f32 = 30.0;
const FOG_FRONT_WAVERS: f32 = 120.0;
const FOG_UNSEEN: f32 = 0.01;

// The field over a place (east, north): the smoothed ground, the water's surface and how much the cold air collects
// there.
fn fog_ground(place: vec2<f32>) -> vec3<f32> {
    if (params.fog.place.w == 0.0) {
        return vec3<f32>(0.0, -1000.0, 0.0);
    }
    let size = vec2<f32>(textureDimensions(fog_field));
    let at = vec2<f32>(place.x - params.fog.place.x, params.fog.place.y - place.y) / params.fog.place.z;
    // past the map's rim it is as at the rim
    let held = clamp(at, vec2<f32>(0.0), size - vec2<f32>(1.0));
    return textureSampleLevel(fog_field, cloud_sampler, (held + vec2<f32>(0.5)) / size, 0.0).xyz;
}

// The integral of exp(-max(h, 0) / scale) from 0 to `height`.
fn fog_integral(height: f32, scale: f32) -> f32 {
    if (height < 0.0) {
        return height;
    }
    return scale * (1.0 - exp(-height / scale));
}

// The mean density, as a share of that at the ground, on a straight way from `from` to `to` metres over it.
fn fog_profile(from_height: f32, to_height: f32, scale: f32) -> f32 {
    // where the two are near, their integrals differ by too little for a 32 bit float
    if (abs(to_height - from_height) < 0.02 * scale) {
        return exp(-max(0.5 * (from_height + to_height), 0.0) / scale);
    }
    return (fog_integral(to_height, scale) - fog_integral(from_height, scale)) / (to_height - from_height);
}

// How much denser than it is on the whole the fog is at a place (east, north), how much higher it stands (banks and
// thin places drifting with the air), and the noise of it.
fn fog_bank(place: vec2<f32>) -> vec3<f32> {
    // a shallow fog lies in smaller patches than a deep one
    let carried = (place - params.fog.drift.xy) / params.fog.front.y;
    let broad = textureSampleLevel(cloud_map, cloud_sampler, carried / FOG_BANKS, 0.0).x;
    let fine = textureSampleLevel(cloud_map, cloud_sampler, carried / FOG_WISPS, 0.0).y;
    let noise = 0.65 * broad + 0.35 * fine;
    let dense = mix(max(1.0 + 1.8 * (noise - 0.5), 0.0), 2.2 * smoothstep(0.38, 0.72, noise), params.fog.drift.z);
    // a bank off the sea is whole behind its front
    return vec3<f32>(mix(dense, 1.0, 0.8 * params.fog.drift.w), 1.0 + 0.6 * (noise - 0.5), noise);
}

// The share of the way from `from` to `to` (east, north) that is behind the front of the bank off the sea, which the
// wind brings in; 1 when the fog is no such bank.
fn fog_behind_front(from_at: vec2<f32>, to_at: vec2<f32>, noise: f32) -> f32 {
    if (params.fog.drift.w == 0.0) {
        return 1.0;
    }
    let front = params.fog.front.x + FOG_FRONT_WAVERS * (noise - 0.5);
    let start = dot(from_at - params.fog.coast.xy, params.fog.coast.zw);
    let end = dot(to_at - params.fog.coast.xy, params.fog.coast.zw);
    var share = 1.0 - smoothstep(front - FOG_FRONT_SOFT, front + FOG_FRONT_SOFT, 0.5 * (start + end));
    if (abs(end - start) > 2.0 * FOG_FRONT_SOFT) {
        share = clamp((front - min(start, end)) / abs(end - start), 0.0, 1.0);
    }
    return mix(1.0, share, params.fog.drift.w);
}

// The share of a way from `from_height` to `to_height` over the ground at which its part near the ground (under
// twice the fog's scale) begins and ends.
fn fog_near_part(from_height: f32, to_height: f32, scale: f32) -> vec2<f32> {
    let fall = from_height - to_height;
    if (abs(fall) < 0.01) {
        return vec2<f32>(0.0, 1.0);
    }
    let crossing = clamp((from_height - 2.0 * scale) / fall, 0.0, 1.0);
    if (fall > 0.0) {
        return vec2<f32>(crossing, 1.0);
    }
    return vec2<f32>(0.0, crossing);
}

// The optical depth of the fog and the damp's haze from `eye` to `point`, whose ground the field gives as
// `ground`. One bank is taken for the whole way, at the middle of its part near the ground.
fn fog_depth_to(eye: vec3<f32>, point: vec3<f32>, ground: vec3<f32>) -> vec2<f32> {
    let scale = params.fog.layer.y;
    let length_of = distance(eye, point);
    let from_height = eye.z - params.fog.front.w;
    let to_height = point.z - ground.x;
    var total = vec2<f32>(0.0);
    if (params.fog.layer.x > 0.0) {
        let whole = params.fog.layer.x * (1.0 + params.fog.front.z * ground.z) * length_of;
        total.x = whole * fog_profile(from_height, to_height, scale);
        if (total.x > FOG_UNSEEN) {
            let near = fog_near_part(from_height, to_height, scale);
            let bank = fog_bank(mix(eye.xy, point.xy, 0.5 * (near.x + near.y)));
            let behind = fog_behind_front(mix(eye.xy, point.xy, near.x), mix(eye.xy, point.xy, near.y), bank.z);
            total.x = whole * bank.x * behind * fog_profile(from_height, to_height, scale * bank.y);
        }
    }
    if (params.fog.layer.z > 0.0) {
        total.y = params.fog.layer.z * length_of * fog_profile(from_height, to_height, params.fog.layer.w);
    }
    return total;
}

// The same to the sky along `way` (a unit vector): without end, where the way does not climb.
fn fog_depth_to_sky(eye: vec3<f32>, way: vec3<f32>) -> vec2<f32> {
    let height = eye.z - params.fog.front.w;
    let climb = max(way.z, 1.0e-4);
    var total = vec2<f32>(0.0);
    if (params.fog.layer.x > 0.0) {
        // the banks a little way off along the way
        let reach = min(params.fog.layer.y / climb, 400.0);
        let whole = fog_bank(eye.xy + way.xy * reach);
        // the banks up there are seen along long ways, which even them out
        let bank = mix(vec2<f32>(1.0), whole.xy, 0.35);
        let scale = params.fog.layer.y * bank.y;
        let behind = fog_behind_front(eye.xy, eye.xy + way.xy * 2.0 * reach, whole.z);
        total.x = params.fog.layer.x * bank.x * behind * (max(-height, 0.0) + scale * exp(-max(height, 0.0) / scale)) / climb;
    }
    if (params.fog.layer.z > 0.0) {
        let scale = params.fog.layer.w;
        total.y = params.fog.layer.z * (max(-height, 0.0) + scale * exp(-max(height, 0.0) / scale)) / climb;
    }
    return total;
}

// How much of the sun's direct light reaches `point` through the fog above it.
fn fog_sun_kept(point: vec3<f32>) -> f32 {
    if (params.fog.layer.x == 0.0 || params.fog.sun.w == 0.0) {
        return 1.0;
    }
    let ground = fog_ground(point.xy);
    let bank = fog_bank(point.xy);
    let scale = params.fog.layer.y * bank.y;
    let above = scale * exp(-max(point.z - ground.x, 0.0) / scale);
    let extinction = params.fog.layer.x * (1.0 + params.fog.front.z * ground.z) * bank.x;
    return exp(-extinction * fog_behind_front(point.xy, point.xy, bank.z) * above / max(params.fog.sun.z, 0.05));
}

// The fog's colour seen along `way` (a unit vector): warmer towards the sun.
fn fog_colour(way: vec3<f32>) -> vec3<f32> {
    let lobe = pow(max(dot(way, params.fog.sun.xyz), 0.0), 4.0) * params.fog.sun.w;
    return mix(params.fog.away.rgb, params.fog.towards.rgb, lobe);
}
