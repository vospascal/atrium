// Morning dew, drawn by the pass over the frame (`passes.wgsl`): the pass is where what is seen, the ground's and
// the trees' shadows by the sun and the point each pixel shows are known together. Where dew lies is told by the
// colour the pixel has: it is grass and low plants that are green or olive, and not sand, paths, soil, rock or water.
// How much there is comes from the weather (`weather/dew.rs`): the dew of ground in the sun (`air.dew`) and of
// ground in shadow (`dew.x`), so the sun takes it off the open ground first. Not under or on a crown: the mask of
// the shadows says where the sky is hidden.
//
// The noise is in world metres, so it holds as the camera moves.

// a glint in one cell of a lattice this many metres across, on this share of the cells at most
const DEW_GLINT_CELL: f32 = 0.08;
const DEW_GLINT_SHARE: f32 = 0.5;
// how sharp the glints' two lobes are, towards the sun's light thrown on and thrown back, and the sun's height, as a
// sine, under which they are at their strongest and over which they are gone
const DEW_LOBE: f32 = 10.0;
const DEW_GLINT_LOW: f32 = 0.17;
const DEW_GLINT_HIGH: f32 = 0.62;
// a pixel shows the tip of a blade when it stands this far out, in light, from what is left and right of it, and the
// pixel over it less than half as far
const DEW_TIP_CONTRAST: f32 = 0.035;
// the dew lies a little uneven: patches this many metres across
const DEW_PATCH: f32 = 0.7;
const DEW_PATCH_SHARE: f32 = 0.45;
// the sun's height, as a sine, from which it throws no glow back round the walker's shadow
const DEW_GLOW_HIGH: f32 = 0.55;
// how far out the glow is drawn, as the square of its own sizes: beyond it is under a thousandth of its middle
const DEW_GLOW_ENDS: f32 = 7.0;

// The rule of `detail_seen` in `shader.wgsl`, with its two numbers from this pass's uniform.
fn dew_detail_seen(metres: f32, footprint: f32) -> f32 {
    return 1.0 - smoothstep(metres * params.dew.y, metres * params.dew.z, footprint);
}

// The chance of a cell of the glints' lattice, 0 to 1, and what two more are worked out from (`dew_more_chances`), which
// most cells are never asked: Jarzynski and Olano's pcg3d (2020).
fn dew_hash(cell: vec2<i32>) -> vec3<u32> {
    var value = vec3<u32>(bitcast<vec2<u32>>(cell) * 1664525u + 1013904223u, 1015568748u);
    value.x += value.y * value.z;
    value.y += value.z * value.x;
    value.z += value.x * value.y;
    value ^= value >> vec3<u32>(16u);
    value.x += value.y * value.z;
    return value;
}

fn dew_chance(value: u32) -> f32 {
    return f32(value >> 8u) / 16777216.0;
}

fn dew_more_chances(hash: vec3<u32>) -> vec2<f32> {
    let second = hash.y + hash.z * hash.x;
    return vec2<f32>(dew_chance(second), dew_chance(hash.z + hash.x * second));
}

// Smooth noise, 0 to 1, in cells of one: the clouds' broad noise read again (64 cells to its map), as one read of a
// texture is cheaper than four hashes.
fn dew_noise(at: vec2<f32>) -> f32 {
    return textureSampleLevel(cloud_map, cloud_sampler, at / 64.0, 0.0).x;
}

// How much of a pixel is grass or a low plant, by its colour in the drawing's own light (the hour's tint taken out):
// green or olive, of a middling brightness. Sand and paths are too light and too red, soil too red, rock and water
// too blue.
fn dew_grass(colour: vec3<f32>) -> f32 {
    let own = colour / max(params.dew_tint.rgb, vec3<f32>(0.05));
    let light = dot(own, vec3<f32>(0.299, 0.587, 0.114));
    return smoothstep(0.89, 0.95, own.g / max(own.r, 0.001))
        * smoothstep(1.2, 1.35, own.g / max(own.b, 0.001))
        * (1.0 - smoothstep(0.66, 0.74, light))
        * smoothstep(0.12, 0.22, own.g);
}

