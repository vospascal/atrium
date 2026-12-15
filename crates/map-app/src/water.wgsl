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
// how much of the tide's fall reaches each metre of the field, from 0 to 1, and how far below high water
// its water falls at most, in metres
@group(2) @binding(4) var water_tide: texture_2d<f32>;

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
    // how much higher the wave is where a current runs against it (`wave_current.rs`): at each depth of the
    // tables, CURRENT_STEPS + 1 currents from still water to CURRENT_TABLE_MOST m/s, depth after depth
    current: array<vec4<f32>, CURRENT_VECS>,
    // where the grid of the shelter is: its west and north sides in metres, one over its width and its height
    shelter: vec4<f32>,
    // the look: a vec4 for each key of `water.look`, in the file's order
    look: array<vec4<f32>, LOOK_VECS>,
}
@group(1) @binding(1) var<uniform> world: WaterWorld;
// How much of the open sea's wave height reaches each place of the map under this wind (`shelter.rs`): one small
// grid over the whole map, all of it in the open and none behind land.
@group(1) @binding(2) var shelter_map: texture_2d<f32>;
@group(1) @binding(3) var shelter_sampler: sampler;

const TAU: f32 = 6.28318530718;

// The numbers that are choices of the eye are not constants here: they are the look (`water.look`, `look.rs`), a
// uniform read through `look_<key>()`, whose functions are written in front of this file. What stays a constant
// below is physics, a size of the data, or a geometry of the shader that is not a taste.

// the slope of a bed from which it is a beach: 1 in 330 (a flatter one is a floor), and the full beach from twice
// that. The generator's outer stretch is 1 in 100, so it is a beach; the depth says where the floor begins
const BEACH_FROM: f32 = 0.003;
// the slope from which a bed is a bank (the cut of a creek in the sea, 1 in 5), not a beach: the phase is made from
// the depth with a beach's slope, and over a bank ten times as steep it would crowd its rows ten times as close.
// The generator's beach is at most 1 in 50 (0.02); this is from 1 in 20 and a bank in full from 1 in 10
const BANK_FROM: f32 = 0.05;

struct GroundFragment {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) world: vec2<f32>,
    // how much of the ground here is bare dry sand, from the mesh (`Ground::bare_sand`)
    @location(2) bare_sand: f32,
    // how much of it is grown over with grass the drawing does not have (`Ground::grass`)
    @location(3) grass: f32,
    // how much of it is a landmark's concrete footing (`Ground::footing`)
    @location(4) footing: f32,
    // how far a crop's nearest tramline is, signed, from -`TRAMLINE_TOLD` at 0 to `TRAMLINE_TOLD` at 1
    // (`Ground::tramline`)
    @location(5) tramline: f32,
}

// The colour the drawing has a meadow in (`TileKind::Meadow`'s), which ground grown over with grass the
// drawing does not have is greened towards, and how much of it at most: the drawing's sand shows a little
// through, as a dune's grass is thinner than a meadow's (by eye).
const GRASS_GROUND: vec3<f32> = vec3<f32>(MEADOW_RED / 255.0, MEADOW_GREEN / 255.0, MEADOW_BLUE / 255.0);
const GRASS_GROUND_MOST: f32 = 0.8;
// The concrete footing round a lighthouse's foot (`landmarks::FOOTING_COLOUR`).
const FOOTING: vec3<f32> = vec3<f32>(FOOTING_RED / 255.0, FOOTING_GREEN / 255.0, FOOTING_BLUE / 255.0);
// The bare soil of a tramline's wheel tracks (`plants::SOIL_COLOUR`).
const SOIL: vec3<f32> = vec3<f32>(SOIL_RED / 255.0, SOIL_GREEN / 255.0, SOIL_BLUE / 255.0);

// The drawn ground with what the drawing does not have on it: grass, a footing, the wheel tracks of a crop's
// tramlines, their edge softened over a pixel (`footprint`, metres) and fading to their mean where a track is
// narrower than one. `steepness` is how fast the distance to a tramline changes per metre of ground: about 1,
// but many times that across a triangle of the mesh whose corners lie on two sides of the turn between two
// lines, from far one way to far the other, where the distance is not a distance and no track is drawn.
fn grown_and_built(colour: vec3<f32>, fragment: GroundFragment, footprint: f32, steepness: f32) -> vec3<f32> {
    let grown = mix(colour, GRASS_GROUND, fragment.grass * GRASS_GROUND_MOST);
    let distance = (2.0 * fragment.tramline - 1.0) * TRAMLINE_TOLD;
    let off_the_track = abs(abs(distance) - 0.5 * TRAMLINE_TRACKS) - 0.5 * TRACK_WIDTH;
    let in_the_track = clamp(0.5 - off_the_track / max(footprint, 0.001), 0.0, 1.0)
        * min(1.0, TRACK_WIDTH / max(footprint, 0.001))
        * select(0.0, 1.0, steepness < 3.0);
    let tracked = mix(grown, SOIL, in_the_track);
    return mix(tracked, FOOTING, fragment.footing);
}

// How many metres the distance to a crop's tramline changes per metre of ground here (`grown_and_built`): taken
// where every pixel of a quad takes the same way, as all derivatives must be.
fn tramline_steepness(fragment: GroundFragment, footprint: f32) -> f32 {
    let change = max(abs(dpdx(fragment.tramline)), abs(dpdy(fragment.tramline))) * 2.0 * TRAMLINE_TOLD;
    return change / max(footprint, 0.0001);
}

