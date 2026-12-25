// Showers: where it rains, how hard, and the wind ahead of it. The arithmetic of `weather/shower.rs`, which has the
// numbers and tests it. Part of every shader of the map and of the passes over the frame. All of it is asked only
// where the rain is uneven (`uneven`): on a dry day and in a steady rain nothing here is read. A thunderstorm is one
// more cell beside the showers', with a place of its own (`weather/thunderstorm.rs`).

struct Shower {
    // the mean rain, mm an hour; the share of it in cells; how far a shaft trails for each metre under its cloud;
    // and the clouds' base
    rain: vec4<f32>,
    // the way the clouds go, and the most wind a cell adds ahead of it, m/s
    way: vec4<f32>,
    // the clouds' drift
    drift: vec4<f32>,
    // the picture of the water on the ground: its west and north, and how far it goes east and south, m; all nothing
    // where the ground is wet alike
    ground: vec4<f32>,
    // the thunderstorm: the way it goes, how far the edge of its rain has still to go to STORM_FROM, m, and how heavy
    // it is, 0 none to 1
    storm: vec4<f32>,
}

// Whether it rains more in one place than in another: in cells, or under a thunderstorm.
fn uneven(shower: Shower) -> bool {
    return shower.rain.y > 0.0 || shower.storm.w > 0.0;
}

// The water on the ground at a place (`GroundWater::bytes`), each from 0 to 1 of its most: what wets the surface, what
// stands on the soil, what stands where it is trodden, and under a crown how wet it is and then how much drips.
// `wet_map` is declared by each shader this is part of. Past the map it is as at its side.
fn ground_water(place: vec2<f32>, shower: Shower) -> vec4<f32> {
    let from_corner = vec2<f32>(place.x - shower.ground.x, shower.ground.y - place.y);
    let at = clamp(from_corner, vec2<f32>(WET_HALF_CELL), shower.ground.zw - WET_HALF_CELL);
    return textureSampleLevel(wet_map, cloud_sampler, at / WET_ACROSS, 0.0);
}

// How deep in the cells a place under the clouds is.
fn cell_depth(place: vec2<f32>, drift: vec4<f32>) -> f32 {
    let first = textureSampleLevel(cloud_map, cloud_sampler, (place - drift.xy) / CELL_ACROSS, 0.0).x;
    let second = textureSampleLevel(cloud_map, cloud_sampler, (place - drift.zw) / CELL_ACROSS + CELL_SECOND, 0.0).x;
    return 0.5 * (first + second);
}

// How whole the cloud of a cell is over a place, 0 to 1.
fn cell_cloud(place: vec2<f32>, drift: vec4<f32>) -> f32 {
    return smoothstep(CELL_EDGE - CELL_CLOUD.x, CELL_EDGE - CELL_CLOUD.y, cell_depth(place, drift));
}

// ---- a thunderstorm ----

// How far a place is ahead of the edge of its rain, m, less than 0 in it, and how far to the side of its middle.
fn storm_edge(place: vec2<f32>, storm: vec4<f32>) -> vec2<f32> {
    let off = place - STORM_FROM;
    let aside = dot(off, vec2<f32>(-storm.y, storm.x));
    return vec2<f32>(dot(off, storm.xy) + storm.z + aside * aside / (2.0 * STORM_SIDE.z), aside);
}

fn storm_across(aside: f32) -> f32 {
    return 1.0 - smoothstep(STORM_SIDE.x, STORM_SIDE.x + STORM_SIDE.y, abs(aside));
}

// How much of the burst there is so far ahead of the edge, and how much of all the rain behind the edge is not over.
fn storm_burst(ahead: f32) -> f32 {
    return smoothstep(-STORM_EASES.x - STORM_BURST, STORM_EASES.x - STORM_BURST, ahead);
}

fn storm_lasts(ahead: f32) -> f32 {
    let ends = -STORM_BURST - STORM_TRAILS;
    return smoothstep(ends, ends + STORM_EASES.y, ahead);
}

