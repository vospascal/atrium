// The passes over the finished frame: depth of field and ambient occlusion (see `passes.rs` and the README, "Passes over
// the frame"). The frame is drawn with 4x MSAA to an intermediate colour texture and its depth is kept, as it is before
// the plants are drawn (a field of tufts is its ground to a pass); these passes read them and write the next texture,
// the last one the window's target. The `frame_*()` functions are the look
// (`frame.look`), written in front of this file from its schema.
//
// Six entry points, each a full-screen triangle:
//   fs_linear   the MSAA depth as a distance in metres along the way the camera looks (nearest sample), R32Float
//   fs_occlusion  the horizon-based occlusion at half resolution, with the depth it is for, Rg32Float
//   fs_occlusion_across, fs_occlusion_down  its blur against the depth, one direction each, at half resolution
//   fs_compose  the blurred occlusion, brought to each pixel against its depth, and the trees' shadows laid over the
//               colour (or the occlusion shown alone)
//   fs_blur     the depth of field (or its circle of confusion shown alone)
// the trees' shadows, in the grid of `sun_grid.rs`:
//   count_casters, give_places, list_casters  the three compute steps that list what casts in the grid's cells
//   fs_shadow   how much of a pixel's point is in the shadow of a crown, a trunk or a bar, the greatest of all those its cell
//               lists (a point in two shadows is in one), and how much of it is under a crown; Rg8Unorm
//   fs_shadow_count  the same, counting the casters asked (`shadow_count.rs`)
// and one full-screen triangle into the same mask:
//   fs_ground_shadow  how much of a pixel's point is in the shadow of the ground (a cliff, a dune, a dike)
//
// Nothing outside the map area (the palette's strip) is changed or read: a pass copies it and its taps stay inside.