// The chunk's mesh with its world position carried to the fragment.
@vertex
fn vertex_ground(vertex: WorldVertex) -> GroundFragment {
    var fragment: GroundFragment;
    fragment.clip = project(vertex.position);
    fragment.uv = vertex.uv;
    fragment.world = vertex.position.xy;
    fragment.bare_sand = vertex.colour.r;
    fragment.grass = vertex.colour.g;
    fragment.footing = vertex.colour.b;
    fragment.tramline = vertex.colour.a;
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
    // far off, a pixel is many cells: the marks' average is what it shows, and no mark is made
    let average = density * (select(2.0, 1.2, soft)) * half_length * half_width / (cell_size * cell_size);
    let seen = detail_seen(cell_size, footprint);
    if (seen <= 0.0) {
        return average;
    }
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

// How much higher the swell is in water `depth` deep where a current of `against` m/s runs against the
// way it goes (below 0 with it, which lowers it a little and is read as still water): by the wave action it
// carries, which piles up where the current slows it (`wave_current.rs`). Where the current blocks the
// wave the table holds 4, and the wave breaks.
fn raised_by_current(depth: f32, against: f32) -> f32 {
    let at = table_position(depth);
    let spot = clamp(against / CURRENT_TABLE_MOST, 0.0, 1.0) * f32(CURRENT_STEPS);
    let current = min(floor(spot), f32(CURRENT_STEPS - 1));
    let across = spot - current;
    let row = i32(at.x) * (CURRENT_STEPS + 1) + i32(current);
    let next_row = row + CURRENT_STEPS + 1;
    let here = mix(current_entry(row), current_entry(row + 1), across);
    let deeper = mix(current_entry(next_row), current_entry(next_row + 1), across);
    return mix(here, deeper, at.y);
}

fn current_entry(index: i32) -> f32 {
    return world.current[index >> 2u][index & 3];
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

// How much of the tide's fall reaches the water here, from 0 to 1.
fn tide_at(uv: vec2<f32>) -> f32 {
    return textureSampleLevel(water_tide, water_data_sampler, uv, 0.0).x;
}

// How far below high water the water here falls at most, in metres: the tide's range, or less in a
// groove a stream runs down over the sea's sand, which keeps the stream's water when the tide is out.
fn fall_at_most(uv: vec2<f32>) -> f32 {
    return textureSampleLevel(water_tide, water_data_sampler, uv, 0.0).y;
}

// How much of the water here is the sea, from 0 to 1.
fn share_at(uv: vec2<f32>) -> f32 {
    return saturate(field_at(uv).w - 1.0);
}

// Where a chunk's picture coordinates are in its field: the field has a texel at every metre, from
// DATA_MARGIN metres outside the chunk's north west corner (the neighbours' water, so that what is measured
// round a point is not cut short at the chunk's side), the picture's inner part is the chunk, and a texel's
// middle is where its sample is.
fn data_uv(uv: vec2<f32>) -> vec2<f32> {
    let inner = clamp((uv - vec2<f32>(INNER_MIN)) / INNER_SPAN, vec2<f32>(0.0), vec2<f32>(1.0));
    return (inner * f32(DATA_CELLS) + vec2<f32>(f32(DATA_MARGIN) + 0.5)) / f32(DATA_ACROSS);
}

// How the depth changes to the east and to the north, per metre, over SLOPE_BASE metres each way: whether the bed
// slopes at all and how steeply. The field holds the neighbours' water that far past the chunk's side, so the
// same metres are read from both sides of it and the slope has no seam there; and past the map's rim the water is
// carried on that far (`water_field.rs`), so the map's own edge is no cliff.
const SLOPE_BASE: f32 = 6.0;

fn depth_slope(uv_data: vec2<f32>) -> vec2<f32> {
    let step_uv = SLOPE_BASE / f32(DATA_ACROSS);
    let east = field_at(uv_data + vec2<f32>(step_uv, 0.0)).x - field_at(uv_data - vec2<f32>(step_uv, 0.0)).x;
    let north = field_at(uv_data - vec2<f32>(0.0, step_uv)).x - field_at(uv_data + vec2<f32>(0.0, step_uv)).x;
    return vec2<f32>(east, north) / (2.0 * SLOPE_BASE);
}

// The depth with the creases rounded: the mean over a ring a few metres round the point (`look_surf_smooth`, no
// more than the field's margin). Where two coasts meet the depth has a crease (the nearest shore changes), which
// in the depth of a wave's phase would be a sharp chevron in every row of the surf; over a few metres it is a
// rounded corner. A straight slope is the same mean as the depth itself, and it is the same from both sides of a
// chunk's side: the ring reads the neighbour's water there, and past the map's rim the water carried on.
fn smoothed_depth(uv_data: vec2<f32>) -> f32 {
    let reach = min(look_surf_smooth(), f32(DATA_MARGIN)) / f32(DATA_ACROSS);
    var sum = field_at(uv_data).x * 2.0;
    for (var tap = 0; tap < 8; tap = tap + 1) {
        let angle = f32(tap) * TAU / 8.0;
        sum = sum + field_at(uv_data + vec2<f32>(cos(angle), sin(angle)) * reach).x;
    }
    return sum / 10.0;
}

// How far the water goes from here towards where the wind comes from, in metres, before a bank:
// the fetch. It looks up to 138 m in 16 strides that grow, in the chunk's field, which is as far
// as the field goes (past the field's margin its last texel goes on, which reads as more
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

// How large a hole of the foam's lace is, as a share of the lattice of its noise: the noise goes from
// one value to the next over a cell, and what the eye takes for one hole is a little over half of that.
// By eye: it is where the lace went over into grey before this was a rule (a pixel of 0.4 to 1.2 m for
// a lattice of 2.2 m).
const LACE_HOLE: f32 = 0.64;

// How large a hole in the wash of the last wave on the beach is, in metres. By eye, and the foam's at
// its usual lattice: the two went over into grey at the same pixel before this was a rule.
const SWASH_HOLE: f32 = 1.4;

// A lace: value noise at `place`, from 0 to 1, whose light and dark places are `metres` across. Where
// they are too small on the screen to see it is its average, a half, and the noise is not made
// (`detail_seen`).
fn laced(place: vec3<f32>, salt: u32, metres: f32, footprint: f32) -> f32 {
    let seen = detail_seen(metres, footprint);
    if (seen <= 0.0) {
        return 0.5;
    }
    return mix(0.5, value_noise3(place, salt), seen);
}

// The foam behind a crest (it reaches no further back than a share of the wavelength, the way a bore's
// foam sits on the front of the wave and not all the way to the next crest): `phase` is where in its cycle the wave is here (a whole number at the
// crest), the foam thins away behind the crest as the wave goes on, over the distance it goes in the
// foam's lifetime, and is a lace and not a smear.
fn crest_foam(point: vec2<f32>, phase: f32, wave_length: f32, footprint: f32) -> f32 {
    let behind = fract(phase) * wave_length;
    let trail = max(wave_length / world.sea.y * FOAM_LIFETIME, 0.05);
    let thinning = exp(-behind / trail) * (1.0 - smoothstep(look_foam_full_by() * wave_length, look_foam_gone_by() * wave_length, behind));
    let crest_number = bitcast<u32>(i32(floor(phase)));
    let lace = laced(vec3<f32>(point, behind * 1.3 / 1.1) / look_foam_lace_size(), crest_number, LACE_HOLE * look_foam_lace_size(), footprint);
    return smoothstep(look_foam_edge_low(), look_foam_edge_low() + look_foam_edge_softness(), thinning + (lace - 0.5) * look_foam_lace_amount()) * thinning;
}

// A number from 0 to 1 that belongs to a wave of the sea, as the wave's height relative to the
// significant height: Rayleigh distributed, the chance of a wave higher than H being exp(-2 (H / Hs)^2)
// (Longuet-Higgins 1952), so H / Hs = sqrt(-ln(u) / 2), the highest being that of WAVES_IN_A_STORM.
fn relative_height(uniform: f32) -> f32 {
    return sqrt(-0.5 * log(clamp(uniform, 1.0 / WAVES_IN_A_STORM, 1.0)));
}

// How high this crest is here relative to the significant height. A crest is a few directions' waves
// added, so its height is alike over a stretch of it (`world.sea.z` metres, `waves::crest_stretch`)
// and then another: a draw for each patch of each crest, the patches placed differently for each
// crest, and the heights blended over the patches' edges so that a crest does not step. It is a function of the
// crest's number and of the point (the world's metres) and of nothing found on the way (not the way to the shore,
// which jumps where two coasts meet): the patches are a lattice of the world's, so a crest that bends keeps its
// heights, and nothing pops as a crest goes in.
fn crest_height(crest_number: i32, point: vec2<f32>) -> f32 {
    let stretch = max(world.sea.z, 1.0);
    let shift = hash4(vec2<i32>(crest_number, 7), 301u).xy * 64.0;
    let place = point / stretch + shift;
    let cell = floor(place);
    let blend = smoothstep(vec2<f32>(0.3), vec2<f32>(0.7), place - cell);
    let corner = vec2<i32>(cell);
    let salt = 311u + pcg(bitcast<u32>(crest_number));
    let first = relative_height(hash4(corner, salt).x);
    let second = relative_height(hash4(corner + vec2<i32>(1, 0), salt).x);
    let third = relative_height(hash4(corner + vec2<i32>(0, 1), salt).x);
    let fourth = relative_height(hash4(corner + vec2<i32>(1, 1), salt).x);
    return mix(mix(first, second, blend.x), mix(third, fourth, blend.x), blend.y);
}

// The heights of the crest this point is behind (the first) and of the wave there, which goes from
// that crest's to the next one's as the phase goes from one whole number to the next, so that a tone made
// of it has no step at a crest or a trough (the second). The foam is the first's: a bore's front is sharp.
fn heights_at(phase: f32, point: vec2<f32>) -> vec2<f32> {
    let number = i32(floor(phase));
    let this_crest = crest_height(number, point);
    let next_crest = crest_height(number + 1, point);
    return vec2<f32>(this_crest, mix(this_crest, next_crest, smoothstep(0.0, 1.0, fract(phase))));
}

// How much of the open sea's wave height reaches a point of the world, from 0 to 1: what lies upwind of it says so
// (`shelter.rs`), and not which shore is nearest, so it has no jump where the nearest shore changes.
fn reached(point: vec2<f32>) -> f32 {
    let uv = vec2<f32>(point.x - world.shelter.x, world.shelter.y - point.y) * world.shelter.zw;
    return textureSampleLevel(shelter_map, shelter_sampler, uv, 0.0).r;
}

// How much of the sea here is a beach (rows of waves made from the bed's depth) and how much a floor (a plane
// wave). A beach is where the bed slopes, and slopes down to the floor of the sea and no deeper: **it is the
// depth and the local slope that say so (a bed too steep for a beach is a bank, `BANK_FROM`) and nothing found by marching**, so that it cannot differ between
// the two sides of a chunk's edge or of a crease.
fn near_share(steepness: f32, depth: f32) -> f32 {
    return smoothstep(BEACH_FROM, 2.0 * BEACH_FROM, steepness)
        * (1.0 - smoothstep(BANK_FROM, 2.0 * BANK_FROM, steepness))
        * (1.0 - smoothstep(SEA_FLOOR - look_surf_floor_blend(), SEA_FLOOR, depth));
}

// A crest is not a ruler line: where in its cycle the wave is, moved a little by a smooth noise of the world's metres,
// a different one for each crest, so that a row of the surf is slightly wavy. The noise is of the point alone, so it
// is as continuous as the phase is; `look_surf_wobble` is the most it moves a crest, in cycles.
fn wobbled(phase: f32, point: vec2<f32>) -> f32 {
    let crest = f32(i32(floor(phase)) % 97) * 0.618;
    let noise = value_noise3(vec3<f32>(point / look_surf_wobble_size(), crest), 401u);
    return phase + look_surf_wobble() * (noise - 0.5) * 2.0;
}

// Where in its cycle a wave of the surf is at `time`: the time it takes to get from the depth here to the shore
// over the generator's bed (`Beach::travel_time`, a table of the depth alone), added to the time. It is a function
// of the depth only, so it is as continuous as the depth is: the crests are the lines of equal depth, they follow
// the shore's curve and go round a corner of the coast, and the rows are as close as the wave is slow.
fn surf_phase(depth: f32, time: f32) -> f32 {
    return (time + travel_time(min(depth, SEA_FLOOR))) / world.sea.y;
}

// The swell: its tone and its foam at a point of the sea `depth` metres deep. Where the bed slopes, a
// wave's place in its cycle is `surf_phase`: the crests lie along the lines of equal depth, closer together
// as the water shallows, and go shoreward. Each crest has its own height (`crest_height`) from the
// sea's, the share of it that gets here past the land upwind (`reached`) and the shoaling; it breaks where that is
// as much as 78 per cent of the depth under it, and **a broken wave stays broken to the shore**: a bore of foam
// whose height is held at that 78 per cent of the depth, so every crest inside the surf zone carries foam, and
// the number of lines is the zone's width over the wavelength there. Where the bed is flat (the floor), a plane
// wave goes the wind's way over the depth it really has, and breaks too if it is too high for that
// depth. Between the two (the last `look_surf_floor_blend` metres of depth before the floor) the two are
// laid over each other, each as much as it holds: the waves turn from the wind's way to the shore's through
// that stretch by one train giving way to the other, which is an approximation of refraction (the rows of the
// beach are the shore's way at once, there is no crest that bends smoothly from one to the other).
// Where the water runs against the waves (`flow`, a mui's rip) they are raised by it (`raised_by_current`), and
// the same breaking rule makes them break there: nothing places the white water.
fn swell(
    point: vec2<f32>,
    depth: f32,
    raw_depth: f32,
    slope: vec2<f32>,
    flow: vec2<f32>,
    time: f32,
    footprint: f32,
) -> vec2<f32> {
    let steepness = length(slope);
    var tone = 0.0;
    var foam = 0.0;
    // the sea's height where nothing shelters it, and what of it gets here
    let height_deep = world.sea.x * reached(point);
    let period = world.sea.y;
    if (height_deep < 0.003) {
        return vec2<f32>(0.0);
    }
    let toward = world.wind.yz;
    let near = near_share(steepness, depth);
    let far = 1.0 - near;
    // the floor: a plane wave, as long and as high as it is over the depth the bed has
    if (far > 0.0) {
        // one wavelength for the plane wave whatever the depth under it (a phase made as x over a length that
        // changes with x would crowd the crests into swirls where the bed is uneven); the wave's height is the depth's
        let floor_length = wavelength_at(TABLE_DEPTH);
        let far_phase = wobbled(time / period - dot(point, toward) / floor_length, point);
        let relative = heights_at(far_phase, point);
        let floor_raised = raised_by_current(depth, -dot(flow, toward));
        let floor_height = height_deep * shoaling_at(depth) * floor_raised * relative.y;
        tone = tone + far * look_far_tone() * saturate(floor_height / look_full_tone_height()) * cos(TAU * far_phase);
        let floor_broken = smoothstep(0.8, 1.2, height_deep * shoaling_at(depth) * floor_raised * relative.x / (BREAKER_INDEX * max(depth, 0.02)));
        if (floor_broken > 0.0) {
            foam = far * floor_broken * crest_foam(point, far_phase, floor_length, footprint);
        }
    }
    if (near > 0.0) {
        let phase = wobbled(surf_phase(depth, time), point);
        let relative = heights_at(phase, point);
        // the waves go up the slope, to the shore: water running down it runs against them
        let raised = raised_by_current(depth, dot(flow, slope / max(steepness, 1e-5)));
        let grown = height_deep * shoaling_at(depth) * raised;
        let height = grown * relative.y;
        // the bore: a wave that has broken is held at the breaker index of the depth
        let held = min(height, BREAKER_INDEX * depth);
        let crest = 0.5 + 0.5 * cos(TAU * phase);
        tone = tone + near * look_near_tone() * saturate(held / look_full_tone_height()) * (smoothstep(0.45, 0.9, crest) - 0.35);
        let broken = smoothstep(0.8, 1.2, grown * relative.x / (BREAKER_INDEX * max(depth, 0.02)));
        let wave_length = wavelength_at(depth);
        foam = max(foam, near * broken * crest_foam(point, phase, wave_length, footprint));
        // the last metres, where the last wave runs up the beach, as high as the wave is
        let swash = (1.0 - smoothstep(0.03, 0.22, raw_depth)) * smoothstep(0.03, 0.2, height);
        let behind = fract(phase) * wave_length;
        let wash = laced(vec3<f32>(point / 1.8, behind / 1.4), bitcast<u32>(i32(floor(phase))) + 17u, SWASH_HOLE, footprint);
        foam = max(foam, near * swash * smoothstep(0.35, 0.6, wash + 0.2 * swash) * 0.85);
    }
    return vec2<f32>(tone, foam);
}

// How much of the waves break at a point of the sea, `uv_data` in the field: the share of a Rayleigh sea whose
// height is more than BREAKER_INDEX of the depth, exp(-(gamma d / H_rms)^2), H_rms the significant height over
// the square root of two, here after the shelter, the shoaling and a current against the waves. Nothing where
// the tide has left the bed dry.
fn breaking_share(point: vec2<f32>, uv_data: vec2<f32>) -> f32 {
    let here = field_at(uv_data);
    let fall = min(view.water.z * tide_at(uv_data), fall_at_most(uv_data));
    let depth = here.x - fall;
    if (here.w <= 1.0 || depth <= 0.0) {
        return 0.0;
    }
    let slope = depth_slope(uv_data);
    let raised = raised_by_current(depth, dot(here.yz, slope / max(length(slope), 1e-5)));
    return breaking_in(point, depth, raised);
}

// The share of the waves that break in water `depth` deep, raised by a current `raised` times.
fn breaking_in(point: vec2<f32>, depth: f32, raised: f32) -> f32 {
    if (depth <= 0.0) {
        return 0.0;
    }
    let root_mean_square = world.sea.x * reached(point) * shoaling_at(depth) * raised / sqrt(2.0);
    if (root_mean_square < 0.003) {
        return 0.0;
    }
    let ratio = BREAKER_INDEX * depth / root_mean_square;
    return exp(-ratio * ratio);
}

// The foam a current carries off the surf (a mui's rip carries it out past the bar in a plume): the water here is
// followed back up its flow, a few seconds a step, and the foam is the most of what broke on the way, thinned by
// how long ago (RESIDUAL_FOAM), less what breaks here: the surf draws its own foam where the waves break
// (`swell`), and this is only what the current has carried away from it. The way back goes no farther than the field's margin, so a chunk and its
// neighbour follow the same water and the plume has no seam. Its lace is carried with the water, two copies half
// their time apart and faded into each other, so it moves and does not stretch.
fn carried_foam(point: vec2<f32>, uv_data: vec2<f32>, time: f32, footprint: f32) -> f32 {
    let flow = field_at(uv_data).yz;
    if (length(flow) < 0.02) {
        return 0.0;
    }
    let step_seconds = 2.5;
    var place = point;
    var place_uv = uv_data;
    var travelled = 0.0;
    let breaking_here = breaking_share(place, place_uv);
    var amount = 0.0;
    for (var step = 1; step <= 12; step = step + 1) {
        let velocity = field_at(place_uv).yz;
        let speed = length(velocity);
        if (speed < 0.02 || travelled + speed * step_seconds > f32(DATA_MARGIN)) {
            break;
        }
        let moved = velocity * step_seconds;
        place = place - moved;
        place_uv = place_uv - vec2<f32>(moved.x, -moved.y) / f32(DATA_ACROSS);
        travelled = travelled + speed * step_seconds;
        amount = max(amount, breaking_share(place, place_uv) * exp(-f32(step) * step_seconds / RESIDUAL_FOAM));
    }
    // and further back than the field reaches, the generator's word for how shallow the bed was that the
    // water went over (`atrium_tiles::Water::upstream`), at this tide: the foam is as old as the window's start
    let upstream = textureSampleLevel(water_tide, water_data_sampler, uv_data, 0.0).zw;
    amount = max(amount, breaking_in(point, upstream.x - view.water.z, 1.0) * exp(-UPSTREAM_SOONEST / RESIDUAL_FOAM));
    amount = max(amount, breaking_in(point, upstream.y - view.water.z, 1.0) * exp(-UPSTREAM_LATER / RESIDUAL_FOAM));
    amount = amount - breaking_here;
    if (amount < 0.01) {
        return 0.0;
    }
    // the lace is not drawn out along the current: turned to follow it, a lace laid in world metres swings far
    // where the current's way changes by a little, and is torn into hairs
    var lace = 0.0;
    // each copy is carried for a quarter of the foam's life: carried longer, where the current changes over a few
    // metres (a mui's sides) the lace is sheared into hairs
    let carried_for = 0.25 * RESIDUAL_FOAM;
    for (var copy = 0; copy < 2; copy = copy + 1) {
        let cycle = time / carried_for + 0.5 * f32(copy);
        let age = fract(cycle) * carried_for;
        let weight = 1.0 - abs(2.0 * fract(cycle) - 1.0);
        let carried = point - flow * age;
        lace = lace + weight * laced(vec3<f32>(carried / look_foam_lace_size(), 0.0), bitcast<u32>(i32(floor(cycle))) * 2u + u32(copy) + 31u, LACE_HOLE * look_foam_lace_size(), footprint);
    }
    return smoothstep(look_foam_edge_low(), look_foam_edge_low() + look_foam_edge_softness(), amount + (lace - 0.5) * look_foam_lace_amount()) * amount;
}

// How steep the bed is at a point, from the field: its slope over a few metres, whichever way it goes. It says
// whether the sea there is a beach, a bank or a floor (`near_share`); the debug view `slope` shows it.
fn bed_steepness(uv_data: vec2<f32>) -> f32 {
    return length(depth_slope(uv_data));
}

// The water: `water` is its colour from the picture, with the generator's tint.
// Returns the colour, and in w how much of the bed here the tide has uncovered (which is drawn whole,
// whatever the drawing's water cover says there).
fn living_water(point: vec2<f32>, uv: vec2<f32>, water: vec3<f32>, footprint: f32) -> vec4<f32> {
    let time = view.water.x;
    let uv_data = data_uv(uv);
    let field = field_at(uv_data);
    // how much of this water is the sea: a river is none and the sea all, and a mouth is between
    let sea_share = saturate(field.w - 1.0);
    // the field's depth is at high water; the tide takes the water down from it (`tide.rs`) by its share
    // of the tide's fall: all of it in the sea, in a river up from its mouth less the farther up (the
    // generator's `Water::tide`). On the field's last metre the tide's share is blended with the land's
    // (none), so it is the most of it within a metre: else that metre stays water.
    let texel = 1.0 / f32(DATA_ACROSS);
    let tide_near = max(
        max(tide_at(uv_data), max(tide_at(uv_data + vec2<f32>(texel, 0.0)), tide_at(uv_data - vec2<f32>(texel, 0.0)))),
        max(tide_at(uv_data + vec2<f32>(0.0, texel)), tide_at(uv_data - vec2<f32>(0.0, texel))),
    );
    let tide_fall = view.water.z * tide_near;
    let fall = min(tide_fall, fall_at_most(uv_data));
    let raw_depth = field.x - fall;
    // where a groove keeps a stream's water as the tide goes out, that water is the stream's, not the sea's:
    // the sea's swell does not run up it over the dry sand
    let swell_share = sea_share * (1.0 - smoothstep(0.0, 0.1, tide_fall - fall));
    let depth = max(raw_depth, look_depth_floor());
    let flow = field.yz;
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
    colour = mix(colour, look_shallow_colour(), look_shallow_amount() * (1.0 - smoothstep(0.0, look_shallow_depth(), depth)));
    colour = colour * (1.0 - look_deep_darken() * smoothstep(look_deep_from(), SEA_FLOOR, depth));

    var foam = 0.0;
    if (swell_share > 0.01) {
        let moving = swell(point, max(smoothed_depth(uv_data) - fall, look_depth_floor()), raw_depth, depth_slope(uv_data), field.yz, time, footprint);
        colour = colour * (1.0 + swell_share * moving.x);
        foam = swell_share * max(moving.y, carried_foam(point, uv_data, time, footprint));
    }

    // how much of a river it is: marks along the current, from none at a still water to all of them
    let flow_speed = length(flow);
    let river = smoothstep(look_river_from(), look_river_full(), flow_speed);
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
            let half_length = max(look_ripple_length() * wave_length, 0.02);
            light = light + look_mark_strength() * marks(
                point, time, velocity, crest_way,
                clamp(look_ripple_cell() * wave_length, 0.25, 4.0), half_length, max(look_ripple_width() * half_length, 0.004),
                look_ripple_density() * ripples.w * (1.0 - look_ripple_river_calming() * river), look_ripple_life(), 11u, false, footprint,
            );
            light = light + look_gust_strength() * marks(
                point, time, velocity, crest_way,
                12.0 * wave_length, 3.6 * wave_length, 1.2 * wave_length,
                look_gust_density() * ripples.w * (1.0 - river), look_gust_life(), 23u, true, footprint,
            );
        }
    }
    // marks carried by a current, along it, longer and denser the faster it is
    if (river > 0.001) {
        let velocity = mark_velocity(flow, vec2<f32>(0.0), toward * world.wind.w);
        light = light + look_mark_strength() * marks(
            point, time, velocity, flow / flow_speed,
            look_river_mark_cell(), look_river_mark_length() + look_river_mark_length_growth() * river, look_river_mark_width(), look_river_mark_density() * river, look_river_mark_life(), 37u, false, footprint,
        );
    }
    colour = mix(colour, look_mark_colour(), saturate(light));
    // the sea is clear enough near its edge to see the wet sand under it: the light down to the bed and
    // back up is taken out the same share each metre (`clarity.rs`), so the water fades into the sand
    // and its edge is no line
    let bed_seen = exp(-2.0 * LIGHT_FALLS_PER_METRE * max(raw_depth, 0.0));
    colour = mix(colour, wet_sand(0.0), sea_share * bed_seen);
    // the wash and the foam thin out over the last centimetres, where the water runs out on the sand
    let running_out = smoothstep(0.0, look_edge_depth(), raw_depth);
    colour = mix(colour, look_swash_colour(), look_swash_mix() * swell_share * running_out * (1.0 - smoothstep(0.02, 0.2, raw_depth)));
    colour = mix(colour, look_foam_colour(), look_foam_strength() * saturate(foam) * running_out);
    // the bed the tide has uncovered: wet sand, from the water's edge on (a centimetre of bed is enough
    // for the edge to be a line and not a step of the field's texels)
    let uncovered = 1.0 - smoothstep(-0.01, 0.0, raw_depth);
    if (uncovered > 0.0) {
        // the waves' ripples, their crests along the shore: across the way the bed slopes. Not on the upper
        // beach face, which the wash of the waves planes smooth (`smooth_beach_depth` under high water), and
        // in patches below it
        let slope = depth_slope(uv_data);
        let across = select(toward, normalize(slope), length(slope) > 0.0005);
        let amount = smoothstep(look_smooth_beach_depth(), 2.0 * look_smooth_beach_depth(), field.x)
            * ripple_patch(point, 53u);
        let shade = ripple_light_turning(point, across, WAVE_RIPPLE_LENGTH, WAVE_RIPPLE_HEIGHT, 0.5, amount, 51u, footprint);
        colour = mix(colour, wet_sand(-raw_depth) * shade, uncovered);
    }
    // how much of it to draw whole: the uncovered bed up to the high-water line, where the field's depth
    // (at high water, smooth at a metre) comes to nothing; beyond it the field's wetness reaches onto the land
    return vec4<f32>(colour, uncovered * smoothstep(0.0, 0.03, field.x));
}

