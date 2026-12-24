// Two ways to get a vertex onto the screen.
//
// Things in window pixels (the palette, and the page in one piece for --seams)
// come with a clip position already made by the CPU: pixels turned into clip
// coordinates and multiplied by the point's depth, which is w, so that the GPU's
// division by w and its perspective-correct interpolation of the picture are
// the camera's. They are drawn without regard to depth.
//
// Things in the world (the chunks' meshes, the walls of the rim, the hexagons)
// come in metres east, north and up, and the camera's three rows (Camera::view_rows)
// do the same arithmetic here: x and y are already multiplied by the depth, w is the
// depth, and z is the near distance, whatever the depth. The depth buffer holds
// z / w = near / depth, which is 1 at the near distance and falls towards 0 as the
// ground goes away ("reversed z": a float is finest near 0, which is where the
// far ground is, so even a kilometre away a hundredth of a millimetre of depth
// is told apart). The hardware's clip z <= w is also the cut at the near distance.

struct ScreenVertex {
    @location(0) position: vec4<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) colour: vec4<f32>,
}

struct WorldVertex {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) colour: vec4<f32>,
    // more of what the ground is: in x whether it is a wood's floor (`WorldGpuVertex::kind`)
    @location(3) kind: vec4<f32>,
    // the ground's rock (`WorldGpuVertex::rock`): its number over 255, whether it is a cliff's foot, and its slope east
    // and north as bytes over 255 (`rock::gradient_byte`)
    @location(4) rock: vec4<f32>,
    // what the shore is: in x how much of it is a strand, in y how much of the sea's bed is mud
    // (`WorldGpuVertex::shore`)
    @location(5) shore: vec4<f32>,
    // what a farmed field is (`WorldGpuVertex::field`): in w what it is of an orchard
    @location(6) field: vec4<f32>,
}

struct Fragment {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) colour: vec4<f32>,
}

struct View {
    // the camera's position; w is the near distance
    position: vec4<f32>,
    row_x: vec4<f32>,
    row_y: vec4<f32>,
    row_depth: vec4<f32>,
    // where the light is, as a direction, and how near to it a normal is lit (a cosine)
    light: vec4<f32>,
    // for trees: how much white the lit patch has, how much of its colour the underside
    // keeps, the height of the normal below which a crown's side is its underside, and the
    // width of the line round a crown in metres
    tones: vec4<f32>,
    // for the living water: the time in seconds
    water: vec4<f32>,
    // for every shader's detail (`Steps::detail_words` in `by_size.rs`): how many metres across a
    // pixel is when a detail of one metre is still drawn in full, and when none of it is; the
    // second is always the larger
    detail: vec4<f32>,
    // for what the wind moves on land: its speed in m/s and the way it goes, east and north;
    // nothing while the world stands still (the clock is `water.x`)
    wind: vec4<f32>,
    // for the small plants (`plants::words`): the pixels to the metre at a depth of one metre, a
    // tuft's width over the least it is drawn at, and the least height in pixels
    plants: vec4<f32>,
    // the colour of the direct light, which what is lit is mixed with where the drawing mixes with
    // white, and in w whether anything is lit: white and 1 for the drawing's own light
    sun: vec4<f32>,
    // for the bare ground's own relief (ripples in sand): in x the sky's share of the light on level
    // ground (`sun::sky_share`), which is what still lights a face turned from the sun; in y, z and w
    // what a colour in the shadow of a thing is multiplied by (`sun::Light::shade`), 1 with no shadows
    ground: vec4<f32>,
}

@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var picture_sampler: sampler;
@group(1) @binding(0) var<uniform> view: View;

@vertex
fn vertex_screen(vertex: ScreenVertex) -> Fragment {
    var fragment: Fragment;
    fragment.clip = vertex.position;
    fragment.uv = vertex.uv;
    fragment.colour = vertex.colour;
    return fragment;
}

// How much of a detail that is `metres` across is drawn where a pixel is `footprint` metres across
// (the larger of the lengths of dpdx and dpdy of the world position, taken before any branch): 1 is
// all of it, 0 is none, and what a shader draws then is the detail's average, so that what is too
// small to see is the tone it has from afar and does not shimmer. Every detail of every shader asks
// this, with its real size, and a shader does not make the detail at all where the answer is 0.
// The steps, and every case of them, are settled and tested where the two numbers are made.
fn detail_seen(metres: f32, footprint: f32) -> f32 {
    return 1.0 - smoothstep(metres * view.detail.x, metres * view.detail.y, footprint);
}

