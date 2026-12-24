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
        sum = sum + seen * (crest * crest * crest - 0.3125);
        slope = slope - way * (seen * 1.5 * crest * crest * sin(phase));
    }
    let lit = dot(slope, vec2<f32>(-0.7071, 0.7071));
    return look_storm_sea_tone() * (0.45 * sum - 0.35 * lit);
}

// How far a crest is pushed out of its line in a storm, in cycles: two noises, one a few wavelengths across and
// one within a crest, carried along with the waves.
fn storm_bend(point: vec2<f32>, time: f32) -> f32 {
    let carried = point - world.wind.yz * time * 3.0;
    return world.storm.x * (0.34 * (pasture_noise(carried / 23.0, 1803u) - 0.5)
        + 0.18 * (pasture_noise(carried / 7.5, 1804u) - 0.5));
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
