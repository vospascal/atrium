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
    // more of what the ground is: in x whether it is a wood's floor (`WorldGpuVertex::kind`)
    @location(3) kind: vec4<f32>,
    // the ground's rock (`WorldGpuVertex::rock`): its number over 255, whether it is a cliff's foot, and its slope east
    // and north as bytes over 255 (`rock::gradient_byte`)
    @location(4) rock: vec4<f32>,
    // what the shore is: in x how much of it is a strand, in y how much of the sea's bed is mud
    // (`WorldGpuVertex::shore`)
    @location(5) shore: vec4<f32>,
    // what a field or a wild ground is (`WorldGpuVertex::field`): in x whether it is a cut hay meadow, in y how far
    // into a carr it is, in z how far into a reed marsh and in w an orchard's
    @location(6) field: vec4<f32>,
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
    // for what the wind moves on land: its speed in m/s, the way it goes, east and north, and how far its air has
    // gone in metres; nothing while the world stands still (the clock is `water.x`)
    wind: vec4<f32>,
    // what else has gone by with the wind (`wind.wgsl`)
    carried: Carried,
    // the weather (`weather/`): in x the cloud cover, 0 to 1, in y the rain in mm an hour, in z 1 for a walk
    // and in w how wet the land is, 0 to 1
    weather: vec4<f32>,
    // the air near the ground, for fog and dew (`air.wgsl`)
    air: Air,
    // the clouds (`cloud.wgsl`)
    clouds: Clouds,
    // for the small plants (`plants::words`): the pixels to the metre at a depth of one metre, a
    // tuft's width over the least it is drawn at, and the least height in pixels
    plants: vec4<f32>,
    // the colour of the direct light, which what is lit is mixed with where the drawing mixes with
    // white, and in w whether anything is lit: white and 1 for the drawing's own light
    sun: vec4<f32>,
    // for the bare ground's own relief (ripples in sand): in x the sky's share of the light on level
    // ground (`sun::sky_share`), which is what still lights a face turned from the sun; in y, z and w
    // what a colour in the shadow of a thing is multiplied by (`sun::Light::shade`), 1 with no shadows
    ground: vec4<f32>,
    // the showers and the water on the ground (`shower.wgsl`)
    shower: Shower,
}

@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var picture_sampler: sampler;
@group(1) @binding(0) var<uniform> view: View;
// the clouds' noise (`cloud.wgsl`)
@group(1) @binding(7) var cloud_map: texture_2d<f32>;
@group(1) @binding(8) var cloud_sampler: sampler;
// the water on the ground (`wet_ground.rs`, `shower.wgsl`)
@group(1) @binding(9) var wet_map: texture_2d<f32>;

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

// ---- the wind over the land ----
// The gust field and a tree's sway are in `wind.wgsl`, which the pass that casts the trees' shadows reads too.

// (ahead of a shower more than 1: its cold air blows on top of the gust)
fn gust_at(world: vec2<f32>) -> f32 {
    let gust = gust_in(view.wind, view.carried.shift, world);
    if ((view.shower.way.z == 0.0 && view.shower.storm.w == 0.0) || view.wind.x == 0.0) {
        return gust;
    }
    return gust + length(shower_outflow(world, view.shower)) / (view.wind.x * (GUST_PEAK - GUST_LULL));
}

// The wind at `world` now, in m/s: nothing in a calm.
fn wind_at(world: vec2<f32>) -> f32 {
    return blows(view.wind.x, gust_at(world));
}

// A plant that waves swings at its own rate and the swings travel downwind as waves over its stand (honami, Py,
// de Langre and Moulia 2006): from wave to wave is this far for plants `height` metres tall that swing
// `frequency` times a second, one to four heights, longer in a stronger wind. The wind among the tops is about
// `TOPS_WIND` of the wind at 10 m.
const TOPS_WIND: f32 = 0.45;

fn wave_length(height: f32, frequency: f32) -> f32 {
    let reduced = TOPS_WIND * view.wind.x / (frequency * height);
    return height * clamp(1.0 + 0.6 * reduced, 1.0, 4.0);
}

// Where in its swing a plant at `world` is, -1 to 1: one wave after another, their crests bent and uneven.
fn wave_at(world: vec2<f32>, height: f32, frequency: f32, own: f32) -> f32 {
    let way = view.wind.yz;
    let long = wave_length(height, frequency);
    let place = in_the_wind(way, view.carried.shift, world);
    let along = place.x - long * frequency * view.water.x;
    let across = place.y;
    let bent = crop_noise(vec2<f32>(along / (2.3 * long), across / (2.6 * long)) + 13.0);
    // and they come in trains, strong here and hardly there
    let train = crop_noise(vec2<f32>(along / (4.5 * long), across / (3.0 * long)) + 47.0);
    // in a strong wind the trains break into shorter patches, or the crests stand in ranks, and the crests are bent
    // less: their waves are longer there and a bend of the same share makes worms of them
    let broken = smoothstep(10.0, 18.0, view.wind.x);
    return sin(6.2831853 * fract(along / long + (0.55 - 0.25 * broken) * bent + own)) * smoothstep(-0.55 + 0.35 * broken, 0.45 + 0.15 * broken, train);
}

// Ripe wheat (0.85 m, swinging `WHEAT_SWING` times a second: Py and others measured 2.0 to 3.0 Hz on 0.68 m
// wheat, and a taller stem swings slower): how far its ears are bent over, as a share of its height, from none in
// still air and hardly any in a light breeze to `WHEAT_BENT` in a gale (by eye), more at a wave's crest.
const WHEAT_HEIGHT: f32 = 0.85;
const WHEAT_SWING: f32 = 2.2;
const WHEAT_BENT: f32 = 0.7;
const WHEAT_WAVE: f32 = 0.45;

fn wheat_bend(speed: f32, wave: f32) -> f32 {
    return WHEAT_BENT * smoothstep(1.5, 17.0, speed) * (1.0 + WHEAT_WAVE * wave);
}

// What a field of wheat's colour is multiplied by at `world` for how its ears are bent: a bent ear shows its paler
// side, so gusts and waves are seen as bands of light going over the field (by eye). About the field's own colour
// in the mean at any wind, and exactly that in still air. A wave too small to see is left out.
const WHEAT_SHEEN: f32 = 0.45;
// Of that, how much the gusts give by themselves: broad and much of it reads as the shadows of clouds, so most of
// a gust is seen by its waves, which are stronger in it (by eye): `WHEAT_GUST_SHEEN` of bend more in a gust's
// heart, from `GUST_WIND.y` m/s on. In a light breeze less: at the default wind a field seen from far is all but
// even.
const WHEAT_GUST_SHEEN: f32 = 0.36;
const GUST_WIND: vec2<f32> = vec2<f32>(3.0, 9.0);
// A lull is darker by this share of what a gust is lighter.
const LULL_SHADE: f32 = 0.6;

// A gust seen from far: -`LULL_SHADE` in a lull to 1 in its heart, and nothing in a calm.
fn gust_shade(gust: f32) -> f32 {
    let signed = 2.0 * gust - 1.0;
    return max(signed, LULL_SHADE * signed) * mix(0.3, 1.0, smoothstep(GUST_WIND.x, GUST_WIND.y, view.wind.x));
}

fn wheat_light(world: vec2<f32>, footprint: f32) -> vec3<f32> {
    let speed = view.wind.x;
    if (speed <= 0.0) {
        return vec3<f32>(1.0);
    }
    // (asked only where it is seen: it costs as much as the gust does)
    let seen = detail_seen(wave_length(WHEAT_HEIGHT, WHEAT_SWING), footprint);
    var wave = 0.0;
    if (seen > 0.0) {
        wave = seen * wave_at(world, WHEAT_HEIGHT, WHEAT_SWING, 0.0);
    }
    let gust = gust_at(world);
    let here = speed * mix(GUST_LULL, GUST_PEAK, gust);
    let swell = wheat_bend(here, wave * (0.6 + 0.6 * gust)) - wheat_bend(here, 0.0);
    let paler = WHEAT_GUST_SHEEN * gust_shade(gust) + swell;
    return 1.0 + WHEAT_SHEEN * paler * vec3<f32>(0.75, 0.85, 1.0);
}

// What grass and meadow is multiplied by at `world` for the same gusts, far fainter than wheat, so that the wind
// does not stop at a field of wheat's edge (by eye: `GRASS_SHEEN` of bend more in a gust's heart). Not
// in a light wind, where nothing of it is to be seen on short grass: from `GRASS_WIND.x` to `GRASS_WIND.y` m/s on.
const GRASS_SHEEN: f32 = 0.06;
const GRASS_WIND: vec2<f32> = vec2<f32>(4.5, 9.0);