// The way across the beds of a bulb field (east, north, of length 1) from the field's direction: so many of
// `directions` steps of a half turn from east, counter-clockwise (the tiles' `Grounds::bed_across`).
fn bed_lie(direction: f32, directions: f32) -> vec2<f32> {
    let angle = direction * 3.14159265358979 / directions;
    return vec2<f32>(cos(angle), sin(angle));
}

// Where `world` is in a bulb field's beds, counted in beds across the field: a whole number at each edge between
// two, and the bed from `n` to `n + 1` has the colour `bed_number` says. `lie` is the way across the beds
// (`bed_lie`) and `width` a bed's width in metres (the tiles' `Beds`): the beds of every field are counted from
// the map's own corner, as the tiles count them where they say which are planted. The shader of the ground and
// of the plants both ask this, so a tulip stands in the bed the ground paints.
fn bed_across(world: vec2<f32>, lie: vec2<f32>, width: f32) -> f32 {
    return dot(world, lie) / width;
}

// How far the sun's light goes into a bed of tulips before half of it is caught by their leaves, in metres. By
// eye, for a bed planted close: the flowers on top are in the sun, the leaves under them in shade.
const BED_LIGHT_HALF_IN: f32 = 0.18;

// How much of the sun reaches a point `depth` metres under the top of a bed of tulips, at `across` in its beds
// (`bed_across`) of `width` metres with paths of `path` between them, lying the way `lie`: a bed is taken as a
// block of leaves as tall as its tulips, as for its shadow on the path, and the light is the less the further
// the sun's ray goes through the block, down from its top or in from its side on the sun's side. 1 in full sun,
// towards 0 deep in a bed under a low sun; the ground's shader and the plants' both ask this.
fn bed_sunlit(across: f32, width: f32, path: f32, lie: vec2<f32>, depth: f32) -> f32 {
    let sun = normalize(view.light.xyz);
    let within = across - floor(across);
    let towards = dot(sun.xy, lie);
    // to the bed's edge on the sun's side, across the beds
    let to_edge = max(select(within, 1.0 - within, towards > 0.0) * width - 0.5 * path, 0.0);
    let through_top = max(depth, 0.0) / max(sun.z, 0.001);
    let through_side = to_edge / max(abs(towards), 0.0001);
    return exp2(-min(through_top, through_side) / BED_LIGHT_HALF_IN);
}

// What a colour in a bed of tulips is multiplied by where `sunlit` (`bed_sunlit`) of the sun reaches it: the shade
// of a thing's shadow (`view.ground`) where less than about a third does, in a hard step, as a tree's shadow is.
fn in_the_bed_shade(sunlit: f32) -> vec3<f32> {
    return mix(view.ground.yzw, vec3<f32>(1.0), smoothstep(0.3, 0.45, sunlit));
}

// Which of `count` colours the bed at `across` (`bed_across`) has: they come again and again across the field.
fn bed_number(across: f32, count: i32) -> i32 {
    let bed = i32(floor(across));
    return ((bed % count) + count) % count;
}

// A point of the world as clip coordinates, as the header says.
fn project(world: vec3<f32>) -> vec4<f32> {
    let offset = world - view.position.xyz;
    return vec4<f32>(
        dot(offset, view.row_x.xyz),
        dot(offset, view.row_y.xyz),
        view.position.w,
        dot(offset, view.row_depth.xyz),
    );
}

@vertex
fn vertex_world(vertex: WorldVertex) -> Fragment {
    var fragment: Fragment;
    fragment.clip = project(vertex.position);
    fragment.uv = vertex.uv;
    fragment.colour = vertex.colour;
    return fragment;
}

@fragment
fn picture_main(fragment: Fragment) -> @location(0) vec4<f32> {
    return textureSample(picture, picture_sampler, fragment.uv);
}

@fragment
fn flat_main(fragment: Fragment) -> @location(0) vec4<f32> {
    return fragment.colour;
}

