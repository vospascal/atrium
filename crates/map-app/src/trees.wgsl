// The trees (`trees.rs` has the rule and the numbers; the instance carries every proportion of a tree, which
// are the generator's). Read with the map's shared file (`shader.wgsl`) in front of it, as every shader of the
// list is, so the bench reloads it on a save.

// Trees. A crown is an ellipsoid of the tree's radius along the ground and its half-height up and down, its
// middle `crown_middle` above the foot: seen near its clumps of leaves, further one quad turned to the camera
// (`vertex_far_crown`). A trunk is the unit cylinder scaled to its radius and height. Every proportion is the
// generator's and arrives in the instance.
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
    // how it grows: 0 a crown, 1 a pine, 2 an apple tree, 3 a birch, 4 an alder, 5 on a species of the
    // reference sheets, 5 plus its number (`SPECIES`)
    @location(7) growth: f32,
}

struct TreeFragment {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) colour: vec4<f32>,
}

// ---- the wind in a tree ----
// A tree sways about the foot of its trunk (`tree_sway` in `wind.wgsl`, which its shadow takes too). Its leaves and twigs move from a light breeze, the tree itself hardly below a fresh
// wind and wholly in a near gale (the Beaufort scale's land descriptions). How far is by eye: `TREE_REACH` of its
// height at the most, a small tree more of its own than a large one. Its limbs move too, each after the next, the
// more the further out from the trunk: at most `LIMB_REACH` of the crown's radius, `LIMB_RATE` times a second.
const LIMB_REACH: f32 = 0.11;
const LIMB_RATE: f32 = 0.85;
// a leaf's flutter, at most this many metres and this many times a second
const FLUTTER: f32 = 0.06;
// and in a strong wind, its twig with it
const FLUTTER_STRONG: f32 = 0.14;
const FLUTTER_RATE: f32 = 2.7;
// a willow's hanging strands swing as pendulums, this many times a second, their ends at most this share of their
// length
const STRAND_SWING: f32 = 0.55;
const STRAND_REACH: f32 = 0.4;

// the tree being drawn, set by `set_sway` first thing by each vertex shader: how far its top has gone (east,
// north), its foot's height and one over its own; how the bend grows up it; the wind at it and its own number
var<private> sway: vec4<f32> = vec4<f32>(0.0);
var<private> sway_curve: f32 = 2.0;
var<private> sway_wind: f32 = 0.0;
var<private> sway_own: f32 = 0.0;
// the trunk's foot on the ground's plane, one over the crown's radius, and how far a limb goes
var<private> limbs: vec4<f32> = vec4<f32>(0.0);

fn set_sway(tree: TreeInstance) {
    if (view.wind.x <= 0.0) {
        return;
    }
    let foot = tree.foot_radius.xyz;
    let height = max(tree.shape.x + tree.shape.y, 0.5);
    let bend = tree_bend(tree.growth);
    let top = tree_sway(view.wind, view.carried.shift, view.water.x, foot.xy, height, bend.x,
        shower_outflow(foot.xy, view.shower));
    sway_wind = top.speed;
    sway_own = top.own;
    sway = vec4<f32>(top.offset, foot.z, 1.0 / height);
    sway_curve = bend.y;
    let radius = max(tree.foot_radius.w, 0.5);
    limbs = vec4<f32>(foot.xy, 1.0 / radius, radius * LIMB_REACH * bend.x * smoothstep(5.0, 18.0, sway_wind));
}

// where a point of the tree is now
fn swayed(world: vec3<f32>) -> vec3<f32> {
    let up = clamp((world.z - sway.z) * sway.w, 0.0001, 1.1);
    var moved = world + vec3<f32>(sway.xy * pow(up, sway_curve), 0.0);
    if (limbs.w > 0.0) {
        // a smooth field over the crown, so that nothing tears: out from the trunk and up, the phase goes round
        let out = (world.xy - limbs.xy) * limbs.z;
        let reach = limbs.w * min(length(out), 1.2);
        let phase = dot(out, vec2<f32>(1.9, 2.6)) + 2.2 * (world.z - sway.z) * limbs.z;
        let turn = 6.2831853 * (swings(LIMB_RATE, view.water.x) + sway_own) + phase;
        let way = view.wind.yz * sin(turn);
        moved += vec3<f32>(way, 0.6 * sin(1.3 * turn + 1.7 * phase)) * reach;
    }
    return moved;
}

// The shadow the drawing's own light draws under a tree (`trees::ShadowVertex`): it goes as far as the crown's middle
// does, along the ground. In still air it is where it was made, and asks nothing.
struct DrawnShadow {
    @location(0) position: vec3<f32>,
    @location(1) colour: vec4<f32>,
    @location(2) foot: vec2<f32>,
    // the tree's top and its crown's middle over its foot, and how it grows
    @location(3) tree: vec3<f32>,
    // how the ground rises, east and north
    @location(4) rises: vec2<f32>,
}

@vertex
fn vertex_drawn_shadow(corner: DrawnShadow) -> Fragment {
    var world = corner.position;
    if (view.wind.x > 0.0) {
        let height = max(corner.tree.x, 0.5);
        let bend = tree_bend(corner.tree.z);
        let top = tree_sway(view.wind, view.carried.shift, view.water.x, corner.foot, height, bend.x,
            shower_outflow(corner.foot, view.shower));
        let lean = top.offset * pow(clamp(corner.tree.y / height, 0.0001, 1.1), bend.y);
        world += vec3<f32>(lean, dot(lean, corner.rises));
    }
    var fragment: Fragment;
    fragment.clip = project(world);
    fragment.colour = corner.colour;
    return fragment;
}

fn project_tree(world: vec3<f32>) -> vec4<f32> {
    return project(swayed(world));
}

// where a leaf at `place`, `own` of its number, has fluttered to: none where it is too small to see
fn fluttered(place: vec3<f32>, size: f32, own: u32) -> vec3<f32> {
    let footprint = max(dot(place - view.position.xyz, view.row_depth.xyz), 0.01) / view.plants.x;
    let amount = FLUTTER * smoothstep(1.5, 8.0, sway_wind) + (FLUTTER_STRONG - FLUTTER) * smoothstep(9.0, 18.0, sway_wind);
    let far = min(0.3 * size, amount) * detail_seen(size, footprint);
    let turn = 6.2831853 * (swings(FLUTTER_RATE, view.water.x) + part_unit(own));
    return place + vec3<f32>(sin(turn), cos(1.3 * turn), sin(1.7 * turn)) * far;
}

@vertex
fn vertex_trunk(vertex: TreePoint, tree: TreeInstance) -> TreeFragment {
    var fragment: TreeFragment;
    set_sway(tree);
    let world = tree.foot_radius.xyz + vec3<f32>(
        vertex.point.x * tree.shape.z,
        vertex.point.y * tree.shape.z,
        vertex.point.z * (tree.shape.w + tree.sink) - tree.sink,
    );
    fragment.clip = project_tree(world);
    fragment.normal = vec3<f32>(vertex.point.x, vertex.point.y, 0.0);
    fragment.colour = bark_of(tree.trunk);
    return fragment;
}

@fragment
fn tree_flat_main(fragment: TreeFragment) -> @location(0) vec4<f32> {
    return vec4<f32>(leaves_under_the_weather(fragment.colour.rgb, fragment.clip), fragment.colour.a);
}

// A crown's colour as its leaves are drawn, near and far (`trees_shader::LEAF_GRADE`).
fn leaves_of(crown: vec4<f32>) -> vec4<f32> {
    let yellow = vec3<f32>(mix(crown.r, crown.g, LEAF_YELLOW), crown.g, crown.b) * LEAF_GRADE;
    return vec4<f32>(yellow + max(LEAF_MIDDLE - yellow, vec3<f32>(0.0)) * LEAF_EVEN, crown.a);
}

// A trunk's and branch's colour as it is drawn, near and far (`trees_shader::BARK_GRADE`).
fn bark_of(trunk: vec4<f32>) -> vec4<f32> {
    return vec4<f32>(trunk.rgb * BARK_GRADE, trunk.a);
}

// What a leaf's tone is multiplied by for its height in its crown, -1 at the bottom and 1 at the top: each crown
// lighter on top than below, which parts it from the crowns round it (`trees_shader::CROWN_TOP`).
fn crown_height_tone(height: f32) -> f32 {
    return 1.0 + CROWN_TOP * clamp(height, -1.0, 1.0);
}

