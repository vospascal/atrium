// The sea of a strong wind (`storm.rs`): what is laid over the breeze's sea of `water.wgsl` as `storm_strength()`
// goes from nothing to whole. All of it is in world metres.

// How much of a storm the sea is, 0 to 1: nothing in a shader built without the storm's look, so that the
// GPU's compiler leaves out all that asks it.
fn storm_strength() -> f32 {
    if (has(LOOK_STORM)) {
        return world.storm.x;
    }
    return 0.0;
}

// Four short waves crossing from inside the wind's spread, peaked at their crests, as a tone: lighter on the
// crests and on the sides turned to the drawing's north-western light, darker in the troughs. Their interference
// makes crests a wavelength or so long, in groups. Where a wave is too small on the screen it is not there.
fn storm_sea(point: vec2<f32>, time: f32, depth: f32, footprint: f32) -> f32 {
    let toward = world.wind.yz;
    let water = max(depth, 0.3);
    let slow = point / 37.0;
    // bent by a slow noise, or four straight trains repeat as a grid
    let bent = point + 7.0 * (vec2<f32>(pasture_noise(slow, 1801u), pasture_noise(slow + vec2<f32>(11.3, 4.7), 1802u)) - 0.5);
    var sum = 0.0;
    var slope = vec2<f32>(0.0);
    for (var wave = 0; wave < 4; wave = wave + 1) {
        let period = STORM_SECONDS[wave];
        let deep = GRAVITY * period * period / TAU;
        let wave_length = deep * sqrt(tanh(TAU * water / deep));
        let seen = detail_seen(0.5 * wave_length, footprint);
        if (seen <= 0.0) {
            continue;
        }
        let way = turned(toward, STORM_TURNS[wave]);
        let phase = TAU * (dot(bent, way) / wave_length - time / period) + 2.4 * f32(wave);
        let crest = 0.5 + 0.5 * cos(phase);
        // high in some places and nearly flat in others, a group a few waves across that goes on with the waves
        let group = bent - way * (0.5 * wave_length / period) * time;
        let high = seen * 2.0 * smoothstep(0.2, 0.8, pasture_noise(group / (1.3 * wave_length), 1806u + u32(wave)));
        // peaked at the crest and flat in the trough (the mean of its fourth power is 35/128)
        sum = sum + high * (crest * crest * crest * crest - 0.2734);
        slope = slope - way * (high * 2.0 * crest * crest * crest * sin(phase));
    }
    // mostly the light on the slopes, which makes a lit side and a shaded one of each wave: their lee faces dark
    // and their backs light, a little turned to the drawing's light from the north west. With that light alone the
    // waves that happen to lie across it would be all that is seen
    let lit = dot(slope, vec2<f32>(-0.28, 0.28) - 0.7 * toward);
    return look_storm_sea_tone() * (0.3 * sum - 0.55 * lit);
}

// How far a crest is pushed out of its line in a storm, in cycles: two noises, one a few wavelengths across and
// one within a crest, carried along with the waves.
fn storm_bend(point: vec2<f32>, time: f32) -> f32 {
    let carried = point - world.wind.yz * time * 3.0;
    // gentle enough that the phase still only goes one way, or a crest's foam tears into loops
    return storm_strength() * (0.3 * (pasture_noise(carried / 27.0, 1803u) - 0.5)
        + 0.05 * (pasture_noise(carried / 8.0, 1804u) - 0.5));
}

// How much of a breaking crest is there in a storm: a crest breaks in pieces about a dozen metres long (by eye,
// shorter than the coherence of the peak's crest), others for each crest.
fn storm_broken(point: vec2<f32>, crest_number: i32) -> f32 {
    if (storm_strength() <= 0.0) {
        return 1.0;
    }
    let apart = vec2<f32>(f32(crest_number % 61) * 5.3, f32(crest_number % 47) * 3.1);
    return mix(1.0, smoothstep(0.34, 0.6, pasture_noise(point / 12.0 + apart, 1805u)), storm_strength());
}

