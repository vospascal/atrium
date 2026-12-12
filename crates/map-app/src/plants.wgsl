// The small plants of the ground: grass, and the flowers in it (`plants.rs` has the rule and the
// numbers; `plants_shader.rs` writes the constants in front of this file).
//
// A tuft is seven triangles, a strip from its foot to its tip, and has no vertices of its own: its
// place, its size and its colour are worked out here from its number (the instance) and the chunk's
// field. A chunk's tufts are in blocks, each with its own run of numbers; a block's are drawn as its
// first so many, and each is given no size where it is not to be seen: where nothing grows, where it
// is one too many for the scale it stands at, and where it is too small on the screen to be a thing.
//
// Its colour is its kind of ground's in the drawing, in three flat tones as a crown has (a darker
// foot, a lighter tip), and a flower has a head of its own colour. `detail_seen` takes them away as
// the tuft gets small and leaves the drawing's colour at its foot, so a field from afar is the drawing.

struct PlantChunk {
    // where the chunk's north-west corner is: metres east, metres north
    corner: vec4<f32>,
}

@group(2) @binding(0) var plant_field: texture_2d<f32>;
@group(2) @binding(1) var<uniform> plant_chunk: PlantChunk;

struct TuftFragment {
    @builtin(position) clip: vec4<f32>,
    // where of the chunk's picture its foot is
    @location(0) uv: vec2<f32>,
    // how far along it this is, from 0 at the foot to 1 at the tip; its height in metres; the
    // metres a pixel is across where it stands
    @location(1) shape: vec3<f32>,
    // a flower's head colour, and in w: a flower (over 0.5)
    @location(2) head: vec4<f32>,
    // the colour of its kind of ground, a little lighter or darker for this tuft
    @location(3) own: vec3<f32>,
}

// By eye, all of them: the look of a tuft. They are not in a look file yet.
// how much darker the foot of a tuft is and how much lighter its tip, and where the two begin
const FOOT_TONE: f32 = 0.8;
const TIP_LIGHT: f32 = 0.16;
const FOOT_UNTIL: f32 = 0.3;
const TIP_FROM: f32 = 0.72;
// how much a tuft's own shade differs from the drawing's colour, either way
const OWN_SHADE: f32 = 0.07;
// tufts of one patch lean one way: the size of a patch in metres, and how far a tuft's tip is
// from over its foot, as a share of its height, from its patch and of its own
const PATCH: f32 = 0.7;
const PATCH_LEAN: f32 = 0.3;
const OWN_LEAN: f32 = 0.15;
// the wind: a wind of this many m/s lays the grass as far over as it goes (a share of its height),
// and the gusts are waves this long that go with the wind at its speed
const WIND_FOR_FULL_LEAN: f32 = 25.0;
const MOST_WIND_LEAN: f32 = 0.5;
const GUST_LENGTH: f32 = 14.0;
// no tuft is on the sequence's own place, which has rows the eye finds: each is off it by up to this
// share of the room it has (the distance between the tufts when it is the last one drawn)
const OFF_ITS_PLACE: f32 = 1.0;
// a flower: where its head begins along it, and how wide its stem and its head are as shares of a tuft
const HEAD_FROM: f32 = 0.78;
const STEM_WIDTH: f32 = 0.28;
const HEAD_WIDTH: f32 = 1.7;