// ---- a crown seen from further: one quad turned to the camera ----
//
// The ball of a crown is worked out in the quad's pixels and not made of triangles: a crown a few pixels across was
// two balls of 80 triangles (the crown and its line), each triangle under a pixel, and a whole map of them was most
// of what its trees cost. The quad stands at the front of the crown; a pixel of it inside the crown's outline takes
// the ellipsoid's normal there for its three tones (its colour; lightened on the side towards the light; darkened
// on its underside, with hard edges, as the drawing's crowns have) and the depth of the ellipsoid's front there, so
// crowns that overlap in a wood meet as balls do; the ring round it out to the line's width is the line, at the depth
// of the crown's middle, behind its front as the line's larger ball seen from inside is.
struct FarCrown {
    @builtin(position) clip: vec4<f32>,
    // where on the quad, in metres along its right and up from the crown's middle
    @location(0) at: vec2<f32>,
    // the crown's half-widths on the quad along its right and up, and how far it reaches towards the camera
    @location(1) @interpolate(flat) extent: vec3<f32>,
    @location(2) @interpolate(flat) middle: vec3<f32>,
    @location(3) @interpolate(flat) right: vec3<f32>,
    @location(4) @interpolate(flat) up: vec3<f32>,
    @location(5) @interpolate(flat) toward: vec3<f32>,
    // the crown's radius and half-height
    @location(6) @interpolate(flat) axes: vec2<f32>,
    @location(7) @interpolate(flat) crown: vec4<f32>,
    @location(8) @interpolate(flat) outline: vec4<f32>,
}

// how far an ellipsoid of `radius` across and `half_height` up reaches along `direction`
fn crown_reach(direction: vec3<f32>, radius: f32, half_height: f32) -> f32 {
    let across = radius * length(direction.xy);
    let up = half_height * direction.z;
    return sqrt(across * across + up * up);
}

@vertex
fn vertex_far_crown(@builtin(vertex_index) index: u32, tree: TreeInstance) -> FarCrown {
    let corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0),
    );
    let radius = max(tree.foot_radius.w, 0.0001);
    let half_height = max(tree.shape.y, 0.0001);
    set_sway(tree);
    let middle = swayed(tree.foot_radius.xyz + vec3<f32>(0.0, 0.0, tree.shape.x));
    let toward = towards_camera(middle);
    let right = normalize(camera_right() - toward * dot(camera_right(), toward));
    let up = cross(toward, right);
    let extent = vec3<f32>(
        crown_reach(right, radius, half_height),
        crown_reach(up, radius, half_height),
        crown_reach(toward, radius, half_height),
    );
    let line = view.tones.w;
    let at = corners[index] * (extent.xy + vec2<f32>(line));
    var crown: FarCrown;
    crown.clip = project(middle + right * at.x + up * at.y + toward * extent.z);
    crown.at = at;
    crown.extent = extent;
    crown.middle = middle;
    crown.right = right;
    crown.up = up;
    crown.toward = toward;
    crown.axes = vec2<f32>(radius, half_height);
    crown.crown = leaves_of(tree.crown) * vec4<f32>(vec3<f32>(FAR_KEEPS), 1.0);
    crown.outline = leaves_of(tree.outline);
    return crown;
}