fn storm_rain(place: vec2<f32>, shower: Shower) -> f32 {
    let from_edge = storm_edge(place, shower.storm);
    if (from_edge.x > STORM_EDGE.y) {
        return 0.0;
    }
    let broad = textureSampleLevel(cloud_map, cloud_sampler, (place - shower.drift.xy) / CELL_ACROSS, 0.0).x;
    let detail = textureSampleLevel(cloud_map, cloud_sampler, (place - shower.drift.zw) / CLOUD_DETAIL_ACROSS, 0.0).y;
    let ahead = from_edge.x + STORM_EDGE.y * (1.2 * (broad - 0.5) + 0.8 * (detail - 0.5));
    return STORM_RAIN * shower.storm.w * (1.0 - smoothstep(-STORM_EDGE.x, 0.0, ahead))
        * mix(STORM_LIGHTER, 1.0, storm_burst(ahead)) * storm_lasts(ahead) * storm_across(from_edge.y);
}

// How dark its cloud is over a place, 0 to 1 in the burst of one that is heavy.
fn storm_dark(place: vec2<f32>, storm: vec4<f32>) -> f32 {
    let from_edge = storm_edge(place, storm);
    return min(1.6 * storm.w, 1.0) * (1.0 - smoothstep(STORM_DARK.y, STORM_DARK.x, from_edge.x))
        * mix(STORM_DARK.z, 1.0, storm_burst(from_edge.x)) * storm_lasts(from_edge.x) * storm_across(from_edge.y);
}

// The wind its cold air adds, m/s east and north: outwards from the arc of its front, ahead of the rain.
fn storm_outflow(place: vec2<f32>, storm: vec4<f32>) -> vec2<f32> {
    let from_edge = storm_edge(place, storm);
    let blows = STORM_GUST.w * storm.w * storm_across(from_edge.y)
        * (1.0 - smoothstep(STORM_GUST.x - STORM_GUST.y, STORM_GUST.x, from_edge.x))
        * smoothstep(-STORM_GUST.z, 0.0, from_edge.x);
    let out = normalize(vec2<f32>(1.0, from_edge.y / STORM_SIDE.z));
    return blows * (out.x * storm.xy + out.y * vec2<f32>(-storm.y, storm.x));
}

// The most it rains anywhere, mm an hour.
fn heaviest_rain(shower: Shower) -> f32 {
    return shower.rain.x * (1.0 + shower.rain.y * (CELL_WHOLE - 1.0)) + STORM_RAIN * shower.storm.w;
}

// The rain at a point of the world, mm an hour, where it is uneven.
fn shower_rain(world: vec3<f32>, shower: Shower) -> f32 {
    let place = world.xy + shower.way.xy * shower.rain.z * max(shower.rain.w - world.z, 0.0);
    var storm = 0.0;
    if (shower.storm.w > 0.0) {
        storm = storm_rain(place, shower);
        if (shower.rain.x * shower.rain.y == 0.0) {
            return shower.rain.x + storm;
        }
    }
    let here = cell_depth(place, shower.drift);
    var share = 0.0;
    if (here >= CELL_EDGE - 0.5 * CELL_FRAY.x) {
        let ahead = cell_depth(place + shower.way.xy * CELL_LOOKED_ALONG, shower.drift);
        let trails = smoothstep(-CELL_SIDE_SOFT, CELL_SIDE_SOFT, ahead - here);
        let detail = textureSampleLevel(cloud_map, cloud_sampler, (place - shower.drift.zw) / CLOUD_DETAIL_ACROSS, 0.0).y;
        let edge = CELL_EDGE - 0.5 * CELL_FRAY.x + mix(CELL_FRAY.x, CELL_FRAY.y, trails) * detail;
        share = smoothstep(edge, edge + mix(CELL_EDGE_SOFT.x, CELL_EDGE_SOFT.y, trails), here);
    }
    return storm + shower.rain.x * (1.0 + shower.rain.y * (CELL_WHOLE * share - 1.0));
}

