// The sea of a strong wind (`storm.rs`): what is laid over the breeze's sea of `water.wgsl` as `storm_strength()`
// goes from nothing to whole. All of it is in world metres. The waves' and the foam's shapes are read from two
// tiling pictures worked out at the start (`storm_texture.rs`): a read is far cheaper than the noise it replaces.

@group(1) @binding(4) var storm_foam: texture_2d<f32>;
@group(1) @binding(5) var storm_waves: texture_2d<f32>;
@group(1) @binding(6) var storm_tiles: sampler;

// How much of a storm the sea is, 0 to 1: nothing in a shader built without the storm's look, so that the
// GPU's compiler leaves out all that asks it.
fn storm_strength() -> f32 {
    if (has(LOOK_STORM)) {
        return world.storm.x;
    }
    return 0.0;
}

// A place as metres down the wind and across it.
fn down_wind(point: vec2<f32>) -> vec2<f32> {
    return in_the_wind(world.wind.yz, view.carried.shift, point);
}

// The foam's picture at `uv`, one tile of it `metres` wide on the sea. (Always with a level of its own: most reads
// are inside an `if`, where the GPU cannot work one out.)
fn foam_read(uv: vec2<f32>, metres: f32, footprint: f32) -> vec4<f32> {
    let level = log2(max(footprint * FOAM_TEXELS / metres, 1.0));
    return textureSampleLevel(storm_foam, storm_tiles, uv, level);
}

// Two smooth noises (x, y) with lumps about `size` metres across, spread evenly over 0 to 1.
fn storm_noise(place: vec2<f32>, size: f32, footprint: f32) -> vec2<f32> {
    let metres = 8.0 * size;
    return foam_read(place / metres, metres, footprint).yz;
}

// Whether there is foam at `place` (`down_wind`) where `amount` of the surface has it, 0 to 1. A full amount is
// nearly all white; less opens holes of many sizes, then leaves strands and at last shreds, drawn out down the
// wind. Where the lace is too fine for the screen it is the amount itself.
fn foam_cover(place: vec2<f32>, amount: f32, footprint: f32) -> f32 {
    // (nothing where there is none, without a read: most of a gale's sea lies between its streaks)
    if (amount <= 0.0) {
        return 0.0;
    }
    let uv = vec2<f32>(place.x / FOAM_STRETCH, place.y) / FOAM_METRES;
    // (a copy twice as fine as the screen needs, or the strands average away into a flat grey)
    let order = foam_read(uv, FOAM_METRES, 0.5 * footprint).x;
    let soft = 0.06;
    let spread = amount * (1.0 + 2.0 * soft) - soft;
    // thick and white where foam has most time left, thin and faint where it is about to open
    let covered = smoothstep(order - soft, order + soft, spread) * (0.6 + 0.4 * saturate(4.0 * (spread - order)));
    return mix(0.75 * saturate(amount), covered, detail_seen(FOAM_METRES / 20.0, footprint));
}

// The storm's short waves as a tone: lighter on the crests and on the sides turned to the drawing's
// north-western light, darker in the troughs. Two copies of the waves' picture run over each other at their own
// speeds and ways, so that crests are short, come in groups and never stand in rows. The waves are longer the
// harder it blows.
fn storm_sea(point: vec2<f32>, time: f32, footprint: f32) -> f32 {
    // its waves as long as the sea's over the floor, for the period the wind gives (`storm::wave_tile_metres`)
    let metres = WAVELENGTHS_PER_TILE * wavelength_at(SEA_FLOOR);
    let frame = down_wind(point);
    var height = 0.0;
    var slope = vec2<f32>(0.0);
    for (var copy = 0; copy < 2; copy = copy + 1) {
        let turn = select(-0.19, 0.42, copy == 1);
        let size = metres * select(1.0, 0.57, copy == 1);
        let speed = select(5.4, 3.9, copy == 1);
        let uv = (turned(frame, turn) - vec2<f32>(speed * time, 0.0)) / size + vec2<f32>(0.37, 0.61) * f32(copy);
        let level = log2(max(footprint * WAVES_TEXELS / size, 1.0));
        let read = textureSampleLevel(storm_waves, storm_tiles, uv, level).xyz * 2.0 - 1.0;
        let share = select(1.0, 0.75, copy == 1);
        height = height + share * read.z;
        slope = slope + share * turned(read.xy, -turn);
    }
    let toward = world.wind.yz;
    let east_north = toward * slope.x + vec2<f32>(-toward.y, toward.x) * slope.y;
    // mostly the light on the slopes: their lee faces dark and their backs light, a little turned to the
    // drawing's light from the north west
    let lit = dot(east_north, vec2<f32>(-0.28, 0.28) - 0.7 * toward);
    // a higher sea is toned deeper, its troughs most (`storm::highness`)
    let tone = look_storm_sea_tone() * (0.45 + 1.05 * storm_high) * (0.9 * height - 1.1 * lit);
    return tone * select(1.0, 1.0 + 0.45 * storm_high, tone < 0.0);
}