struct FarCrownOut {
    @location(0) colour: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

// the depth buffer's value at a point of the world: the near distance over its depth (`renderer.rs`)
fn depth_of(world: vec3<f32>) -> f32 {
    let clip = project(world);
    return clip.z / clip.w;
}

@fragment
fn far_crown_main(crown: FarCrown) -> FarCrownOut {
    let line = view.tones.w;
    // how far out the pixel is, 1 at the line's outer edge; its edge is as many of a pixel's samples as it covers
    let out = length(crown.at / (crown.extent.xy + vec2<f32>(line)));
    let edge = clamp((1.0 - out) / max(fwidth(out), 0.0001) + 0.5, 0.0, 1.0);
    if (edge <= 0.0) {
        discard;
    }
    // the crown inside, the line round it, mixed across their edge by how much of the pixel is on either side
    let inside = crown.at / crown.extent.xy;
    let fall = dot(inside, inside);
    let in_crown = clamp((1.0 - sqrt(fall)) / max(fwidth(sqrt(fall)), 0.0001) + 0.5, 0.0, 1.0);
    let front = sqrt(max(1.0 - fall, 0.0)) * crown.extent.z;
    let offset = crown.right * crown.at.x + crown.up * crown.at.y + crown.toward * front;
    let squared = vec3<f32>(crown.axes.x * crown.axes.x, crown.axes.x * crown.axes.x, crown.axes.y * crown.axes.y);
    let normal = normalize(offset / squared);
    var colour = crown.crown.rgb;
    if (dot(normal, view.light.xyz) > view.light.w) {
        colour = mix(colour, WARM * view.sun.rgb, LIGHT_MIX * view.sun.w);
    } else if (normal.z < view.tones.z) {
        colour = colour * SHADE;
    }
    colour = colour * crown_height_tone(offset.z / crown.axes.y);
    var result: FarCrownOut;
    result.colour = vec4<f32>(leaves_under_the_weather(mix(crown.outline.rgb, colour, in_crown), crown.clip), edge);
    // the line lies behind the crown's front, at its middle
    result.depth = depth_of(crown.middle + select(offset - crown.toward * front, offset, fall < 1.0));
    return result;
}

// ---- a crown seen near: clumps of leaves on a branching trunk ----
//
// As the trees of the sketches are (`docs/sketches/campsite-sheep-tile.png`, `bos-heide-map.png`): a crooked trunk
// that forks under the crown, a branch to each of a few clumps, and each clump a ball of small leaf rosettes, so the
// crown has gaps the branches show through and a lit top. Every part is a quad turned to the camera, made here from
// the tree's instance and its number, with no vertices of its own:
//   first the wood: the trunk in two pieces and a branch to each clump, strips that taper;
//   then a dark disc inside each clump, which hides the rosettes behind it (the Airborn trees' blob);
//   then the rosettes, spread over each clump's ball (a spiral of the golden angle).
// A rosette takes, for its light, the normal of its clump's ball where it is and of the crown's, one of three tones
// with hard edges for the whole rosette (pale and light, the crown's colour, a darker shade), its petals' rim darker.
// The numbers are `trees_shader.rs`'s, all by eye.

struct PartFragment {
    @builtin(position) clip: vec4<f32>,
    // where on the quad: -1 to 1 across and up (a rosette's turned by its own angle)
    @location(0) at: vec2<f32>,
    // a rosette: the normal of its clump's ball and of the crown's where it is; the wood: the way across the strip.
    // The same at every corner of a quad but for a trunk's piece, where it turns with the curve along the piece
    @location(1) normal: vec3<f32>,
    // which part: 0 a rosette, 1 a dark inside, 2 wood, 3 a hanging strand, 4 an apple; and a leaf's own shade, or
    // how dark an inside is
    @location(2) @interpolate(flat) part: vec4<f32>,
    @location(3) @interpolate(flat) colour: vec4<f32>,
    // a trunk's piece, which is wider at one end than the other: its width where this is, and `at.x` times it,
    // so that across it is the one over the other, straight across the whole piece and not bent where its two
    // triangles meet; 0 for every other part
    @location(4) wide: f32,
}

// The camera's right and up in the world, from the projection's rows.
fn camera_right() -> vec3<f32> {
    return normalize(view.row_x.xyz);
}

fn camera_up() -> vec3<f32> {
    let forward = normalize(view.row_depth.xyz);
    return normalize(view.row_y.xyz - forward * dot(view.row_y.xyz, forward));
}

fn towards_camera(point: vec3<f32>) -> vec3<f32> {
    return normalize(view.position.xyz - point);
}

struct Clump {
    middle: vec3<f32>,
    radius: f32,
}

// Clump `index` of a crown round `middle`, `radius` across and `half_height` up and down: one on top, the others in
// a ring round it, a little up or down each, so that together they fill the crown's ball with gaps between.
fn clump_of(index: u32, seed: u32, middle: vec3<f32>, radius: f32, half_height: f32) -> Clump {
    var clump: Clump;
    let own = part_hash(seed + index * 40503u);
    if (index == 0u) {
        let angle = part_unit(own) * 6.2831853;
        clump.middle = middle + vec3<f32>(cos(angle) * 0.1 * radius, sin(angle) * 0.1 * radius, TOP_CLUMP_UP * half_height);
        clump.radius = TOP_CLUMP * radius;
        return clump;
    }
    let ring = f32(CLUMPS - 1u);
    let angle = (f32(index) + 0.35 * part_unit(own)) / ring * 6.2831853 + part_unit(seed) * 6.2831853;
    let out = RING_OUT * radius * (0.9 + 0.2 * part_unit(part_hash(own)));
    let up = half_height * (RING_UP_LEAST + (RING_UP_MOST - RING_UP_LEAST) * part_unit(part_hash(own + 1u)));
    clump.middle = middle + vec3<f32>(cos(angle) * out, sin(angle) * out, up);
    clump.radius = RING_CLUMP * radius * (0.85 + 0.3 * part_unit(part_hash(own + 2u)));
    return clump;
}

// A strip from `start` to `to`, `wide_from` and `wide_to` across, turned to the camera: the point of `corner`
// (-1 to 1 across, 0 to 1 along).
fn strip_point(start: vec3<f32>, to: vec3<f32>, wide_from: f32, wide_to: f32, corner: vec2<f32>) -> vec3<f32> {
    let along = to - start;
    var side = cross(along, towards_camera(start));
    if (dot(side, side) < 1.0e-8) {
        side = camera_right();
    }
    side = normalize(side);
    return mix(start, to, corner.y) + side * corner.x * 0.5 * mix(wide_from, wide_to, corner.y);
}

// Piece `piece` of a trunk of `TRUNK_PIECES`, as the sketches draw a trunk: one smooth curve from `start` through
// `bend` (at its middle) to `end`, in short pieces so its bend shows no corner, shorter near the foot, its width
// going from `wide_from` to `wide_to` and flaring out to its foot (`TRUNK_FLARE`). A piece's corners are where
// the curve is at its ends, out sideways from the way the curve goes there, so two pieces share their corners
// and the trunk's edges, its shading and its bark's lines run on across them. Its `bark`: 0 furrowed, with long
// lines; 1 smooth; 2 marked across, as a birch's, for which a piece says its length.
fn trunk_piece(piece: u32, corner: vec2<f32>, start: vec3<f32>, bend: vec3<f32>, end: vec3<f32>, wide_from: f32, wide_to: f32, colour: vec4<f32>, bark: f32) -> PartFragment {
    var fragment: PartFragment;
    let control = 2.0 * bend - 0.5 * (start + end);
    let low = pow(f32(piece) / f32(TRUNK_PIECES), 1.4);
    let high = pow(f32(piece + 1u) / f32(TRUNK_PIECES), 1.4);
    let at = select(low, high, corner.y > 0.0);
    let point = mix(mix(start, control, at), mix(control, end, at), at);
    let wide = mix(wide_from, wide_to, at) * (1.0 + TRUNK_FLARE * pow(1.0 - at, 4.0));
    let side = trunk_side(start, control, end, at, point);
    fragment.clip = project_tree(point + side * corner.x * 0.5 * wide);
    fragment.at = vec2<f32>(corner.x * wide, corner.y);
    fragment.wide = wide;
    fragment.normal = side;
    let point_low = mix(mix(start, control, low), mix(control, end, low), low);
    let point_high = mix(mix(start, control, high), mix(control, end, high), high);
    fragment.part = vec4<f32>(2.0, select(0.0, length(point_high - point_low), bark > 1.5), bark, 0.0);
    fragment.colour = colour;
    return fragment;
}

// Sideways, as seen, from the way a trunk's curve goes at `at` (its derivative there), at its `point`.
fn trunk_side(start: vec3<f32>, control: vec3<f32>, end: vec3<f32>, at: f32, point: vec3<f32>) -> vec3<f32> {
    let way = mix(control - start, end - control, at);
    var side = cross(way, towards_camera(point));
    if (dot(side, side) < 1.0e-8) {
        side = camera_right();
    }
    return normalize(side);
}

// Strand `number` of a clump's `strands` of hanging leaves (a weeping tree's), in two pieces: over the clump's dome
// from a point on it, down the dome's curve, and from there hanging down, out a little, narrowing to its end.
// `turn` turns the clump's strands round it; the crown's middle and size light it as the whole crown.
fn strand_part(clump: Clump, number: u32, strands: u32, turn: f32, own: u32, hanging: bool, middle: vec3<f32>, crown_size: vec2<f32>, corner: vec2<f32>, colour: vec4<f32>) -> PartFragment {
    var fragment: PartFragment;
    let radius = crown_size.x;
    let half_height = crown_size.y;
    let along = vec2<f32>(corner.x, 0.5 + 0.5 * corner.y);
    fragment.at = corner;
    // where it starts: from the top of the dome down to `STRANDS_LOWEST`, as a share of up to level
    let rise = 1.5707963 * (1.0 - (1.0 - STRANDS_LOWEST) * (f32(number) + 0.5) / f32(strands));
    let angle = f32(number) * 2.39996323 + part_unit(own) * 0.6 + turn;
    let out = vec2<f32>(cos(angle), sin(angle));
    let on_dome = clump.radius * mix(0.9, 1.0, part_unit(part_hash(own)));
    let way = vec3<f32>(out * cos(rise), sin(rise));
    let start = clump.middle + way * on_dome;
    fragment.colour = vec4<f32>(colour.rgb * crown_height_tone((start.z - middle.z) / max(half_height, 0.0001)), colour.a);
    // where it leaves the dome: `STRAND_ARC` radians further down its curve, no lower than level
    let bend_rise = max(rise - STRAND_ARC, 0.0);
    let bend = clump.middle + vec3<f32>(out * cos(bend_rise), sin(bend_rise)) * on_dome;
    let hang = STRAND_LONG * clump.radius * (0.7 + 0.6 * part_unit(part_hash(own + 1u)));
    // the wind carries the hanging end downwind, and it swings there as a pendulum
    let swing = sin(6.2831853 * (fract(STRAND_SWING * view.water.x) + sway_own + 0.3 * part_unit(part_hash(own + 4u))));
    let carried = view.wind.yz * hang * STRAND_REACH * smoothstep(1.5, 14.0, sway_wind) * (0.65 + 0.35 * swing);
    let end = bend + vec3<f32>(out * STRAND_OUT * clump.radius + carried, -hang);
    let wide = STRAND_WIDE * clump.radius * (0.8 + 0.4 * part_unit(part_hash(own + 2u)));
    let in_crown = start - middle;
    let crown_normal = normalize(vec3<f32>(in_crown.x / radius, in_crown.y / radius, in_crown.z / max(half_height, 0.0001)));
    let shade = (part_unit(part_hash(own + 3u)) - 0.5) * 2.0 * LEAF_SHADE;
    if (hanging) {
        // the light at its top is where it leaves the dome; down it, it turns down (`parts_main`)
        fragment.clip = project_tree(strip_point(bend, end, wide, wide * 0.55, along));
        fragment.normal = normalize(vec3<f32>(out * cos(bend_rise), sin(bend_rise)) + CROWN_LIGHT * crown_normal);
        fragment.part = vec4<f32>(3.0, shade, 1.0, 0.0);
    } else {
        // over the dome: a rounded top, as wide as the strand, lit by the dome where it starts
        fragment.clip = project_tree(strip_point(start, bend + (bend - start) * 0.1, wide, wide, along));
        fragment.normal = normalize(way + CROWN_LIGHT * crown_normal);
        fragment.part = vec4<f32>(3.0, shade, 0.0, 0.0);
    }
    return fragment;
}

// A pine (`Growth::Pine`), as the sketches' heath pines are ("Stuifzand", "Heide"): a tall bare trunk, leaning
// and bending back, which forks high up into a few branches spreading out, each ending in a flat pad of needles
// drawn as a crown's clumps are, a dark inside and rosettes in three tones, the pad flatter than it is wide. Its
// quads: the trunk in two pieces, a branch to each pad, the inside of each pad, and the pads' rosettes.
struct Pine {
    foot: vec3<f32>,
    radius: f32,
    top: f32,
    fork: vec3<f32>,
    knee: vec3<f32>,
}

fn pine_of(tree: TreeInstance, seed: u32) -> Pine {
    var pine: Pine;
    pine.foot = tree.foot_radius.xyz;
    pine.radius = tree.foot_radius.w;
    pine.top = tree.shape.x + tree.shape.y;
    let lean_angle = part_unit(part_hash(seed + 5u)) * 6.2831853;
    let lean = vec3<f32>(cos(lean_angle), sin(lean_angle), 0.0);
    pine.fork = pine.foot + vec3<f32>(0.0, 0.0, PINE_FORK_AT * pine.top) + lean * PINE_LEAN * pine.radius;
    pine.knee = mix(pine.foot, pine.fork, 0.5) - lean * TRUNK_BEND * pine.radius;
    return pine;
}

// Pad `index` of a pine: one on top over the fork, the others round it, out and lower, each a little up or down.
fn pine_pad(index: u32, seed: u32, pine: Pine) -> Clump {
    var pad: Clump;
    let own = part_hash(seed + index * 40503u + 23u);
    if (index == 0u) {
        pad.middle = vec3<f32>(pine.fork.xy, pine.foot.z + PINE_TOP_PAD_AT * pine.top);
        pad.radius = PINE_TOP_PAD * pine.radius;
        return pad;
    }
    let ring = f32(PINE_PADS - 1u);
    let angle = (f32(index) + 0.4 * part_unit(own)) / ring * 6.2831853 + part_unit(seed) * 6.2831853;
    let out = PINE_PAD_OUT * pine.radius * (0.85 + 0.3 * part_unit(part_hash(own)));
    let up = pine.top * mix(PINE_PAD_LOWEST, PINE_PAD_HIGHEST, part_unit(part_hash(own + 1u)));
    pad.middle = vec3<f32>(pine.fork.xy + vec2<f32>(cos(angle), sin(angle)) * out, pine.foot.z + up);
    pad.radius = PINE_PAD * pine.radius * (0.85 + 0.3 * part_unit(part_hash(own + 2u)));
    return pad;
}

fn pine_part(quad: u32, corner: vec2<f32>, tree: TreeInstance, seed: u32) -> PartFragment {
    var fragment: PartFragment;
    let pine = pine_of(tree, seed);
    let width = 2.0 * tree.shape.z * PINE_TRUNK;
    let along = vec2<f32>(corner.x, 0.5 + 0.5 * corner.y);
    fragment.at = corner;
    fragment.colour = tree.trunk;
    fragment.part = vec4<f32>(2.0, 0.0, 0.0, 0.0);
    let wood = TRUNK_PIECES + PINE_PADS;
    if (quad < TRUNK_PIECES) {
        return trunk_piece(quad, corner, pine.foot - vec3<f32>(0.0, 0.0, tree.sink), pine.knee, pine.fork, width * 1.1, width * 0.75, tree.trunk, 0.0);
    }
    if (quad < wood) {
        // a branch to each pad, ending inside it
        let pad = pine_pad(quad - TRUNK_PIECES, seed, pine);
        let start = pine.fork;
        let to = mix(pine.fork, pad.middle, 0.92);
        let wide_from = width * BRANCH_WIDTH;
        let wide_to = width * BRANCH_WIDTH * 0.45;
        fragment.clip = project_tree(strip_point(start, to, wide_from, wide_to, along));
        fragment.normal = normalize(cross(to - start, towards_camera(start)) + vec3<f32>(1.0e-6, 0.0, 0.0));
        return fragment;
    }
    fragment.colour = tree.crown;
    if (quad < wood + PINE_PADS) {
        // the dark inside of a pad, as flat as the pad
        let pad = pine_pad(quad - wood, seed, pine);
        let centre = pad.middle - towards_camera(pad.middle) * INSIDE_BACK * pad.radius;
        fragment.clip = project_tree(centre + (camera_right() * corner.x + camera_up() * corner.y * PAD_FLAT) * INSIDE * pad.radius);
        fragment.part = vec4<f32>(1.0, DEEP, 0.0, 0.0);
        return fragment;
    }
    let leaf = quad - wood - PINE_PADS;
    if (leaf >= PINE_PADS * leaves) {
        // more quads than a pine has: nothing (a triangle of no size is not drawn)
        fragment.clip = vec4<f32>(0.0, 0.0, 0.0, 1.0);
        return fragment;
    }
    // a rosette on a pad, lit by its pad and by the whole crown of pads
    let pad_index = leaf / leaves;
    let pad = pine_pad(pad_index, seed, pine);
    let crown_middle = vec3<f32>(pine.fork.xy, pine.foot.z + 0.5 * (PINE_PAD_LOWEST + PINE_TOP_PAD_AT) * pine.top);
    let crown_size = vec2<f32>(pine.radius, 0.5 * (PINE_TOP_PAD_AT - PINE_PAD_LOWEST) * pine.top + PAD_FLAT * pad.radius);
    return rosette_part(pad, PAD_FLAT, pad_index, leaf % leaves, part_hash(seed + leaf * 2654435761u + 53u), crown_middle, crown_size, corner, tree.crown);
}

// A birch (`Growth::Birch`), as the sketch's bog birches are ("Hoogveen"): a slim white trunk with dark
// marks, leaning a little and bowed, going up nearly to the top, and along its upper part small clumps of
// leaves on short branches, widest a third of the way up the crown and narrowing to the top, with gaps
// between them; no dark inside, so it is airy. Its quads: the trunk in two pieces, a branch to each clump,
// and the clumps' rosettes.
fn birch_trunk(tree: TreeInstance, seed: u32, up: f32) -> vec3<f32> {
    let lean_angle = part_unit(part_hash(seed + 5u)) * 6.2831853;
    let lean = vec3<f32>(cos(lean_angle), sin(lean_angle), 0.0);
    let top = tree.shape.x + tree.shape.y;
    return tree.foot_radius.xyz + vec3<f32>(0.0, 0.0, up * top)
        + lean * tree.foot_radius.w * (BIRCH_LEAN * up - TRUNK_BEND * sin(3.1415927 * up));
}

// Clump `index` of a birch, from the lowest up: where along the trunk it hangs (a share of the height) and the
// clump itself.
fn birch_clump(index: u32, seed: u32, tree: TreeInstance) -> Clump {
    var clump: Clump;
    let own = part_hash(seed + index * 40503u + 29u);
    let radius = tree.foot_radius.w;
    let top = tree.shape.x + tree.shape.y;
    let along = (f32(index) + 0.3 + 0.4 * part_unit(own)) / f32(BIRCH_CLUMPS);
    let up = mix(BIRCH_CROWN_FROM, BIRCH_CROWN_TO, along);
    // widest a third of the way up and narrowing to the top
    let wide = sin(3.1415927 * pow(along, 0.75));
    let angle = f32(index) * 2.3999632 + part_unit(seed) * 6.2831853;
    let out = BIRCH_OUT * radius * wide * (0.7 + 0.3 * part_unit(part_hash(own)));
    clump.middle = birch_trunk(tree, seed, up) + vec3<f32>(cos(angle), sin(angle), 0.0) * out;
    clump.radius = BIRCH_CLUMP * radius * (0.55 + 0.45 * wide) * (0.85 + 0.3 * part_unit(part_hash(own + 1u)));
    return clump;
}

fn birch_part(quad: u32, corner: vec2<f32>, tree: TreeInstance, seed: u32) -> PartFragment {
    var fragment: PartFragment;
    let radius = tree.foot_radius.w;
    let top = tree.shape.x + tree.shape.y;
    let width = 2.0 * tree.shape.z * BIRCH_TRUNK;
    let along = vec2<f32>(corner.x, 0.5 + 0.5 * corner.y);
    fragment.at = corner;
    fragment.colour = vec4<f32>(BIRCH_BARK, 1.0);
    let wood = TRUNK_PIECES + BIRCH_CLUMPS;
    if (quad < TRUNK_PIECES) {
        // the trunk, to near the top; its pieces say their lengths, for the bark's marks
        let start = birch_trunk(tree, seed, 0.0) - vec3<f32>(0.0, 0.0, tree.sink);
        return trunk_piece(quad, corner, start, birch_trunk(tree, seed, 0.5 * BIRCH_CROWN_TO), birch_trunk(tree, seed, BIRCH_CROWN_TO), width, width * 0.35, fragment.colour, 2.0);
    }
    if (quad < wood) {
        // a branch to each clump
        let clump = birch_clump(quad - TRUNK_PIECES, seed, tree);
        let up = (clump.middle.z - tree.foot_radius.z) / top;
        let start = birch_trunk(tree, seed, up - BIRCH_BRANCH_DROP);
        let to = mix(start, clump.middle, 0.85);
        fragment.clip = project_tree(strip_point(start, to, width * BRANCH_WIDTH * 0.5, width * BRANCH_WIDTH * 0.25, along));
        fragment.normal = normalize(cross(to - start, towards_camera(start)) + vec3<f32>(1.0e-6, 0.0, 0.0));
        fragment.part = vec4<f32>(2.0, 0.0, 0.0, 0.0);
        return fragment;
    }
    let leaf = quad - wood;
    if (leaf >= BIRCH_CLUMPS * leaves) {
        // more quads than a birch has: nothing (a triangle of no size is not drawn)
        fragment.clip = vec4<f32>(0.0, 0.0, 0.0, 1.0);
        fragment.part = vec4<f32>(0.0);
        return fragment;
    }
    // a rosette on a clump, lit by its clump and by the whole tall crown
    let clump_index = leaf / leaves;
    let clump = birch_clump(clump_index, seed, tree);
    let crown_middle = birch_trunk(tree, seed, 0.5 * (BIRCH_CROWN_FROM + BIRCH_CROWN_TO));
    let crown_size = vec2<f32>(radius, 0.5 * (BIRCH_CROWN_TO - BIRCH_CROWN_FROM) * top);
    return rosette_part(clump, 1.0, clump_index, leaf % leaves, part_hash(seed + leaf * 2654435761u + 67u), crown_middle, crown_size, corner, tree.crown);
}

// An alder (`Growth::Alder`), as the sketch's carr is ("Elzenbroekbos"): a straight trunk standing on roots that
// spread out over the wet ground, which forks under the middle of the tree into a few limbs going up and a
// little out, and along each limb clumps of leaves, widest low in the crown and narrowing to the top, the
// whole crown an upright oval with the wood showing between its clumps. Its quads: the trunk, its roots,
// its limbs, a branch to each clump, and the clumps' rosettes.
struct Alder {
    foot: vec3<f32>,
    radius: f32,
    top: f32,
    fork: vec3<f32>,
}

fn alder_of(tree: TreeInstance, seed: u32) -> Alder {
    var alder: Alder;
    alder.foot = tree.foot_radius.xyz;
    alder.radius = tree.foot_radius.w;
    alder.top = tree.shape.x + tree.shape.y;
    let lean_angle = part_unit(part_hash(seed + 5u)) * 6.2831853;
    alder.fork = alder.foot + vec3<f32>(cos(lean_angle), sin(lean_angle), 0.0) * TRUNK_LEAN * alder.radius
        + vec3<f32>(0.0, 0.0, ALDER_FORK_AT * alder.top);
    return alder;
}

// The top of limb `index`.
fn alder_limb_top(index: u32, seed: u32, alder: Alder) -> vec3<f32> {
    let angle = (f32(index) + 0.3 * part_unit(part_hash(seed + index * 7919u + 31u))) / f32(ALDER_LIMBS) * 6.2831853
        + part_unit(seed) * 6.2831853;
    return vec3<f32>(alder.fork.xy + vec2<f32>(cos(angle), sin(angle)) * ALDER_LIMB_OUT * alder.radius,
        alder.foot.z + ALDER_TOP * alder.top);
}

// Clump `index` of an alder: on limb `index % ALDER_LIMBS`, at its level `index / ALDER_LIMBS` from the
// lowest up; where on the limb its branch leaves it is the clump's `middle` less its way out.
struct AlderClump {
    clump: Clump,
    on_limb: vec3<f32>,
}

fn alder_clump(index: u32, seed: u32, alder: Alder) -> AlderClump {
    var found: AlderClump;
    let own = part_hash(seed + index * 40503u + 37u);
    let limb_top = alder_limb_top(index % ALDER_LIMBS, seed, alder);
    let along = (f32(index / ALDER_LIMBS) + 0.3 + 0.4 * part_unit(own)) / f32(ALDER_LEVELS);
    // widest low in the crown and narrowing to the top
    let wide = sin(3.1415927 * pow(mix(0.25, 1.0, along), 0.8));
    found.on_limb = mix(alder.fork, limb_top, mix(ALDER_CLUMPS_FROM, 1.0, along));
    // out from the limb, round it but more on its own side of the tree, so the clumps of the limbs fill one crown
    let round_angle = part_unit(part_hash(own)) * 6.2831853;
    let own_side = normalize(limb_top.xy - alder.fork.xy + vec2<f32>(1.0e-4, 0.0));
    let out_way = vec3<f32>(normalize(own_side * 0.8 + vec2<f32>(cos(round_angle), sin(round_angle))), 0.0);
    found.clump.middle = found.on_limb + out_way * ALDER_OUT * alder.radius * wide + vec3<f32>(0.0, 0.0, 0.1 * alder.radius);
    found.clump.radius = ALDER_CLUMP * alder.radius * (0.6 + 0.4 * wide) * (0.85 + 0.3 * part_unit(part_hash(own + 2u)));
    return found;
}

fn alder_part(quad: u32, corner: vec2<f32>, tree: TreeInstance, seed: u32) -> PartFragment {
    var fragment: PartFragment;
    let alder = alder_of(tree, seed);
    let width = 2.0 * tree.shape.z * ALDER_TRUNK;
    let along = vec2<f32>(corner.x, 0.5 + 0.5 * corner.y);
    fragment.at = corner;
    fragment.colour = tree.trunk;
    fragment.part = vec4<f32>(2.0, 0.0, 0.0, 0.0);
    let roots = TRUNK_PIECES + ALDER_ROOTS;
    let limbs = roots + ALDER_LIMBS;
    let wood = limbs + ALDER_LIMBS * ALDER_LEVELS;
    if (quad < TRUNK_PIECES) {
        // the trunk to the fork, straight
        let start = alder.foot - vec3<f32>(0.0, 0.0, tree.sink);
        return trunk_piece(quad, corner, start, mix(start, alder.fork, 0.5), alder.fork, width, width * 0.8, tree.trunk, 0.0);
    }
    if (quad < wood) {
        // the wood: its roots, its limbs, and a branch to each clump
        var start = alder.foot;
        var to = alder.fork;
        var wide_from = width;
        var wide_to = width * 0.8;
        if (quad < roots) {
            // a root, from low on the trunk out and down into the ground
            let root = quad - TRUNK_PIECES + 1u;
            let own = part_hash(seed + root * 104729u + 41u);
            let angle = (f32(root) + 0.5 * part_unit(own)) / f32(ALDER_ROOTS) * 6.2831853;
            let out = ALDER_ROOT_OUT * width * (0.7 + 0.6 * part_unit(part_hash(own)));
            start = alder.foot + vec3<f32>(0.0, 0.0, ALDER_ROOT_UP * width);
            to = alder.foot + vec3<f32>(cos(angle) * out, sin(angle) * out, -tree.sink);
            wide_from = width * 0.6;
            wide_to = width * 0.15;
        } else if (quad < limbs) {
            start = alder.fork - (alder.fork - alder.foot) * 0.04;
            to = alder_limb_top(quad - roots, seed, alder);
            wide_from = width * 0.6;
            wide_to = width * 0.15;
        } else if (quad >= limbs) {
            let found = alder_clump(quad - limbs, seed, alder);
            start = found.on_limb;
            to = mix(found.on_limb, found.clump.middle, 0.85);
            wide_from = width * BRANCH_WIDTH * 0.4;
            wide_to = width * BRANCH_WIDTH * 0.2;
        }
        fragment.clip = project_tree(strip_point(start, to, wide_from, wide_to, along));
        fragment.normal = normalize(cross(to - start, towards_camera(start)) + vec3<f32>(1.0e-6, 0.0, 0.0));
        return fragment;
    }
    let leaf = quad - wood;
    if (leaf >= ALDER_LIMBS * ALDER_LEVELS * leaves) {
        // more quads than an alder has: nothing (a triangle of no size is not drawn)
        fragment.clip = vec4<f32>(0.0, 0.0, 0.0, 1.0);
        return fragment;
    }
    // a rosette on a clump, lit by its clump and by the whole oval crown
    let clump_index = leaf / leaves;
    let found = alder_clump(clump_index, seed, alder);
    let crown_middle = vec3<f32>(alder.fork.xy, alder.foot.z + 0.5 * (ALDER_FORK_AT + ALDER_TOP) * alder.top);
    let crown_size = vec2<f32>(alder.radius, 0.5 * (ALDER_TOP - ALDER_FORK_AT) * alder.top);
    return rosette_part(found.clump, 1.0, clump_index, leaf % leaves, part_hash(seed + leaf * 2654435761u + 71u), crown_middle, crown_size, corner, tree.crown);
}

// A tree of Pascal's reference sheets (`Growth::Species`), the general tree drawn from its species' row
// (`tree_species.rs`): a trunk that forks into limbs or goes on to the top as a leader, and clumps of rosettes on
// the crown's outline, from the top down a spiral of the golden angle, each on a branch from its limb or from the
// leader. Its quads: the trunk's pieces, the limbs, a branch to each clump, the inside of each, the rosettes.
struct General {
    foot: vec3<f32>,
    radius: f32,
    top: f32,
    // the trunk: a curve from the foot through `bend` to `end`, the fork or the top of the leader
    bend: vec3<f32>,
    end: vec3<f32>,
    // the crown's bottom, metres above the foot
    bottom: f32,
}

fn general_of(tree: TreeInstance, seed: u32, species: Species) -> General {
    var general: General;
    general.foot = tree.foot_radius.xyz;
    general.radius = tree.foot_radius.w;
    general.top = tree.shape.x + tree.shape.y;
    general.bottom = species.crown_from * general.top;
    let lean_angle = part_unit(part_hash(seed + 5u)) * 6.2831853;
    let lean = vec3<f32>(cos(lean_angle), sin(lean_angle), 0.0);
    let up = select(species.fork_at, 0.97, species.leader > 0.5);
    // a conifer's trunk stands straight
    let crooked = select(1.0, 0.0, species.tiers > 0.5);
    general.end = general.foot + vec3<f32>(0.0, 0.0, up * general.top) + lean * TRUNK_LEAN * general.radius * crooked;
    general.bend = mix(general.foot, general.end, 0.5) - lean * TRUNK_BEND * general.radius * crooked;
    return general;
}

// The trunk's curve at a height `z` above the ground (its height goes up evenly along it).
fn general_axis(general: General, z: f32) -> vec3<f32> {
    let along = clamp((z - general.foot.z) / max(general.end.z - general.foot.z, 0.01), 0.0, 1.0);
    let control = 2.0 * general.bend - 0.5 * (general.foot + general.end);
    return mix(mix(general.foot, control, along), mix(control, general.end, along), along);
}

// How wide the crown is at `along` its height, 0 its bottom and 1 its top, as a share of the radius.
fn general_width(species: Species, along: f32) -> f32 {
    if (along < species.widest) {
        return mix(species.bottom, 1.0, sqrt(along / max(species.widest, 1.0e-4)));
    }
    let above = (along - species.widest) / max(1.0 - species.widest, 1.0e-4);
    return pow(max(1.0 - pow(above, species.top), 0.0), 1.0 / species.top);
}

// The top of limb `index` of a forking trunk, out on its side, at seven tenths of the crown.
fn general_limb_top(index: u32, seed: u32, general: General, species: Species) -> vec3<f32> {
    let angle = (f32(index) + 0.3 * part_unit(part_hash(seed + index * 7919u + 47u))) / species.limbs * 6.2831853
        + part_unit(seed) * 6.2831853;
    let z = general.foot.z + mix(general.bottom, general.top, 0.7);
    return vec3<f32>(general.end.xy + vec2<f32>(cos(angle), sin(angle)) * species.limb_out * general.radius, z);
}

// Clump `index` of the general tree, and where its branch leaves the leader or its limb.
struct GeneralClump {
    clump: Clump,
    // how high to how wide it is: its species', but a tier small near a conifer's top is as high as the space
    // to the next, so the tip is closed
    flatten: f32,
    start: vec3<f32>,
}

fn general_clump(index: u32, seed: u32, general: General, species: Species) -> GeneralClump {
    var found: GeneralClump;
    let own = part_hash(seed + index * 40503u + 43u);
    let along = 1.0 - (f32(index) + 0.5) / species.clumps;
    let width = general_width(species, along);
    var radius = species.clump * general.radius * (0.6 + 0.4 * width) * (0.85 + 0.3 * part_unit(part_hash(own + 2u)));
    found.flatten = species.flatten;
    if (species.tiers > 0.5) {
        // a tier round the leader, as wide as the crown here, and never so small it is lost
        radius = max(width * general.radius * (0.9 + 0.2 * part_unit(part_hash(own + 2u))), species.clump * general.radius * 0.35);
        let between = (general.top - general.bottom) / species.clumps;
        found.flatten = max(species.flatten, 0.6 * between / radius);
    }
    // the lowest clump's leaves come down to the crown's bottom, the highest's up to the top (a clump's rosettes
    // reach out about 1.2 times its radius)
    let z = general.foot.z + mix(general.bottom + 1.2 * found.flatten * radius, general.top - 1.0 * found.flatten * radius, along);
    let angle = f32(index) * 2.3999632 + part_unit(seed) * 6.2831853;
    let way = vec2<f32>(cos(angle), sin(angle));
    var out = max(width * general.radius - 0.5 * radius, 0.0) * (1.0 - species.ragged * part_unit(own));
    if (species.tiers > 0.5) {
        out = species.ragged * general.radius * part_unit(own);
    }
    var axis = general.end.xy;
    if (species.leader > 0.5) {
        axis = general_axis(general, z).xy;
    }
    found.clump.middle = vec3<f32>(axis + way * out, z);
    found.clump.radius = radius;
    if (species.leader > 0.5) {
        // from the leader, a little above it if its branches hang
        found.start = general_axis(general, min(z + species.droop * radius, general.end.z));
    } else {
        // from the limb on its side, as far along it as it is high
        let limbs = u32(species.limbs);
        let turn = fract((angle / 6.2831853) - part_unit(seed) + 1.0);
        let limb = u32(round(turn * species.limbs)) % limbs;
        let limb_top = general_limb_top(limb, seed, general, species);
        let along_limb = clamp((z - general.end.z) / max(limb_top.z - general.end.z, 0.01), 0.1, 1.0);
        found.start = mix(general.end, limb_top, along_limb);
    }
    return found;
}

fn species_part(quad: u32, corner: vec2<f32>, tree: TreeInstance, seed: u32, species: Species) -> PartFragment {
    var fragment: PartFragment;
    let general = general_of(tree, seed, species);
    let width = 2.0 * tree.shape.z * species.trunk;
    var bark = vec4<f32>(tree.trunk.rgb * species.bark.rgb, 1.0);
    if (species.bark.w > 0.5) {
        bark = vec4<f32>(species.bark.rgb, 1.0);
    }
    let along = vec2<f32>(corner.x, 0.5 + 0.5 * corner.y);
    fragment.at = corner;
    fragment.colour = bark;
    // branches are smooth but for furrowed bark, and never marked
    fragment.part = vec4<f32>(2.0, 0.0, select(0.0, 1.0, species.bark_kind > 0.5), 0.0);
    let clumps = u32(species.clumps);
    let limbs = TRUNK_PIECES + MOST_LIMBS;
    let branches = limbs + MOST_CLUMPS;
    let insides = branches + MOST_CLUMPS;
    if (quad < TRUNK_PIECES) {
        let start = general.foot - vec3<f32>(0.0, 0.0, tree.sink);
        let narrow = select(0.75, 0.3, species.leader > 0.5);
        return trunk_piece(quad, corner, start, general.bend, general.end, width, width * narrow, bark, species.bark_kind);
    }
    let nothing = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    if (quad < limbs) {
        // a limb from the fork, out and up
        let limb = quad - TRUNK_PIECES;
        if (species.leader > 0.5 || limb >= u32(species.limbs)) {
            fragment.clip = nothing;
            return fragment;
        }
        let start = general.end - (general.end - general.foot) * 0.04;
        let to = general_limb_top(limb, seed, general, species);
        fragment.clip = project_tree(strip_point(start, to, width * 0.6, width * 0.15, along));
        fragment.normal = normalize(cross(to - start, towards_camera(start)) + vec3<f32>(1.0e-6, 0.0, 0.0));
        return fragment;
    }
    if (quad < branches) {
        // a branch to each clump, ending inside it
        let index = quad - limbs;
        if (index >= clumps) {
            fragment.clip = nothing;
            return fragment;
        }
        let found = general_clump(index, seed, general, species);
        let to = mix(found.start, found.clump.middle, 0.85);
        fragment.clip = project_tree(strip_point(found.start, to, width * BRANCH_WIDTH * 0.4, width * BRANCH_WIDTH * 0.2, along));
        fragment.normal = normalize(cross(to - found.start, towards_camera(found.start)) + vec3<f32>(1.0e-6, 0.0, 0.0));
        return fragment;
    }
    // the leaves: a tint of the drawing's crown colour, or their own (leaves.w 1)
    fragment.colour = vec4<f32>(select(tree.crown.rgb * species.leaves.rgb, species.leaves.rgb, species.leaves.w > 0.5), tree.crown.a);
    if (quad < insides) {
        // the dark inside of a clump, as flat as it, unless the crown is airy
        let index = quad - branches;
        if (index >= clumps || species.inside <= 0.0) {
            fragment.clip = nothing;
            return fragment;
        }
        let found = general_clump(index, seed, general, species);
        let clump = found.clump;
        var centre = clump.middle - towards_camera(clump.middle) * INSIDE_BACK * clump.radius;
        var size = vec2<f32>(1.0, found.flatten) * INSIDE;
        if (species.hangs > 0.5) {
            // narrower and down into its curtain, so it is the dark between the strands and not a ball over them
            centre = centre - vec3<f32>(0.0, 0.0, 0.5 * clump.radius);
            size = vec2<f32>(0.6, 1.1) * INSIDE;
        }
        fragment.clip = project_tree(centre + (camera_right() * corner.x * size.x + camera_up() * corner.y * size.y) * clump.radius);
        fragment.part = vec4<f32>(1.0, species.inside, 0.0, 0.0);
        return fragment;
    }
    let leaf = quad - insides;
    if (species.hangs > 0.5) {
        // hanging leaves: the rosettes' quads shared out among the clumps as strands, two quads each
        let strands = MOST_CLUMPS * leaves / 2u / clumps;
        let strand = leaf / 2u;
        let index = strand / strands;
        if (index >= clumps) {
            fragment.clip = nothing;
            fragment.part = vec4<f32>(0.0);
            return fragment;
        }
        let found = general_clump(index, seed, general, species);
        let crown_middle = general.foot + vec3<f32>(0.0, 0.0, 0.5 * (general.bottom + general.top));
        let crown_size = vec2<f32>(general.radius, 0.5 * (general.top - general.bottom));
        let own = part_hash(seed + strand * 2654435761u + 41u);
        return strand_part(found.clump, strand - index * strands, strands, f32(index) * 1.7, own, (leaf % 2u) == 1u, crown_middle, crown_size, corner, fragment.colour);
    }
    let index = leaf / leaves;
    if (index >= clumps) {
        fragment.clip = nothing;
        fragment.part = vec4<f32>(0.0);
        return fragment;
    }
    // a rosette on a clump, lit by its clump and by the whole crown
    let found = general_clump(index, seed, general, species);
    let clump = found.clump;
    let crown_middle = vec3<f32>(general_axis(general, general.foot.z + 0.5 * (general.bottom + general.top)).xy, general.foot.z + 0.5 * (general.bottom + general.top));
    let crown_size = vec2<f32>(general.radius, 0.5 * (general.top - general.bottom));
    var rosette = rosette_part(clump, found.flatten, index, leaf % leaves, part_hash(seed + leaf * 2654435761u + 73u), crown_middle, crown_size, corner, fragment.colour);
    // leaves of their own colour are lit in their own hue
    rosette.part.w = species.leaves.w;
    return rosette;
}

// how many rosettes a clump has: `LEAVES_PER_CLUMP`, or `FEW_LEAVES_PER_CLUMP` for a tree drawn from its
// vertices after the first `NEAR_VERTICES` (`Steps::leaves`, a tree seen near but small); set first thing by
// `vertex_parts`, and a scalar, not a table, so nothing is copied for it
var<private> leaves: u32 = LEAVES_PER_CLUMP;

// the quads of a crown seen near (`trees_shader::crown_quads`)
fn crown_quads() -> u32 {
    return TRUNK_PIECES + CLUMPS + CLUMPS + CLUMPS * leaves;
}

@vertex
fn vertex_parts(@builtin(vertex_index) index: u32, instance: TreeInstance) -> PartFragment {
    var fragment: PartFragment;
    set_sway(instance);
    var tree = instance;
    tree.crown = leaves_of(instance.crown);
    tree.trunk = bark_of(instance.trunk);
    let few = index >= NEAR_VERTICES;
    leaves = select(LEAVES_PER_CLUMP, FEW_LEAVES_PER_CLUMP, few);
    let vertex = select(index, index - NEAR_VERTICES, few);
    let quad = vertex / 6u;
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0),
    );
    let corner = corners[vertex % 6u];
    let seed = part_hash(bitcast<u32>(tree.foot_radius.x * 7.0) ^ part_hash(bitcast<u32>(tree.foot_radius.y * 13.0)));
    let foot = tree.foot_radius.xyz;
    let radius = tree.foot_radius.w;
    let half_height = tree.shape.y;
    let middle = foot + vec3<f32>(0.0, 0.0, tree.shape.x);
    // an apple tree is a crown on a thicker trunk, with apples on it
    let apple = tree.growth > 1.5 && tree.growth < 2.5;
    let trunk_width = 2.0 * tree.shape.z * select(1.0, APPLE_TRUNK, apple);
    // the trunk leans a little one way and bends back on the way up, and forks under the crown
    let lean_angle = part_unit(part_hash(seed + 5u)) * 6.2831853;
    let lean = vec3<f32>(cos(lean_angle), sin(lean_angle), 0.0);
    let fork = vec3<f32>(middle.xy, max(middle.z - FORK_UNDER * half_height, foot.z + 0.3 * tree.shape.w)) + lean * TRUNK_LEAN * radius;
    let knee = mix(foot, fork, 0.45) - lean * TRUNK_BEND * radius;
    if (tree.growth > 4.5) {
        return species_part(quad, corner, tree, seed, SPECIES[u32(tree.growth - 5.0 + 0.5)]);
    }
    if (tree.growth > 3.5) {
        return alder_part(quad, corner, tree, seed);
    }
    if (tree.growth > 2.5) {
        return birch_part(quad, corner, tree, seed);
    }
    if (tree.growth > 0.5 && !apple) {
        return pine_part(quad, corner, tree, seed);
    }
    fragment.part = vec4<f32>(0.0);
    fragment.colour = tree.crown;

    if (apple && quad >= crown_quads() && quad < crown_quads() + APPLES) {
        // an apple, on one of the ring's clumps, just out from its rosettes and turned to the side of it the
        // camera sees, more of them low in the clump than high, as the sketch's are
        let own = part_hash(seed + quad * 2246822519u + 61u);
        let clump = clump_of(1u + (quad - crown_quads()) % (CLUMPS - 1u), seed, middle, radius, half_height);
        let angle = part_unit(own) * 6.2831853;
        let height = mix(-0.7, 0.5, part_unit(part_hash(own + 1u)));
        let round = sqrt(max(1.0 - height * height, 0.0));
        var way = vec3<f32>(cos(angle) * round, sin(angle) * round, height);
        let facing = towards_camera(clump.middle);
        way = normalize(way + facing * max(0.0, -dot(way, facing)) * 1.6);
        let centre = clump.middle + way * clump.radius * APPLE_OUT;
        fragment.clip = project_tree(centre + (camera_right() * corner.x + camera_up() * corner.y) * APPLE_SIZE * radius);
        fragment.at = corner;
        fragment.normal = way;
        fragment.part = vec4<f32>(4.0, 0.0, 0.0, 0.0);
        fragment.colour = vec4<f32>(APPLE_COLOUR, 1.0);
        return fragment;
    }
    if (quad >= crown_quads()) {
        // more quads than a crown has: nothing (a triangle of no size is not drawn)
        fragment.clip = vec4<f32>(0.0, 0.0, 0.0, 1.0);
        fragment.part = vec4<f32>(0.0);
        fragment.colour = tree.crown;
        return fragment;
    }
    let wood = TRUNK_PIECES + CLUMPS;
    if (quad < TRUNK_PIECES) {
        return trunk_piece(quad, corner, foot - vec3<f32>(0.0, 0.0, tree.sink), knee, fork, trunk_width, trunk_width * 0.7, tree.trunk, 0.0);
    }
    if (quad < wood) {
        // a branch to each clump, ending inside it
        let clump = clump_of(quad - TRUNK_PIECES, seed, middle, radius, half_height);
        let start = fork;
        let to = mix(fork, clump.middle, 0.85);
        let wide_from = trunk_width * BRANCH_WIDTH;
        let wide_to = trunk_width * BRANCH_WIDTH * 0.45;
        let along = vec2<f32>(corner.x, 0.5 + 0.5 * corner.y);
        let place = strip_point(start, to, wide_from, wide_to, along);
        fragment.clip = project_tree(place);
        fragment.at = corner;
        fragment.normal = normalize(cross(to - start, towards_camera(start)) + vec3<f32>(1.0e-6, 0.0, 0.0));
        fragment.part = vec4<f32>(2.0, 0.0, 0.0, 0.0);
        fragment.colour = tree.trunk;
        return fragment;
    }
    let after_wood = quad - wood;
    if (after_wood < CLUMPS) {
        // the inside of a clump: a dark disc a little behind its middle
        let clump = clump_of(after_wood, seed, middle, radius, half_height);
        let centre = clump.middle - towards_camera(clump.middle) * INSIDE_BACK * clump.radius;
        let place = centre + (camera_right() * corner.x + camera_up() * corner.y) * INSIDE * clump.radius;
        fragment.clip = project_tree(place);
        fragment.at = corner;
        fragment.part = vec4<f32>(1.0, DEEP, 0.0, 0.0);
        return fragment;
    }
    // a rosette of leaves on its clump's ball
    let leaf = after_wood - CLUMPS;
    let clump_index = leaf / leaves;
    let clump = clump_of(clump_index, seed, middle, radius, half_height);
    return rosette_part(clump, 1.0, clump_index, leaf % leaves, part_hash(seed + leaf * 2654435761u + 17u), middle, vec2<f32>(radius, half_height), corner, tree.crown);
}