// The white horses: crests that break, spread and fade within seconds, each leaving a patch that drifts. How
// much of the sea they cover is `world.storm.y` (measured, `storm::whitecap_share`), and `world.storm.w` is
// how often a cell of their lattices throws one so that it does. A horse stays within its cell, so a pixel
// asks one cell of each of the two lattices. Returns how white the point is.
fn white_horses(point: vec2<f32>, time: f32, footprint: f32) -> f32 {
    let toward = world.wind.yz;
    let across_way = vec2<f32>(-toward.y, toward.x);
    let half = clamp(CAP_HALF_PER_SPEED * world.wind.x, CAP_HALF_LEAST, CAP_HALF_MOST);
    let seen = detail_seen(half, footprint);
    if (seen <= 0.0) {
        return world.storm.y;
    }
    // the patches drift with the surface's current
    let carried = point - toward * world.wind.w * time;
    var white = 0.0;
    for (var layer = 0; layer < 2; layer = layer + 1) {
        let lattice = carried / CAP_CELL + vec2<f32>(0.47, 0.21) * f32(layer);
        let cell = vec2<i32>(floor(lattice));
        let salt = 1810u + u32(layer);
        let own = hash4(cell, salt);
        let clock = time / CAP_EVERY + own.x;
        let turn = hash4(cell + vec2<i32>(i32(floor(clock)) * 131, 0), salt + 2u);
        if (turn.x >= world.storm.w) {
            continue;
        }
        let age = fract(clock) * CAP_EVERY;
        let cell_half = half * (0.7 + 0.6 * turn.w);
        let margin = min(cell_half * 1.3 / CAP_CELL, 0.45);
        let middle = margin + turn.yz * (1.0 - 2.0 * margin);
        let offset = (lattice - floor(lattice) - middle) * CAP_CELL;
        let run = CAP_RUN * min(age / CAP_BREAKING, 1.0);
        let along = dot(offset, toward);
        // the crest is bent back at its ends
        let across = dot(offset, across_way);
        // ragged at two sizes, drawn out down the wind
        let drawn = vec2<f32>(dot(carried, toward) * 0.35, dot(carried, across_way));
        let ragged = 1.1 * (pasture_noise(drawn / 1.6, 1814u) - 0.5) + 0.7 * (pasture_noise(point / 0.9, 1816u) - 0.5);
        let flat = cell_half * CAP_FLATNESS;
        // breaking: a sharp front running down the wind
        let breaking = 1.0 - smoothstep(0.8 * CAP_BREAKING, 1.4 * CAP_BREAKING, age);
        var here = 0.0;
        if (breaking > 0.0) {
            let front = vec2<f32>((along - run + 0.5 * CAP_RUN + 0.25 * across * across / cell_half) / flat, across / cell_half);
            here = breaking * smoothstep(0.0, 0.2, age) * (1.0 - smoothstep(0.65, 1.15, length(front) + ragged));
        }
        // the patch it leaves, stretched over the way it ran, thinning into lace
        // narrower towards its tail, which is where the crest first broke
        let back = saturate((run - 0.5 * CAP_RUN - along) / (flat + run));
        let left = vec2<f32>((along - 0.5 * run + 0.5 * CAP_RUN) / (flat + 0.5 * run), across / (cell_half * (1.0 - 0.55 * back)));
        let body = (1.0 - smoothstep(0.45, 1.25, length(left) + ragged)) * (1.0 - 0.45 * back);
        if (body > 0.0) {
            let fading = exp(-max(age - CAP_BREAKING, 0.0) / FOAM_LIFETIME);
            // a lace drawn out into threads down the wind
            let lace = foam_net(drawn, 1815u, footprint);
            let torn = saturate(1.3 * lace + 1.4 * (fading - 0.55) + 0.9 * (pasture_noise(drawn / 0.9, 1817u) - 0.3));
            here = max(here, body * fading * torn * smoothstep(0.1, 0.6, age));
        }
        white = max(white, here);
    }
    return mix(world.storm.y, white, seen);
}