// A model painted with its picture (the landmarks, `landmarks/`, and the birds, `birds/`): the colour says
// how it is lit, in red the share of the picture's colour it keeps and in green how much it is mixed with
// white, and its alpha how much of the model is seen. A model seen in part (a bird as it comes into sight and
// goes out of it) covers that share of each pixel's samples, the pipeline's alpha to coverage: no order of
// drawing to keep, and what is drawn after it under it shows in the samples it leaves. Four samples are five
// steps, so the share is moved by up to half a step either way from pixel to pixel, by interleaved gradient
// noise (Jimenez, "Next Generation Post Processing in Call of Duty: Advanced Warfare", SIGGRAPH 2014), and the
// steps are a grain; a model all seen is left as it is.
@fragment
fn modelled_main(fragment: Fragment) -> @location(0) vec4<f32> {
    let painted = textureSample(picture, picture_sampler, fragment.uv).rgb;
    let grain = fract(52.9829189 * fract(dot(floor(fragment.clip.xy), vec2<f32>(0.06711056, 0.00583715))));
    let seen = select(fragment.colour.a + (grain - 0.5) * 0.25, 1.0, fragment.colour.a >= 1.0);
    return vec4<f32>(mix(painted * fragment.colour.r, vec3<f32>(1.0), fragment.colour.g), seen);
}

// A plain pasture (`Ground::pasture`, the `PASTURE` form of the plants), by eye from the ground of Pascal's
// `docs/sketches/eendenkooi-swans-tile.png`. Its ground and what grows on it ask the same functions, so the worn ground
// is where the grass is short and a drift's tint is under its flowers.
// Broad light and dark, this many metres across, this much either way.
const PASTURE_BROAD: f32 = 15.0;
const PASTURE_BROAD_TONE: f32 = 0.07;
// The whole pasture against the drawing's fill: the sketch's grass is a warmer, quieter olive (161, 157, 88 measured, of
// the drawing's 180, 187, 98); not all the way, or a dike's drawn grass stands out of it.
const PASTURE_TONE: vec3<f32> = vec3<f32>(0.94, 0.89, 0.90);
// Lush ground, deeper green, where most of the tufts stand, and worn ground, trodden and grazed to a dry buff: patches
// this many metres across, and what the pasture's colour is multiplied by there.
const PASTURE_LUSH: f32 = 5.5;
const PASTURE_LUSH_TINT: vec3<f32> = vec3<f32>(0.91, 0.96, 0.90);
const PASTURE_WORN: f32 = 6.5;
const PASTURE_WORN_TINT: vec3<f32> = vec3<f32>(1.07, 1.02, 1.05);
// How much of the patches is left where the tufts (this many metres tall) are too small to see: in full, whole fields of them
// were camouflage from 250 m up.
const PASTURE_PATCHES_AFAR: f32 = 0.35;
const PASTURE_TUFT_SEEN: f32 = 0.45;
// The grain of the sward between the tufts.
const PASTURE_GRAIN: f32 = 0.22;
const PASTURE_GRAIN_TONE: f32 = 0.09;
// Flowers stand in drifts, one at most in each cell of a lattice this many metres across, on this share of the cells;
// how much of the ground takes the flowers' colour in the middle of one, from where the flowers themselves are too small to
// see and where they are seen (a head stands for this many metres): one share for both made smudges under the flowers.
const PASTURE_DRIFT_CELL: f32 = 8.0;
const PASTURE_DRIFT_SHARE: f32 = 0.85;
const PASTURE_DRIFT_BLUSH: f32 = 0.24;
const PASTURE_DRIFT_BLUSH_NEAR: f32 = 0.13;
const PASTURE_BLOOM: f32 = 0.2;

// The other grasses (meadow, hay, damp ground, dike, orchard, a verge) against the drawing's light greens, by the sketches'
// measured grass (meadow 150, 144, 70; damp ground 154, 160, 90; a dike 159, 158, 93): what a colour of the drawing is
// multiplied by, all of it where the colour is a light green and 1 where it is anything else.
const GRASS_TONE: vec3<f32> = vec3<f32>(0.90, 0.86, 0.87);

fn grass_tone(drawn: vec3<f32>) -> vec3<f32> {
    let green = smoothstep(-0.01, 0.02, drawn.g - drawn.r) * smoothstep(0.18, 0.28, drawn.g - drawn.b)
        * smoothstep(0.42, 0.55, drawn.g);
    return mix(vec3<f32>(1.0), GRASS_TONE, green);
}

