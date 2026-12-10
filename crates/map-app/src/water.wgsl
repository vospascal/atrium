// Living water, painted over the drawing on the ground.
//
// The chunk's picture (group 0) is the generator's drawing. Where the chunk's water picture
// (group 2, binding 0) has weight, this paints water of its own over it: the colour is the
// water's own, which carries the generator's depth tint, and what is added to it is made here,
// from the world's metres and the time and from what the chunk's water field (binding 1) says
// of each metre of the water: how deep it is, which way it flows, how much of it is the sea.
//
// The wind is a uniform (group 1, binding 1: `WaterWorld`): its speed and direction, the sea it
// raises, and tables of the waves' physics made for that wind in `waves.rs`. A change of wind
// changes those numbers and nothing else. The constants that are the same for every wind
// (the sea's floor, the breaking index, the reach of the ripples) are written in front of this
// file from `waves.rs` too, so a wave here is as long and as fast as the physics there says.
//
// The look is the map's own: flat colours, a few tones, thin light marks. No gloss, no
// reflection, no normals. A mark smaller than a pixel is not drawn small and noisy: it is
// averaged into the water's colour, so the water far away is the water's tone and
// shimmers no more than the picture does. Everything is in the world's metres, so a mark stays
// where the world puts it when the camera moves, and two chunks' water joins at their sides.

@group(2) @binding(0) var water_cover: texture_2d<f32>;
@group(2) @binding(1) var water_data: texture_2d<f32>;
@group(2) @binding(2) var water_cover_sampler: sampler;
@group(2) @binding(3) var water_data_sampler: sampler;

// What the wind makes of the water, in the order `water_shader::world` writes it.
struct WaterWorld {
    // speed (m/s), the direction it goes in (east, north), the speed of the current it drives
    wind: vec4<f32>,
    // the sea's wave height and period, its wavelength over the floor, the fetch it was raised over
    sea: vec4<f32>,
    // at the depths of the table (evenly spaced in the square root of the depth, the shore first):
    // the time a wave takes to the shore, its wavelength, its shoaling coefficient
    travel: array<vec4<f32>, 17>,
    lengths: array<vec4<f32>, 17>,
    shoaling: array<vec4<f32>, 17>,
    // at fetches evenly spaced in their logarithm from a metre to the reach: the wind sea's
    // height, the ripples' wavelength and group speed, how much of the water they cover
    ripples: array<vec4<f32>, 17>,
}
@group(1) @binding(1) var<uniform> world: WaterWorld;

const TAU: f32 = 6.28318530718;

// the colours and tones of the look, in the colours of the picture (red, green, blue from 0 to 1)
const SHALLOW_COLOUR: vec3<f32> = vec3<f32>(0.70, 0.80, 0.74);
const MARK_COLOUR: vec3<f32> = vec3<f32>(0.90, 0.95, 0.94);
const FOAM_COLOUR: vec3<f32> = vec3<f32>(0.97, 0.98, 0.96);
const SWASH_COLOUR: vec3<f32> = vec3<f32>(0.80, 0.86, 0.80);
// how much the shallows pale towards the bank, and how deep they go
const SHALLOW_AMOUNT: f32 = 0.55;
const SHALLOW_DEPTH: f32 = 0.5;
// how much darker the deep is than the tint, from which depth
const DEEP_DARKEN: f32 = 0.1;
const DEEP_FROM: f32 = 0.6;
// a water with no depth that the drawing has is as deep as this
const DEPTH_FLOOR: f32 = 0.08;
// the swell's tones: the rows near the shore and the faint bands far out, and the height of
// wave from which they are at their full tone (a lower wave has less)
const NEAR_TONE: f32 = 0.12;
const FAR_TONE: f32 = 0.05;
const FULL_TONE_HEIGHT: f32 = 0.3;
// the slope of a bed from which it is a beach: 1 in 125 (a flatter one is a floor), the least slope a wave's
// phase is made with, and the full beach from twice that
const BEACH_FROM: f32 = 0.008;
// how far towards the shore the bed's slope is taken over for a wave's phase, and the least of that there has to be
const BED_REACH: f32 = 120.0;
const BED_REACH_LEAST: f32 = 6.0;
// a bar between waters is as deep as this to the waves that reach it, and the share of what
// would break on it that does not
const MOUTH_DEPTH: f32 = 0.5;
const MOUTH_BREAKING_LOST: f32 = 0.8;
// how strongly the marks and the foam are laid over the water
const MARK_STRENGTH: f32 = 0.5;
const GUST_STRENGTH: f32 = 0.1;
const FOAM_STRENGTH: f32 = 0.92;
// how far behind a crest, as a share of the wavelength, the foam is still whole and where it is gone
const FOAM_FULL_BY: f32 = 0.3;
const FOAM_GONE_BY: f32 = 0.6;
// the current from which a water reads as a river, and the one at which it has all its marks along it
const RIVER_FROM: f32 = 0.02;
const RIVER_FULL: f32 = 0.4;