// How high the sea is drawn at the pixel (`storm::highness`), worked out once for it: nothing until then.
var<private> storm_high: f32 = 0.0;

fn highness_of(height: f32) -> f32 {
    return saturate((height - HIGH_FROM) / (HIGH_WHOLE - HIGH_FROM));
}

// How far a crest is pushed out of its line in a storm, in cycles, carried along with the waves.
fn storm_bend(point: vec2<f32>, footprint: f32) -> f32 {
    let carried = point - view.carried.way_seconds * 3.0;
    // gentle enough that the phase still only goes one way, or a crest's foam tears into loops
    return storm_strength() * 0.34 * (storm_noise(carried, 22.0, footprint).x - 0.5);
}

// How much of a breaking crest is there in a storm: a crest breaks in pieces about a dozen metres long (by eye,
// shorter than the coherence of the peak's crest), others for each crest.
fn storm_broken(point: vec2<f32>, crest_number: i32, footprint: f32) -> f32 {
    if (storm_strength() <= 0.0) {
        return 1.0;
    }
    let apart = vec2<f32>(f32(crest_number % 61) * 5.3, f32(crest_number % 47) * 3.1) * 12.0;
    return mix(1.0, smoothstep(0.3, 0.65, storm_noise(point + apart, 12.0, footprint).y), storm_strength());
}

// The white horses: a short bright crest across the wind that runs on for a second, and behind it the foam it
// leaves, narrowing and thinning into shreds. How much of the sea they cover is `world.storm.y` (measured,
// `storm::whitecap_share`), and `world.storm.w` is how often a cell of their lattices throws one so that it
// does. A horse stays within its cell, so a pixel asks one cell of each of the two lattices. Returns how white
// the point is.
fn white_horses(point: vec2<f32>, time: f32, footprint: f32) -> f32 {
    let half = clamp(CAP_HALF_PER_SPEED * world.wind.x, CAP_HALF_LEAST, CAP_HALF_MOST);
    let seen = detail_seen(half, footprint);
    if (seen <= 0.0) {
        return world.storm.y;
    }
    // the patches drift with the surface's current
    let frame = foam_frame(point);
    var white = 0.0;
    for (var layer = 0; layer < 2; layer = layer + 1) {
        let lattice = frame / CAP_CELL + vec2<f32>(0.47, 0.21) * f32(layer);
        let cell = vec2<i32>(floor(lattice));
        let salt = 1810u + u32(layer);
        let own = hash4(cell, salt);
        let clock = time / CAP_EVERY + own.x;
        let turn = hash4(cell + vec2<i32>(i32(floor(clock)) * 131, 0), salt + 2u);
        if (turn.x >= world.storm.w) {
            continue;
        }
        let age = fract(clock) * CAP_EVERY;
        let long = half * (0.6 + 0.8 * turn.w);
        let tail = CAP_TAIL * long;
        let reach = min(max(long * 1.2, 0.55 * (tail + CAP_RUN)) / CAP_CELL, 0.47);
        var middle = reach + turn.yz * (1.0 - 2.0 * reach);
        // where a streak starts in this cell, the horse is thrown at its head
        if (layer == 0 && world.storm.z > 0.0) {
            let streak = streak_of(i32(floor(f32(cell.x) / STREAK_CELLS_ALONG)), cell.y, row_seed(cell.y), streak_heads());
            if (streak.length > 0.0 && i32(floor(streak.head.x / CAP_CELL)) == cell.x) {
                middle = clamp(streak.head / CAP_CELL - vec2<f32>(cell), vec2<f32>(reach), vec2<f32>(1.0 - reach));
            }
        }
        let offset = (lattice - floor(lattice) - middle) * CAP_CELL;
        if (abs(offset.y) > 1.3 * long || abs(offset.x) > 0.6 * (tail + CAP_RUN)) {
            continue;
        }
        let ragged = storm_noise(frame + 17.0 * f32(layer), 1.6, footprint) - 0.5;
        // the crest runs down the wind while it breaks; its ends lag behind, and it leans a little
        let front = 0.5 * (tail - CAP_RUN) + CAP_RUN * min(age / CAP_BREAKING, 1.0);
        let lean = (turn.y - 0.5) * 0.5;
        let behind = front - offset.x - 0.35 * offset.y * offset.y / long + lean * offset.y + 1.2 * ragged.x;
        let across = abs(offset.y) / long + 0.5 * ragged.y;
        let ends = 1.0 - smoothstep(0.55, 1.05, across);
        // breaking: a bright narrow crest
        let thick = CAP_FLATNESS * long;
        let crest = ends * (1.0 - smoothstep(0.4 * thick, thick, abs(behind - 0.3 * thick)))
            * smoothstep(0.0, 0.25, age) * (1.0 - smoothstep(0.8 * CAP_BREAKING, 1.8 * CAP_BREAKING, age));
        var here = crest;
        // and the tail it leaves, from where it first broke to where it is now
        let back = behind / tail;
        if (back > 0.0 && back < 1.0) {
            let fading = exp(-max(age - CAP_BREAKING, 0.0) / FOAM_LIFETIME) * smoothstep(0.1, 0.6, age);
            let narrow = 1.0 - smoothstep(0.3, 1.05, across + 0.6 * back);
            let amount = fading * narrow * (1.0 - back) * 1.15;
            if (amount > 0.02) {
                here = max(here, 0.85 * foam_cover(frame, min(amount, 0.95), footprint));
            }
        }
        white = max(white, here);
    }
    return mix(world.storm.y, white, seen);
}