struct Params {
    // width, height, 1 / width, 1 / height
    size: vec4<f32>,
    // the map area in pixels: left, top, right, bottom
    area: vec4<f32>,
    // the camera's place and the near distance of the depth buffer
    position: vec4<f32>,
    forward: vec4<f32>,
    // per pixel at a depth of one metre
    right: vec4<f32>,
    up: vec4<f32>,
    // the middle of the area in pixels
    centre: vec4<f32>,
    // the distance to the focus in metres, the widest blur in pixels (with the rule's strength), the sharp share, the share of full blur
    dof: vec4<f32>,
    // ambient occlusion applied (1), the view shown (0 none, 1 circle, 2 occlusion), the mode's widest blur without the rule,
    // and 1 when the occlusion pass has run
    ao: vec4<f32>,
    // the direction towards the sun (east, north, up), and 1 when the trees' shadows are drawn
    sun: vec4<f32>,
    // what a colour in a shadow is multiplied by (`sun::Light::shade`)
    shade: vec4<f32>,
    // the ground's shadow's field (`ground_shadow.rs`): the west and north of its north west texel, the metres a
    // texel, and 1 when it is drawn
    ground: vec4<f32>,
    // walking, the haze far land fades into: its colour, and how far one can see in metres (0 is no haze)
    haze: vec4<f32>,
    // what the haze takes out of red, green and blue against that (`haze::by_colour`)
    haze_ways: vec4<f32>,
    // walking, the light's tint the sky is freed of, and 1
    sky: vec4<f32>,
    // the wind the trees' shadows sway in (`View::wind`'s words), and in x the world's time in seconds, in y 1 where
    // what is under a crown is drier than the ground round it, in z the rain in mm an hour
    wind: vec4<f32>,
    carried: Carried,
    seconds: vec4<f32>,
    // the air near the ground, for fog and dew (`air.wgsl`)
    air: Air,
    // the dew (`dew.wgsl`): mm on grass in shadow, the two numbers of `detail_seen`, and 1 walking
    dew: vec4<f32>,
    // the sun's direction for the glints, whether or not its shadows show
    dew_sun: vec4<f32>,
    // the hour's light tint
    dew_tint: vec4<f32>,
    dew_map: vec4<f32>,
    // the fog and the damp's haze (`fog.wgsl`)
    fog: Fog,
    // the lighthouses' lamps, three words each (`landmarks/lamp.rs`, `Told`): the lamp's place and how much it
    // shows; 0, the way its first beam points, the turn from one to the next and how many, or 1 and its tower's
    // way; how bright its white is (candela) and the root mean square slope of the sea's waves
    // the clouds (`cloud.wgsl`)
    clouds: Clouds,
    lamps: array<vec4<f32>, LAMP_VECS>,
    // the showers and the water on the ground (`shower.wgsl`)
    shower: Shower,
    // what a shower seen from outside is: its colour in the light of the hour, and the share of it that is shown
    veil: vec4<f32>,
    // what a colour under a thunderstorm's darkest cloud is multiplied by
    storm_shade: vec4<f32>,
    // the flash of lightning that is alight: its place, and how bright its light is, 0 none to 1
    flash: vec4<f32>,
    // the light's tint its light frees a colour of, and 1 if it reaches the ground
    flash_tint: vec4<f32>,
    // its channel (`weather/bolt.rs`): points of the world, and how bright the piece that ends there is, 0 none
    bolt: array<vec4<f32>, BOLT_POINTS>,
    look: array<vec4<f32>, FRAME_LOOK_VECS>,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var colour_map: texture_2d<f32>;
@group(0) @binding(2) var depth_samples: texture_depth_multisampled_2d;
@group(0) @binding(3) var view_depth: texture_2d<f32>;
@group(0) @binding(4) var occlusion_map: texture_2d<f32>;
@group(0) @binding(5) var shadow_mask: texture_2d<f32>;
@group(0) @binding(6) var ground_field: texture_2d<u32>;
// the clouds' noise (`cloud.wgsl`)
@group(0) @binding(7) var cloud_map: texture_2d<f32>;
@group(0) @binding(9) var dew_shade_map: texture_2d<f32>;
@group(0) @binding(8) var cloud_sampler: sampler;
// the ground the fog lies on (`fog_field.rs`)
@group(0) @binding(10) var fog_field: texture_2d<f32>;
// the water on the ground (`shower.wgsl`)
@group(0) @binding(11) var wet_map: texture_2d<f32>;

// What casts a shadow, and the grid it is listed in (`sun_grid.rs`): the grid lies across the sun's way, so a shadow has
// no length in it, and a cell lists the casters whose shadow passes through it, however far off they stand.
struct Caster {
    // the foot (east, north, up) and the crown's radius
    foot: vec4<f32>,
    // the crown's middle over the foot, its half height, the trunk's radius and height
    sizes: vec4<f32>,
    // how far the wind has the crown's middle now, east and north (`list_lean`); how it grows; how far a shadow is
    // looked for aside of the crown's middle
    lean: vec2<f32>,
    growth: f32,
    aside: f32,
    // how far it is looked for behind the middle and before it, along the sun's way, and under it and over it, across that
    along: vec2<f32>,
    upwards: vec2<f32>,
}

// What is straight and thin, as the sun sees it (`shadow_bar.rs`): listed after the casters.
struct Bar {
    // its middle across the sun's way, how far towards the sun it is, and how much of its shadow is drawn
    at: vec2<f32>,
    towards: f32,
    strength: f32,
    // how its face goes towards the sun a metre across, how far that is at most, and from its middle to its back
    slope: vec2<f32>,
    most: f32,
    thick: f32,
    // how far across its shadow is looked for, how far behind it, and from how far behind it
    extent: vec2<f32>,
    reach: f32,
    clear: f32,
    // the three strips its outline is what they have in common of: the way across each, and half its width
    strips: array<vec4<f32>, 3>,
}

// A grid of cells: its least corner and the side of a cell in metres, and which of all the cells is its first.
struct Plane {
    corner: vec2<f32>,
    cell: f32,
    columns: u32,
    rows: u32,
    first: u32,
}

struct Casters {
    // the grid seen from the sun, aside and upwards, and the one seen from above, east and north, which has no cells
    // where nobody asks what is under a crown
    sun: Plane,
    above: Plane,
    count: u32,
    bars: u32,
    padding: array<u32, 2>,
    list: array<Caster>,
}

@group(0) @binding(12) var<storage, read_write> casters_made: Casters;
@group(0) @binding(12) var<storage, read> casters: Casters;
@group(0) @binding(17) var<storage, read> bars: array<Bar>;
// how many places of `listed` are given out; then two words a cell: where its list begins, and how many are in it
@group(0) @binding(13) var<storage, read_write> cells_made: array<atomic<u32>>;
@group(0) @binding(13) var<storage, read> cells: array<u32>;
@group(0) @binding(14) var<storage, read_write> listed_made: array<u32>;
@group(0) @binding(14) var<storage, read> listed: array<u32>;

// The showers' veils (`make_veils`, `veil_gpu.rs`): how much the rain takes from the eye to each distance.
@group(0) @binding(15) var veil_map: texture_3d<f32>;
@group(0) @binding(16) var veil_made: texture_storage_3d<rgba16float, write>;

const MSAA_SAMPLES: i32 = 4;
// what the depth is where nothing was drawn: far beyond anything, and not to be reached
const FAR: f32 = 1.0e6;
const FAR_FROM: f32 = 1.0e5;
const PI: f32 = 3.14159265;
const GOLDEN_ANGLE: f32 = 2.39996323;
const BLUR_TAPS: i32 = 32;
const DIRECTIONS: i32 = 8;
const STEPS: i32 = 6;
const LARGEST_RADIUS_PIXELS: f32 = 96.0;

// The occlusion's radius, in pixels, under which it is none and from which it is in full; between them it comes in
// (by eye: its few samples under that are noise, which a hard edge at 2 drew across a far view as a band).
const RADIUS_PIXELS_NONE: f32 = 2.0;
const RADIUS_PIXELS_FULL: f32 = 4.0;

@vertex
fn vs_full(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let x = f32((index << 1u) & 2u);
    let y = f32(index & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

fn inside_area(pixel: vec2<f32>) -> bool {
    return pixel.x >= params.area.x && pixel.y >= params.area.y && pixel.x < params.area.z && pixel.y < params.area.w;
}

fn inside_area_i(pixel: vec2<i32>) -> bool {
    return inside_area(vec2<f32>(pixel) + vec2<f32>(0.5));
}

fn depth_at(pixel: vec2<i32>) -> f32 {
    return textureLoad(view_depth, pixel, 0).x;
}

// The point of the world a pixel shows when its depth along the way the camera looks is `z`.
fn world_at(pixel: vec2<i32>, z: f32) -> vec3<f32> {
    let at = vec2<f32>(pixel) + vec2<f32>(0.5) - params.centre.xy;
    return params.position.xyz + z * (params.forward.xyz + params.right.xyz * at.x - params.up.xyz * at.y);
}

// ---- depth ----

// How far off the nearest of a pixel's samples is along the way the camera looks.
fn sampled_depth(at: vec2<i32>) -> f32 {
    // the depth is near / z, greater the nearer: the nearest of the samples is the greatest
    var nearest = 0.0;
    for (var sample_index = 0; sample_index < MSAA_SAMPLES; sample_index = sample_index + 1) {
        nearest = max(nearest, textureLoad(depth_samples, at, sample_index));
    }
    var z = FAR;
    if (nearest > 0.0) {
        z = params.position.w / nearest;
    }
    return z;
}

// The same of two of the four samples, which is as near as the air needs it.
fn air_depth(at: vec2<i32>) -> f32 {
    let nearest = max(textureLoad(depth_samples, at, 0), textureLoad(depth_samples, at, 2));
    return select(FAR, params.position.w / nearest, nearest > 0.0);
}

@fragment
fn fs_linear(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    return vec4<f32>(sampled_depth(vec2<i32>(frag.xy)), 0.0, 0.0, 1.0);
}

// ---- ambient occlusion ----

fn noise(pixel: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(pixel, vec2<f32>(0.06711056, 0.00583715))));
}

// The way the surface faces at a pixel from the depths round it, taking on each axis the neighbour that is
// the nearer in depth so that the edge of a thing is not read as a slope.
fn normal_at(pixel: vec2<i32>, z: f32, point: vec3<f32>) -> vec3<f32> {
    let left = depth_at(pixel + vec2<i32>(-1, 0));
    let right = depth_at(pixel + vec2<i32>(1, 0));
    let above = depth_at(pixel + vec2<i32>(0, -1));
    let below = depth_at(pixel + vec2<i32>(0, 1));
    var along_x = world_at(pixel + vec2<i32>(1, 0), right) - point;
    if (abs(left - z) < abs(right - z)) {
        along_x = point - world_at(pixel + vec2<i32>(-1, 0), left);
    }
    var along_y = world_at(pixel + vec2<i32>(0, 1), below) - point;
    if (abs(above - z) < abs(below - z)) {
        along_y = point - world_at(pixel + vec2<i32>(0, -1), above);
    }
    var normal = normalize(cross(along_x, along_y));
    if (dot(normal, params.position.xyz - point) < 0.0) {
        normal = -normal;
    }
    return normal;
}

// Horizon-based occlusion (Bavoil, Sainz and Dimitrov 2008) at the pixel of a half-resolution texel: in each of
// `DIRECTIONS` directions on the screen, walk out as far as `frame_ao_radius()` metres of the world is in pixels
// at this depth, and take the highest a sample stands above the surface's own plane (the sine of the angle over the
// tangent plane, less `frame_ao_bias()`), weaker with its distance. The term is 1 for open and less for closed
// in. In the original the angle is measured in the slice's own plane; here it is over the tangent plane of the
// surface, which differs for a surface that is not flat and is cheaper: a mild darkening does not need the rest.
// The pixel of a half-resolution texel's block of four that is the nearest to the camera: the texel stands for the
// thing in front, so that the edge of a tree is the tree's and not the ground's beside it.
fn nearest_of_block(texel: vec2<i32>) -> vec2<i32> {
    let first = texel * 2;
    var best = first;
    var best_z = depth_at(first);
    for (var index = 1; index < 4; index = index + 1) {
        let candidate = first + vec2<i32>(index & 1, index >> 1);
        let candidate_z = depth_at(candidate);
        if (candidate_z < best_z) {
            best_z = candidate_z;
            best = candidate;
        }
    }
    return best;
}

// What the occlusion texture holds for a texel: its term, as eight bits as it always was, and the depth of the pixel
// of its block it stands for (`nearest_of_block`), or -1 outside the map area, which the blur reads instead of
// working the block out again for each of the texels round each pixel.
fn occlusion_texel(term: f32, z: f32, inside: bool) -> vec4<f32> {
    return vec4<f32>(round(clamp(term, 0.0, 1.0) * 255.0) / 255.0, select(-1.0, z, inside), 0.0, 1.0);
}

@fragment
fn fs_occlusion(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let at = nearest_of_block(vec2<i32>(frag.xy));
    let z = depth_at(at);
    let inside = inside_area_i(at);
    let open = occlusion_texel(1.0, z, inside);
    if (z > FAR_FROM || !inside) {
        return open;
    }
    // the rim of a thing in front of what is behind it is not shaded (its own surface is not closed in by what it hides):
    // only the ground at its foot is, which is the neighbour that is nearer
    let rim = frame_ao_rim();
    if (depth_at(at + vec2<i32>(-1, 0)) > z * (1.0 + rim) || depth_at(at + vec2<i32>(1, 0)) > z * (1.0 + rim)
        || depth_at(at + vec2<i32>(0, -1)) > z * (1.0 + rim) || depth_at(at + vec2<i32>(0, 1)) > z * (1.0 + rim)) {
        return open;
    }
    let point = world_at(at, z);
    let normal = normal_at(at, z, point);
    let radius = frame_ao_radius();
    let radius_pixels = min(radius / (z * length(params.right.xyz)), LARGEST_RADIUS_PIXELS);
    if (radius_pixels < RADIUS_PIXELS_NONE) {
        return open;
    }
    let turn = noise(vec2<f32>(at));
    let jitter = noise(vec2<f32>(at) + vec2<f32>(17.0, 43.0));
    let bias = frame_ao_bias();
    var total = 0.0;
    for (var direction = 0; direction < DIRECTIONS; direction = direction + 1) {
        let angle = (f32(direction) + turn) / f32(DIRECTIONS) * 2.0 * PI;
        let way = vec2<f32>(cos(angle), sin(angle));
        var highest = 0.0;
        for (var march = 0; march < STEPS; march = march + 1) {
            let along = (f32(march) + 0.5 + jitter) / f32(STEPS);
            let sample_at = at + vec2<i32>(round(way * along * radius_pixels));
            if (!inside_area_i(sample_at)) {
                continue;
            }
            let sample_z = depth_at(sample_at);
            if (sample_z > FAR_FROM) {
                continue;
            }
            let offset = world_at(sample_at, sample_z) - point;
            let separation = length(offset);
            if (separation < 0.0001 || separation > radius) {
                continue;
            }
            let share = separation / radius;
            let rise = dot(normal, offset) / separation - bias;
            highest = max(highest, max(rise, 0.0) * (1.0 - share * share));
        }
        total = total + highest;
    }
    let term = 1.0 - clamp(total / f32(DIRECTIONS) * frame_ao_gain(), 0.0, 1.0);
    // not an edge where the radius is too few pixels to see: the term comes in over the pixels from `RADIUS_PIXELS_NONE`
    // to `RADIUS_PIXELS_FULL`, so the ground has no band across a far view
    let fade = smoothstep(RADIUS_PIXELS_NONE, RADIUS_PIXELS_FULL, radius_pixels);
    return occlusion_texel(1.0 - fade * (1.0 - term), z, inside);
}

// The occlusion's blur, one direction at a time at half resolution (across, then down): the texels along `way` as far
// as the blur reaches, each as much as it is near and of the same surface as this texel (its depth against this one's,
// `frame_ao_edge()`), so the darkening stops at the edge of a thing and does not spill over it. Two passes of
// `2 * reach + 1` texels are the square of them read once each: a Gaussian is the product of its two directions. Read
// from every full-resolution pixel instead, the square cost 49 texels a pixel and half the passes' time.
fn blurred_along(texel: vec2<i32>, way: vec2<i32>) -> vec4<f32> {
    // its term and the depth of the pixel it stands for, -1 outside the map area (`occlusion_texel`)
    let held = textureLoad(occlusion_map, texel, 0);
    if (held.y < 0.0) {
        return held;
    }
    let z = held.y;
    let reach = i32(round(frame_ao_blur()));
    let sigma = max(frame_ao_blur() * 0.6, 0.5);
    let edge = frame_ao_edge();
    let texels = vec2<i32>(textureDimensions(occlusion_map));
    var sum = 0.0;
    var weights = 0.0;
    for (var step = -reach; step <= reach; step = step + 1) {
        let at = texel + way * step;
        if (any(at < vec2<i32>(0)) || any(at >= texels)) {
            continue;
        }
        let other = textureLoad(occlusion_map, at, 0);
        if (other.y < 0.0) {
            continue;
        }
        let gap = abs(other.y - z) / z;
        let apart = f32(step);
        let weight = exp(-(apart * apart) / (2.0 * sigma * sigma)) * exp(-(gap * gap) / (edge * edge));
        sum = sum + other.x * weight;
        weights = weights + weight;
    }
    // the texel itself is in the sum with a weight of one
    return vec4<f32>(sum / weights, z, 0.0, 1.0);
}

@fragment
fn fs_occlusion_across(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    return blurred_along(vec2<i32>(frag.xy), vec2<i32>(1, 0));
}

@fragment
fn fs_occlusion_down(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    return blurred_along(vec2<i32>(frag.xy), vec2<i32>(0, 1));
}

// The blurred occlusion at a full-resolution pixel: the four half-resolution texels round its centre, each as much as
// it is near (bilinear) and of the same surface as this pixel, or the one nearest in depth when none is.
fn blurred_occlusion(at: vec2<i32>, z: f32) -> f32 {
    let place = (vec2<f32>(at) + vec2<f32>(0.5)) * 0.5 - vec2<f32>(0.5);
    let first = vec2<i32>(floor(place));
    let fraction = place - floor(place);
    let edge = frame_ao_edge();
    let texels = vec2<i32>(textureDimensions(occlusion_map));
    var sum = 0.0;
    var weights = 0.0;
    var nearest_term = 1.0;
    var nearest_gap = 1.0e9;
    for (var corner = 0; corner < 4; corner = corner + 1) {
        let offset = vec2<i32>(corner & 1, corner >> 1);
        let texel = clamp(first + offset, vec2<i32>(0), texels - vec2<i32>(1));
        let held = textureLoad(occlusion_map, texel, 0);
        if (held.y < 0.0) {
            continue;
        }
        let gap = abs(held.y - z) / z;
        let near = mix(vec2<f32>(1.0) - fraction, fraction, vec2<f32>(offset));
        let weight = near.x * near.y * exp(-(gap * gap) / (edge * edge));
        sum = sum + held.x * weight;
        weights = weights + weight;
        if (gap < nearest_gap) {
            nearest_gap = gap;
            nearest_term = held.x;
        }
    }
    if (weights < 0.0001) {
        return nearest_term;
    }
    return sum / weights;
}

@fragment
fn fs_compose(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    return composed(frag, false, false);
}

// The same with the veils of showers in it, which `make_veils` worked out at the corners of a grid; with the dew
// (`dew.wgsl`); and with both. Each is a shader of its own, as one that only asks whether there is any costs a frame
// without: 0.04 ms for the dew.
@fragment
fn fs_compose_showers(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    return composed(frag, true, false);
}

@fragment
fn fs_compose_dew(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    return composed(frag, false, true);
}

@fragment
fn fs_compose_showers_and_dew(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    return composed(frag, true, true);
}

// Whether the fog's debug view is drawn (`DebugView::Fog`).
fn fog_view() -> bool {
    return params.ao.y > 3.5 && params.ao.y < 4.5;
}

fn composed(frag: vec4<f32>, showers: bool, dews: bool) -> vec4<f32> {
    let at = vec2<i32>(frag.xy);
    let base = textureLoad(colour_map, at, 0);
    if (!inside_area_i(at)) {
        return base;
    }
    let z = depth_at(at);
    let eye = params.position.xyz;
    let foggy = params.fog.layer.x > 0.0 || params.fog.layer.z > 0.0;
    // how far off what is seen is to the air: walking in a fog, the samples as they are when all is drawn, so that
    // a blade of grass too is as far off as it is, which the other passes take for its ground
    var seen_z = z;
    if ((foggy || fog_view()) && params.fog.towards.w > 0.5) {
        seen_z = air_depth(at);
    }
    // the way from the eye through this pixel
    let way = normalize(world_at(at, select(seen_z, 1.0, seen_z >= FAR_FROM)) - eye);
    // the sky, where nothing was drawn: its own colour for the hour, not darkened with the land, with the lamps'
    // glow and beams on it (seen walking, a lantern and its beams stand against the sky)
    if (seen_z >= FAR_FROM && params.sky.w > 0.5) {
        var sky = min(base.rgb / max(params.sky.rgb, vec3<f32>(1.0e-3)), vec3<f32>(1.0));
        sky = clouds_over(sky * storm_gloom(eye.xy + way.xy * STORM_SKY_METRES), at, seen_z);
        if (fog_view()) {
            return vec4<f32>(fog_false_colour(fog_depth_to_sky(eye, way)), 1.0);
        }
        // (what of a veil of rain is behind the fog goes before it: all of it, with the eye in the fog)
        var veil = vec4<f32>(0.0);
        var veil_behind = 0.0;
        if (showers) {
            veil = veil_before(at, seen_z);
            veil_behind = fog_at(eye);
            sky = veiled(sky, veil, veil_behind);
        }
        if (foggy) {
            let depths = fog_depth_to_sky(eye, way);
            sky = mix(fog_colour(way), sky, exp(-(depths.x + depths.y)));
        }
        if (showers) {
            sky = veiled(sky, veil, 1.0 - veil_behind);
        }
        return vec4<f32>(min(sky + lamp_light(at, z), vec3<f32>(1.0)), base.a);
    }
    var term = 1.0;
    if (z < FAR_FROM && params.ao.w > 0.5) {
        term = blurred_occlusion(at, z);
    }
    if (params.ao.y > 1.5 && params.ao.y < 2.5) {
        return vec4<f32>(vec3<f32>(term), 1.0);
    }
    // what the pixel shows: under water the depth is the bed's, and what is seen through the air is the surface
    var shown = world_at(at, seen_z);
    var fog_depths = vec2<f32>(0.0);
    if (seen_z < FAR_FROM && (foggy || fog_view())) {
        let ground = fog_ground(shown.xy);
        let water = ground.y;
        if (shown.z < water && eye.z > water) {
            shown = eye + (shown - eye) * ((eye.z - water) / (eye.z - shown.z));
        }
        if (foggy) {
            fog_depths = fog_depth_to(eye, shown, ground);
        }
    }
    if (fog_view()) {
        return vec4<f32>(fog_false_colour(fog_depths), 1.0);
    }
    var colour = base.rgb * (1.0 - frame_ao_strength() * (1.0 - term));
    if (params.ao.y > 4.5 && z < FAR_FROM) {
        return vec4<f32>(shower_debug(colour, world_at(at, z)), base.a);
    }
    var mask = vec2<f32>(0.0);
    var dew = Dew(0.0, 0.0);
    var seen_point = vec3<f32>(0.0);
    let dewy = dews && z < FAR_FROM;
    let covered = params.seconds.y > 0.5 && z < FAR_FROM;
    if (params.sun.w > 0.5 || dewy || covered) {
        mask = textureLoad(shadow_mask, at, 0).xy;
        seen_point = world_at(at, z);
    }
    if (covered) {
        // (the mask tells the ground under a crown from the crown: `fs_shadow`)
        let under = max(2.0 * mask.y - 1.0, 0.0);
        mask.y = min(2.0 * mask.y, 1.0);
        if (under > 0.0) {
            colour = mix(colour, under_a_crown(colour, seen_point, z * length(params.right.xyz)), under);
        }
    }
    var glint = vec3<f32>(0.0);
    if (dewy) {
        let footprint = z * length(params.right.xyz) / max(abs(way.z), 0.15);
        dew = dew_at(colour, seen_point, footprint, mask.y);
        if (params.ao.y > 2.5 && params.ao.y < 3.5) {
            return vec4<f32>(dew_debug(colour, dew), base.a);
        }
        colour = dew_sheen(colour, dew);
        glint = dew_light(at, seen_point, way, footprint, dew);
    }
    // what of the sun is there for a tree to stop and for a drop to throw on: none that a cloud has stopped already, and
    // little in a fog. The clouds and the fog are asked only where one of the two is
    let stopped = mask.x * step(0.5, params.sun.w);
    if (stopped > 0.0 || glint.x > 0.0) {
        let sun = 1.0 - cloud_lost(seen_point, params.clouds);
        var sun_kept = 1.0;
        if (foggy && seen_z < FAR_FROM) {
            sun_kept = fog_sun_kept(shown);
        }
        let hidden_from_sun = stopped * sun;
        colour = colour * mix(vec3<f32>(1.0), params.shade.rgb, hidden_from_sun * sun_kept)
            + glint * ((1.0 - hidden_from_sun) * sun * sun_kept);
    }
    if (params.ao.y > 2.5 && params.ao.y < 3.5) {
        return vec4<f32>(vec3<f32>(dot(colour, vec3<f32>(0.299, 0.587, 0.114)) * 0.6), base.a);
    }
    if (z < FAR_FROM) {
        colour = colour * (vec3<f32>(1.0) + lamps_falling(at, z) / frame_lamp_night_lux());
    }
    if (z < FAR_FROM) {
        let point = world_at(at, z);
        colour = flash_lit(colour * storm_gloom(point.xy), point);
    }
    // Koschmieder's law: what is seen through air of optical depth t keeps exp(-t) of its own colour and is the
    // air's for the rest, 3.912 / V a metre of air in which one sees V metres (`fog.rs`). A walk's clear haze is
    // one part (its damp and rain in it), the damp's haze over the map and the fog the others, each its own
    // colour. The sky is drawn, not faded.
    var veil = vec4<f32>(0.0);
    var veil_behind = 0.0;
    if (showers) {
        veil = veil_before(at, seen_z);
        veil_behind = fog_at(eye);
        colour = veiled(colour, veil, veil_behind);
    }
    if (seen_z < FAR_FROM) {
        // (the haze is of fine drops and dust, which take out more of the blue than of the red, and shine so
        // themselves: a ridge goes blue before it goes pale. Rain and fog are of large drops, and grey)
        var walk = vec3<f32>(0.0);
        if (params.haze.w > 0.0) {
            walk = params.haze_ways.rgb * 3.912 * length(shown - eye) / params.haze.w;
        }
        let fog_part = fog_depths.x + fog_depths.y;
        let total = walk + fog_part;
        if (total.g > 0.0) {
            var air_colour = params.haze.rgb;
            if (fog_part > 0.0) {
                air_colour = (params.haze.rgb * walk + fog_colour(way) * fog_part) / total;
            }
            colour = mix(flash_in_the_air(air_colour * storm_gloom(eye.xy), shown), colour, exp(-total));
        }
    }
    if (showers) {
        colour = veiled(colour, veil, 1.0 - veil_behind);
    }
    colour = clouds_over(colour, at, z) + lamp_light(at, z);
    return vec4<f32>(min(colour, vec3<f32>(1.0)), base.a);
}

// The optical depth of the fog and the haze (`--debug fog`): black none, blue 0.1, green 0.3, yellow 1, red 3 and
// more.
fn fog_false_colour(depths: vec2<f32>) -> vec3<f32> {
    let depth = depths.x + depths.y;
    var colour = mix(vec3<f32>(0.0), vec3<f32>(0.1, 0.3, 0.95), smoothstep(0.0, 0.1, depth));
    colour = mix(colour, vec3<f32>(0.1, 0.75, 0.3), smoothstep(0.1, 0.3, depth));
    colour = mix(colour, vec3<f32>(0.98, 0.85, 0.15), smoothstep(0.3, 1.0, depth));
    return mix(colour, vec3<f32>(0.9, 0.15, 0.1), smoothstep(1.0, 3.0, depth));
}

// ---- the lighthouses' light ----
//
// The haze lit by a lighthouse's light, along the way from the eye through a pixel to what it shows (or, where it
// shows the sky, far beyond): the air scatters a little of the light towards the eye wherever the way passes
// through the light, so the lantern glows and a turning light's beams are pale shafts out from it. Worked out at the
// point of the way nearest the lamp or the beam's middle. The light falling on what a pixel shows is
// `lamps_falling`'s. How bright and how far are of the look (`frame.look`).

// The colour of a turning light's white: a little warm, as a lamp's is (by eye).
const LAMP_WHITE: vec3<f32> = vec3<f32>(1.0, 0.95, 0.82);
// How wide a lamp is, in metres: a beam starts this wide (by eye, a lantern's lens).
const LAMP_SIZE: f32 = 1.0;
// How far round its lamp a lantern's glass is, in metres: the glow is seen on the glass, which stands in front of
// the lamp (by eye, the lanterns of the two models).
const LANTERN_GLASS: f32 = 1.5;

// The light of a light of sectors seen at `bearing` radians from its tower's way: its colour, and how bright it is
// in candela; none outside its sectors.
fn sector_light(bearing: f32) -> vec4<f32> {
    let turned = atan2(sin(bearing), cos(bearing));
    for (var index = 0; index < SECTOR_COUNT; index = index + 1) {
        let bounds = SECTORS[2 * index];
        if (turned >= bounds.x && turned < bounds.y) {
            return SECTORS[2 * index + 1];
        }
    }
    return vec4<f32>(0.0);
}

// The lighthouses' light falling on what a pixel shows, in lux, per colour: each lamp's intensity in the
// direction of the point over the square of its distance (`landmarks/lamp.rs`, `intensity`), times how much the
// surface faces it. A beam is aimed level at the horizon, as a lens's light is, its light falling off below it as
// it does to its sides (`beam_spread`), so the ground near a tower, far under its beam, takes little, and further
// out what faces the lamp takes it. The surface's way is the depth's: the slope of what the pixel and its
// neighbours show. A level surface is a sea's: its waves' faces turned every way by the sea's slope (the Cox
// and Munk sea of the wind, the third word), and the light falling on them is the mean of what each takes.
fn lamps_falling(at: vec2<i32>, z: f32) -> vec3<f32> {
    // (the first is out where all are, `lamp.rs`: by day the surface's way below was a quarter of the pass for nothing)
    if (params.lamps[0].w <= 0.0) {
        return vec3<f32>(0.0);
    }
    let point = world_at(at, z);
    // the surface's way from the points of the next pixels across and down, the nearer of each pair
    let left = world_at(at - vec2<i32>(1, 0), depth_at(at - vec2<i32>(1, 0)));
    let right = world_at(at + vec2<i32>(1, 0), depth_at(at + vec2<i32>(1, 0)));
    let above = world_at(at - vec2<i32>(0, 1), depth_at(at - vec2<i32>(0, 1)));
    let below = world_at(at + vec2<i32>(0, 1), depth_at(at + vec2<i32>(0, 1)));
    var across = right - point;
    if (length(point - left) < length(across)) {
        across = point - left;
    }
    var down = below - point;
    if (length(point - above) < length(down)) {
        down = point - above;
    }
    var normal = normalize(cross(down, across));
    if (normal.z < 0.0) {
        normal = -normal;
    }
    var light = vec3<f32>(0.0);
    for (var index = 0; index < LAMPS; index = index + 1) {
        let place = params.lamps[LAMP_WORDS * index];
        let character = params.lamps[LAMP_WORDS * index + 1];
        let bright = params.lamps[LAMP_WORDS * index + 2];
        if (place.w <= 0.0) {
            continue;
        }
        let to_lamp = place.xyz - point;
        let distance = length(to_lamp);
        if (distance < LANTERN_GLASS) {
            continue;
        }
        let towards = to_lamp / distance;
        let spread = radians(frame_beam_spread());
        // how far below the level of the lamp the point is, seen from it
        let under = atan2(to_lamp.z, length(to_lamp.xy));
        let below_beam = exp(-(under * under) / (spread * spread));
        let bearing = atan2(-to_lamp.y, -to_lamp.x);
        var colour = vec3<f32>(0.0);
        if (character.x > 0.5) {
            let sector = sector_light(bearing - character.y);
            colour = sector.rgb * sector.w;
        } else {
            var in_beam = 0.0;
            for (var beam = 0; beam < i32(character.w); beam = beam + 1) {
                let turned = bearing - (character.y - f32(beam) * character.z);
                let off_beam = atan2(sin(turned), cos(turned));
                in_beam = max(in_beam, exp(-(off_beam * off_beam) / (spread * spread)));
            }
            colour = LAMP_WHITE * bright.x * in_beam;
        }
        // how much the surface faces the lamp, its waves turned by slopes of the sea's root mean square slope
        // across the way to the lamp: the mean of the cosine over a normal spread of slopes, where a face is lit
        let facing = dot(normal, towards);
        let side = sqrt(max(1.0 - facing * facing, 0.0));
        let slope = max(bright.y * side, 1.0e-4);
        let ratio = facing / slope;
        let lit_share = 1.0 / (1.0 + exp(-1.702 * ratio));
        let mean = facing * lit_share + slope * 0.39894 * exp(-0.5 * ratio * ratio);
        light = light + colour * below_beam * max(mean, 0.0) / (distance * distance) * place.w;
    }
    return light;
}

fn lamp_light(at: vec2<i32>, z: f32) -> vec3<f32> {
    if (params.lamps[0].w <= 0.0) {
        return vec3<f32>(0.0);
    }
    let pixel = vec2<f32>(at) + vec2<f32>(0.5) - params.centre.xy;
    let step = params.forward.xyz + params.right.xyz * pixel.x - params.up.xyz * pixel.y;
    let way = normalize(step);
    let eye = params.position.xyz;
    // how far along the way what the pixel shows is: the sky is far beyond any light
    var reach = 1.0e7;
    if (z < FAR_FROM) {
        reach = z * length(step);
    }
    var light = vec3<f32>(0.0);
    for (var index = 0; index < LAMPS; index = index + 1) {
        let place = params.lamps[LAMP_WORDS * index];
        let character = params.lamps[LAMP_WORDS * index + 1];
        if (place.w <= 0.0) {
            continue;
        }
        let lamp = place.xyz;
        // the lantern's glow: the way's nearest point to the lamp, where it is before what the pixel shows
        let along = dot(lamp - eye, way);
        if (along > 0.0 && along < reach + LANTERN_GLASS) {
            let off = length(eye + way * along - lamp);
            let glow_metres = frame_lamp_glow_metres();
            var glow = frame_lamp_glow() * glow_metres * glow_metres / (glow_metres * glow_metres + off * off);
            var colour = LAMP_WHITE;
            if (character.x > 0.5) {
                // a light of sectors: the glow is the colour of the sector the eye is in
                let towards_eye = eye.xy - lamp.xy;
                colour = sector_light(atan2(towards_eye.y, towards_eye.x) - character.y).rgb;
            } else {
                // a turning light flashes while one of its beams points at the eye
                let towards_eye = eye.xy - lamp.xy;
                let bearing = atan2(towards_eye.y, towards_eye.x);
                let spread = radians(frame_beam_spread());
                var flash = 0.0;
                for (var beam = 0; beam < i32(character.w); beam = beam + 1) {
                    let turned = bearing - (character.y - f32(beam) * character.z);
                    let off_beam = atan2(sin(turned), cos(turned));
                    flash = max(flash, exp(-(off_beam * off_beam) / (spread * spread)));
                }
                glow = glow * (1.0 + frame_lamp_flash() * flash);
            }
            light = light + colour * glow * place.w;
        }
        if (character.x > 0.5) {
            // a fixed light lights the haze all round in its sectors' colours, aimed level, as a thin slab at the
            // lamp's height: where the way crosses that height, less and less further out, and more the more
            // slanting the way runs through the slab
            if (abs(way.z) > 1.0e-4) {
                let crossing = (lamp.z - eye.z) / way.z;
                if (crossing > 0.0 && crossing < reach) {
                    let point = eye + way * crossing;
                    let out = length(point.xy - lamp.xy);
                    // the light is added over a dark night in linear colour, where a hundredth shows: a fall that
                    // only goes as the distance lit the sea to the map's edge
                    let falls = exp(-out / frame_sector_metres());
                    let through = min(1.0 / abs(way.z), 6.0);
                    let colour = sector_light(atan2(point.y - lamp.y, point.x - lamp.x) - character.y).rgb;
                    light = light + colour * frame_sector_glow() * falls * through * place.w;
                }
            }
            continue;
        }
        // a turning light's beams: the way's nearest point to each beam's middle line
        for (var beam = 0; beam < i32(character.w); beam = beam + 1) {
            let angle = character.y - f32(beam) * character.z;
            let direction = vec3<f32>(cos(angle), sin(angle), 0.0);
            let from_lamp = eye - lamp;
            let cosine = dot(way, direction);
            let sine_squared = max(1.0 - cosine * cosine, 1.0e-4);
            let on_way = dot(way, from_lamp);
            let on_beam = dot(direction, from_lamp);
            // how far out along the beam the nearest point is, and how far along the way
            let out = max((on_beam - cosine * on_way) / sine_squared, 0.0);
            let along_way = clamp(dot(lamp + direction * out - eye, way), 0.0, reach);
            let off = length(eye + way * along_way - (lamp + direction * out));
            let width = LAMP_SIZE + out * tan(radians(frame_beam_spread()));
            // the light in a beam is spread over its section, and the way through it is longer the more it runs
            // along it: brightest at the lantern, and looked at along the beam
            let across = exp(-(off * off) / (width * width));
            let section = LAMP_SIZE / width;
            let through = min(inverseSqrt(sine_squared), 6.0);
            let kept = exp(-out / frame_beam_reach());
            light = light + LAMP_WHITE * frame_beam_brightness() * across * section * through * kept * place.w;
        }
    }
    return light;
}

// ---- the trees' shadows ----
//
// A point is in a tree's shadow when the way from it towards the sun passes through the crown (an ellipsoid of the
// crown's radius and half height) or the trunk (an upright cylinder). The point is the one the pixel shows, from the
// depth as it was before the plants were drawn, so a shadow falls on the ground, a dike, the water, a wall and another
// tree's crown, over the sides of chunks, and on the grass as on the ground under it. Its edge is soft over the
// penumbra: the sun is a disc, so the shadow of an edge `d` metres away is blurred over `2 d` times the tangent of the
// sun's angular radius (`SUN_SPREAD`, from `sun.rs`), and at least over a pixel.

// A point this far inside a crown's own size (as a share of it) is the crown, which the tree shader shades: the
// simpler forms of the ball are as large in area as the sphere, so their corners stand out of it.
const OWN_CROWN: f32 = 1.15;
// and one this near the trunk's axis, as a share of its radius, is the trunk.
const OWN_TRUNK: f32 = 1.5;

// A point of the world in clip space, the pixel's coordinates times the distance along the way the camera looks, so
// that what is behind the camera is clipped.
fn clip_of(point: vec3<f32>) -> vec4<f32> {
    let relative = point - params.position.xyz;
    let z = dot(relative, params.forward.xyz);
    let across = dot(relative, params.right.xyz) / dot(params.right.xyz, params.right.xyz);
    let down = -dot(relative, params.up.xyz) / dot(params.up.xyz, params.up.xyz);
    let x = (params.centre.x * z + across) * 2.0 * params.size.z - z;
    let y = z - (params.centre.y * z + down) * 2.0 * params.size.w;
    return vec4<f32>(x, y, 0.5 * z, z);
}

// Which trees a point asks: the grid across the sun's way lists for each cell the casters whose shadow passes through it
// (`sun_grid.rs`), so a point asks those between it and the sun, and those in line behind it, and no others. Which crowns
// are over it is asked of a second grid, seen from above.

// The two ways across the sun's: level, and upwards.
struct Across {
    aside: vec3<f32>,
    upwards: vec3<f32>,
}

fn across_the_sun() -> Across {
    let towards = params.sun.xyz;
    let level = length(towards.xy);
    var away = vec2<f32>(1.0, 0.0);
    if (level > 1.0e-4) {
        away = -towards.xy / level;
    }
    return Across(vec3<f32>(-away.y, away.x, 0.0), vec3<f32>(away * towards.z, level));
}

// The cells of `plane` from `least` to `most` (its own at its sides) in the metres it is laid in: the first column and
// row, and the last.
fn cells_of(plane: Plane, least: vec2<f32>, most: vec2<f32>) -> vec4<u32> {
    let last = vec2<f32>(f32(plane.columns), f32(plane.rows)) - 1.0;
    let first_cell = clamp(floor((least - plane.corner) / plane.cell), vec2<f32>(0.0), last);
    let last_cell = clamp(floor((most - plane.corner) / plane.cell), vec2<f32>(0.0), last);
    return vec4<u32>(vec2<u32>(first_cell), vec2<u32>(last_cell));
}

// Those a caster's shadow passes through, seen from the sun.
fn cells_shaded(caster: Caster) -> vec4<u32> {
    let across = across_the_sun();
    let middle = caster.foot.xyz + vec3<f32>(caster.lean, caster.sizes.x);
    let at = vec2<f32>(dot(middle, across.aside), dot(middle, across.upwards));
    return cells_of(casters_made.sun, at + vec2<f32>(-caster.aside, caster.upwards.x), at + vec2<f32>(caster.aside, caster.upwards.y));
}

// Those a bar's does: it is where it was when the sun's view of it was worked out.
fn cells_barred(number: u32) -> vec4<u32> {
    let bar = &bars[number];
    return cells_of(casters_made.sun, (*bar).at - (*bar).extent, (*bar).at + (*bar).extent);
}

// How far out a crown covers what is under it, in its radii: wholly, and not at all.
fn cover_reach() -> vec2<f32> {
    return select(DEW_COVERS, WET_COVERS, params.seconds.y > 0.5);
}

// Those its crown covers, seen from above.
fn cells_covered(caster: Caster) -> vec4<u32> {
    let middle = caster.foot.xy + caster.lean;
    let reach = cover_reach().y * caster.foot.w;
    return cells_of(casters_made.above, middle - reach, middle + reach);
}

// First: where the wind has each caster now, and how many casters each cell has.
@compute @workgroup_size(64)
fn count_casters(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= casters_made.count) {
        if (id.x < casters_made.count + casters_made.bars) {
            count_in(casters_made.sun, cells_barred(id.x - casters_made.count));
        }
        return;
    }
    var caster = casters_made.list[id.x];
    // the crown goes as far as the tree shader has its middle go (its limbs' own moving is left out)
    let bend = tree_bend(caster.growth);
    if (params.wind.x > 0.0 && bend.x > 0.0) {
        let height = max(caster.sizes.x + caster.sizes.y, 0.5);
        let sway = tree_sway(params.wind, params.carried.shift, params.seconds.x, caster.foot.xy, height, bend.x,
            shower_outflow(caster.foot.xy, params.shower));
        caster.lean = sway.offset * pow(clamp(caster.sizes.x / height, 0.0001, 1.1), bend.y);
        casters_made.list[id.x].lean = caster.lean;
    }
    count_in(casters_made.sun, cells_shaded(caster));
    if (casters_made.above.columns > 0u) {
        count_in(casters_made.above, cells_covered(caster));
    }
}