// Rosette `number` of a clump's `leaves`, spread over its ball (a spiral of the golden angle), the ball
// `flatten` as high as it is wide, turned to the camera and by its own angle. Its light is its clump's ball's normal where it is and the whole crown's, an
// ellipsoid round `crown_middle` of `crown_size` (radius, half height).
fn rosette_part(clump: Clump, flatten: f32, clump_index: u32, number: u32, own: u32, crown_middle: vec3<f32>, crown_size: vec2<f32>, corner: vec2<f32>, colour: vec4<f32>) -> PartFragment {
    var fragment: PartFragment;
    let height = 1.0 - 2.0 * (f32(number) + 0.5) / f32(leaves);
    let round = sqrt(max(1.0 - height * height, 0.0));
    let angle = f32(number) * 2.39996323 + part_unit(own) * 0.6 + f32(clump_index) * 1.7;
    let way = vec3<f32>(cos(angle) * round, sin(angle) * round, height);
    let centre = clump.middle + way * vec3<f32>(1.0, 1.0, flatten) * clump.radius * LEAF_OUT * (0.9 + 0.2 * part_unit(part_hash(own)));
    // fewer rosettes are each as much larger as covers the clump as much
    let size = clump.radius * LEAF_SIZE * (0.8 + 0.4 * part_unit(part_hash(own + 1u))) * sqrt(f32(LEAVES_PER_CLUMP) / f32(leaves));
    let place = fluttered(centre, size, own) + (camera_right() * corner.x + camera_up() * corner.y) * size;
    let turn = part_unit(part_hash(own + 2u)) * 6.2831853;
    let spin = mat2x2<f32>(cos(turn), sin(turn), -sin(turn), cos(turn));
    let in_crown = centre - crown_middle;
    let crown_normal = normalize(vec3<f32>(in_crown.x / max(crown_size.x, 0.0001), in_crown.y / max(crown_size.x, 0.0001), in_crown.z / max(crown_size.y, 0.0001)));
    fragment.clip = project_tree(place);
    fragment.at = spin * corner;
    fragment.normal = normalize(way + CROWN_LIGHT * crown_normal);
    fragment.part = vec4<f32>(0.0, (part_unit(part_hash(own + 3u)) - 0.5) * 2.0 * LEAF_SHADE, 0.0, 0.0);
    fragment.colour = vec4<f32>(colour.rgb * crown_height_tone(in_crown.z / max(crown_size.y, 0.0001)), colour.a);
    return fragment;
}