// A place in the frame that drifts with the foam: metres down the wind and across it, the rows bent by the wind's
// gust field, frozen in that frame so that they do not wriggle. Every streak and the horses that head them lie in it.
fn foam_frame(point: vec2<f32>) -> vec2<f32> {
    // (the streaks and the horses of a pixel ask for the same place)
    if (all(point == foam_frame_of)) {
        return foam_frame_at;
    }
    foam_frame_of = point;
    foam_frame_at = foam_frame_worked_out(point);
    return foam_frame_at;
}

var<private> foam_frame_of: vec2<f32> = vec2<f32>(3.0e38);
var<private> foam_frame_at: vec2<f32>;
// the gust field there, for the veil's patches
var<private> foam_frame_gust: f32;

fn foam_frame_worked_out(point: vec2<f32>) -> vec2<f32> {
    let frame = down_wind(point) - vec2<f32>(CURRENT_SHARE * view.wind.w, 0.0);
    if (world.storm.z <= 0.0) {
        return frame;
    }
    // (the gust field's large patches alone: the small ones bend too little to pay for)
    let gust = saturate(0.5 + 0.65 * crop_noise(frame * STREAK_GUST_SCALE / GUST_SIZE));
    foam_frame_gust = gust;
    return frame + vec2<f32>(0.0, STREAK_BEND * (gust - 0.5));
}

// The streak that starts in stretch `column` of row `row` (`storm::streak`): where it starts (x, y), how long it is
// (0 for none) and its half width, and in `phase` where its wandering begins.
struct Streak {
    head: vec2<f32>,
    length: f32,
    half: f32,
    phase: f32,
}

// The hash is `hash4` of (column, row) taken apart, so that a stretch with no streak costs one step of it and the
// row's part is worked out once (`row_seed`).
fn row_seed(row: i32) -> u32 {
    return pcg(bitcast<u32>(row) + pcg(STREAK_SALT));
}

fn streak_of(column: i32, row: i32, seed: u32, heads: f32) -> Streak {
    var streak: Streak;
    let first = pcg(bitcast<u32>(column) + seed);
    let chance = f32(first >> 8u) / 16777216.0;
    if (chance >= heads) {
        return streak;
    }
    let second = pcg(first);
    let third = pcg(second);
    let random = vec3<f32>(f32(second >> 8u), f32(third >> 8u), f32(pcg(third) >> 8u)) / 16777216.0;
    let own = chance / heads;
    streak.head = vec2<f32>(
        (f32(column) * STREAK_CELLS_ALONG + floor(random.x * STREAK_CELLS_ALONG) + 0.5) * CAP_CELL,
        (f32(row) + 0.5 + (random.y - 0.5) * 2.0 * STREAK_ASIDE) * CAP_CELL,
    );
    streak.length = STREAK_SHORTEST + random.z * (STREAK_LONGEST - STREAK_SHORTEST) * world.storm.z;
    streak.half = mix(STREAK_HALF_LEAST, STREAK_HALF_MOST, own);
    streak.phase = own * 3.0 * TAU;
    return streak;
}