fn count_in(plane: Plane, within: vec4<u32>) {
    for (var row = within.y; row <= within.w; row = row + 1u) {
        for (var column = within.x; column <= within.z; column = column + 1u) {
            atomicAdd(&cells_made[2u + 2u * (plane.first + row * plane.columns + column)], 1u);
        }
    }
}

// Second: each cell is given its places in the list. It keeps where they end, and the third counts down from there.
@compute @workgroup_size(64)
fn give_places(@builtin(global_invocation_id) id: vec3<u32>) {
    let above = casters_made.above;
    if (id.x >= casters_made.sun.columns * casters_made.sun.rows + above.columns * above.rows) {
        return;
    }
    let count = atomicLoad(&cells_made[2u + 2u * id.x]);
    atomicStore(&cells_made[1u + 2u * id.x], atomicAdd(&cells_made[0], count) + count);
}

// Third: each caster is put in the lists of its cells.
@compute @workgroup_size(64)
fn list_casters(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= casters_made.count) {
        if (id.x < casters_made.count + casters_made.bars) {
            list_in(casters_made.sun, cells_barred(id.x - casters_made.count), id.x);
        }
        return;
    }
    let caster = casters_made.list[id.x];
    list_in(casters_made.sun, cells_shaded(caster), id.x);
    if (casters_made.above.columns > 0u) {
        list_in(casters_made.above, cells_covered(caster), id.x);
    }
}