// The foam blown in streaks along the wind (`storm::streaks`): broad ones `STREAKS_APART` apart and fainter
// ones between, each wandering, broken along its length and drawn out into threads, moving with the water's
// drift. Returns how white the point is.
fn foam_streaks(point: vec2<f32>, time: f32, footprint: f32) -> f32 {
    let amount = world.storm.z;
    let toward = world.wind.yz;
    let along = dot(point, toward) - world.wind.w * time;
    let across = dot(point, vec2<f32>(-toward.y, toward.x));
    var white = 0.0;
    for (var rank = 0; rank < 2; rank = rank + 1) {
        let apart = STREAKS_APART * select(1.0, 0.37, rank == 1);
        let salt = 1820u + u32(rank) * 3u;
        // wandering: the same bend for neighbouring streaks, or they would cross
        let bent = across + 0.4 * apart * (pasture_noise(vec2<f32>(along / 37.0, across / (3.0 * apart)), salt) - 0.5) * 2.0
            + 3.0 * (pasture_noise(vec2<f32>(along / 9.0, across / apart), salt + 2u) - 0.5);
        let lane = floor(bent / apart);
        let own = hash4(vec2<i32>(i32(lane), rank), salt + 1u);
        // wide in one place and pinched in the next
        let half = (1.0 + 2.2 * own.y) * (0.45 + 1.1 * pasture_noise(vec2<f32>(along / 7.0, lane * 2.3), salt + 2u)) * select(1.0, 0.55, rank == 1);
        let off = abs(bent - (lane + 0.3 + 0.4 * own.x) * apart);
        let pixel = max(footprint, 0.001);
        let covered = saturate((half - off) / pixel + 0.5) * saturate(2.0 * half / pixel);
        if (covered <= 0.0) {
            continue;
        }
        // broken along the streak, the more the less wind there is
        let run = pasture_noise(vec2<f32>(along / 24.0 + own.z * 31.0, lane * 1.7), salt + 2u);
        let there = smoothstep(0.72 - 0.42 * amount, 0.92 - 0.3 * amount, run);
        // threads and holes, drawn out along the wind
        let threads = smoothstep(0.3, 0.7, pasture_noise(vec2<f32>(along / 2.6, bent / 0.7), 1825u))
            * smoothstep(0.2, 0.55, pasture_noise(vec2<f32>(along, bent) / 1.7, 1826u));
        let soft = 1.0 - smoothstep(0.2, 1.0, off / half);
        let torn = mix(0.35, threads, detail_seen(1.0, footprint));
        white = max(white, covered * there * torn * soft * select(1.0, 0.65, rank == 1));
    }
    return white * smoothstep(0.0, 0.35, amount);
}

// The foam the bores of a storm's surf leave between them: patches carried up the slope with the waves, two
// copies half their time apart and faded into each other, torn into lace. More the more of the waves break at
// this depth and the shallower it is. `slope` is the depth's (its way is out to sea).
fn storm_surf(point: vec2<f32>, time: f32, depth: f32, slope: vec2<f32>, height_deep: f32, footprint: f32) -> f32 {
    let broken = breaking_over(height_deep * shoaling_at(depth), depth);
    if (broken <= 0.05 || dot(slope, slope) <= 0.0) {
        return 0.0;
    }
    let shoreward = -normalize(slope);
    let speed = sqrt(GRAVITY * max(depth, 0.3));
    var patches = 0.0;
    for (var copy = 0; copy < 2; copy = copy + 1) {
        let cycle = time / world.sea.y + 0.5 * f32(copy);
        let age = fract(cycle) * world.sea.y;
        let weight = 1.0 - abs(2.0 * fract(cycle) - 1.0);
        // it rides with the bore a little and then stays behind, so it is carried at a part of the wave's speed
        let carried = point - shoreward * 0.3 * speed * age;
        let lane = f32(i32(floor(cycle)) % 31) * 7.1 + 13.0 * f32(copy);
        patches = patches + weight * pasture_noise(carried / 11.0 + lane, 1830u);
    }
    let lace = foam_net(point - shoreward * 0.8 * time, 1831u, footprint);
    // more of the surface the nearer the shore
    let inshore = 1.0 - smoothstep(0.3, 2.2, depth);
    let there = smoothstep(0.62 - 0.22 * inshore, 0.8 - 0.2 * inshore, patches);
    // churned solid here and a thin lace there
    let churn = pasture_noise((point - shoreward * 1.5 * time) / 4.3, 1840u);
    let body = mix(lace, 1.0, smoothstep(0.55, 0.85, churn) * inshore);
    return broken * there * (0.15 + 0.85 * body) * (0.35 + 0.45 * churn + 0.2 * inshore);
}

