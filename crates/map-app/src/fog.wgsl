// The fog and the damp's haze (`fog.rs`, which tests the same arithmetic): a layer of density
// exp(-height / scale) over the ground smoothed over some tens of metres (`fog_field.rs`), denser and deeper where the
// ground is low and wet; or a bank off the sea, even up to a level top. Integrated in closed form along the way from
// the eye to what a pixel shows. Part of the passes over the frame.

struct Fog {
    // the fog's extinction a metre at the ground and the height it thins over; the damp's haze's the same
    layer: vec4<f32>,
    // how far its banks have drifted, east and north; how far it keeps off dry ground; the share that is a sea bank
    drift: vec4<f32>,
    // the sea bank's front, metres downwind past the coast's middle; the size of the banks as a share of a deep
    // fog's; how much denser it is where the cold air collects; the ground under the eye that it is measured from
    front: vec4<f32>,
    // the coast's middle (east, north) and the way downwind
    coast: vec4<f32>,
    // the field's: west and north of the middle of its first cell, a cell's size, and 1 when it is given
    place: vec4<f32>,
    // the way to the sun, and 1 when it is up
    sun: vec4<f32>,
    // the fog's colour towards the sun (and in w whether the air is measured to the plants) and away from it
    // (and in w how low and wet the ground under the eye is)
    towards: vec4<f32>,
    away: vec4<f32>,
}

// how many metres the clouds' noise is repeated over for the banks, broad and fine: its features are then some 125 m
// and 50 m across; how much the density and the height go with it; how far the sea bank's front wanders over some
// hundred metres; and the optical depth under which the noise is not read, as it could not be seen. By eye.
const FOG_BANKS: f32 = 8000.0;
const FOG_WISPS: f32 = 1600.0;
const FOG_UNEVEN: vec2<f32> = vec2<f32>(0.6, 0.4);
const FOG_FRONT_WANDERS: f32 = 80.0;
const FOG_UNSEEN: f32 = 0.01;
// over so many metres of a way what the ground at its end does to the fog is what counts; of a longer one, the ground
// half way too: a ribbon over a ditch is no wider. By eye.
const FOG_LOCAL: f32 = 20.0;
// how far a way to the sky is followed through a sea bank, m
const FOG_BANK_FAR: f32 = 6000.0;

// The field over a place (east, north): the smoothed ground, the water's surface and how low and wet the ground is.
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

// The integral from 0 to `height` of exp(-h / scale), which under 0 is taken as 1: of a fog of the land, and of the
// damp's haze.
fn haze_integral(height: f32, scale: f32) -> f32 {
    return select(scale * (1.0 - exp(-height / scale)), height, height < 0.0);
}

// The same of a fog's density: a sea bank's is 1 and falls to nothing over the last of its height.
fn fog_integral(height: f32, scale: f32) -> f32 {
    if (params.fog.drift.w == 0.0) {
        return haze_integral(height, scale);
    }
    let falls = FOG_TOP_FALLS * scale;
    let into = clamp(height - (scale - falls), 0.0, falls);
    return mix(haze_integral(height, scale), min(height, scale) - 0.5 * into * into / falls, params.fog.drift.w);
}

// What of a layer is over `height`, in metres of its density at the ground.
fn fog_over(height: f32, scale: f32) -> f32 {
    return fog_integral(1.0e4, scale) - fog_integral(height, scale);
}

// How much denser than on ordinary ground (x) and how much deeper (y) the fog is where the field says `low`: a half on
// a pasture, 1 over water, a ditch and a hollow, 0 on dry sand.
fn fog_on(low: f32) -> vec2<f32> {
    let lean = 2.0 * low - 1.0;
    let dry = (1.0 - params.fog.drift.w) * params.fog.drift.z * min(lean, 0.0);
    let wet = (1.0 - params.fog.drift.w) * max(lean, 0.0);
    return vec2<f32>(1.0 + dry + params.fog.front.z * wet, 1.0 + FOG_DEEPER * (dry + wet));
}