fn list_in(plane: Plane, within: vec4<u32>, number: u32) {
    for (var row = within.y; row <= within.w; row = row + 1u) {
        for (var column = within.x; column <= within.z; column = column + 1u) {
            let place = atomicSub(&cells_made[1u + 2u * (plane.first + row * plane.columns + column)], 1u) - 1u;
            listed_made[place] = number;
        }
    }
}

// How much of `point` is in the shadow of a crown round `middle`.
fn crown_shadow(point: vec3<f32>, middle: vec3<f32>, radius: f32, half_height: f32, towards: vec3<f32>, pixel: f32) -> f32 {
    let scale = vec3<f32>(radius, radius, max(half_height, 0.01));
    let from_middle = (point - middle) / scale;
    if (dot(from_middle, from_middle) < OWN_CROWN * OWN_CROWN) {
        return 0.0;
    }
    let way = towards / scale;
    // metres from the point towards the sun to where the way passes nearest the middle
    let along = -dot(from_middle, way) / dot(way, way);
    if (along <= 0.0) {
        return 0.0;
    }
    let miss = (length(from_middle + way * along) - 1.0) * radius;
    let soft = max(along * SUN_SPREAD, 0.5 * pixel);
    return 1.0 - smoothstep(-soft, soft, miss);
}