// The sheet of water the last bore throws up the beach and draws back, over the shallows as far as the run-up
// reaches (Stockdon et al. 2006, a flat beach: `STOCKDON` sqrt(H0 L0), 1.2 m for 5 m waves of 10 s): a lace
// with a foamy front that runs up in the first third of the period and falls back in the rest, its line ragged
// along the shore. `steepness` is the bed's, which turns the front's metres into depth.
fn storm_run_up(point: vec2<f32>, time: f32, raw_depth: f32, steepness: f32, height_deep: f32, footprint: f32) -> f32 {
    let deep_length = GRAVITY * world.sea.y * world.sea.y / TAU;
    let run_up = STOCKDON * sqrt(height_deep * deep_length);
    let ragged = pasture_noise(point / 17.0, 1832u);
    let age = fract(time / world.sea.y + 0.3 * ragged);
    let up = smoothstep(0.0, 0.3, age) * (1.0 - smoothstep(0.3, 1.0, age));
    // the depth of the water at the front of the sheet, deepest when it has drawn back; ragged by metres
    let front = run_up * (0.05 + 0.3 * (1.0 - up))
        + steepness * (9.0 * (pasture_noise(point / 9.0, 1833u) - 0.5) + 3.0 * (pasture_noise(point / 2.7, 1838u) - 0.5));
    if (raw_depth > front + steepness * 2.0) {
        return 0.0;
    }
    let lace = foam_net(point, 1834u, footprint);
    let pieces = smoothstep(0.3, 0.65, pasture_noise(point / 5.0, 1839u));
    let lip = (1.0 - smoothstep(0.0, steepness * 1.4, abs(raw_depth - front))) * pieces;
    let patchy = pasture_noise(point / 8.0 - vec2<f32>(age * 0.6), 1839u);
    let sheet = (1.0 - smoothstep(front - steepness * 3.0, front, raw_depth)) * (0.15 + 0.5 * lace) * (0.4 + 1.2 * patchy);
    return max(lip, sheet);
}

// The white water seething at the foot of a steep shore in a storm: a band several times the wave's height at
// the foot wide, boiling in patches that come and go.
fn storm_foot(point: vec2<f32>, found: ShoreFound, time: f32, footprint: f32) -> f32 {
    if (found.share <= 0.0 || found.across < 0.0) {
        return 0.0;
    }
    let height_deep = world.sea.x * reached(point) * face_share(found);
    let at_foot = min(height_deep * shoaling_at(max(found.toe, 0.3)), BREAKER_INDEX * max(found.toe, 0.3));
    let wide = 2.0 + 4.0 * at_foot;
    let near = 1.0 - smoothstep(0.4 * wide, wide, found.across);
    if (near <= 0.0) {
        return 0.0;
    }
    let boil = value_noise3(vec3<f32>(point / 3.2, time * 0.8), 1835u);
    let burst = value_noise3(vec3<f32>(point / 9.0, time / world.sea.y), 1836u);
    let lace = foam_net(point - world.wind.yz * 0.7 * time, 1837u, footprint);
    let thick = smoothstep(0.34, 0.66, 0.55 * boil + 0.45 * burst + 0.2 * near);
    return found.share * smoothstep(0.1, 0.8, at_foot) * near * thick * (0.35 + 0.65 * lace);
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
    let phase = wobbled(time / world.sea.y - dot(line, toward) / wavelength_at(TABLE_DEPTH), line);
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
    return vec4<f32>(look_foam_colour() * alpha, alpha);
}
