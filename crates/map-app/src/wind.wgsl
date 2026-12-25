// The wind over the land, as far as more than one of the map's shaders has it: the gust field everything stands in
// and a tree's sway. The map's shaders and the pass that casts the trees' shadows (`passes.wgsl`) are built with
// this file, so a crown and its shadow move as one. The figures and their sources are in the README, "The wind over
// the land".

fn crop_hash(cell: vec2<i32>) -> f32 {
    var value = (bitcast<u32>(cell.x) * 1597334677u) ^ (bitcast<u32>(cell.y) * 3812015801u);
    value = value * 2654435769u;
    value = value ^ (value >> 15u);
    return f32(value >> 8u) / 16777216.0;
}

// smooth noise from -1 to 1
fn crop_noise(at: vec2<f32>) -> f32 {
    let cell = vec2<i32>(floor(at));
    let within = fract(at);
    let eased = within * within * (3.0 - 2.0 * within);
    let south = mix(crop_hash(cell), crop_hash(cell + vec2<i32>(1, 0)), eased.x);
    let north = mix(crop_hash(cell + vec2<i32>(0, 1)), crop_hash(cell + vec2<i32>(1, 1)), eased.x);
    return 2.0 * mix(south, north, eased.y) - 1.0;
}

fn part_hash(value: u32) -> u32 {
    let state = value * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

fn part_unit(value: u32) -> f32 {
    return f32(value >> 8u) / 16777216.0;
}

// What has gone by with the wind since the world began (`carried.rs`): added up, so that a change of wind carries it
// all on from where it is.
struct Carried {
    // what is taken off a place's metres down the wind and across it
    shift: vec2<f32>,
    // the seconds the wind has blown, along its way: east and north
    way_seconds: vec2<f32>,
    // the waves of the sea that have gone by, and what is added to them for the plane wave of open water
    waves: f32,
    @size(12) waves_shift: f32,
}

// A place as metres down a wind that goes `way` and across it, in the rows that go with the wind.
fn in_the_wind(way: vec2<f32>, shift: vec2<f32>, place: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(dot(place, way), dot(place, vec2<f32>(-way.y, way.x))) - shift;
}

// One gust field for everything that stands in the wind (the figures and their sources are in the README,
// "The wind over the land"). `wind.x` is the wind at 10 m (`View::wind`'s words); near the ground it comes in gusts, which travel
// downwind at about `GUST_TRAVEL` of that speed and between which it falls to a lull. A gust is a front, longer
// across the wind than along it (by eye: `GUST_SIZE` metres, bent by `GUST_BEND` metres), soft from lull to heart,
// and a second, slower pattern changes its shape on the way, so none comes past twice the same.
const GUST_TRAVEL: f32 = 0.8;
const GUST_SIZE: vec2<f32> = vec2<f32>(24.0, 130.0);
const GUST_BEND: f32 = 14.0;
const GUST_LULL: f32 = 0.55;
const GUST_PEAK: f32 = 1.5;

// How hard it blows at `world` (metres east and north) now: 0 in a lull, 1 in the heart of a gust.
fn gust_in(wind: vec4<f32>, shift: vec2<f32>, world: vec2<f32>) -> f32 {
    let place = in_the_wind(wind.yz, shift, world);
    let along = place.x - GUST_TRAVEL * wind.w;
    let across = place.y;
    // (two waves bend the front: every lookup of noise is paid at each pixel of a field)
    let front = along + 0.5 * GUST_BEND * (sin(0.055 * across + 1.3) + sin(0.023 * across + 0.012 * along + 4.1));
    let large = crop_noise(vec2<f32>(front, across) / GUST_SIZE);
    // the smaller patches go a little slower than the fronts, so that a gust's shape changes on its way
    let later = front + 0.25 * wind.w;
    let small = crop_noise(vec2<f32>(0.95 * later - 0.3 * across, 0.3 * later + 0.95 * across) / (vec2<f32>(0.6, 0.45) * GUST_SIZE) + 31.0);
    // (straight, not a smoothstep: a steeper middle draws an edge round every gust)
    return saturate(0.5 + 0.65 * (large + 0.3 * small));
}

// The wind in a gust of `gust` (0 to 1) when `speed` blows at 10 m.
fn blows(speed: f32, gust: f32) -> f32 {
    return speed * mix(GUST_LULL, GUST_PEAK, gust);
}

// A tree sways about the foot of its trunk, as a beam does: nothing at the foot, the most at its top. It leans
// downwind and swings about that, slower the taller it is (`TREE_SWING` over its height, read off open grown
// broadleaves; a conifer a quarter less), each in its own time.
const TREE_SWING: f32 = 8.0;
const CONIFER_SWING: f32 = 6.0;
const TREE_REACH: f32 = 0.13;

// How many times what swings `rate` times a second has gone to and fro after `seconds`, kept small so that the numbers
// stay fine. It starts again after ten swings and not after each: what swings beside it at 0.8, 1.3 or 1.7 times its
// rate has then gone round a whole number of times too, and nothing jumps.
fn swings(rate: f32, seconds: f32) -> f32 {
    return 10.0 * fract(0.1 * rate * seconds);
}

struct TreeSway {
    // how far the top has gone, east and north
    offset: vec2<f32>,
    // the wind at the tree, and the tree's own number (0 to 1)
    speed: f32,
    own: f32,
}

// The sway now of a tree `height` metres tall on `foot` that gives `give` (1 a broadleaf, 0 nothing), `seconds` of
// the world's time, in the wind of `wind` (`View::wind`'s words) with its rows' `shift` (`Carried`), and what a shower adds to that wind there,
// `outflow`, m/s.
fn tree_sway(wind: vec4<f32>, shift: vec2<f32>, seconds: f32, foot: vec2<f32>, height: f32, give: f32, outflow: vec2<f32>) -> TreeSway {
    var found: TreeSway;
    let blown = wind.yz * blows(wind.x, gust_in(wind, shift, foot)) + outflow;
    found.speed = length(blown);
    found.own = part_unit(part_hash(bitcast<u32>(foot.x * 11.0) ^ part_hash(bitcast<u32>(foot.y * 17.0))));
    let rate = clamp(select(TREE_SWING, CONIFER_SWING, give < 0.5) / height, 0.15, 1.6);
    let reach = height * TREE_REACH * give * clamp(sqrt(12.0 / height), 0.7, 1.4) * smoothstep(3.0, 18.0, found.speed);
    let turn = 6.2831853 * (swings(rate, seconds) + found.own);
    let swing = 0.75 * sin(turn) + 0.25 * sin(1.7 * turn + 6.2831853 * fract(3.1 * found.own));
    let way = blown / max(found.speed, 1.0e-3);
    let aside = vec2<f32>(-way.y, way.x) * 0.3 * sin(0.8 * turn + 6.2831853 * fract(7.3 * found.own));
    found.offset = (way * (0.5 + 0.65 * swing) + aside) * reach;
    return found;
}
