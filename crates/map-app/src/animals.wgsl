// The animals: each instance's points are blended from the baked poses of its species (`animals/pose.rs`), turned
// to its heading and put where it stands, and lit by a gain (`UNDERSIDE_GAIN`, `TOP_GAIN`). An animal too small to
// see fades out through the frame's samples (alpha to coverage) with grain, as a model does.

// How light a coat is where its skin faces away from the light and where it faces it. A gain keeps the coat's colour;
// mixing the sun's white in, as the landmarks do, took a tenth of the fox's red, and with a light nearly overhead
// every point that faces up at all had the most of it, so an animal had no round back.
const UNDERSIDE_GAIN: f32 = 0.6;
const TOP_GAIN: f32 = 1.1;

// A row of texels a pose: for each point of the model its place and then its normal, in the animal's own right,
// forward and up.
@group(0) @binding(2) var animal_poses: texture_2d<f32>;

struct AnimalInput {
    @builtin(vertex_index) point: u32,
    @location(0) uv: vec2<f32>,
    // where its feet are
    @location(1) position: vec3<f32>,
    // radians counter-clockwise from east
    @location(2) heading: f32,
    // the two poses it comes from and the two it goes to
    @location(3) keys: vec4<u32>,
    // how far between each two, how far from the first pair to the second, how much of it is drawn
    @location(4) mixing: vec4<f32>,
    // its size, 0.8 to 1.2 over 0 to 1, how light its coat is, 0 to 1, and how far its head and its
    // hindquarters are turned from its body (`view.rs`, `bend_byte`)
    @location(5) look: vec4<f32>,
}

struct AnimalFragment {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // how light the light makes it, its coat's lightness and how much is drawn
    @location(1) tone: vec3<f32>,
}

fn posed(point: u32, key: u32, part: u32) -> vec3<f32> {
    return textureLoad(animal_poses, vec2<u32>(point * 2u + part, key), 0).xyz;
}

fn blended(input: AnimalInput, part: u32) -> vec3<f32> {
    let from_pose = mix(posed(input.point, input.keys.x, part), posed(input.point, input.keys.y, part), input.mixing.x);
    let to_pose = mix(posed(input.point, input.keys.z, part), posed(input.point, input.keys.w, part), input.mixing.y);
    return mix(from_pose, to_pose, input.mixing.z);
}

// A point of the head or the hindquarters turned about the vertical where they join the body, the further out
// the further round: the pose's first texels say how much each point goes (`animals/pose.rs`).
fn bent(local: vec3<f32>, angle: f32, pivot: f32) -> vec3<f32> {
    let from_pivot = local.y - pivot;
    let turn = vec2<f32>(cos(angle), sin(angle));
    return vec3<f32>(
        local.x * turn.x - from_pivot * turn.y,
        pivot + local.x * turn.y + from_pivot * turn.x,
        local.z,
    );
}

// Right, forward and up of the animal turned to `heading`, in the world.
fn turned(local: vec3<f32>, heading: f32) -> vec3<f32> {
    let forward = vec2<f32>(cos(heading), sin(heading));
    let right = vec2<f32>(forward.y, -forward.x);
    return vec3<f32>(right * local.x + forward * local.y, local.z);
}

@vertex
fn vertex_animal(input: AnimalInput) -> AnimalFragment {
    let weight = textureLoad(animal_poses, vec2<u32>(input.point * 2u, 0u), 0).w;
    let pivot = textureLoad(animal_poses, vec2<u32>(input.point * 2u + 1u, 0u), 0).w;
    let bends = (input.look.zw * 255.0 - vec2<f32>(128.0)) * (1.6 / 127.0);
    let angle = select(bends.y * -weight, bends.x * weight, weight > 0.0);
    let place = bent(blended(input, 0u), angle, pivot) * (0.8 + 0.4 * input.look.x);
    let normal = normalize(turned(bent(blended(input, 1u), angle, 0.0), input.heading));
    let facing = dot(normal, view.light.xyz);
    var fragment: AnimalFragment;
    fragment.clip = project(input.position + turned(place, input.heading));
    fragment.uv = input.uv;
    fragment.tone = vec3<f32>(
        mix(UNDERSIDE_GAIN, TOP_GAIN, 0.5 + 0.5 * facing),
        input.look.y,
        input.mixing.w,
    );
    return fragment;
}