// How much of the sand at `point` has ripples, from 0 to 1: a smooth noise `ripple_patch_size` across, cut
// so that `ripple_patch_share` of the sand has them. Ripples lie in fields with smooth sand between, not
// evenly over a whole beach.
fn ripple_patch(point: vec2<f32>, salt: u32) -> f32 {
    let noise = value_noise3(vec3<f32>(point / look_ripple_patch_size(), 0.0), salt);
    let edge = 1.0 - look_ripple_patch_share();
    return smoothstep(edge - 0.08, edge + 0.08, noise);
}

// How much light ripples in sand give back at `point`, over what flat sand gives back: from the slope of
// the ripple there, under the light of the view (the sun's, or the drawing's own from the north west), so a
// low sun shows them and a high one hardly. `across` is the way the ripples go from crest to crest (the way
// the flow that made them went), `length` and `height` their size in metres (`sand.rs`), `stoss` the share of
// the length the side facing the flow takes. Each side is half a sine, so the slope has no corner. The crests
// wander: the phase is moved by two smooth noises, eight and three ripples across, by at most RIPPLE_WANDER of
// a ripple, so a crest bends gently over a few of its neighbours' lengths as real ones do. Seen from farther than the ripples are long it is 1, their average, and nothing is made.
// How far a ripple's crest strays from straight, in ripples: by eye. At more than about half of one the
// crests turn every way over a metre and a low sun shows blotches, not ripples.
const RIPPLE_WANDER: f32 = 0.6;