// The wind the cells and a thunderstorm add at a place, m/s east and north.
fn shower_outflow(place: vec2<f32>, shower: Shower) -> vec2<f32> {
    var outflow = vec2<f32>(0.0);
    if (shower.storm.w > 0.0) {
        outflow = storm_outflow(place, shower.storm);
    }
    if (shower.way.z != 0.0) {
        outflow += cell_outflow(place, shower);
    }
    return outflow;
}

// A cell's: out from under it, ahead of the edge that leads.
fn cell_outflow(place: vec2<f32>, shower: Shower) -> vec2<f32> {
    let here = cell_depth(place, shower.drift);
    let blows = smoothstep(CELL_EDGE - CELL_OUTFLOW.x, CELL_EDGE - CELL_OUTFLOW.y, here)
        * (1.0 - smoothstep(CELL_EDGE, CELL_EDGE + CELL_OUTFLOW.z, here));
    if (blows == 0.0) {
        return vec2<f32>(0.0);
    }
    let way = shower.way.xy;
    let aside = vec2<f32>(-way.y, way.x);
    let falls = here - vec2<f32>(cell_depth(place + way * CELL_LOOKED_ALONG, shower.drift),
        cell_depth(place + aside * CELL_LOOKED_ALONG, shower.drift));
    let out = falls / max(length(falls), 1.0e-4);
    return shower.way.z * blows * max(out.x, 0.0) * (out.x * way + out.y * aside);
}

// ---- a wet surface ----

// How much darker a wet surface is, and how much more on a pale one (dry sand and paths take up water and halve
// their reflectance; dark soil and leaves change less), and how much richer its colour. By eye, gentler than the
// measured figures (README) to stay within the drawing's light look.
const WET_DARKENS: f32 = 0.13;
const WET_DARKENS_PALE: f32 = 0.11;
const WET_RICHER: f32 = 0.22;
// where each place has its own water, grass takes this share of the darkening, and is cooler by this. By eye.
const WET_GRASS_DARKENS: f32 = 0.35;
const WET_GRASS_COOLER: vec3<f32> = vec3<f32>(0.965, 1.0, 1.035);

// How bare the ground of a colour is, 0 for grass to 1 for earth, sand, stone and timber: nothing green.
fn bareness(colour: vec3<f32>) -> f32 {
    return 1.0 - smoothstep(0.0, 0.07, colour.g - max(colour.r, colour.b));
}

fn wet_darker(light: f32) -> f32 {
    return WET_DARKENS + WET_DARKENS_PALE * smoothstep(0.45, 0.75, light);
}

// A colour that is `wet`, 0 to 1.
fn wet_look(colour: vec3<f32>, wet: f32) -> vec3<f32> {
    let light = dot(colour, vec3<f32>(0.299, 0.587, 0.114));
    let richer = vec3<f32>(light) + (colour - vec3<f32>(light)) * (1.0 + WET_RICHER * wet);
    return saturate(richer * (1.0 - wet_darker(light) * wet));
}

// The same where each place has its own water: grass is hardly darker, only cooler.
fn wet_look_here(colour: vec3<f32>, wet: f32) -> vec3<f32> {
    let grass = 1.0 - bareness(colour);
    let cooler = mix(vec3<f32>(1.0), WET_GRASS_COOLER, grass * wet);
    return wet_look(colour, wet * mix(1.0, WET_GRASS_DARKENS, grass)) * cooler;
}

// The dry colour of one that `wet_look_here` made `wet`: near enough, as its light is the wet one's.
fn wet_undone(colour: vec3<f32>, wet: f32) -> vec3<f32> {
    let grass = 1.0 - bareness(colour);
    let share = wet * mix(1.0, WET_GRASS_DARKENS, grass);
    let warmer = colour / mix(vec3<f32>(1.0), WET_GRASS_COOLER, grass * wet);
    let light = dot(warmer, vec3<f32>(0.299, 0.587, 0.114)) * (1.0 + WET_DARKENS * share);
    let lighter = warmer / (1.0 - wet_darker(light) * share);
    let grey = vec3<f32>(dot(lighter, vec3<f32>(0.299, 0.587, 0.114)));
    return grey + (lighter - grey) / (1.0 + WET_RICHER * share);
}