@fragment
fn animal_main(fragment: AnimalFragment) -> @location(0) vec4<f32> {
    let painted = textureSample(picture, picture_sampler, fragment.uv).rgb;
    let grain = fract(52.9829189 * fract(dot(floor(fragment.clip.xy), vec2<f32>(0.06711056, 0.00583715))));
    let seen = select(fragment.tone.z + (grain - 0.5) * 0.25, 1.0, fragment.tone.z >= 1.0);
    // coats differ by a few parts in a hundred, lighter or darker
    let coat = painted * (1.0 + (fragment.tone.y - 0.5) * 0.14);
    return vec4<f32>(under_the_weather(coat * fragment.tone.x, fragment.clip), seen);
}

// ---- none of an animal takes the shadows of the animals ----
// The passes shade by the sun whatever is near the height of an animal's feet, which is the ground and the lower half
// of one that lies down (`passes.wgsl`, `fs_animal_shadow`): this takes the pixels of the animals, and of those in the
// air, which are drawn as birds are, out of the mask again, before the trees' and the ground's shadows go in, which do
// fall on them.

// the frame's depth, near / distance, before the plants
@group(2) @binding(0) var frame_depth: texture_depth_multisampled_2d;
// how far a sample may be off the animal's surface and still be of it, in metres, and as far again as that surface falls
// away within the pixel. No more, or the ground over a foot that is a little way into it loses its shadow
const OF_THE_SURFACE: f32 = 0.005;

@vertex
fn vertex_bird(@location(0) position: vec3<f32>) -> @builtin(position) vec4<f32> {
    return project(position);
}

// Any of the pixel's samples, and not the nearest: where a leg is before the flank the nearest is the leg's.
@fragment
fn animal_unshaded(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let away = view.position.w / at.z;
    let within = OF_THE_SURFACE + fwidth(away);
    var shown = false;
    for (var number = 0; number < i32(textureNumSamples(frame_depth)); number = number + 1) {
        let sample_away = view.position.w / max(textureLoad(frame_depth, vec2<i32>(at.xy), number), 1.0e-9);
        shown = shown || abs(sample_away - away) <= within;
    }
    if (!shown) {
        discard;
    }
    return vec4<f32>(0.0);
}

// ---- the shadow of each, in the drawing's own light ----
// With a sun the shadows are the passes' (`passes.wgsl`, `vs_animal_shadow`), as the trees' are. In the drawing's
// own light they are its drawn shadows: the trees' colour and opacity (`trees.rs`, `SHADOW_COLOUR` and
// `SHADOW_OPACITY`), multiplied over the ground, from under the body towards the south-east.
const DRAWN_SHADOW: vec3<f32> = vec3<f32>(0.114, 0.157, 0.078);
const DRAWN_SHADOW_OPACITY: f32 = 0.25;

struct ShadowInput {
    @builtin(vertex_index) corner: u32,
    @location(0) position: vec3<f32>,
    @location(1) heading: f32,
    // half its length and half its width
    @location(2) size: vec2<f32>,
    @location(3) strength: f32,
}

struct ShadowFragment {
    @builtin(position) clip: vec4<f32>,
    @location(0) across: vec2<f32>,
    @location(1) strength: f32,
}

@vertex
fn vertex_animal_shadow(input: ShadowInput) -> ShadowFragment {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0),
    );
    let corner = corners[input.corner];
    // cast a little away from the light, as a tree's is
    let away = -view.light.xy / max(length(view.light.xy), 1.0e-4) * input.size.y * 0.7;
    let place = turned(vec3<f32>(corner.x * input.size.y, corner.y * input.size.x, 0.0), input.heading);

    var fragment: ShadowFragment;
    fragment.clip = project(input.position + place + vec3<f32>(away, 0.05));
    fragment.across = corner;
    fragment.strength = input.strength;
    return fragment;
}

@fragment
fn animal_shadow_main(fragment: ShadowFragment) -> @location(0) vec4<f32> {
    let strength = fragment.strength * (1.0 - smoothstep(0.55, 1.0, length(fragment.across)));
    // what the ground is multiplied by (the pipeline's blend)
    return vec4<f32>(mix(vec3<f32>(1.0), DRAWN_SHADOW, DRAWN_SHADOW_OPACITY * strength), 1.0);
}