// How much of a point `across` the sun's way and `towards` it is in the shadow of a bar (`shadow_bar.rs`). Each strip of
// its outline is taken from both its sides, so one thinner than the soft edge covers a part of the sun and no more.
fn bar_shadow(number: u32, across: vec2<f32>, towards: f32, pixel: f32) -> f32 {
    let bar = &bars[number];
    let from_middle = across - (*bar).at;
    if (any(abs(from_middle) > (*bar).extent)) {
        return 0.0;
    }
    let face = clamp(dot(from_middle, (*bar).slope), -(*bar).most, (*bar).most);
    let behind = (*bar).towards + face - towards;
    let clear = (*bar).clear;
    if (behind <= (*bar).thick + clear || behind >= (*bar).reach) {
        return 0.0;
    }
    let soft = max(behind * SUN_SPREAD, 0.5 * pixel);
    var covered = 1.0;
    for (var side = 0; side < 3; side = side + 1) {
        let strip = (*bar).strips[side];
        let off = dot(from_middle, strip.xy);
        covered = min(covered, smoothstep(-soft, soft, off + strip.z) - smoothstep(-soft, soft, off - strip.z));
    }
    return covered * (*bar).strength * smoothstep(clear, 2.0 * clear, behind - (*bar).thick)
        * (1.0 - smoothstep(0.5 * (*bar).reach, (*bar).reach, behind));
}

// How much of `point` is in the shadow of a trunk standing on `foot`, whose crown the wind has moved by `lean`.
// The trunk bends from its foot as the tree shader bends it: by the square of the height (one species of poplar by a
// higher power, over the part of its trunk that its crown hides).
fn trunk_shadow(point: vec3<f32>, foot: vec3<f32>, trunk_radius: f32, trunk_height: f32, lean: vec2<f32>, crown_middle: f32, towards: vec3<f32>, pixel: f32) -> f32 {
    let flat_way = towards.xy;
    let flat_length = dot(flat_way, flat_way);
    let sways = any(lean != vec2<f32>(0.0));
    var from_axis = point.xy - foot.xy;
    if (sways) {
        from_axis -= trunk_bent(lean, (point.z - foot.z) / crown_middle);
    }
    if (flat_length < 1.0e-6 || dot(from_axis, from_axis) < OWN_TRUNK * OWN_TRUNK * trunk_radius * trunk_radius) {
        return 0.0;
    }
    from_axis = point.xy - foot.xy;
    var along = -dot(from_axis, flat_way) / flat_length;
    if (sways) {
        // the axis is where it stands at the height the way passes it
        from_axis -= trunk_bent(lean, (point.z + towards.z * along - foot.z) / crown_middle);
        along = -dot(from_axis, flat_way) / flat_length;
    }
    if (along <= 0.0) {
        return 0.0;
    }
    let miss = length(from_axis + flat_way * along) - trunk_radius;
    // how high over the foot the way passes the axis
    let height = point.z + towards.z * along - foot.z;
    let soft = max(along * length(towards) * SUN_SPREAD, 0.5 * pixel);
    let beside = 1.0 - smoothstep(-soft, soft, miss);
    let within = smoothstep(-soft, soft, height) * (1.0 - smoothstep(trunk_height - soft, trunk_height + soft, height));
    return beside * within;
}

// How far a trunk is out of its place `up` the way from its foot to its crown's middle.
fn trunk_bent(lean: vec2<f32>, up: f32) -> vec2<f32> {
    let share = clamp(up, 0.0, 1.0);
    return lean * share * share;
}

// What a pixel is given of the trees, and how many casters it asked for it.
struct TreesShade {
    // how much of its point is in a shadow, and how much of it is under a crown
    mask: vec2<f32>,
    asked: u32,
}

// Whether `at` is over a grid with cells, or so near its side that a caster the wind has out of it is listed there.
fn over_the_grid(plane: Plane, at: vec2<f32>) -> bool {
    let cells = (at - plane.corner) / plane.cell;
    return plane.columns > 0u && all(cells > vec2<f32>(-1.0))
        && all(cells < vec2<f32>(f32(plane.columns), f32(plane.rows)) + 1.0);
}

// Where the list of the cell over `at` begins and ends, `at` in the metres `plane` is laid in.
fn listed_at(plane: Plane, at: vec2<f32>) -> vec2<u32> {
    let last = vec2<f32>(f32(plane.columns), f32(plane.rows)) - 1.0;
    let cell = vec2<u32>(clamp(floor((at - plane.corner) / plane.cell), vec2<f32>(0.0), last));
    let words = 1u + 2u * (plane.first + cell.y * plane.columns + cell.x);
    let first = cells[words];
    return vec2<u32>(first, first + cells[words + 1u]);
}

fn trees_shade(at: vec2<i32>) -> TreesShade {
    var found = TreesShade(vec2<f32>(0.0), 0u);
    let z = depth_at(at);
    if (z > FAR_FROM || !inside_area_i(at)) {
        return found;
    }
    let point = world_at(at, z);
    let towards = params.sun.xyz;
    let pixel = z * length(params.right.xyz);
    if (params.sun.w > 0.5) {
        let across = across_the_sun();
        let point_across = vec2<f32>(dot(point, across.aside), dot(point, across.upwards));
        let within = listed_at(casters.sun, point_across);
        // (a point wholly in one shadow is in no more of another)
        for (var next = within.x; next < within.y && found.mask.x < 1.0; next = next + 1u) {
            found.asked = found.asked + 1u;
            let number = listed[next];
            if (number >= casters.count) {
                found.mask.x = max(found.mask.x, bar_shadow(number - casters.count, point_across, dot(point, towards), pixel));
                continue;
            }
            let caster = &casters.list[number];
            let foot = (*caster).foot;
            let sizes = (*caster).sizes;
            let middle = foot.xyz + vec3<f32>((*caster).lean, sizes.x);
            let from_middle = point - middle;
            let along = -dot(from_middle, towards);
            let upwards = dot(from_middle, across.upwards);
            if (along < (*caster).along.x || along > (*caster).along.y || upwards < (*caster).upwards.x
                || upwards > (*caster).upwards.y || abs(dot(from_middle, across.aside)) > (*caster).aside) {
                continue;
            }
            found.mask.x = max(found.mask.x, crown_shadow(point, middle, foot.w, sizes.y, towards, pixel));
            if (found.mask.x < 1.0) {
                found.mask.x = max(found.mask.x, trunk_shadow(point, foot.xyz, sizes.z, sizes.w, (*caster).lean, sizes.x, towards, pixel));
            }
        }
    }
    // what is under a crown is asked by wet ground and by dew alone
    if (over_the_grid(casters.above, point.xy)) {
        let within = listed_at(casters.above, point.xy);
        for (var next = within.x; next < within.y && found.mask.y < 1.0; next = next + 1u) {
            found.asked = found.asked + 1u;
            let caster = &casters.list[listed[next]];
            found.mask.y = max(found.mask.y, under_crown(point, (*caster).foot, (*caster).sizes, (*caster).lean));
        }
    }
    return found;
}

// How much of a point is under a crown or on it: there the sky is hidden, and no dew falls.
fn under_crown(point: vec3<f32>, foot: vec4<f32>, sizes: vec4<f32>, lean: vec2<f32>) -> f32 {
    let reaches = cover_reach() * max(foot.w, 0.01);
    let middle = foot.z + sizes.x;
    let under = (1.0 - smoothstep(reaches.x, reaches.y, distance(point.xy, foot.xy + lean)))
        * step(point.z, middle + 1.3 * sizes.y + 0.3);
    if (params.seconds.y <= 0.5) {
        return under;
    }
    // where the ground is wet the crown itself is told from what it covers (`composed`): it is up to a half
    let below = step(point.z, foot.z + max(0.8, 0.6 * (sizes.x - sizes.y)));
    return select(0.5 * under, 0.5 + 0.5 * under, below > 0.5 && under > 0.0);
}

@fragment
fn fs_shadow(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    return vec4<f32>(trees_shade(vec2<i32>(frag.xy)).mask, 0.0, 0.0);
}

// The same, counted (`shadow_count.rs`): how many casters the pixel asked.
@fragment
fn fs_shadow_count(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    return vec4<f32>(f32(trees_shade(vec2<i32>(frag.xy)).asked), 0.0, 0.0, 0.0);
}

// ---- the animals' shadows ----
//
// A body over its feet (`animals/view.rs`): the ground near it is shaded from under it to where the sun would put
// the middle of the body, drawn into the trees' mask, so it is as dark as theirs, a cloud takes it away as theirs,
// and a point in an animal's shadow and a tree's is in one shadow. Only points near the height of its feet, which is the
// ground; the animals' own bodies are taken out again (`animals.wgsl`, `animal_unshaded`).

// how high the middle of an animal's body is of its height, and the longest its shadow is, of its height
const BODY_MIDDLE: f32 = 0.6;
const LONGEST_SHADOW: f32 = 2.5;
// the shadow's edge: whole inside this much of the body's half sizes, gone beyond that much
const WHOLE_EDGE: f32 = 0.75;
const SOFT_EDGE: f32 = 1.2;
// how far over or under its feet ground still counts as ground, in metres, and more so the further from them
const GROUND_WITHIN: f32 = 0.2;
const GROUND_SLOPE: f32 = 0.25;

struct AnimalShadowOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) @interpolate(flat) foot: vec3<f32>,
    // half its width and half its length, and the way it faces
    @location(1) @interpolate(flat) half: vec2<f32>,
    @location(2) @interpolate(flat) forward: vec2<f32>,
    // to where the body's shadow lies, in half widths and half lengths, and how strong the shadow is
    @location(3) @interpolate(flat) cast_to: vec2<f32>,
    @location(4) @interpolate(flat) strength: f32,
}