// What a pixel shows of the dew: how much of a sheen (0 to 1), and the dew in mm.
struct Dew {
    amount: f32,
    cover: f32,
}

fn dew_at(colour: vec3<f32>, point: vec3<f32>, footprint: f32, hidden: f32) -> Dew {
    let grass = dew_grass(colour) * (1.0 - hidden);
    if (grass <= 0.0) {
        return Dew(0.0, 0.0);
    }
    // how long the crowns have kept the sun off the place (`dew_shade.rs`), none off its map
    var shade = 0.0;
    if (params.dew_map.z > 0.0) {
        let at = vec2<f32>(point.x - params.dew_map.x, params.dew_map.y - point.y) * params.dew_map.zw;
        if (all(at == clamp(at, vec2<f32>(0.0), vec2<f32>(1.0)))) {
            shade = textureSampleLevel(dew_shade_map, cloud_sampler, at, 0.0).x;
        }
    }
    var amount = mix(params.air.dew, params.dew.x, shade);
    let seen = dew_detail_seen(DEW_PATCH, footprint);
    if (seen > 0.0) {
        amount *= 1.0 + DEW_PATCH_SHARE * (dew_noise(point.xy / DEW_PATCH) - 0.5) * 2.0 * seen;
    }
    return Dew(amount * grass, (1.0 - exp(-amount / frame_dew_seen_mm())) * grass);
}

// Oklab (Ottosson 2020) from and to the frame's colours, whose curve is near enough a power of 2.2.
fn dew_oklab(colour: vec3<f32>) -> vec3<f32> {
    let linear = pow(max(colour, vec3<f32>(0.0)), vec3<f32>(2.2));
    let cones = pow(
        mat3x3<f32>(
            vec3<f32>(0.4122215, 0.2119035, 0.0883025),
            vec3<f32>(0.5363325, 0.6806995, 0.2817188),
            vec3<f32>(0.0514460, 0.1073970, 0.6299787),
        ) * linear,
        vec3<f32>(1.0 / 3.0),
    );
    return mat3x3<f32>(
        vec3<f32>(0.2104543, 1.9779985, 0.0259040),
        vec3<f32>(0.7936178, -2.4285922, 0.7827718),
        vec3<f32>(-0.0040720, 0.4505937, -0.8086758),
    ) * cones;
}