fn pasture_noise(at: vec2<f32>, salt: u32) -> f32 {
    let cell = vec2<i32>(floor(at));
    let part = fract(at);
    let blend = part * part * (3.0 - 2.0 * part);
    let north = mix(moss_hash(cell, salt), moss_hash(cell + vec2<i32>(1, 0), salt), blend.x);
    let south = mix(moss_hash(cell + vec2<i32>(0, 1), salt), moss_hash(cell + vec2<i32>(1, 1), salt), blend.x);
    return mix(north, south, blend.y);
}

// Two octaves of it, the second turned across the first so neither shows its rows.
fn pasture_patches(world: vec2<f32>, across: f32, salt: u32) -> f32 {
    let turned = vec2<f32>(0.8 * world.x - 0.6 * world.y, 0.6 * world.x + 0.8 * world.y);
    return 0.65 * pasture_noise(world / across, salt) + 0.35 * pasture_noise(turned / (0.37 * across) + 19.0, salt + 1u);
}

// What a place in a pasture is: how lush and how worn, 0 to 1, and its drift of flowers (`pasture_drift`). Worked out once
// for a tuft and handed on: asked again for its colour it doubled what the plants cost.
struct PasturePlace {
    lush: f32,
    worn: f32,
    drift: vec2<f32>,
}

fn pasture_place(world: vec2<f32>) -> PasturePlace {
    let lush = smoothstep(0.48, 0.68, pasture_patches(world, PASTURE_LUSH, 1701u));
    // never worn where it is lush
    let worn = smoothstep(0.64, 0.8, pasture_patches(world, PASTURE_WORN, 1711u)) * (1.0 - lush);
    return PasturePlace(lush, worn, pasture_drift(world));
}

// The drift of flowers at `world`: in x how far in it, 0 to 1, in y which flower: 0 buttercup, 1 daisy, 2 cuckoo flower.
// A drift stays within its cell (its middle in the cell's inner part), so one cell is looked at; the lattice is turned
// off the map's axes.
fn pasture_drift(world: vec2<f32>) -> vec2<f32> {
    let at = vec2<f32>(0.88 * world.x - 0.47 * world.y, 0.47 * world.x + 0.88 * world.y) / PASTURE_DRIFT_CELL;
    let cell = vec2<i32>(floor(at));
    if (moss_hash(cell, 1721u) >= PASTURE_DRIFT_SHARE) {
        return vec2<f32>(0.0);
    }
    let radius = mix(0.28, 0.49, moss_hash(cell, 1722u));
    let middle = radius + (1.0 - 2.0 * radius) * vec2<f32>(moss_hash(cell, 1723u), moss_hash(cell, 1724u));
    // longer one way than the other, with a ragged edge
    let turn = 6.2831853 * moss_hash(cell, 1725u);
    let out = fract(at) - middle;
    let long_way = dot(out, vec2<f32>(cos(turn), sin(turn)));
    let short_way = dot(out, vec2<f32>(-sin(turn), cos(turn))) * 1.7;
    let ragged = 0.5 * pasture_noise(world / 0.9, 1726u);
    let far = length(vec2<f32>(long_way, short_way)) / radius + ragged;
    let pick = moss_hash(cell, 1727u);
    return vec2<f32>(1.0 - smoothstep(0.35, 1.0, far), select(select(2.0, 1.0, pick < 0.62), 0.0, pick < 0.36));
}

fn pasture_flower(which: f32) -> vec3<f32> {
    if (which < 0.5) {
        return vec3<f32>(0.96, 0.80, 0.18);
    } else if (which < 1.5) {
        return vec3<f32>(0.97, 0.96, 0.90);
    }
    return vec3<f32>(0.68, 0.53, 0.66);
}

