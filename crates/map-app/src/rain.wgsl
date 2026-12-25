// Falling rain (`rain.rs`): one quad a streak, no vertex data. Walking, two boxes of drops round the eye, the near
// and the far; from above, a light veil of short strokes over the land, in two levels of a lattice that cross-fade
// as the view grows. Every drop has a place in the world (a box wraps round the camera, and what it wraps is out of
// sight), so nothing swims as the camera moves, and there is no grid: the places are hashes of the drop's number.
//
// A streak is where a falling drop goes during one look: its speed times the exposure. The drop's size is the median
// of Marshall and Palmer's distribution (1948) at the rain's rate, its speed Atlas, Srivastava and Sekhon's fit
// (1973) to Gunn and Kinzer's measurements (1949); the README says which numbers are by eye.

// Marshall and Palmer: the slope of the drop sizes, per mm, and the median drop by volume from it
const RAIN_SLOPE: f32 = 4.1;
const RAIN_SLOPE_POWER: f32 = -0.21;
const RAIN_MEDIAN: f32 = 3.67;
// how long one look takes in a drop, in seconds: what a streak's length is. By eye.
const RAIN_EXPOSURE: f32 = 0.03;
// the wind at the drops' height against the wind at 10 m
const RAIN_WIND: f32 = 0.6;
// walking: the boxes' half widths and heights, metres; a drop nearer the eye than this is not drawn
const RAIN_NEAR_BOX: vec2<f32> = vec2<f32>(4.5, 6.0);
const RAIN_FAR_BOX: vec2<f32> = vec2<f32>(18.0, 11.0);
const RAIN_NEAREST: f32 = 0.6;
// widths in pixels and how much of a streak is seen. By eye.
const RAIN_WIDTH: f32 = 1.7;
const RAIN_WALK_SEEN: f32 = 0.65;
const RAIN_VEIL_SEEN: f32 = 0.7;
// a stroke of the veil is this much wider than a streak of a walk
const RAIN_VEIL_WIDER: f32 = 1.2;
// from above: a stroke's length and how far it runs down the screen in one go, pixels; how often it does, a
// second; how high over the water level the strokes are, metres for each metre of the depth looked at
const RAIN_VEIL_LENGTH: f32 = 22.0;
const RAIN_VEIL_RUN: f32 = 70.0;
const RAIN_VEIL_RATE: f32 = 1.7;
const RAIN_VEIL_HEIGHT: f32 = 0.04;
// the veil's lattice is this many times the depth looked at
const RAIN_VEIL_BOX: f32 = 1.6;
const RAIN_COLOUR: vec3<f32> = vec3<f32>(0.80, 0.85, 0.92);

struct Streak {
    @builtin(position) clip: vec4<f32>,
    // across the streak from -1 to 1, and along it from its head, 0, to its tail, 1
    @location(0) place: vec2<f32>,
    @location(1) seen: f32,
}

fn rain_hash(drop: u32, turn: u32) -> vec4<f32> {
    let cell = vec2<i32>(i32(drop), i32(turn));
    return vec4<f32>(cloud_hash(cell, 4001u), cloud_hash(cell, 4002u), cloud_hash(cell, 4003u), cloud_hash(cell, 4004u));
}

// The speed a drop of this rain falls at, m/s.
fn rain_fall(rain: f32) -> f32 {
    let drop = RAIN_MEDIAN / (RAIN_SLOPE * pow(max(rain, 0.05), RAIN_SLOPE_POWER));
    return max(9.65 - 10.3 * exp(-0.6 * drop), 1.0);
}

// The rain whose drops are drawn, mm an hour: the mean, or a thunderstorm's, which may have to come yet.
fn rain_seen() -> f32 {
    return max(view.weather.y, STORM_RAIN * view.shower.storm.w);
}