// Ripples whose way `across` turns from place to place (the waves', across the bed's slope): drawn on the two
// nearest of RIPPLE_WAYS fixed ways and blended. A ripple's phase is the point's distance along `across` in
// ripples, and the point is hundreds of metres from the world's origin, so a turn of `across` by a few
// hundredths of a degree, which the slope of the field's 1 m texels makes at every texel, moved the crests by a
// whole ripple: they broke up into a checkerboard of the texels (Pascal, 2026-12-13: "these sand wrinkles are not
// nice"). On a fixed way the phase does not move; only the blend does, and it is smooth.
const RIPPLE_WAYS: f32 = 16.0;

fn ripple_light_turning(point: vec2<f32>, across: vec2<f32>, length: f32, height: f32, stoss: f32, amount: f32, salt: u32, footprint: f32) -> f32 {
    let way = atan2(across.y, across.x) / TAU * RIPPLE_WAYS;
    let first = floor(way);
    // mostly one way, blended over the middle half between two (by eye: a wide blend reads as crossed ripples)
    let second_share = smoothstep(0.25, 0.75, way - first);
    var shade = 1.0;
    if (second_share < 1.0) {
        let angle = first / RIPPLE_WAYS * TAU;
        shade = ripple_light(point, vec2<f32>(cos(angle), sin(angle)), length, height, stoss, amount, salt, footprint);
    }
    if (second_share > 0.0) {
        let angle = (first + 1.0) / RIPPLE_WAYS * TAU;
        let second = ripple_light(point, vec2<f32>(cos(angle), sin(angle)), length, height, stoss, amount, salt, footprint);
        shade = mix(shade, second, second_share);
    }
    return shade;
}