struct GroundFragment {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) world: vec2<f32>,
}

// The chunk's mesh with its world position carried to the fragment.
@vertex
fn vertex_ground(vertex: WorldVertex) -> GroundFragment {
    var fragment: GroundFragment;
    fragment.clip = project(vertex.position);
    fragment.uv = vertex.uv;
    fragment.world = vertex.position.xy;
    return fragment;
}

fn pcg(value: u32) -> u32 {
    let state = value * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

// Four numbers from 0 to 1 that belong to a cell and a salt and to nothing else.
fn hash4(cell: vec2<i32>, salt: u32) -> vec4<f32> {
    let first = pcg(bitcast<u32>(cell.x) + pcg(bitcast<u32>(cell.y) + pcg(salt)));
    let second = pcg(first);
    let third = pcg(second);
    let fourth = pcg(third);
    return vec4<f32>(
        f32(first >> 8u),
        f32(second >> 8u),
        f32(third >> 8u),
        f32(fourth >> 8u),
    ) / 16777216.0;
}

// Smooth noise of three coordinates, from 0 to 1, with a cell a unit wide. The foam's lace is made
// of it: two coordinates are the world's metres and the third is how far behind the crest the
// foam is, so that the lace is not the same at every distance behind it.
fn value_noise3(point: vec3<f32>, salt: u32) -> f32 {
    let base = floor(point);
    let fraction = point - base;
    let blend = fraction * fraction * (3.0 - 2.0 * fraction);
    let cell = vec2<i32>(base.xy);
    let low = salt ^ pcg(bitcast<u32>(i32(base.z)));
    let high = salt ^ pcg(bitcast<u32>(i32(base.z) + 1));
    let a = mix(hash4(cell, low).x, hash4(cell, high).x, blend.z);
    let b = mix(hash4(cell + vec2<i32>(1, 0), low).x, hash4(cell + vec2<i32>(1, 0), high).x, blend.z);
    let c = mix(hash4(cell + vec2<i32>(0, 1), low).x, hash4(cell + vec2<i32>(0, 1), high).x, blend.z);
    let d = mix(hash4(cell + vec2<i32>(1, 1), low).x, hash4(cell + vec2<i32>(1, 1), high).x, blend.z);
    return mix(mix(a, b, blend.x), mix(c, d, blend.x), blend.y);
}

fn turned(direction: vec2<f32>, angle: f32) -> vec2<f32> {
    let sine = sin(angle);
    let cosine = cos(angle);
    return vec2<f32>(
        direction.x * cosine - direction.y * sine,
        direction.x * sine + direction.y * cosine,
    );
}

// A layer of short light marks on a lattice of square cells that is carried along with
// `velocity` (m/s). Each cell holds one mark, if its draw says so (`density`), put a little
// off the middle and a little turned from `direction`, and it never reaches out of its cell, so a pixel
// reads one cell. A mark lasts `life` seconds and there are two lattices half a life apart, each fading in
// and out over its life, so that nothing pops and the marks do not stay where they began: they
// drift, appear and fade. A mark is a thin leaf, widest in the middle (`soft` makes it a broad
// streak with no edge instead). Returns how much of the pixel is mark, from 0 to 1.
fn marks(
    point: vec2<f32>,
    time: f32,
    velocity: vec2<f32>,
    direction: vec2<f32>,
    cell_size: f32,
    half_length: f32,
    half_width: f32,
    density: f32,
    life: f32,
    salt: u32,
    soft: bool,
    footprint: f32,
) -> f32 {
    var total = 0.0;
    for (var lattice = 0; lattice < 2; lattice = lattice + 1) {
        let shifted = time / life + 0.5 * f32(lattice);
        let epoch = floor(shifted);
        let age = shifted - epoch;
        // the two lattices' fades add up to 1 at every moment
        let fade = 1.0 - abs(2.0 * age - 1.0);
        let carried = point - velocity * (age * life);
        let cell_float = floor(carried / cell_size);
        let draw = hash4(vec2<i32>(cell_float), salt + bitcast<u32>(i32(epoch)) * 2u + u32(lattice));
        if (draw.x < density) {
            let centre = (cell_float + vec2<f32>(0.5) + (draw.yz - vec2<f32>(0.5)) * 0.4) * cell_size;
            let way = turned(direction, (draw.w - 0.5) * 0.7);
            let offset = carried - centre;
            let along = dot(offset, way) / half_length;
            let across = abs(dot(offset, vec2<f32>(-way.y, way.x)));
            let leaf = saturate(1.0 - along * along);
            if (soft) {
                let edge = saturate(1.0 - across / half_width);
                total = total + fade * edge * edge * leaf;
            } else {
                let width = half_width * leaf;
                let pixel = max(footprint, 0.0001);
                total = total + fade * saturate((width - across) / pixel + 0.5) * saturate(2.0 * width / pixel);
            }
        }
    }
    // far off, a pixel is many cells: the marks' average is what it shows
    let average = density * (select(2.0, 1.2, soft)) * half_length * half_width / (cell_size * cell_size);
    let seen = 1.0 - smoothstep(0.3 * cell_size, 0.8 * cell_size, footprint);
    return mix(average, total, seen);
}

// A table of the physics, read by interpolation in the square root of the depth, in which a
// wave's own square root goes away and the tables are straight lines near the shore. They go to
// TABLE_DEPTH; deeper than that the last entry is read.
fn table_position(depth: f32) -> vec2<f32> {
    let spot = sqrt(clamp(depth / TABLE_DEPTH, 0.0, 1.0)) * f32(TABLE_STEPS);
    let index = min(floor(spot), f32(TABLE_STEPS - 1));
    return vec2<f32>(index, spot - index);
}

fn table_entry(which: i32, index: i32) -> f32 {
    let slot = index >> 2u;
    var word: vec4<f32>;
    if (which == 0) {
        word = world.travel[slot];
    } else if (which == 1) {
        word = world.lengths[slot];
    } else {
        word = world.shoaling[slot];
    }
    return word[index & 3];
}

fn table_at(which: i32, depth: f32) -> f32 {
    let at = table_position(depth);
    let index = i32(at.x);
    return mix(table_entry(which, index), table_entry(which, index + 1), at.y);
}

// How long a wave takes to get to the shore from this depth, in seconds, up a beach of slope 1: divide
// by the slope of the beach it is on.
fn travel_time(depth: f32) -> f32 {
    return table_at(0, depth);
}

// How long a wave is at this depth, in metres.
fn wavelength_at(depth: f32) -> f32 {
    return table_at(1, depth);
}

// How much higher than in deep water a wave is at this depth.
fn shoaling_at(depth: f32) -> f32 {
    return table_at(2, depth);
}

// The ripples a wind raises over `fetch` metres of water: the wind sea's height, the wavelength
// and the group speed of its ripples, and how much of the water they cover.
fn ripples_at(fetch: f32) -> vec4<f32> {
    let spot = clamp(log(max(fetch, 1.0)) / log(RIPPLE_REACH), 0.0, 1.0) * f32(RIPPLE_STEPS);
    let index = min(i32(floor(spot)), RIPPLE_STEPS - 1);
    return mix(world.ripples[index], world.ripples[index + 1], spot - f32(index));
}

// How fast the marks of a water go, from its flow, the speed the ripples go through it at and the
// current the wind drives: the same rule as `waves::mark_velocity`, which has the reasoning and the
// tests. The part of the wind's drift that is against the current goes out as the current grows.
fn mark_velocity(flow: vec2<f32>, wave: vec2<f32>, wind_current: vec2<f32>) -> vec2<f32> {
    let drift = wave + wind_current;
    let speed = length(flow);
    if (speed < 0.000001) {
        return drift;
    }
    let along = flow / speed;
    let against = min(dot(drift, along), 0.0);
    let follows = smoothstep(0.0, FLOW_FOLLOWED_AT, speed);
    return flow + drift - follows * against * along;
}

fn field_at(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(water_data, water_data_sampler, uv, 0.0);
}

// How much of the water here is the sea, from 0 to 1.
fn share_at(uv: vec2<f32>) -> f32 {
    return saturate(field_at(uv).w - 1.0);
}

// Where a chunk's picture coordinates are in its field: the field has a texel at every metre, from
// the chunk's north west corner, the picture's inner part is the chunk, and a texel's middle is
// where its sample is.
fn data_uv(uv: vec2<f32>) -> vec2<f32> {
    let inner = clamp((uv - vec2<f32>(INNER_MIN)) / INNER_SPAN, vec2<f32>(0.0), vec2<f32>(1.0));
    return (inner * f32(DATA_CELLS) + vec2<f32>(0.5)) / f32(DATA_ACROSS);
}

// How the depth changes to the east and to the north, per metre, over a few metres: where the
// shore is, from the water's own depth. At the chunk's edge the two samples are moved inwards, so that
// the slope is one-sided there and not halved by the field's last texel going on: a wave's phase
// is made from the slope, and a seam of it every 128 m would show.
fn depth_slope(uv_data: vec2<f32>) -> vec2<f32> {
    let metres = 3.0;
    let step_uv = metres / f32(DATA_ACROSS);
    let lowest = 0.5 / f32(DATA_ACROSS);
    let highest = 1.0 - lowest;
    let low = clamp(uv_data - vec2<f32>(step_uv), vec2<f32>(lowest), vec2<f32>(highest));
    let high = clamp(uv_data + vec2<f32>(step_uv), vec2<f32>(lowest), vec2<f32>(highest));
    let apart = max((high - low) * f32(DATA_ACROSS), vec2<f32>(0.5));
    let east = field_at(vec2<f32>(high.x, uv_data.y)).x - field_at(vec2<f32>(low.x, uv_data.y)).x;
    let south = field_at(vec2<f32>(uv_data.x, high.y)).x - field_at(vec2<f32>(uv_data.x, low.y)).x;
    return vec2<f32>(east / apart.x, -south / apart.y);
}

// How far the water goes from here towards where the wind comes from, in metres, before a bank:
// the fetch. It looks up to 138 m in 16 strides that grow, in the chunk's field, which is as far
// as the field goes (past the chunk's side the field's last texel goes on, which reads as more
// water). The bank is where the field's wetness crosses a half, found between two strides.
fn fetch_upwind(uv_data: vec2<f32>, upwind: vec2<f32>) -> f32 {
    let per_metre = vec2<f32>(upwind.x, -upwind.y) / f32(DATA_ACROSS);
    var distance = 0.0;
    var stride = 1.0;
    var wet = min(field_at(uv_data).w, 1.0);
    for (var index = 0; index < 16; index = index + 1) {
        let next = distance + stride;
        let next_wet = min(field_at(uv_data + per_metre * next).w, 1.0);
        if (next_wet < 0.5) {
            let share = saturate((wet - 0.5) / max(wet - next_wet, 0.0001));
            return distance + stride * share;
        }
        wet = next_wet;
        distance = next;
        stride = stride * 1.25;
    }
    return distance;
}

// The foam behind a crest (it reaches no further back than a share of the wavelength, the way a bore's
// foam sits on the front of the wave and not all the way to the next crest): `phase` is where in its cycle the wave is here (a whole number at the
// crest), the foam thins away behind the crest as the wave goes on, over the distance it goes in the
// foam's lifetime, and is a lace and not a smear.
fn crest_foam(point: vec2<f32>, phase: f32, wave_length: f32, footprint: f32) -> f32 {
    let behind = fract(phase) * wave_length;
    let trail = max(wave_length / world.sea.y * FOAM_LIFETIME, 0.05);
    let thinning = exp(-behind / trail) * (1.0 - smoothstep(FOAM_FULL_BY * wave_length, FOAM_GONE_BY * wave_length, behind));
    let crest_number = bitcast<u32>(i32(floor(phase)));
    let lace_seen = 1.0 - smoothstep(0.4, 1.2, footprint);
    let lace = mix(0.5, value_noise3(vec3<f32>(point / 1.3, behind / 1.1), crest_number), lace_seen);
    return smoothstep(0.46, 0.6, thinning + (lace - 0.5) * 0.9) * thinning;
}

// A number from 0 to 1 that belongs to a wave of the sea, as the wave's height relative to the
// significant height: Rayleigh distributed, the chance of a wave higher than H being exp(-2 (H / Hs)^2)
// (Longuet-Higgins 1952), so H / Hs = sqrt(-ln(u) / 2), the highest being that of WAVES_IN_A_STORM.
fn relative_height(uniform: f32) -> f32 {
    return sqrt(-0.5 * log(clamp(uniform, 1.0 / WAVES_IN_A_STORM, 1.0)));
}

// How high this crest is here relative to the significant height. A crest is a few directions' waves
// added, so its height is alike over a stretch of it (`world.sea.z` metres, `waves::crest_stretch`)
// and then another: a draw for each stretch of each crest, the stretches placed differently for each
// crest, and the heights blended over the stretches' edges so that a crest does not step. It is a
// function of the crest's number and of where along the crest the point is, which is the world's
// metres: it repeats, and nothing pops as a crest goes in.
fn crest_height(crest_number: i32, along: f32) -> f32 {
    let stretch = max(world.sea.z, 1.0);
    let shift = hash4(vec2<i32>(crest_number, 7), 301u).x;
    let place = along / stretch + shift;
    let cell = floor(place);
    let first = relative_height(hash4(vec2<i32>(i32(cell), crest_number), 311u).x);
    let second = relative_height(hash4(vec2<i32>(i32(cell) + 1, crest_number), 311u).x);
    return mix(first, second, smoothstep(0.3, 0.7, place - cell));
}

// The heights of the crest this point is behind (the first) and of the wave there, which goes from
// that crest's to the next one's as the phase goes from one whole number to the next, so that a tone made
// of it has no step at a crest or a trough (the second). The foam is the first's: a bore's front is sharp.
fn heights_at(phase: f32, along: f32) -> vec2<f32> {
    let number = i32(floor(phase));
    let this_crest = crest_height(number, along);
    let next_crest = crest_height(number + 1, along);
    return vec2<f32>(this_crest, mix(this_crest, next_crest, smoothstep(0.0, 1.0, fract(phase))));
}

// The swell: its tone and its foam at a point of the sea `depth` metres deep. Where the bed slopes, a
// wave's place in its cycle is where in the beach's travel time it is (the time to the shore up a
// beach of slope 1 over the slope here): the crests lie along the lines of equal depth, closer together
// as the water shallows, and go shoreward. Each crest has its own height (`crest_height`) from the
// sea's, the wave's way in from the wind and the shoaling; it breaks where that is as much as 78 per
// cent of the depth under it, and **a broken wave stays broken to the shore**: a bore of foam whose height
// is held at that 78 per cent of the depth, so every crest inside the surf zone carries foam, and
// the number of lines is the zone's width over the wavelength there. Where the bed is flat, a plane
// wave goes the wind's way over the depth it really has, and breaks too if it is too high for that
// depth. No depth of the sea is a constant here but the tables' end.
fn swell(
    point: vec2<f32>,
    depth_here: f32,
    raw_depth: f32,
    shoreward: vec2<f32>,
    steepness: f32,
    bed_slope: f32,
    beach_share: f32,
    has_shore: f32,
    open: f32,
    time: f32,
    footprint: f32,
) -> vec2<f32> {
    var tone = 0.0;
    var foam = 0.0;
    let height_deep = world.sea.x;
    let period = world.sea.y;
    if (height_deep < 0.003) {
        return vec2<f32>(0.0);
    }
    let toward = world.wind.yz;
    // a bar that has water behind it is not a beach: the waves reach it over a depth of no less than
    // the bar's, and what breaks on it breaks little, and there is no beach for the last wave to run up
    let depth = mix(depth_here, max(depth_here, MOUTH_DEPTH), open);
    // a sloping bed is a beach to the depth the tables go to; a flat one is a floor
    // a bar with water behind it is no beach, and its depth contours are no rows of waves
    let near = smoothstep(BEACH_FROM, 2.0 * BEACH_FROM, steepness)
        * (1.0 - smoothstep(TABLE_DEPTH - 1.5, TABLE_DEPTH, depth))
        * beach_share
        * (1.0 - open);
    let far = 1.0 - near;
    // the floor: a plane wave, as long and as high as it is over the depth the bed has
    if (far > 0.0) {
        // one wavelength for the plane wave whatever the depth under it (a phase made as x over a length that
        // changes with x would crowd the crests into swirls where the bed is uneven); the wave's height is the depth's
        let floor_length = wavelength_at(TABLE_DEPTH);
        let far_phase = time / period - dot(point, toward) / floor_length;
        let relative = heights_at(far_phase, dot(point, vec2<f32>(-toward.y, toward.x)));
        let floor_height = height_deep * shoaling_at(depth) * relative.y;
        tone = tone + far * FAR_TONE * saturate(floor_height / FULL_TONE_HEIGHT) * cos(TAU * far_phase);
        let floor_broken = (1.0 - MOUTH_BREAKING_LOST * open)
            * smoothstep(0.9, 1.05, height_deep * shoaling_at(depth) * relative.x / (BREAKER_INDEX * max(depth, 0.02)));
        if (floor_broken > 0.0) {
            foam = far * floor_broken * crest_foam(point, far_phase, floor_length, footprint);
        }
    }
    if (near > 0.0) {
        // how much of the wave's height gets in from the way it comes: sqrt(cos) of its angle to the shore's normal
        let incidence = mix(1.0, sqrt(saturate(dot(toward, shoreward))), has_shore);
        let phase = (time + travel_time(depth) / max(bed_slope, BEACH_FROM)) / period;
        let relative = heights_at(phase, dot(point, vec2<f32>(-shoreward.y, shoreward.x)));
        let grown = height_deep * incidence * shoaling_at(depth);
        let height = grown * relative.y;
        // the bore: a wave that has broken is held at the breaker index of the depth
        let held = min(height, BREAKER_INDEX * depth);
        let crest = 0.5 + 0.5 * cos(TAU * phase);
        tone = tone + near * NEAR_TONE * saturate(held / FULL_TONE_HEIGHT) * (smoothstep(0.45, 0.9, crest) - 0.35);
        let broken = (1.0 - MOUTH_BREAKING_LOST * open)
            * smoothstep(0.9, 1.05, grown * relative.x / (BREAKER_INDEX * max(depth, 0.02)));
        let wave_length = wavelength_at(depth);
        foam = max(foam, near * broken * crest_foam(point, phase, wave_length, footprint));
        // the last metres, where the last wave runs up the beach, as high as the wave is
        let swash = (1.0 - open) * (1.0 - smoothstep(0.03, 0.22, raw_depth)) * smoothstep(0.03, 0.2, height);
        let behind = fract(phase) * wave_length;
        let lace_seen = 1.0 - smoothstep(0.4, 1.2, footprint);
        let wash = mix(0.5, value_noise3(vec3<f32>(point / 1.8, behind / 1.4), bitcast<u32>(i32(floor(phase))) + 17u), lace_seen);
        foam = max(foam, near * swash * smoothstep(0.35, 0.6, wash + 0.2 * swash) * 0.85);
    }
    return vec2<f32>(tone, foam);
}

// The water: `water` is its colour from the picture, with the generator's tint.
fn living_water(point: vec2<f32>, uv: vec2<f32>, water: vec3<f32>, footprint: f32) -> vec3<f32> {
    let time = view.water.x;
    let uv_data = data_uv(uv);
    let field = field_at(uv_data);
    let raw_depth = field.x;
    let depth = max(raw_depth, DEPTH_FLOOR);
    let flow = field.yz;
    // how much of this water is the sea: a river is none and the sea all, and a mouth is between
    let sea_share = saturate(field.w - 1.0);
    let toward = world.wind.yz;

    var colour = water;
    // where the sea and a fresh water meet the drawing has two fills and a line between them. The line is the
    // generator's and stays in the drawing; the living water's base is the drawing's colour averaged along the
    // way the sea share changes, over the width of that change (MOUTH_BLEND each side of the middle), so that
    // one tone goes over into the other as the water does and the eye finds no line.
    let mixing = smoothstep(0.0, 0.1, sea_share) * (1.0 - smoothstep(0.9, 1.0, sea_share));
    if (mixing > 0.0) {
        let probe = 6.0 / f32(DATA_ACROSS);
        let across = vec2<f32>(
            share_at(uv_data + vec2<f32>(probe, 0.0)) - share_at(uv_data - vec2<f32>(probe, 0.0)),
            share_at(uv_data + vec2<f32>(0.0, probe)) - share_at(uv_data - vec2<f32>(0.0, probe)),
        );
        if (length(across) > 0.0001) {
            let way = normalize(across) * (INNER_SPAN / f32(DATA_CELLS)) * (MOUTH_BLEND / 3.0);
            var sum = vec4<f32>(0.0);
            for (var tap = -3; tap <= 3; tap = tap + 1) {
                let weight = 1.0 - abs(f32(tap)) / 4.0;
                sum = sum + weight * textureSampleLevel(water_cover, water_cover_sampler, uv + way * f32(tap), 0.0);
            }
            if (sum.a > 0.001) {
                colour = mix(colour, sum.rgb / sum.a, mixing);
            }
        }
    }
    // the shallows are paler towards the bank and the deep a little darker
    colour = mix(colour, SHALLOW_COLOUR, SHALLOW_AMOUNT * (1.0 - smoothstep(0.0, SHALLOW_DEPTH, depth)));
    colour = colour * (1.0 - DEEP_DARKEN * smoothstep(DEEP_FROM, SEA_FLOOR, depth));

    var foam = 0.0;
    if (sea_share > 0.01) {
        let slope = depth_slope(uv_data);
        let steepness = length(slope);
        let shoreward = -slope / max(steepness, 0.0001);
        let has_shore = smoothstep(BEACH_FROM, 2.0 * BEACH_FROM, steepness);
        // is the shore this slope goes to a beach or a bar with water behind it? Where the depth
        // would be nothing, a few metres on, is there water or land?
        let to_shore = raw_depth / max(steepness, 0.0001);
        let beyond = uv_data + vec2<f32>(shoreward.x, -shoreward.y) * (min(to_shore, 120.0) + 3.0) / f32(DATA_ACROSS);
        // the field only says what is past the shore where it reaches that far: a slope that takes the water
        // out of the chunk before the shore is a beach as far as is known (the generator's 1 in 13 beach takes
        // 33 m to the shore, a 1 in 50 one 120 m)
        let known = f32(all(beyond >= vec2<f32>(0.5 / f32(DATA_ACROSS))) && all(beyond <= vec2<f32>(1.0 - 0.5 / f32(DATA_ACROSS))));
        let open = known * has_shore * smoothstep(0.4, 0.9, min(field_at(beyond).w, 1.0));
        // the slope the waves' phase is made with, and whether this is a beach at all: the mean slope between
        // here and a point shoreward of it, most of the way to the shore (at most BED_REACH metres, and as far
        // as the chunk goes). It is the mean and not the local slope because the depth is stored in half floats
        // (4 mm at 6 m) and over a few metres its slope would jitter by a few per cent, which a dozen periods of
        // phase would show as streaks; shoreward and not seaward, so that the corner where a beach meets a flat
        // floor does not change it (a phase made with a slope that changes would crowd crests together there).
        // The reach is a share of the way to the shore of the steepest beach there is (the shore is at least as far
        // as that on any gentler one), and not of the local slope, which falls to nothing where a beach meets its floor.
        // A bed that does not keep its slope up to the shore (a ramp between two deeps, a join of waters) is
        // no beach, and its depth contours are no rows of waves. Short of the chunk's edge it is the local slope.
        var bed_slope = steepness;
        var beach_share = 1.0;
        let reach_to = clamp(
            uv_data + vec2<f32>(shoreward.x, -shoreward.y) * min(BED_REACH, 0.8 * raw_depth / STEEPEST_BEACH) / f32(DATA_ACROSS),
            vec2<f32>(0.5 / f32(DATA_ACROSS)),
            vec2<f32>(1.0 - 0.5 / f32(DATA_ACROSS)),
        );
        let reached = length((reach_to - uv_data) * f32(DATA_ACROSS));
        if (reached >= BED_REACH_LEAST) {
            let mean_slope = (raw_depth - field_at(reach_to).x) / reached;
            bed_slope = max(mean_slope, BEACH_FROM);
            beach_share = smoothstep(0.6, 0.85, mean_slope / max(steepness, 0.0001));
        }
        let moving = swell(point, depth, raw_depth, shoreward, steepness, bed_slope, beach_share, has_shore, open, time, footprint);
        colour = colour * (1.0 + sea_share * moving.x);
        foam = sea_share * moving.y;
    }

    // how much of a river it is: marks along the current, from none at a still water to all of them
    let flow_speed = length(flow);
    let river = smoothstep(RIVER_FROM, RIVER_FULL, flow_speed);
    var light = 0.0;
    // ripples from the wind over the fetch this water has upwind; below the wind that raises
    // them the water is glassy and nothing is looked up
    if (world.wind.x > ONSET) {
        let fetch = clamp(fetch_upwind(uv_data, -toward) - FIELD_MARGIN, 0.0, RIPPLE_REACH);
        let ripples = ripples_at(fetch);
        let wave_length = ripples.y;
        if (ripples.w > 0.002) {
            let crest_way = vec2<f32>(-toward.y, toward.x);
            let velocity = mark_velocity(flow, toward * ripples.z, toward * world.wind.w);
            let half_length = max(0.65 * wave_length, 0.02);
            light = light + MARK_STRENGTH * marks(
                point, time, velocity, crest_way,
                clamp(2.6 * wave_length, 0.25, 4.0), half_length, max(0.14 * half_length, 0.004),
                0.66 * ripples.w * (1.0 - 0.7 * river), 3.0, 11u, false, footprint,
            );
            light = light + GUST_STRENGTH * marks(
                point, time, velocity, crest_way,
                12.0 * wave_length, 3.6 * wave_length, 1.2 * wave_length,
                0.9 * ripples.w * (1.0 - river), 9.0, 23u, true, footprint,
            );
        }
    }
    // marks carried by a current, along it, longer and denser the faster it is
    if (river > 0.001) {
        let velocity = mark_velocity(flow, vec2<f32>(0.0), toward * world.wind.w);
        light = light + MARK_STRENGTH * marks(
            point, time, velocity, flow / flow_speed,
            0.9, 0.12 + 0.3 * river, 0.035, 0.9 * river, 4.0, 37u, false, footprint,
        );
    }
    colour = mix(colour, MARK_COLOUR, saturate(light));
    colour = mix(colour, SWASH_COLOUR, 0.5 * sea_share * (1.0 - smoothstep(0.02, 0.2, raw_depth)));
    colour = mix(colour, FOAM_COLOUR, FOAM_STRENGTH * saturate(foam));
    return colour;
}

// A colour from an angle: red at east, going through green-yellow at north and cyan at west to violet at south.
fn hue_colour(angle: f32) -> vec3<f32> {
    let turn = angle / TAU;
    return clamp(abs(fract(turn + vec3<f32>(0.0, 2.0 / 3.0, 1.0 / 3.0)) * 6.0 - 3.0) - 1.0, vec3<f32>(0.0), vec3<f32>(1.0));
}

fn ramp3(amount: f32, low: vec3<f32>, middle: vec3<f32>, high: vec3<f32>) -> vec3<f32> {
    return mix(mix(low, middle, saturate(amount * 2.0)), high, saturate(amount * 2.0 - 1.0));
}

// The debug views (`debug_view.rs`): what the shader is given in false colour, in place of the look. `drawing`
// is the picture's own colour, shown dimmed where there is no water, so that the water is seen where it lies.
// Where the shader paints at all is `cover.a`, and where the field says there is water is its wetness, a half or more.
fn debug_colour(view_index: u32, drawing: vec3<f32>, uv: vec2<f32>, cover: vec4<f32>) -> vec3<f32> {
    let field = field_at(data_uv(uv));
    let wet = field.w >= 0.5;
    let painted = cover.a > 0.004;
    let dimmed = mix(drawing, vec3<f32>(0.8), 0.6);
    let tint = cover.rgb / max(cover.a, 0.004);
    var colour = dimmed;
    switch view_index {
        // 1, depth: no depth in water is magenta, then shallow yellow to the tables' deepest, dark blue
        case 1u: {
            if (wet || painted) {
                // water the drawing has and the shader paints, with no depth: the bug this view is for (the field's
                // margin past the drawn shore has none either, and is no bug)
                if (field.x < 0.005 && cover.a > 0.5) {
                    colour = vec3<f32>(1.0, 0.0, 0.8);
                } else {
                    colour = ramp3(sqrt(saturate(field.x / TABLE_DEPTH)), vec3<f32>(1.0, 0.95, 0.55), vec3<f32>(0.1, 0.65, 0.6), vec3<f32>(0.1, 0.1, 0.45));
                }
            }
        }
        // 2, flow: the way it goes is the hue and the speed the strength, from grey
        case 2u: {
            if (wet || painted) {
                let speed = length(field.yz);
                colour = vec3<f32>(0.6);
                if (speed > 0.01) {
                    colour = mix(colour, hue_colour(atan2(field.z, field.y)), smoothstep(0.0, RIVER_FULL, speed));
                }
            }
        }
        // 3, kind: the tint of the drawing's water, its differences stretched
        case 3u: {
            if (painted) {
                let lum = dot(tint, vec3<f32>(0.3, 0.59, 0.11));
                colour = saturate(vec3<f32>(lum) + 8.0 * (tint - vec3<f32>(lum)));
            }
        }
        // 4, sea: fresh orange to the sea's blue
        case 4u: {
            if (wet || painted) {
                colour = mix(vec3<f32>(1.0, 0.6, 0.1), vec3<f32>(0.1, 0.3, 0.9), saturate(field.w - 1.0));
            }
        }
        // 5, wetness: the weight the shader paints with in red and whether the field has water in green
        case 5u: {
            if (wet || painted) {
                colour = vec3<f32>(cover.a, select(0.0, 1.0, wet), 0.0);
            }
        }
        // 6, filled: water in the field where the drawing has none
        case 6u: {
            if (wet && cover.a < 0.5) {
                colour = vec3<f32>(1.0, 0.5, 0.0);
            } else if (wet || painted) {
                colour = vec3<f32>(0.7, 0.85, 1.0);
            }
        }
        default: {}
    }
    return colour;
}

// The ground with the water of its chunk painted over the picture.
@fragment
fn ground_water_main(fragment: GroundFragment) -> @location(0) vec4<f32> {
    let texel = textureSample(picture, picture_sampler, fragment.uv);
    let cover = textureSample(water_cover, water_cover_sampler, fragment.uv);
    // how many metres a pixel is across, the larger way: the screen's derivatives are taken here, where
    // every pixel of a quad takes the same way
    let footprint = max(length(dpdx(fragment.world)), length(dpdy(fragment.world)));
    if (texel.a <= 0.0) {
        discard;
    }
    var colour = texel.rgb / texel.a;
    let view_index = u32(view.water.y + 0.5);
    if (view_index != 0u) {
        return vec4<f32>(debug_colour(view_index, colour, fragment.uv, cover), texel.a);
    }
    if (cover.a > 0.004) {
        let living = living_water(fragment.world, fragment.uv, cover.rgb / cover.a, footprint);
        colour = mix(colour, living, cover.a);
    }
    return vec4<f32>(colour, texel.a);
}