// What a pasture's colour, `own`, is multiplied by at `world`, which is `place`, where a pixel is `footprint` metres
// across: about `PASTURE_TONE` on average.
fn pasture_tint(world: vec2<f32>, place: PasturePlace, own: vec3<f32>, footprint: f32) -> vec3<f32> {
    let broad = (pasture_patches(world, PASTURE_BROAD, 1731u) - 0.5) * 2.0;
    var tint = PASTURE_TONE * (1.0 + broad * PASTURE_BROAD_TONE * detail_seen(PASTURE_BROAD, footprint));
    let patches_seen = detail_seen(PASTURE_LUSH, footprint)
        * mix(PASTURE_PATCHES_AFAR, 1.0, detail_seen(PASTURE_TUFT_SEEN, footprint));
    if (patches_seen > 0.0) {
        tint = tint * mix(vec3<f32>(1.0), PASTURE_LUSH_TINT, place.lush * patches_seen);
        tint = tint * mix(vec3<f32>(1.0), PASTURE_WORN_TINT, place.worn * patches_seen);
        let blush = pasture_flower(place.drift.y) / own;
        tint = mix(tint, blush, place.drift.x * mix(PASTURE_DRIFT_BLUSH, PASTURE_DRIFT_BLUSH_NEAR, detail_seen(PASTURE_BLOOM, footprint)) * patches_seen);
    }
    let grain_seen = detail_seen(PASTURE_GRAIN, footprint);
    if (grain_seen > 0.0) {
        tint = tint * (1.0 + (pasture_noise(world / PASTURE_GRAIN, 1741u) - 0.5) * 2.0 * PASTURE_GRAIN_TONE * grain_seen);
    }
    return tint;
}

// An orchard's ground (`Ground::orchard`, and the orchard's row of the `PASTURE` form), by eye from "Polderboomgaard"
// of Pascal's `docs/sketches/dutch-3d-layouts-dijk-and-heath.png`: a pasture's sward and patches in a cooler olive of
// its own (its grass is 150, 152, 90 measured, the pasture's in the same sketch 156, 157, 95), before `PASTURE_TONE`.
const ORCHARD_GROUND: vec3<f32> = vec3<f32>(0.618, 0.664, 0.378);
// It has none of a pasture's worn patches, only the ground worn under its trees, and its lilac drifts are left only
// in broad patches this many metres across: the rest of them are daisies.
const ORCHARD_LILAC_PATCH: f32 = 23.0;
// Round a trunk the ground is worn and darker: not at all from this far, wholly from this near, in metres, ragged by
// so much; what its colour is multiplied by there, and the earth that shows at the stem's foot.
const ORCHARD_UNDER_FROM: f32 = 2.9;
const ORCHARD_UNDER_FULL: f32 = 0.9;
const ORCHARD_UNDER_RAGGED: f32 = 0.7;
const ORCHARD_UNDER_TINT: vec3<f32> = vec3<f32>(0.90, 0.85, 0.86);
const ORCHARD_EARTH: vec3<f32> = vec3<f32>(0.52, 0.45, 0.29);
const ORCHARD_EARTH_MOST: f32 = 0.6;
// Fallen apples, 7 cm across: one at most in each cell of a lattice this many metres across, on this share of the
// cells between so near a trunk and so far from it. Red, some still yellow-orange.
const APPLE_ACROSS: f32 = 0.07;
const APPLE_CELL: f32 = 0.35;
const APPLE_SHARE: f32 = 0.14;
const APPLE_NEAREST: f32 = 0.45;
const APPLE_FURTHEST: f32 = 3.0;
const APPLE_RED: vec3<f32> = vec3<f32>(0.71, 0.20, 0.13);
const APPLE_YELLOW: vec3<f32> = vec3<f32>(0.82, 0.52, 0.17);

// A place in an orchard: a pasture's (`pasture_place`), never worn, and with less lilac.
fn orchard_place(world: vec2<f32>) -> PasturePlace {
    // (one octave where the pasture has two: asked at every pixel of the ground)
    let lush = smoothstep(0.5, 0.78, pasture_noise(world / PASTURE_LUSH, 1701u));
    var drift = pasture_drift(world);
    if (drift.x > 0.0 && drift.y > 1.5 && pasture_noise(world / ORCHARD_LILAC_PATCH, 1941u) < 0.68) {
        drift.y = 1.0;
    }
    return PasturePlace(lush, 0.0, drift);
}

// How far from the nearest apple tree's trunk a place is, in metres, `closeness` as `plants::trunk_closeness` has it.
fn orchard_away(closeness: f32) -> f32 {
    return (1.0 - closeness) * ORCHARD_REACH;
}