fn streak_heads() -> f32 {
    return STREAK_HEADS * pow(world.storm.z, 0.7);
}

// The foam blown down the wind (`storm::streaks`): short broken streaks in rows that wander, each starting where a
// white horse is thrown and widening and fading down the wind, and in a gale a thin veil of shreds over wide patches
// between them. Where a streak is too thin for the screen it is the tone they make together (`storm::streak_mean`).
// Returns how white the point is.
fn foam_streaks(point: vec2<f32>, time: f32, footprint: f32) -> f32 {
    let amount = world.storm.z;
    let frame = foam_frame(point);
    let heads = streak_heads();
    let mean = heads * (STREAK_SHORTEST + 0.5 * (STREAK_LONGEST - STREAK_SHORTEST) * amount)
        / (STREAK_CELLS_ALONG * CAP_CELL) * 1.5 * (STREAK_HALF_LEAST + STREAK_HALF_MOST) / CAP_CELL * STREAK_FILL;
    let veil = amount * amount * smoothstep(0.55, 0.95, 1.0 - foam_frame_gust);
    let seen = detail_seen(STREAK_HALF_LEAST + STREAK_HALF_MOST, footprint);
    var here = 0.0;
    if (seen > 0.0) {
        let stretch = STREAK_CELLS_ALONG * CAP_CELL;
        let column = i32(floor(frame.x / stretch));
        let row = i32(floor(frame.y / CAP_CELL));
        let seed = row_seed(row);
        // none is longer than the longest of these, so no farther back is asked
        let longest = STREAK_SHORTEST + (STREAK_LONGEST - STREAK_SHORTEST) * amount;
        for (var back = 0; back <= i32(ceil(longest / stretch)); back = back + 1) {
            let streak = streak_of(column - back, row, seed, heads);
            let along = frame.x - streak.head.x;
            if (along < -2.0 || along >= streak.length) {
                continue;
            }
            let part = max(along, 0.0) / streak.length;
            let middle = streak.head.y + STREAK_WANDER * sin(along * TAU / STREAK_WANDER_LONG + streak.phase);
            let half = streak.half * (1.0 + part + 0.8 * exp(-max(along, 0.0) / 7.0));
            let across = 1.0 - smoothstep(0.4 * half, half, abs(frame.y - middle));
            here = max(here, across * (1.0 - part * part) * smoothstep(-2.0, 2.0, along));
        }
        if (here > 0.0) {
            // broken along its length, and lace inside
            let ragged = storm_noise(frame * vec2<f32>(0.6, 1.0), 4.0, footprint);
            here = here * smoothstep(0.22, 0.6, ragged.y) * (0.6 + 0.4 * ragged.x);
        }
    }
    let thin = foam_cover(frame, max(mix(mean, 0.9 * here, seen), 0.45 * veil), footprint);
    return thin * smoothstep(0.0, 0.35, amount);
}

// The foam the bores of a storm's surf leave between them: patches carried up the slope with the waves, two
// copies half their time apart and faded into each other. Dense and white where the water is shallowest and a
// wave has just gone over, opening into lace farther out. They are carried down the wind at one speed: a way taken
// from the bed's slope turns over at a bar's crest, where the patches of the two sides met in a straight hard edge.
fn storm_surf(point: vec2<f32>, time: f32, depth: f32, height_deep: f32, footprint: f32) -> f32 {
    let broken = breaking_over(height_deep * shoaling_at(depth), depth);
    if (broken <= 0.05) {
        return 0.0;
    }
    let speed = sqrt(GRAVITY * BORE_DEPTH);
    var patches = vec2<f32>(0.0);
    for (var copy = 0; copy < 2; copy = copy + 1) {
        let cycle = view.carried.waves + 0.5 * f32(copy);
        let age = fract(cycle) * world.sea.y;
        let weight = 1.0 - abs(2.0 * fract(cycle) - 1.0);
        // it rides with the bore a little and then stays behind, so it is carried at a part of the wave's speed
        let carried = point - world.wind.yz * 0.3 * speed * age;
        let lane = f32(i32(floor(cycle)) % 31) * 71.0 + 130.0 * f32(copy);
        patches = patches + weight * storm_noise(carried + lane, 11.0, footprint);
    }
    // more of the surface the nearer the shore
    let inshore = 1.0 - smoothstep(0.3, 2.2, depth);
    let there = smoothstep(0.62 - 0.22 * inshore, 0.95 - 0.2 * inshore, patches.x);
    // a higher sea leaves more of it (`storm::highness`)
    let amount = broken * there * (0.35 + 0.4 * patches.y + 0.45 * inshore * inshore)
        * (0.45 + 0.9 * storm_high);
    if (amount <= 0.02) {
        return 0.0;
    }
    // (the lace drifts down the wind: a way that differs from place to place, times the clock, would shear it
    // more the longer the world runs)
    let lace = foam_cover(down_wind(point) - vec2<f32>(0.8 * time, 0.0), min(amount, 0.97), footprint);
    return lace * (0.55 + 0.45 * saturate(amount));
}