// A level box round all the ground the shadow can fall on, as deep as the ground may lie over or under the feet.
@vertex
fn vs_animal_shadow(
    @builtin(vertex_index) index: u32,
    @location(0) foot: vec3<f32>,
    @location(1) heading: f32,
    @location(2) size: vec2<f32>,
    @location(3) strength: f32,
    @location(4) height: f32,
) -> AnimalShadowOut {
    var corners = array<u32, 36>(
        0u, 4u, 6u, 0u, 6u, 2u, 1u, 3u, 7u, 1u, 7u, 5u,
        0u, 1u, 5u, 0u, 5u, 4u, 2u, 6u, 7u, 2u, 7u, 3u,
        0u, 2u, 3u, 0u, 3u, 1u, 4u, 5u, 7u, 4u, 7u, 6u,
    );
    let corner = corners[index];
    var cast_to = -params.sun.xy / max(params.sun.z, 0.15) * height * BODY_MIDDLE;
    cast_to *= min(1.0, height * LONGEST_SHADOW / max(length(cast_to), 1.0e-4));
    let forward = vec2<f32>(cos(heading), sin(heading));
    let right = vec2<f32>(forward.y, -forward.x);
    let half = vec2<f32>(size.y, size.x);
    let reach = max(half.x, half.y) * SOFT_EDGE;
    let low = min(vec2<f32>(0.0), cast_to) - reach;
    let high = max(vec2<f32>(0.0), cast_to) + reach;
    let aside = vec2<f32>(select(low.x, high.x, (corner & 1u) != 0u), select(low.y, high.y, (corner & 2u) != 0u));
    let deep = GROUND_WITHIN + GROUND_SLOPE * length(high - low);
    var out: AnimalShadowOut;
    out.clip = clip_of(foot + vec3<f32>(aside, select(-deep, deep, (corner & 4u) != 0u)));
    out.foot = foot;
    out.half = half;
    out.forward = forward;
    out.cast_to = vec2<f32>(dot(cast_to, right), dot(cast_to, forward)) / half;
    out.strength = strength;
    return out;
}

@fragment
fn fs_animal_shadow(in: AnimalShadowOut) -> @location(0) vec4<f32> {
    let at = vec2<i32>(in.clip.xy);
    let z = depth_at(at);
    if (z > FAR_FROM || !inside_area_i(at)) {
        return vec4<f32>(0.0);
    }
    let point = world_at(at, z);
    let from_foot = point.xy - in.foot.xy;
    if (abs(point.z - in.foot.z) > GROUND_WITHIN + GROUND_SLOPE * length(from_foot)) {
        return vec4<f32>(0.0);
    }
    let right = vec2<f32>(in.forward.y, -in.forward.x);
    let across = vec2<f32>(dot(from_foot, right), dot(from_foot, in.forward)) / in.half;
    let along = clamp(dot(across, in.cast_to) / max(dot(in.cast_to, in.cast_to), 1.0e-4), 0.0, 1.0);
    let from_body = length(across - in.cast_to * along);
    return vec4<f32>(in.strength * (1.0 - smoothstep(WHOLE_EDGE, SOFT_EDGE, from_body)), 0.0, 0.0, 0.0);
}

// ---- the ground's shadow ----
//
// A point is in the ground's shadow when it is under the shadow's top over its place (`ground_shadow.rs`): the
// highest that the ground on the sun's side stands over it, lowered by the sun's slope over the way. The point is
// the one the pixel shows, so the ground's shadow falls on the ground, the water, a crown, a post and (as the trees'
// do) the grass, and it is drawn into the trees' mask by the greatest of the two: a point in both is in one shadow.
// Under water the depth is the bed's, and what is seen is the surface: the point is taken where the way from the eye
// meets the surface. Its edge is the sun's penumbra at the distance from what casts it, and a point takes the share of
// it that its field says: where the ground only just turns from the sun, a little (`share_of_the_shadow`).

// How far towards the sun a point is moved before it is looked up, in the widths of a pixel there, and how far up, in
// metres: what is drawn is the mesh at a cell of several pixels where it is far (`terrain::GROUND_CELL_PIXELS`) and
// the field holds the heights of every metre, so by the edge of a shadow, where `ground_at` does not light the point
// whole, a slope drawn a few centimetres under its own samples would be under its own top. A point moved towards the sun along the sun's way never comes into a shadow it was out of, and
// one in a shadow stays in it until it is moved past what casts it (`ground_shadow.rs`). By eye on
// `chalk-cliff-tiles` and `dunes-from-the-sea-inland-wide-tiles` with `--debug`: the least with no speckle of shadow
// on a lit slope.
const GROUND_TOWARDS_SUN_PIXELS: f32 = 1.5;
const GROUND_LIFT: f32 = 0.1;

// A texel of the field: the shadow's top, how far (level) the shadow has come from what casts it (0 where the texel
// is lit), the water's surface, far under everything where it is dry, and the share of the shadow the texel takes.
fn ground_texel(texel: vec2<i32>) -> vec4<f32> {
    let words = textureLoad(ground_field, texel, 0).xy;
    let water_bits = bitcast<i32>(words.y) >> 16u;
    let water = select(f32(water_bits) * GROUND_WATER_UNIT, -1.0e9, water_bits == GROUND_DRY);
    let code = words.y & 0xffu;
    let away = select(GROUND_AWAY_LEAST * exp2((f32(code) - 1.0) / GROUND_AWAY_STEPS), 0.0, code == 0u);
    return vec4<f32>(bitcast<f32>(words.x), away, water, f32((words.y >> 8u) & 0xffu) / 255.0);
}

// The field over a point (east, north): the top and the distance between the four texels round it, the water's
// surface the highest of theirs, and the share of the shadow between those of the four in a shadow (a lit texel's
// would soften a cast shadow's edge to a texel's width); off the field no shadow and no water. Where the four are each lit the top is put
// far down: a point over lit ground is lit at any height, and the mesh, drawn with a cell of up to 8 m where it is
// far (`terrain::mesh_stride`), cuts under the rounded top of a hill by more than the lift covers (up to 3 m on the
// bench's scenarios, the far mesh's test in `ground_shadow.rs`).
fn ground_at(place: vec2<f32>) -> vec4<f32> {
    let size = vec2<i32>(textureDimensions(ground_field));
    let at = vec2<f32>(place.x - params.ground.x, params.ground.y - place.y) / params.ground.z;
    if (any(at < vec2<f32>(0.0)) || any(at > vec2<f32>(size - vec2<i32>(1)))) {
        return vec4<f32>(-1.0e9, 0.0, -1.0e9, 0.0);
    }
    let corner = min(vec2<i32>(floor(at)), max(size - vec2<i32>(2), vec2<i32>(0)));
    let share = at - vec2<f32>(corner);
    let north_west = ground_texel(corner);
    let north_east = ground_texel(corner + vec2<i32>(1, 0));
    let south_west = ground_texel(corner + vec2<i32>(0, 1));
    let south_east = ground_texel(corner + vec2<i32>(1, 1));
    let mixed = mix(mix(north_west.xy, north_east.xy, share.x), mix(south_west.xy, south_east.xy, share.x), share.y);
    let water = max(max(north_west.z, north_east.z), max(south_west.z, south_east.z));
    let lit = max(max(north_west.y, north_east.y), max(south_west.y, south_east.y)) == 0.0;
    let weights = vec4<f32>((1.0 - share.x) * (1.0 - share.y), share.x * (1.0 - share.y), (1.0 - share.x) * share.y, share.x * share.y)
        * vec4<f32>(vec4<bool>(north_west.y > 0.0, north_east.y > 0.0, south_west.y > 0.0, south_east.y > 0.0));
    let shares = vec4<f32>(north_west.w, north_east.w, south_west.w, south_east.w);
    let taken = dot(weights, shares) / max(dot(weights, vec4<f32>(1.0)), 1.0e-6);
    return vec4<f32>(select(mixed.x, -1.0e9, lit), mixed.y, water, taken);
}

@fragment
fn fs_ground_shadow(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let at = vec2<i32>(frag.xy);
    let z = depth_at(at);
    if (z > FAR_FROM || !inside_area_i(at)) {
        return vec4<f32>(0.0);
    }
    var point = world_at(at, z);
    let pixel = z * length(params.right.xyz);
    let water = ground_at(point.xy).z;
    let eye = params.position.xyz;
    if (point.z < water && eye.z > water) {
        point = eye + (point - eye) * ((eye.z - water) / (eye.z - point.z));
    }
    let towards = params.sun.xyz;
    let level = max(length(towards.xy), 1.0e-3);
    var moved = point + towards * (GROUND_TOWARDS_SUN_PIXELS * pixel);
    let field = ground_at(moved.xy);
    // lifted by as much of the lift as the share of the shadow taken there (`LIT_WITHIN` in `ground_shadow.rs`):
    // where the ground only just turns from the sun the shadow comes on where it turns
    let lift = GROUND_LIFT * field.w;
    moved.z += lift;
    // the sun is a disc: from an edge `away` metres off (level) its rays come down over a height of twice the
    // distance times the tangent of its angular radius over the square of the cosine of its elevation; and at
    // least over half a pixel, as the height the sun's way falls across it; and it comes on over at least the
    // lift's height again, not at once at the lift
    let soft = max(field.y * SUN_SPREAD / (level * level), 0.5 * pixel * towards.z / level);
    let shadow = smoothstep(-soft, max(soft, lift), field.x - moved.z);
    return vec4<f32>(shadow * field.w, 0.0, 0.0, 0.0);
}

// ---- a thunderstorm ----
//
// Its cloud takes light from all that is under it, whatever the sun does; a flash that reaches the ground gives the land
// round it the colours of the day back, and lights the cloud from inside, as one that stays in the cloud does. The
// lightning is one light at the flash's place. It is mixed in and capped, so that nothing goes white.

// how far off on the way of a sky's pixel its darkness is asked for, m
const STORM_SKY_METRES: f32 = 3000.0;
// a flash's light on the land is half at this distance, and in the cloud, m. By eye.
const FLASH_LAND_METRES: f32 = 450.0;
const FLASH_CLOUD_METRES: f32 = 1200.0;
const FLASH_AIR_METRES: f32 = 500.0;
// the most of a colour it takes over: of the land, of the cloud and of the air before the eye. By eye.
const FLASH_LAND_MOST: f32 = 0.8;
const FLASH_CLOUD_MOST: f32 = 0.7;
const FLASH_AIR_MOST: f32 = 0.35;
const FLASH_COLOUR: vec3<f32> = vec3<f32>(0.90, 0.92, 1.0);

fn storm_gloom(place: vec2<f32>) -> vec3<f32> {
    if (params.shower.storm.w == 0.0) {
        return vec3<f32>(1.0);
    }
    return mix(vec3<f32>(1.0), params.storm_shade.rgb, storm_dark(place, params.shower.storm));
}

fn flash_falls(distance: f32, half_at: f32) -> f32 {
    let away = distance / half_at;
    return params.flash.w / (1.0 + away * away);
}

// How far a point is from the light: from the channel, which stands over its foot, or from the place in the cloud.
fn flash_distance(point: vec3<f32>) -> f32 {
    let off = point - params.flash.xyz;
    return select(length(off), length(off.xy), params.flash_tint.w > 0.0);
}

// A colour of the land at `point`, as the flash lights it.
fn flash_lit(colour: vec3<f32>, point: vec3<f32>) -> vec3<f32> {
    if (params.flash.w * params.flash_tint.w == 0.0) {
        return colour;
    }
    let day = min(colour / max(params.flash_tint.rgb * storm_gloom(point.xy), vec3<f32>(0.05)), vec3<f32>(1.0));
    return mix(colour, day * FLASH_COLOUR, FLASH_LAND_MOST * flash_falls(flash_distance(point), FLASH_LAND_METRES));
}

// The rain and the haze before `point`, lit through: by a flash near the eye or near what is looked at.
fn flash_in_the_air(colour: vec3<f32>, point: vec3<f32>) -> vec3<f32> {
    if (params.flash.w == 0.0) {
        return colour;
    }
    return mix(colour, FLASH_COLOUR, FLASH_AIR_MOST * flash_falls(flash_distance(point), FLASH_AIR_METRES));
}

// The cloud over `place`, lit from inside.
fn flash_in_the_cloud(colour: vec3<f32>, place: vec2<f32>) -> vec3<f32> {
    if (params.flash.w == 0.0) {
        return colour;
    }
    return mix(colour, FLASH_COLOUR, FLASH_CLOUD_MOST * flash_falls(length(place - params.flash.xy), FLASH_CLOUD_METRES));
}

// The channel itself, drawn over the finished picture where nothing of it is nearer: a bright line of some pixels
// whatever the distance (its light is the eye's, not its width of centimetres), with a glow round it.

