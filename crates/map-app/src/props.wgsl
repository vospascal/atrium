// The timber props (`props/`): a part's corner (`PartVertex`) placed by its instance (`Instance`). Its x
// goes along the instance's `along`, its z along `up` and its y to the left of both, so a bay follows the
// ground's slope while its uprights stay upright. It is lit as a landmark is (`landmarks::lit`) and painted
// by the models' fragment shader (`modelled_main`).

struct PropCorner {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) normal: vec3<f32>,
    // how thick the part's thin members are, in metres; 0 for what never fades
    @location(3) thickness: f32,
    // the instance: where the part's zero is, and how many times as wide it is
    @location(4) origin_side: vec4<f32>,
    // where one unit of its x goes, and its tone
    @location(5) along_tone: vec4<f32>,
    @location(6) up: vec3<f32>,
}

@vertex
fn vertex_prop(corner: PropCorner) -> Fragment {
    let origin = corner.origin_side.xyz;
    let wide = corner.origin_side.w;
    let along = corner.along_tone.xyz;
    let side = normalize(cross(corner.up, along));
    let world = origin + along * corner.position.x + side * (corner.position.y * wide) + corner.up * corner.position.z;
    // a normal under a stretch is stretched by its inverse
    let normal = normalize(along * (corner.normal.x / dot(along, along))
        + side * (corner.normal.y / wide)
        + corner.up * (corner.normal.z / dot(corner.up, corner.up)));
    // the trees' tones, as a landmark's sides have them: whiter towards the drawing's light
    let share = smoothstep(0.0, 1.0, dot(normal, PROP_LIGHT) / length(PROP_LIGHT.xy) + 0.5);
    // too small to see is gone, the whole instance at once: by the pixel's size where it stands
    let depth = max(dot(origin - view.position.xyz, view.row_depth.xyz), view.position.w);
    var seen = 1.0;
    if (corner.thickness > 0.0) {
        seen = detail_seen(corner.thickness, depth / view.plants.x);
    }
    var fragment: Fragment;
    fragment.clip = project(world);
    if (seen <= 0.0) {
        fragment.clip = vec4<f32>(0.0);
    }
    fragment.uv = corner.uv;
    fragment.colour = vec4<f32>(mix(PROP_KEEPS, 1.0, share) * corner.along_tone.w, PROP_WHITE * share, 0.0, seen);
    return fragment;
}
