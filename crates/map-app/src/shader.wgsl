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

// The ground: the picture is transparent outside the map's outline, and what is
// transparent must not hide what is behind it, so how much of it is there decides
// how many of a pixel's samples it covers (alpha to coverage), and the colour,
// which the picture holds multiplied by its alpha, is given back as it was.
@fragment
fn ground_main(fragment: Fragment) -> @location(0) vec4<f32> {
    let texel = textureSample(picture, picture_sampler, fragment.uv);
    if (texel.a <= 0.0) {
        discard;
    }
    return vec4<f32>(texel.rgb / texel.a, texel.a);
}

@fragment
fn flat_main(fragment: Fragment) -> @location(0) vec4<f32> {
    return fragment.colour;
}

// Trees. Every tree is the same unit ball (its crown) and unit cylinder (its trunk),
// put in the world by its instance: a crown is the ball scaled to the tree's radius
// along the ground and its half-height up and down, with its middle `crown_middle`
// above the foot; a trunk is the cylinder scaled to its radius and height. Every
// proportion is the generator's and arrives in the instance.
struct TreePoint {
    @location(0) point: vec3<f32>,
}

struct TreeInstance {
    // the foot (east, north, up) and the radius of the crown
    @location(1) foot_radius: vec4<f32>,
    // the height of the crown's middle, its half-height, the trunk's radius and height
    @location(2) shape: vec4<f32>,
    // how far the trunk goes down under the foot
    @location(3) sink: f32,
    @location(4) crown: vec4<f32>,
    @location(5) outline: vec4<f32>,
    @location(6) trunk: vec4<f32>,
}

struct TreeFragment {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) colour: vec4<f32>,
}

fn crown_place(point: vec3<f32>, tree: TreeInstance) -> vec3<f32> {
    let radius = tree.foot_radius.w;
    return tree.foot_radius.xyz + vec3<f32>(
        point.x * radius,
        point.y * radius,
        tree.shape.x + point.z * tree.shape.y,
    );
}

// The normal of the ellipsoid at the point of the unit ball that becomes the point.
fn crown_normal(point: vec3<f32>, tree: TreeInstance) -> vec3<f32> {
    let radius = max(tree.foot_radius.w, 0.0001);
    return normalize(vec3<f32>(
        point.x / radius,
        point.y / radius,
        point.z / max(tree.shape.y, 0.0001),
    ));
}

@vertex
fn vertex_crown(vertex: TreePoint, tree: TreeInstance) -> TreeFragment {
    var fragment: TreeFragment;
    fragment.clip = project(crown_place(vertex.point, tree));
    fragment.normal = crown_normal(vertex.point, tree);
    fragment.colour = tree.crown;
    return fragment;
}

// The line round a crown: the same ball pushed out along its normals by the width of
// the line, drawn with its inside showing (the pipeline culls front faces), so that
// only the rim of it is seen round the crown, which hides the rest.
@vertex
fn vertex_outline(vertex: TreePoint, tree: TreeInstance) -> TreeFragment {
    let normal = crown_normal(vertex.point, tree);
    var fragment: TreeFragment;
    fragment.clip = project(crown_place(vertex.point, tree) + normal * view.tones.w);
    fragment.normal = normal;
    fragment.colour = tree.outline;
    return fragment;
}

@vertex
fn vertex_trunk(vertex: TreePoint, tree: TreeInstance) -> TreeFragment {
    var fragment: TreeFragment;
    let world = tree.foot_radius.xyz + vec3<f32>(
        vertex.point.x * tree.shape.z,
        vertex.point.y * tree.shape.z,
        vertex.point.z * (tree.shape.w + tree.sink) - tree.sink,
    );
    fragment.clip = project(world);
    fragment.normal = vec3<f32>(vertex.point.x, vertex.point.y, 0.0);
    fragment.colour = tree.trunk;
    return fragment;
}

// A crown has three flat tones with hard edges, as the drawing's has: its colour; that
// lightened on the side towards the light; and that darkened on its underside.
@fragment
fn crown_main(fragment: TreeFragment) -> @location(0) vec4<f32> {
    let normal = normalize(fragment.normal);
    var colour = fragment.colour.rgb;
    if (dot(normal, view.light.xyz) > view.light.w) {
        colour = mix(colour, view.sun.rgb, view.tones.x);
    } else if (normal.z < view.tones.z) {
        colour = colour * view.tones.y;
    }
    return vec4<f32>(colour, 1.0);
}

@fragment
fn tree_flat_main(fragment: TreeFragment) -> @location(0) vec4<f32> {
    return fragment.colour;
}