// The sheet of water the last bore throws up the beach and draws back, over the shallows as far as the run-up
// reaches (Stockdon et al. 2006, a flat beach: `STOCKDON` sqrt(H0 L0), 1.2 m for 5 m waves of 10 s): a lace
// with a foamy front that runs up in the first third of the period and falls back in the rest, its line ragged
// along the shore. `steepness` is the bed's, which turns the front's metres into depth.
fn storm_run_up(point: vec2<f32>, raw_depth: f32, steepness: f32, height_deep: f32, footprint: f32) -> f32 {
    let deep_length = GRAVITY * world.sea.y * world.sea.y / TAU;
    let run_up = STOCKDON * sqrt(height_deep * deep_length);
    // (the deepest the front can lie, so that the open sea reads nothing)
    if (raw_depth > 0.35 * run_up + steepness * 8.0) {
        return 0.0;
    }
    let slow = storm_noise(point, 9.0, footprint);
    let age = fract(view.carried.waves + 0.3 * slow.y);
    let up = smoothstep(0.0, 0.3, age) * (1.0 - smoothstep(0.3, 1.0, age));
    // the depth of the water at the front of the sheet, deepest when it has drawn back; ragged by metres
    let front = run_up * (0.05 + 0.3 * (1.0 - up)) + steepness * 10.0 * (slow.x - 0.5);
    if (raw_depth > front + steepness * 2.0) {
        return 0.0;
    }
    // the lip in pieces a few metres long
    let pieces = storm_noise(point, 3.0, footprint).y;
    let lip = (1.0 - smoothstep(0.0, steepness * 1.4, abs(raw_depth - front))) * smoothstep(0.3, 0.65, pieces);
    let inside = 1.0 - smoothstep(front - steepness * 3.0, front, raw_depth);
    let sheet = inside * foam_cover(down_wind(point), 0.2 + 0.4 * slow.y, footprint);
    return max(lip, sheet);
}

// The white water seething at the foot of a steep shore in a storm: a band several times the wave's height at
// the foot wide, boiling in patches that come and go, dense against the rock and trailing off into shreds.
fn storm_foot(point: vec2<f32>, found: ShoreFound, time: f32, footprint: f32) -> f32 {
    if (found.share <= 0.0 || found.across < 0.0) {
        return 0.0;
    }
    let height_deep = world.sea.x * reached(point) * face_share(found);
    let at_foot = min(height_deep * shoaling_at(max(found.toe, 0.3)), BREAKER_INDEX * max(found.toe, 0.3));
    let wide = 2.0 + 5.0 * at_foot;
    let near = 1.0 - smoothstep(0.0, wide, found.across);
    if (near <= 0.0) {
        return 0.0;
    }
    let carried = point - view.carried.way_seconds * 0.7;
    let boil = storm_noise(carried + vec2<f32>(0.0, 1.9 * time), 2.6, footprint).x;
    let burst = storm_noise(point + 37.0 * floor(view.carried.waves), 8.0, footprint).y;
    let amount = saturate(near * (0.2 + 0.9 * boil * burst + 0.45 * near * near));
    return found.share * smoothstep(0.1, 0.8, at_foot) * foam_cover(down_wind(point) - vec2<f32>(0.7 * time, 0.0), amount, footprint);
}