// A rosette of leaves: five petals round a middle, as the sketches' leaves are: how far inside it a point is (over 0
// inside), and where it is in the petal it is most inside of, as a share of that petal's radius.
struct InPetal {
    inside: f32,
    within: vec2<f32>,
}

fn rosette(at: vec2<f32>) -> InPetal {
    var found: InPetal;
    found.inside = PETAL_MIDDLE - length(at);
    found.within = at / PETAL_MIDDLE;
    for (var petal = 0; petal < 5; petal = petal + 1) {
        let angle = f32(petal) * 1.2566371;
        let petal_middle = vec2<f32>(cos(angle), sin(angle)) * PETAL_OUT;
        let inside = PETAL - length(at - petal_middle);
        if (inside > found.inside) {
            found.inside = inside;
            found.within = (at - petal_middle) / PETAL;
        }
    }
    return found;
}

fn coverage_of(inside: f32) -> f32 {
    return clamp(inside / max(fwidth(inside), 0.0001) + 0.5, 0.0, 1.0);
}

// A whole leaf is one tone, by the light where it is (half Lambert): warm and light, its own colour, or a
// shade; its rim a little darker, which parts it from the leaves behind as the sketches' leaves are parted.
// Leaves of their `own` colour, not green, are lit lighter in their own hue (`OWN_LEAF_LIT`): mixed towards the
// pale olive a red leaf turns tan.
fn leaf_tone(colour: vec3<f32>, normal: vec3<f32>, on_rim: bool, own: bool) -> vec3<f32> {
    let lit = 0.5 + 0.5 * dot(normal, view.light.xyz);
    var tone = colour;
    if (lit > LIT_FROM) {
        // (in the twilight there is no beam and a leaf keeps its own colour: `sun::beam`)
        let warmed = select(mix(colour, WARM * view.sun.rgb, LIGHT_MIX), colour * OWN_LEAF_LIT * view.sun.rgb, own);
        tone = mix(colour, warmed, view.sun.w);
    } else if (lit < SHADE_BELOW) {
        tone = colour * SHADE;
    }
    if (on_rim) {
        tone = tone * RIM_SHADE;
    }
    return tone;
}

