// What rain leaves on the ground, where each place has its own water (`wet_ground.rs`): puddles in the hollows of flat
// ground, and the splashes of the drops on what is bare. Part of the ground's shader. The figures are in the README,
// "Showers and wet ground". Nothing is drawn, and nothing asked, where the ground is dry and it does not rain.

// The hollows, in metres across: of a field, and of a rut, a hoof-trodden gateway or a path; each with a finer one that
// gives a puddle its bays.
const HOLLOW_OPEN: f32 = 2.3;
const HOLLOW_TRODDEN: f32 = 0.85;
const HOLLOW_FINER: f32 = 0.31;
const HOLLOW_FINER_SHARE: f32 = 0.24;
// The hollows' depths lie about the middle by this much, so that the share under water is the share asked for.
const HOLLOW_SPREAD: f32 = 0.165;
// How far in from its edge a puddle is all water, and out from it a wet rim goes, in the hollows' depth.
const PUDDLE_EDGE: f32 = 0.05;
const PUDDLE_RIM: f32 = 0.035;
const PUDDLE_RIM_DARK: f32 = 0.89;
// The sky in a puddle, under a clear and a grey one, and how much of the ground it leaves to be seen. By eye.
const PUDDLE_CLEAR: vec3<f32> = vec3<f32>(0.73, 0.78, 0.79);
const PUDDLE_GREY: vec3<f32> = vec3<f32>(0.72, 0.74, 0.74);
const PUDDLE_COVERS: f32 = 0.80;
// in a field the grass stands in it. By eye.
const PUDDLE_COVERS_GRASS: f32 = 0.55;

// How deep the water of a hollow is, under 0 outside it, for `share` of the ground under water; where it is no higher
// than `-dry` or no lower than `full` it may be told as any depth past that, for no more is asked there.
fn puddle_depth(world: vec2<f32>, across: f32, share: f32, salt: u32, dry: f32, full: f32) -> f32 {
    // the depth that `share` of a bell curve lies over (Tocher's logistic for it)
    let over = 0.5513 * log((1.0 - share) / share);
    let level = 0.5 + HOLLOW_SPREAD * over;
    let broad = (1.0 - HOLLOW_FINER_SHARE) * pasture_noise(world / across, salt) - level;
    // (its bays, from 0 to their share, change nothing on most of the ground)
    if (broad + HOLLOW_FINER_SHARE <= -dry || broad >= full) {
        return broad + HOLLOW_FINER_SHARE * step(full, broad);
    }
    let turned = vec2<f32>(0.8 * world.x + 0.6 * world.y, 0.8 * world.y - 0.6 * world.x);
    return broad + HOLLOW_FINER_SHARE * pasture_noise(turned / (across * HOLLOW_FINER), salt + 1u);
}

struct Puddle {
    // how much of the pixel is water, how much is the wet rim round it
    water: f32,
    rim: f32,
}

fn puddle_at(world: vec2<f32>, across: f32, share: f32, salt: u32, footprint: f32) -> Puddle {
    if (share < 0.004) {
        return Puddle(0.0, 0.0);
    }
    let seen = detail_seen(0.45 * across, footprint);
    if (seen <= 0.0) {
        return Puddle(0.6 * share, share);
    }
    let soft = PUDDLE_EDGE + 0.6 * footprint / across;
    let rim_out = PUDDLE_RIM + 0.4 * footprint / across;
    let depth = puddle_depth(world, across, share, salt, rim_out, soft);
    let water = smoothstep(0.0, soft, depth);
    let rim = smoothstep(-rim_out, 0.0, depth);
    return Puddle(mix(0.6 * share, water, seen), mix(share, rim, seen));
}

// ---- splashes ----
//
// A drop of over 2 mm that falls on something hard throws up a small crown, seen for about a tenth of a second. How
// many fall is Marshall and Palmer's: some 150 a square metre a second at 10 mm an hour, so 15 marks at a time on one.

const SPLASH_CELL: vec2<f32> = vec2<f32>(0.115, 0.153);
const SPLASH_LIFE: f32 = 0.12;
const SPLASH_RADIUS: vec2<f32> = vec2<f32>(0.004, 0.017);
const SPLASH_LIGHT: f32 = 0.26;
// from afar the crowns are a paler tone over it all, at most this
const SPLASH_HAZE: f32 = 0.035;

// The drops over 2 mm that fall on a square metre in a second, at 7.5 m/s, in a rain of so many mm an hour.
fn large_drops(rain: f32) -> f32 {
    if (rain <= 0.05) {
        return 0.0;
    }
    let slope = 4.1 * pow(max(rain, 0.1), -0.21);
    return 8000.0 / slope * exp(-2.0 * slope) * 7.5;
}