@vertex
fn rain_streak(@builtin(vertex_index) index: u32, @builtin(instance_index) instance: u32) -> Streak {
    // two triangles of a quad: across (-1 or 1), along (0 or 1)
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0),
    );
    let corner = corners[index];
    let second = instance >= RAIN_FIRST_LAYER;
    let time = view.water.x;
    let walking = view.weather.z > 0.5;
    // zero while the world stands still
    let wind = view.wind.yz * view.wind.x * RAIN_WIND;
    let eye = view.position.xyz;
    let forward = view.row_depth.xyz;
    var head: vec3<f32>;
    var tail: vec3<f32>;
    var seen: f32;
    if (walking) {
        let box = select(RAIN_NEAR_BOX, RAIN_FAR_BOX, second);
        let hash = rain_hash(instance, 0u);
        let extra = rain_hash(instance, 1u);
        // each drop falls a little faster or slower and drifts a little, so no two cycles are alike
        let speed = rain_fall(rain_seen()) * (0.85 + 0.3 * hash.w);
        let velocity = vec3<f32>(wind + (extra.xy - 0.5) * 0.6, -speed);
        let size = vec3<f32>(2.0 * box.x, 2.0 * box.x, box.y);
        let low = eye - vec3<f32>(box.x, box.x, box.y * 0.35);
        let start = hash.xyz * size + velocity * time;
        head = low + (start - low) - size * floor((start - low) / size);
        tail = head - velocity * RAIN_EXPOSURE;
        // fading out at the box's sides and far off, and in the far box near the eye, where the near one is
        let off = length(head.xy - eye.xy);
        seen = RAIN_WALK_SEEN * (1.0 - smoothstep(0.7 * box.x, box.x, off));
        if (second) {
            seen *= 0.7 * smoothstep(0.6 * RAIN_NEAR_BOX.x, RAIN_NEAR_BOX.x, off);
        }
    } else {
        // the depth of the water level in the middle of the view
        let depth = max(eye.z / max(-forward.z, 0.05), 1.0);
        let looked_at = eye.xy + forward.xy * depth;
        let level = log2(depth * RAIN_VEIL_BOX);
        let part = fract(level);
        // the level of this lattice, so that a drop keeps its place while the view grows through it
        let number = floor(level) + select(0.0, 1.0, second);
        let size = exp2(number);
        let weight = select(1.0 - part, part, second);
        let hash = rain_hash(instance, 0u);
        let cycle = time * RAIN_VEIL_RATE * (0.85 + 0.3 * hash.w) + hash.z;
        let place = rain_hash(instance, 1u + 2u * u32(floor(cycle) % 1000.0) + 2000u * u32(max(number, 0.0)));
        let low = looked_at - vec2<f32>(0.5 * size);
        let spot = place.xy * size;
        let anchor = vec3<f32>(low + (spot - low) - size * floor((spot - low) / size), RAIN_VEIL_HEIGHT * depth);
        let pixel = dot(anchor - eye, forward) / view.plants.x;
        // down the screen and leaning with the wind, as a stroke on the page
        let up = normalize(view.row_y.xyz);
        let right = normalize(view.row_x.xyz);
        let lean = clamp(dot(vec3<f32>(wind, 0.0), right) / rain_fall(rain_seen()), -0.8, 0.8);
        let down = normalize(right * (lean + 0.12) - up);
        let age = fract(cycle);
        head = anchor + down * ((age - 0.5) * RAIN_VEIL_RUN * pixel);
        let slower = rain_fall(rain_seen()) / 7.0;
        tail = head - down * (RAIN_VEIL_LENGTH * (0.5 + 0.5 * slower) * pixel);
        seen = RAIN_VEIL_SEEN * weight * sin(3.14159265 * age);
    }
    var streak: Streak;
    let point = mix(head, tail, corner.y);
    let depth = dot(point - eye, forward);
    if (depth < RAIN_NEAREST || seen <= 0.0) {
        // nothing: every corner in one place
        streak.clip = vec4<f32>(0.0, 0.0, 0.0, 1.0);
        return streak;
    }
    // in a shower a drop is one of its heart's, and falls only as far as the rain here has as many
    if (uneven(view.shower)) {
        let share = sqrt(shower_rain(vec3<f32>(head.xy, min(head.z, view.shower.rain.w)), view.shower)
            / min(RAIN_FULL_FROM, heaviest_rain(view.shower)));
        if (rain_hash(instance, 7u).x > share) {
            streak.clip = vec4<f32>(0.0, 0.0, 0.0, 1.0);
            return streak;
        }
    }
    let side = normalize(cross(tail - head, point - eye));
    streak.clip = project(point + side * (corner.x * 0.5 * RAIN_WIDTH * select(RAIN_VEIL_WIDER, 1.0, walking) * depth / view.plants.x));
    streak.place = corner;
    streak.seen = seen;
    return streak;
}

@fragment
fn rain_colour(streak: Streak) -> @location(0) vec4<f32> {
    let soft = (1.0 - streak.place.x * streak.place.x) * (1.0 - smoothstep(0.55, 1.0, streak.place.y)) * smoothstep(0.0, 0.12, streak.place.y);
    return vec4<f32>(RAIN_COLOUR, streak.seen * soft);
}