fn ripple_light(point: vec2<f32>, across: vec2<f32>, length: f32, height: f32, stoss: f32, amount: f32, salt: u32, footprint: f32) -> f32 {
    // the detail's size is a share of a ripple (`ripple_detail`): a ripple is drawn only where it is many
    // pixels wide. With the whole ripple as its size it was half drawn at under the two pixels a repeat needs
    // and aliased into rings, and many of them in view at once read as a fault of the picture
    let seen = detail_seen(look_ripple_detail() * length, footprint) * amount;
    if (seen <= 0.0) {
        return 1.0;
    }
    let wander = RIPPLE_WANDER * (value_noise3(vec3<f32>(point / (8.0 * length), 0.0), salt) - 0.5)
        + 0.3 * RIPPLE_WANDER * (value_noise3(vec3<f32>(point / (3.0 * length), 0.0), salt + 1u) - 0.5);
    let phase = fract(dot(point, across) / length + wander);
    // where on the half sine of its side the point is, and how fast that side climbs per metre
    var side_phase: f32;
    var side_length: f32;
    if (phase < stoss) {
        side_phase = phase / stoss - 0.5;
        side_length = stoss * length;
    } else {
        side_phase = (phase - stoss) / (1.0 - stoss) + 0.5;
        side_length = (1.0 - stoss) * length;
    }
    // a crest is not as high all along: it fades out and begins again a few ripples on, which is what
    // makes the ends and forks of real ones (by eye: from a third of its height to all of it)
    let crest = mix(0.35, 1.0, smoothstep(0.3, 0.65, value_noise3(vec3<f32>(point / (5.0 * length), 0.0), salt + 2u)));
    // the height is height / 2 * sin(pi * side_phase): its slope along `across`
    let slope = crest * 0.25 * height * TAU * cos(0.5 * TAU * side_phase) / side_length;
    // the beam's light on the face, over the beam's on level ground; the sky lights both alike
    let light = view.light.xyz;
    let beam = max(light.z - slope * dot(light.xy, across), 0.0) / sqrt(1.0 + slope * slope) / max(light.z, 0.01);
    let sky = view.ground.x;
    // a share of light, as the share of an encoded colour (the picture's colours are encoded)
    return mix(1.0, pow(sky + (1.0 - sky) * beam, 1.0 / 2.2), seen);
}

