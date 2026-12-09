// Everything is drawn from vertices already in clip space: the CPU turns pixels
// into clip coordinates, because the frame's list of things to draw is made in
// pixels (scene.rs) and needs no uniform to say how big the target is.

struct Vertex {
    @location(0) position: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) colour: vec4<f32>,
}

struct Fragment {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) colour: vec4<f32>,
}

@vertex
fn vertex_main(vertex: Vertex) -> Fragment {
    var fragment: Fragment;
    fragment.clip = vec4<f32>(vertex.position, 0.0, 1.0);
    fragment.uv = vertex.uv;
    fragment.colour = vertex.colour;
    return fragment;
}

@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var picture_sampler: sampler;

@fragment
fn picture_main(fragment: Fragment) -> @location(0) vec4<f32> {
    return textureSample(picture, picture_sampler, fragment.uv);
}

@fragment
fn flat_main(fragment: Fragment) -> @location(0) vec4<f32> {
    return fragment.colour;
}