// half the width of the line and of its glow, m and in thousandths of the picture's height. By eye.
const BOLT_CORE: vec2<f32> = vec2<f32>(0.25, 1.1);
const BOLT_GLOW: f32 = 6.0;
// so much farther than a thing in daylight it is seen through the air. By eye.
const BOLT_SEEN_FARTHER: f32 = 3.0;

struct BoltOut {
    @builtin(position) clip: vec4<f32>,
    // how far across the line and its glow, -1 to 1; how bright; how far from the eye, m
    @location(0) @interpolate(linear) across: f32,
    @location(1) @interpolate(flat) bright: f32,
    @location(2) @interpolate(linear) depth: f32,
}

// A point of the world in the picture's pixels, and its depth.
fn pixel_of(point: vec3<f32>) -> vec3<f32> {
    let off = point - params.position.xyz;
    let depth = dot(off, params.forward.xyz);
    let right = dot(off, params.right.xyz) / dot(params.right.xyz, params.right.xyz);
    let up = dot(off, params.up.xyz) / dot(params.up.xyz, params.up.xyz);
    return vec3<f32>(params.centre.xy + vec2<f32>(right, -up) / max(depth, 0.01), depth);
}

@vertex
fn vs_bolt(@builtin(vertex_index) index: u32) -> BoltOut {
    var corners = array<vec2<f32>, 6>(vec2<f32>(0.0, -1.0), vec2<f32>(0.0, 1.0), vec2<f32>(1.0, -1.0),
        vec2<f32>(1.0, -1.0), vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 1.0));
    let piece = index / 6u;
    let corner = corners[index % 6u];
    let ends = params.bolt[piece + 1u];
    let from_pixel = pixel_of(params.bolt[piece].xyz);
    let to_pixel = pixel_of(ends.xyz);
    var out: BoltOut;
    out.clip = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    if (ends.w <= 0.0 || from_pixel.z < 1.0 || to_pixel.z < 1.0) {
        return out;
    }
    let along = normalize(to_pixel.xy - from_pixel.xy + vec2<f32>(1.0e-4, 0.0));
    let here = mix(from_pixel, to_pixel, corner.x);
    let core = max(BOLT_CORE.x / (here.z * length(params.right.xyz)), 0.001 * BOLT_CORE.y * params.size.y) * mix(0.6, 1.0, ends.w);
    let wide = BOLT_GLOW * core;
    // (each piece goes on for half its core, so that a bend has no gap)
    let at = here.xy + along * (2.0 * corner.x - 1.0) * 0.5 * core + vec2<f32>(-along.y, along.x) * corner.y * wide;
    out.clip = vec4<f32>(at.x * 2.0 * params.size.z - 1.0, 1.0 - at.y * 2.0 * params.size.w, 0.0, 1.0);
    out.across = corner.y;
    out.depth = here.z;
    // through the haze and the rain of a walk
    var seen = 1.0;
    if (params.haze.w > 0.0) {
        let rain = 0.00025 * pow(max(shower_rain(vec3<f32>(params.position.xy, 0.0), params.shower), 0.0), 0.63);
        seen = exp(-(3.912 / params.haze.w + rain) * here.z / BOLT_SEEN_FARTHER);
    }
    out.bright = params.flash.w * ends.w * seen;
    return out;
}

@fragment
fn fs_bolt(in: BoltOut) -> @location(0) vec4<f32> {
    let at = vec2<i32>(in.clip.xy);
    if (!inside_area_i(at) || depth_at(at) < in.depth) {
        discard;
    }
    let off = abs(in.across) * BOLT_GLOW;
    let core = 1.0 - smoothstep(0.6, 1.4, off);
    let glow = 0.30 * pow(max(1.0 - off / BOLT_GLOW, 0.0), 2.0);
    return vec4<f32>(mix(FLASH_COLOUR, vec3<f32>(1.0, 0.99, 0.97), core), in.bright * max(core, glow));
}

// ---- the clouds ----
//
// The clouds themselves, where they hide nothing that is looked at: in the sky seen walking, and thin over the land
// from high above their base. A cloud is where the field that casts the shadows is over its threshold.

// the edge of a cloud seen is this much softer than its shadow's, and it is whiter than grey this far into it
const CLOUD_SEEN_SOFTER: f32 = 2.0;
const CLOUD_CORE_FROM: f32 = 0.03;
const CLOUD_CORE_FULL: f32 = 0.13;
// how far off a cloud's colour has faded into the sky by 1/e, in metres. By eye.
const CLOUD_SEEN_METRES: f32 = 9000.0;
const CLOUD_WHITE: vec3<f32> = vec3<f32>(0.97, 0.97, 0.955);
// how much darker the cloud over a shower is at its deepest. By eye.
const SHOWER_CLOUD_DARK: f32 = 0.24;

fn clouds_over(colour: vec3<f32>, at: vec2<i32>, z: f32) -> vec3<f32> {
    if (params.clouds.look.w == 0.0) {
        return colour;
    }
    let eye = params.position.xyz;
    let sky = z >= FAR_FROM;
    let way = world_at(at, select(z, 1.0, sky)) - eye;
    let base = params.clouds.field.z;
    let along = (base - eye.z) / way.z;
    // from above the base the land is seen through the clouds; from under it only the sky holds them
    if (!(along > 0.0) || (!sky && along >= 1.0)) {
        return colour;
    }
    let place = eye.xy + way.xy * along;
    let value = cloud_field(place, params.clouds.drift);
    let edge = params.clouds.field.y * CLOUD_SEEN_SOFTER;
    let threshold = cloud_threshold(place, params.clouds);
    let there = smoothstep(threshold - edge, threshold + edge, value);
    // near their height they fade, and thin over the land from above
    // (a low base is still well over a walk: the height they fade over is no more than half of it)
    let nearing = min(300.0, 0.5 * base);
    let from_below = (1.0 - smoothstep(base - nearing, base - nearing / 6.0, eye.z)) * frame_cloud_in_the_sky();
    let over = max(base, CLOUD_KEPT_CLEAR);
    let from_above = smoothstep(over + 50.0, over + 600.0, eye.z) * frame_cloud_over_the_land();
    let opacity = there * max(from_below, from_above) * exp(-length(way) * along / CLOUD_SEEN_METRES);
    let core = smoothstep(threshold + CLOUD_CORE_FROM, threshold + CLOUD_CORE_FULL, value);
    // the cloud of a shower is deep, and dark from under it
    var deep = 1.0;
    if (params.clouds.sun.w > 0.0) {
        deep = 1.0 - SHOWER_CLOUD_DARK * params.clouds.sun.w * smoothstep(CELL_EDGE - CELL_CLOUD.y, CELL_EDGE + CELL_CLOUD.y, cell_depth(place, params.clouds.drift));
    }
    let shown = mix(CLOUD_WHITE, CLOUD_GREY, core) * params.clouds.look.rgb * deep * storm_gloom(place);
    return mix(colour, flash_in_the_cloud(shown, place), opacity);
}

// ---- showers from outside ----
//
// A shower seen from outside is a grey veil from its cloud to the ground, slanted with the wind: along the way from
// the eye the rain takes 0.25 R^0.63 of the light a kilometre (Atlas 1953, as `rain::visibility_metres`). It is soft
// for hundreds of metres on end, so the rain is added up at the corners of a grid over the frame, at eight
// distances, and mixed between them: a pixel reads no rain at all, but one place of a picture (`veil_map`).

const VEIL_SAMPLES: i32 = 3;
// how far a veil is looked for from under the clouds, m
const VEIL_FAR: f32 = 4500.0;
// and from where on it is less and less seen, its cloud being too low and too far to be drawn. By eye.
const VEIL_FADES: f32 = 1500.0;

// how much darker a veil is where no light comes through it, and less so from above. By eye.
const VEIL_HEART_DARK: f32 = 0.24;

// From where along `way` the rain is added up, m, and over how much further. From under the clouds that is the same
// for every way, through the ground too: a stretch that ended at the ground would jump at the horizon, and the corners
// of the grid with it.
fn rain_span(way: vec3<f32>) -> vec2<f32> {
    let over = params.position.z - params.shower.rain.w;
    if (over <= 0.0) {
        return vec2<f32>(0.0, VEIL_FAR);
    }
    if (way.z > -1.0e-3) {
        return vec2<f32>(1.0e6, 1.0);
    }
    return vec2<f32>(over, params.shower.rain.w) / -way.z;
}

// Where of its stretch the eighths are: from under the clouds closer together near the eye.
fn veil_eased(share: f32) -> f32 {
    return select(share, share * share, params.position.z <= params.shower.rain.w);
}

// The eighth that a share of the stretch is in, and how far in it.
fn veil_along(share: f32) -> f32 {
    let first = floor(min(8.0 * select(share, sqrt(share), params.position.z <= params.shower.rain.w), 7.0));
    let start = veil_eased(first / 8.0);
    return first + clamp((share - start) / (veil_eased((first + 1.0) / 8.0) - start), 0.0, 1.0);
}

@compute @workgroup_size(8, 8)
fn make_veils(@builtin(global_invocation_id) id: vec3<u32>) {
    if (any(id.xy >= VEIL_CORNERS.xy)) {
        return;
    }
    let share = vec2<f32>(id.xy) / vec2<f32>(VEIL_CORNERS.xy - 1u);
    let off = share * params.size.xy - params.centre.xy;
    let way = normalize(params.forward.xyz + params.right.xyz * off.x - params.up.xyz * off.y);
    let span = rain_span(way);
    var sum = 0.0;
    textureStore(veil_made, vec3<u32>(id.xy, 0u), vec4<f32>(0.0));
    for (var eighth = 0; eighth < 8; eighth += 1) {
        let start = span.y * veil_eased(f32(eighth) / 8.0);
        let stretch = (span.y * veil_eased(f32(eighth + 1) / 8.0) - start) / f32(VEIL_SAMPLES);
        for (var sample = 0; sample < VEIL_SAMPLES && span.x < VEIL_FAR; sample += 1) {
            let along = span.x + start + (f32(sample) + 0.5) * stretch;
            let point = params.position.xyz + way * along;
            // (its cloud's base is no plane)
            let under = clamp((params.shower.rain.w - point.z) / 400.0 + 0.5, 0.0, 1.0);
            if (under > 0.0 && along < VEIL_FAR) {
                let rain = shower_rain(vec3<f32>(point.xy, max(point.z, 0.0)), params.shower);
                sum += under * (1.0 - smoothstep(VEIL_FADES, VEIL_FAR, along)) * stretch * 0.00025 * pow(max(rain, 0.0), 0.63);
            }
        }
        textureStore(veil_made, vec3<u32>(id.xy, u32(eighth) + 1u), vec4<f32>(sum));
    }
}

// A colour behind the `share` of the `veil` before it.
fn veiled(colour: vec3<f32>, veil: vec4<f32>, share: f32) -> vec3<f32> {
    return mix(colour, veil.rgb, params.veil.w * (1.0 - exp(-veil.w * share)));
}