fn grass_light(world: vec2<f32>) -> vec3<f32> {
    let speed = view.wind.x;
    let shown = smoothstep(GRASS_WIND.x, GRASS_WIND.y, speed);
    if (shown <= 0.0) {
        return vec3<f32>(1.0);
    }
    let paler = gust_shade(gust_at(world));
    return 1.0 + GRASS_SHEEN * shown * paler * vec3<f32>(0.75, 0.85, 1.0);
}

// The way across the beds of a bulb field (east, north, of length 1) from the field's direction: so many of
// `directions` steps of a half turn from east, counter-clockwise (the tiles' `Grounds::bed_across`).
fn bed_lie(direction: f32, directions: f32) -> vec2<f32> {
    let angle = direction * 3.14159265358979 / directions;
    return vec2<f32>(cos(angle), sin(angle));
}

// Where `world` is in a bulb field's beds, counted in beds across the field: a whole number at each edge between
// two, and the bed from `n` to `n + 1` has the colour `bed_number` says. `lie` is the way across the beds
// (`bed_lie`) and `width` a bed's width in metres (the tiles' `Beds`): the beds of every field are counted from
// the map's own corner, as the tiles count them where they say which are planted. The shader of the ground and
// of the plants both ask this, so a tulip stands in the bed the ground paints.
fn bed_across(world: vec2<f32>, lie: vec2<f32>, width: f32) -> f32 {
    return dot(world, lie) / width;
}

// How far the sun's light goes into a bed of tulips before half of it is caught by their leaves, in metres. By
// eye, for a bed planted close: the flowers on top are in the sun, the leaves under them in shade.
const BED_LIGHT_HALF_IN: f32 = 0.18;

// How much of the sun reaches a point `depth` metres under the top of a bed of tulips, at `across` in its beds
// (`bed_across`) of `width` metres with paths of `path` between them, lying the way `lie`: a bed is taken as a
// block of leaves as tall as its tulips, as for its shadow on the path, and the light is the less the further
// the sun's ray goes through the block, down from its top or in from its side on the sun's side. 1 in full sun,
// towards 0 deep in a bed under a low sun; the ground's shader and the plants' both ask this.
fn bed_sunlit(across: f32, width: f32, path: f32, lie: vec2<f32>, depth: f32) -> f32 {
    let sun = normalize(view.light.xyz);
    let within = across - floor(across);
    let towards = dot(sun.xy, lie);
    // to the bed's edge on the sun's side, across the beds
    let to_edge = max(select(within, 1.0 - within, towards > 0.0) * width - 0.5 * path, 0.0);
    let through_top = max(depth, 0.0) / max(sun.z, 0.001);
    let through_side = to_edge / max(abs(towards), 0.0001);
    return exp2(-min(through_top, through_side) / BED_LIGHT_HALF_IN);
}

// What a colour in a bed of tulips is multiplied by where `sunlit` (`bed_sunlit`) of the sun reaches it: the shade
// of a thing's shadow (`view.ground`) where less than about a third does, in a hard step, as a tree's shadow is.
fn in_the_bed_shade(sunlit: f32) -> vec3<f32> {
    return mix(view.ground.yzw, vec3<f32>(1.0), smoothstep(0.3, 0.45, sunlit));
}

// Which of `count` colours the bed at `across` (`bed_across`) has: they come again and again across the field.
fn bed_number(across: f32, count: i32) -> i32 {
    let bed = i32(floor(across));
    return ((bed % count) + count) % count;
}

