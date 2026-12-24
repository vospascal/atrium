// The sea of a strong wind (`storm.rs`): what is laid over the breeze's sea of `water.wgsl` as `world.storm.x`
// goes from nothing to whole. All of it is in world metres.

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
    // mostly the light on the slopes, which makes a lit side and a shaded one of each wave
    let lit = dot(slope, vec2<f32>(-0.7071, 0.7071));
    return look_storm_sea_tone() * (0.3 * sum - 0.6 * lit);
}

// How far a crest is pushed out of its line in a storm, in cycles: two noises, one a few wavelengths across and
// one within a crest, carried along with the waves.
fn storm_bend(point: vec2<f32>, time: f32) -> f32 {
    let carried = point - world.wind.yz * time * 3.0;
    // gentle enough that the phase still only goes one way, or a crest's foam tears into loops
    return world.storm.x * (0.3 * (pasture_noise(carried / 27.0, 1803u) - 0.5)
        + 0.05 * (pasture_noise(carried / 8.0, 1804u) - 0.5));
}

// How much of a breaking crest is there in a storm: a crest breaks in pieces about a dozen metres long (by eye,
// shorter than the coherence of the peak's crest), others for each crest.
fn storm_broken(point: vec2<f32>, crest_number: i32) -> f32 {
    if (world.storm.x <= 0.0) {
        return 1.0;
    }
    let apart = vec2<f32>(f32(crest_number % 61) * 5.3, f32(crest_number % 47) * 3.1);
    return mix(1.0, smoothstep(0.34, 0.6, pasture_noise(point / 12.0 + apart, 1805u)), world.storm.x);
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