// Sand as the drawing colours it, wet: its light, not its numbers, taken down, most at the water and less
// as high over it as the sand has drained (`wet_sand_light`, `damp_sand_light`, `damp_sand_height`).
fn wet_sand(above_water: f32) -> vec3<f32> {
    let drained = smoothstep(0.0, look_damp_sand_height(), above_water);
    let light = mix(look_wet_sand_light(), look_damp_sand_light(), drained);
    return pow(pow(SAND_COLOUR, vec3<f32>(2.2)) * light, vec3<f32>(1.0 / 2.2));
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
fn debug_colour(view_index: u32, drawing: vec3<f32>, uv: vec2<f32>, point: vec2<f32>, cover: vec4<f32>, footprint: f32) -> vec3<f32> {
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
                    colour = mix(colour, hue_colour(atan2(field.z, field.y)), smoothstep(0.0, look_river_full(), speed));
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
        // 7, shelter: how much of the open sea's wave height gets here past the land upwind, black for none through
        // red and yellow to white for all of it
        case 7u: {
            if (wet && field.w > 1.0) {
                colour = ramp3(reached(point), vec3<f32>(0.0), vec3<f32>(0.9, 0.35, 0.1), vec3<f32>(1.0, 1.0, 0.9));
            }
        }
        // 8, slope: the local slope of the bed over a few metres, black for none to white at 1 in 20
        case 8u: {
            if (wet && field.w > 1.0) {
                colour = vec3<f32>(saturate(bed_steepness(data_uv(uv)) / 0.05));
            }
        }
        // 9, phase: where in its cycle the wave is at time 0, as a ramp from black to white; the crest is where it falls
        // back to black. Blue where the sea is a floor (the plane wave is not drawn here)
        case 9u: {
            if (wet && field.w > 1.0) {
                let steepness = bed_steepness(data_uv(uv));
                let depth = max(smoothed_depth(data_uv(uv)), look_depth_floor());
                // the floor (where the rows give way to the plane wave, over half), a bed steeper than 1 in 33 (a creek's cut, whose
                // phase is crowded by the depth's steepness and is not a jump) and water that is mostly fresh are blue, so that every
                // grey pixel is a phase that is mostly the sea's
                colour = select(vec3<f32>(0.35, 0.45, 0.7), vec3<f32>(fract(surf_phase(depth, 0.0))), near_share(steepness, depth) > 0.5 && field.w > 1.5 && steepness < 0.03);
            }
        }
        // 10, near: how much of the sea is a beach (white) and how much a floor (black)
        case 10u: {
            if (wet && field.w > 1.0) {
                colour = vec3<f32>(near_share(bed_steepness(data_uv(uv)), max(smoothed_depth(data_uv(uv)), look_depth_floor())));
            }
        }
        // 11, detail: the smallest detail that is drawn in full here (`detail_seen`), from white at 3 cm
        // through orange at a metre to dark blue at 30 m, with a dark line at 10 cm, 1 m and 10 m
        case 11u: {
            // with no steps (a pixel that is never reached) everything is drawn, down to a pixel
            let smallest = max(footprint / select(1.0, view.detail.x, view.detail.x < 1.0e29), 0.000001);
            let decades = log(smallest / 0.1) / log(10.0);
            colour = ramp3((decades + 0.5) / 3.0, vec3<f32>(1.0), vec3<f32>(1.0, 0.55, 0.1), vec3<f32>(0.05, 0.1, 0.45));
            if (abs(fract(decades + 0.5) - 0.5) < 0.012) {
                colour = colour * 0.35;
            }
        }
        // 14, breaking: how near the swell's mean wave is to breaking, its height over BREAKER_INDEX of the depth
        // under it at this tide, dark blue for nothing through green to white where it breaks; red over it as much
        // as a current against the waves raises them (full at half as high again)
        case 14u: {
            if (wet && field.w > 1.0) {
                let uv_data = data_uv(uv);
                let fall = min(view.water.z * tide_at(uv_data), fall_at_most(uv_data));
                let depth = smoothed_depth(uv_data) - fall;
                if (field.x - fall > 0.0) {
                    let slope = depth_slope(uv_data);
                    let raised = raised_by_current(max(depth, look_depth_floor()), dot(field.yz, slope / max(length(slope), 1e-5)));
                    let ratio = world.sea.x * reached(point) * shoaling_at(max(depth, look_depth_floor())) * raised / (BREAKER_INDEX * max(depth, 0.02));
                    colour = ramp3(saturate(ratio), vec3<f32>(0.05, 0.1, 0.4), vec3<f32>(0.2, 0.7, 0.4), vec3<f32>(1.0));
                    colour = mix(colour, vec3<f32>(0.95, 0.1, 0.1), 0.8 * saturate((raised - 1.0) / 0.5));
                }
            }
        }
        default: {}
    }
    return colour;
}