// The spray a storm's waves throw up where they slam into a steep shore: a cloud of drops standing at each place
// of `steep_shore::spray_sites`, as high as `SPRAY_HEIGHT` times the wave at the face's foot, going up as fast as
// it falls again under gravity, and blown down the wind. It bursts as the crest of the open sea's plane wave
// reaches the place, as the white water there does (`shore_white_water`), and not for every crest.
struct SprayFragment {
    @builtin(position) clip: vec4<f32>,
    // across from -1 to 1, and up from 0 to 1 at the cloud's top
    @location(0) uv: vec2<f32>,
    @location(1) seed: f32,
    @location(2) fade: f32,
}

@vertex
fn spray_vertex(@location(0) site: vec4<f32>, @builtin(vertex_index) index: u32) -> SprayFragment {
    var fragment: SprayFragment;
    // nothing, unless a wave bursts here now
    fragment.clip = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    let line = site.xy;
    var found: ShoreFound;
    found.landward = vec2<f32>(cos(site.z), sin(site.z));
    let toward = world.wind.yz;
    let time = view.water.x;
    let phase = wobbled(open_phase(line, wavelength_at(TABLE_DEPTH)), line);
    let crest_number = i32(floor(phase));
    let height_deep = world.sea.x * reached(line) * face_share(found) * crest_height(crest_number, line);
    let toe = max(site.w, 0.01);
    let at_toe = min(height_deep * shoaling_at(toe), BREAKER_INDEX * toe);
    let own = hash4(vec2<i32>(floor(line)) + vec2<i32>(crest_number * 37, 0), 1850u);
    // a wave smaller than this throws nothing that shows
    let force = smoothstep(0.05, 0.6, at_toe) * world.storm.x;
    if (force <= 0.0 || own.x > 0.75 * force) {
        return fragment;
    }
    let top = (SPRAY_HEIGHT * at_toe + 2.0) * (0.6 + 0.8 * own.y);
    let up_seconds = sqrt(2.0 * top / GRAVITY);
    let age = fract(phase) * world.sea.y - own.z * 0.6;
    let life = 3.0 * up_seconds;
    if (age <= 0.0 || age >= life) {
        return fragment;
    }
    // thrown up in the time it takes to fall from its top, and falling back slower as fine drops
    let fallen = select((age - up_seconds) / (2.0 * up_seconds), (up_seconds - age) / up_seconds, age < up_seconds);
    let height = top * max(1.0 - fallen * fallen, 0.05);
    let wide = (1.8 + 1.6 * at_toe) * (0.6 + 0.8 * age / life) * (0.7 + 0.6 * own.w);
    let corner = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0),
    )[index];
    let right = normalize(vec3<f32>(view.row_x.xy, 0.0));
    // blown down the wind, and toward the land with it, more the longer it has hung
    let blown = toward * age * min(0.12 * world.wind.x, 2.5);
    let base = vec3<f32>(line + blown - found.landward * 0.6, 0.0);
    let point = base + right * corner.x * wide + vec3<f32>(0.0, 0.0, corner.y * height);
    fragment.clip = project(point);
    fragment.uv = corner;
    fragment.seed = own.y * 91.0 + age * 2.5;
    fragment.fade = smoothstep(0.0, 0.15, age) * (1.0 - smoothstep(0.55 * life, life, age));
    return fragment;
}

@fragment
fn spray_main(fragment: SprayFragment) -> @location(0) vec4<f32> {
    // narrow where it leaves the water and broad above, ragged, and in drops that thin towards the top
    let uv = fragment.uv;
    let spread = 0.3 + 0.7 * sqrt(max(uv.y, 0.0));
    let billow = value_noise3(vec3<f32>(uv * vec2<f32>(3.0, 4.0), fragment.seed), 1851u);
    let drops = value_noise3(vec3<f32>(uv * vec2<f32>(11.0, 16.0), fragment.seed * 1.7), 1852u);
    let off = abs(uv.x) / spread + 0.7 * (billow - 0.5);
    let body = (1.0 - smoothstep(0.35, 1.0, off)) * (1.0 - smoothstep(0.55, 1.0, uv.y + 0.6 * (billow - 0.5)));
    let thick = smoothstep(0.2, 0.65, 0.6 * drops + 0.55 * billow + 0.25 * (1.0 - uv.y));
    let alpha = saturate(body * thick * fragment.fade);
    return vec4<f32>(under_the_clouds(look_foam_colour(), fragment.clip) * alpha, alpha);
}
