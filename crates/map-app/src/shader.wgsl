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
    // ground (`sun::sky_share`), which is what still lights a face turned from the sun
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

// A model painted with its picture (the landmarks, `landmarks/`): the colour says how it is lit, in red
// the share of the picture's colour it keeps and in green how much it is mixed with white.
@fragment
fn modelled_main(fragment: Fragment) -> @location(0) vec4<f32> {
    let painted = textureSample(picture, picture_sampler, fragment.uv).rgb;
    return vec4<f32>(mix(painted * fragment.colour.r, vec3<f32>(1.0), fragment.colour.g), 1.0);
}

// A number from 0 to 1 belonging to a cell and a salt, the same in Rust (`clumps::hash`): the bog's moss and its
// clumps.
fn moss_hash(cell: vec2<i32>, salt: u32) -> f32 {
    var value = bitcast<u32>(cell.x) * 1597334677u ^ bitcast<u32>(cell.y) * 3812015801u ^ salt * 2798796415u;
    value = (value ^ (value >> 16u)) * 2246822519u;
    value = (value ^ (value >> 13u)) * 3266489917u;
    value = value ^ (value >> 16u);
    return f32(value >> 8u) / 16777216.0;
}

// A bog's moss clump's radius towards `angle` (radians from east) as a share of its radius, and its change with the
// angle, for the turns of its outline's three waves and `lobes`: the depth and the waves' weights
// (`clumps::outline`, whose numbers the shaders that draw moss hold as `CLUMP_LOBES`).
fn clump_outline(angle: f32, turns: vec3<f32>, lobes: vec4<f32>) -> vec2<f32> {
    let phase = vec3<f32>(2.0, 3.0, 5.0) * angle + turns;
    let depth = lobes.x;
    let value = (1.0 + depth * dot(lobes.yzw, cos(phase))) / (1.0 + depth);
    let change = -depth * dot(lobes.yzw * vec3<f32>(2.0, 3.0, 5.0), sin(phase)) / (1.0 + depth);
    return vec2<f32>(value, change);
}

// The turns of the outline of the moss clump of a cell of its lattice (`clumps::clump_of`).
fn clump_turns(corner: vec2<i32>) -> vec3<f32> {
    return 6.2831853 * vec3<f32>(moss_hash(corner, 830u), moss_hash(corner, 831u), moss_hash(corner, 832u));
}