// The ripples the wind makes in bare dry sand, over the picture's colour: their crests across the wind
// (`view.wind`, the way it goes), the gentle side facing it. With the living water off the wind is not
// given and the ground is the drawing's.
fn dry_sand(colour: vec3<f32>, point: vec2<f32>, bare_sand: f32, footprint: f32) -> vec3<f32> {
    let wind = view.wind.yz;
    if (bare_sand <= 0.0 || dot(wind, wind) < 0.25) {
        return colour;
    }
    let shade = ripple_light(point, normalize(wind), DRY_RIPPLE_LENGTH, DRY_RIPPLE_HEIGHT, DRY_RIPPLE_STOSS, bare_sand * ripple_patch(point, 63u), 61u, footprint);
    return colour * shade;
}

// The ground of a chunk with no water: the picture is transparent outside the map's outline, and what is
// transparent must not hide what is behind it, so how much of it is there decides how many of a pixel's
// samples it covers (alpha to coverage), and the colour, which the picture holds multiplied by its alpha, is
// given back as it was, with the ripples of its bare sand.
@fragment
fn ground_main(fragment: GroundFragment) -> @location(0) vec4<f32> {
    let texel = textureSample(picture, picture_sampler, fragment.uv);
    let footprint = max(length(dpdx(fragment.world)), length(dpdy(fragment.world)));
    let steepness = tramline_steepness(fragment, footprint);
    if (texel.a <= 0.0) {
        discard;
    }
    var colour = dry_sand(texel.rgb / texel.a, fragment.world, fragment.bare_sand, footprint);
    colour = grown_and_built(colour, fragment, footprint, steepness);
    return vec4<f32>(colour, texel.a);
}