// The mean of the damp's haze on a straight way from `from` to `to` metres over the ground, as a share of that at it.
fn haze_profile(from_height: f32, to_height: f32, scale: f32) -> f32 {
    // where the two are near, their integrals differ by too little for a 32 bit float
    if (abs(to_height - from_height) < 0.02 * scale) {
        return exp(-max(0.5 * (from_height + to_height), 0.0) / scale);
    }
    return (haze_integral(to_height, scale) - haze_integral(from_height, scale)) / (to_height - from_height);
}

// The mean density of the fog, as a share of that at the ground, on a straight way from `from` to `to` metres over it.
fn fog_profile(from_height: f32, to_height: f32, scale: f32) -> f32 {
    // (as in `haze_profile`)
    if (abs(to_height - from_height) < 0.02 * scale) {
        let middle = 0.5 * (from_height + to_height);
        return (fog_integral(middle + 0.01 * scale, scale) - fog_integral(middle - 0.01 * scale, scale)) / (0.02 * scale);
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
    let noise = 0.65 * broad + 0.35 * fine - 0.5;
    // a bank off the sea is whole behind its front
    let uneven = FOG_UNEVEN * noise * vec2<f32>(1.0 - 0.8 * params.fog.drift.w, 1.0);
    return vec3<f32>(1.0 + uneven, noise);
}

// The sum of the front's edge from far ahead of it to `behind` metres behind its middle: 0 ahead, whole behind.
fn fog_front_sum(behind: f32, soft: f32) -> f32 {
    let into = clamp(behind + soft, 0.0, 2.0 * soft);
    return 0.25 * into * into / soft + max(behind - soft, 0.0);
}

// The share of the way from `from` to `to` (east, north) that is behind the front of the bank off the sea, which the
// wind brings in; 1 when the fog is no such bank. The heights are those of the way's ends. The front billows as the
// eddies of a mixed layer do, which are as large as it is high.
fn fog_behind_front(from_point: vec3<f32>, to_point: vec3<f32>) -> f32 {
    if (params.fog.drift.w == 0.0) {
        return 1.0;
    }
    let high = params.fog.layer.y;
    let downwind = params.fog.coast.zw;
    let start = params.fog.front.x - dot(from_point.xy - params.fog.coast.xy, downwind);
    let end = params.fog.front.x - dot(to_point.xy - params.fog.coast.xy, downwind);
    // where the way comes nearest the front, or goes through it
    var through = 0.5;
    if (abs(end - start) > 0.01) {
        through = clamp(start / (start - end), 0.0, 1.0);
    }
    let there = mix(from_point, to_point, through);
    let along = dot(there.xy - params.fog.coast.xy, vec2<f32>(-downwind.y, downwind.x));
    let wander = textureSampleLevel(cloud_map, cloud_sampler, vec2<f32>(along / FOG_BANKS, 0.37), 0.0).x - 0.5;
    // (the picture's fine part is `FOG_LOBES` lobes across)
    let billow = textureSampleLevel(cloud_map, cloud_sampler, vec2<f32>(along, there.z) / (FOG_LOBES * high), 0.0).y - 0.5;
    let moved = FOG_FRONT_WANDERS * wander + FOG_FRONT_BILLOWS * high * billow;
    let soft = 0.5 * FOG_FRONT_SOFT * high;
    var share = (fog_front_sum(end + moved, soft) - fog_front_sum(start + moved, soft)) / (end - start);
    if (abs(end - start) < 0.1) {
        share = clamp((0.5 * (start + end) + moved + soft) / (2.0 * soft), 0.0, 1.0);
    }
    return mix(1.0, share, params.fog.drift.w);
}

// The share of a way from `from_height` to `to_height` over the ground at which its part near the ground (under
// twice the fog's scale, or a sea bank's top) begins and ends.
fn fog_near_part(from_height: f32, to_height: f32, scale: f32) -> vec2<f32> {
    let fall = from_height - to_height;
    if (abs(fall) < 0.01) {
        return vec2<f32>(0.0, 1.0);
    }
    let crossing = clamp((from_height - (2.0 - params.fog.drift.w) * scale) / fall, 0.0, 1.0);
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
    // (a sea bank's top is level: it is measured from the sea)
    let to_height = point.z - ground.x * (1.0 - params.fog.drift.w);
    var total = vec2<f32>(0.0);
    if (params.fog.layer.x > 0.0) {
        let whole = params.fog.layer.x * length_of;
        // (as dense and as deep as it is anywhere)
        total.x = whole * (1.0 + params.fog.front.z) * fog_profile(from_height, to_height, scale * (1.0 + FOG_DEEPER));
        if (total.x > FOG_UNSEEN) {
            let near = fog_near_part(from_height, to_height, scale);
            let middle = mix(eye.xy, point.xy, 0.5 * (near.x + near.y));
            var on = fog_on(ground.z);
            let far = (near.y - near.x) * length_of;
            if (far > FOG_LOCAL && params.fog.drift.w < 1.0) {
                on = mix(fog_on(fog_ground(middle).z), on, FOG_LOCAL / far);
            }
            let bank = fog_bank(middle);
            let behind = fog_behind_front(mix(eye, point, near.x), mix(eye, point, near.y));
            total.x = whole * on.x * bank.x * behind * fog_profile(from_height, to_height, scale * on.y * bank.y);
        }
    }
    if (params.fog.layer.z > 0.0) {
        total.y = params.fog.layer.z * length_of * haze_profile(from_height, to_height, params.fog.layer.w);
    }
    return total;
}

// The same to the sky along `way` (a unit vector): without end, where the way does not climb.
fn fog_depth_to_sky(eye: vec3<f32>, way: vec3<f32>) -> vec2<f32> {
    let height = eye.z - params.fog.front.w;
    let climb = max(way.z, 1.0e-4);
    var total = vec2<f32>(0.0);
    if (params.fog.layer.x > 0.0 && params.fog.drift.w == 1.0) {
        // to where the way leaves the bank by its top
        let reach = clamp((params.fog.layer.y - eye.z) / climb, 0.0, FOG_BANK_FAR);
        let out = eye + vec3<f32>(way.xy, climb) * reach;
        if (reach > 0.0) {
            total.x = params.fog.layer.x * reach * fog_behind_front(eye, out) * fog_profile(eye.z, out.z, params.fog.layer.y);
        }
    } else if (params.fog.layer.x > 0.0) {
        // the banks a little way off along the way
        let reach = min(params.fog.layer.y / climb, 400.0);
        let whole = fog_bank(eye.xy + way.xy * reach);
        // the banks up there are seen along long ways, which even them out
        let bank = mix(vec2<f32>(1.0), whole.xy, 0.35);
        let on = fog_on(params.fog.away.w);
        let behind = fog_behind_front(eye, eye + way * 2.0 * reach);
        total.x = params.fog.layer.x * on.x * bank.x * behind * fog_over(height, params.fog.layer.y * on.y * bank.y) / climb;
    }
    if (params.fog.layer.z > 0.0) {
        let scale = params.fog.layer.w;
        total.y = params.fog.layer.z * (max(-height, 0.0) + scale * exp(-max(height, 0.0) / scale)) / climb;
    }
    return total;
}

// How dense the fog is at `point`, as a share of its density at the ground: how far the eye is in it.
fn fog_at(point: vec3<f32>) -> f32 {
    if (params.fog.layer.x == 0.0) {
        return 0.0;
    }
    let height = point.z - params.fog.front.w;
    return fog_profile(height, height, params.fog.layer.y) * fog_behind_front(point, point);
}

// How much of the sun's direct light reaches `point` through the fog above it.
fn fog_sun_kept(point: vec3<f32>) -> f32 {
    if (params.fog.layer.x == 0.0 || params.fog.sun.w == 0.0) {
        return 1.0;
    }
    let ground = fog_ground(point.xy);
    let bank = fog_bank(point.xy);
    let on = fog_on(ground.z);
    let height = max(point.z - ground.x * (1.0 - params.fog.drift.w), 0.0);
    let above = fog_over(height, params.fog.layer.y * on.y * bank.y);
    return exp(-params.fog.layer.x * on.x * bank.x * fog_behind_front(point, point) * above / max(params.fog.sun.z, 0.05));
}

// The fog's colour seen along `way` (a unit vector): warmer towards the sun.
fn fog_colour(way: vec3<f32>) -> vec3<f32> {
    let lobe = pow(max(dot(way, params.fog.sun.xyz), 0.0), 4.0) * params.fog.sun.w;
    return mix(params.fog.away.rgb, params.fog.towards.rgb, lobe);
}