// How far under a tree the ground at `world` is, 0 to 1, `away` metres from its trunk.
fn orchard_under(world: vec2<f32>, away: f32) -> f32 {
    // (most of an orchard is further than this from every trunk, and asks nothing)
    if (away >= ORCHARD_UNDER_FROM + 0.5 * ORCHARD_UNDER_RAGGED) {
        return 0.0;
    }
    let ragged = (pasture_noise(world / 0.8, 1942u) - 0.5) * ORCHARD_UNDER_RAGGED;
    return 1.0 - smoothstep(ORCHARD_UNDER_FULL, ORCHARD_UNDER_FROM, away + ragged);
}

// The ground of an orchard at `world`, `away` metres from the nearest trunk, where a pixel is `footprint` metres
// across, with the apples that lie there.
fn orchard_ground(world: vec2<f32>, away: f32, footprint: f32) -> vec3<f32> {
    let under = orchard_under(world, away);
    var colour = ORCHARD_GROUND * pasture_tint(world, orchard_place(world), ORCHARD_GROUND, footprint)
        * mix(vec3<f32>(1.0), ORCHARD_UNDER_TINT, under);
    if (away < 1.6) {
        let trodden = 1.0 - smoothstep(0.35, 1.3, away + (pasture_noise(world / 0.35, 1943u) - 0.5) * 0.6);
        colour = mix(colour, ORCHARD_EARTH, trodden * ORCHARD_EARTH_MOST);
    }
    let seen = detail_seen(APPLE_ACROSS, footprint);
    if (seen <= 0.0 || away > APPLE_FURTHEST) {
        return colour;
    }
    let cell = vec2<i32>(floor(world / APPLE_CELL));
    let share = APPLE_SHARE * smoothstep(APPLE_NEAREST, APPLE_NEAREST + 0.3, away)
        * (1.0 - smoothstep(APPLE_FURTHEST - 0.8, APPLE_FURTHEST, away));
    if (moss_hash(cell, 1951u) >= share) {
        return colour;
    }
    let radius = 0.5 * APPLE_ACROSS;
    let inside = radius / APPLE_CELL + 0.05;
    let middle = (vec2<f32>(cell) + inside
        + (1.0 - 2.0 * inside) * vec2<f32>(moss_hash(cell, 1952u), moss_hash(cell, 1953u))) * APPLE_CELL;
    let pixel = max(footprint, 0.001);
    let sun = normalize(view.light.xy + vec2<f32>(0.00001, 0.0));
    // its shade on the grass, on the side away from the light
    let shade = clamp(0.5 + (radius - distance(world, middle + sun * -0.6 * radius)) / pixel, 0.0, 1.0);
    colour = colour * (1.0 - 0.3 * shade * seen);
    let cover = clamp(0.5 + (radius - distance(world, middle)) / pixel, 0.0, 1.0);
    let lit = 1.0 + 0.22 * clamp(dot(world - middle, sun) / radius, -1.0, 1.0);
    let skin = mix(APPLE_RED, APPLE_YELLOW, smoothstep(0.6, 0.9, moss_hash(cell, 1954u)));
    return mix(colour, skin * lit, cover * seen);
}

// A number from 0 to 1 belonging to a cell and a salt, for the bog's moss.
fn moss_hash(cell: vec2<i32>, salt: u32) -> f32 {
    var value = bitcast<u32>(cell.x) * 1597334677u ^ bitcast<u32>(cell.y) * 3812015801u ^ salt * 2798796415u;
    value = (value ^ (value >> 16u)) * 2246822519u;
    value = (value ^ (value >> 13u)) * 3266489917u;
    value = value ^ (value >> 16u);
    return f32(value >> 8u) / 16777216.0;
}

// The same moss patches tint the ground and carry its short shoots.
fn moss_mat(world: vec2<f32>) -> f32 {
    let at = world / 0.85;
    let cell = vec2<i32>(floor(at));
    let part = fract(at);
    let blend = part * part * (3.0 - 2.0 * part);
    let west = mix(moss_hash(cell, 1553u), moss_hash(cell + vec2<i32>(0, 1), 1553u), blend.y);
    let east = mix(moss_hash(cell + vec2<i32>(1, 0), 1553u), moss_hash(cell + vec2<i32>(1, 1), 1553u), blend.y);
    return smoothstep(0.32, 0.73, mix(west, east, blend.x));
}