// The ground with the water of its chunk painted over the picture.
@fragment
fn ground_water_main(fragment: GroundFragment) -> @location(0) vec4<f32> {
    let texel = textureSample(picture, picture_sampler, fragment.uv);
    let cover = textureSample(water_cover, water_cover_sampler, fragment.uv);
    // how many metres a pixel is across, the larger way: the screen's derivatives are taken here, where
    // every pixel of a quad takes the same way
    let footprint = max(length(dpdx(fragment.world)), length(dpdy(fragment.world)));
    let steepness = tramline_steepness(fragment, footprint);
    if (texel.a <= 0.0) {
        discard;
    }
    var colour = texel.rgb / texel.a;
    let view_index = u32(view.water.y + 0.5);
    if (view_index != 0u) {
        return vec4<f32>(debug_colour(view_index, colour, fragment.uv, fragment.world, cover, footprint), texel.a);
    }
    colour = dry_sand(colour, fragment.world, fragment.bare_sand, footprint);
    colour = grown_and_built(colour, fragment, footprint, steepness);
    // with the tide out the bed it uncovered reaches as far as the field's water, which is smooth at a
    // metre, and not only as far as the drawing's cover, whose outer 2 m texels drew the old waterline as a
    // stair
    let tide_out = view.water.z > 0.0 && field_at(data_uv(fragment.uv)).w > 0.05;
    if (cover.a > 0.004 || tide_out) {
        let living = living_water(fragment.world, fragment.uv, cover.rgb / max(cover.a, 0.004), footprint);
        // where the drawing's water thins out towards its shore the bed the tide uncovered is still all
        // wet sand, or the drawing's water shows through it as a band along the old waterline
        colour = mix(colour, living.rgb, max(cover.a, living.a));
    }
    return vec4<f32>(colour, texel.a);
}

