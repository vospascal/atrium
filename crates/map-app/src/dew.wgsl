// Morning dew, drawn by the pass over the frame (`passes.wgsl`): the pass is where what is seen, the ground's and
// the trees' shadows by the sun and the point each pixel shows are known together. Where dew lies is told by the
// colour the pixel has: it is grass and low plants that are green or olive, and not sand, paths, soil, rock or water.
// How much there is comes from the weather (`weather/dew.rs`): the dew of ground in the sun (`air.dew`) and of
// ground in shadow (`dew.x`), so the sun takes it off the open ground first. Not under or on a crown: the mask of
// the shadows says where the sky is hidden.
//
// The noise is in world metres, so it holds as the camera moves.

// a glint in one cell of a lattice this many metres across, this share of the cells at most, and its own size, in
// metres (a drop is a few millimetres: drawn no smaller than most of a pixel, or it flickers)
const DEW_GLINT_CELL: f32 = 0.12;
const DEW_GLINT_SHARE: f32 = 0.32;
const DEW_GLINT_RADIUS: f32 = 0.006;
// how sharp the glints' two lobes are, towards the sun's light thrown on and thrown back, and the sun's height, as a
// sine, under which they are at their strongest and over which they are gone
const DEW_LOBE: f32 = 7.0;
const DEW_GLINT_LOW: f32 = 0.17;
const DEW_GLINT_HIGH: f32 = 0.62;
// the dew lies a little uneven: patches this many metres across
const DEW_PATCH: f32 = 0.7;
const DEW_PATCH_SHARE: f32 = 0.45;
// the sun's height, as a sine, from which it throws no glow back round the walker's shadow
const DEW_GLOW_HIGH: f32 = 0.55;

// The rule of `detail_seen` in `shader.wgsl`, with its two numbers from this pass's uniform.
fn dew_detail_seen(metres: f32, footprint: f32) -> f32 {
    return 1.0 - smoothstep(metres * params.dew.y, metres * params.dew.z, footprint);
}

fn dew_hash(cell: vec2<i32>, salt: u32) -> vec3<f32> {
    var value = bitcast<vec3<u32>>(vec3<i32>(cell.x, cell.y, i32(salt))) * 1664525u + 1013904223u;
    value.x += value.y * value.z;
    value.y += value.z * value.x;
    value.z += value.x * value.y;
    value ^= value >> vec3<u32>(16u);
    value.x += value.y * value.z;
    value.y += value.z * value.x;
    value.z += value.x * value.y;
    return vec3<f32>(value >> vec3<u32>(8u)) / 16777216.0;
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

fn dew_at(colour: vec3<f32>, point: vec3<f32>, footprint: f32, shadowed: f32, hidden: f32) -> Dew {
    let grass = dew_grass(colour) * (1.0 - hidden);
    if (grass <= 0.0) {
        return Dew(0.0, 0.0);
    }
    var amount = mix(params.air.dew, params.dew.x, shadowed);
    let seen = dew_detail_seen(DEW_PATCH, footprint);
    if (seen > 0.0) {
        amount *= 1.0 + DEW_PATCH_SHARE * (dew_noise(point.xy / DEW_PATCH) - 0.5) * 2.0 * seen;
    }
    return Dew(amount * grass, (1.0 - exp(-amount / frame_dew_seen_mm())) * grass);
}

// The colour with the sheen of the dew on it: greyer and paler, and as much light or dark as it was, so the tufts
// and the ground's patches stay to be seen.
fn dew_sheen(colour: vec3<f32>, dew: Dew) -> vec3<f32> {
    let weights = vec3<f32>(0.299, 0.587, 0.114);
    let silver = frame_dew_silver();
    let light = dot(colour, weights) * (1.0 + frame_dew_lighten());
    let grey = silver / max(dot(silver, weights), 0.01) * light;
    return mix(colour, grey, frame_dew_sheen() * dew.cover);
}

// The light the drops send to the eye from the sun: glints, and, walking, the pale patch round the point opposite
// the sun. `point` is what the pixel shows and `pixel` how many metres a pixel is across at its distance.
fn dew_light(point: vec3<f32>, pixel: f32, dew: Dew) -> vec3<f32> {
    let sun = params.dew_sun.xyz;
    if (dew.cover <= 0.0 || sun.z <= 0.0) {
        return vec3<f32>(0.0);
    }
    let ray = normalize(point - params.position.xyz);
    // towards the sun the drops throw its light on (the ground mirrors the ray up to it); away from it they send it
    // back
    let onwards = max(dot(vec3<f32>(ray.xy, -ray.z), sun), 0.0);
    let back = max(dot(-ray, sun), 0.0);
    let warm = params.dew_tint.rgb / max(params.dew_tint.g, 0.05);
    var light = vec3<f32>(0.0);
    if (params.dew.w > 0.5) {
        let off = acos(clamp(dot(ray, -sun), -1.0, 1.0)) / radians(frame_dew_glow_degrees());
        let low = 1.0 - smoothstep(0.5 * DEW_GLOW_HIGH, DEW_GLOW_HIGH, sun.z);
        light += vec3<f32>(frame_dew_glow() * exp(-off * off) * low * dew.cover);
    }
    // the metres a pixel is across the ground, the larger way
    let footprint = pixel / max(abs(ray.z), 0.15);
    let seen = dew_detail_seen(DEW_GLINT_CELL, footprint);
    let low = 1.0 - smoothstep(DEW_GLINT_LOW, DEW_GLINT_HIGH, sun.z);
    // (away from both lobes, and with no cell's glint to be seen, the cell is not looked up)
    let most = DEW_GLINT_SHARE * pow(max(onwards, back), DEW_LOBE) * low * dew.cover;
    if (seen <= 0.0 || most < 0.002) {
        return light;
    }
    let cell = vec2<i32>(floor(point.xy / DEW_GLINT_CELL));
    let chance = dew_hash(cell, 1u);
    if (chance.x >= most) {
        return light;
    }
    let place = (vec2<f32>(cell) + 0.2 + 0.6 * chance.yz) * DEW_GLINT_CELL;
    // round on the screen however flat the eye looks at the ground: the way along the ray counts as short as it is
    // seen
    let radius = max(DEW_GLINT_RADIUS, 0.7 * pixel);
    let way = ray.xy / max(length(ray.xy), 0.001);
    let off_place = point.xy - place;
    let seen_off = vec2<f32>(dot(off_place, way) * max(abs(ray.z), 0.15), dot(off_place, vec2<f32>(-way.y, way.x)));
    let dot_of = 1.0 - smoothstep(0.6 * radius, 1.2 * radius, length(seen_off));
    // a dot drawn wider than a drop is, so that one pixel holds it, is fainter for it
    let strength = frame_dew_glint() * min(2.5 * DEW_GLINT_RADIUS / radius, 1.0) * seen;
    return light + warm * (dot_of * strength);
}

// The dew as a false colour, for `--debug dew`: the drawing grey, and on it blue to white for 0 to 0.2 mm.
fn dew_debug(colour: vec3<f32>, dew: Dew) -> vec3<f32> {
    let grey = vec3<f32>(dot(colour, vec3<f32>(0.299, 0.587, 0.114)) * 0.6);
    let share = clamp(dew.amount / 0.2, 0.0, 1.0);
    let shown = mix(vec3<f32>(0.05, 0.15, 0.55), vec3<f32>(0.85, 0.97, 1.0), share);
    return select(grey, shown, dew.amount > 0.002);
}