fn splashes(world: vec2<f32>, footprint: f32, falling: f32) -> f32 {
    let seen = detail_seen(0.03, footprint);
    let haze = SPLASH_HAZE * min(sqrt(falling / 400.0), 1.5) * (1.0 - seen);
    if (seen <= 0.0) {
        return haze;
    }
    var light = 0.0;
    for (var layer = 0u; layer < 2u; layer += 1u) {
        let size = select(SPLASH_CELL.x, SPLASH_CELL.y, layer == 1u);
        let turned = select(vec2<f32>(0.77 * world.x + 0.64 * world.y, 0.77 * world.y - 0.64 * world.x),
            vec2<f32>(0.29 * world.x - 0.957 * world.y, 0.29 * world.y + 0.957 * world.x), layer == 1u);
        let cell = vec2<i32>(floor(turned / size));
        let turn = view.water.x / SPLASH_LIFE + cloud_hash(cell, 4201u + layer);
        let cycle = u32(floor(turn) % 997.0);
        // (each of the two lattices has half of them)
        if (cloud_hash(cell, 4211u + layer + 8u * cycle) > 0.5 * falling * SPLASH_LIFE * size * size) {
            continue;
        }
        let age = fract(turn);
        let at = vec2<f32>(cloud_hash(cell, 4221u + layer + 8u * cycle), cloud_hash(cell, 4231u + layer + 8u * cycle));
        let centre = (vec2<f32>(cell) + 0.2 + 0.6 * at) * size;
        let radius = mix(SPLASH_RADIUS.x, SPLASH_RADIUS.y, sqrt(age));
        let width = max(0.004, 0.5 * footprint);
        let out = turned - centre;
        let off = abs(length(out) - radius);
        if (off >= 1.5 * width) {
            continue;
        }
        // the crown breaks up into a few drops
        let round = atan2(out.y, out.x);
        let torn = sin(2.0 * round + 6.2831853 * at.x) + sin(3.0 * round + 6.2831853 * at.y);
        light += smoothstep(-0.6, 0.5, torn) * (1.0 - age) * (1.0 - smoothstep(0.5 * width, 1.5 * width, off)) * min(0.008 / width, 1.0);
    }
    return SPLASH_LIGHT * seen * light + haze;
}

// The ground's `colour` in the rain and after it: wet, with its puddles and splashes; `deck` how much of it is a
// bridge's deck, on which no water stands.
fn rained_ground(colour: vec3<f32>, fragment: GroundFragment, footprint: f32, deck: f32) -> vec3<f32> {
    let here = view.shower.ground.z > 0.0;
    if (!here) {
        return wet_colour(colour, 1.0, fragment.clip);
    }
    let world = fragment.world;
    let held = ground_water(world, view.shower);
    let bare = bareness(colour);
    let trodden = max(fragment.shore.w * bare, fragment.bare_sand.z);
    let wet = wet_look_here(colour, held.x);
    let level = (1.0 - smoothstep(PUDDLE_SLOPE.x, PUDDLE_SLOPE.y, length(fragment.cliff.xy)))
        * (1.0 - fragment.bare_sand.y) * (1.0 - deck);
    var result = wet;
    var open_water = 0.0;
    if (level > 0.0 && held.y + held.z > 0.0) {
        // (less of the ground is under water towards the side of a rut, so a puddle ends there and is not cut off)
        let way = smoothstep(0.25, 0.95, trodden);
        let field = puddle_at(world, HOLLOW_OPEN, level * PUDDLES_OPEN * held.y * (1.0 - trodden), 1791u, footprint);
        let rut = puddle_at(world, HOLLOW_TRODDEN, level * way * PUDDLES_TRODDEN * held.z, 1795u, footprint);
        let rim = max(field.rim, rut.rim);
        open_water = max(field.water, rut.water);
        let sky = mix(PUDDLE_CLEAR, PUDDLE_GREY, smoothstep(0.6, 1.0, view.weather.x));
        result = mix(result, wet_look(colour, 1.0) * PUDDLE_RIM_DARK, rim);
        result = mix(result, sky, mix(PUDDLE_COVERS_GRASS, PUDDLE_COVERS, bare) * open_water);
    }
    let rain = fragment.footing_and_rain.y;
    if (rain > 0.05) {
        if (open_water > 0.0) {
            result = mix(result, rain_on_water(result, world, footprint, rain), open_water);
        }
        let hard = max(bare, deck) * (1.0 - open_water);
        if (hard > 0.0) {
            result += vec3<f32>(hard * splashes(world, footprint, fragment.footing_and_rain.z));
        }
    }
    return saturate(result);
}