fn dew_from_oklab(colour: vec3<f32>) -> vec3<f32> {
    let cones = mat3x3<f32>(
        vec3<f32>(1.0, 1.0, 1.0),
        vec3<f32>(0.3963378, -0.1055613, -0.0894842),
        vec3<f32>(0.2158038, -0.0638542, -1.2914855),
    ) * colour;
    let linear = mat3x3<f32>(
        vec3<f32>(4.0767417, -1.2684380, -0.0041961),
        vec3<f32>(-3.3077116, 2.6097574, -0.7034186),
        vec3<f32>(0.2309699, -0.3413194, 1.7076148),
    ) * (cones * cones * cones);
    return pow(max(linear, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
}

// The colour with the sheen of the dew on it: the grass's own, a little paler and less green. Its hue stays on the
// same side (never toward blue) and each pixel keeps its place among its neighbours, so the ground's patches and the
// tufts stay to be seen.
fn dew_sheen(colour: vec3<f32>, dew: Dew) -> vec3<f32> {
    if (dew.cover <= 0.0) {
        return colour;
    }
    let own = dew_oklab(colour);
    let green = 1.0 - frame_dew_less_green() * dew.cover;
    let grey = 1.0 - frame_dew_greyer() * dew.cover;
    return dew_from_oklab(vec3<f32>(own.x * (1.0 + frame_dew_lighten() * dew.cover), own.y * green, own.z * grey));
}

// How far the pixel at `at` stands out, in light, from the pixels two to the left and right of it.
fn dew_stands_out(at: vec2<i32>) -> f32 {
    let out = textureLoad(colour_map, at, 0).rgb
        - 0.5 * (textureLoad(colour_map, at - vec2<i32>(2, 0), 0).rgb + textureLoad(colour_map, at + vec2<i32>(2, 0), 0).rgb);
    return abs(dot(out, vec3<f32>(0.299, 0.587, 0.114)));
}

// Whether the pixel at `at` shows the tip of a blade or a tuft, or, where it is `tall`, the pixel under one. The plants
// are drawn after the depth the passes read is taken, so they are told from the ground by the picture: a thin thing that
// ends here.
fn dew_tip(at: vec2<i32>, tall: bool) -> bool {
    let here = dew_stands_out(at);
    let over = dew_stands_out(at - vec2<i32>(0, 1));
    if (here > DEW_TIP_CONTRAST && over < 0.5 * here) {
        return true;
    }
    return tall && over > DEW_TIP_CONTRAST && dew_stands_out(at - vec2<i32>(0, 2)) < 0.5 * over;
}

// The light the drops send to the eye from the sun: glints, and, walking, the pale patch round the point opposite
// the sun. `point` is what the pixel shows, `ray` the way to it from the eye and `footprint` how many metres a pixel
// is across the ground there, the larger way.
fn dew_light(at: vec2<i32>, point: vec3<f32>, ray: vec3<f32>, footprint: f32, dew: Dew) -> vec3<f32> {
    let sun = params.dew_sun.xyz;
    if (dew.cover <= 0.0 || sun.z <= 0.0) {
        return vec3<f32>(0.0);
    }
    // towards the sun the drops throw its light on (the ground mirrors the ray up to it); away from it they send it
    // back
    let onwards = max(dot(vec3<f32>(ray.xy, -ray.z), sun), 0.0);
    let back = max(dot(-ray, sun), 0.0);
    let warm = params.dew_tint.rgb / max(params.dew_tint.g, 0.05);
    var light = vec3<f32>(0.0);
    if (params.dew.w > 0.5) {
        // (the square of a small angle is twice what its cosine is short of one; far out the glow is less than a
        // colour's step, and the clouds need not be asked whether the sun is there)
        let size = radians(frame_dew_glow_degrees());
        let off = 2.0 * (1.0 - back) / (size * size);
        if (off < DEW_GLOW_ENDS) {
            let low = 1.0 - smoothstep(0.5 * DEW_GLOW_HIGH, DEW_GLOW_HIGH, sun.z);
            light += vec3<f32>(frame_dew_glow() * exp(-off) * low * dew.cover);
        }
    }
    let seen = dew_detail_seen(DEW_GLINT_CELL, footprint);
    let low = 1.0 - smoothstep(DEW_GLINT_LOW, DEW_GLINT_HIGH, sun.z);
    // (away from both lobes, and with no glint to be seen, no tip is looked for)
    let most = DEW_GLINT_SHARE * pow(max(onwards, back), DEW_LOBE) * low * dew.cover;
    if (seen <= 0.0 || most < 0.002) {
        return light;
    }
    // a drop of a cell of the world, on whatever tip shows there
    let cell = vec2<i32>(floor(point.xy / DEW_GLINT_CELL) + floor(point.z / DEW_GLINT_CELL) * 7919.0);
    let hash = dew_hash(cell);
    if (dew_chance(hash.x) >= most) {
        return light;
    }
    // most drops catch faintly, a few full; a few are two pixels tall
    let chances = dew_more_chances(hash);
    let bright = 0.12 + 0.88 * pow(chances.x, 4.0);
    if (!dew_tip(at, chances.y > 0.9)) {
        return light;
    }
    let low_warm = mix(vec3<f32>(1.0), vec3<f32>(1.0, 0.84, 0.56), low);
    return light + warm * low_warm * (frame_dew_glint() * bright * seen);
}

// The dew as a false colour, for `--debug dew`: the drawing grey, and on it blue to white for 0 to 0.2 mm.
fn dew_debug(colour: vec3<f32>, dew: Dew) -> vec3<f32> {
    let grey = vec3<f32>(dot(colour, vec3<f32>(0.299, 0.587, 0.114)) * 0.6);
    let share = clamp(dew.amount / 0.2, 0.0, 1.0);
    let shown = mix(vec3<f32>(0.05, 0.15, 0.55), vec3<f32>(0.85, 0.97, 1.0), share);
    return select(grey, shown, dew.amount > 0.002);
}