fn plant_hash(value: u32) -> u32 {
    let state = value * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

fn unit(value: u32) -> f32 {
    return f32(value >> 8u) / 16777216.0;
}

// A flower's head: buttercup yellow, the white of a daisy, red clover, the pale lilac of the cuckoo flower.
fn head_colour(pick: f32) -> vec3<f32> {
    if (pick < 0.4) {
        return vec3<f32>(0.95, 0.82, 0.25);
    } else if (pick < 0.7) {
        return vec3<f32>(0.97, 0.97, 0.93);
    } else if (pick < 0.87) {
        return vec3<f32>(0.80, 0.45, 0.60);
    }
    return vec3<f32>(0.78, 0.70, 0.88);
}

@vertex
fn vertex_tuft(@builtin(vertex_index) vertex: u32, @builtin(instance_index) tuft: u32) -> TuftFragment {
    var fragment: TuftFragment;
    // no size until it is known to be seen
    fragment.clip = vec4<f32>(2.0, 2.0, 0.0, 1.0);
    fragment.uv = vec2<f32>(0.0);
    fragment.shape = vec3<f32>(0.0);
    fragment.head = vec4<f32>(0.0);
    fragment.own = vec3<f32>(0.0);

    // its own numbers
    let salt = plant_hash(bitcast<u32>(i32(plant_chunk.corner.x)) + plant_hash(bitcast<u32>(i32(plant_chunk.corner.y))));
    let first = plant_hash(tuft + salt);
    let second = plant_hash(first);
    let third = plant_hash(second);
    let fourth = plant_hash(third);
    let fifth = plant_hash(fourth);
    let sixth = plant_hash(fifth);

    // where it stands: its block, and in it any first so many are spread evenly (`plants::spot`)
    let block = tuft / TUFTS_IN_A_BLOCK;
    let number = tuft % TUFTS_IN_A_BLOCK;
    let on_the_sequence = vec2<f32>(f32(number * SPOT_EAST), f32(number * SPOT_SOUTH)) / 4294967296.0;
    let share = fract(on_the_sequence + (vec2<f32>(unit(fifth), unit(sixth)) - 0.5) * OFF_ITS_PLACE / sqrt(f32(number) + 1.0));
    let metres = min(
        (vec2<f32>(f32(block % BLOCKS_ACROSS), f32(block / BLOCKS_ACROSS)) + share) * BLOCK_SIDE,
        vec2<f32>(CHUNK_SIDE - 0.001),
    );
    let cell = vec2<i32>(metres);
    let within = metres - vec2<f32>(cell);
    let north_west = textureLoad(plant_field, cell, 0);
    let north_east = textureLoad(plant_field, cell + vec2<i32>(1, 0), 0);
    let south_west = textureLoad(plant_field, cell + vec2<i32>(0, 1), 0);
    let south_east = textureLoad(plant_field, cell + vec2<i32>(1, 1), 0);
    let grown = mix(mix(north_west, north_east, within.x), mix(south_west, south_east, within.x), within.y);
    // which kind of ground it is on is the nearest sample's, since a kind is not a number to mix
    let row = i32(textureLoad(plant_field, vec2<i32>(metres + 0.5), 0).w + 0.5) - 1;
    if (grown.y <= 0.01 || row < 0) {
        return fragment;
    }
    // the ground is the mesh's two triangles of the cell (`terrain.rs`), so a foot is on it
    var ground = north_west.x + (north_east.x - north_west.x) * within.x + (south_east.x - north_east.x) * within.y;
    if (within.y >= within.x) {
        ground = north_west.x + (south_west.x - north_west.x) * within.y + (south_east.x - south_west.x) * within.x;
    }
    let foot = vec3<f32>(plant_chunk.corner.x + metres.x, plant_chunk.corner.y - metres.y, ground);

    // its patch's numbers
    let patch_cell = vec2<i32>(floor(foot.xy / PATCH));
    let patch_seed = plant_hash(bitcast<u32>(patch_cell.x) + plant_hash(bitcast<u32>(patch_cell.y) + 77u));
    let patch_turn = unit(patch_seed) * 6.2831853;

    // how much of the chunk's tufts the scale here keeps, and whether this is one of them and a thing
    let depth = max(dot(foot - view.position.xyz, view.row_depth.xyz), 0.01);
    let scale = view.plants.x / depth;
    let kept = min(1.0, scale * view.plants.y);
    let flower = unit(first) < grown.z;
    let height = grown.y * (0.7 + 0.6 * unit(second)) * (0.8 + 0.4 * unit(plant_hash(patch_seed)));
    if (f32(number) >= kept * f32(TUFTS_IN_A_BLOCK) || height * scale < view.plants.z) {
        return fragment;
    }
    let width = TUFT_WIDTH / kept;

    // the strip: two points a level for four levels, and the tip
    let point = vertex / 3u + vertex % 3u;
    let level = min(point / 2u, 4u);
    var side = select(-1.0, 1.0, point % 2u == 1u);
    var along = f32(level) / 4.0;
    var across = width * (1.0 - 0.9 * along * along);
    if (flower) {
        var places = array<f32, 5>(0.0, 0.4, HEAD_FROM, 0.5 * (HEAD_FROM + 1.0), 1.0);
        var widths = array<f32, 5>(STEM_WIDTH, STEM_WIDTH, STEM_WIDTH, HEAD_WIDTH, 0.0);
        along = places[level];
        across = width * widths[level];
    }
    if (level == 4u) {
        side = 0.0;
    }

    // which way its tip is from over its foot: its patch's way, its own, and the wind's
    let wind_speed = view.wind.x;
    let wind_way = view.wind.yz;
    let gust = 0.5 + 0.5 * sin(6.2831853 * (dot(foot.xy, wind_way) - wind_speed * view.water.x) / GUST_LENGTH + 6.2831853 * unit(patch_seed));
    var lean = vec2<f32>(cos(patch_turn), sin(patch_turn)) * PATCH_LEAN * unit(plant_hash(patch_seed + 1u))
        + (vec2<f32>(unit(third), unit(fourth)) - 0.5) * 2.0 * OWN_LEAN
        + wind_way * min(wind_speed / WIND_FOR_FULL_LEAN, 1.0) * MOST_WIND_LEAN * (0.4 + 0.6 * gust);
    if (flower) {
        lean = lean * 0.5;
    }
    // it turns its width to the camera, as a tuft, which is round, does
    let right = normalize(vec3<f32>(view.row_x.xy, 0.0) + vec3<f32>(0.00001, 0.0, 0.0));
    let place = foot
        + vec3<f32>(lean * along * along * height, height * along * (1.0 - 0.2 * dot(lean, lean) * along))
        + right * side * across * 0.5;

    fragment.clip = project(place);
    fragment.uv = vec2<f32>(PICTURE_MIN) + PICTURE_SPAN * metres / CHUNK_SIDE;
    fragment.shape = vec3<f32>(along, height, 1.0 / scale);
    fragment.head = vec4<f32>(head_colour(unit(fourth)), select(0.0, 1.0, flower));
    var colours = ROW_COLOURS;
    let shade = (unit(third) - 0.5) * 2.0 * OWN_SHADE + (unit(plant_hash(patch_seed + 2u)) - 0.5) * 2.0 * OWN_SHADE;
    fragment.own = colours[row] * (1.0 + shade);
    return fragment;
}

@fragment
fn tuft_main(fragment: TuftFragment) -> @location(0) vec4<f32> {
    let texel = textureSample(picture, picture_sampler, fragment.uv);
    if (texel.a <= 0.0) {
        discard;
    }
    let drawing = texel.rgb / texel.a;
    let along = fragment.shape.x;
    var colour = fragment.own;
    if (along < FOOT_UNTIL) {
        colour = colour * FOOT_TONE;
    } else if (along > TIP_FROM) {
        colour = mix(colour, view.sun.rgb, TIP_LIGHT * view.sun.w);
    }
    if (fragment.head.w > 0.5 && along > HEAD_FROM) {
        colour = fragment.head.rgb;
    }
    // what is too small to see is the drawing's own colour, which is the field's average
    return vec4<f32>(mix(drawing, colour, detail_seen(fragment.shape.y, fragment.shape.z)), 1.0);
}