@fragment
fn parts_main(fragment: PartFragment) -> @location(0) vec4<f32> {
    let colour = part_colour(fragment);
    return vec4<f32>(leaves_under_the_weather(colour.rgb, fragment.clip), colour.a);
}

fn part_colour(fragment: PartFragment) -> vec4<f32> {
    let base = fragment.colour.rgb;
    let part = fragment.part.x;
    // every branch's derivative is taken here, before any branch on the part
    let petal = rosette(fragment.at);
    let petal_coverage = coverage_of(petal.inside);
    let disc_coverage = coverage_of(1.0 - length(fragment.at));
    // a strand's piece over the dome is rounded at its top; its hanging piece narrows faster near its end to
    // a point
    let down = 0.5 + 0.5 * fragment.at.y;
    let over_dome = sqrt(min(down * 6.0, 1.0)) - abs(fragment.at.x);
    let hanging_down = (1.0 - down * down * down) - abs(fragment.at.x);
    let strand = select(over_dome, hanging_down, fragment.part.z > 0.5);
    let strand_coverage = coverage_of(strand);
    // where across a stem, -1 to 1 (see `wide`), and how much of its half-width a pixel is, for its bark's lines
    let across = select(fragment.at.x, fragment.at.x / max(fragment.wide, 1.0e-6), fragment.wide > 0.0);
    let across_per_pixel = max(fwidth(across), 1.0e-4);
    let light = view.light.xyz;
    if (part > 3.5) {
        // an apple: a round of its own colour, in the three tones by where it faces
        if (disc_coverage <= 0.0) {
            discard;
        }
        return vec4<f32>(leaf_tone(base, fragment.normal, false, false), disc_coverage);
    }
    if (part > 2.5) {
        if (strand_coverage <= 0.0) {
            discard;
        }
        // down the hanging piece the light turns from its top's to straight down, so its lower part takes the
        // shade
        let normal = normalize(fragment.normal - vec3<f32>(0.0, 0.0, STRAND_TURN_DOWN * down * fragment.part.z));
        return vec4<f32>(leaf_tone(base * (1.0 + fragment.part.y), normal, strand < STRAND_RIM, false), strand_coverage);
    }
    if (part > 1.5) {
        // wood, a round stem seen from the side: its normal goes from one side across the front to the other,
        // its own colour where that faces the light and a darker one where not
        let forward = -normalize(view.row_depth.xyz);
        let round = normalize(normalize(fragment.normal) * across + forward * sqrt(max(1.0 - across * across, 0.0)));
        // three tones: lit where it faces the light, its own colour across the middle, darker where it faces away
        let facing = dot(round, light);
        var colour = base;
        if (facing > WOOD_LIT_FROM) {
            colour = base * WOOD_LIT;
        }
        if (fragment.part.z < 0.5) {
            // furrowed bark: a few long dark lines along the stem, which follow its curve and taper with it, and fade
            // where a line would be thinner than a pixel
            let cell = across * 0.5 * BARK_LINES;
            let from_line = abs(fract(cell) - 0.5) * 2.0 / BARK_LINES;
            let line = clamp((BARK_LINE_WIDE - from_line) / across_per_pixel + 0.5, 0.0, 1.0) * min(BARK_LINE_WIDE / across_per_pixel, 1.0);
            colour = mix(colour, colour * BARK_LINE_DARK, line);
        }
        if (fragment.part.y > 0.0) {
            // a birch's bark: short dark marks across it, at random heights and of random lengths, from the
            // piece's length in metres
            let metres = (0.5 + 0.5 * fragment.at.y) * fragment.part.y;
            let band = floor(metres / BARK_MARK_EVERY);
            let own = part_hash(bitcast<u32>(i32(band)) * 2654435761u + bitcast<u32>(fragment.part.y * 101.0));
            let middle = part_unit(own) * 1.6 - 0.8;
            let half_long = 0.15 + 0.5 * part_unit(part_hash(own + 1u));
            if (fract(metres / BARK_MARK_EVERY) < BARK_MARK_THICK && abs(across - middle) < half_long) {
                colour = BARK_MARK;
            }
        }
        if (facing < 0.0) {
            colour = colour * WOOD_SHADE;
        }
        return vec4<f32>(colour, 1.0);
    }
    if (part > 0.5) {
        if (disc_coverage <= 0.0) {
            discard;
        }
        return vec4<f32>(base * fragment.part.y, disc_coverage);
    }
    if (petal_coverage <= 0.0) {
        discard;
    }
    return vec4<f32>(leaf_tone(base * (1.0 + fragment.part.y), fragment.normal, (petal.inside < PETAL_RIM), (fragment.part.w > 0.5)), petal_coverage);
}