// The rain before what a pixel shows at a depth of `z`: its colour, and its optical depth.
fn veil_before(at: vec2<i32>, z: f32) -> vec4<f32> {
    let sky = z >= FAR_FROM;
    let way = world_at(at, select(z, 1.0, sky)) - params.position.xyz;
    let distance = length(way);
    let span = rain_span(way / distance);
    var along = 8.0;
    if (!sky) {
        along = veil_along(clamp((distance - span.x) / span.y, 0.0, 1.0));
    }
    // the grid's corners are its texels' middles
    let corners = vec3<f32>(VEIL_CORNERS);
    let place = vec3<f32>((vec2<f32>(at) + 0.5) * params.size.zw * (corners.xy - 1.0), along) + 0.5;
    let rain = textureSampleLevel(veil_map, cloud_sampler, place / corners, 0.0).x;
    if (rain <= 0.0) {
        return vec4<f32>(0.0);
    }
    // little light comes through the heart of a shower: pale at its edge, it is darker the more rain one looks through
    let light = 1.0 - VEIL_HEART_DARK * params.veil.w * params.veil.w * (1.0 - exp(-0.4 * rain));
    let end = params.position.xyz + way / distance * min(distance, 0.5 * VEIL_FAR);
    // (seen from above a thunderstorm's rain is lit from above too: paler than the land it falls on)
    let gloom = mix(vec3<f32>(1.0), storm_gloom(end.xy), select(0.3, 1.0, params.position.z <= params.shower.rain.w));
    return vec4<f32>(flash_in_the_air(params.veil.rgb * light * gloom, end), rain);
}

// ---- the streaks of rain, with a fog or a haze to see them through ----
//
// Drawn over the finished frame (`falling.wgsl`; without such air `rain.wgsl` draws them in the map's own), since a
// streak is nearer than what it is seen against and keeps more of its colour: drawn before the air was, it faded as
// what was behind it did, and a drop two metres off was lost against a wood that is.

struct StreakInTheAir {
    @builtin(position) clip: vec4<f32>,
    @location(0) place: vec2<f32>,
    @location(1) seen: f32,
    // its depth along the way the camera looks, and its colour through the air before it
    @location(2) depth: f32,
    @location(3) colour: vec3<f32>,
    // the same beside the map
    @location(4) on_paper: vec3<f32>,
}

// The colour of a drop at `point` in the light that `gloom` leaves, through the air before it.
fn rain_through_the_air(point: vec3<f32>, gloom: vec3<f32>) -> vec3<f32> {
    let eye = params.position.xyz;
    let way = normalize(point - eye);
    let lit = flash_lit(RAIN_COLOUR * params.dew_tint.rgb * gloom, point);
    let depths = fog_depth_to(eye, point, fog_ground(point.xy));
    let colour = mix(fog_colour(way), lit, exp(-(depths.x + depths.y)));
    if (!uneven(params.shower) || params.fog.towards.w > 0.5) {
        return colour;
    }
    // and behind the rain between it and the eye (`make_veils`, in one step: the veil's own picture is not to be read
    // here), of which a walk has none worth the name before a drop 18 m off
    let rain = shower_rain(vec3<f32>(point.xy, 0.5 * params.shower.rain.w), params.shower);
    let through = 0.00025 * pow(max(rain, 0.0), 0.63) * max(params.shower.rain.w - point.z, 0.0) / max(-way.z, 0.1);
    return mix(colour, params.veil.rgb * gloom, params.veil.w * (1.0 - exp(-through)));
}

@vertex
fn vs_rain(@builtin(vertex_index) index: u32, @builtin(instance_index) instance: u32) -> StreakInTheAir {
    let eye = params.position.xyz;
    var falls: Falling;
    falls.eye = eye;
    falls.forward = params.forward.xyz;
    falls.right = normalize(params.right.xyz);
    falls.up = normalize(params.up.xyz);
    falls.pixel = length(params.right.xyz);
    falls.walking = params.fog.towards.w > 0.5;
    falls.time = params.seconds.x;
    falls.wind = params.wind.yz * params.wind.x;
    falls.rain = max(params.seconds.z, STORM_RAIN * params.shower.storm.w);
    falls.shower = params.shower;
    let corner = streak_corner(index, instance, falls);
    var streak: StreakInTheAir;
    if (corner.seen <= 0.0) {
        streak.clip = vec4<f32>(0.0, 0.0, 0.0, 1.0);
        return streak;
    }
    streak.clip = clip_of(corner.point);
    streak.place = corner.place;
    streak.seen = corner.seen;
    streak.depth = dot(corner.point - eye, params.forward.xyz);
    // in the light of the hour, of the storm over it and of its flash, as the land under it is; the paper round the
    // map is under no storm
    let gloom = storm_gloom(corner.point.xy);
    streak.colour = rain_through_the_air(corner.point, gloom);
    streak.on_paper = streak.colour;
    if (!falls.walking && params.shower.storm.w > 0.0) {
        streak.on_paper = rain_through_the_air(corner.point, vec3<f32>(1.0));
    }
    return streak;
}

@fragment
fn fs_rain(streak: StreakInTheAir) -> @location(0) vec4<f32> {
    let at = vec2<i32>(streak.clip.xy);
    var shown = 0.0;
    var colour = streak.colour;
    if (params.fog.towards.w > 0.5) {
        // the plants are in the samples' depth (`air_depth`); one of them will do, a streak being faint and soft
        shown = select(0.0, 1.0, textureLoad(depth_samples, at, 0) * streak.depth < params.position.w);
    } else {
        let behind = depth_at(at);
        shown = select(0.0, 1.0, streak.depth < behind);
        if (behind >= FAR_FROM) {
            colour = streak.on_paper;
        }
    }
    if (shown == 0.0 || !inside_area_i(at)) {
        discard;
    }
    return vec4<f32>(colour, shown * streak.seen * streak_soft(streak.place));
}

// ---- under a crown ----
//
// The leaves take the first of a shower and the ground under them stays dry (`GroundWater::after`); then they drip:
// fewer and larger drops than the rain's. The ground's shader does not know what stands over it, so what it made wet
// is made dry again here, where the trees' mask says so.

const DRIP_CELL: f32 = 0.21;
const DRIP_LIFE: f32 = 0.45;
const DRIP_RADIUS: vec2<f32> = vec2<f32>(0.008, 0.045);
// drips on a square metre in a second when a crown drips all it can. By eye.
const DRIPS: f32 = 9.0;

fn under_a_crown(colour: vec3<f32>, point: vec3<f32>, pixel: f32) -> vec3<f32> {
    let held = ground_water(point.xy, params.shower);
    let wet = min(held.w / WET_UNDER, 1.0);
    var result = wet_look_here(wet_undone(colour, held.x), wet);
    let drips = (held.w - WET_UNDER) / (1.0 - WET_UNDER);
    let seen = 1.0 - smoothstep(0.012, 0.035, pixel);
    if (drips > 0.0 && seen > 0.0) {
        let turned = vec2<f32>(0.86 * point.x + 0.51 * point.y, 0.86 * point.y - 0.51 * point.x);
        let cell = vec2<i32>(floor(turned / DRIP_CELL));
        let turn = params.seconds.x / DRIP_LIFE + cloud_hash(cell, 4301u);
        let cycle = u32(floor(turn) % 997.0);
        if (cloud_hash(cell, 4311u + 8u * cycle) < drips * DRIPS * DRIP_LIFE * DRIP_CELL * DRIP_CELL) {
            let age = fract(turn);
            let at = vec2<f32>(cloud_hash(cell, 4321u + 8u * cycle), cloud_hash(cell, 4331u + 8u * cycle));
            let centre = (vec2<f32>(cell) + 0.25 + 0.5 * at) * DRIP_CELL;
            let width = max(0.007, 0.5 * pixel);
            let off = abs(length(turned - centre) - mix(DRIP_RADIUS.x, DRIP_RADIUS.y, sqrt(age)));
            // (broken up, as `splashes` are: a whole ring is one on water)
            let round = atan2(turned.y - centre.y, turned.x - centre.x);
            let torn = smoothstep(-0.6, 0.5, sin(2.0 * round + 6.2831853 * at.x) + sin(3.0 * round + 6.2831853 * at.y));
            result += 0.20 * torn * seen * (1.0 - age) * (1.0 - smoothstep(0.5 * width, 1.5 * width, off)) * min(0.014 / width, 1.0);
        }
    }
    return result;
}

// The debug views of the rain and of the water on the ground (`DebugView::Rain`, `DebugView::Puddles`), the land grey
// under them.
fn shower_debug(colour: vec3<f32>, point: vec3<f32>) -> vec3<f32> {
    let grey = vec3<f32>(dot(colour, vec3<f32>(0.299, 0.587, 0.114)) * 0.6);
    if (params.ao.y < 5.5) {
        var rain = params.shower.rain.x;
        if (uneven(params.shower)) {
            rain = shower_rain(point, params.shower);
        }
        let outflow = length(shower_outflow(point.xy, params.shower));
        // a doubling is a step: 0.5 mm an hour dark blue, 4 green, 32 yellow
        let step = clamp(log2(max(rain, 0.01) / 0.5) / 6.0, 0.0, 1.0);
        let told = mix(mix(vec3<f32>(0.1, 0.2, 0.7), vec3<f32>(0.1, 0.7, 0.3), min(2.0 * step, 1.0)), vec3<f32>(1.0, 0.9, 0.2), max(2.0 * step - 1.0, 0.0));
        let shown = mix(grey, told, 0.7 * smoothstep(0.02, 0.2, rain));
        return shown + vec3<f32>(0.5, 0.0, 0.1) * outflow / 3.0;
    }
    if (params.shower.ground.z == 0.0) {
        return grey;
    }
    let held = ground_water(point.xy, params.shower);
    // wet is blue, water standing in the open green, and where it is trodden red
    return mix(grey, grey * 0.5 + vec3<f32>(0.8 * held.z, 0.7 * held.y, 0.7 * held.x), max(max(held.x, held.y), held.z) * 0.8);
}

// ---- depth of field ----

// The circle of confusion at a depth, in pixels, signed: negative in front of the focus, positive behind it. From the
// thin lens, a blur grows with |z - focus| / z (bounded by 1 far away and growing close up), is nothing in a sharp zone
// round the focus (`band`) and has its full width from `full_at` on, a smooth step between.
fn circle_at(z: f32) -> f32 {
    let focus = params.dof.x;
    var gap = 1.0;
    if (z < FAR_FROM) {
        gap = min(abs(z - focus) / z, 1.0);
    }
    let amount = smoothstep(params.dof.z, max(params.dof.w, params.dof.z + 0.001), gap);
    return sign(z - focus) * amount * params.dof.y;
}

@fragment
fn fs_blur(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let at = vec2<i32>(frag.xy);
    let base = textureLoad(colour_map, at, 0);
    if (!inside_area_i(at)) {
        return base;
    }
    let z = depth_at(at);
    let circle = circle_at(z);
    if (params.ao.y > 0.5 && params.ao.y < 1.5) {
        let full = max(params.ao.z, 0.001);
        let amount = clamp(abs(circle) / full, 0.0, 1.0);
        let in_front = vec3<f32>(1.0, 0.55, 0.1);
        let behind = vec3<f32>(0.1, 0.5, 1.0);
        return vec4<f32>(vec3<f32>(0.08) + amount * select(behind, in_front, circle < 0.0), 1.0);
    }
    let radius = abs(circle);
    if (radius < 0.5) {
        return base;
    }
    let keep = frame_dof_keep_edges();
    var sum = base.rgb;
    var weights = 1.0;
    for (var tap = 0; tap < BLUR_TAPS; tap = tap + 1) {
        let spread = radius * sqrt((f32(tap) + 0.5) / f32(BLUR_TAPS));
        let angle = f32(tap) * GOLDEN_ANGLE;
        let sample_at = at + vec2<i32>(round(vec2<f32>(cos(angle), sin(angle)) * spread));
        if (!inside_area_i(sample_at)) {
            continue;
        }
        let sample_z = depth_at(sample_at);
        // what is nearer and sharper than this pixel must not spread into it: a sample in front of the pixel counts
        // as much as it is itself blurred, in proportion to this pixel's blur
        var weight = 1.0;
        if (sample_z < z * 0.995) {
            weight = mix(1.0, clamp(abs(circle_at(sample_z)) / radius, 0.0, 1.0), keep);
        }
        sum = sum + textureLoad(colour_map, sample_at, 0).rgb * weight;
        weights = weights + weight;
    }
    return vec4<f32>(sum / weights, base.a);
}