// What the colour of a surface is under the clouds, `clip` its pixel (`@builtin(position)`). Every surface of
// the world asks this once, of the colour it has in the sun.
fn under_the_clouds(colour: vec3<f32>, clip: vec4<f32>) -> vec3<f32> {
    if (view.clouds.field.w == 0.0) {
        return colour;
    }
    // the point the pixel shows: the depth buffer's value is the near distance over its depth
    let way = clip.x * view.clouds.ray_x.xyz + clip.y * view.clouds.ray_y.xyz + view.clouds.ray_base.xyz;
    let world = view.position.xyz + way * (view.position.w / clip.z);
    return colour * cloud_shade(world, view.clouds);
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

// A chunk's ground as the generator drew it, its shade of the slope in the picture already, with nothing painted over it.
// The picture is transparent outside the map's outline: its alpha decides how many of a pixel's samples it covers, and
// the colour, which it holds multiplied by it, is given back as it was.
@fragment
fn drawing_main(fragment: Fragment) -> @location(0) vec4<f32> {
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

// The walls of the rim and the land and sea past it.
@fragment
fn solid_main(fragment: Fragment) -> @location(0) vec4<f32> {
    return vec4<f32>(under_the_weather(fragment.colour.rgb, fragment.clip), fragment.colour.a);
}

// How much of the sun's modelling the land past the map takes: less than all, as the map's own ground is drawn in flat
// tones and only its shadows and hollows are dark. By eye, a down past the map beside one on it.
const FAR_MODELLED: f32 = 0.6;

// How bright a surface is that faces `facing` (east and north, the rest of it up) against level ground, by the sun's
// light and the sky's share of it: the ground's own light is the tint's.
fn far_light(facing: vec2<f32>) -> f32 {
    let normal = vec3<f32>(facing, sqrt(max(1.0 - dot(facing, facing), 0.0)));
    let level = max(view.light.z, 0.12);
    let sunlit = max(dot(normal, view.light.xyz), 0.0) / level;
    let shown = pow(clamp(mix(sunlit, 1.0, view.ground.x), 0.0, 1.5), 1.0 / 2.2);
    return mix(1.0, shown, FAR_MODELLED);
}

struct FarFragment {
    @builtin(position) clip: vec4<f32>,
    @location(0) facing: vec2<f32>,
    @location(1) colour: vec4<f32>,
    @location(2) world: vec2<f32>,
}

@vertex
fn vertex_surroundings(vertex: WorldVertex) -> FarFragment {
    var fragment: FarFragment;
    fragment.clip = project(vertex.position);
    fragment.facing = vertex.uv;
    fragment.colour = vertex.colour;
    fragment.world = vertex.position.xy;
    return fragment;
}

// Grown ground is lighter and darker in patches this many metres across, by up to this share: by eye, the map's own
// pasture and downland at 200 m.
const FAR_PATCH: f32 = 24.0;
const FAR_BROAD: f32 = 130.0;
const FAR_PATCH_TONE: f32 = 0.16;

// The land and the sea past the map (`surroundings/`).
@fragment
fn surroundings_main(fragment: FarFragment) -> @location(0) vec4<f32> {
    let across = max(length(dpdx(fragment.world)), length(dpdy(fragment.world)));
    let patches = (pasture_patches(fragment.world, FAR_PATCH, 1871u) - 0.5) * detail_seen(FAR_PATCH, across)
        + (pasture_patches(fragment.world, FAR_BROAD, 1873u) - 0.5) * detail_seen(FAR_BROAD, across);
    // the paler the drier: straw has more red in it
    let mottle = 1.0 + 2.0 * FAR_PATCH_TONE * patches * fragment.colour.a * vec3<f32>(1.0, 0.75, 0.6);
    let lit = fragment.colour.rgb * mottle * far_light(fragment.facing);
    return vec4<f32>(under_the_weather(lit, fragment.clip), 1.0);
}

// A shadow the drawing's own light draws under a tree, over the ground: there is none where a cloud
// stops the sun (the colour holds its own opacity, so all four fade).
@fragment
fn drawn_shadow_main(fragment: Fragment) -> @location(0) vec4<f32> {
    var shadow = fragment.colour;
    if (view.clouds.field.w != 0.0) {
        let way = fragment.clip.x * view.clouds.ray_x.xyz + fragment.clip.y * view.clouds.ray_y.xyz + view.clouds.ray_base.xyz;
        shadow *= 1.0 - cloud_lost(view.position.xyz + way * (view.position.w / fragment.clip.z), view.clouds);
    }
    return shadow;
}

// A model painted with its picture (the landmarks, `landmarks/`, and the birds, `birds/`): the colour says
// how it is lit, in red the share of the picture's colour it keeps and in green how much it is mixed with
// white, and its alpha how much of the model is seen. A model seen in part (a bird as it comes into sight and
// goes out of it) covers that share of each pixel's samples, the pipeline's alpha to coverage: no order of
// drawing to keep, and what is drawn after it under it shows in the samples it leaves. Four samples are five
// steps, so the share is moved by up to half a step either way from pixel to pixel, by interleaved gradient
// noise (Jimenez, "Next Generation Post Processing in Call of Duty: Advanced Warfare", SIGGRAPH 2014), and the
// steps are a grain; a model all seen is left as it is.
@fragment
fn modelled_main(fragment: Fragment) -> @location(0) vec4<f32> {
    let painted = textureSample(picture, picture_sampler, fragment.uv).rgb;
    let grain = fract(52.9829189 * fract(dot(floor(fragment.clip.xy), vec2<f32>(0.06711056, 0.00583715))));
    let seen = select(fragment.colour.a + (grain - 0.5) * 0.25, 1.0, fragment.colour.a >= 1.0);
    let lit = mix(painted * fragment.colour.r, vec3<f32>(1.0), fragment.colour.g);
    return vec4<f32>(under_the_weather(lit, fragment.clip), seen);
}

// A plain pasture (`Ground::pasture`, the `PASTURE` form of the plants), by eye from the ground of Pascal's
// `docs/sketches/eendenkooi-swans-tile.png`. Its ground and what grows on it ask the same functions, so the worn ground
// is where the grass is short and a drift's tint is under its flowers.
// Broad light and dark, this many metres across, this much either way.
const PASTURE_BROAD: f32 = 15.0;
const PASTURE_BROAD_TONE: f32 = 0.07;
// The whole pasture against the drawing's fill: the sketch's grass is a warmer, quieter olive (161, 157, 88 measured, of
// the drawing's 180, 187, 98); not all the way, or a dike's drawn grass stands out of it.
const PASTURE_TONE: vec3<f32> = vec3<f32>(0.94, 0.89, 0.90);
// Lush ground, deeper green, where most of the tufts stand, and worn ground, trodden and grazed to a dry buff: patches
// this many metres across, and what the pasture's colour is multiplied by there.
const PASTURE_LUSH: f32 = 5.5;
const PASTURE_LUSH_TINT: vec3<f32> = vec3<f32>(0.91, 0.96, 0.90);
const PASTURE_WORN: f32 = 6.5;
const PASTURE_WORN_TINT: vec3<f32> = vec3<f32>(1.07, 1.02, 1.05);
// How much of the patches is left where the tufts (this many metres tall) are too small to see: in full, whole fields of them
// were camouflage from 250 m up.
const PASTURE_PATCHES_AFAR: f32 = 0.35;
const PASTURE_TUFT_SEEN: f32 = 0.45;
// The grain of the sward between the tufts.
const PASTURE_GRAIN: f32 = 0.22;
const PASTURE_GRAIN_TONE: f32 = 0.09;
// Flowers stand in drifts, one at most in each cell of a lattice this many metres across, on this share of the cells;
// how much of the ground takes the flowers' colour in the middle of one, from where the flowers themselves are too small to
// see and where they are seen (a head stands for this many metres): one share for both made smudges under the flowers.
const PASTURE_DRIFT_CELL: f32 = 8.0;
const PASTURE_DRIFT_SHARE: f32 = 0.85;
const PASTURE_DRIFT_BLUSH: f32 = 0.24;
const PASTURE_DRIFT_BLUSH_NEAR: f32 = 0.13;
const PASTURE_BLOOM: f32 = 0.2;

// Chalk downland (the `DOWNLAND` form of the plants), by eye from the grass of the chalk sketches
// (`docs/sketches/dover-langdon-bay-wide.png` and the others): a warm olive, (162, 150, 92) measured, mottled darker and
// deeper where it is rank, buff where it is dry and thin, with mats of thyme and a few drifts of white. Its patches, how
// many metres across, and what the drawing's khaki is multiplied by there.
const DOWNLAND_TONE: vec3<f32> = vec3<f32>(0.95, 0.95, 0.98);
const DOWNLAND_PATCH: f32 = 5.0;
const DOWNLAND_MAT: f32 = 2.6;
const DOWNLAND_RANK_TINT: vec3<f32> = vec3<f32>(0.87, 0.94, 0.88);
const DOWNLAND_DRY_TINT: vec3<f32> = vec3<f32>(1.10, 1.06, 1.10);
// How much of the ground takes a drift's colour in its middle: thyme is a mat on the ground, seen from far.
const DOWNLAND_THYME_BLUSH: f32 = 0.5;
// The share of the grazed sward's blades drawn between its tufts.
const DOWNLAND_SWARD_SHARE: f32 = 0.25;
// The tufts' colour against the khaki, a little greener and darker than the sward.
const DOWNLAND_TUFT_TINT: vec3<f32> = vec3<f32>(0.93, 0.97, 0.86);

// Three noises and no more: the ground asks this at every pixel of a down, and each costs about a third of a
// millisecond of a 2560x1720 frame. The first two say how rank or dry (two octaves, turned, or the patches are squares),
// the third where a mat of thyme lies (high) or white flowers stand (low), bent by the first so its lattice does not
// show.
fn downland_place(world: vec2<f32>) -> PasturePlace {
    let patches = pasture_patches(world, DOWNLAND_PATCH, 1801u);
    let turned = vec2<f32>(0.6 * world.x + 0.8 * world.y, 0.6 * world.y - 0.8 * world.x);
    let flowers = pasture_noise(turned / DOWNLAND_MAT + 3.0 * patches, 1803u);
    let rank = smoothstep(0.52, 0.72, patches);
    let dry = 1.0 - smoothstep(0.28, 0.48, patches);
    let thyme = smoothstep(0.7, 0.86, flowers);
    let white = 1.0 - smoothstep(0.1, 0.22, flowers);
    return PasturePlace(rank, dry, vec2<f32>(thyme + white, select(2.0, 1.0, white > 0.0)));
}

// What the drawing's khaki, `own`, is multiplied by at `world`, which is `place`, where a pixel is `footprint` metres
// across.
fn downland_tint(world: vec2<f32>, place: PasturePlace, own: vec3<f32>, footprint: f32) -> vec3<f32> {
    var tint = DOWNLAND_TONE;
    // gentler where the tufts are too small to see, or whole downs are camouflage from high up
    let patches_seen = detail_seen(DOWNLAND_PATCH, footprint)
        * mix(PASTURE_PATCHES_AFAR, 1.0, detail_seen(PASTURE_TUFT_SEEN, footprint));
    if (patches_seen > 0.0) {
        tint = tint * mix(vec3<f32>(1.0), DOWNLAND_RANK_TINT, place.lush * patches_seen);
        tint = tint * mix(vec3<f32>(1.0), DOWNLAND_DRY_TINT, place.worn * patches_seen);
        let blush = pasture_flower(place.drift.y) / own;
        // white flowers stand apart, so their drift takes far less of the ground than a mat of thyme
        let mat = select(1.0, 0.35, place.drift.y > 0.5 && place.drift.y < 1.5);
        tint = mix(tint, blush, mat * place.drift.x * mix(DOWNLAND_THYME_BLUSH, PASTURE_DRIFT_BLUSH, detail_seen(PASTURE_BLOOM, footprint)) * patches_seen);
    }
    let grain_seen = detail_seen(PASTURE_GRAIN, footprint);
    if (grain_seen > 0.0) {
        tint = tint * (1.0 + (pasture_noise(world / PASTURE_GRAIN, 1851u) - 0.5) * 2.0 * PASTURE_GRAIN_TONE * grain_seen);
    }
    return tint;
}

// A cut hay meadow (`plants::hay_constants`, the `HAY` form of the plants), by eye and measured from "Hay meadow,
// cut" of Pascal's `docs/sketches/field-kinds-v2.png`: its stubble olive (173, 167, 89) and the straw of its
// windrows (204, 179, 96). The windrows run east and west, waving gently, each with its own phase.
const HAY_STUBBLE: vec3<f32> = vec3<f32>(0.68, 0.655, 0.35);
const HAY_STRAW: vec3<f32> = vec3<f32>(0.80, 0.70, 0.385);
// the wave of a windrow, two sines: metres either way and metres from crest to crest
const HAY_WAVE: f32 = 0.18;
const HAY_WAVE_LONG: f32 = 11.0;
const HAY_WIGGLE: f32 = 0.06;
const HAY_WIGGLE_LONG: f32 = 4.3;

// The windrow nearest `world`: in x how many metres north of its middle the point is, in y how fast its middle goes
// north for each metre east, so the straw in it lies along it.
fn hay_windrow(world: vec2<f32>) -> vec2<f32> {
    let row = round(world.y / HAY_SPACING);
    let phase = 6.2831853 * moss_hash(vec2<i32>(i32(row), 0), 1811u);
    let long_way = 6.2831853 / HAY_WAVE_LONG;
    let short_way = 6.2831853 / HAY_WIGGLE_LONG;
    let middle = row * HAY_SPACING + HAY_WAVE * sin(world.x * long_way + phase)
        + HAY_WIGGLE * sin(world.x * short_way + 2.7 * phase);
    let slope = HAY_WAVE * long_way * cos(world.x * long_way + phase)
        + HAY_WIGGLE * short_way * cos(world.x * short_way + 2.7 * phase);
    return vec2<f32>(world.y - middle, slope);
}

// A heath's ground and its grass, by eye from Pascal's `docs/sketches/open-heide-tile.png`: olive, straw and a rusty
// brown running into each other over a few metres, and under the heather's drifts a dark brown-green foot. The ground
// and the tufts on it ask the same functions, so a tuft stands on its own colour.
const HEATH_OLIVE: vec3<f32> = vec3<f32>(0.565, 0.545, 0.320);
const HEATH_STRAW: vec3<f32> = vec3<f32>(0.700, 0.605, 0.390);
const HEATH_RUST: vec3<f32> = vec3<f32>(0.585, 0.430, 0.285);
// The foot of the heather near by, and what a drift is from too far to see its bushes.
const HEATHER_FOOT: vec3<f32> = vec3<f32>(0.445, 0.380, 0.260);
const HEATHER_AFAR: vec3<f32> = vec3<f32>(0.650, 0.475, 0.470);
// How far across the patches of straw and of rust are, how far two waves bend them and how far across those are, and
// how far across the bushes a drift breaks into are, in metres.
const HEATH_PATCH: f32 = 4.5;
const HEATH_BEND: f32 = 1.4;
const HEATH_BEND_ACROSS: vec2<f32> = vec2<f32>(9.7, 13.9);
const HEATH_CLUMP: f32 = 1.7;
// How much of the patches is left where the tufts are too small to see, the size of a tuft that says so, and the size of
// what shows the dark foot between the heather's shoots, in metres.
const HEATH_PATCHES_AFAR: f32 = 0.45;
const HEATH_TUFT_SEEN: f32 = 0.3;
const HEATHER_FOOT_SEEN: f32 = 0.12;
// The grain of the sward, so the ground near by is not a sheet, and how much lighter or darker it is.
const HEATH_GRAIN: f32 = 0.16;
const HEATH_GRAIN_TONE: f32 = 0.16;
// How much the ground is lighter on a slope that faces the light, as the drawing's hill shading is, which the heath's
// colours are painted over.
const HEATH_RELIEF: f32 = 0.55;

// Two smooth noises from 0 to 1 at once, from one hash a corner (`moss_hash`'s bits halved): the ground under a
// heath is asked at every pixel of it, and two `pasture_noise`s cost twice the hashes.
fn heath_noise(at: vec2<f32>, salt: u32) -> vec2<f32> {
    let cell = vec2<i32>(floor(at));
    let part = fract(at);
    let blend = part * part * (3.0 - 2.0 * part);
    let corners = vec4<f32>(
        moss_hash(cell, salt),
        moss_hash(cell + vec2<i32>(1, 0), salt),
        moss_hash(cell + vec2<i32>(0, 1), salt),
        moss_hash(cell + vec2<i32>(1, 1), salt),
    );
    let weights = vec4<f32>((1.0 - blend.x) * (1.0 - blend.y), blend.x * (1.0 - blend.y), (1.0 - blend.x) * blend.y, blend.x * blend.y);
    return vec2<f32>(dot(corners, weights), dot(fract(corners * 4096.0), weights));
}

// `world` bent by two waves, so no patch or bush shows the noise's lattice (waves, not a noise: a fraction of the cost).
fn heath_bent(world: vec2<f32>) -> vec2<f32> {
    let turn = 6.2831853 / HEATH_BEND_ACROSS;
    return world + HEATH_BEND * vec2<f32>(sin(world.y * turn.x) + sin((world.x + world.y) * turn.y), sin(world.x * turn.x) - sin((world.x - world.y) * turn.y));
}

// The colour of a heath's grass at `bent` (`heath_bent`), where a pixel is `footprint` metres across.
fn heath_grass_colour(bent: vec2<f32>, footprint: f32) -> vec3<f32> {
    let patches = heath_noise(bent / HEATH_PATCH, 1902u);
    let straw = smoothstep(0.40, 0.66, patches.x);
    let rust = smoothstep(0.52, 0.90, patches.y);
    // gentler from high up, where the tufts are too small to see and whole heaths of patches would be camouflage
    let seen = mix(HEATH_PATCHES_AFAR, 1.0, detail_seen(HEATH_TUFT_SEEN, footprint));
    let colour = mix(HEATH_OLIVE, HEATH_STRAW, mix(0.5, straw, seen));
    return mix(colour, HEATH_RUST, mix(0.2, rust, seen) * 0.65);
}

// The ground of a heath at `world`, `drift` far in a drift of heather (0 to 1), where a pixel is `footprint` metres
// across and the ground rises `slope` east and north a metre.
fn heath_colour(world: vec2<f32>, drift: f32, slope: vec2<f32>, footprint: f32) -> vec3<f32> {
    let bent = heath_bent(world);
    var bush = 0.0;
    var under = vec3<f32>(0.0);
    if (drift > 0.0) {
        // a drift is loose bushes, more of them the further in
        let clump = pasture_noise(bent / HEATH_CLUMP + 23.0, 1904u);
        bush = smoothstep(0.30, 0.72, drift * 1.05 + (clump - 0.5) * 1.1 * detail_seen(HEATH_CLUMP, footprint));
        let near = detail_seen(HEATHER_FOOT_SEEN, footprint);
        under = mix(HEATHER_AFAR * (0.86 + 0.28 * clump), HEATHER_FOOT, near);
    }
    var colour = under;
    // no grass is asked for where the heather covers it
    if (bush < 1.0) {
        colour = mix(heath_grass_colour(bent, footprint), under, bush);
    }
    let grain = detail_seen(HEATH_GRAIN, footprint);
    if (grain > 0.0) {
        colour = colour * (1.0 + (pasture_noise(world / HEATH_GRAIN, 1905u) - 0.5) * 2.0 * HEATH_GRAIN_TONE * grain);
    }
    let normal = normalize(vec3<f32>(-slope, 1.0));
    return colour * (1.0 + HEATH_RELIEF * (dot(normal, view.light.xyz) - view.light.z));
}

// The other grasses (meadow, damp ground, dike, orchard, a verge) against the drawing's light greens, by the sketches'
// measured grass (meadow 150, 144, 70; damp ground 154, 160, 90; a dike 159, 158, 93): what a colour of the drawing is
// multiplied by, all of it where the colour is a light green and 1 where it is anything else. A cut hay meadow's fill
// is redder than green, so it is not one of them: its ground is `HAY_STUBBLE`.
const GRASS_TONE: vec3<f32> = vec3<f32>(0.90, 0.86, 0.87);

fn grass_tone(drawn: vec3<f32>) -> vec3<f32> {
    let green = smoothstep(-0.01, 0.02, drawn.g - drawn.r) * smoothstep(0.18, 0.28, drawn.g - drawn.b)
        * smoothstep(0.42, 0.55, drawn.g);
    return mix(vec3<f32>(1.0), GRASS_TONE, green);
}

// Damp grassland (`Ground::damp`, after the damp pasture of `docs/sketches/field-kinds-v2.png`): its grass is the
// drawing's fill in the grasses' tone, and paler yellowish patches and deeper ones lie in it, this many metres across,
// with a grain of the sward; by eye against the sketch's, about the plain fill on average.
const DAMP_GROUND: vec3<f32> = vec3<f32>(149.0 / 255.0, 153.0 / 255.0, 89.0 / 255.0);
const DAMP_PALE: f32 = 4.0;
const DAMP_PALE_TINT: vec3<f32> = vec3<f32>(1.09, 1.07, 1.10);
const DAMP_DEEP: f32 = 6.0;
const DAMP_DEEP_TINT: vec3<f32> = vec3<f32>(0.91, 0.945, 0.91);
const DAMP_GRAIN: f32 = 0.3;
const DAMP_GRAIN_TONE: f32 = 0.05;
// the ground is painted whole where blades this long are seen
const DAMP_BLADES_SEEN: f32 = 0.45;

// What damp grassland's colour is multiplied by at `world`, where a pixel is `footprint` metres across.
fn damp_tint(world: vec2<f32>, footprint: f32) -> vec3<f32> {
    let pale = smoothstep(0.44, 0.76, pasture_patches(world, DAMP_PALE, 1791u));
    let deep = smoothstep(0.44, 0.76, pasture_patches(world, DAMP_DEEP, 1793u)) * (1.0 - pale);
    var tint = mix(vec3<f32>(1.0), DAMP_PALE_TINT, pale * detail_seen(DAMP_PALE, footprint));
    tint = tint * mix(vec3<f32>(1.0), DAMP_DEEP_TINT, deep * detail_seen(DAMP_DEEP, footprint));
    return tint * (1.0 + (pasture_noise(world / DAMP_GRAIN, 1795u) - 0.5) * 2.0 * DAMP_GRAIN_TONE * detail_seen(DAMP_GRAIN, footprint));
}

// A dike is a pasture that rises (`dijk-en-wiel-map.png`, "Dijk & wiel"): its ground and grass are a pasture's, and
// only how steep it is turns them deeper green. This is what a pasture's colour is multiplied by on a slope, at most:
// the sketch's deeper green (135, 144, 83) over its level grass (159, 158, 93), and a little lighter on the side
// turned to the light. The slope is the smoothed one (`dike.rs`), broken up by a slow noise so that no band of one
// tone runs along the dike.
const DIKE_SLOPE_TONE: vec3<f32> = vec3<f32>(0.81, 0.89, 0.88);
const DIKE_LEVEL_TO: f32 = 0.03;
const DIKE_SLOPE_FROM: f32 = 0.28;
const DIKE_NOISE: f32 = 3.5;
const DIKE_NOISE_SHARE: f32 = 0.6;
const DIKE_SUNWARD: f32 = 0.04;

// How much of a slope the ground at `world` is, 0 to 1, where `gradient` is its smoothed slope east and north.
fn dike_steep(world: vec2<f32>, gradient: vec2<f32>) -> f32 {
    let broken = 1.0 + (pasture_patches(world, DIKE_NOISE, 1763u) - 0.5) * 2.0 * DIKE_NOISE_SHARE;
    return smoothstep(DIKE_LEVEL_TO, DIKE_SLOPE_FROM, length(gradient) * broken);
}

fn dike_tone(steep: f32, gradient: vec2<f32>) -> vec3<f32> {
    let towards = view.light.xy / max(length(view.light.xy), 0.0001);
    let sunward = 1.0 - DIKE_SUNWARD * steep * dot(gradient / max(length(gradient), 0.0001), towards);
    return mix(vec3<f32>(1.0), DIKE_SLOPE_TONE, steep) * sunward;
}

fn pasture_noise(at: vec2<f32>, salt: u32) -> f32 {
    let cell = vec2<i32>(floor(at));
    let part = fract(at);
    let blend = part * part * (3.0 - 2.0 * part);
    let north = mix(moss_hash(cell, salt), moss_hash(cell + vec2<i32>(1, 0), salt), blend.x);
    let south = mix(moss_hash(cell + vec2<i32>(0, 1), salt), moss_hash(cell + vec2<i32>(1, 1), salt), blend.x);
    return mix(north, south, blend.y);
}

// Two octaves of it, the second turned across the first so neither shows its rows.
fn pasture_patches(world: vec2<f32>, across: f32, salt: u32) -> f32 {
    let turned = vec2<f32>(0.8 * world.x - 0.6 * world.y, 0.6 * world.x + 0.8 * world.y);
    return 0.65 * pasture_noise(world / across, salt) + 0.35 * pasture_noise(turned / (0.37 * across) + 19.0, salt + 1u);
}

// Where a reed marsh is wet at `world`, on ground `elevation` metres above the water: a noise bent so no lattice
// shows, higher where the ground is lower than the marsh's own level. Above `MARSH_POOL_FROM` water stands; the
// ground and the reeds ask the same, so the reeds leave the pools open. The patches are this many metres across and
// bent by up to this many, and a metre of ground below the level adds this much (by eye; the level is the tiles').
const MARSH_PATCH: f32 = 7.0;
const MARSH_BEND: f32 = 3.0;
const MARSH_BEND_ACROSS: f32 = 4.0;
const MARSH_LEVEL: f32 = 0.5;
const MARSH_WET_PER_METRE: f32 = 0.35;
const MARSH_POOL_FROM: f32 = 0.63;

// Four smooth noises from 0 to 1 at `at` (in cells) for the price of one: a byte of each corner's hash to each.
fn marsh_noise(at: vec2<f32>, salt: u32) -> vec4<f32> {
    let cell = vec2<i32>(floor(at));
    let part = fract(at);
    let blend = part * part * (3.0 - 2.0 * part);
    let north = mix(marsh_hash(cell, salt), marsh_hash(cell + vec2<i32>(1, 0), salt), blend.x);
    let south = mix(marsh_hash(cell + vec2<i32>(0, 1), salt), marsh_hash(cell + vec2<i32>(1, 1), salt), blend.x);
    return mix(north, south, blend.y);
}

fn marsh_hash(cell: vec2<i32>, salt: u32) -> vec4<f32> {
    var value = bitcast<u32>(cell.x) * 1597334677u ^ bitcast<u32>(cell.y) * 3812015801u ^ salt * 2798796415u;
    value = (value ^ (value >> 16u)) * 2246822519u;
    value = (value ^ (value >> 13u)) * 3266489917u;
    return unpack4x8unorm(value ^ (value >> 16u));
}

// How wet it is (x), and a number from 0 to 1 that varies over the same few metres (y).
fn marsh_wet(world: vec2<f32>, elevation: f32) -> vec2<f32> {
    let bend = marsh_noise(world / MARSH_BEND_ACROSS, 2101u);
    let wet = pasture_patches(world + 2.0 * MARSH_BEND * (bend.xy - 0.5), MARSH_PATCH, 2103u)
        + (MARSH_LEVEL - elevation) * MARSH_WET_PER_METRE;
    return vec2<f32>(wet, bend.z);
}

// What a place in a pasture is: how lush and how worn, 0 to 1, and its drift of flowers (`pasture_drift`). Worked out once
// for a tuft and handed on: asked again for its colour it doubled what the plants cost.
struct PasturePlace {
    lush: f32,
    worn: f32,
    drift: vec2<f32>,
}

fn pasture_place(world: vec2<f32>) -> PasturePlace {
    let lush = smoothstep(0.48, 0.68, pasture_patches(world, PASTURE_LUSH, 1701u));
    // never worn where it is lush
    let worn = smoothstep(0.64, 0.8, pasture_patches(world, PASTURE_WORN, 1711u)) * (1.0 - lush);
    return PasturePlace(lush, worn, pasture_drift(world));
}

// The drift of flowers at `world`: in x how far in it, 0 to 1, in y which flower: 0 buttercup, 1 daisy, 2 cuckoo flower.
// A drift stays within its cell (its middle in the cell's inner part), so one cell is looked at; the lattice is turned
// off the map's axes.
fn pasture_drift(world: vec2<f32>) -> vec2<f32> {
    let at = vec2<f32>(0.88 * world.x - 0.47 * world.y, 0.47 * world.x + 0.88 * world.y) / PASTURE_DRIFT_CELL;
    let cell = vec2<i32>(floor(at));
    if (moss_hash(cell, 1721u) >= PASTURE_DRIFT_SHARE) {
        return vec2<f32>(0.0);
    }
    let radius = mix(0.28, 0.49, moss_hash(cell, 1722u));
    let middle = radius + (1.0 - 2.0 * radius) * vec2<f32>(moss_hash(cell, 1723u), moss_hash(cell, 1724u));
    // longer one way than the other, with a ragged edge
    let turn = 6.2831853 * moss_hash(cell, 1725u);
    let out = fract(at) - middle;
    let long_way = dot(out, vec2<f32>(cos(turn), sin(turn)));
    let short_way = dot(out, vec2<f32>(-sin(turn), cos(turn))) * 1.7;
    let ragged = 0.5 * pasture_noise(world / 0.9, 1726u);
    let far = length(vec2<f32>(long_way, short_way)) / radius + ragged;
    let pick = moss_hash(cell, 1727u);
    return vec2<f32>(1.0 - smoothstep(0.35, 1.0, far), select(select(2.0, 1.0, pick < 0.62), 0.0, pick < 0.36));
}

fn pasture_flower(which: f32) -> vec3<f32> {
    if (which < 0.5) {
        return vec3<f32>(0.96, 0.80, 0.18);
    } else if (which < 1.5) {
        return vec3<f32>(0.97, 0.96, 0.90);
    }
    return vec3<f32>(0.68, 0.53, 0.66);
}

// What a pasture's colour, `own`, is multiplied by at `world`, which is `place`, where a pixel is `footprint` metres
// across: about `PASTURE_TONE` on average.
fn pasture_tint(world: vec2<f32>, place: PasturePlace, own: vec3<f32>, footprint: f32) -> vec3<f32> {
    let broad = (pasture_patches(world, PASTURE_BROAD, 1731u) - 0.5) * 2.0;
    var tint = PASTURE_TONE * (1.0 + broad * PASTURE_BROAD_TONE * detail_seen(PASTURE_BROAD, footprint));
    let patches_seen = detail_seen(PASTURE_LUSH, footprint)
        * mix(PASTURE_PATCHES_AFAR, 1.0, detail_seen(PASTURE_TUFT_SEEN, footprint));
    if (patches_seen > 0.0) {
        tint = tint * mix(vec3<f32>(1.0), PASTURE_LUSH_TINT, place.lush * patches_seen);
        tint = tint * mix(vec3<f32>(1.0), PASTURE_WORN_TINT, place.worn * patches_seen);
        let blush = pasture_flower(place.drift.y) / own;
        tint = mix(tint, blush, place.drift.x * mix(PASTURE_DRIFT_BLUSH, PASTURE_DRIFT_BLUSH_NEAR, detail_seen(PASTURE_BLOOM, footprint)) * patches_seen);
    }
    let grain_seen = detail_seen(PASTURE_GRAIN, footprint);
    if (grain_seen > 0.0) {
        tint = tint * (1.0 + (pasture_noise(world / PASTURE_GRAIN, 1741u) - 0.5) * 2.0 * PASTURE_GRAIN_TONE * grain_seen);
    }
    return tint;
}

// Slate's cliff-top turf (the `CLIFF_TURF` form of the plants), by eye from the sketches of the Cornish coast
// (`docs/sketches/cornwall-*-wide.png`): short grazed grass that is mottled dry and deep, cushions of thrift and sea
// campion and mats of heather in drifts, gorse in low wind-cut bushes, and bare crags through it. Its ground and what
// grows on it ask the same functions, so a drift's tint is under its flowers and nothing grows on a crag.
// The turf against the drawing's fill (113, 109, 72): the sketches' turf measured 123..149, 121..141, 72..92.
const CLIFF_TONE: vec3<f32> = vec3<f32>(1.29, 1.28, 1.27);
const CLIFF_DRY: f32 = 7.0;
const CLIFF_DRY_TINT: vec3<f32> = vec3<f32>(1.14, 1.06, 0.95);
const CLIFF_DEEP_TINT: vec3<f32> = vec3<f32>(0.84, 0.90, 0.82);
const CLIFF_GRAIN: f32 = 0.3;
// tussocky mottles in the turf, this size and this much either way, and a drift's flower heads in clusters
const CLIFF_CLUMP: f32 = 1.3;
const CLIFF_CLUMP_TONE: f32 = 0.1;
const CLIFF_HEADS: f32 = 0.55;
// thrift's heads are a brighter pink than the drift's blush
const THRIFT_HEAD: vec3<f32> = vec3<f32>(0.96, 0.66, 0.76);
const CLIFF_GRAIN_TONE: f32 = 0.11;
// Thrift (pink, cushions), sea campion (white) and heather (mauve) each in drifts, one drift at most in a cell this many
// metres across, on this share of the cells, of thrift on this share of them, of campion on this, else of heather; how
// much of the ground takes their colour from far.
const DRIFT_CELL: f32 = 8.0;
const DRIFT_SHARE: f32 = 0.75;
const DRIFT_OF_THRIFT: f32 = 0.45;
const DRIFT_OF_CAMPION: f32 = 0.2;
const THRIFT_COLOUR: vec3<f32> = vec3<f32>(0.80, 0.56, 0.62);
const CAMPION_COLOUR: vec3<f32> = vec3<f32>(0.92, 0.90, 0.82);
const LING_COLOUR: vec3<f32> = vec3<f32>(0.56, 0.40, 0.50);
const CLIFF_BLUSH: f32 = 0.42;
// Gorse (*Ulex europaeus*, on a sea cliff cut low by the wind, about 1 m): a clump of up to three bushes in a cell this
// many metres across, on this share of the cells, each of this radius in metres.
const GORSE_CELL: f32 = 24.0;
const GORSE_SHARE: f32 = 0.4;
const GORSE_LEAST: f32 = 0.9;
const GORSE_MOST: f32 = 1.9;
const GORSE_DEEP: vec3<f32> = vec3<f32>(0.25, 0.31, 0.16);
const GORSE_GOLD: vec3<f32> = vec3<f32>(0.76, 0.62, 0.14);
const GORSE_FLECK: f32 = 0.35;
// Crags and slabs of bare slate through the turf: patches longer across the beds' strike than along it, thicker the
// steeper the slope (from the turf's own 45 degrees at the wall), this big in metres.
const CRAG_LONG: f32 = 15.0;
const CRAG_ACROSS: f32 = 6.0;
const CRAG_FLAT: f32 = 0.76;
const CRAG_STEEP: f32 = 0.62;

struct CliffPlace {
    dry: f32,
    deep: f32,
    thrift: f32,
    campion: f32,
    heather: f32,
}

// What is at `world`: how dry or deep the turf is, and how far in a drift, an ellipse with a ragged edge in a share of the
// cells of a turned lattice.
fn cliff_place(world: vec2<f32>) -> CliffPlace {
    // dry where a noise is high and deep where it is low
    let moisture = pasture_noise(world / CLIFF_DRY, 1831u);
    var place = CliffPlace(smoothstep(0.55, 0.8, moisture), smoothstep(0.55, 0.78, 1.0 - moisture), 0.0, 0.0, 0.0);
    let at = vec2<f32>(0.88 * world.x - 0.47 * world.y, 0.47 * world.x + 0.88 * world.y) / DRIFT_CELL;
    let cell = vec2<i32>(floor(at));
    if (moss_hash(cell, 1851u) >= DRIFT_SHARE) {
        return place;
    }
    let radius = mix(0.25, 0.45, moss_hash(cell, 1852u));
    let middle = radius + (1.0 - 2.0 * radius) * vec2<f32>(moss_hash(cell, 1853u), moss_hash(cell, 1854u));
    let turn = 6.2831853 * moss_hash(cell, 1855u);
    let out = fract(at) - middle;
    let long_way = dot(out, vec2<f32>(cos(turn), sin(turn)));
    let short_way = dot(out, vec2<f32>(-sin(turn), cos(turn))) * 1.8;
    let far = length(vec2<f32>(long_way, short_way)) / radius;
    // the ragged edge moves it by less than this
    if (far > 1.2) {
        return place;
    }
    let in_it = 1.0 - smoothstep(0.45, 1.0, far + 0.7 * (pasture_noise(world / 1.3, 1856u) - 0.2));
    let kind = moss_hash(cell, 1857u);
    if (kind < DRIFT_OF_THRIFT) {
        place.thrift = in_it;
    } else if (kind < DRIFT_OF_THRIFT + DRIFT_OF_CAMPION) {
        place.campion = in_it;
    } else {
        place.heather = in_it;
    }
    return place;
}

// The nearest gorse bush to `world`: in xy the way out from its middle, z how far out as a share of its radius (2 where
// none is near), w its own number.
fn cliff_gorse(world: vec2<f32>) -> vec4<f32> {
    let cell = vec2<i32>(floor(world / GORSE_CELL));
    var best = vec4<f32>(0.0, 0.0, 9.0, 0.0);
    if (moss_hash(cell, 1881u) >= GORSE_SHARE) {
        return best;
    }
    let clump = (vec2<f32>(cell) + 0.25 + 0.5 * vec2<f32>(moss_hash(cell, 1882u), moss_hash(cell, 1883u))) * GORSE_CELL;
    for (var bush = 0u; bush < 3u; bush++) {
        let salt = 1890u + 5u * bush;
        let middle = clump + (vec2<f32>(moss_hash(cell, salt), moss_hash(cell, salt + 1u)) - 0.5) * 6.0;
        let radius = mix(GORSE_LEAST, GORSE_MOST, moss_hash(cell, salt + 2u));
        let out = world - middle;
        let distance = length(out);
        let far = distance / radius + 0.3 * (pasture_noise(world / 0.7, salt + 3u) - 0.5);
        if (far < best.z) {
            best = vec4<f32>(out / max(distance, 0.001), far, moss_hash(cell, salt + 4u));
        }
    }
    return best;
}

// What the turf's colour, `own`, is multiplied by at `world`, which is `place`, where a pixel is `footprint` metres
// across.
fn cliff_tint(world: vec2<f32>, place: CliffPlace, own: vec3<f32>, footprint: f32) -> vec3<f32> {
    var tint = CLIFF_TONE;
    tint = tint * mix(vec3<f32>(1.0), CLIFF_DRY_TINT, place.dry * detail_seen(CLIFF_DRY, footprint));
    tint = tint * mix(vec3<f32>(1.0), CLIFF_DEEP_TINT, place.deep * detail_seen(CLIFF_DRY, footprint));
    // a drift's colour where its flowers are too small to see, less where they are
    let blush = CLIFF_BLUSH * mix(1.0, 0.35, detail_seen(0.1, footprint));
    tint = mix(tint, THRIFT_COLOUR / own, place.thrift * blush);
    tint = mix(tint, CAMPION_COLOUR / own, place.campion * blush * 0.7);
    tint = mix(tint, LING_COLOUR / own, place.heather * blush * 1.3);
    let clumps_seen = detail_seen(CLIFF_CLUMP, footprint);
    if (clumps_seen > 0.0) {
        tint = tint * (1.0 + (pasture_noise(world / CLIFF_CLUMP, 1913u) - 0.5) * 2.0 * CLIFF_CLUMP_TONE * clumps_seen);
    }
    // the drifts' heads in clusters, the pale specks of the sketches
    let heads_seen = detail_seen(CLIFF_HEADS, footprint) * step(0.001, place.thrift + place.campion);
    if (heads_seen > 0.0) {
        let heads = smoothstep(0.62, 0.78, pasture_noise(world / CLIFF_HEADS, 1917u)) * heads_seen * 0.6;
        tint = mix(tint, (THRIFT_COLOUR * 1.15) / own, heads * place.thrift);
        tint = mix(tint, CAMPION_COLOUR / own, heads * place.campion);
    }
    let grain_seen = detail_seen(CLIFF_GRAIN, footprint);
    if (grain_seen > 0.0) {
        tint = tint * (1.0 + (pasture_noise(world / CLIFF_GRAIN, 1911u) - 0.5) * 2.0 * CLIFF_GRAIN_TONE * grain_seen);
    }
    return tint;
}

// How much of the ground at `world`, whose slope is `slope`, is a crag of bare slate, 0 or 1 but for a soft edge.
fn slate_crag(world: vec2<f32>, slope: f32) -> f32 {
    // turned to lie along the sketches' beds, and drawn out
    let turned = vec2<f32>(0.78 * world.x + 0.62 * world.y, -0.62 * world.x + 0.78 * world.y);
    let at = turned / vec2<f32>(CRAG_LONG, CRAG_ACROSS);
    let start = mix(CRAG_FLAT, CRAG_STEEP, smoothstep(0.15, 0.9, slope));
    let broad = 0.72 * pasture_noise(at, 1921u);
    // the broken edge adds less than 0.28: most ground has no crag near
    if (broad + 0.28 < start) {
        return 0.0;
    }
    let shape = broad + 0.28 * pasture_noise(turned / 2.0 + 7.0, 1922u);
    return smoothstep(start, start + 0.025, shape);
}

// An alder carr's floor (`carr.rs`; by eye, measured from "Elzenbroekbos" of Pascal's
// `docs/sketches/dutch-nature-tiles-set-2.png`): hummocks of peat, moss and sedge in still brown water, on noise this
// many metres across, bent by another this far over this many metres so no lattice shows. The water stands at this
// level of the noise, 0 to 1, deep in the carr, so it is a little over half of the floor there; towards its edge,
// where its share of the ground is less than the second number, the water sinks away to none below the first.
const CARR_HUMMOCK_ACROSS: f32 = 4.6;
const CARR_BEND: f32 = 1.3;
const CARR_BEND_BY: f32 = 0.7;
const CARR_WATER_LINE: f32 = 0.53;
const CARR_FRAY_ACROSS: f32 = 0.55;
const CARR_FRAY: f32 = 0.09;
const CARR_DRY_LINE: f32 = 0.1;
const CARR_WET_FROM: f32 = 0.5;
const CARR_WET_FULL: f32 = 0.92;
// Its colours: a hummock's olive sedge and moss, and the damp grass its margin runs over into.
const CARR_SEDGE: vec3<f32> = vec3<f32>(0.545, 0.49, 0.29);
const CARR_DAMP: vec3<f32> = vec3<f32>(0.60, 0.565, 0.33);

// How far the carr's floor at `world`, `share` of which is carr, stands over its water, in steps of the noise: a
// hummock above 0, a wet hollow below it. The ground and the plants both ask it, so nothing grows in the water.
fn carr_level(world: vec2<f32>, share: f32) -> f32 {
    // (two waves and not two noises: the ground asks this at every pixel of a carr)
    let bent = world + CARR_BEND_BY * sin(world.yx / CARR_BEND + 1.7 * sin(world / (2.3 * CARR_BEND)));
    let turned = vec2<f32>(0.8 * bent.x - 0.6 * bent.y, 0.6 * bent.x + 0.8 * bent.y);
    let rise = 0.65 * pasture_noise(turned / CARR_HUMMOCK_ACROSS, 2113u)
        + 0.35 * pasture_noise(bent / (0.4 * CARR_HUMMOCK_ACROSS) + 11.0, 2114u);
    // moss and roots fray a hummock's edge
    let fray = (pasture_noise(world / CARR_FRAY_ACROSS, 2115u) - 0.5) * CARR_FRAY;
    return rise + fray - mix(CARR_DRY_LINE, CARR_WATER_LINE, smoothstep(CARR_WET_FROM, CARR_WET_FULL, share));
}

// An orchard's ground (`Ground::orchard`, and the orchard's row of the `PASTURE` form), by eye from "Polderboomgaard"
// of Pascal's `docs/sketches/dutch-3d-layouts-dijk-and-heath.png`: a pasture's sward and patches in a cooler olive of
// its own (its grass is 150, 152, 90 measured, the pasture's in the same sketch 156, 157, 95), before `PASTURE_TONE`.
const ORCHARD_GROUND: vec3<f32> = vec3<f32>(0.618, 0.664, 0.378);
// It has none of a pasture's worn patches, only the ground worn under its trees, and its lilac drifts are left only
// in broad patches this many metres across: the rest of them are daisies.
const ORCHARD_LILAC_PATCH: f32 = 23.0;
// Round a trunk the ground is worn and darker: not at all from this far, wholly from this near, in metres, ragged by
// so much; what its colour is multiplied by there, and the earth that shows at the stem's foot.
const ORCHARD_UNDER_FROM: f32 = 2.9;
const ORCHARD_UNDER_FULL: f32 = 0.9;
const ORCHARD_UNDER_RAGGED: f32 = 0.7;
const ORCHARD_UNDER_TINT: vec3<f32> = vec3<f32>(0.90, 0.85, 0.86);
const ORCHARD_EARTH: vec3<f32> = vec3<f32>(0.52, 0.45, 0.29);
const ORCHARD_EARTH_MOST: f32 = 0.6;
// Fallen apples, 7 cm across: one at most in each cell of a lattice this many metres across, on this share of the
// cells between so near a trunk and so far from it. Red, some still yellow-orange.
const APPLE_ACROSS: f32 = 0.07;
const APPLE_CELL: f32 = 0.35;
const APPLE_SHARE: f32 = 0.14;
const APPLE_NEAREST: f32 = 0.45;
const APPLE_FURTHEST: f32 = 3.0;
const APPLE_RED: vec3<f32> = vec3<f32>(0.71, 0.20, 0.13);
const APPLE_YELLOW: vec3<f32> = vec3<f32>(0.82, 0.52, 0.17);

// A place in an orchard: a pasture's (`pasture_place`), never worn, and with less lilac.
fn orchard_place(world: vec2<f32>) -> PasturePlace {
    // (one octave where the pasture has two: asked at every pixel of the ground)
    let lush = smoothstep(0.5, 0.78, pasture_noise(world / PASTURE_LUSH, 1701u));
    var drift = pasture_drift(world);
    if (drift.x > 0.0 && drift.y > 1.5 && pasture_noise(world / ORCHARD_LILAC_PATCH, 1941u) < 0.68) {
        drift.y = 1.0;
    }
    return PasturePlace(lush, 0.0, drift);
}

// How far from the nearest apple tree's trunk a place is, in metres, `closeness` as `plants::trunk_closeness` has it.
fn orchard_away(closeness: f32) -> f32 {
    return (1.0 - closeness) * ORCHARD_REACH;
}

// How far under a tree the ground at `world` is, 0 to 1, `away` metres from its trunk.
fn orchard_under(world: vec2<f32>, away: f32) -> f32 {
    // (most of an orchard is further than this from every trunk, and asks nothing)
    if (away >= ORCHARD_UNDER_FROM + 0.5 * ORCHARD_UNDER_RAGGED) {
        return 0.0;
    }
    let ragged = (pasture_noise(world / 0.8, 1942u) - 0.5) * ORCHARD_UNDER_RAGGED;
    return 1.0 - smoothstep(ORCHARD_UNDER_FULL, ORCHARD_UNDER_FROM, away + ragged);
}

// The ground of an orchard at `world`, `away` metres from the nearest trunk, where a pixel is `footprint` metres
// across, with the apples that lie there.
fn orchard_ground(world: vec2<f32>, away: f32, footprint: f32) -> vec3<f32> {
    let under = orchard_under(world, away);
    var colour = ORCHARD_GROUND * pasture_tint(world, orchard_place(world), ORCHARD_GROUND, footprint)
        * mix(vec3<f32>(1.0), ORCHARD_UNDER_TINT, under);
    if (away < 1.6) {
        let trodden = 1.0 - smoothstep(0.35, 1.3, away + (pasture_noise(world / 0.35, 1943u) - 0.5) * 0.6);
        colour = mix(colour, ORCHARD_EARTH, trodden * ORCHARD_EARTH_MOST);
    }
    let seen = detail_seen(APPLE_ACROSS, footprint);
    if (seen <= 0.0 || away > APPLE_FURTHEST) {
        return colour;
    }
    let cell = vec2<i32>(floor(world / APPLE_CELL));
    let share = APPLE_SHARE * smoothstep(APPLE_NEAREST, APPLE_NEAREST + 0.3, away)
        * (1.0 - smoothstep(APPLE_FURTHEST - 0.8, APPLE_FURTHEST, away));
    if (moss_hash(cell, 1951u) >= share) {
        return colour;
    }
    let radius = 0.5 * APPLE_ACROSS;
    let inside = radius / APPLE_CELL + 0.05;
    let middle = (vec2<f32>(cell) + inside
        + (1.0 - 2.0 * inside) * vec2<f32>(moss_hash(cell, 1952u), moss_hash(cell, 1953u))) * APPLE_CELL;
    let pixel = max(footprint, 0.001);
    let sun = normalize(view.light.xy + vec2<f32>(0.00001, 0.0));
    // its shade on the grass, on the side away from the light
    let shade = clamp(0.5 + (radius - distance(world, middle + sun * -0.6 * radius)) / pixel, 0.0, 1.0);
    colour = colour * (1.0 - 0.3 * shade * seen);
    let cover = clamp(0.5 + (radius - distance(world, middle)) / pixel, 0.0, 1.0);
    let lit = 1.0 + 0.22 * clamp(dot(world - middle, sun) / radius, -1.0, 1.0);
    let skin = mix(APPLE_RED, APPLE_YELLOW, smoothstep(0.6, 0.9, moss_hash(cell, 1954u)));
    return mix(colour, skin * lit, cover * seen);
}

// A flower meadow's ground and grass (the "Wildflower meadow" of `docs/sketches/field-kinds-v2.png`), asked by the
// ground's shader and the plants', so both lean to the same patches: soft ones this many metres across go to straw or
// to a deeper green, by these; far off half of their strength is left, or whole fields are camouflage.
const MEADOW_PATCH: f32 = 4.0;
const MEADOW_PATCH_STRAW: vec3<f32> = vec3<f32>(1.09, 1.04, 1.03);
const MEADOW_PATCH_DEEP: vec3<f32> = vec3<f32>(0.89, 0.95, 0.89);
const MEADOW_PATCH_AFAR: f32 = 0.35;
// What the meadow is from where a tuft is not seen, and the ground between the stems near by, darker and deeper than a
// blade's foot so the grass looks dense; the tufts' size that says which is seen; and the near ground's grain, this
// many metres across and lighter or darker by this share.
const MEADOW_MEAN: vec3<f32> = vec3<f32>(0.604, 0.588, 0.298);
const MEADOW_UNDER: vec3<f32> = vec3<f32>(0.50, 0.51, 0.26);
const MEADOW_TUFT_SEEN: f32 = 0.45;
const MEADOW_GRAIN: f32 = 0.3;
const MEADOW_GRAIN_TONE: f32 = 0.16;

// What a meadow's colour is multiplied by at `world`, where a pixel is `footprint` metres across: 1 on average.
fn meadow_patches(world: vec2<f32>, footprint: f32) -> vec3<f32> {
    let noise = pasture_patches(world, MEADOW_PATCH, 1801u);
    let straw = smoothstep(0.55, 0.72, noise);
    let deep = 1.0 - smoothstep(0.28, 0.45, noise);
    let seen = detail_seen(MEADOW_PATCH, footprint) * mix(MEADOW_PATCH_AFAR, 1.0, detail_seen(MEADOW_TUFT_SEEN, footprint));
    return mix(vec3<f32>(1.0), MEADOW_PATCH_STRAW, straw * seen) * mix(vec3<f32>(1.0), MEADOW_PATCH_DEEP, deep * seen);
}

// A number from 0 to 1 belonging to a cell and a salt, for the bog's moss.
fn moss_hash(cell: vec2<i32>, salt: u32) -> f32 {
    var value = bitcast<u32>(cell.x) * 1597334677u ^ bitcast<u32>(cell.y) * 3812015801u ^ salt * 2798796415u;
    value = (value ^ (value >> 16u)) * 2246822519u;
    value = (value ^ (value >> 13u)) * 3266489917u;
    value = value ^ (value >> 16u);
    return f32(value >> 8u) / 16777216.0;
}

// The same moss patches tint the ground and carry its short shoots.
fn moss_mat(world: vec2<f32>) -> f32 {
    let at = world / 0.85;
    let cell = vec2<i32>(floor(at));
    let part = fract(at);
    let blend = part * part * (3.0 - 2.0 * part);
    let west = mix(moss_hash(cell, 1553u), moss_hash(cell + vec2<i32>(0, 1), 1553u), blend.y);
    let east = mix(moss_hash(cell + vec2<i32>(1, 0), 1553u), moss_hash(cell + vec2<i32>(1, 1), 1553u), blend.y);
    return smoothstep(0.32, 0.73, mix(west, east, blend.x));
}

// A bog's mat: the same patches turned off the lattice and their sides frayed, or seen near they are rectangles (a
// wood's floor keeps them as they were).
fn bog_mat(world: vec2<f32>) -> f32 {
    let fray = vec2<f32>(pasture_noise(world / 0.35, 1555u), pasture_noise(world / 0.35, 1556u)) - 0.5;
    return moss_mat(mat2x2<f32>(0.8, 0.6, -0.6, 0.8) * world + 0.6 * fray);
}

// A crop's field, painted by the ground's shader and the stubble's far tufts alike. Its drill rows run along the
// field's long way (`Grounds::crop_rows`): cereals are drilled 12.5 cm apart and two rows read as one from the
// heights the map is seen from (the spacing by eye from the sketch `docs/sketches/field-kinds-v2.png`). Soft
// darker and lighter streaks lie along them, and passes of the drill (3 m) or, on stubble, of the combine's header
// (9 m) differ a little as the crop lies each way. The tones by eye; each is about its field's own colour, so the
// mean of a field stays its colour from any height.
// The ground's colour where the wheat stands (Pascal's sketch "Crop field", `docs/sketches/field-kinds-v2.png`,
// measured; the drawing's own fill is a brighter yellow and stays the blueprint's)
const CROP_GROUND: vec3<f32> = vec3<f32>(0.757, 0.604, 0.275);
const STUBBLE_GROUND: vec3<f32> = vec3<f32>(0.80, 0.65, 0.40);
const DRILL_ROWS: f32 = 0.25;
const DRILL_TONE: f32 = 0.055;
const STREAK_ACROSS: f32 = 0.9;
const STREAK_LONG: f32 = 9.0;
const STREAK_TONE: f32 = 0.07;
const SWATHE_ACROSS: f32 = 4.0;
const SWATHE_LONG: f32 = 40.0;
const SWATHE_TONE: f32 = 0.045;
const DRILL_PASS: f32 = 3.0;
const COMBINE_PASS: f32 = 9.0;
const PASS_TONE: f32 = 0.025;

// the streaks and passes along the rows at `world`, about 1; `long` is the rows' way, `footprint` a pixel's metres
fn crop_streaks(world: vec2<f32>, long: vec2<f32>, footprint: f32, harvested: bool) -> f32 {
    let along = dot(world, long);
    let across = dot(world, vec2<f32>(-long.y, long.x));
    let streak = crop_noise(vec2<f32>(along / STREAK_LONG, across / STREAK_ACROSS)) * STREAK_TONE
        * detail_seen(STREAK_ACROSS, footprint);
    let swathe = crop_noise(vec2<f32>(along / SWATHE_LONG + 17.0, across / SWATHE_ACROSS)) * SWATHE_TONE
        * detail_seen(SWATHE_ACROSS, footprint);
    let width = select(DRILL_PASS, COMBINE_PASS, harvested);
    // one pass lighter and the next darker, their edge soft over a pixel
    let pass_wave = clamp(sin(3.14159265358979 * across / width) * width / max(footprint, 0.001), -1.0, 1.0);
    return 1.0 + streak + swathe + pass_wave * PASS_TONE * detail_seen(width, footprint);
}

// the drill rows at `world`, about 1
fn crop_rows(world: vec2<f32>, long: vec2<f32>, footprint: f32) -> f32 {
    let across = dot(world, vec2<f32>(-long.y, long.x));
    return 1.0 + cos(6.28318530717959 * across / DRILL_ROWS) * DRILL_TONE * detail_seen(DRILL_ROWS, footprint);
}
