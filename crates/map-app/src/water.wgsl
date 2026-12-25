// Living water, painted over the drawing on the ground.
//
// The chunk's picture (group 0) is the generator's drawing. Where the chunk's water picture
// (group 2, binding 0) has weight, this paints water of its own over it: the colour is the
// water's own, which carries the generator's depth tint, and what is added to it is made here,
// from the world's metres and the time and from what the chunk's water field (binding 1) says
// of each metre of the water: how deep it is, which way it flows, how much of it is the sea.
//
// The wind is a uniform (group 1, binding 1: `WaterWorld`): its speed and direction, the sea it
// raises, and tables of the waves' physics made for that wind in `waves.rs`. A change of wind
// changes those numbers and nothing else. The constants that are the same for every wind
// (the sea's floor, the breaking index, the reach of the ripples) are written in front of this
// file from `waves.rs` too, so a wave here is as long and as fast as the physics there says.
//
// The look is the map's own: flat colours, a few tones, thin light marks. No gloss, no
// reflection, no normals. A mark smaller than a pixel is not drawn small and noisy: it is
// averaged into the water's colour, so the water far away is the water's tone and
// shimmers no more than the picture does. Everything is in the world's metres, so a mark stays
// where the world puts it when the camera moves, and two chunks' water joins at their sides.

@group(2) @binding(0) var water_cover: texture_2d<f32>;
@group(2) @binding(1) var water_data: texture_2d<f32>;
@group(2) @binding(2) var water_cover_sampler: sampler;
@group(2) @binding(3) var water_data_sampler: sampler;
// how much of the tide's fall reaches each metre of the field, from 0 to 1, and how far below high water
// its water falls at most, in metres
@group(2) @binding(4) var water_tide: texture_2d<f32>;
// what the sea's current is made of beyond the field's flow (`sea_current`): at the first and at the last tide the
// generator solved it at, less at the middle one, east and north each; and of angled waves at each of the four
// tides of `world.tides[1]`, east and north for their way east and then for their way north
@group(2) @binding(5) var water_current_tides: texture_2d<f32>;
@group(2) @binding(6) var water_current_angles_0: texture_2d<f32>;
@group(2) @binding(7) var water_current_angles_1: texture_2d<f32>;
@group(2) @binding(8) var water_current_angles_2: texture_2d<f32>;
@group(2) @binding(9) var water_current_angles_3: texture_2d<f32>;
// how near a steep shore each metre of the field is (`steep_shore::near_map`): 1 on a step of one, 0 at SHORE_MAP_FAR
// metres and beyond, and 0 in a chunk with none; and in y how fresh its water is (`fresh_shares`)
@group(2) @binding(10) var water_shore: texture_2d<f32>;

// What the wind makes of the water, in the order `water_shader::world` writes it.
struct WaterWorld {
    // speed (m/s), the direction it goes in (east, north), the speed of the current it drives
    wind: vec4<f32>,
    // the sea's wave height and period, its wavelength over the floor, the fetch it was raised over
    sea: vec4<f32>,
    // how much of a storm the wind makes of the sea (`storm::words`): x from 0 to 1
    storm: vec4<f32>,
    // at the depths of the table (evenly spaced in the square root of the depth, the shore first):
    // the time a wave takes to the shore, its wavelength, its shoaling coefficient
    travel: array<vec4<f32>, 17>,
    lengths: array<vec4<f32>, 17>,
    shoaling: array<vec4<f32>, 17>,
    // at fetches evenly spaced in their logarithm from a metre to the reach: the wind sea's
    // height, the ripples' wavelength and group speed, how much of the water they cover
    ripples: array<vec4<f32>, 17>,
    // how much higher the wave is where a current runs against it (`wave_current.rs`): at each depth of the
    // tables, CURRENT_STEPS + 1 currents from still water to CURRENT_TABLE_MOST m/s, depth after depth
    current: array<vec4<f32>, CURRENT_VECS>,
    // where the grid of the shelter is: its west and north sides in metres, one over its width and its height
    shelter: vec4<f32>,
    // the map's tides of the sea's current, in metres below high water (`water_shader::tides`): the three the
    // current square to the shore was solved at and the one its bar's crest dries at; the four the current
    // along the shore was
    tides: array<vec4<f32>, 2>,
    // in x, 1 where the map has ground of slate (`water_shader::WORLD_VECS`)
    coast: vec4<f32>,
    // the look: a vec4 for each key of `water.look`, in the file's order
    look: array<vec4<f32>, LOOK_VECS>,
}
@group(1) @binding(1) var<uniform> world: WaterWorld;
// Whether the map has ground of slate (`WaterWorld::coast`), for where `world` is a point's name.
fn map_has_slate() -> bool {
    return world.coast.x > 0.5;
}
// How much of the open sea's wave height reaches each place of the map under this wind (`shelter.rs`): one small
// grid over the whole map, all of it in the open and none behind land.
@group(1) @binding(2) var shelter_map: texture_2d<f32>;
@group(1) @binding(3) var shelter_sampler: sampler;

const TAU: f32 = 6.28318530718;
// the spray that hangs over a gale's sea
const HAZE_COLOUR: vec3<f32> = vec3<f32>(0.72, 0.76, 0.76);

// The numbers that are choices of the eye are not constants here: they are the look (`water.look`, `look.rs`), a
// uniform read through `look_<key>()`, whose functions are written in front of this file. What stays a constant
// below is physics, a size of the data, or a geometry of the shader that is not a taste.

// the slope of a bed from which it is a beach: 1 in 330 (a flatter one is a floor), and the full beach from twice
// that. The generator's outer stretch is 1 in 100, so it is a beach; the depth says where the floor begins
const BEACH_FROM: f32 = 0.003;
// the slope from which a bed is a bank (the cut of a creek in the sea, 1 in 5), not a beach: the phase is made from
// the depth with a beach's slope, and over a bank ten times as steep it would crowd its rows ten times as close.
// The generator's beach is at most 1 in 50 (0.02); this is from 1 in 20 and a bank in full from 1 in 10
const BANK_FROM: f32 = 0.05;

struct GroundFragment {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) world: vec2<f32>,
    // how much of the ground here is bare dry sand (x, `Ground::bare_sand`) and how much is dry sand, bare or
    // grown on (y, `Ground::sand`), from the mesh
    // and whether it is trodden by a gate (z, `Ground::trodden`)
    @location(2) bare_sand: vec3<f32>,
    // how much of it is grown over with grass the drawing does not have (`Ground::grass`)
    @location(3) grass: f32,
    // how much of it is a landmark's concrete footing (`Ground::footing`), and the rain on it, in mm an hour
    // (`rain_here`) and in large drops (`large_drops`): it changes over tens of metres, so the corners of the mesh ask
    // for it and not each pixel
    @location(4) footing_and_rain: vec3<f32>,
    // how far a crop's nearest tramline is, signed, from -`TRAMLINE_TOLD` at 0 to `TRAMLINE_TOLD` at 1
    // (`Ground::tramline`)
    @location(5) tramline: f32,
    // how much of it is a bog's sphagnum (`Ground::moss`)
    @location(6) moss: f32,
    @location(7) elevation: f32,
    // how much of it is a wood's floor (`Ground::floor`)
    @location(8) floor: f32,
    // how far into a bulb field the ground round it is (`Ground::bulbs`): its bank's grass over a sixth, its
    // headland's soil over a half, its beds over five sixths
    @location(9) bulbs: f32,
    // which way across the beds of that field lie, in steps (`Ground::bed_direction`, `bed_lie`): one number
    // for all of a field, so not mixed between the corners
    @location(10) @interpolate(flat) bed_direction: f32,
    // how much of it is a groyne's stones (`Ground::stones`)
    @location(11) stones: f32,
    // which rock its bare ground is (`rock.rs`, 0 for none): one number for a triangle, never blended between two
    @location(12) @interpolate(flat) rock: f32,
    // the ground's slope east and north, rise over run, and how much of it is a cliff's foot (`Ground::rock`)
    @location(13) cliff: vec3<f32>,
    // how much of it is a strand of shale, shingle and weed (`Ground::strand`), in x, and how much of the sea's bed
    // here is mud (`Ground::sea_mud`), in y: one varying for them, as the varyings are near the sixteen a stage
    // may have
    // and in z how much of it is plain pasture (`Ground::pasture`)
    // (in z whether it is a pasture, in w a path of earth through grass)
    @location(14) shore: vec4<f32>,
    // what a field or a wild ground is (`WorldGpuVertex::field`): in x how much of it is a cut hay meadow
    // (`Ground::hay`), in y how far into a carr it is, in z how far into a reed marsh (`Ground::reed_marsh`) and in w an
    // orchard's
    @location(15) field: vec4<f32>,
}

// The colour the drawing has a meadow in (`TileKind::Meadow`'s), which ground grown over with grass the
// drawing does not have is greened towards, and how much of it at most: the drawing's sand shows a little
// through, as a dune's grass is thinner than a meadow's (by eye).
const GRASS_GROUND: vec3<f32> = vec3<f32>(MEADOW_RED / 255.0, MEADOW_GREEN / 255.0, MEADOW_BLUE / 255.0);
const GRASS_GROUND_MOST: f32 = 0.8;
// The drawing's colour of chalk's ground (`#a8a15c`), which its turf is toned from (`downland_tint`).
const DOWNLAND_GROUND: vec3<f32> = vec3<f32>(0.659, 0.631, 0.361);
// The ground of a bulb field's bank: a pasture's, the drawing's colour of the grass a bulb field lies among most often.
const BANK_GROUND: vec3<f32> = vec3<f32>(PASTURE_RED / 255.0, PASTURE_GREEN / 255.0, PASTURE_BLUE / 255.0);
// The concrete footing round a lighthouse's foot (`landmarks::FOOTING_COLOUR`).
const FOOTING: vec3<f32> = vec3<f32>(FOOTING_RED / 255.0, FOOTING_GREEN / 255.0, FOOTING_BLUE / 255.0);
// The bare soil of a tramline's wheel tracks (`plants::SOIL_COLOUR`).
const SOIL: vec3<f32> = vec3<f32>(SOIL_RED / 255.0, SOIL_GREEN / 255.0, SOIL_BLUE / 255.0);
// The skin of still water: swells of light this long and this far apart, in metres, how many go by in a second and how much
// lighter or darker they are; by eye, from the sketch's pond.
const SKIN_LONG: f32 = 1.3;
const SKIN_ACROSS: f32 = 0.15;
const SKIN_SPEED: f32 = 0.35;
const SKIN_TONE: f32 = 0.15;
// Only the top of a swell catches the light: thin light dashes on even water, as all the sketches draw it.
const SKIN_FROM: f32 = 0.62;
const SKIN_FULL: f32 = 0.95;
// The bank of a fresh water: its edge is crisp, frayed by this much of the drawing's soft edge over so many metres, and outside
// it a strip of bare mud shows in places (its colour, how much of it, and how long a bare or grown stretch is, in metres).
const BANK_FRAY: f32 = 0.3;
const BANK_FRAY_ACROSS: f32 = 0.8;
const BANK_MUD: vec3<f32> = vec3<f32>(0.62, 0.55, 0.42);
const BANK_MUD_MOST: f32 = 0.85;
const BANK_MUD_STRETCH: f32 = 5.0;
// The patches of water it is on, this many metres across.
const SKIN_PATCH: f32 = 6.0;
// The earth of a path through grass, the sketch's (184, 161, 121 measured), and how far its edge wanders, in metres, over how
// many: grass grows into it.
const PATH_EARTH: vec3<f32> = vec3<f32>(0.73, 0.64, 0.48);
const PATH_FRAY: f32 = 0.3;
const PATH_FRAY_ACROSS: f32 = 0.45;
// How steeply down the view looks at a bulb field's bed, as the cosine of its angle from straight down, when the
// leaves under the flowers are all that shows between them (below the first: 41 degrees and flatter) and when none
// of them do (above the second: 14 degrees and steeper), and the green of the leaves in a bed's shade; by eye from
// Pascal's pictures of beds of tulips (2026-12-17), dark green under the flowers.
const LEAVES_SEEN_BELOW: f32 = 0.75;
const LEAVES_HIDDEN_ABOVE: f32 = 0.97;
const TULIP_LEAVES: vec3<f32> = vec3<f32>(0.34, 0.36, 0.23);
// The narrow green line between two beds, and the leaves seen among a bed's flower heads from above: the olive of
// the sketch "Bollenland" (measured #7e7c51 and darker).
const BED_LINE: vec3<f32> = vec3<f32>(0.46, 0.47, 0.29);
// The share of a bed seen from above that is leaves and not flower heads, and how large a clump of heads and a gap
// between two are, in metres (by eye from the sketch: a band there is a third darker than its heads).
// The line's own grain: leaves lying over it, this large in metres, this much lighter and darker.
const BED_LINE_BLADES: f32 = 0.09;
const BED_LINE_GRAIN: f32 = 0.2;
const BED_LEAVES_SHOW: f32 = 0.28;
const BED_HEADS_ACROSS: f32 = 0.3;
// A headland's soil lies in furrows along the beds, this far apart in metres: a narrow groove this much darker
// (by eye from the sketch).
const FURROW_APART: f32 = 0.5;
const FURROW_TONE: f32 = 0.12;
// The bare soil of the paths between a bulb field's beds (`plants::BED_SOIL_COLOUR`).
const BED_SOIL: vec3<f32> = vec3<f32>(BED_SOIL_RED / 255.0, BED_SOIL_GREEN / 255.0, BED_SOIL_BLUE / 255.0);
// The soil's grain: damp and dry patches this many metres across, lighter or darker by this share, and clods this
// many metres across in two tones, lighter and darker by that share, so it is not one flat brown (Pascal 2026-12-17:
// "it would need some noise texture on the brown"). By eye.
const SOIL_PATCH: f32 = 0.7;
const SOIL_PATCH_TONE: f32 = 0.1;
const SOIL_CLOD: f32 = 0.07;
const SOIL_CLOD_TONE: f32 = 0.06;

// What the soil's colour at `world` is multiplied by for its grain: 1 on average, and 1 where the grain is too
// small to see.
fn soil_grain(world: vec2<f32>, footprint: f32) -> f32 {
    // the two scales turned against each other and the lattice, so neither shows its rows
    let patches = moss_noise(mat2x2<f32>(0.8, 0.6, -0.6, 0.8) * world / SOIL_PATCH, 931u).x - 0.5;
    let clods = moss_noise(mat2x2<f32>(0.34, -0.94, 0.94, 0.34) * world / SOIL_CLOD + 17.0, 932u).x;
    let clod = 2.0 * smoothstep(0.44, 0.56, clods) - 1.0;
    return 1.0
        + 2.0 * patches * SOIL_PATCH_TONE * detail_seen(SOIL_PATCH, footprint)
        + clod * SOIL_CLOD_TONE * detail_seen(SOIL_CLOD, footprint);
}

// How far into a bulb field the ground is rises by this much a metre across an edge between two of its parts
// (`Ground::bulbs`: a third from one part to the next, over the three metres its mean is taken across).
const BULBS_A_METRE: f32 = 1.0 / 9.0;
// The headland's soil ends in the bank's grass in a ragged line: tufts of grass this many metres across grow
// this far into the soil and the soil shows as far into the grass (by eye; Pascal 2026-12-18: "a 2 meter dirt
// perimeter or something fading in to grass").
const SOIL_FRAY: f32 = 0.35;
const SOIL_FRAY_ACROSS: f32 = 0.7;
// The soil reaches this far under the bank's last grass, in metres: the tufts grow shorter towards the soil over
// their last metre, and the grass's own ground showed bare past them as a flat rim (at 0.4 m a rim of a metre).
const SOIL_UNDER_GRASS: f32 = 0.9;
// How wide the gaps between a bed's clumps of tulips are, through which the leaves under them are seen, in metres.
const LEAVES_GAP: f32 = 0.2;

// The ground of a salt marsh under its tufts, `drawn` the drawing's colour there: clumps of salt grass `salt_patch_size`
// across with patches of bare mud between (`salt_mud_share` of it), a clump's edge frayed; where the drawing has a
// drift of sea lavender (bluer than its green) the clumps are flecked lilac. From too far to see a patch, the mean.
fn salt_floor(drawn: vec3<f32>, world: vec2<f32>, footprint: f32) -> vec3<f32> {
    let size = look_salt_patch_size();
    let noise = 0.7 * pasture_noise(world / size, 1791u) + 0.3 * pasture_noise(world / (0.3 * size) + 7.0, 1792u);
    let share = look_salt_mud_share();
    let mud = mix(share, 1.0 - smoothstep(share - 0.04, share + 0.04, noise), detail_seen(0.5 * size, footprint));
    let lavender = smoothstep(-0.12, 0.05, drawn.b - drawn.g);
    let fleck = mix(0.5, smoothstep(0.35, 0.65, pasture_noise(world / 1.3, 1793u)), detail_seen(1.3, footprint));
    let mottle = 1.0 + 0.16 * (pasture_noise(world / 2.1, 1794u) - 0.5) * detail_seen(2.1, footprint);
    let clump = mix(look_salt_grass_colour(), look_salt_lavender_colour(), lavender * fleck) * mottle;
    return mix(clump, look_salt_mud_colour(), mud);
}

// A reed marsh's ground, by eye and measured from the muddy margins and the reed's stems in Pascal's
// `docs/sketches/dutch-landscape-tiles.png` ("Biesbosch-griend", "Vogelkijkhut"): dark wet mud (123, 116, 90), mud
// (150, 134, 112), the straw of last year's reed (177, 159, 103) and (180, 160, 113), and in the pools shallow still
// water over the mud towards the drawing's pond (`#8fb0ad`), so it meets real water without a rim.
const MARSH_WET_MUD: vec3<f32> = vec3<f32>(0.47, 0.435, 0.33);
const MARSH_MUD: vec3<f32> = vec3<f32>(0.575, 0.51, 0.42);
const MARSH_LITTER_GROUND: vec3<f32> = vec3<f32>(0.605, 0.54, 0.395);
const MARSH_STRAW: vec3<f32> = vec3<f32>(0.72, 0.65, 0.45);
const MARSH_STRAW_OLD: vec3<f32> = vec3<f32>(0.605, 0.52, 0.335);
const MARSH_POOL_WATER: vec3<f32> = vec3<f32>(0.485, 0.555, 0.515);
// how wet the mud round a pool is, and where the litter has gone to bare mud (of `marsh_wet`)
const MARSH_MUD_FROM: f32 = 0.52;
// a strand of litter this long and wide, the share of ground its mean covers, and the mud's mottle
const MARSH_STRAND: vec2<f32> = vec2<f32>(0.42, 0.04);
const MARSH_STRAND_COVER: f32 = 0.2;
const MARSH_FINE: f32 = 0.8;
const MARSH_MOTTLE_TONE: f32 = 0.08;
const MARSH_CLUMP: f32 = 4.0;

// How much of the point `bent` is in a lay of straws turned `angle` radians: a smooth noise drawn out to strands.
fn marsh_strands(bent: vec2<f32>, angle: f32, salt: u32, footprint: f32) -> f32 {
    let turned = vec2<f32>(cos(angle) * bent.x + sin(angle) * bent.y, cos(angle) * bent.y - sin(angle) * bent.x);
    let at = pasture_noise(turned / MARSH_STRAND, salt);
    let soft = clamp(footprint / MARSH_STRAND.y, 0.03, 0.25);
    return smoothstep(0.7 - soft, 0.7 + soft, at);
}

fn marsh_ground(fragment: GroundFragment, footprint: f32) -> vec3<f32> {
    let world = fragment.world;
    let marsh = marsh_wet(world, fragment.elevation);
    let wet = marsh.x;
    // litter on the higher ground, mud where it is wetter, lying in clumps and not as one coat; of `fine`, x mottles
    // the ground, y heaps the straw and zw bend its strands, so the strands of one lay are not parallel rules
    let fine = marsh_noise(world / MARSH_FINE, 2111u);
    let mottle = (fine.x - 0.5) * detail_seen(MARSH_FINE, footprint);
    let clump = (marsh.y - 0.5) * detail_seen(MARSH_CLUMP, footprint);
    let muddy = smoothstep(MARSH_MUD_FROM - 0.08, MARSH_MUD_FROM + 0.08, wet + 0.35 * clump);
    var ground = mix(MARSH_LITTER_GROUND, MARSH_MUD, muddy) * (1.0 + 2.0 * mottle * MARSH_MOTTLE_TONE);
    // the crossed strands of last year's reed, in heaps, thinner on the mud
    let seen = detail_seen(MARSH_STRAND.y * 3.0, footprint);
    let lying = (1.0 - 0.7 * muddy) * mix(1.0, mix(0.3, 1.0, smoothstep(0.3, 0.65, fine.y)), detail_seen(MARSH_FINE, footprint));
    var straw = mix(ground, mix(MARSH_STRAW, MARSH_STRAW_OLD, 0.4), MARSH_STRAND_COVER * lying);
    // none under a pool
    if (seen > 0.0 && wet < MARSH_POOL_FROM + 0.02) {
        let bent = world + 0.12 * (fine.zw - 0.5);
        var near = mix(ground, MARSH_STRAW_OLD, marsh_strands(bent, 0.45, 2121u, footprint) * lying);
        near = mix(near, MARSH_STRAW, marsh_strands(bent, -0.75, 2131u, footprint) * lying);
        straw = mix(straw, near, seen);
    }
    ground = straw;
    // the wet mud round a pool, and its shallow still water, the edge a pixel soft
    let slope = max(fwidth_of_wet(footprint), 0.006);
    ground = mix(ground, MARSH_WET_MUD * (1.0 + 2.0 * mottle * MARSH_MOTTLE_TONE),
        smoothstep(MARSH_POOL_FROM - 0.045, MARSH_POOL_FROM - 0.015, wet));
    let pool = smoothstep(MARSH_POOL_FROM - slope, MARSH_POOL_FROM + slope, wet);
    let deep = smoothstep(MARSH_POOL_FROM, MARSH_POOL_FROM + 0.14, wet);
    let water = mix(MARSH_WET_MUD, MARSH_POOL_WATER, 0.45 + 0.55 * deep);
    ground = mix(ground, water, pool);
    // near the edge of the marsh it goes over into the grass beside it, patch by patch
    let inland = fragment.field.z + 0.55 * clump + 0.25 * mottle;
    let grassed = 1.0 - smoothstep(0.55, 0.92, inland);
    if (grassed > 0.0) {
        ground = mix(ground, BANK_GROUND * pasture_tint(world, pasture_place(world), BANK_GROUND, footprint), grassed);
    }
    return ground;
}

// How much `marsh_wet` changes over a pixel `footprint` metres across: its patches change by about a half over half
// a patch.
fn fwidth_of_wet(footprint: f32) -> f32 {
    return 0.5 * footprint / (0.5 * MARSH_PATCH * 0.37);
}

// The stubble of a cut hay meadow is mottled this many metres across by this share, and grained this fine; the straw
// of a windrow lies in strands this long and wide, lighter and darker by that share, and frays its edge by this many
// metres; the side of a windrow away from the light is darker and throws this much shade on the stubble. By eye.
const HAY_MOTTLE: f32 = 1.1;
const HAY_MOTTLE_TONE: f32 = 0.06;
const HAY_GRAIN: f32 = 0.2;
const HAY_GRAIN_TONE: f32 = 0.09;
const HAY_STRAND: vec2<f32> = vec2<f32>(0.32, 0.045);
const HAY_STRAND_TONE: f32 = 0.34;
const HAY_FRAY: f32 = 0.26;
const HAY_SIDE_TONE: f32 = 0.11;
const HAY_SHADE: f32 = 0.86;
const HAY_SHADE_REACH: f32 = 0.22;
// The rows are told apart until a pixel is about this share of what is between two of them.
const HAY_ROWS_SEEN: f32 = 0.6;

// Short straws `size` long and wide at `at`, turned by `angle` radians: -0.5 to 0.5, a smooth noise drawn out.
fn strands(at: vec2<f32>, size: vec2<f32>, angle: f32, salt: u32) -> f32 {
    let turned = vec2<f32>(cos(angle) * at.x + sin(angle) * at.y, cos(angle) * at.y - sin(angle) * at.x);
    return pasture_noise(turned / size, salt) - 0.5;
}

// The ground of a cut hay meadow at `world`, where a pixel is `footprint` metres across.
fn hay_ground(world: vec2<f32>, footprint: f32) -> vec3<f32> {
    let row = hay_windrow(world);
    let stubble = HAY_STUBBLE * (1.0
        + (pasture_patches(world, HAY_MOTTLE, 1813u) - 0.5) * 2.0 * HAY_MOTTLE_TONE * detail_seen(HAY_MOTTLE, footprint)
        + (pasture_patches(world, HAY_GRAIN, 1815u) - 0.5) * 2.0 * HAY_GRAIN_TONE * detail_seen(HAY_GRAIN, footprint));
    let in_row = vec2<f32>(world.x, row.x);
    // two crossing lays of straw, a little off the row's way
    let strand = strands(in_row, HAY_STRAND, 0.14, 1817u) + strands(in_row, HAY_STRAND, -0.22, 1818u);
    // ragged: ends of straw sticking out of the heap
    let fray = (strands(in_row, HAY_STRAND, 0.7, 1819u) + strands(in_row, HAY_STRAND, -0.8, 1820u)) * 0.5 * HAY_FRAY
        * detail_seen(HAY_FRAY, footprint);
    let pixel = max(footprint, 0.04);
    let half_width = 0.5 * HAY_WIDTH + fray;
    // which side of the row is away from the light
    let away = -sign(view.light.y);
    let shaded = 1.0 - smoothstep(half_width - 0.15, half_width + 0.15, abs(row.x - away * HAY_SHADE_REACH));
    // the share of the pixel that is row: a row thinner than a pixel is a paler line and not none
    let cover = clamp((min(half_width, abs(row.x) + 0.5 * pixel) - max(-half_width, abs(row.x) - 0.5 * pixel)) / pixel, 0.0, 1.0);
    let straw = HAY_STRAW * (1.0
        - clamp(2.0 * row.x * away / HAY_WIDTH, -1.0, 1.0) * HAY_SIDE_TONE
        + strand * HAY_STRAND_TONE * 0.5 * detail_seen(HAY_STRAND.y * 2.0, footprint));
    let near = mix(mix(stubble, stubble * HAY_SHADE, shaded), straw, cover);
    // from so far that two windrows run into one, the field's mean
    let mean = mix(HAY_STUBBLE, HAY_STRAW, HAY_WIDTH / HAY_SPACING);
    return mix(mean, near, detail_seen(HAY_ROWS_SEEN * HAY_SPACING, footprint));
}

// An alder carr's ground (`carr_level` in `shader.wgsl`), measured from the sketch: its water brown, darker where it
// is deeper, with a soft grey-olive sheen of the sky on patches of it (it is still: no waves), and the wet black peat
// round a hummock's foot. By eye: how the sheen's patches lie (metres long and across), how fast the level falls per
// metre, which softens a hummock's edge over a pixel, and how ragged the carr's outer edge is.
const CARR_WATER: vec3<f32> = vec3<f32>(0.48, 0.43, 0.30);
const CARR_WATER_DEEP: vec3<f32> = vec3<f32>(0.43, 0.39, 0.265);
const CARR_SHEEN: vec3<f32> = vec3<f32>(0.53, 0.525, 0.40);
const CARR_PEAT: vec3<f32> = vec3<f32>(0.46, 0.40, 0.23);
const CARR_SHEEN_SIZE: vec2<f32> = vec2<f32>(5.0, 2.2);
const CARR_SLOPE: f32 = 0.2;
const CARR_EDGE_ACROSS: f32 = 1.8;
const CARR_EDGE_FRAY: f32 = 0.3;
const CARR_GRAIN: f32 = 0.35;
const CARR_GRAIN_TONE: f32 = 0.12;
const CARR_TUFT: f32 = 1.1;
const CARR_TUFT_TONE: f32 = 0.07;

// The floor of an alder carr at `world`, `share` of which is carr, where a pixel is `footprint` metres across.
fn carr_ground(world: vec2<f32>, footprint: f32, share: f32) -> vec3<f32> {
    let wet = smoothstep(CARR_WET_FROM, CARR_WET_FULL, share);
    let grass = mix(CARR_DAMP, CARR_SEDGE, wet) * (1.0
        + (pasture_noise(world / CARR_TUFT, 2121u) - 0.5) * 2.0 * CARR_TUFT_TONE * detail_seen(CARR_TUFT, footprint)
        + (pasture_noise(world / CARR_GRAIN, 2123u) - 0.5) * 2.0 * CARR_GRAIN_TONE * detail_seen(CARR_GRAIN, footprint));
    // the water's share of the floor, for where the hummocks are too small to see
    let mean = mix(grass, CARR_WATER, 0.52 * wet);
    let seen = detail_seen(0.5 * CARR_HUMMOCK_ACROSS, footprint);
    if (seen <= 0.0) {
        return mean;
    }
    let level = carr_level(world, share);
    let soft = clamp(footprint * CARR_SLOPE, 0.02, 0.3);
    // the hummock: dark wet peat at its foot in places and moss to its very edge in others, its top a little lighter
    var hummock = grass * (0.94 + 0.3 * clamp(level, 0.0, 0.25));
    if (level > -soft && level < 0.05) {
        let bare = smoothstep(0.35, 0.65, pasture_noise(world / CARR_TUFT, 2127u));
        hummock = mix(mix(grass * 0.92, CARR_PEAT, bare), hummock, smoothstep(0.0, 0.05, level));
    }
    // the water: darker along a hummock's foot (its image in the water and its shade), deeper away from the
    // hummocks, a sheen on patches of it
    var water = CARR_WATER;
    if (level < soft) {
        water = mix(water, CARR_WATER_DEEP, smoothstep(0.04, 0.22, -level));
        let patches = pasture_noise(world / CARR_SHEEN_SIZE, 2125u);
        water = mix(water, CARR_SHEEN, smoothstep(0.5, 0.8, patches) * 0.75) * mix(1.0, 0.87, smoothstep(-0.07, 0.0, level));
    }
    let near = mix(water, hummock, smoothstep(-soft, soft, level));
    return mix(mean, near, seen);
}

// The ground near a dike (`Ground::with_dike`, `Ground::rock`'s number): a pasture's own ground, patches and all,
// deeper on the slope (`dike_tone`), over what is there as far as its share says, its edge ragged by a noise.
const DIKE_MARK: i32 = 4;
const DIKE_EDGE_ACROSS: f32 = 2.2;
const DIKE_EDGE_SOFT: f32 = 0.18;

// (`grazed` is the pasture's tint here, worked out already where the ground is a pasture: most of the ground near a
// dike is that and level, and is left as it is.)
fn dike_ground(under: vec3<f32>, grazed: vec3<f32>, fragment: GroundFragment, footprint: f32) -> vec3<f32> {
    let gradient = fragment.cliff.xy;
    let pasture = fragment.shore.z >= 1.0;
    // level: under the least slope that takes a tone, broken up as much as it may be
    let level = length(gradient) * (1.0 + DIKE_NOISE_SHARE) <= DIKE_LEVEL_TO;
    if (fragment.cliff.z <= 0.02 || (pasture && level)) {
        return under;
    }
    var share = 1.0;
    if (fragment.cliff.z < 0.98) {
        let ragged = 0.2 + 0.6 * pasture_patches(fragment.world, DIKE_EDGE_ACROSS, 1765u);
        share = smoothstep(ragged - DIKE_EDGE_SOFT, ragged + DIKE_EDGE_SOFT, fragment.cliff.z);
    }
    var tint = grazed;
    if (!pasture) {
        tint = pasture_tint(fragment.world, pasture_place(fragment.world), BANK_GROUND, footprint);
    }
    var tone = vec3<f32>(1.0);
    if (!level) {
        tone = dike_tone(dike_steep(fragment.world, gradient), gradient);
    }
    return mix(under, BANK_GROUND * tint * tone, share);
}

// The ground of a flower meadow (`Ground::with_meadow`, `Ground::rock`'s number): painted whole, over the drawing's
// one green, dark between the stems near by and the meadow's mean from where they are not seen (`MEADOW_MEAN`), in the
// patches the grass has too (`meadow_patches`). Its edge is where its share is about a half, ragged by a noise, so no
// step of the mesh shows against other ground.
const MEADOW_MARK: i32 = 8;
const MEADOW_EDGE_ACROSS: f32 = 1.6;
const MEADOW_EDGE_SOFT: f32 = 0.16;

fn meadow_ground(under: vec3<f32>, drawn: vec3<f32>, fragment: GroundFragment, footprint: f32) -> vec3<f32> {
    let ragged = 0.2 + 0.6 * pasture_patches(fragment.world, MEADOW_EDGE_ACROSS, 1807u);
    // (not over the drawing's path and its line, which are redder than green)
    let share = smoothstep(ragged - MEADOW_EDGE_SOFT, ragged + MEADOW_EDGE_SOFT, fragment.cliff.z)
        * (1.0 - smoothstep(-0.01, 0.045, drawn.r - drawn.g));
    if (share <= 0.0) {
        return under;
    }
    let grain = (pasture_noise(fragment.world / MEADOW_GRAIN, 1811u) - 0.5) * 2.0 * MEADOW_GRAIN_TONE
        * detail_seen(MEADOW_GRAIN, footprint);
    let near = MEADOW_UNDER * (1.0 + grain);
    let ground = mix(MEADOW_MEAN, near, detail_seen(MEADOW_TUFT_SEEN, footprint));
    return mix(under, ground * meadow_patches(fragment.world, footprint), share);
}

// The ground of a heath and round it (`Ground::with_heath`, `Ground::rock`'s number): `heath_colour` over the drawing
// where its colour is a heath's: its buff fill, redder than green, or its drifts' mauve, and not the lighter cream of
// sand or a path, nor where the mesh has bare sand (a shaded slope of which is no lighter than heath). So it ends where the drawing's heath ends, its edge ragged by looking a little off its place, not in
// the metre steps of the mesh's triangles. The drifts of heather are told by how much bluer their mauve is than the
// fill. A height's box and figures are painted over.
const HEATH_MARK: i32 = 12;
const HEATH_EDGE_ACROSS: f32 = 2.2;
const HEATH_EDGE_RAGGED: f32 = 0.06;

fn heath_ground(under: vec3<f32>, drawn: vec3<f32>, fragment: GroundFragment, footprint: f32, ground_normal: vec3<f32>) -> vec3<f32> {
    let margin = drawn.r - drawn.g;
    // ragged only where there is an edge to make ragged: well inside a heath the noise changes nothing
    var ragged = 0.0;
    if ((margin > -0.035 && margin < 0.05) || fragment.bare_sand.x > 0.02) {
        ragged = (pasture_patches(fragment.world, HEATH_EDGE_ACROSS, 1907u) - 0.5) * HEATH_EDGE_RAGGED;
    }
    let cream = smoothstep(0.74, 0.80, drawn.g) * (1.0 - smoothstep(0.68, 0.74, drawn.b));
    // a height's white box and its grey figures, which a heath's colours are never as grey as
    let grey = (1.0 - smoothstep(0.02, 0.045, abs(drawn.r - drawn.g))) * (1.0 - smoothstep(0.07, 0.12, abs(drawn.g - drawn.b)));
    let sand = smoothstep(0.15, 0.65, fragment.bare_sand.x + 4.0 * ragged);
    let share = max(smoothstep(0.0, 0.035, margin + ragged) * (1.0 - cream), grey) * (1.0 - sand);
    if (share <= 0.0) {
        return under;
    }
    let drift = smoothstep(-0.17, -0.03, drawn.b - drawn.g) * (1.0 - smoothstep(0.72, 0.82, drawn.b));
    let slope = -ground_normal.xy / max(ground_normal.z, 0.2);
    return mix(under, heath_colour(fragment.world, drift, slope, footprint), share);
}

// A rock's drawn ground without the drawing's contour lines and their heights: its `fill` in the drawing's own shade of
// the slope. Kept as drawn: a path, what is greener than the fill (the grass beside it), sand, and the low ground by the sea, where the shore's rim and the foot of the cliff are.
fn rock_unmarked(colour: vec3<f32>, fill: vec3<f32>, fragment: GroundFragment) -> vec3<f32> {
    let red_to_green = fill.r / fill.g;
    let not_grass = smoothstep(red_to_green - 0.07, red_to_green - 0.04, colour.r / max(colour.g, 0.01));
    let whole = not_grass * (1.0 - smoothstep(0.1, 0.4, fragment.shore.w)) * (1.0 - fragment.bare_sand.y)
        * smoothstep(1.0, 3.0, fragment.elevation);
    return mix(colour, drawn_shade(fill, fragment.cliff.xy), whole);
}

// How steep ground is where the drawing begins to have heights on it, and where it surely has.
const MARKED_SLOPE: vec2<f32> = vec2<f32>(0.02, 0.05);
// How much redder than the grass a contour's brown makes it, beyond half of how much bluer (both against its green), from a
// line far thinner than a pixel on: the grey line round the land is bluer more than it is redder.
const CONTOUR_BROWN: vec2<f32> = vec2<f32>(0.005, 0.03);

// How much of a pasture's `colour` at `fragment` is a contour or a height of the drawing, where its grass should be
// `shaded`: a contour's brown anywhere, and on a slope above the water's banks a height's box and figures, bluer than the grass. The drawing's other lines
// (the land's edge, a ditch's bank, a wood's, the thin ones between tiles) are grey or green and stay, as a path does.
fn pasture_marked(colour: vec3<f32>, shaded: vec3<f32>, fragment: GroundFragment, in_pasture: f32) -> f32 {
    let change = colour.rb / max(colour.g, 0.01) - shaded.rb / shaded.g;
    let brown = smoothstep(CONTOUR_BROWN.x, CONTOUR_BROWN.y, change.x - 0.5 * change.y);
    let height = smoothstep(0.02, 0.06, change.y) * smoothstep(-0.03, 0.0, change.x)
        * smoothstep(MARKED_SLOPE.x, MARKED_SLOPE.y, length(fragment.cliff.xy)) * smoothstep(0.5, 1.0, fragment.elevation);
    return max(brown, height) * smoothstep(0.8, 1.0, in_pasture) * (1.0 - smoothstep(0.0, 0.1, fragment.shore.w));
}

// A `fill` of the drawing in the drawing's own shade of a slope (`hill_overlay` of the tiles' `shading.rs`).
fn drawn_shade(fill: vec3<f32>, gradient: vec2<f32>) -> vec3<f32> {
    let normal = normalize(vec3<f32>(-gradient, 1.0));
    let brightness = dot(normal, DRAWN_LIGHT) - DRAWN_LIGHT.z;
    let strength = DRAWN_SHADE_MOST * saturate((abs(brightness) - DRAWN_SHADE_FROM) / (DRAWN_SHADE_FULL - DRAWN_SHADE_FROM));
    return mix(fill, vec3<f32>(select(0.0, 1.0, brightness > 0.0)), strength);
}

// The drawn ground with what the drawing does not have on it: grass, a footing, a bulb field's leaves and paths, the wheel
// tracks of a crop's tramlines, their edge softened over a pixel (`footprint`, metres) and fading to their mean where a track is
// narrower than one. `steepness` is how fast the distance to a tramline changes per metre of ground: about 1,
// but many times that across a triangle of the mesh whose corners lie on two sides of the turn between two
// lines, from far one way to far the other, where the distance is not a distance and no track is drawn.
fn grown_and_built(colour: vec3<f32>, fragment: GroundFragment, footprint: f32, steepness: f32, ground_normal: vec3<f32>) -> vec3<f32> {
    // a crop's ground (`Ground::with_crop`): its own colour, gold where the wheat stands and paler where it is
    // cut, in place of the drawing's fill and its lines between tiles, with its drill rows and streaks
    let crop = has(LOOK_CROP) && fragment.bed_direction >= f32(CROP_SAMPLE);
    var drawn = colour;
    if (crop) {
        let harvested = fragment.bed_direction >= f32(CROP_SAMPLE + CROP_HARVESTED);
        let long = bed_lie(fragment.bed_direction % f32(CROP_HARVESTED), ROW_DIRECTIONS);
        drawn = select(CROP_GROUND, STUBBLE_GROUND, harvested)
            * crop_streaks(fragment.world, long, footprint, harvested)
            * crop_rows(fragment.world, long, footprint);
        if (!harvested) {
            drawn *= wheat_light(fragment.world, footprint);
        }
    }
    // a pasture's patches, on its drawn ground and on a bulb field's bank of the same grass
    var pasture = vec3<f32>(1.0);
    let in_pasture = max(fragment.shore.z, 0.0);
    let in_damp = max(-fragment.shore.z, 0.0);
    if (has(LOOK_PASTURE) && in_pasture > 0.0) {
        pasture = mix(pasture, pasture_tint(fragment.world, pasture_place(fragment.world), BANK_GROUND, footprint), in_pasture);
    }
    // the drawing's lines between two pastures go where its grass is seen: the sketches have a line round the land only
    let plain = in_pasture * detail_seen(PASTURE_TUFT_SEEN, footprint);
    let toned = drawn * mix(grass_tone(colour), vec3<f32>(1.0), max(in_pasture, select(0.0, 1.0, crop)));
    var unmarked = toned;
    if (has(LOOK_PASTURE) && in_pasture > 0.0 && plain < 1.0) {
        let shaded = drawn_shade(BANK_GROUND, fragment.cliff.xy);
        unmarked = mix(toned, shaded, pasture_marked(drawn, shaded, fragment, in_pasture));
    }
    var mossy = mix(unmarked, BANK_GROUND, plain) * pasture;
    // a salt marsh's floor (`Ground::with_salt_marsh`): its grass in clumps, bare mud between, the drifts of sea
    // lavender the drawing has as a soft lilac in the clumps
    if (has(LOOK_SALT_MARSH) && fragment.rock == 0.0 && fragment.cliff.z > 0.0) {
        mossy = mix(mossy, salt_floor(colour, fragment.world, footprint), fragment.cliff.z);
    }
    // chalk downland: the drawing's khaki, its tile lines and contours, give way to the sward's patches. A path's cream
    // is far bluer than grass and stays.
    // (not on the face far steeper than a tongue of turf holds: the edge of the bare is soft over a slope or so)
    if (has(LOOK_CHALK) && (i32(fragment.rock) & 3) == CHALK_ROCK && length(fragment.cliff.xy) < ROCKS[CHALK_ROCK - 1].brow.x + CHALK_HANG + 2.0) {
        // (and over the brow's tongues, where the drawing has its bare cream already)
        // on the brow's slope nothing of the drawing is left, however far
        let steep = smoothstep(0.7, 0.85, length(fragment.cliff.xy));
        let unmarked = rock_unmarked(colour, DOWNLAND_GROUND, fragment);
        let turf = max(1.0 - smoothstep(0.45, 0.55, unmarked.b), steep);
        let flat_ground = mix(unmarked * grass_tone(unmarked), DOWNLAND_GROUND, max(detail_seen(DOWNLAND_PATCH, footprint), steep));
        let tint = downland_tint(fragment.world, downland_place(fragment.world), DOWNLAND_GROUND, footprint);
        mossy = mix(mossy, flat_ground * tint, turf);
    }
    // a cut hay meadow, painted whole: over the drawing's fill, its wavy strokes, its contours and their heights. In the
    // metre along its edge the drawing's darker line stays, which is the field's side
    if (has(LOOK_HAY) && fragment.field.x > 0.0) {
        let meadow = smoothstep(0.3, 0.7, fragment.field.x)
            * max(smoothstep(0.6, 0.7, colour.g), smoothstep(0.9, 1.0, fragment.field.x));
        mossy = mix(mossy, hay_ground(fragment.world, footprint), meadow);
    }
    // an alder carr's floor, over whatever the drawing has there but a path or sand, which are redder than green
    if (has(LOOK_CARR) && fragment.field.y > 0.0) {
        let ragged = (pasture_noise(fragment.world / CARR_EDGE_ACROSS, 2120u) - 0.5) * CARR_EDGE_FRAY;
        let carr = smoothstep(0.06, 0.4, fragment.field.y + ragged) * smoothstep(0.0, 0.08, fragment.field.y)
            * (1.0 - smoothstep(-0.01, 0.045, colour.r - colour.g));
        mossy = mix(mossy, carr_ground(fragment.world, footprint, fragment.field.y), carr);
    }
    // an orchard's floor, painted whole over the drawing's fill and its lines
    if (has(LOOK_ORCHARD) && fragment.field.w > 0.0) {
        let orchard = min(fragment.field.w / ORCHARD_LEAST, 1.0);
        let closeness = clamp((fragment.field.w / orchard - ORCHARD_LEAST) / (1.0 - ORCHARD_LEAST), 0.0, 1.0);
        mossy = mix(mossy, orchard_ground(fragment.world, orchard_away(closeness), footprint), orchard);
    }
    // damp grassland, painted whole where its grass is seen, so the drawing's flecks and the lines between its tiles
    // go, and in its patches; not over a path, which is redder than green
    if (has(LOOK_DAMP) && in_damp > 0.0) {
        let green = 1.0 - smoothstep(-0.03, 0.01, colour.r - colour.g);
        let whole = in_damp * green * detail_seen(DAMP_BLADES_SEEN, footprint);
        mossy = mix(mossy, DAMP_GROUND, whole) * mix(vec3<f32>(1.0), damp_tint(fragment.world, footprint), in_damp * green);
    }
    // a dike's ground is a pasture's, over the drawing's stripes and contour lines
    if (has(LOOK_DIKE) && i32(fragment.rock) == DIKE_MARK) {
        mossy = dike_ground(mossy, pasture, fragment, footprint);
    }
    if (has(LOOK_MEADOW) && i32(fragment.rock) == MEADOW_MARK) {
        mossy = meadow_ground(mossy, colour, fragment, footprint);
    }
    // the wind's gusts over what grass there is (not a path's earth, which is redder than green)
    let meadow_marked = i32(fragment.rock) == MEADOW_MARK || i32(fragment.rock) == DIKE_MARK;
    let grassy = max(max(in_pasture, in_damp), select(0.0, fragment.cliff.z, meadow_marked))
        * (1.0 - smoothstep(-0.01, 0.045, colour.r - colour.g));
    if (grassy > 0.0) {
        mossy *= mix(vec3<f32>(1.0), grass_light(fragment.world), min(grassy, 1.0));
    }
    // a heath's ground, over the drawing's flat fill, its tile lines and its contours
    if (has(LOOK_HEATH) && i32(fragment.rock) == HEATH_MARK) {
        mossy = heath_ground(mossy, colour, fragment, footprint, ground_normal);
    }
    // a path through grass: the drawing's fill and its line are redder than green and grass is not
    let trodden = fragment.shore.w * smoothstep(-0.01, 0.045, colour.r - colour.g) * (1.0 - fragment.bare_sand.y)
        * select(1.0, 0.0, (i32(fragment.rock) & 3) != 0);
    if (has(LOOK_PATH) && trodden > 0.0) {
        mossy = mix(mossy, PATH_EARTH * mix(1.0, soil_grain(fragment.world, footprint), 0.4), trodden);
    }
    if (has(LOOK_BOG) && fragment.moss > 0.0) {
        // on the moss, its folds lit from their own smooth slope in place of the mesh's facets
        let folds = moss_folds(fragment.world);
        let smooth_normal = normalize(vec3<f32>(-folds, 1.0));
        // under the moss's soft edge the drawing's bog shows, whose red dots of sphagnum (`#c2603f`, the tiles'
        // `bog.rs`) came through as red specks along a path, a pool and the bog's edge (Pascal 2026-12-16): there they
        // take the bog's own fill (`#a8845e`). Its edge stays soft, or the path's samples show as a staircase.
        // a texel blurs a dot into the fill, so its share is how much redder it is (red less green: 0.14 the fill,
        // 0.385 a dot), and that share of a dot is taken back out
        let dot = clamp((colour.r - colour.g - 0.14) / 0.245, 0.0, 1.0);
        let under = colour - dot * (vec3<f32>(0.761, 0.376, 0.247) - vec3<f32>(0.659, 0.518, 0.369));
        mossy = mix(under, moss_colour(fragment.world, footprint, smooth_normal, bog_palette()), fragment.moss);
    }
    // a wood's floor: the same texture in the floor's colours, lit the same smooth way; its ground is not raised
    if (has(LOOK_FLOOR) && fragment.floor > 0.0) {
        let smooth_normal = normalize(vec3<f32>(-moss_folds(fragment.world), 1.0));
        mossy = mix(mossy, moss_colour(fragment.world, footprint, smooth_normal, floor_palette()), fragment.floor);
    }
    // a reed marsh, painted whole in place of the drawing; at its edge to other land it goes over into the grass
    if (has(LOOK_REED_MARSH) && fragment.field.z > 0.0) {
        let marsh = smoothstep(0.02, 0.3, fragment.field.z);
        mossy = mix(mossy, marsh_ground(fragment, footprint), marsh);
    }
    // a strand of shale, shingle and weed under the wood's edge along a sheltered creek of the sea, over its floor
    // (on sand it is a wall's shingle, which `dry_sand` has painted)
    if (has(LOOK_STRAND) && fragment.shore.x > 0.0) {
        mossy = mix(mossy, strand(fragment.world, footprint), fragment.shore.x * (1.0 - fragment.bare_sand.y));
    }
    // (on dry sand `dry_sand` has painted the grass, ragged)
    let grown = mix(mossy, GRASS_GROUND * grass_tone(GRASS_GROUND), fragment.grass * (1.0 - fragment.bare_sand.y) * GRASS_GROUND_MOST);
    let distance = (2.0 * fragment.tramline - 1.0) * TRAMLINE_TOLD;
    let off_the_track = abs(abs(distance) - 0.5 * TRAMLINE_TRACKS) - 0.5 * TRACK_WIDTH;
    let in_the_track = clamp(0.5 - off_the_track / max(footprint, 0.001), 0.0, 1.0)
        * min(1.0, TRACK_WIDTH / max(footprint, 0.001))
        * select(0.0, 1.0, steepness < 3.0);
    let tracked = mix(grown, SOIL, in_the_track);
    // ground with no bulb field at or round it: nothing below would change it, and its noises are not free
    if (!has(LOOK_BULBS) || fragment.bulbs <= 0.0) {
        return mix(tracked, FOOTING, fragment.footing_and_rain.x);
    }
    // a bulb field (Pascal 2026-12-18, his sketch: the beds, a strip of bare soil, the grass of the bank, the
    // ditch). The tiles say where its bank, its headland and its planted beds are and which way the beds lie
    // (`Ground::bulbs`, `Ground::bed_direction`); each part's edge is a pixel soft. On the bank grass, over the
    // drawing's stripes, which lie one way over the whole map and not as the field does.
    // (never softer than the third between two parts: from so far that a pixel is wider than a part, ground that
    // is no bulb field at all was a little of the bank's grass)
    let level_a_pixel = min(BULBS_A_METRE * max(footprint, 0.001), 1.0 / 3.0);
    // The bank's grass ends at the tile's edge, where the drawing's stripes do. It is a pasture's colour, so it
    // meets a pasture in no line; a fade into the ground beside put its green under the ditch's water too.
    let on_the_bank = clamp(0.5 + (fragment.bulbs - 1.0 / 6.0) / level_a_pixel, 0.0, 1.0);
    let banked = mix(tracked, BANK_GROUND * pasture, on_the_bank);
    // the headland: bare soil, its edge to the grass frayed
    let fray = (moss_noise(fragment.world / SOIL_FRAY_ACROSS, 933u).x - 0.5) * 2.0 * SOIL_FRAY * BULBS_A_METRE
        * detail_seen(SOIL_FRAY_ACROSS, footprint);
    let on_the_soil = clamp(0.5 + (fragment.bulbs + fray - 0.5 + SOIL_UNDER_GRASS * BULBS_A_METRE) / level_a_pixel, 0.0, 1.0);
    let lie = bed_lie(fragment.bed_direction, BED_DIRECTIONS);
    // (a groove a quarter of the way wide, about a mean of a quarter of its darkening, so from far the soil keeps
    // its tone)
    let groove = smoothstep(0.5, 1.0, sin(dot(fragment.world, lie) * 6.2831853 / FURROW_APART));
    let furrow = (0.2 - groove) * FURROW_TONE * detail_seen(FURROW_APART, footprint);
    let soil = BED_SOIL * (soil_grain(fragment.world, footprint) + furrow);
    let headland = mix(banked, soil, on_the_soil);
    // the beds: each has its colour as far as a bed is seen, and from further the field is the mean of them.
    // In a bed, where the gaps between its tulips are seen (`LEAVES_GAP`) and the view looks between their
    // stems, the green of their leaves; seen from above a bed is its flowers, which stand edge on to that view
    // and are not drawn, so there it is their colour, broken by the leaves seen between the heads. Along each edge
    // between two beds a narrow green line, as far as it is seen, with the shadow of the bed on the sun's side on
    // it: a bed is a block as tall as its tulips, and its top's shadow falls that height over the sun's height away
    // from its edge
    let planted = clamp(0.5 + (fragment.bulbs - 5.0 / 6.0) / level_a_pixel, 0.0, 1.0);
    let beds = bed_across(fragment.world, lie, BED_WIDTH);
    let from_an_edge = (beds - round(beds)) * BED_WIDTH;
    let heads = mix(BED_MEAN, BED_COLOURS[bed_number(beds, BED_COUNT)], detail_seen(BED_WIDTH, footprint));
    let gap = smoothstep(0.44, 0.56, moss_noise(fragment.world / BED_HEADS_ACROSS, 934u).x);
    let flowers = mix(heads, BED_LINE, mix(BED_LEAVES_SHOW, gap * 2.0 * BED_LEAVES_SHOW,
        detail_seen(BED_HEADS_ACROSS, footprint)));
    let down = abs(normalize(view.position.xyz - vec3<f32>(fragment.world, fragment.elevation)).z);
    let between_the_stems = (1.0 - smoothstep(LEAVES_SEEN_BELOW, LEAVES_HIDDEN_ABOVE, down))
        * detail_seen(LEAVES_GAP, footprint);
    // the ground between the stems is under the leaves, in their shade but near the bed's edge on the sun's side
    let leaves = TULIP_LEAVES * in_the_bed_shade(bed_sunlit(beds, BED_WIDTH, BED_PATH, lie, TULIPS_HEIGHT));
    let bed = mix(flowers, leaves, between_the_stems);
    let on_a_path = clamp(0.5 + (0.5 * BED_PATH - abs(from_an_edge)) / max(footprint, 0.001), 0.0, 1.0)
        * detail_seen(BED_PATH, footprint);
    let shadow_reach = TULIPS_HEIGHT * dot(view.light.xy, lie) / max(view.light.z, 0.05);
    let in_the_shadow = clamp(0.5 + (abs(from_an_edge + shadow_reach) - 0.5 * BED_PATH) / max(footprint, 0.02), 0.0, 1.0);
    var grain = 0.0;
    if (on_a_path > 0.0) {
        grain = (moss_noise(fragment.world / BED_LINE_BLADES, 935u).x - 0.5) * detail_seen(BED_LINE_BLADES, footprint);
    }
    let path = BED_LINE * (1.0 + 2.0 * grain * BED_LINE_GRAIN) * mix(vec3<f32>(1.0), view.ground.yzw, in_the_shadow);
    let with_paths = mix(headland, mix(bed, path, on_a_path), planted);
    return mix(with_paths, FOOTING, fragment.footing_and_rain.x);
}

// Sphagnum colour and fine relief over the bog's continuous ground mesh. The colour uses larger patches.
const HUMMOCK_ACROSS: f32 = 1.6;
// Neighbouring hummocks share a colour patch. Their smaller relief still catches the light.
const MOSS_PATCH_ACROSS: f32 = 8.0;
// a raised bog's patches of rust and olive sphagnum: smaller than a wood floor's, with still smaller ones mixed in (by
// eye from the "Hoogveen" sketch, where the two lie in hummocks a few metres across)
const BOG_PATCH_ACROSS: f32 = 4.5;
const BOG_PATCH_FINE: f32 = 1.6;
const BOG_PATCH_FINE_SHARE: f32 = 0.45;
const BOG_PATCH_SHARP: f32 = 1.25;
const BOG_SHOOTS: vec3<f32> = vec3<f32>(0.55, 0.54, 0.29);
// the drawing's peat water (the tiles' `kinds/bog.rs`, `#65594c`), which a bog's pool is painted in place of with the
// look's `bog_pool_colour`; and how much darker the water is in under its bank, which it mirrors (by eye)
const DRAWN_PEAT_WATER: vec3<f32> = vec3<f32>(0.396, 0.349, 0.298);
const BOG_POOL_UNDER_BANK: f32 = 0.16;
const MOTTLE_ACROSS: f32 = 0.35;
const HUMMOCK_TALL: f32 = 0.28;
// how far from straight up the moss's relief is lit from, in radians
const MOSS_LIGHT_LEAN: f32 = 0.68;
// the least light a side of the moss turned from the light keeps, before the gamma (by eye)
const MOSS_SHADE_FLOOR: f32 = 0.25;
// The moss's colours and its brightness are the look's (`water.look`, "the moss of a bog"), set live by MCP.


// Smooth noise from 0 to 1 at `at` (in cells), and how fast it rises east and north per cell.
fn moss_noise(at: vec2<f32>, salt: u32) -> vec3<f32> {
    let cell = floor(at);
    let within = at - cell;
    let eased = within * within * (3.0 - 2.0 * within);
    let eased_slope = 6.0 * within * (1.0 - within);
    let corner = vec2<i32>(cell);
    let a = moss_hash(corner, salt);
    let b = moss_hash(corner + vec2<i32>(1, 0), salt);
    let c = moss_hash(corner + vec2<i32>(0, 1), salt);
    let d = moss_hash(corner + vec2<i32>(1, 1), salt);
    let twist = a - b - c + d;
    return vec3<f32>(
        a + (b - a) * eased.x + (c - a) * eased.y + twist * eased.x * eased.y,
        eased_slope.x * ((b - a) + twist * eased.y),
        eased_slope.y * ((c - a) + twist * eased.x),
    );
}

// How far up between a hollow (0) and a hummock's top (1) the moss at `world` is, and how fast that rises east and
// north per metre: two scales of noise, so the hummocks are not a grid.
fn moss_rise(world: vec2<f32>) -> vec3<f32> {
    // the two scales turned against each other and the lattice, so no hummock has a straight side along it
    let first_turn = mat2x2<f32>(0.8, 0.6, -0.6, 0.8);
    let second_turn = mat2x2<f32>(0.34, -0.94, 0.94, 0.34);
    let broad = moss_noise(first_turn * world / HUMMOCK_ACROSS, 811u);
    let small = moss_noise(second_turn * world / (0.45 * HUMMOCK_ACROSS) + 31.0, 812u);
    // a slope back in the world's axes is the turn's transpose times it
    return vec3<f32>(
        0.65 * broad.x + 0.35 * small.x,
        0.65 * (transpose(first_turn) * broad.yz) / HUMMOCK_ACROSS
            + 0.35 * (transpose(second_turn) * small.yz) / (0.45 * HUMMOCK_ACROSS),
    );
}

// The colours one ground paints the moss texture in: a bog's sphagnum (`look_moss_*`) or a wood's floor (`look_floor_*`,
// Pascal 2026-12-16: "what you made is good for forest floor"), each set in `water.look`.
struct MossPalette {
    top: vec3<f32>,
    top_light: vec3<f32>,
    hollow: vec3<f32>,
    wet: vec3<f32>,
    crease: vec3<f32>,
    brightness: f32,
    // how many metres across its broad patches are, and the smaller patches mixed into them, and their share in
    // the mix (0 for none: a wood's floor has the broad ones only)
    patch_across: f32,
    patch_fine: f32,
    patch_fine_share: f32,
    // the colour of the short shoots that tint its mat (`moss_mat`; a bog's `bog_mat`)
    shoots: vec3<f32>,
}

fn bog_palette() -> MossPalette {
    return MossPalette(look_moss_top_colour(), look_moss_top_light_colour(), look_moss_hollow_colour(),
                       look_moss_wet_colour(), look_moss_crease_colour(), look_moss_brightness(),
                       BOG_PATCH_ACROSS, BOG_PATCH_FINE, BOG_PATCH_FINE_SHARE,
                       BOG_SHOOTS);
}

fn floor_palette() -> MossPalette {
    return MossPalette(look_floor_top_colour(), look_floor_top_light_colour(), look_floor_hollow_colour(),
                       look_floor_wet_colour(), look_floor_crease_colour(), look_floor_brightness(),
                       MOSS_PATCH_ACROSS, 0.0, 0.0, vec3<f32>(0.49, 0.57, 0.27));
}

// Broad rust and olive patches carry the colour at map distance; smaller variations follow the relief.
fn moss_tone(world: vec2<f32>, rise: f32, mottle: f32, footprint: f32, palette: MossPalette) -> vec3<f32> {
    var broad: f32;
    if (palette.patch_fine_share > 0.0) {
        // a bog's patches are small and ragged, as the sketch's sienna and olive are mixed: the broad ones turned
        // off the lattice, and smaller ones turned the other way mixed in. Their mean has less spread than one noise,
        // which is put back.
        let turned = moss_noise(mat2x2<f32>(0.8, 0.6, -0.6, 0.8) * world / palette.patch_across, 815u).x;
        let fine = moss_noise(mat2x2<f32>(0.34, -0.94, 0.94, 0.34) * world / palette.patch_fine + 7.0, 817u).x;
        let share = palette.patch_fine_share * detail_seen(palette.patch_fine, footprint);
        broad = 0.5 + (mix(turned, fine, share) - 0.5) * BOG_PATCH_SHARP;
    } else {
        broad = moss_noise(world / palette.patch_across, 815u).x;
    }
    let top = smoothstep(0.32, 0.72, mix(broad, rise, 0.18));
    let wet = 1.0 - smoothstep(0.25, 0.4, rise);
    let hummock = mix(palette.top, palette.top_light, mottle);
    let hollow = mix(palette.hollow, palette.wet, wet) * (0.96 + 0.08 * mottle);
    return mix(hollow, hummock, top);
}

// The grain of a bog's moss heads seen near (a sphagnum head is 1 to 2 cm; a grain stands for a few), and how much
// lighter or darker a grain is at most, faded to none where a pixel is wider than a grain.
const GRAIN_ACROSS: f32 = 0.03;
const GRAIN_TONE: f32 = 0.09;
// Small groups of pale growing tips break up a cushion's surface at walking and pool scale.
const MOSS_TIP_CELL: f32 = 0.14;

// how many metres the drawing's soft edge of a pool is across (its pictures' texels), which a pool's crisp edge is
// softened over in pixels; and how dark the wet sphagnum of a bog pool's rim is against the hollows' (by eye)
const POOL_EDGE_SOFT: f32 = 2.0;
const BOG_POOL_FEATHER: f32 = 0.09;
const POOL_RIM_DARK: f32 = 0.85;
// the fray of a bog pool's edge: small bays and tufts where the moss and the grass grow out into the water (Pascal's
// photograph of a ven in the Peel, 2026-12-15), two octaves of noise this many metres across moving the edge up the
// drawing's soft edge by this much of its ramp. By eye.
const POOL_FRAY_ACROSS: f32 = 1.4;
const POOL_FRAY: f32 = 0.8;

// The moss's surface in light and shade: the hummocks' and domes' slopes, and over them the heads of the moss as a pile
// of round heads, one in a lattice cell this many metres across (a sphagnum head is 1 to 2 cm), its radius a share of
// the cell between the two numbers, lit out to this share of its radius, its top this much lighter and its rim and the
// gaps between heads this much darker (by eye, from Pascal's references of a moss carpet, 2026-12-15). Lit as the bare sand's ripples are
// (`ripple_light`): the beam on the face over the beam on level ground, the sky lighting both alike.
const TIP_ACROSS: f32 = 0.018;
const HEAD_SMALLEST: f32 = 0.6;
const HEAD_LARGEST: f32 = 0.85;
const HEAD_LIT_TO: f32 = 0.5;
const HEAD_TOP_LIGHT: f32 = 1.04;
const HEAD_GAP_DARK: f32 = 0.88;
// The lobes in the moss mat (`moss_lobes`): the large ones a lattice of this many metres a cell, their height this
// share of a cell, the small ones this share of their size,
// and a crease this much darker (by eye, from
// Pascal's references of a moss carpet and a moss texture's maps).
const LOBE_ACROSS: f32 = 0.36;
const LOBE_TALL: f32 = 0.13;
const LOBE_SHRINK: f32 = 0.42;
// how soft the join of two lobes is, in cells of height, and their radius as a share of a cell
const LOBE_BLEND: f32 = 0.11;
const LOBE_SMALLEST: f32 = 0.7;
// at most a cell: `lobe_layer` looks at the cells round the point's and no further
const LOBE_LARGEST: f32 = 1.0;
const LOBE_CREASE_DARK: f32 = 0.96;
// how much of the creases' own colour (`look_moss_crease_colour`) they take
const LOBE_CREASE_GREEN: f32 = 0.18;
// how much a head's own roundness leans the light on it, and how much lighter or darker one head is than the next
// (the speckle of a moss carpet: some heads catch the light, some lie lower; Pascal's references, 2026-12-15:
// "the height and colors are good, just texture is off")
const HEAD_ROUND: f32 = 0.3;
const HEAD_SPECKLE: f32 = 0.1;

// One layer of fine round lobes painted into the moss mat.
fn lobe_layer(world: vec2<f32>, across: f32, turn: mat2x2<f32>, salt: u32) -> vec3<f32> {
    let at = turn * world / across + 13.0;
    let home = floor(at);
    // the level mat between the lobes takes part as a lobe of no height, so a lobe with none overlapping it sinks
    // into the mat and its foot draws no line (Pascal 2026-12-16: the arcs)
    var weights = 1.0;
    var weighted_share = 0.0;
    var weighted_slope = vec2<f32>(0.0);
    // a lobe's middle is in its own cell and its radius at most a cell (`LOBE_LARGEST`), so only the cells round the
    // point's can reach it: the 5 by 5 this looked at were 16 cells that never did, two thirds of a bog's ground
    for (var east = -1; east <= 1; east++) {
        for (var north = -1; north <= 1; north++) {
            let cell = home + vec2<f32>(f32(east), f32(north));
            let corner = vec2<i32>(cell);
            let bits = bitcast<u32>(corner.x) * 1597334677u ^ bitcast<u32>(corner.y) * 3812015801u ^ salt * 2798796415u;
            var value = (bits ^ (bits >> 16u)) * 2246822519u;
            value = (value ^ (value >> 13u)) * 3266489917u;
            value = value ^ (value >> 16u);
            let middle = cell + vec2<f32>(f32(value & 1023u), f32((value >> 10u) & 1023u)) / 1024.0;
            let radius = mix(LOBE_SMALLEST, LOBE_LARGEST, f32(value >> 22u) / 1024.0);
            let out = (at - middle) / radius;
            let inside = 1.0 - dot(out, out);
            if (inside > 0.0) {
                // a bell, level at its top and at its foot, so two overlapping meet in a soft fold (Pascal
                // 2026-12-16: "bit smoother bumps"); a sphere's cap was steep at its foot and drew a dark arc there
                let share = inside * inside;
                let height = LOBE_TALL * radius * share;
                let weight = exp(height / LOBE_BLEND);
                weights += weight;
                weighted_share += weight * share;
                weighted_slope += weight * (-4.0 * LOBE_TALL * inside * out);
            }
        }
    }
    return vec3<f32>(weighted_share / weights, transpose(turn) * (weighted_slope / weights));
}

// The lobes in the moss mat at `world`: a layer of large round lobes and over it one of small ones, each layer left out
// where a pixel is wider than its lobes (`footprint`). In x how high the point is up them (0 in a crease), in yz the
// slope.
fn moss_lobes(world: vec2<f32>, footprint: f32) -> vec3<f32> {
    let large_seen = detail_seen(LOBE_ACROSS, footprint);
    let small_seen = detail_seen(LOBE_ACROSS * LOBE_SHRINK, footprint);
    var lobes = vec3<f32>(1.0, 0.0, 0.0);
    if (large_seen > 0.0) {
        let large = lobe_layer(world, LOBE_ACROSS, mat2x2<f32>(0.28, 0.96, -0.96, 0.28), 841u);
        lobes = vec3<f32>(mix(1.0, large.x, large_seen), large.yz * large_seen);
        if (small_seen > 0.0) {
            let small = lobe_layer(world, LOBE_ACROSS * LOBE_SHRINK, mat2x2<f32>(0.96, -0.28, 0.28, 0.96), 851u);
            lobes = vec3<f32>(lobes.x * mix(1.0, mix(0.6, 1.0, small.x), small_seen), lobes.yz + 0.6 * small.yz * small_seen);
        }
    }
    return lobes;
}

fn moss_light(world: vec2<f32>, rise: vec3<f32>, lobe: vec3<f32>, footprint: f32, ground_normal: vec3<f32>) -> f32 {
    let along_rise = clamp((rise.x - 0.3) / 0.45, 0.0, 1.0);
    var slope = HUMMOCK_TALL * 6.0 * along_rise * (1.0 - along_rise) / 0.45 * rise.yz;
    slope += lobe.yz;
    let crease_shade = mix(LOBE_CREASE_DARK, 1.0, smoothstep(0.25, 0.7, lobe.x));
    // the heads of the moss: a fine speckle of small round heads packed side by side, the nearest of the jittered
    // points of a lattice, each a little lit as a ball is and a little lighter or darker than the next, softly darker
    // in the gaps between them
    let seen = detail_seen(TIP_ACROSS, footprint);
    var deep = 1.0;
    if (seen > 0.0) {
        let at = world / TIP_ACROSS;
        let home = floor(at);
        var nearest = 9.0;
        var middle = vec2<f32>(0.0);
        var speckle = 0.0;
        for (var east = -1; east <= 1; east++) {
            for (var north = -1; north <= 1; north++) {
                let cell = home + vec2<f32>(f32(east), f32(north));
                let corner = vec2<i32>(cell);
                let point = cell + vec2<f32>(moss_hash(corner, 821u), moss_hash(corner, 822u));
                let distance = length(at - point);
                // a ball's own size, from its cell: heads differ
                let radius = mix(HEAD_SMALLEST, HEAD_LARGEST, moss_hash(corner, 823u));
                // the ball nearest over its own size, so a big one wins over a small one near it
                if (distance / radius < nearest) {
                    nearest = distance / radius;
                    middle = point;
                    speckle = moss_hash(corner, 827u) - 0.5;
                }
            }
        }
        // on the ball: its surface's slope is the sphere's, -out / sqrt(1 - out²), leaned no steeper than the rim's
        // light needs; past its rim the gap
        let out = (at - middle) / max(nearest, 0.0001) * min(nearest, 1.0);
        let up = sqrt(max(1.0 - dot(out, out), 0.0));
        slope = slope + (-out / max(up, 0.35)) * HEAD_ROUND * seen;
        let rim = smoothstep(HEAD_LIT_TO, 1.0, nearest);
        deep = mix(1.0, mix(HEAD_TOP_LIGHT, HEAD_GAP_DARK, rim) * (1.0 + 2.0 * HEAD_SPECKLE * speckle), seen);
    }
    // the drawing's light is nearly overhead, which leaves a hummock's sides nearly as light as its top: the relief is
    // lit from the light's way but leaning `MOSS_LIGHT_LEAN` from straight up, as the trees' crowns are measured
    // against the light's lean (`trees.rs`), so the hills read
    let way = view.light.xy / max(length(view.light.xy), 0.0001);
    let light = vec3<f32>(way * sin(MOSS_LIGHT_LEAN), cos(MOSS_LIGHT_LEAN));
    let normal = normalize(vec3<f32>(1.65 * ground_normal.xy - slope * ground_normal.z, ground_normal.z));
    let beam = max(dot(normal, light), 0.0) / light.z;
    let sky = view.ground.x;
    // a side turned from the light still has the sky's light, never none: without a floor a steep back under the
    // drawing's light (no sky share) came out black (Pascal: "black parts")
    let lit = max(sky + (1.0 - sky) * beam, MOSS_SHADE_FLOOR);
    return pow(lit, 1.0 / 2.2) * deep * crease_shade;
}

fn moss_colour(world: vec2<f32>, footprint: f32, ground_normal: vec3<f32>, palette: MossPalette) -> vec3<f32> {
    let rise = moss_rise(world);
    let lobe = moss_lobes(world, footprint);
    let mottle_seen = clamp(1.5 - footprint / MOTTLE_ACROSS, 0.0, 1.0);
    let mottle = mix(0.5, moss_noise(world / MOTTLE_ACROSS, 813u).x, mottle_seen);
    // in the creases between the lobes the moss is a deeper green (the heads there are wetter and in shade), as the
    // reference's colour map has it
    let colour = mix(palette.crease, moss_tone(world, rise.x, mottle, footprint, palette),
                     mix(1.0 - LOBE_CREASE_GREEN, 1.0, smoothstep(0.35, 0.85, lobe.x)));
    let relief = mix(1.0, moss_light(world, rise, lobe, footprint, ground_normal), 0.72);
    var tone = colour * relief * palette.brightness;
    let mat_seen = detail_seen(0.22, footprint);
    if (mat_seen > 0.0) {
        var mat: f32;
        if (palette.patch_fine_share > 0.0) {
            mat = bog_mat(world);
        } else {
            mat = moss_mat(world);
        }
        let shoots = mix(palette.hollow, palette.shoots, 0.65);
        tone = mix(tone, shoots * relief * palette.brightness, 0.52 * mat * mat_seen);
    }
    let tips_seen = detail_seen(0.65 * MOSS_TIP_CELL, footprint);
    if (tips_seen > 0.0) {
        let turn = mat2x2<f32>(0.8, 0.6, -0.6, 0.8);
        let at = turn * world / MOSS_TIP_CELL;
        let seed = hash4(vec2<i32>(floor(at)), 816u);
        let centre = 0.5 + 0.24 * (seed.xy - 0.5);
        let radius = mix(0.19, 0.36, seed.z);
        let tuft = 1.0 - smoothstep(0.2 * radius, radius, length(fract(at) - centre));
        let groups = smoothstep(0.32, 0.65, mottle);
        let light = (seed.w - 0.35) * groups * tuft * tips_seen;
        tone += light * vec3<f32>(0.18, 0.20, 0.12);
    }
    let seen = clamp(1.5 - footprint / GRAIN_ACROSS, 0.0, 1.0);
    let grain = (moss_noise(world / GRAIN_ACROSS, 814u).x - 0.5) * 2.0 * GRAIN_TONE * seen;
    return tone * (1.0 + grain);
}

// How many metres the distance to a crop's tramline changes per metre of ground here (`grown_and_built`): taken
// where every pixel of a quad takes the same way, as all derivatives must be.
fn tramline_steepness(fragment: GroundFragment, footprint: f32) -> f32 {
    let change = max(abs(dpdx(fragment.tramline)), abs(dpdy(fragment.tramline))) * 2.0 * TRAMLINE_TOLD;
    return change / max(footprint, 0.0001);
}

// The slope (east, north) of the moss's broad folds at `world`: the formula the mesh is raised by (`Ground::with_moss`),
// differentiated, so the folds are lit smooth and not as the mesh's flat triangles of a metre (Pascal 2026-12-16: "bit
// smoother bumps"). The mesh fades the folds out towards the bog's edge, which this does not know: there the light
// shows a little more relief than the shape has.
fn moss_folds(world: vec2<f32>) -> vec2<f32> {
    let drift_way = vec2<f32>(0.29, 0.18);
    let drift_at = dot(drift_way, world);
    let drift = sin(drift_at);
    let drift_slope = cos(drift_at) * drift_way;
    let fold_at = dot(vec2<f32>(0.82, 0.41), world) + 1.2 * drift;
    let cross_at = dot(vec2<f32>(0.53, -1.08), world) - 0.8 * drift;
    let fold_slope = cos(fold_at) * (vec2<f32>(0.82, 0.41) + 1.2 * drift_slope);
    let cross_slope = cos(cross_at) * (vec2<f32>(0.53, -1.08) - 0.8 * drift_slope);
    let rise = 0.5 + 0.26 * sin(fold_at) + 0.15 * sin(cross_at) + 0.09 * drift;
    return 1.06 * rise * (0.26 * fold_slope + 0.15 * cross_slope + 0.09 * drift_slope);
}

// Light the broad moss folds from the actual ground triangles. Derivatives are taken before branching.
fn terrain_normal(fragment: GroundFragment) -> vec3<f32> {
    let world = vec3<f32>(fragment.world, fragment.elevation);
    let facing = cross(dpdx(world), dpdy(world));
    let upwards = select(-facing, facing, facing.z >= 0.0);
    return upwards / max(length(upwards), 1e-12);
}

// The chunk's mesh with its world position carried to the fragment.
@vertex
fn vertex_ground(vertex: WorldVertex) -> GroundFragment {
    var fragment: GroundFragment;
    fragment.clip = project(vertex.position);
    fragment.uv = vertex.uv;
    fragment.world = vertex.position.xy;
    fragment.elevation = vertex.position.z;
    // red of the kind is 1 for a wood's floor and up to a half for how much of it is a groyne's stones (`renderer.rs`,
    // `set_ground`)
    fragment.floor = clamp(2.0 * vertex.kind.x - 1.0, 0.0, 1.0);
    fragment.stones = min(clamp(2.0 * vertex.kind.x, 0.0, 1.0), 1.0 - fragment.floor);
    fragment.bulbs = vertex.kind.y;
    fragment.bed_direction = round(vertex.kind.z * 255.0) * 256.0 + round(vertex.kind.w * 255.0);
    // red is 1 for bare sand, three quarters for sand grown on and a half for a bog's sphagnum
    // (`renderer.rs`, `set_ground`), and a quarter for a trodden gateway
    fragment.bare_sand = vec3<f32>(select(0.0, 1.0, vertex.colour.r > 0.9), select(0.0, 1.0, vertex.colour.r > 0.6),
        select(0.0, 1.0, vertex.colour.r > 0.2 && vertex.colour.r < 0.3));
    fragment.moss = select(0.0, 1.0, vertex.colour.r > 0.4 && vertex.colour.r < 0.6);
    fragment.grass = vertex.colour.g;
    let rain = rain_here(vertex.position);
    fragment.footing_and_rain = vec3<f32>(vertex.colour.b, rain, large_drops(rain));
    fragment.tramline = vertex.colour.a;
    fragment.rock = round(vertex.rock.x * 255.0);
    fragment.cliff = vec3<f32>(rock_gradient(vertex.rock.z), rock_gradient(vertex.rock.w), vertex.rock.y);
    // in z, 1 for pasture and -1 for damp grassland (`renderer.rs`, `DAMP_CODE`), so that no new varying is needed
    fragment.shore = vertex.shore;
    fragment.field = vertex.field;
    fragment.shore.z = select(vertex.shore.z, -1.0, abs(vertex.shore.z - 128.0 / 255.0) < 0.05);
    return fragment;
}

fn pcg(value: u32) -> u32 {
    let state = value * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

// Four numbers from 0 to 1 that belong to a cell and a salt and to nothing else.
fn hash4(cell: vec2<i32>, salt: u32) -> vec4<f32> {
    let first = pcg(bitcast<u32>(cell.x) + pcg(bitcast<u32>(cell.y) + pcg(salt)));
    let second = pcg(first);
    let third = pcg(second);
    let fourth = pcg(third);
    return vec4<f32>(
        f32(first >> 8u),
        f32(second >> 8u),
        f32(third >> 8u),
        f32(fourth >> 8u),
    ) / 16777216.0;
}

// Smooth noise of three coordinates, from 0 to 1, with a cell a unit wide. The foam's lace is made
// of it: two coordinates are the world's metres and the third is how far behind the crest the
// foam is, so that the lace is not the same at every distance behind it.
fn value_noise3(point: vec3<f32>, salt: u32) -> f32 {
    let base = floor(point);
    let fraction = point - base;
    let blend = fraction * fraction * (3.0 - 2.0 * fraction);
    let cell = vec2<i32>(base.xy);
    let low = salt ^ pcg(bitcast<u32>(i32(base.z)));
    let high = salt ^ pcg(bitcast<u32>(i32(base.z) + 1));
    let a = mix(hash4(cell, low).x, hash4(cell, high).x, blend.z);
    let b = mix(hash4(cell + vec2<i32>(1, 0), low).x, hash4(cell + vec2<i32>(1, 0), high).x, blend.z);
    let c = mix(hash4(cell + vec2<i32>(0, 1), low).x, hash4(cell + vec2<i32>(0, 1), high).x, blend.z);
    let d = mix(hash4(cell + vec2<i32>(1, 1), low).x, hash4(cell + vec2<i32>(1, 1), high).x, blend.z);
    return mix(mix(a, b, blend.x), mix(c, d, blend.x), blend.y);
}

fn turned(direction: vec2<f32>, angle: f32) -> vec2<f32> {
    let sine = sin(angle);
    let cosine = cos(angle);
    return vec2<f32>(
        direction.x * cosine - direction.y * sine,
        direction.x * sine + direction.y * cosine,
    );
}

// A layer of short light marks on a lattice of square cells that is carried along with
// `velocity` (m/s). Each cell holds one mark, if its draw says so (`density`), put a little
// off the middle and a little turned from `direction`, and it never reaches out of its cell, so a pixel
// reads one cell. A mark lasts `life` seconds and there are two lattices half a life apart, each fading in
// and out over its life, so that nothing pops and the marks do not stay where they began: they
// drift, appear and fade. A mark is a thin leaf, widest in the middle (`soft` makes it a broad
// streak with no edge instead). Returns how much of the pixel is mark, from 0 to 1.
fn marks(
    point: vec2<f32>,
    time: f32,
    velocity: vec2<f32>,
    direction: vec2<f32>,
    cell_size: f32,
    half_length: f32,
    half_width: f32,
    density: f32,
    life: f32,
    salt: u32,
    soft: bool,
    footprint: f32,
) -> f32 {
    // far off, a pixel is many cells: the marks' average is what it shows, and no mark is made
    let average = density * (select(2.0, 1.2, soft)) * half_length * half_width / (cell_size * cell_size);
    let seen = detail_seen(cell_size, footprint);
    if (seen <= 0.0) {
        return average;
    }
    var total = 0.0;
    for (var lattice = 0; lattice < 2; lattice = lattice + 1) {
        let shifted = time / life + 0.5 * f32(lattice);
        let epoch = floor(shifted);
        let age = shifted - epoch;
        // the two lattices' fades add up to 1 at every moment
        let fade = 1.0 - abs(2.0 * age - 1.0);
        let carried = point - velocity * (age * life);
        let cell_float = floor(carried / cell_size);
        let draw = hash4(vec2<i32>(cell_float), salt + bitcast<u32>(i32(epoch)) * 2u + u32(lattice));
        if (draw.x < density) {
            let centre = (cell_float + vec2<f32>(0.5) + (draw.yz - vec2<f32>(0.5)) * 0.4) * cell_size;
            let way = turned(direction, (draw.w - 0.5) * 0.7);
            let offset = carried - centre;
            let along = dot(offset, way) / half_length;
            let across = abs(dot(offset, vec2<f32>(-way.y, way.x)));
            let leaf = saturate(1.0 - along * along);
            if (soft) {
                let edge = saturate(1.0 - across / half_width);
                total = total + fade * edge * edge * leaf;
            } else {
                let width = half_width * leaf;
                let pixel = max(footprint, 0.0001);
                total = total + fade * saturate((width - across) / pixel + 0.5) * saturate(2.0 * width / pixel);
            }
        }
    }
    return mix(average, total, seen);
}

// A table of the physics, read by interpolation in the square root of the depth, in which a
// wave's own square root goes away and the tables are straight lines near the shore. They go to
// TABLE_DEPTH; deeper than that the last entry is read.
fn table_position(depth: f32) -> vec2<f32> {
    let spot = sqrt(clamp(depth / TABLE_DEPTH, 0.0, 1.0)) * f32(TABLE_STEPS);
    let index = min(floor(spot), f32(TABLE_STEPS - 1));
    return vec2<f32>(index, spot - index);
}

fn table_entry(which: i32, index: i32) -> f32 {
    let slot = index >> 2u;
    var word: vec4<f32>;
    if (which == 0) {
        word = world.travel[slot];
    } else if (which == 1) {
        word = world.lengths[slot];
    } else {
        word = world.shoaling[slot];
    }
    return word[index & 3];
}

fn table_at(which: i32, depth: f32) -> f32 {
    let at = table_position(depth);
    let index = i32(at.x);
    return mix(table_entry(which, index), table_entry(which, index + 1), at.y);
}

// How much higher the swell is in water `depth` deep where a current of `against` m/s runs against the
// way it goes (below 0 with it, which lowers it a little and is read as still water): by the wave action it
// carries, which piles up where the current slows it (`wave_current.rs`). Where the current blocks the
// wave the table holds 4, and the wave breaks.
fn raised_by_current(depth: f32, against: f32) -> f32 {
    let at = table_position(depth);
    let spot = clamp(against / CURRENT_TABLE_MOST, 0.0, 1.0) * f32(CURRENT_STEPS);
    let current = min(floor(spot), f32(CURRENT_STEPS - 1));
    let across = spot - current;
    let row = i32(at.x) * (CURRENT_STEPS + 1) + i32(current);
    let next_row = row + CURRENT_STEPS + 1;
    let here = mix(current_entry(row), current_entry(row + 1), across);
    let deeper = mix(current_entry(next_row), current_entry(next_row + 1), across);
    return mix(here, deeper, at.y);
}

fn current_entry(index: i32) -> f32 {
    return world.current[index >> 2u][index & 3];
}

// How long a wave takes to get to the shore from this depth, in seconds, up a beach of slope 1: divide
// by the slope of the beach it is on.
fn travel_time(depth: f32) -> f32 {
    return table_at(0, depth);
}

// How long a wave is at this depth, in metres.
fn wavelength_at(depth: f32) -> f32 {
    return table_at(1, depth);
}

// How much higher than in deep water a wave is at this depth.
fn shoaling_at(depth: f32) -> f32 {
    return table_at(2, depth);
}

// The ripples a wind raises over `fetch` metres of water: the wind sea's height, the wavelength
// and the group speed of its ripples, and how much of the water they cover.
fn ripples_at(fetch: f32) -> vec4<f32> {
    let spot = clamp(log(max(fetch, 1.0)) / log(RIPPLE_REACH), 0.0, 1.0) * f32(RIPPLE_STEPS);
    let index = min(i32(floor(spot)), RIPPLE_STEPS - 1);
    return mix(world.ripples[index], world.ripples[index + 1], spot - f32(index));
}

// How fast the marks of a water go, from its flow, the speed the ripples go through it at and the
// current the wind drives: the same rule as `waves::mark_velocity`, which has the reasoning and the
// tests. The part of the wind's drift that is against the current goes out as the current grows.
fn mark_velocity(flow: vec2<f32>, wave: vec2<f32>, wind_current: vec2<f32>) -> vec2<f32> {
    let drift = wave + wind_current;
    let speed = length(flow);
    if (speed < 0.000001) {
        return drift;
    }
    let along = flow / speed;
    let against = min(dot(drift, along), 0.0);
    let follows = smoothstep(0.0, FLOW_FOLLOWED_AT, speed);
    return flow + drift - follows * against * along;
}

fn field_at(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(water_data, water_data_sampler, uv, 0.0);
}

// The current here, east and north in metres a second, for the tide and the sea of the moment. A river's, a
// lake's and any other water's is the field's flow; the sea's along a sandy beach is put together from the parts
// the generator solved it in, for waves of CURRENT_WAVE_HEIGHT: square to the shore at three tides, the field's
// flow at the middle one, none once the bar has dried; and the current along the shore of waves at an angle at four
// tides down to low water. This is `sea_current::current`, which has the rule as numbers and says why, kept equal
// to it by reading.
fn current_at(point: vec2<f32>, uv: vec2<f32>) -> vec2<f32> {
    let field = field_at(uv);
    let sea_share = saturate(field.w - 1.0);
    if (sea_share <= 0.0) {
        return field.yz;
    }
    let tides = textureSampleLevel(water_current_tides, water_data_sampler, uv, 0.0);
    // square to the shore: between the tides round the tide of the moment, the last one's below them, fading
    // to nothing as the bar's crest dries
    let fall = view.water.z;
    let square_at = world.tides[0];
    let angled_at = world.tides[1];
    var solved = field.yz + tides.xy * (1.0 - saturate((fall - square_at.x) / (square_at.y - square_at.x)));
    if (fall > square_at.y) {
        solved = field.yz + tides.zw * saturate((fall - square_at.y) / (square_at.z - square_at.y));
    }
    solved *= 1.0 - saturate((fall - square_at.z) / (square_at.w - square_at.z));
    // driven by the waves breaking over the bar's crest: as many as break there of this sea, over those of the
    // sea it was solved for
    let height = world.sea.x * reached(point);
    let over_the_crest = square_at.w - fall;
    let square = solved * (breaking_over(height, over_the_crest) / breaking_over(CURRENT_WAVE_HEIGHT, over_the_crest));
    // the angled parts between the two of their tides round the tide of the moment, from high to low water
    var angles = mix(
        textureSampleLevel(water_current_angles_0, water_data_sampler, uv, 0.0),
        textureSampleLevel(water_current_angles_1, water_data_sampler, uv, 0.0),
        saturate((fall - angled_at.x) / (angled_at.y - angled_at.x)),
    );
    if (fall > angled_at.y) {
        angles = mix(
            textureSampleLevel(water_current_angles_1, water_data_sampler, uv, 0.0),
            textureSampleLevel(water_current_angles_2, water_data_sampler, uv, 0.0),
            saturate((fall - angled_at.y) / (angled_at.z - angled_at.y)),
        );
    }
    if (fall > angled_at.z) {
        angles = mix(
            textureSampleLevel(water_current_angles_2, water_data_sampler, uv, 0.0),
            textureSampleLevel(water_current_angles_3, water_data_sampler, uv, 0.0),
            saturate((fall - angled_at.z) / (angled_at.w - angled_at.z)),
        );
    }
    // and along it for waves at an angle, the wind's way, over their speed in deep water
    let deep_speed = GRAVITY * world.sea.y / TAU;
    let way = world.wind.yz;
    let linear = square + (way.x * angles.xy + way.y * angles.zw) / deep_speed;
    let linear_speed = length(linear);
    if (linear_speed <= 0.0 || height <= 0.0) {
        return field.yz * (1.0 - sea_share);
    }
    // held back by the bed as hard as the current that comes out, and scaled for the waves' height
    let stirring = current_stirring(field.x - fall);
    let push = linear_speed * length(vec2<f32>(stirring, length(solved)));
    let squared = stirring * stirring;
    let speed = sqrt(max((sqrt(squared * squared + 4.0 * push * push) - squared) / 2.0, 0.0));
    let sea = linear * (speed / linear_speed * sqrt(height / CURRENT_WAVE_HEIGHT));
    return mix(field.yz, sea, sea_share);
}

// The share of a Rayleigh sea of significant height `height` that breaks in water `depth` deep, as `breaking_in`
// takes it (`sea_current::breaking_share`).
fn breaking_over(height: f32, depth: f32) -> f32 {
    if (height <= 0.0) {
        return 0.0;
    }
    let ratio = BREAKER_INDEX * max(depth, 0.0) / (height * 0.70710678);
    return exp(-ratio * ratio);
}

// The 2 u_m / pi of the bed's friction in water `depth` deep under the sea the generator solved the current for:
// the waves' orbital speed at the bed, as high as BREAKER_INDEX of the depth at most (`sea_current::stirring_at`).
fn current_stirring(depth: f32) -> f32 {
    let water = max(depth, 0.05);
    let height = min(CURRENT_WAVE_HEIGHT * 0.70710678, BREAKER_INDEX * water);
    let orbital = max(height / 2.0 * sqrt(GRAVITY / water), CURRENT_LEAST_STIRRING);
    return 2.0 * orbital / 3.14159265;
}

// How much of the tide's fall reaches the water here, from 0 to 1.
fn tide_at(uv: vec2<f32>) -> f32 {
    return textureSampleLevel(water_tide, water_data_sampler, uv, 0.0).x;
}

// How far below high water the water here falls at most, in metres: the tide's range, or less in a
// groove a stream runs down over the sea's sand, which keeps the stream's water when the tide is out.
fn fall_at_most(uv: vec2<f32>) -> f32 {
    return textureSampleLevel(water_tide, water_data_sampler, uv, 0.0).y;
}

// How much of the water here is the sea, from 0 to 1.
fn share_at(uv: vec2<f32>) -> f32 {
    return saturate(field_at(uv).w - 1.0);
}

// Where a chunk's picture coordinates are in its field: the field has a texel at every metre, from
// DATA_MARGIN metres outside the chunk's north west corner (the neighbours' water, so that what is measured
// round a point is not cut short at the chunk's side), the picture's inner part is the chunk, and a texel's
// middle is where its sample is.
fn data_uv(uv: vec2<f32>) -> vec2<f32> {
    let inner = clamp((uv - vec2<f32>(INNER_MIN)) / INNER_SPAN, vec2<f32>(0.0), vec2<f32>(1.0));
    return (inner * f32(DATA_CELLS) + vec2<f32>(f32(DATA_MARGIN) + 0.5)) / f32(DATA_ACROSS);
}

// How the depth changes to the east and to the north, per metre, over SLOPE_BASE metres each way: whether the bed
// slopes at all and how steeply. The field holds the neighbours' water that far past the chunk's side, so the
// same metres are read from both sides of it and the slope has no seam there; and past the map's rim the water is
// carried on that far (`water_field.rs`), so the map's own edge is no cliff.
const SLOPE_BASE: f32 = 6.0;

fn depth_slope(uv_data: vec2<f32>) -> vec2<f32> {
    let step_uv = SLOPE_BASE / f32(DATA_ACROSS);
    let east = field_at(uv_data + vec2<f32>(step_uv, 0.0)).x - field_at(uv_data - vec2<f32>(step_uv, 0.0)).x;
    let north = field_at(uv_data - vec2<f32>(0.0, step_uv)).x - field_at(uv_data + vec2<f32>(0.0, step_uv)).x;
    return vec2<f32>(east, north) / (2.0 * SLOPE_BASE);
}

// How much the depth changes from a point to SLOPE_BASE metres off it, per metre: the most of the four ways. On a
// slope it is the slope; on the crest of a bar or the floor of a gully, where the slope passes through nothing, it
// still says the bed is not flat.
fn bed_relief(uv_data: vec2<f32>) -> f32 {
    let step_uv = SLOPE_BASE / f32(DATA_ACROSS);
    let here = field_at(uv_data).x;
    var most = 0.0;
    for (var way = 0; way < 4; way = way + 1) {
        let offset = array<vec2<f32>, 4>(vec2<f32>(1.0, 0.0), vec2<f32>(-1.0, 0.0), vec2<f32>(0.0, 1.0), vec2<f32>(0.0, -1.0))[way];
        most = max(most, abs(field_at(uv_data + offset * step_uv).x - here));
    }
    return most / SLOPE_BASE;
}

// The depth with the creases rounded: the mean over a ring a few metres round the point (`look_surf_smooth`, no
// more than the field's margin). Where two coasts meet the depth has a crease (the nearest shore changes), which
// in the depth of a wave's phase would be a sharp chevron in every row of the surf; over a few metres it is a
// rounded corner. A straight slope is the same mean as the depth itself, and it is the same from both sides of a
// chunk's side: the ring reads the neighbour's water there, and past the map's rim the water carried on.
fn smoothed_depth(uv_data: vec2<f32>) -> f32 {
    let reach = min(look_surf_smooth(), f32(DATA_MARGIN)) / f32(DATA_ACROSS);
    var sum = field_at(uv_data).x * 2.0;
    for (var tap = 0; tap < 8; tap = tap + 1) {
        let angle = f32(tap) * TAU / 8.0;
        sum = sum + field_at(uv_data + vec2<f32>(cos(angle), sin(angle)) * reach).x;
    }
    return sum / 10.0;
}

// How far the water goes from here towards where the wind comes from, in metres, before a bank:
// the fetch. It looks up to 138 m in 16 strides that grow, in the chunk's field, which is as far
// as the field goes (past the field's margin its last texel goes on, which reads as more
// water). The bank is where the field's wetness crosses a half, found between two strides.
fn fetch_upwind(uv_data: vec2<f32>, upwind: vec2<f32>) -> f32 {
    let per_metre = vec2<f32>(upwind.x, -upwind.y) / f32(DATA_ACROSS);
    var distance = 0.0;
    var stride = 1.0;
    var wet = min(field_at(uv_data).w, 1.0);
    for (var index = 0; index < 16; index = index + 1) {
        let next = distance + stride;
        let next_wet = min(field_at(uv_data + per_metre * next).w, 1.0);
        if (next_wet < 0.5) {
            let share = saturate((wet - 0.5) / max(wet - next_wet, 0.0001));
            return distance + stride * share;
        }
        wet = next_wet;
        distance = next;
        stride = stride * 1.25;
    }
    return distance;
}

// How large a hole of the foam's lace is, as a share of the lattice of its noise: the noise goes from
// one value to the next over a cell, and what the eye takes for one hole is a little over half of that.
// By eye: it is where the lace went over into grey before this was a rule (a pixel of 0.4 to 1.2 m for
// a lattice of 2.2 m).
const LACE_HOLE: f32 = 0.64;

// A lace: value noise at `place`, from 0 to 1, whose light and dark places are `metres` across. Where
// they are too small on the screen to see it is its average, a half, and the noise is not made
// (`detail_seen`).
fn laced(place: vec3<f32>, salt: u32, metres: f32, footprint: f32) -> f32 {
    let seen = detail_seen(metres, footprint);
    if (seen <= 0.0) {
        return 0.5;
    }
    return mix(0.5, value_noise3(place, salt), seen);
}

// The net of holes foam breaks up into: 1 on the walls between cells `foam_lace_size` across, 0 in the middle of a
// cell (Worley: the second nearest point less the nearest, over the four cells round the place). Where the cells are
// too small on the screen to see, its average.
const LACE_MEAN: f32 = 0.4;

fn foam_net(place: vec2<f32>, salt: u32, footprint: f32) -> f32 {
    // in a storm all foam is the storm's: the same field as its white horses and streaks (`storm.wgsl`)
    let storm = storm_strength();
    if (storm >= 1.0) {
        return storm_lace(place, salt, footprint);
    }
    if (storm > 0.0) {
        return mix(breeze_lace(place, salt, footprint), storm_lace(place, salt, footprint), storm);
    }
    return breeze_lace(place, salt, footprint);
}

// The storm's lace, in the measure of the breeze's: about `LACE_MEAN` on the average.
fn storm_lace(place: vec2<f32>, salt: u32, footprint: f32) -> f32 {
    let apart = vec2<f32>(f32(salt % 97u) * 13.7, f32(salt % 89u) * 7.9);
    return 3.0 * LACE_MEAN * foam_cover(down_wind(place) + apart, 0.45, footprint);
}

fn breeze_lace(place: vec2<f32>, salt: u32, footprint: f32) -> f32 {
    let size = look_foam_lace_size();
    let seen = detail_seen(size, footprint);
    if (seen <= 0.0) {
        return LACE_MEAN;
    }
    // drawn a little out of true, or the cells are a honeycomb (two waves, far cheaper than a noise)
    let across_cells = place / size;
    let at = across_cells + 0.28 * sin(across_cells.yx * 2.3 + vec2<f32>(0.0, 1.7)) + 0.17 * sin(across_cells.yx * 5.1 + 4.0);
    let first = vec2<i32>(floor(at - 0.5));
    var nearest = 9.0;
    var second = 9.0;
    var thick = 0.0;
    for (var across = 0; across < 2; across = across + 1) {
        for (var up = 0; up < 2; up = up + 1) {
            let cell = first + vec2<i32>(across, up);
            let random = hash4(cell, salt);
            let far = distance(at, vec2<f32>(cell) + 0.15 + 0.7 * random.xy);
            second = min(second, max(nearest, far));
            if (far < nearest) {
                nearest = far;
                thick = random.z;
            }
        }
    }
    // and its walls broken: round one cell thick, round another nearly gone
    return mix(LACE_MEAN, (1.0 - smoothstep(0.05, 0.45, second - nearest)) * (0.3 + 1.2 * thick), seen);
}

// The foam of a breaking wave: `phase` is where in its cycle the wave is here (a whole number at the crest). A white
// front, ragged, `foam_full_by` of a wavelength thick, and behind it the foam it leaves, a lace that thins and is gone
// by `foam_gone_by`. Each wave is stronger in some places and nearly gone in others (`foam_break_size`), so the lines
// of surf are broken and not every one is as white as the next. Which waves break where is the surf's and not this.
const SURF_FRAY: f32 = 1.6;
const SURF_FRAY_ACROSS: f32 = 2.4;

fn crest_foam(point: vec2<f32>, phase: f32, wave_length: f32, footprint: f32) -> f32 {
    // the front's raggedness moves where the line is drawn by a metre or so, never when the wave breaks
    let waves = point / SURF_FRAY_ACROSS;
    let ragged = 0.3 * sin(2.1 * waves.x + 1.7 * sin(1.3 * waves.y)) + 0.2 * sin(3.7 * waves.y + 2.9 * sin(1.9 * waves.x));
    let fray = ragged * SURF_FRAY * detail_seen(SURF_FRAY_ACROSS, footprint);
    let frayed = phase + fray / wave_length;
    let behind = fract(frayed) * wave_length;
    // a storm's bores are broad and their foam lasts to the next, the broader the higher the sea (`storm::highness`)
    var broader = 1.0;
    if (storm_strength() > 0.0) {
        broader = 1.0 + storm_strength() * (0.6 + 1.6 * storm_high);
    }
    let reach = min(look_foam_gone_by() * broader, 0.9) * wave_length;
    let crest_number = bitcast<u32>(i32(floor(frayed)));
    let ahead = wave_length - behind;
    if (behind > reach && ahead > footprint) {
        return 0.0;
    }
    let along = point / look_foam_break_size() + vec2<f32>(f32(crest_number % 61u) * 7.3, 0.0);
    let strength = mix(look_foam_broken_share(), 1.0, smoothstep(0.3, 0.62, pasture_noise(along, 1784u)));
    let body = max(look_foam_full_by() * broader * wave_length * strength, 0.5 * footprint);
    let net = foam_net(point + vec2<f32>(f32(crest_number % 53u) * 3.1, 0.0), 1785u, footprint);
    // its back edge torn as the lace is, and holes in it: lacy, not a band of paint
    let torn = behind + (LACE_MEAN - net) * 0.9 * body;
    let front = (1.0 - smoothstep(0.45 * body, 1.35 * body, torn)) * mix(1.0, 0.72 + 0.6 * net, smoothstep(0.15 * body, 0.6 * body, behind));
    let left = 0.75 * net * exp(-2.0 * behind / reach) * (1.0 - smoothstep(0.5 * reach, reach, behind));
    // the front's leading edge is softened over a pixel: the wave ahead is clear water
    let leading = 1.0 - smoothstep(0.0, max(footprint, 0.001), ahead);
    return max(saturate(max(front, left * look_foam_lace_amount())) * select(1.0, 0.0, behind > reach), leading) * strength;
}

// A number from 0 to 1 that belongs to a wave of the sea, as the wave's height relative to the
// significant height: Rayleigh distributed, the chance of a wave higher than H being exp(-2 (H / Hs)^2)
// (Longuet-Higgins 1952), so H / Hs = sqrt(-ln(u) / 2), the highest being that of WAVES_IN_A_STORM.
fn relative_height(uniform: f32) -> f32 {
    return sqrt(-0.5 * log(clamp(uniform, 1.0 / WAVES_IN_A_STORM, 1.0)));
}

// How high this crest is here relative to the significant height. A crest is a few directions' waves
// added, so its height is alike over a stretch of it (`world.sea.z` metres, `waves::crest_stretch`)
// and then another: a draw for each patch of each crest, the patches placed differently for each
// crest, and the heights blended over the patches' edges so that a crest does not step. It is a function of the
// crest's number and of the point (the world's metres) and of nothing found on the way (not the way to the shore,
// which jumps where two coasts meet): the patches are a lattice of the world's, so a crest that bends keeps its
// heights, and nothing pops as a crest goes in.
fn crest_height(crest_number: i32, point: vec2<f32>) -> f32 {
    let stretch = max(world.sea.z, 1.0);
    let shift = hash4(vec2<i32>(crest_number, 7), 301u).xy * 64.0;
    let place = point / stretch + shift;
    let cell = floor(place);
    let blend = smoothstep(vec2<f32>(0.3), vec2<f32>(0.7), place - cell);
    let corner = vec2<i32>(cell);
    let salt = 311u + pcg(bitcast<u32>(crest_number));
    let first = relative_height(hash4(corner, salt).x);
    let second = relative_height(hash4(corner + vec2<i32>(1, 0), salt).x);
    let third = relative_height(hash4(corner + vec2<i32>(0, 1), salt).x);
    let fourth = relative_height(hash4(corner + vec2<i32>(1, 1), salt).x);
    return mix(mix(first, second, blend.x), mix(third, fourth, blend.x), blend.y);
}

// The heights of the crest this point is behind (the first) and of the wave there, which goes from
// that crest's to the next one's as the phase goes from one whole number to the next, so that a tone made
// of it has no step at a crest or a trough (the second). The foam is the first's: a bore's front is sharp.
fn heights_at(phase: f32, point: vec2<f32>) -> vec2<f32> {
    let number = i32(floor(phase));
    let this_crest = crest_height(number, point);
    let next_crest = crest_height(number + 1, point);
    return vec2<f32>(this_crest, mix(this_crest, next_crest, smoothstep(0.0, 1.0, fract(phase))));
}

// How much of the open sea's wave height reaches a point of the world, from 0 to 1: what lies upwind of it says so
// (`shelter.rs`), and not which shore is nearest, so it has no jump where the nearest shore changes.
fn reached(point: vec2<f32>) -> f32 {
    let uv = vec2<f32>(point.x - world.shelter.x, world.shelter.y - point.y) * world.shelter.zw;
    return textureSampleLevel(shelter_map, shelter_sampler, uv, 0.0).r;
}

// How much of the sea here is a beach (rows of waves made from the bed's depth) and how much a floor (a plane
// wave). A beach is where the bed slopes, and slopes down to the floor of the sea and no deeper: **it is the
// depth and the local slope that say so (a bed too steep for a beach is a bank, `BANK_FROM`) and nothing found by marching**, so that it cannot differ between
// the two sides of a chunk's edge or of a crease.
fn near_share(steepness: f32, depth: f32) -> f32 {
    return smoothstep(BEACH_FROM, 2.0 * BEACH_FROM, steepness)
        * (1.0 - smoothstep(BANK_FROM, 2.0 * BANK_FROM, steepness))
        * (1.0 - smoothstep(SEA_FLOOR - look_surf_floor_blend(), SEA_FLOOR, depth));
}

// A crest is not a ruler line: where in its cycle the wave is, moved a little by a smooth noise of the world's metres,
// a different one for each crest, so that a row of the surf is slightly wavy. The noise is of the point alone, so it
// is as continuous as the phase is; `look_surf_wobble` is the most it moves a crest, in cycles.
fn wobbled(phase: f32, point: vec2<f32>) -> f32 {
    let crest = f32(i32(floor(phase)) % 97) * 0.618;
    let noise = value_noise3(vec3<f32>(point / look_surf_wobble_size(), crest), 401u);
    return phase + look_surf_wobble() * (noise - 0.5) * 2.0;
}

// Where in its cycle a wave of the surf is when `waves` of them have gone by: the time it takes to get from the depth here to the shore
// over the generator's bed (`Beach::travel_time`, a table of the depth alone), in waves, added to those. It is a function
// of the depth only, so it is as continuous as the depth is: the crests are the lines of equal depth, they follow
// the shore's curve and go round a corner of the coast, and the rows are as close as the wave is slow.
fn surf_phase(depth: f32, waves: f32) -> f32 {
    return waves + travel_time(min(depth, SEA_FLOOR)) / world.sea.y;
}

// Where in its cycle the plane wave of open water, `wavelength` metres long, is at a point now.
fn open_phase(point: vec2<f32>, wavelength: f32) -> f32 {
    return view.carried.waves + view.carried.waves_shift - dot(point, world.wind.yz) / wavelength;
}

// The swell: its tone and its foam at a point of the sea `depth` metres deep. Where the bed slopes, a
// wave's place in its cycle is `surf_phase`: the crests lie along the lines of equal depth, closer together
// as the water shallows, and go shoreward. Each crest has its own height (`crest_height`) from the
// sea's, the share of it that gets here past the land upwind (`reached`) and the shoaling; it breaks where that is
// as much as 78 per cent of the depth under it, and **a broken wave stays broken to the shore**: a bore of foam
// whose height is held at that 78 per cent of the depth, so every crest inside the surf zone carries foam, and
// the number of lines is the zone's width over the wavelength there. Where the bed is flat (the floor), a plane
// wave goes the wind's way over the depth it really has, and breaks too if it is too high for that
// depth. Between the two (the last `look_surf_floor_blend` metres of depth before the floor) the two are
// laid over each other, each as much as it holds: the waves turn from the wind's way to the shore's through
// that stretch by one train giving way to the other, which is an approximation of refraction (the rows of the
// beach are the shore's way at once, there is no crest that bends smoothly from one to the other).
// Where the water runs against the waves (`flow`, a mui's rip) they are raised by it (`raised_by_current`), and
// the same breaking rule makes them break there: nothing places the white water.
fn swell(
    point: vec2<f32>,
    depth: f32,
    raw_depth: f32,
    slope: vec2<f32>,
    flow: vec2<f32>,
    time: f32,
    footprint: f32,
    shore: ShoreFound,
    thrown_back: f32,
    relief: f32,
) -> vec2<f32> {
    let steepness = length(slope);
    var tone = 0.0;
    var foam = 0.0;
    // the sea's height where nothing shelters it, and what of it gets here
    let height_deep = world.sea.x * reached(point);
    let period = world.sea.y;
    if (height_deep < 0.003) {
        return vec2<f32>(0.0);
    }
    let toward = world.wind.yz;
    // in a storm the whole of a shallow bed is white, and the sliver at a bar's crest where the slope is nothing
    // would be a line of the floor's sea drawn through it: what is not flat (`bed_relief`) stays a beach there
    let near = max(near_share(steepness, depth), storm_strength() * near_share(relief, depth));
    let far = 1.0 - near;
    // the floor: a plane wave, as long and as high as it is over the depth the bed has
    if (far > 0.0) {
        // one wavelength for the plane wave whatever the depth under it (a phase made as x over a length that
        // changes with x would crowd the crests into swirls where the bed is uneven); the wave's height is the depth's
        let floor_length = wavelength_at(TABLE_DEPTH);
        let far_phase = wobbled(open_phase(point, floor_length), point) + storm_bend(point, footprint);
        let relative = heights_at(far_phase, point);
        let floor_raised = raised_by_current(depth, -dot(flow, toward));
        let floor_height = height_deep * shoaling_at(depth) * floor_raised * relative.y;
        tone = tone + far * look_far_tone() * saturate(floor_height / look_full_tone_height()) * cos(TAU * far_phase);
        // in front of a steep shore the share of the wave it throws back (`shore_white_water`) goes back out to sea: the
        // same plane wave as if from the point's mirror image in the shore's line, so the two cross (and stand, where the
        // waves come square at a wall). Only as far as the shore is looked for, fading out before that
        if (shore.share > 0.0 && shore.across > 0.0 && thrown_back > 0.0) {
            let mirror = point + 2.0 * shore.across * shore.landward;
            let mirror_phase = wobbled(open_phase(mirror, floor_length), mirror);
            let mirror_height = height_deep * shoaling_at(depth) * heights_at(mirror_phase, mirror).y * thrown_back;
            let fading = 1.0 - smoothstep(SHORE_FADE_FROM, SHORE_REACH, shore.across);
            tone = tone + far * fading * look_far_tone() * saturate(mirror_height / look_full_tone_height()) * cos(TAU * mirror_phase);
        }
        let floor_broken = smoothstep(0.8, 1.2, height_deep * shoaling_at(depth) * floor_raised * relative.x / (BREAKER_INDEX * max(depth, 0.02)));
        if (floor_broken > 0.0) {
            foam = far * floor_broken * storm_broken(point, i32(floor(far_phase)), footprint) * crest_foam(point, far_phase, floor_length, footprint);
        }
    }
    if (near > 0.0) {
        let phase = wobbled(surf_phase(depth, view.carried.waves), point) + storm_bend(point, footprint);
        let relative = heights_at(phase, point);
        // the waves go up the slope, to the shore: water running down it runs against them
        // (in a storm it turns over gently at a crest, not at once)
        let up_slope = slope / max(steepness, mix(1e-5, 2.0 * BEACH_FROM, storm_strength()));
        let raised = raised_by_current(depth, dot(flow, up_slope));
        let grown = height_deep * shoaling_at(depth) * raised;
        let height = grown * relative.y;
        // the bore: a wave that has broken is held at the breaker index of the depth
        let held = min(height, BREAKER_INDEX * depth);
        let crest = 0.5 + 0.5 * cos(TAU * phase);
        tone = tone + near * look_near_tone() * saturate(held / look_full_tone_height()) * (smoothstep(0.45, 0.9, crest) - 0.35);
        let broken = smoothstep(0.8, 1.2, grown * relative.x / (BREAKER_INDEX * max(depth, 0.02)));
        let wave_length = wavelength_at(depth);
        foam = max(foam, near * broken * storm_broken(point, i32(floor(phase)), footprint) * crest_foam(point, phase, wave_length, footprint));
        // the last metres, where the last wave runs up the beach, as high as the wave is
        let swash = (1.0 - smoothstep(0.03, 0.22, raw_depth)) * smoothstep(0.03, 0.2, height);
        // a thin lip where the water ends on the sand, ragged, and the lace of the waves before behind it
        if (swash > 0.0) {
            let fray = (pasture_noise(point / SURF_FRAY_ACROSS, 1786u + bitcast<u32>(i32(floor(phase))) % 7u) - 0.5) * 0.06;
            let lip = 1.0 - smoothstep(0.02, 0.05, raw_depth + fray);
            let wash = foam_net(point, 1787u + bitcast<u32>(i32(floor(phase))) % 5u, footprint);
            foam = max(foam, near * swash * max(0.9 * lip, 0.55 * wash));
        }
        // a storm: what the bores leave between them, and the run-up of the last
        if (storm_strength() > 0.0) {
            let surf = storm_surf(point, time, depth, height_deep, footprint);
            let run_up = storm_run_up(point, raw_depth, steepness, height_deep, footprint);
            foam = max(foam, near * storm_strength() * max(surf, run_up));
        }
    }
    return vec2<f32>(tone, foam);
}

// How much of the waves break at a point of the sea, `uv_data` in the field, where the current is `flow`: the share of
// a Rayleigh sea whose height is more than BREAKER_INDEX of the depth, exp(-(gamma d / H_rms)^2), H_rms the significant height over
// the square root of two, here after the shelter, the shoaling and a current against the waves. Nothing where
// the tide has left the bed dry.
fn breaking_share(point: vec2<f32>, uv_data: vec2<f32>, flow: vec2<f32>) -> f32 {
    let here = field_at(uv_data);
    let fall = min(view.water.z * tide_at(uv_data), fall_at_most(uv_data));
    let depth = here.x - fall;
    if (here.w <= 1.0 || depth <= 0.0) {
        return 0.0;
    }
    let slope = depth_slope(uv_data);
    let raised = raised_by_current(depth, dot(flow, slope / max(length(slope), 1e-5)));
    return breaking_in(point, depth, raised);
}

// The share of the waves that break in water `depth` deep, raised by a current `raised` times.
fn breaking_in(point: vec2<f32>, depth: f32, raised: f32) -> f32 {
    if (depth <= 0.0) {
        return 0.0;
    }
    let root_mean_square = world.sea.x * reached(point) * shoaling_at(depth) * raised / sqrt(2.0);
    if (root_mean_square < 0.003) {
        return 0.0;
    }
    let ratio = BREAKER_INDEX * depth / root_mean_square;
    return exp(-ratio * ratio);
}

// How white the foam a current carries is at the most, and how much of the sea breaking upstream it is seen from
// and full at.
const CARRIED_FOAM_MOST: f32 = 0.3;
const CARRIED_FROM: f32 = 0.15;
const CARRIED_FULL: f32 = 0.7;

// The foam a current carries off the surf (a mui's rip carries it out past the bar in a plume): the water here is
// followed back up its flow, a few seconds a step, and the foam is the most of what broke on the way, thinned by
// how long ago (RESIDUAL_FOAM), less what breaks here: the surf draws its own foam where the waves break
// (`swell`), and this is only what the current has carried away from it. The way back goes no farther than the field's margin, so a chunk and its
// neighbour follow the same water and the plume has no seam. Its lace is carried with the water, two copies half
// their time apart and faded into each other, so it moves and does not stretch.
// The way back is by far the dearest part, so it is gone last and no farther than it can still change the foam: only
// where the lace has a strand here whiter than the foam that lies there `already` (the caller keeps the most of the two).
fn carried_foam(point: vec2<f32>, uv_data: vec2<f32>, flow: vec2<f32>, time: f32, footprint: f32, already: f32) -> f32 {
    if (length(flow) < 0.02) {
        return 0.0;
    }
    // the lace is not drawn out along the current: turned to follow it, a lace laid in world metres swings far
    // where the current's way changes by a little, and is torn into hairs
    let streaks = smoothstep(0.45, 0.8, pasture_noise(point / look_foam_break_size(), 1795u));
    if (streaks * CARRIED_FOAM_MOST <= already) {
        return 0.0;
    }
    var lace = 0.0;
    // each copy is carried for a quarter of the foam's life: carried longer, where the current changes over a few
    // metres (a mui's sides) the lace is sheared into hairs
    let carried_for = 0.25 * RESIDUAL_FOAM;
    for (var copy = 0; copy < 2; copy = copy + 1) {
        let cycle = time / carried_for + 0.5 * f32(copy);
        let age = fract(cycle) * carried_for;
        let weight = 1.0 - abs(2.0 * fract(cycle) - 1.0);
        let carried = point - flow * age;
        // the ridges of a noise for strands, not the surf's net: a thin plume is not worth the net's cost
        let noise = laced(vec3<f32>(carried / look_foam_lace_size(), 0.0), bitcast<u32>(i32(floor(cycle))) * 2u + u32(copy) + 31u, LACE_HOLE * look_foam_lace_size(), footprint);
        lace = lace + weight * (1.0 - abs(2.0 * noise - 1.0));
    }
    let strands = smoothstep(0.75, 1.0, lace) * streaks * CARRIED_FOAM_MOST;
    if (strands <= already) {
        return 0.0;
    }
    let breaking_here = breaking_share(point, uv_data, flow);
    // from further back than the field reaches, the generator's word for how shallow the bed was that the
    // water went over (`atrium_tiles::Water::upstream`), at this tide: the foam is as old as the window's start
    let upstream = textureSampleLevel(water_tide, water_data_sampler, uv_data, 0.0).zw;
    var amount = max(
        breaking_in(point, upstream.x - view.water.z, 1.0) * exp(-UPSTREAM_SOONEST / RESIDUAL_FOAM),
        breaking_in(point, upstream.y - view.water.z, 1.0) * exp(-UPSTREAM_LATER / RESIDUAL_FOAM),
    );
    let step_seconds = 2.5;
    var place = point;
    var place_uv = uv_data;
    var travelled = 0.0;
    var velocity = flow;
    for (var step = 1; step <= 12; step = step + 1) {
        // all of the sea breaking there would leave this much of it here: when that is no more than there is, or too
        // little to be seen, or there is as much as is ever drawn, no step farther back changes anything
        let at_most = exp(-f32(step) * step_seconds / RESIDUAL_FOAM);
        if (at_most <= max(amount, breaking_here + CARRIED_FROM) || amount >= breaking_here + CARRIED_FULL) {
            break;
        }
        let speed = length(velocity);
        if (speed < 0.02 || travelled + speed * step_seconds > f32(DATA_MARGIN)) {
            break;
        }
        let moved = velocity * step_seconds;
        place = place - moved;
        place_uv = place_uv - vec2<f32>(moved.x, -moved.y) / f32(DATA_ACROSS);
        travelled = travelled + speed * step_seconds;
        velocity = current_at(place, place_uv);
        amount = max(amount, breaking_share(place, place_uv, velocity) * at_most);
    }
    return strands * smoothstep(CARRIED_FROM, CARRIED_FULL, amount - breaking_here);
}

// ---- the white water at a steep shore (`steep_shore.rs`, which has the physics, its sources and its tests)

// What is found of a steep shore round a point: how much of one it is (0 for none), how far the point is from its
// line (positive out over the water, negative up the face), the line's point and the way into the land there, the
// face's slope at the line (tan) and the depth at its foot, at this tide.
struct ShoreFound {
    share: f32,
    across: f32,
    line: vec2<f32>,
    landward: vec2<f32>,
    tangent: f32,
    toe: f32,
    // for a point above the line, how much the bed between the line and it has stopped rising: past the top of the face
    // (a groyne's crest), which the run-up does not go over
    past_top: f32,
}

// How far the nearest step of a steep shore is from the point at `uv_data`, in metres, up to SHORE_MAP_FAR.
fn shore_distance(uv_data: vec2<f32>) -> f32 {
    return (1.0 - textureSampleLevel(water_shore, water_data_sampler, uv_data, 0.0).x) * SHORE_MAP_FAR;
}

// The depth at `offset` metres (east, north) from the point at `uv_data`, at this tide.
fn depth_off(uv_data: vec2<f32>, offset: vec2<f32>, fall: f32) -> f32 {
    return field_at(uv_data + vec2<f32>(offset.x, -offset.y) / f32(DATA_ACROSS)).x - fall;
}

// The steep shore near a point `depth_here` deep, at the tide whose fall is `fall`. Nothing is looked for farther than
// SHORE_MAP_NEAR from a step of a steep shore (`steep_shore::near_map`, one read of the field's map): the open sea, most of
// it, costs that read and no more. Near one, three rings of eight taps, 3, 6 and 11 m round the point, say which way a
// shore's line (the bed shallower than SHORE_WATERLINE) is: the slope of the field over SLOPE_BASE does not see a ridge as
// narrow as a groyne's crest, whose two sides cancel in it. From the point the shader then walks a
// metre at a time into the land (or, from the face above the line, out to sea) to where the water is SHORE_WATERLINE deep,
// no farther than SHORE_LOOK: all within the field's margin, so a chunk and its neighbour find the same line. From the
// line it reads the bed 1, 2 and 4 m out: the face's slope and the depth at its foot. A line of a gentle bed (a beach, a
// bar at low water) is gentler than SHORE_STEEP_FROM and is none, so a beach's surf is the rows' alone.
fn shore_found(uv_data: vec2<f32>, depth_here: f32, fall: f32) -> ShoreFound {
    var found: ShoreFound;
    found.share = 0.0;
    found.across = 0.0;
    found.line = vec2<f32>(0.0);
    found.landward = vec2<f32>(0.0);
    found.tangent = 0.0;
    found.toe = 0.0;
    found.past_top = 0.0;
    if (shore_distance(uv_data) > SHORE_MAP_NEAR) {
        return found;
    }
    // from the water: the way to what of the bed is about as shallow as the line, each tap as much as it is (from none at
    // twice the line's depth, so a tap does not jump in) and the nearer the more; the gentle slope of the bed round it (the
    // beach a groyne stands on, the flank of a bar it crosses) is deeper than that and does not turn the way. From above
    // the line (a face the tide uncovered, a reef's top just awash): the way to what is deeper
    let wet = depth_here >= SHORE_WATERLINE;
    var pull = vec2<f32>(0.0);
    for (var ring = 0; ring < 3; ring = ring + 1) {
        let radius = select(select(11.0, 6.0, ring == 1), 3.0, ring == 0);
        for (var tap = 0; tap < 8; tap = tap + 1) {
            let angle = (f32(tap) + 0.5 * f32(ring & 1)) * TAU / 8.0;
            let way = vec2<f32>(cos(angle), sin(angle));
            let depth = depth_off(uv_data, way * radius, fall);
            let weight = select(max(depth - depth_here, 0.0), max(2.0 * SHORE_WATERLINE - depth, 0.0), wet);
            pull = pull + way * weight / (radius * radius);
        }
    }
    if (length(pull) < 1e-6) {
        return found;
    }
    let seaward = select(1.0, -1.0, wet) * normalize(pull);
    // where the line is, in metres along the way into the land from the point (out to sea is negative): between the
    // last step that is wet and the first that is dry
    var wet_side = 0.0;
    var dry_side = 0.0;
    var crossed = false;
    if (depth_here >= SHORE_WATERLINE) {
        for (var step = 1; step <= SHORE_LOOK; step = step + 1) {
            if (depth_off(uv_data, -seaward * f32(step), fall) < SHORE_WATERLINE) {
                wet_side = f32(step - 1);
                dry_side = f32(step);
                crossed = true;
                break;
            }
        }
    } else {
        // up the face: the run-up is a few metres at most, and the line's bed is read 4 m beyond it, within the margin
        for (var step = 1; step <= SHORE_LOOK / 2; step = step + 1) {
            if (depth_off(uv_data, seaward * f32(step), fall) >= SHORE_WATERLINE) {
                wet_side = -f32(step);
                dry_side = -f32(step - 1);
                crossed = true;
                break;
            }
        }
    }
    if (!crossed) {
        return found;
    }
    // the line between the two, found by halving four times (to 6 cm): the depth between two metres of the field is not
    // a straight line (a wall goes from its toe to dry in one), and a line put where a straight one would cross moved
    // with the pixel, so the band and the face's slope striped along the shore
    for (var halving = 0; halving < 4; halving = halving + 1) {
        let middle = 0.5 * (wet_side + dry_side);
        if (depth_off(uv_data, -seaward * middle, fall) >= SHORE_WATERLINE) {
            wet_side = middle;
        } else {
            dry_side = middle;
        }
    }
    found.across = 0.5 * (wet_side + dry_side);
    let to_line = -seaward * found.across;
    // the bed out from the line, and the depth at the face's foot
    let half = depth_off(uv_data, to_line + seaward * 0.5, fall);
    let one = depth_off(uv_data, to_line + seaward, fall);
    let two = depth_off(uv_data, to_line + seaward * 2.0, fall);
    let four = depth_off(uv_data, to_line + seaward * 4.0, fall);
    found.toe = max(max(two, four), 0.0);
    // the face's slope is the height it rises over the width it rises in: from the line to where the bed is four fifths of
    // the way down to its foot. Read over a fixed metre, a face only a few tenths high (a groyne's side where the bed beside
    // it is shallow) read as gentle as a bar's flank
    let foot_reached = SHORE_WATERLINE + 0.8 * max(found.toe - SHORE_WATERLINE, 0.0);
    var width = 4.0;
    if (half >= foot_reached) {
        width = 0.5 * (foot_reached - SHORE_WATERLINE) / max(half - SHORE_WATERLINE, 0.0001);
    } else if (one >= foot_reached) {
        width = 0.5 + 0.5 * (foot_reached - half) / max(one - half, 0.0001);
    } else if (two >= foot_reached) {
        width = 1.0 + (foot_reached - one) / max(two - one, 0.0001);
    } else if (four >= foot_reached) {
        width = 2.0 + 2.0 * (foot_reached - two) / max(four - two, 0.0001);
    }
    let rise = (foot_reached - SHORE_WATERLINE) / max(width, 0.05);
    // a face that falls a metre and a half or more within a metre is as steep as the field (a sample a metre) can tell: a wall
    let walled = (1.0 - smoothstep(0.9, 1.2, width)) * smoothstep(1.0, 2.0, found.toe);
    found.tangent = mix(rise, max(SHORE_WALL_FULL, rise), walled);
    found.landward = -seaward;
    found.line = to_line;
    found.share = smoothstep(SHORE_STEEP_FROM, SHORE_STEEP_FULL, found.tangent)
        * (1.0 - smoothstep(SHORE_FADE_FROM, SHORE_REACH, abs(found.across)));
    // above the line: whether the bed still rises from the middle of the way to the line up to the point, or has gone
    // flat (a groyne's crest, the top of the mound), where the run-up stops: what runs higher goes over the crest as
    // green water and is the surf's on the other side, not a band drawn over the top
    if (found.across < 0.0) {
        let distance = -found.across;
        let middle = depth_off(uv_data, to_line * 0.5, fall);
        let rise = (middle - depth_here) / max(0.5 * distance, 0.1);
        found.past_top = (1.0 - smoothstep(0.5 * SHORE_STEEP_FROM, SHORE_STEEP_FROM, rise)) * smoothstep(0.3, 0.6, distance);
    }
    return found;
}

// What a sea does at the shore found (`steep_shore::response`, kept equal to it by reading): for a wave `deep_height`
// high in deep water (what of the sea comes at this face), on a face of slope `tangent` with `toe` metres of water at its
// foot. Returns how far the white water reaches out over the water and up the face (metres), how much of the energy is
// broken (0 to 1), how much of the height is thrown back (0 to 1), and the kind for the debug view: 0 spilling,
// 1 plunging, 2 collapsing or surging, 3 breaking against a wall, 4 standing at a wall.
struct ShoreResponse {
    out: f32,
    up: f32,
    strength: f32,
    reflection: f32,
    kind: f32,
}

fn shore_response(deep_height: f32, tangent: f32, toe: f32) -> ShoreResponse {
    var response: ShoreResponse;
    let period = world.sea.y;
    let toe_depth = max(toe, 0.0);
    let shoaled = deep_height * shoaling_at(max(toe_depth, 0.01));
    let broken_before = shoaled > 0.0 && shoaled >= BREAKER_INDEX * toe_depth;
    let at_toe = min(shoaled, BREAKER_INDEX * toe_depth);
    let similarity = tangent / sqrt(max(deep_height / (GRAVITY * period * period / TAU), 1e-9));
    let spectral = period * SHORE_SPECTRAL_SHARE;
    let spectral_length = GRAVITY * spectral * spectral / TAU;
    // a slope: the run-up (EurOtop) up the face, the break out over the water, the reflection of rock
    var run_up = 0.0;
    if (at_toe > 0.0) {
        let at_face = tangent / sqrt(at_toe / spectral_length);
        let linear = SHORE_RUN_UP_LINEAR * SHORE_ROUGHNESS * at_face;
        let most = SHORE_ROUGHNESS * (SHORE_RUN_UP_MOST - SHORE_RUN_UP_MOST_FALL / sqrt(at_face));
        run_up = at_toe * max(min(linear, most), 0.0);
    }
    let up = run_up / tangent;
    let breaks_out = at_toe / BREAKER_INDEX / tangent;
    let squared = similarity * similarity;
    let slope_reflection = SHORE_RUBBLE_A * squared / (SHORE_RUBBLE_B + squared);
    let slope_strength = (1.0 - slope_reflection * slope_reflection)
        * smoothstep(SHORE_PLUNGING_FROM - 0.1, SHORE_PLUNGING_FROM + 0.1, similarity);
    let slope_out = max(breaks_out, up);
    // a wall: thrown back if its toe is deep for the wave, else hit
    var standing = 1.0;
    if (broken_before) {
        standing = 0.0;
    } else if (at_toe > 0.0) {
        standing = smoothstep(SHORE_IMPACT_BELOW, SHORE_STANDING_ABOVE, toe_depth * toe_depth / (at_toe * spectral_length));
    }
    let wall_out = look_shore_splash() * at_toe * (1.0 - standing);
    let wall = smoothstep(SHORE_WALL_FROM, SHORE_WALL_FULL, tangent);
    response.out = mix(slope_out, wall_out, wall);
    response.up = up * (1.0 - wall);
    response.strength = mix(slope_strength, 1.0 - standing, wall);
    response.reflection = mix(slope_reflection, SHORE_WALL_REFLECTION * standing, wall);
    if (wall >= 0.5) {
        response.kind = select(3.0, 4.0, standing >= 0.5);
    } else {
        response.kind = select(select(1.0, 2.0, similarity >= SHORE_SURGING_FROM), 0.0, similarity < SHORE_PLUNGING_FROM);
    }
    return response;
}

// How much of the sea's energy comes at a face whose way into the land is `angle` radians from the way the waves go
// (`steep_shore::exposure`: the spread of the sea's directions, each through the face as its cosine).
fn exposure_at(angle: f32) -> f32 {
    let spot = clamp(2.0 * angle / TAU, 0.0, 1.0) * f32(SHORE_EXPOSURE_STEPS);
    let index = min(i32(floor(spot)), SHORE_EXPOSURE_STEPS - 1);
    return mix(SHORE_EXPOSURE[index], SHORE_EXPOSURE[index + 1], spot - f32(index));
}

// The share of the sea's height that comes at the face found: by its exposure, and no less than `shore_lee`.
fn face_share(found: ShoreFound) -> f32 {
    let angle = acos(clamp(dot(world.wind.yz, found.landward), -1.0, 1.0));
    return max(sqrt(exposure_at(angle)), look_shore_lee());
}

// The size of a hole in the lace of a steep shore's white water, in metres: finer than the surf's, as the band is a few
// metres wide. By eye.
const SHORE_LACE: f32 = 0.9;
// How wide the white line along a steep shore's waterline is, in metres: the swash's edge against the face. By eye.
const SHORE_LINE: f32 = 0.35;

// The white water at a steep shore, and how much of the waves' height the face throws back. Each crest of the open
// sea's plane wave (`swell`'s far phase, at the shore's line, so a burst runs along the shore as the crest reaches it
// at its angle) throws a burst: its height is that crest's (Rayleigh, `crest_height`) of the share of the sea that comes
// at this face, what it does there is `shore_response`, it is thrown out to its reach in the first quarter of the
// period (the run-up's time) and fades over the foam's life (FOAM_LIFETIME), its lace thinning; between bursts
// `shore_residual` of it stays as a lace, drawn out along the waves' way where the face is in their lee. A band
// narrower than a pixel is its mean over the pixel.
// How much of a band of white water `reach` metres from a steep shore's line covers a pixel `from_line` metres from
// it: whole from the line to half its reach and thinning to nothing at its reach (by eye: thinner, the lace's threshold
// took the outer half and the band was drawn half as wide as it is), softened by the pixel, and a band narrower than a
// pixel its mean.
fn band_body(reach: f32, from_line: f32, footprint: f32) -> f32 {
    let pixel = max(footprint, 0.0001);
    let covered = saturate((reach - from_line) / pixel + 0.5) * saturate(2.0 * reach / pixel);
    let thinning = 1.0 - smoothstep(0.5, 1.0, from_line / max(reach, 0.001));
    return covered * mix(0.6, thinning, detail_seen(reach, footprint));
}

fn shore_white_water(point: vec2<f32>, found: ShoreFound, height_deep: f32, time: f32, footprint: f32) -> vec2<f32> {
    if (found.share <= 0.0 || height_deep < 0.003) {
        return vec2<f32>(0.0);
    }
    let toward = world.wind.yz;
    let share = face_share(found);
    let floor_length = wavelength_at(TABLE_DEPTH);
    let line = point + found.line;
    let phase = wobbled(open_phase(line, floor_length), line);
    let crest_number = i32(floor(phase));
    let response = shore_response(height_deep * share * crest_height(crest_number, line), found.tangent, found.toe);
    let age = fract(phase) * world.sea.y;
    // the white water rises as the wave breaks, over a tenth of its period (by eye: else the crest's line along the shore
    // is a hard edge between a fresh burst and the trace of the last), and fades over the foam's life
    let rising = 0.1 * world.sea.y;
    let burst = smoothstep(0.0, rising, age) * exp(-max(age - rising, 0.0) / FOAM_LIFETIME);
    let thrown = smoothstep(0.0, 0.25 * world.sea.y, age);
    let reach = select(response.up * (1.0 - found.past_top), response.out, found.across >= 0.0);
    let from_line = abs(found.across);
    // the fresh burst as far as it has been thrown, what stays of the waves before as far as they went
    let fresh = band_body(reach * thrown, from_line, footprint);
    let stays = band_body(reach, from_line, footprint);
    // the lace, drawn out along the waves' way in the lee
    let lee = 1.0 - saturate(dot(toward, found.landward) * 2.0 + 0.5);
    let rows = down_wind(point);
    let place = vec2<f32>(rows.x / (1.0 + 2.0 * lee), rows.y) / SHORE_LACE;
    let lace = laced(vec3<f32>(place, f32(crest_number % 97) * 0.37), 71u, LACE_HOLE * SHORE_LACE, footprint);
    // as the burst fades its lace thins and its holes grow, as the surf's foam behind a crest does (`crest_foam`)
    let amount = fresh * burst + stays * look_shore_residual() * (1.0 - burst);
    let laced_body = smoothstep(look_foam_edge_low(), look_foam_edge_low() + look_foam_edge_softness(), amount + (lace - 0.5) * look_foam_lace_amount()) * amount;
    // and the line itself, where the water meets the face, white as long as there is white water: the edge of the swash
    let line_width = min(SHORE_LINE, reach);
    let pixel = max(footprint, 0.0001);
    let swash_edge = saturate((line_width - from_line) / pixel + 0.5) * saturate(2.0 * line_width / pixel);
    // as white as the water is broken: a wave that collapses or surges and breaks three quarters of its energy is as
    // white where it does as one that plunges; one that stands at a wall breaks none
    let white = smoothstep(0.0, 0.5, response.strength);
    let foam = found.share * white * max(laced_body, swash_edge * (burst + look_shore_residual() * (1.0 - burst)));
    return vec2<f32>(foam, found.share * response.reflection * share);
}

// The broken white water among the rocks off a slate shore, by eye from the sketches (`docs/sketches/cornwall-*-wide.png`):
// patches this far across, out to this far from the shore's line, over water no deeper than this, drifting this
// many metres a second.
const ROCK_SURF_PATCH: f32 = 4.0;
const ROCK_SURF_REACH: f32 = 11.0;
const ROCK_SURF_DEPTH: f32 = 2.5;
const ROCK_SURF_DRIFT: f32 = 0.4;

// How much foam the patches put on water `depth` metres deep, `found` the steep shore near it: none far from one,
// in deep water or with no sea coming in.
fn rock_surf(point: vec2<f32>, found: ShoreFound, depth: f32, height_deep: f32, time: f32, footprint: f32) -> f32 {
    if (found.share <= 0.0 || found.across < 0.0 || depth >= ROCK_SURF_DEPTH) {
        return 0.0;
    }
    let near = 1.0 - smoothstep(0.3 * ROCK_SURF_REACH, ROCK_SURF_REACH, found.across);
    let shallow = 1.0 - smoothstep(0.4 * ROCK_SURF_DEPTH, ROCK_SURF_DEPTH, depth);
    let sea = smoothstep(0.03, 0.3, height_deep * face_share(found));
    let drifted = point - view.carried.way_seconds * ROCK_SURF_DRIFT;
    let patched = smoothstep(0.42, 0.62, value_noise3(vec3<f32>(drifted / ROCK_SURF_PATCH, 0.1 * time), 2711u));
    let lace = foam_net(point, 2713u, footprint);
    let seen = detail_seen(ROCK_SURF_PATCH, footprint);
    return found.share * near * shallow * sea * mix(0.25, patched * (0.35 + 0.65 * lace), seen);
}

// How steep the bed is at a point, from the field: its slope over a few metres, whichever way it goes. It says
// whether the sea there is a beach, a bank or a floor (`near_share`); the debug view `slope` shows it.
fn bed_steepness(uv_data: vec2<f32>) -> f32 {
    return length(depth_slope(uv_data));
}

// How wet the field is at its wettest within `WATER_BESIDE_METRES` of `uv_data`, east, west, north and south (a texel
// is a metre): whether there is measured water beside a place that has none.
const WATER_BESIDE_METRES: i32 = 8;

fn water_beside(uv_data: vec2<f32>) -> f32 {
    let texel = 1.0 / f32(DATA_ACROSS);
    var wettest = 0.0;
    for (var step = 2; step <= WATER_BESIDE_METRES; step = step + 2) {
        let reach = f32(step) * texel;
        wettest = max(wettest, max(
            max(field_at(uv_data + vec2<f32>(reach, 0.0)).w, field_at(uv_data - vec2<f32>(reach, 0.0)).w),
            max(field_at(uv_data + vec2<f32>(0.0, reach)).w, field_at(uv_data - vec2<f32>(0.0, reach)).w),
        ));
    }
    return wettest;
}

// The small waves on the sea as light and dark streaks along their crests, running with the wind: two noises drawn out
// across it, `sea_chop_size` metres from streak to streak. A tone, as a share of the colour, from about -1 to 1 times
// `sea_chop_tone`.
const CHOP_DRAWN_OUT: f32 = 4.0;
const CHOP_SPEED: f32 = 1.2;

fn sea_chop(point: vec2<f32>, time: f32, footprint: f32) -> f32 {
    let size = look_sea_chop_size();
    let seen = detail_seen(size, footprint);
    if (seen <= 0.0) {
        return 0.0;
    }
    let rows = down_wind(point);
    let way = rows.x - CHOP_SPEED * time;
    let along = rows.y;
    // bent by two slow waves, so the streaks are not rulers
    let bend = size * (0.45 * sin(along / (3.1 * size)) + 0.25 * sin(along / (1.3 * size) + 2.0));
    let chop = pasture_noise(vec2<f32>(along / (CHOP_DRAWN_OUT * size), (way + bend) / size), 1789u);
    return look_sea_chop_tone() * (smoothstep(0.55, 0.8, chop) - 0.7 * (1.0 - smoothstep(0.2, 0.45, chop))) * seen;
}

// The water: `water` is its colour from the picture, with the generator's tint.
// Returns the colour, and in w how much of the bed here the tide has uncovered (which is drawn whole,
// whatever the drawing's water cover says there). `sand_floor` is how much of the ground under it is bare sand, and
// `shore` how much of it is a strand (x) and how much of the sea's bed is mud (y).
fn living_water(point: vec2<f32>, uv: vec2<f32>, water: vec3<f32>, footprint: f32, stones: f32, sand_floor: f32, shore: vec2<f32>) -> vec4<f32> {
    let time = view.water.x;
    let uv_data = data_uv(uv);
    let field = field_at(uv_data);
    // how much of this water is the sea: a river is none and the sea all, and a mouth is between
    let sea_share = saturate(field.w - 1.0);
    // the field's depth is at high water; the tide takes the water down from it (`tide.rs`) by its share
    // of the tide's fall: all of it in the sea, in a river up from its mouth less the farther up (the
    // generator's `Water::tide`). On the field's last metre the tide's share is blended with the land's
    // (none), so it is the most of it within a metre: else that metre stays water.
    let texel = 1.0 / f32(DATA_ACROSS);
    let tide_near = max(
        max(tide_at(uv_data), max(tide_at(uv_data + vec2<f32>(texel, 0.0)), tide_at(uv_data - vec2<f32>(texel, 0.0)))),
        max(tide_at(uv_data + vec2<f32>(0.0, texel)), tide_at(uv_data - vec2<f32>(0.0, texel))),
    );
    let tide_fall = view.water.z * tide_near;
    let fall = min(tide_fall, fall_at_most(uv_data));
    let raw_depth = field.x - fall;
    // where a groove keeps a stream's water as the tide goes out, that water is the stream's, not the sea's:
    // the sea's swell does not run up it over the dry sand
    let swell_share = sea_share * (1.0 - smoothstep(0.0, 0.1, tide_fall - fall));
    let depth = max(raw_depth, look_depth_floor());
    let flow = current_at(point, uv_data);
    let toward = world.wind.yz;

    var colour = water;
    // where the sea and a fresh water meet the drawing has two fills and a line between them. The line is the
    // generator's and stays in the drawing; the living water's base is the drawing's colour averaged along the
    // way the sea share changes, over the width of that change (MOUTH_BLEND each side of the middle), so that
    // one tone goes over into the other as the water does and the eye finds no line.
    let mixing = smoothstep(0.0, 0.1, sea_share) * (1.0 - smoothstep(0.9, 1.0, sea_share));
    if (mixing > 0.0) {
        let probe = 6.0 / f32(DATA_ACROSS);
        let across = vec2<f32>(
            share_at(uv_data + vec2<f32>(probe, 0.0)) - share_at(uv_data - vec2<f32>(probe, 0.0)),
            share_at(uv_data + vec2<f32>(0.0, probe)) - share_at(uv_data - vec2<f32>(0.0, probe)),
        );
        if (length(across) > 0.0001) {
            let way = normalize(across) * (INNER_SPAN / f32(DATA_CELLS)) * (MOUTH_BLEND / 3.0);
            var sum = vec4<f32>(0.0);
            for (var tap = -3; tap <= 3; tap = tap + 1) {
                let weight = 1.0 - abs(f32(tap)) / 4.0;
                sum = sum + weight * textureSampleLevel(water_cover, water_cover_sampler, uv + way * f32(tap), 0.0);
            }
            if (sum.a > 0.001) {
                colour = mix(colour, sum.rgb / sum.a, mixing);
            }
        }
    }
    // the shallows are paler towards the bank and the deep a little darker
    // a pool of a bog or of damp ground is the drawing's water with no field (no depth, no wetness): it is not shallow,
    // only unmeasured, and a bog's keeps the drawing's colour (its peat water took the shallows' pale blue); damp
    // ground's is painted as a puddle (`puddled`)
    let measured = smoothstep(0.0, 0.05, field.w);
    // fresh water is darker and greyer than the sea, and darker still under its bank, where the reeds stand
    // in it and are mirrored: not paler, as the sea is over its sand
    // (`fresh_shares`: worked out over the metres round it, so the colour goes over across a mouth in no line)
    let fresh = textureSampleLevel(water_shore, water_data_sampler, uv_data, 0.0).y;
    // the sea is a muted grey-green over the drawing's blue, and everything that is not fresh water with it
    // (a marsh's creek no tide reaches and no sea is near has the marsh's own water, as the pools beside it)
    let salty = smoothstep(0.0, 0.2, max(tide_near, sea_share));
    let salt_water = (1.0 - fresh) * measured * salty;
    colour = mix(colour, look_sea_colour(), salt_water * look_sea_amount());
    colour = colour * (1.0 + salt_water * (1.0 + 0.5 * storm_strength()) * sea_chop(point, time, footprint));
    // a storm's sea is duller and greyer: the bubbles and spindrift in it
    if (storm_strength() > 0.0) {
        let exposed = storm_strength() * salt_water * reached(point);
        colour = mix(colour, look_storm_colour(), exposed * look_storm_amount());
        // the air over a gale's sea is full of drops: paler the harder it blows
        colour = mix(colour, HAZE_COLOUR, exposed * world.storm.z * look_storm_haze());
    }
    colour = mix(colour, look_fresh_colour(), fresh * look_fresh_amount());
    colour = mix(colour, look_still_colour(), (1.0 - fresh) * measured * (1.0 - salty));
    // and its skin is never quite still: long low swells of light across the wind
    let skin_seen = fresh * detail_seen(SKIN_ACROSS, footprint);
    if (skin_seen > 0.0) {
        let rows = down_wind(point);
        let on_the_skin = vec2<f32>(rows.y / SKIN_LONG, rows.x / SKIN_ACROSS - SKIN_SPEED * time);
        let skin = smoothstep(SKIN_FROM, SKIN_FULL, pasture_noise(on_the_skin, 1761u)) * pasture_noise(on_the_skin * 0.7, 1762u);
        // in patches, still water between: the same over a whole lake it was brushed metal
        let ruffled = smoothstep(0.35, 0.75, pasture_noise(point / SKIN_PATCH, 1763u));
        colour = colour * (1.0 + skin_seen * SKIN_TONE * skin * ruffled);
    }
    colour = mix(colour, look_fresh_bank_colour(), fresh * look_fresh_bank_amount() * (1.0 - smoothstep(0.0, look_shallow_depth(), depth)));
    let shallows = mix(look_still_shallow_colour(), look_shallow_colour(), salty);
    colour = mix(colour, shallows, (1.0 - fresh) * measured * look_shallow_amount() * (1.0 - smoothstep(0.0, look_shallow_depth(), depth)));
    colour = colour * (1.0 - look_deep_darken() * smoothstep(look_deep_from(), SEA_FLOOR, depth));

    // how far the water goes towards the wind before a bank, for the ripples and the white horses
    var fetch = 0.0;
    if (world.wind.x > ONSET) {
        fetch = clamp(fetch_upwind(uv_data, -toward) - FIELD_MARGIN, 0.0, RIPPLE_REACH);
    }
    var foam = 0.0;
    var horses = 0.0;
    var streaked = 0.0;
    var spray_haze = 0.0;
    // the white water at a steep shore, over the water and up the face the tide has uncovered
    var shore_foam = 0.0;
    if (swell_share > 0.01) {
        let slope = depth_slope(uv_data);
        let shore = shore_found(uv_data, raw_depth, fall);
        let white = shore_white_water(point, shore, world.sea.x * reached(point), time, footprint);
        // and over a slate coast's shallows broken patches between the rocks
        var patches = 0.0;
        if (has(LOOK_SLATE) && map_has_slate()) {
            patches = rock_surf(point, shore, raw_depth, world.sea.x * reached(point), time, footprint);
        }
        // and in a storm a seething band at the foot of any steep shore
        if (storm_strength() > 0.0) {
            patches = max(patches, storm_strength() * storm_foot(point, shore, time, footprint));
        }
        shore_foam = swell_share * max(white.x, patches);
        var relief = 0.0;
        if (storm_strength() > 0.0) {
            storm_high = highness_of(world.sea.x * reached(point));
            relief = bed_relief(uv_data);
        }
        let moving = swell(point, max(smoothed_depth(uv_data) - fall, look_depth_floor()), raw_depth, slope, flow, time, footprint, shore, white.y, relief);
        colour = colour * (1.0 + swell_share * moving.x);
        if (storm_strength() > 0.0) {
            let storm = swell_share * storm_strength() * reached(point) * smoothstep(0.15, 1.2, raw_depth);
            if (storm > 0.0) {
                colour = colour * (1.0 + storm * storm_sea(point, time, footprint));
            }
            // the air over the breakers of a high sea is full of spray (all of the generator's shelf breaks in one)
            spray_haze = storm * storm_high;
        }
        let laid = max(moving.y, max(white.x, patches));
        foam = swell_share * max(laid, carried_foam(point, uv_data, flow, time, footprint, laid));
        // white horses where the sea is open and deep enough to have crests of its own: none behind land, in a
        // creek or a harbour (a short fetch), or in the last shallows, which are the surf's
        // streaks lie on the open sea, beyond the breakers: none where the surf has its own foam or is shallow
        if (has(LOOK_STORM) && world.storm.z > 0.0 && foam < 0.4 * swell_share) {
            let open = reached(point) * smoothstep(30.0, 100.0, fetch) * smoothstep(1.2, 2.3, raw_depth);
            if (open > 0.0) {
                streaked = swell_share * open * foam_streaks(point, time, footprint);
            }
        }
        if (has(LOOK_STORM) && world.storm.y > WHITECAPS_SEEN_FROM && foam < swell_share) {
            let shelter = reached(point);
            let open = shelter * shelter * smoothstep(20.0, 80.0, fetch) * smoothstep(0.4, 1.6, raw_depth);
            if (open > 0.0) {
                horses = swell_share * open * white_horses(point, time, footprint);
            }
        }
    }

    // how much of a river it is: marks along the current, from none at a still water to all of them
    let flow_speed = length(flow);
    let river = smoothstep(look_river_from(), look_river_full(), flow_speed);
    var light = 0.0;
    // a storm's sea has no ripples' glints (its short waves are `storm_sea`), so none are looked for there
    let glints = 1.0 - storm_strength() * salt_water * reached(point);
    // ripples from the wind over the fetch this water has upwind; below the wind that raises
    // them the water is glassy and nothing is looked up
    if (world.wind.x > ONSET && glints > 0.004) {
        let ripples = ripples_at(fetch);
        let wave_length = ripples.y;
        if (ripples.w > 0.002) {
            let crest_way = vec2<f32>(-toward.y, toward.x);
            let velocity = mark_velocity(flow, toward * ripples.z, toward * world.wind.w);
            let half_length = max(look_ripple_length() * wave_length, 0.02);
            light = light + look_mark_strength() * marks(
                point, time, velocity, crest_way,
                clamp(look_ripple_cell() * wave_length, 0.25, 4.0), half_length, max(look_ripple_width() * half_length, 0.004),
                look_ripple_density() * ripples.w * (1.0 - look_ripple_river_calming() * river), look_ripple_life(), 11u, false, footprint,
            );
            light = light + look_gust_strength() * marks(
                point, time, velocity, crest_way,
                12.0 * wave_length, 3.6 * wave_length, 1.2 * wave_length,
                look_gust_density() * ripples.w * (1.0 - river), look_gust_life(), 23u, true, footprint,
            );
        }
    }
    // marks carried by a current, along it, longer and denser the faster it is
    if (river > 0.001 && glints > 0.004) {
        let velocity = mark_velocity(flow, vec2<f32>(0.0), toward * world.wind.w);
        light = light + look_mark_strength() * marks(
            point, time, velocity, flow / flow_speed,
            look_river_mark_cell(), look_river_mark_length() + look_river_mark_length_growth() * river, look_river_mark_width(), look_river_mark_density() * river, look_river_mark_life(), 37u, false, footprint,
        );
    }
    colour = mix(colour, look_mark_colour(), saturate(light) * glints);
    // the sea is clear enough near its edge to see the wet sand under it: the light down to the bed and
    // back up is taken out the same share each metre (`clarity.rs`), so the water fades into the sand
    // and its edge is no line
    let bed_seen = exp(-2.0 * LIGHT_FALLS_PER_METRE * max(raw_depth, 0.0));
    // (not looked up where less than half a step of the picture's colour would show: deep water is most of a sea)
    if (sea_share * bed_seen > 0.002) {
        let bed = mix(wet_sand(0.0), groyne_stones(point, field.x, footprint), stones);
        colour = mix(colour, bed, sea_share * bed_seen);
    }
    // the wash and the foam thin out over the last centimetres, where the water runs out on the sand
    let running_out = smoothstep(0.0, look_edge_depth(), raw_depth);
    colour = mix(colour, look_swash_colour(), look_swash_mix() * swell_share * running_out * (1.0 - smoothstep(0.02, 0.2, raw_depth)));
    let white_water = max(max(foam, horses), look_streak_strength() * streaked);
    colour = mix(colour, look_foam_colour(), look_foam_strength() * saturate(white_water) * running_out);
    colour = mix(colour, HAZE_COLOUR, 0.5 * spray_haze * look_storm_haze());
    // the bed the tide has uncovered, from the water's edge on (a centimetre of bed is enough for the edge to be
    // a line and not a step of the field's texels): the sea's wet sand, which its waves work, and mud where the
    // water is a river's or a line's, which no waves come up (the sea share), or the sea's sheltered from its waves
    // (the ground's sea mud), and the silt settles; but for the sea's sand washed in over a slufter's floor (the
    // ground's bare sand, `sand_floor`); and under a wood's edge on a sheltered creek its strand, wet
    let uncovered = 1.0 - smoothstep(-0.01, 0.0, raw_depth);
    if (uncovered > 0.0) {
        // the sea's share is read at its largest within two metres: on the field's last metres it falls to 0 with the
        // water, and the bed there was mud, a thin grey line along the sea's edge
        let sea_nearby = max(sea_share, max(
            max(share_at(uv_data + vec2<f32>(texel, 0.0)), share_at(uv_data - vec2<f32>(texel, 0.0))),
            max(share_at(uv_data + vec2<f32>(0.0, texel)), share_at(uv_data - vec2<f32>(0.0, texel))),
        ));
        let mud = max(1.0 - sea_nearby, shore.y) * (1.0 - sand_floor);
        // the waves' ripples, their crests along the shore: across the way the bed slopes. Not on the upper
        // beach face, which the wash of the waves planes smooth (`smooth_beach_depth` under high water), in
        // patches below it, and not in mud
        let slope = depth_slope(uv_data);
        let across = select(toward, normalize(slope), length(slope) > 0.0005);
        let amount = smoothstep(look_smooth_beach_depth(), 2.0 * look_smooth_beach_depth(), field.x)
            * ripple_patch(point, 53u) * (1.0 - mud);
        let shade = ripple_light_turning(point, across, WAVE_RIPPLE_LENGTH, WAVE_RIPPLE_HEIGHT, 0.5, amount, 51u, footprint);
        let floor = mix(wet_sand(-raw_depth) * shade, wet_mud(point, field.x, water, footprint), mud);
        let strand_wet = pow(pow(strand(point, footprint), vec3<f32>(2.2)) * look_wet_sand_light(), vec3<f32>(1.0 / 2.2));
        let bed = mix(mix(floor, strand_wet, shore.x), groyne_stones(point, field.x, footprint), stones);
        colour = mix(colour, bed, uncovered);
        // the run-up of a steep shore's waves up the face the tide uncovered
        colour = mix(colour, look_foam_colour(), look_foam_strength() * saturate(shore_foam) * uncovered);
    }
    // how much of it to draw whole: the uncovered bed up to the high-water line, where the field's depth
    // (at high water, smooth at a metre) comes to nothing; beyond it the field's wetness reaches onto the land
    return vec4<f32>(colour, uncovered * smoothstep(0.0, 0.03, field.x));
}

// How much of the sand at `point` has ripples, from 0 to 1: a smooth noise `ripple_patch_size` across, cut
// so that `ripple_patch_share` of the sand has them. Ripples lie in fields with smooth sand between, not
// evenly over a whole beach.
fn ripple_patch(point: vec2<f32>, salt: u32) -> f32 {
    let noise = value_noise3(vec3<f32>(point / look_ripple_patch_size(), 0.0), salt);
    let edge = 1.0 - look_ripple_patch_share();
    return smoothstep(edge - 0.08, edge + 0.08, noise);
}

// How much light ripples in sand give back at `point`, over what flat sand gives back: from the slope of
// the ripple there, under the light of the view (the sun's, or the drawing's own from the north west), so a
// low sun shows them and a high one hardly. `across` is the way the ripples go from crest to crest (the way
// the flow that made them went), `length` and `height` their size in metres (`sand.rs`), `stoss` the share of
// the length the side facing the flow takes. Each side is half a sine, so the slope has no corner. The crests
// wander: the phase is moved by two smooth noises, eight and three ripples across, by at most RIPPLE_WANDER of
// a ripple, so a crest bends gently over a few of its neighbours' lengths as real ones do. Seen from farther than the ripples are long it is 1, their average, and nothing is made.
// How far a ripple's crest strays from straight, in ripples: by eye. At more than about half of one the
// crests turn every way over a metre and a low sun shows blotches, not ripples.
const RIPPLE_WANDER: f32 = 0.6;

// Ripples whose way `across` turns from place to place (the waves', across the bed's slope): drawn on the two
// nearest of RIPPLE_WAYS fixed ways and blended. A ripple's phase is the point's distance along `across` in
// ripples, and the point is hundreds of metres from the world's origin, so a turn of `across` by a few
// hundredths of a degree, which the slope of the field's 1 m texels makes at every texel, moved the crests by a
// whole ripple: they broke up into a checkerboard of the texels (Pascal, 2026-12-13: "these sand wrinkles are not
// nice"). On a fixed way the phase does not move; only the blend does, and it is smooth.
const RIPPLE_WAYS: f32 = 16.0;

fn ripple_light_turning(point: vec2<f32>, across: vec2<f32>, length: f32, height: f32, stoss: f32, amount: f32, salt: u32, footprint: f32) -> f32 {
    let way = atan2(across.y, across.x) / TAU * RIPPLE_WAYS;
    let first = floor(way);
    // mostly one way, blended over the middle half between two (by eye: a wide blend reads as crossed ripples)
    let second_share = smoothstep(0.25, 0.75, way - first);
    var shade = 1.0;
    if (second_share < 1.0) {
        let angle = first / RIPPLE_WAYS * TAU;
        shade = ripple_light(point, vec2<f32>(cos(angle), sin(angle)), length, height, stoss, amount, salt, footprint);
    }
    if (second_share > 0.0) {
        let angle = (first + 1.0) / RIPPLE_WAYS * TAU;
        let second = ripple_light(point, vec2<f32>(cos(angle), sin(angle)), length, height, stoss, amount, salt, footprint);
        shade = mix(shade, second, second_share);
    }
    return shade;
}

fn ripple_light(point: vec2<f32>, across: vec2<f32>, length: f32, height: f32, stoss: f32, amount: f32, salt: u32, footprint: f32) -> f32 {
    // the detail's size is a share of a ripple (`ripple_detail`): a ripple is drawn only where it is many
    // pixels wide. With the whole ripple as its size it was half drawn at under the two pixels a repeat needs
    // and aliased into rings, and many of them in view at once read as a fault of the picture
    let seen = detail_seen(look_ripple_detail() * length, footprint) * amount;
    if (seen <= 0.0) {
        return 1.0;
    }
    let wander = RIPPLE_WANDER * (value_noise3(vec3<f32>(point / (8.0 * length), 0.0), salt) - 0.5)
        + 0.3 * RIPPLE_WANDER * (value_noise3(vec3<f32>(point / (3.0 * length), 0.0), salt + 1u) - 0.5);
    let phase = fract(dot(point, across) / length + wander);
    // where on the half sine of its side the point is, and how fast that side climbs per metre
    var side_phase: f32;
    var side_length: f32;
    if (phase < stoss) {
        side_phase = phase / stoss - 0.5;
        side_length = stoss * length;
    } else {
        side_phase = (phase - stoss) / (1.0 - stoss) + 0.5;
        side_length = (1.0 - stoss) * length;
    }
    // a crest is not as high all along: it fades out and begins again a few ripples on, which is what
    // makes the ends and forks of real ones (by eye: from a third of its height to all of it)
    let crest = mix(0.35, 1.0, smoothstep(0.3, 0.65, value_noise3(vec3<f32>(point / (5.0 * length), 0.0), salt + 2u)));
    // the height is height / 2 * sin(pi * side_phase): its slope along `across`
    let slope = crest * 0.25 * height * TAU * cos(0.5 * TAU * side_phase) / side_length;
    // the beam's light on the face, over the beam's on level ground; the sky lights both alike
    let light = view.light.xyz;
    let beam = max(light.z - slope * dot(light.xy, across), 0.0) / sqrt(1.0 + slope * slope) / max(light.z, 0.01);
    let sky = view.ground.x;
    // a share of light, as the share of an encoded colour (the picture's colours are encoded)
    return mix(1.0, pow(sky + (1.0 - sky) * beam, 1.0 / 2.2), seen);
}

// A groyne's stones (the tiles' `Grounds::groyne_stones`), the dam's sides under high water, which the falling tide
// uncovers: the heap of boulders on its crest is a model (`landmarks/groyne_stones.rs`), and this paints the rest as
// those boulders seen from above, about `STONE_ACROSS` metres across, each rounded, lighter in its middle and darker
// to its rim, darker still in the gaps, in the model's tones as the sea wets them, and green with weed where they
// lie `depth` metres under high water and more, which only the lowest tides uncover. Set blocks with thin lines
// between them read as paving (Pascal, 2026-12-18). By eye; seen from too far for a boulder, their mean.
const STONE_ACROSS: f32 = 1.1;
const STONE_DARK: vec3<f32> = vec3<f32>(0.32, 0.30, 0.27);
const STONE_LIGHT: vec3<f32> = vec3<f32>(0.47, 0.46, 0.43);
const STONE_RIM: f32 = 0.35;
const STONE_GAP: f32 = 0.6;
const STONE_WEED: vec3<f32> = vec3<f32>(0.2, 0.27, 0.11);
const STONE_WEED_FROM: f32 = 0.3;
fn groyne_stones(point: vec2<f32>, depth: f32, footprint: f32) -> vec3<f32> {
    let at = point / STONE_ACROSS;
    let cell = vec2<i32>(floor(at));
    // the nearest boulder's middle, and the second nearest, among the cells round this one
    var nearest = 9.0;
    var second = 9.0;
    var tone = 0.5;
    for (var row = -1; row <= 1; row = row + 1) {
        for (var column = -1; column <= 1; column = column + 1) {
            let other = cell + vec2<i32>(column, row);
            let random = hash4(other, 1907u);
            let middle = vec2<f32>(other) + 0.15 + 0.7 * random.xy;
            let distance = length(at - middle);
            if (distance < nearest) {
                second = nearest;
                nearest = distance;
                tone = random.z;
            } else if (distance < second) {
                second = distance;
            }
        }
    }
    let rounded = 1.0 - STONE_RIM * smoothstep(0.05, 0.6, nearest);
    let gap = 1.0 - smoothstep(0.0, 0.22, second - nearest);
    let boulder = mix(STONE_DARK, STONE_LIGHT, tone) * rounded * (1.0 - STONE_GAP * gap);
    let mean = mix(STONE_DARK, STONE_LIGHT, 0.5) * (1.0 - 0.5 * STONE_RIM) * (1.0 - 0.3 * STONE_GAP);
    let stone = mix(mean, boulder, detail_seen(STONE_ACROSS, footprint));
    return mix(stone, STONE_WEED, 0.7 * smoothstep(STONE_WEED_FROM, STONE_WEED_FROM + 0.4, depth));
}

// The bare rock of a cliff (`rock.rs`): where a kind's ground is steeper than turf holds, its colour is made here from
// the world's position and height and not taken from the chunk's picture, which is a top view at a pixel a metre and
// on a face of 75 degrees would be smeared 3.7 m up each metre of mesh. Each rock's beds, bands, joints and brow are a
// row of `ROCKS` and its bands rows of `ROCK_BANDS`, written in front of this file from `rock.rs`; its colours are
// keys of `water.look` under its name (`rock_palette`). So the face is crisp at any zoom, nothing of the drawing
// (its contours and their numbers, the hexes' edges, a path) is on it, and it takes the sun as a face does.

// A rock, as `rock::constants` writes it.
struct RockBeds {
    // the cosine and the sine of the beds' dip, and the way they dip down towards, east and north
    dip: vec4<f32>,
    // its first band in `ROCK_BANDS` and how many it has, a nodule's length and the share of gaps between them
    bands: vec4<f32>,
    // over how many metres a seam runs on and breaks off, and how much of it is there; the joints' spacing; over how
    // many metres of the beds its bands repeat (0 for never)
    seams: vec4<f32>,
    // the slope it is bare from, the slope down to which its soil caps the brow and from which the face is its face
    // (the soil's wash stains the brow's rounding between), and the height of the splash zone over the water
    brow: vec4<f32>,
}

// A rock's colours, and the few of its marks that are choices of the eye: the face high up and low down and how
// high the low colour goes, the brow's stain and soil, its bands and how strongly they show, the splash zone low and
// high and how much of the high band is patches of it (the rock between), and the shingle of its foot.
struct RockPalette {
    face: vec3<f32>,
    lower: vec3<f32>,
    lower_to: f32,
    stain: vec3<f32>,
    soil: vec3<f32>,
    band: vec3<f32>,
    band_strength: f32,
    splash_dark: vec3<f32>,
    splash_high: vec3<f32>,
    splash_patches: f32,
    shingle: vec3<f32>,
    shingle_light: vec3<f32>,
}

// The colours of rock number `rock` (1 is the first of `ROCKS`), each under the rock's own name in `water.look`.
fn rock_palette(rock: i32) -> RockPalette {
    switch rock {
        case 2: {
            // slate has no foot (`rock::Rock::foot`): its shingle is never drawn
            return RockPalette(
                look_slate_face(),
                look_slate_lower(),
                look_slate_lower_to(),
                look_slate_stain(),
                look_slate_soil(),
                look_slate_bed(),
                look_slate_bed_strength(),
                look_slate_splash_dark(),
                look_slate_splash_lichen(),
                look_slate_lichen_patches(),
                vec3<f32>(0.0),
                vec3<f32>(0.0),
            );
        }
        default: {
            return RockPalette(
                look_chalk_face(),
                look_chalk_lower(),
                look_chalk_lower_to(),
                look_chalk_stain(),
                look_chalk_soil(),
                // chalk has no bands (`rock::CHALK`)
                vec3<f32>(0.0),
                0.0,
                look_chalk_splash_dark(),
                look_chalk_splash_green(),
                1.0,
                look_chalk_shingle(),
                look_chalk_shingle_light(),
            );
        }
    }
}

// The slope one way that a byte of the mesh stands for (`rock::gradient_byte`), from the byte over 255.
fn rock_gradient(byte: f32) -> f32 {
    return (round(byte * 255.0) - 127.0) * ROCK_GRADIENT_MOST / 127.0;
}

// How much of a pixel `pixel` wide, its middle `offset` from the middle of a line `width` wide, the line covers:
// the box filter of the line, exact, so a line thinner than a pixel is drawn as faint as it is thin and not
// broken into dashes.
fn line_cover(offset: f32, width: f32, pixel: f32) -> f32 {
    let size = max(pixel, 1e-4);
    let overlap = min(offset + 0.5 * size, 0.5 * width) - max(offset - 0.5 * size, -0.5 * width);
    return clamp(overlap / size, 0.0, 1.0);
}

// How far either side of a joint its re-entrant reaches, in metres, for the debug view: narrow, 0.05 to 0.1 of the
// face's height between buttresses (Fan Bay, 100 m: `docs/coast-look-references.md`, P), so 3 m either side of the
// crack. The face is not darkened there: the fold's turn from the light is all that shows of it.
const GULLY_WIDTH: f32 = 3.0;
// From what height of a face its buttresses begin to show and at what height they are whole, in metres: a low bluff
// of 16 m is a plain face with fine rills (Seven Sisters' dips, Cuckmere: no gullies), the 100 m at Fan Bay and
// Dover rounded buttresses 30 to 60 m apart (P). By eye between the two.
const RELIEF_FROM: f32 = 25.0;
const RELIEF_WHOLE: f32 = 70.0;
// How far apart the rills and grooves that score a buttress are, in metres: from tens of centimetres to a metre or two
// (the references, P); two scales, the finer half as strong.
const RILL: f32 = 1.2;
const RILL_FINE: f32 = 0.4;

// The point of the face's foot that a point of the face stands over, in the world's east and north: down the face's
// fall line by its height over its slope, so what is made of it runs straight down the face whichever way the face
// looks. Over the brow's rounding, flatter than the face, the face's own slope: there the height over the local slope
// would throw the point tens of metres out for a metre of ground and draw the pattern across the brow.
fn fall_line_foot(world: vec2<f32>, height: f32, gradient: vec2<f32>, beds: RockBeds) -> vec2<f32> {
    let slope = max(length(gradient), 0.01);
    return world - gradient / slope * height / max(slope, beds.brow.z);
}

// The joints at a point of a face: the edges of a pattern of cells laid out over the face's foot (`fall_line_foot`),
// so each edge runs down the face, and each cell is a buttress between two re-entrants. A buttress is rounded, like
// a fold of a curtain (the references: rounded convex buttresses, never a grid of tidy joints): its middle faces out,
// its flanks turn away and turn back into the re-entrant, so the face's turn is a smooth wave across it with no edge
// anywhere, and least at the crack. A face `face_height` high has as much of it as its height allows (`RELIEF_FROM`).
// In x how far the face is turned about the upright there (radians, positive counter-clockwise), in y how much lighter
// or darker its chalk is (a buttress's own tone and its rills), in z nothing, in w how deep into a re-entrant the
// point is (1 at the crack), for the debug view.
fn rock_joints(world: vec2<f32>, height: f32, gradient: vec2<f32>, beds: RockBeds, face_height: f32, footprint: f32) -> vec4<f32> {
    let spacing = beds.seams.z;
    let seen = detail_seen(spacing, footprint);
    if (seen <= 0.0) {
        return vec4<f32>(0.0);
    }
    let foot = fall_line_foot(world, height, gradient, beds);
    let at = foot / spacing;
    let cell = vec2<i32>(floor(at));
    // the nearest middle of a buttress
    var nearest = 9.0;
    var middle = vec2<f32>(0.0);
    var buttress = cell;
    for (var row = -1; row <= 1; row = row + 1) {
        for (var column = -1; column <= 1; column = column + 1) {
            let other = cell + vec2<i32>(column, row);
            let place = vec2<f32>(other) + hash4(other, 2101u).xy;
            let distance = length(at - place);
            if (distance < nearest) {
                nearest = distance;
                middle = place;
                buttress = other;
            }
        }
    }
    // the way along the face (counter-clockwise from facing out)
    let outward = -gradient / max(length(gradient), 1e-4);
    let along = vec2<f32>(-outward.y, outward.x);
    // the distance along the face to the nearest edge, the plane half way to another middle, in metres: the face is a
    // line over the cells (it is all at its foot), and an edge that runs nearly with it is crossed far away or never,
    // so the distance to it straight across would make a re-entrant as long as the two run together
    var edge = 9.0;
    for (var row = -1; row <= 1; row = row + 1) {
        for (var column = -1; column <= 1; column = column + 1) {
            let other = buttress + vec2<i32>(column, row);
            if (all(other == buttress)) {
                continue;
            }
            let place = vec2<f32>(other) + hash4(other, 2101u).xy;
            let across = normalize(place - middle);
            edge = min(edge, dot(0.5 * (middle + place) - at, across) / max(abs(dot(across, along)), 0.05));
        }
    }
    let metres = edge * spacing;
    // which side of the buttress's middle the point is, along the face, and how far from the crack (0) to the middle
    // (1), by the distances to the two: the wave is nothing at both, so it is the same either side of each
    let side = sign(dot(at - middle, along));
    let to_middle = abs(dot(at - middle, along)) * spacing;
    let across_buttress = clamp(metres / max(metres + to_middle, 1e-3), 0.0, 1.0);
    let relief = smoothstep(RELIEF_FROM, RELIEF_WHOLE, face_height);
    let turn = side * sin(3.14159265 * across_buttress) * relief * look_rock_panel_turn() * 0.0174533;
    let random = hash4(buttress, 2102u);
    let rills = (value_noise3(vec3<f32>(foot / RILL, 0.0), 2103u) - 0.5) * detail_seen(RILL, footprint)
        + 0.5 * (value_noise3(vec3<f32>(foot / RILL_FINE, 1.0), 2104u) - 0.5) * detail_seen(RILL_FINE, footprint);
    let tone = (random.y - 0.5) * 2.0 * look_rock_panel_tone() * relief + rills * look_rock_rills();
    let gully = (1.0 - smoothstep(0.0, GULLY_WIDTH, metres)) * detail_seen(GULLY_WIDTH, footprint) * relief;
    return vec4<f32>(turn * seen, tone * seen, 0.0, gully * seen);
}

// Slate's stone: slabs as tilted planes, each many-sided and its own tone, pale along its top and darker on the side
// under it, a few deep gaps between slabs and thin straight cracks that break them into blocks. The form is told by
// light, not by lines (the sketches of the Cornish coast and photographs, `docs/coast-look-references.md` section 7;
// sizes and tones by eye).
const CRAG_BROKEN: f32 = 2.2;
// (the pattern's sizes, the frame of the beds, the joints' and the gaps' widths and from how near the stone takes its
// near form are `slate_stone.rs`'s, whose twin of this is what the tests look for holes and slivers in)

// How much the slabs' and the blocks' own tones differ.
const SLATE_SLAB_TONE: f32 = 0.15;
const SLATE_BLOCK_TONE: f32 = 0.06;
// How much a block's face slopes from its lit side to its shaded one, and how much its two edges do.
const SLATE_FACET: f32 = 0.26;
const SLATE_RIM: f32 = 0.32;
// How dark the cracks round the blocks are, and the deep gaps between some slabs.
const SLATE_CRACK: f32 = 0.66;
const SLATE_GAP_DARK: f32 = 0.48;
const SLATE_GRAIN: f32 = 0.05;
// The share of the blocks with ochre lichen on their upper edges.
const SLATE_LICHEN_SHARE: f32 = 0.7;

struct SlateCell {
    // the point from the cell's middle, in metres (east, north, up)
    from_middle: vec3<f32>,
    // the metres to its nearest edge and which way that edge lies, a unit vector
    edge: f32,
    outward: vec3<f32>,
    // its own numbers, and numbers of that edge, the same from both sides of it
    own: vec4<f32>,
    pair: vec4<f32>,
}

// Three numbers in 0 to 1 of a cell, in one round (pcg3d, Jarzynski and Olano 2020): a lattice asks them of sixteen
// cells a pixel.
fn slate_hash(cell: vec3<i32>, salt: u32) -> vec3<f32> {
    var v = bitcast<vec3<u32>>(cell) * 1664525u + vec3<u32>(salt, 1013904223u, salt * 747796405u + 2891336453u);
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    v = v ^ (v >> vec3<u32>(16u));
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    return vec3<f32>(v >> vec3<u32>(8u)) / 16777216.0;
}

// The two nearest middles of a lattice to a point, with their cells and how far they are, squared, in cells.
struct SlateNearest {
    middle: vec3<f32>,
    other: vec3<f32>,
    cell: vec3<i32>,
    neighbour: vec3<i32>,
    nearest: f32,
    next: f32,
}

fn slate_nearer(found: ptr<function, SlateNearest>, at: vec3<f32>, here: vec3<i32>, spread: f32, salt: u32) {
    let centre = vec3<f32>(here) + 0.5 + spread * (slate_hash(here, salt) - 0.5);
    let scaled = dot(at - centre, at - centre);
    if (scaled < (*found).nearest) {
        (*found).next = (*found).nearest;
        (*found).other = (*found).middle;
        (*found).neighbour = (*found).cell;
        (*found).nearest = scaled;
        (*found).middle = centre;
        (*found).cell = here;
    } else if (scaled < (*found).next) {
        (*found).next = scaled;
        (*found).other = centre;
        (*found).neighbour = here;
    }
}

// The cell of `world` in a lattice of cells `size` metres in the frame of the beds, each with its middle moved
// within its place: many-sided, with straight edges. The nearest middle is looked for in the eight cells round the
// point, and `whole` in the cells past them too where a middle moved this way could be as near: without them a piece of
// another cell stands here and there in a block with no edge round it, which seen near looks like a hole in the wall.
fn slate_cell(world: vec3<f32>, size: vec3<f32>, spread: f32, salt: u32, whole: bool) -> SlateCell {
    let at = vec3<f32>(dot(world, BED_STRIKE), dot(world, BED_NORMAL), dot(world, BED_DIP)) / size;
    let first = vec3<i32>(floor(at - 0.5));
    var found = SlateNearest(vec3<f32>(0.0), vec3<f32>(0.0), vec3<i32>(0), vec3<i32>(0), 1.0e9, 1.0e9);
    for (var corner = 0; corner < 8; corner = corner + 1) {
        slate_nearer(&found, at, first + vec3<i32>(corner & 1, (corner >> 1) & 1, (corner >> 2) & 1), spread, salt);
    }
    if (whole) {
        // how near a middle past the eight can be on each side, and how near it has to be to matter
        let along = at - 0.5 - vec3<f32>(first);
        let reach = min(sqrt(found.next), sqrt(found.nearest) + SLATE_EDGE_REACH);
        let low = select(vec3<i32>(0), vec3<i32>(-1), along + 1.0 - 0.5 * spread < vec3<f32>(reach));
        let high = select(vec3<i32>(1), vec3<i32>(2), 2.0 - along - 0.5 * spread < vec3<f32>(reach));
        if (any(low < vec3<i32>(0)) || any(high > vec3<i32>(1))) {
            for (var up = low.z; up <= high.z; up = up + 1) {
                for (var row = low.y; row <= high.y; row = row + 1) {
                    for (var column = low.x; column <= high.x; column = column + 1) {
                        let step = vec3<i32>(column, row, up);
                        if (any(step < vec3<i32>(0)) || any(step > vec3<i32>(1))) {
                            slate_nearer(&found, at, first + step, spread, salt);
                        }
                    }
                }
            }
        }
    }
    let middle = found.middle;
    let other = found.other;
    let cell = found.cell;
    let neighbour = found.neighbour;
    let towards = normalize(other - middle);
    // the edge is the plane half way between the two middles; in metres it is as far as that plane is in the world
    let across = towards / size;
    let edge = dot(0.5 * (middle + other) - at, towards) / length(across);
    let world_outward = BED_STRIKE * across.x + BED_NORMAL * across.y + BED_DIP * across.z;
    let apart = (at - middle) * size;
    let low = min(cell, neighbour);
    let high = max(cell, neighbour);
    return SlateCell(
        BED_STRIKE * apart.x + BED_NORMAL * apart.y + BED_DIP * apart.z,
        edge,
        normalize(world_outward),
        hash4(vec2<i32>(cell.x, cell.y * 7919 + cell.z), salt + 1u),
        hash4(vec2<i32>(low.x * 31 + high.x, (low.y * 7919 + low.z) * 31 + high.y * 7919 + high.z), salt + 2u),
    );
}

// How much longer the way to an edge is on a face looking along `normal` than straight through the stone, the edge's
// plane looking along `outward`: 1 where the face cuts it square, less the more it is cut at a slant.
fn slate_crossing(outward: vec3<f32>, normal: vec3<f32>) -> f32 {
    let along = dot(outward, normal);
    return sqrt(max(1.0 - along * along, 1.0e-4));
}

// How much of a pixel a line of half width `width` metres covers, `edge` metres away.
fn slate_line(width: f32, edge: f32, footprint: f32) -> f32 {
    let pixel = max(footprint, 0.02);
    return clamp((width - edge) / pixel + 0.5, 0.0, 1.0) * min(1.0, 2.0 * width / pixel);
}

const SLATE_LICHEN: vec3<f32> = vec3<f32>(0.60, 0.46, 0.17);
const SLATE_ROCK: i32 = 2;
const SLATE_FILL: vec3<f32> = vec3<f32>(0.443, 0.427, 0.282);
// The drawing's light on a slope, the most it lightens or darkens it, and how much brighter or darker than flat ground
// takes that (`LIGHT`, `MAX_LAND_OPACITY`, `FULL_SHADE` and `DEAD_BRIGHTNESS` of the tiles' `shading.rs`).
const DRAWN_LIGHT: vec3<f32> = vec3<f32>(-0.5, 0.5, 0.7071);
const DRAWN_SHADE_MOST: f32 = 0.3;
const DRAWN_SHADE_FULL: f32 = 0.5;
const DRAWN_SHADE_FROM: f32 = 0.02;

// How far open a gap is at `world`, 0 to 1: it opens and closes along itself every `long` metres, from `start` on.
fn slate_open(world: vec3<f32>, long: f32, start: f32) -> f32 {
    let along = dot(world, vec3<f32>(0.62, 0.47, 0.63)) / long + start;
    return smoothstep(0.05, 0.9, abs(fract(along) - 0.5) * 2.0);
}

// How much of a crag stands on ground of this slope, whose wall is bare from `bare` on: seen near, none where the wall
// may begin. A crag is broken smaller than the wall, and one that met it was a patch of other stone in the wall with no
// edge round it, like a hole.
fn slate_crag_off_the_wall(slope: f32, bare: f32, near: f32) -> f32 {
    return 1.0 - near * smoothstep(bare - 0.35, bare - 0.15, slope);
}

// How much of its near form the stone takes, where the world changes by `across` and `down` over a pixel: all of it from
// a walk, none from above.
fn slate_near(across: vec3<f32>, down: vec3<f32>) -> f32 {
    return 1.0 - smoothstep(SLATE_NEAR, SLATE_FAR, min(length(across), length(down)));
}

// In x what the rock's colour at `world` is multiplied by for its stone, in y how much of it is ochre lichen, in z how
// much is grass in a pocket on a block's top. `normal` is the way the ground faces and `near` how much of its near form
// the stone takes (`slate_near`). Seen near, the deep gaps are joints between the blocks grown wider: from above they
// run along the slabs, a second pattern, and so across the blocks, where from a walk they were black slivers a metre
// wide lying over the stone. And an edge is as wide on the face as it is through the stone, or where the face cuts
// it at a slant the line is a wedge.
fn slate_slabs(world: vec3<f32>, normal: vec3<f32>, near: f32, footprint: f32) -> vec3<f32> {
    let seen = detail_seen(SLATE_SLAB.y, footprint);
    if (seen <= 0.0) {
        return vec3<f32>(1.0, 0.0, 0.0);
    }
    let whole = near > 0.0;
    let slab = slate_cell(world, SLATE_SLAB, SLATE_SLAB_SPREAD, SLATE_SLAB_SALT, whole);
    // (a slab's own tone goes sooner than its edges: on a wall seen nearly edge on, one squeezed slab stood as a post)
    // (and near it fades towards the slab's edge, which would cut a block in two tones)
    var tone = 1.0 + (slab.own.x - 0.5) * 2.0 * SLATE_SLAB_TONE * detail_seen(SLATE_SLAB.y, 2.0 * footprint)
        * mix(1.0, smoothstep(0.0, 1.5, slab.edge), near);
    // how far the few deep gaps between slabs are open here, opening and closing along an edge
    var open = 0.0;
    if (slab.pair.x < SLATE_GAP_SHARE) {
        // (a wave along the edge, its length and place the edge's own)
        open = slate_open(world, 9.0 + 12.0 * slab.pair.y, slab.pair.w) * (0.4 + 0.6 * slab.pair.z);
    }
    var lichen = 0.0;
    var grass = 0.0;
    let block_seen = detail_seen(SLATE_BLOCK.y, footprint);
    if (block_seen > 0.0) {
        let block = slate_cell(world, SLATE_BLOCK, SLATE_BLOCK_SPREAD, SLATE_BLOCK_SALT, whole);
        let block_edge = block.edge / mix(1.0, slate_crossing(block.outward, normal), near);
        // a block is a solid: its face slopes its own way, lit towards the sun, and its edges are lit above and
        // shaded below
        let slope = normalize(DRAWN_LIGHT + 1.4 * (block.own.yzw - 0.5));
        let across = clamp(dot(block.from_middle, slope) / 1.4, -1.0, 1.0);
        let edge = 1.0 - smoothstep(0.08, 0.3 + 0.25 * block.own.y, block_edge);
        let turned = clamp(1.6 * dot(block.outward, DRAWN_LIGHT), -1.0, 1.0);
        tone += block_seen * ((block.own.x - 0.5) * 2.0 * SLATE_BLOCK_TONE + across * SLATE_FACET * 0.5
            + edge * turned * SLATE_RIM * select(1.0, 0.6, turned > 0.0));
        // seen near, some joints are deep, each opening and closing along itself
        let deep = near * select(0.0, slate_open(world, SLATE_DEEP_LONG * (0.5 + block.pair.z), block.pair.x),
            block.pair.w < SLATE_DEEP_SHARE);
        let crack = slate_line(SLATE_JOINT + SLATE_JOINT_MORE * block.pair.y * block.pair.y + SLATE_JOINT_DEEP * deep,
            block_edge, footprint);
        // strong where slabs meet, faint or nearly gone in the middle of a face
        let busy = 1.0 - smoothstep(0.2, 1.6, slab.edge);
        // (and near none is so faint that the tip of a block in the face has no edge round it, which looks like a hole)
        let own_strength = mix(0.2 + 1.2 * block.pair.x * block.pair.x, 0.7 + 0.6 * block.pair.x, busy);
        let strength = mix(max(own_strength, SLATE_JOINT_SEEN * near), 1.1, deep);
        // and a finer crack aslant into some blocks, from an edge, thinning to nothing
        var split = 0.0;
        if (block.own.y > 0.45) {
            let way = normalize(cross(vec3<f32>(block.own.z - 0.5, block.own.w - 0.5, 0.7), BED_NORMAL) + 0.001);
            let off = abs(dot(block.from_middle, way) - (block.own.x - 0.5) * 1.2)
                / mix(1.0, slate_crossing(way, normal), near);
            split = slate_line(0.035 * (1.0 - smoothstep(0.1, 1.1, block_edge)), off, footprint);
        }
        tone *= 1.0 - max(crack * strength, split) * SLATE_CRACK * block_seen;
        // ochre lichen along upper edges, and grass where a block's top holds soil
        let upper = (1.0 - smoothstep(0.1, 0.7, block_edge)) * max(block.outward.z, 0.0);
        let lichen_seen = detail_seen(0.55, footprint);
        if (lichen_seen > 0.0 && upper > 0.05 && block.own.z < SLATE_LICHEN_SHARE) {
            let speckle = smoothstep(0.35, 0.75, value_noise3(world / 0.22, 2607u));
            lichen = smoothstep(0.5, 0.68, value_noise3(world / 0.9, 2605u)) * min(2.0 * upper, 1.0) * lichen_seen
                * (0.35 + 0.65 * speckle);
        }
        // grass lies along the upper edges, further down than lichen
        let ledge = (1.0 - smoothstep(0.2, 1.3, block_edge)) * max(block.outward.z, 0.0);
        if (lichen_seen > 0.0 && ledge > 0.05) {
            grass = smoothstep(0.5, 0.62, value_noise3(world / 2.4, 2606u)) * min(2.0 * ledge, 1.0) * lichen_seen;
        }
    }
    // the deep gaps as they are from above, between slabs only
    if (open > 0.0 && near < 1.0) {
        let gap = slate_line(SLATE_GAP_WIDTH * open, slab.edge, footprint) * (1.0 - near);
        tone = mix(tone, SLATE_GAP_DARK, gap);
        lichen *= 1.0 - gap;
    }
    // fine grain, quiet beside the cracks
    let grain_seen = detail_seen(0.25, footprint);
    if (grain_seen > 0.0) {
        let grit = vec3<i32>(floor(vec3<f32>(dot(world, BED_STRIKE), dot(world, BED_NORMAL), dot(world, BED_DIP) * 0.35)
            / 0.14));
        tone += (slate_hash(grit, 2626u).x - 0.5) * 2.0 * SLATE_GRAIN * grain_seen;
    }
    return vec3<f32>(mix(1.0, tone, seen), lichen * 0.85 * seen, grass * seen);
}

// How big a patch of the splash zone's high band is, in metres: the orange lichen's patches on the ledges of a slate
// wall, flecks from the cliff top (P); by eye.
const SPLASH_PATCH: f32 = 1.5;

// The share of the nearest of a rock's bands that is seen, in metres of the beds, in pixels: for the size of the
// pattern, 2 m: about the middle of how far apart the slate's beds lie (`rock::slate_bands`).
const BAND_SEEN: f32 = 2.0;

// How much of a pixel at `world` (east, north, up) the rock's bands cover: the nearest band to the point's height
// in the beds, broken into stretches along the face (a seam is semi-continuous) and into nodules in them, each with
// gaps; from too far for a nodule its mean along the band, from too far for a stretch its share. `bed_pixel` is how
// many metres of the beds a pixel spans there.
fn rock_bands(world: vec3<f32>, beds: RockBeds, bed_pixel: f32, footprint: f32) -> f32 {
    let seen = detail_seen(BAND_SEEN, footprint);
    if (seen <= 0.0) {
        return 0.0;
    }
    let up = vec3<f32>(-beds.dip.zw * beds.dip.y, beds.dip.x);
    // the height in the beds, within a repeat where its bands repeat
    let repeat = beds.seams.w;
    let bed = select(dot(world, up), dot(world, up) - repeat * floor(dot(world, up) / max(repeat, 1e-3)), repeat > 0.0);
    let first = i32(beds.bands.x);
    let count = i32(beds.bands.y);
    // a rock with no bands
    if (count <= 0) {
        return 0.0;
    }
    // the bands are lowest first: the first over the bed's height by halving, and the nearest of it and the one under
    var low = first;
    var high = first + count;
    while (low < high) {
        let middle = (low + high) / 2;
        if (ROCK_BANDS[middle].x < bed) {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    let over = min(low, first + count - 1);
    let under = max(low - 1, first);
    var index = select(over, under, abs(bed - ROCK_BANDS[under].x) < abs(bed - ROCK_BANDS[over].x));
    var nearest = bed - ROCK_BANDS[index].x;
    // across the ends of a repeat: the first band of the next or the last of the one before
    if (repeat > 0.0) {
        let next = bed - (ROCK_BANDS[first].x + repeat);
        if (abs(next) < abs(nearest)) {
            nearest = next;
            index = first;
        }
        let before = bed - (ROCK_BANDS[first + count - 1].x - repeat);
        if (abs(before) < abs(nearest)) {
            nearest = before;
            index = first + count - 1;
        }
    }
    let thickness = ROCK_BANDS[index].y;
    if (abs(nearest) > thickness + bed_pixel) {
        return 0.0;
    }
    // the stretches it runs in: smooth noise along the face, its own for each band
    let stretch = beds.seams.x;
    let present = beds.seams.y;
    let along = value_noise3(vec3<f32>(world.xy / stretch, f32(index) * 3.0), 2201u);
    // smooth noise is near a half more often than near 0 or 1: a stretch is where it is under 0.25 + present / 2,
    // which is about `present` of the band's length (by eye, on the debug view)
    let threshold = 0.25 + 0.5 * present;
    let in_a_stretch = mix(present, 1.0 - smoothstep(threshold - 0.04, threshold + 0.04, along), detail_seen(stretch, footprint));
    // the nodules: a cell of the world a nodule long holds one or a gap, its size and its height in the band each
    // its own; seen from too far, the band's mean thickness of flint
    let nodule_length = beds.bands.z;
    let gaps = beds.bands.w;
    let at = world.xy / nodule_length;
    let cell = vec2<i32>(floor(at)) + vec2<i32>(index * 7919, index * 104729);
    let random = hash4(cell, 2202u);
    let size = 0.6 + 0.8 * random.y;
    let middle = floor(at) + 0.3 + 0.4 * random.zw;
    let from_middle = length(at - middle) / (0.5 * size);
    let here = thickness * size * sqrt(max(1.0 - from_middle * from_middle, 0.0)) * select(0.0, 1.0, random.x >= gaps);
    let lift = (random.z - 0.5) * 0.5 * thickness;
    let nodule = line_cover(nearest - lift, here, bed_pixel);
    // a nodule's mean over its cell is about a third of the cell's length at the band's thickness, times the share
    // that are not gaps
    let mean = line_cover(nearest, thickness * 0.4 * (1.0 - gaps) / 0.7, bed_pixel);
    let cover = mix(mean, nodule, detail_seen(nodule_length, footprint));
    return cover * in_a_stretch * seen;
}

// The size of a pebble of the shingle at a cliff's foot, and of the mottle of its wet and dry patches, in metres;
// by eye (no grain size is published for these beaches: figures, section 6). Flint pebbles a few centimetres to a
// decimetre, drawn as cells of the size they are seen as.
const PEBBLE: f32 = 0.22;
const SHINGLE_MOTTLE: f32 = 0.9;

// The shingle at a cliff's foot: rounded flint, grey brown, a flat mottled tone with a few light cobbles of the rock
// among it, the share of them `look_rock_light_pebbles`: each cell of `PEBBLE` holds a round pebble of its own tone,
// with the darker gaps between; from too far for a pebble, their mean.
fn rock_shingle(world: vec2<f32>, palette: RockPalette, footprint: f32) -> vec3<f32> {
    let mottle = (value_noise3(vec3<f32>(world / SHINGLE_MOTTLE, 0.0), 2301u) - 0.5) * 0.24;
    let base = palette.shingle * (1.0 + mottle * detail_seen(SHINGLE_MOTTLE, footprint));
    let at = world / PEBBLE;
    let random = hash4(vec2<i32>(floor(at)), 2302u);
    let middle = floor(at) + 0.3 + 0.4 * random.zw;
    let radius = 0.32 + 0.12 * random.x;
    let inside = clamp((radius - length(at - middle)) * PEBBLE / max(footprint, 1e-4) + 0.5, 0.0, 1.0);
    let light = random.y < look_rock_light_pebbles();
    let pebble = select(base * (1.0 + (random.x - 0.5) * 0.3), palette.shingle_light, light);
    let detailed = mix(base * 0.82, pebble, inside);
    // the pebbles cover about 0.45 of the ground, the gaps the rest
    let mean = mix(base * 0.82, mix(base, palette.shingle_light, look_rock_light_pebbles()), 0.45);
    return mix(mean, detailed, detail_seen(PEBBLE, footprint));
}

// The step of the light a face is in by the cosine of its angle to the sun: 1 lit, `rock_middle` between, 0 in its
// own shade, each step's edge `rock_step_soft` wide either side.
fn rock_step(facing: f32) -> f32 {
    let soft = look_rock_step_soft();
    let lit = smoothstep(look_rock_lit_from() - soft, look_rock_lit_from() + soft, facing);
    let shaded = 1.0 - smoothstep(look_rock_shade_below() - soft, look_rock_shade_below() + soft, facing);
    return mix(look_rock_middle(), 1.0, lit) * (1.0 - shaded);
}

// The face lit by the sun in the drawn manner: three steps (`rock_step`), lit where it faces the light, in the shade
// of itself where it faces away and half way between. The shade is the colour a thing's shadow takes (`view.ground`,
// the sky's light alone) when the sun casts shadows, and never lighter than the look's cool shade, which is all of it
// by the drawing's own light; what faces the sun is mixed a little with its light, so it is golden in the evening. A
// fold of the face (`turn`, `rock_joints`) is lighter or darker than the face by how much more or less it faces the
// sun. By night it is as it is: the night's tint is the whole picture's.
//
// Where the ground itself (not a buttress's turn of it) is turned from the sun, the ground's shadow covers it too
// (`fs_ground_shadow` in `passes.wgsl`: the way to the sun goes into the cliff), and the pass over the frame
// multiplies it by a shadow's colour: what the pass will take off is left on there, so it is not darkened twice.
fn rock_lit(colour: vec3<f32>, gradient: vec2<f32>, turn: f32) -> vec3<f32> {
    // (no beam, no lit face)
    if (view.sun.w <= 0.0) {
        return colour;
    }
    let towards_sun = normalize(view.light.xyz);
    let turned = vec2<f32>(cos(turn) * gradient.x - sin(turn) * gradient.y, sin(turn) * gradient.x + cos(turn) * gradient.y);
    let ground_facing = dot(normalize(vec3<f32>(-gradient, 1.0)), towards_sun);
    let facing = dot(normalize(vec3<f32>(-turned, 1.0)), towards_sun);
    // the face is in its step and a fold of it is lighter or darker by how much more or less it faces the sun, by no
    // more than `rock_facet_most` either way: a soft change of tone with no edge, never a dark slot in a lit face or a
    // pale plank in a shaded one
    let own = rock_step(ground_facing);
    let fold = clamp(facing - ground_facing, -look_rock_facet_most(), look_rock_facet_most());
    let share = clamp(own + fold, 0.0, 1.0);
    // a cast shadow's colour fades as the sun sinks, which a face turned from a low sun does not (on photographs it
    // is a third of the lit face's light at low sun): never lighter than the look's shade
    let shade = min(look_rock_shade(), view.ground.yzw);
    // the share of the ground's shadow the pass takes off where the ground turns from the sun
    // (`share_of_the_shadow` in `ground_shadow.rs`): none along the ray, all where it has turned as far from the sun
    // as level ground faces it
    let ground_shadowed = clamp(-ground_facing / max(towards_sun.z, 1.0e-6), 0.0, 1.0);
    let warmed = mix(colour, view.sun.rgb, look_rock_lit_white() * smoothstep(look_rock_middle(), 1.0, share));
    let lit = warmed * mix(shade, vec3<f32>(1.0), share) / mix(vec3<f32>(1.0), max(view.ground.yzw, vec3<f32>(0.01)), ground_shadowed);
    return mix(colour, lit, view.sun.w);
}

// How bare the ground is, from 0 (turf) to 1, where its slope is `slope` and the rock is bare from `bare`: a crisp
// edge, softened over a pixel (`slope_pixel`, how much the slope changes across one), and frayed a little where the
// turf's tufts are seen at its edge (by eye: tufts of 0.4 m, a tenth of the slope either way).
fn rock_bare(slope: f32, bare: f32, world: vec2<f32>, slope_pixel: f32, footprint: f32) -> f32 {
    let fray = (value_noise3(vec3<f32>(world / 0.4, 0.0), 2401u) - 0.5) * 0.2 * detail_seen(0.4, footprint);
    return clamp((slope - bare + fray) / max(slope_pixel, 0.01) + 0.5, 0.0, 1.0);
}

// How far up a rock's bare wall the sea's water is painted, in metres over the sea's level: the swash of a small
// sea, by eye. The water's cover is looked up by the place on the map, and on a wall a place is metres of height, so
// without this the sea ran up the wall as far as the mesh's triangles took it, in teeth.
const ROCK_WET_TO: f32 = 0.3;

// How much of the ground here is a rock's bare ground standing over the sea, whose level is `level` metres over
// high water: from 0 (not bare, or in the water) to 1.
fn rock_over_the_sea(fragment: GroundFragment, slope_pixel: f32, footprint: f32, level: f32) -> f32 {
    let rock = i32(fragment.rock) & 3;
    if (rock <= 0 || rock > ROCK_COUNT) {
        return 0.0;
    }
    var bare = rock_bare(length(fragment.cliff.xy), ROCKS[rock - 1].brow.x, fragment.world, slope_pixel, footprint);
    if (i32(fragment.rock) >> 2u == FOOT_ROCK_STEPS) {
        bare = 1.0;
    }
    return bare * smoothstep(level + ROCK_WET_TO, level + ROCK_WET_TO + 0.2, fragment.elevation);
}

// Down to what slope the soil caps a face `face_height` metres high whose rock's brow is `beds`: the rock's own slope
// on a face of `rock_soil_whole_face` or higher, and as much nearer the turf's as the face is lower, down to a fifth
// (a scar of a few metres on slipped ground has a line of soil over its rock, not a band as wide as itself).
fn rock_soil_until(beds: RockBeds, face_height: f32) -> f32 {
    let share = clamp(face_height / look_rock_soil_whole_face(), 0.2, 1.0);
    return mix(beds.brow.x, beds.brow.y, share);
}

// Grass on a slate wall: the turf's colour in tufts, paler at their tips, warmer and lighter than the ground's,
// which the drawing shades for its slope.
fn slate_tufts(turf: vec3<f32>, world: vec2<f32>, height: f32, footprint: f32) -> vec3<f32> {
    let tuft = value_noise3(vec3<f32>(world / 0.35, height / 1.1), 2627u) - 0.5;
    return turf * vec3<f32>(1.2, 1.18, 1.0) * (1.0 + 0.7 * tuft * detail_seen(0.6, footprint));
}

// How much steeper than the rock's bare slope the turf of chalk still holds at its brow, from 0 to `CHALK_HANG`, in
// tongues this many metres across: the chalk sketches' turf hangs over the edge in clumps and the soil shows between
// them (by eye). Where a tongue is too small to see, none, and on a low scar (the ledges' risers of 5 to 8 m) hardly any,
// or it ate the riser whole.
const CHALK_HANG: f32 = 1.1;
const CHALK_HANG_ACROSS: f32 = 2.2;
const CHALK_HANG_FROM: f32 = 8.0;
// how many times further slate's turf hangs, by eye from its sketches
const SLATE_HANG: f32 = 1.4;

fn chalk_overhang(world: vec2<f32>, face_height: f32, footprint: f32) -> f32 {
    let tongue = smoothstep(0.4, 0.7, pasture_patches(world, CHALK_HANG_ACROSS, 1861u));
    let high = smoothstep(CHALK_HANG_FROM, 2.0 * CHALK_HANG_FROM, face_height);
    return tongue * high * CHALK_HANG * detail_seen(CHALK_HANG_ACROSS, footprint);
}

// The ground of a rock: `colour` (the drawing's, with what grows) where it is turf, the shingle on its cliff's foot,
// and the face where it is bare: its rock greyer low down and stained under the brow, its bands if it has any, its
// joints and panels, the splash zone's algae at its foot and the soil that caps it at the brow, lit by the sun.
// `across` and
// `down` are the world's change (east, north, up) across a pixel each way, and `slope_pixel` the slope's, taken where
// every pixel of a quad takes the same way.
fn rock_ground(colour: vec3<f32>, fragment: GroundFragment, across: vec3<f32>, down: vec3<f32>, slope_pixel: f32) -> vec3<f32> {
    // the rock's number and the height of its face (`rock::rock_byte`)
    let rock = i32(fragment.rock) & 3;
    // rock at a cliff's foot is bare however flat it lies and has no brow: no soil caps it
    let foot_rock = i32(fragment.rock) >> 2u == FOOT_ROCK_STEPS;
    let face_height = select(f32(i32(fragment.rock) >> 2u), 2.0, foot_rock) * ROCK_FACE_UNIT;
    if (!has(LOOK_CHALK | LOOK_SLATE) || rock <= 0 || rock > ROCK_COUNT) {
        return colour;
    }
    let beds = ROCKS[rock - 1];
    let palette = rock_palette(rock);
    let footprint = max(length(across), length(down));
    let gradient = fragment.cliff.xy;
    let slope = length(gradient);
    var bare = rock_bare(slope, beds.brow.x, fragment.world, slope_pixel, footprint);
    // (under the bare slope there is no rock to hang over, and most of a down is)
    // (slate's turf too, its tongues over the wall's edge)
    let hangs = (has(LOOK_CHALK) && rock == CHALK_ROCK) || (has(LOOK_SLATE) && rock == SLATE_ROCK && !foot_rock);
    // (over its tongues' reach the wall is bare either way)
    if (hangs && slope > beds.brow.x - 0.2 && (rock == CHALK_ROCK || slope < beds.brow.x + SLATE_HANG * CHALK_HANG + 0.2)) {
        // (slate's wall is broken into ledges, which carry the turf further down than chalk's)
        let reach = select(1.0, SLATE_HANG, rock == SLATE_ROCK) * chalk_overhang(fragment.world, face_height, footprint);
        bare = rock_bare(slope, beds.brow.x + reach, fragment.world, slope_pixel, footprint);
    }
    var ground = colour;
    // slate's turf and the crags through it (`cliff_tint`, `slate_crag`), only on its own fill: a path keeps its earth
    var crag = 0.0;
    // (not on the foot's rock, which no turf or crag lies on)
    if (has(LOOK_SLATE) && rock == SLATE_ROCK && !foot_rock && fragment.bare_sand.y <= 0.0) {
        ground = rock_unmarked(colour, SLATE_FILL, fragment);
        // by its hue, which the drawing's shades of raised ground keep: a path's earth is not it
        let hue = vec2<f32>(ground.r, ground.b) / max(ground.g, 0.01);
        let off_hue = abs(hue - SLATE_FILL.rb / SLATE_FILL.g) / vec2<f32>(0.07, 0.09);
        let own_fill = 1.0 - smoothstep(0.8, 1.4, max(off_hue.x, off_hue.y));
        if (own_fill > 0.0 && bare < 1.0) {
            let world = fragment.world;
            var turf = ground * cliff_tint(world, cliff_place(world), ground, footprint);
            let gorse = cliff_gorse(world);
            if (gorse.z < 1.2) {
                // the bush from above: darker to the south-east, lighter to the north-west, gold flecks
                let lit = dot(gorse.xy, vec2<f32>(-0.7, 0.7)) * gorse.z;
                var bush = GORSE_DEEP * (1.0 + 0.55 * lit);
                bush = mix(bush, GORSE_GOLD, smoothstep(0.55, 0.75, pasture_noise(world / GORSE_FLECK, 1931u)) * 0.8);
                turf = mix(turf, bush, (1.0 - smoothstep(0.85, 1.15, gorse.z)) * detail_seen(GORSE_LEAST, footprint));
            }
            ground = mix(ground, turf, own_fill);
        }
        crag = slate_crag(fragment.world, slope) * own_fill * smoothstep(2.0, 4.0, fragment.elevation)
            * slate_crag_off_the_wall(slope, beds.brow.x, slate_near(across, down));
    }
    if (foot_rock) {
        bare = 1.0;
    }
    // (a triangle from the sand up a face, the tiles' wall behind a beach, is rock to the mesh from the flat sand
    // on: the line between the two is drawn here, not where the 1 m samples are)
    if (fragment.bare_sand.y > 0.0) {
        if (rock == SLATE_ROCK) {
            // over the bank of sand against the wall, where the face turns steep, waved over a few metres and
            // frayed over less than one
            let waved = (value_noise3(vec3<f32>(fragment.world / 2.3, 0.0), 2503u) - 0.5) * 0.4 * detail_seen(2.3, footprint)
                + (value_noise3(vec3<f32>(fragment.world / 0.6, 0.0), 2504u) - 0.5) * 0.2 * detail_seen(0.6, footprint);
            // (a line, however slowly the bank steepens: over as much of the slope as a pixel spans)
            let soft = clamp(slope_pixel + 0.35 * footprint, 0.01, 0.12);
            bare = smoothstep(0.66 - 0.5 * soft, 0.66 + 0.5 * soft, slope + waved);
        } else {
            // (chalk's from as soon as it leaves the sand: by the brow's steepness its foot showed the ground under
            // the rock in scallops)
            let ragged = (value_noise3(vec3<f32>(fragment.world / 0.7, 0.0), 2503u) - 0.5) * 0.5 * detail_seen(0.7, footprint);
            bare = max(bare, smoothstep(0.25, 0.4, slope + ragged * min(slope * 4.0, 1.0)));
        }
    }
    let turf_bare = bare;
    bare = max(bare, crag);
    if (fragment.cliff.z > 0.0) {
        ground = mix(ground, rock_shingle(fragment.world, palette, footprint), fragment.cliff.z * (1.0 - bare));
    }
    if (bare <= 0.0) {
        return ground;
    }
    let height = fragment.elevation;
    let world = vec3<f32>(fragment.world, height);
    // the rock: its low colour low down, stained under the brow by the soil's wash
    var face = mix(palette.lower, palette.face, smoothstep(0.0, palette.lower_to, height));
    // where a brow can be: over the splash zone's top and 2 m more (the face's toe has the brow's slopes too)
    let brow_high = smoothstep(beds.brow.w, beds.brow.w + 2.0, height) * select(1.0, 0.0, foot_rock);
    let under_the_brow = (1.0 - smoothstep(beds.brow.y, beds.brow.z, slope)) * brow_high;
    face = mix(face, palette.stain, under_the_brow * look_rock_stain_amount());
    // its bands, in metres of the beds a pixel spans
    let up = vec3<f32>(-beds.dip.zw * beds.dip.y, beds.dip.x);
    let bed_pixel = abs(dot(across, up)) + abs(dot(down, up));
    // (the foot's rock is too low and broken to show one; its slabs are its beds)
    // (nor slate's: ruled bands over its slabs read as the grain of wood)
    if (!foot_rock && !(has(LOOK_SLATE) && rock == SLATE_ROCK)) {
        face = mix(face, palette.band, rock_bands(world, beds, bed_pixel, footprint) * palette.band_strength);
    }
    // the splash zone's algae at its foot, dark under green, their top ragged
    let ragged = (value_noise3(vec3<f32>(fragment.world / 3.0, 0.0), 2501u) - 0.5) * 0.3 * beds.brow.w * detail_seen(3.0, footprint);
    let top = beds.brow.w + ragged;
    let height_pixel = max(abs(across.z) + abs(down.z), 0.01);
    let splashed = clamp((top - height) / height_pixel + 0.5, 0.0, 1.0);
    // its buttresses, which end over the splash zone: the sea grinds the foot level, and nothing of their pattern runs
    // on through the algae into the shingle
    let over_the_splash = smoothstep(beds.brow.w, beds.brow.w + 3.0, height);
    // (a low rock has no buttresses, and slate's slabs tell its form)
    var joints = vec4<f32>(0.0);
    if (!foot_rock && !(has(LOOK_SLATE) && rock == SLATE_ROCK)) {
        joints = rock_joints(fragment.world, height, gradient, beds, face_height, footprint) * over_the_splash;
    }
    face = face * (1.0 + joints.y);
    // the high band of it in patches (lichens on the ledges, P), the rock between them, from too far for a patch
    // their share
    var high = palette.splash_high;
    if (palette.splash_patches < 1.0 && splashed > 0.0) {
        let in_patch = value_noise3(vec3<f32>(fragment.world / SPLASH_PATCH, height / SPLASH_PATCH), 2502u);
        let patch_edge = 1.0 - palette.splash_patches;
        let patched = mix(palette.splash_patches, smoothstep(patch_edge - 0.1, patch_edge + 0.1, in_patch), detail_seen(SPLASH_PATCH, footprint));
        high = mix(face, palette.splash_high, patched);
    }
    let splash = mix(high, palette.splash_dark, 1.0 - smoothstep(0.35 * top, 0.65 * top, height));
    face = mix(face, splash, splashed * look_rock_splash_amount());
    // the soil that caps it, from the turf's edge down the brow; the toe of the face over the foot has the brow's
    // slopes too, upside down, and is under the splash zone's top, which no brow is
    let soil_slope_pixel = max(slope_pixel, 0.01);
    let soiled = clamp((rock_soil_until(beds, face_height) - slope) / soil_slope_pixel + 0.5, 0.0, 1.0) * brow_high;
    face = mix(face, palette.soil * soil_grain(fragment.world, footprint), soiled * (1.0 - crag * (1.0 - turf_bare)));
    var lit = rock_lit(face, gradient, joints.x);
    if (has(LOOK_SLATE) && rock == SLATE_ROCK) {
        // the slabs, and on a crag the shade along its south-east edge, so it stands out of the turf
        // a crag on the turf is broken smaller than the wall
        let broken = select(1.0, CRAG_BROKEN, crag > turf_bare);
        let facing = cross(across, down);
        let slabs = slate_slabs(world * broken, facing / max(length(facing), 1.0e-12), slate_near(across, down), footprint * broken);
        lit = mix(lit * slabs.x, SLATE_LICHEN, slabs.y * (1.0 - soiled));
        // grass in the pockets of the wall's upper part, the turf's own colour (none where the ground under the face
        // is sand: tufts of the sand's colour glowed yellow in a wall behind a beach)
        if (!foot_rock && fragment.bare_sand.y <= 0.0 && crag <= turf_bare && slabs.z > 0.0) {
            lit = mix(lit, slate_tufts(ground, fragment.world, height, footprint), slabs.z * smoothstep(0.25, 0.7, height / max(face_height, 1.0)));
        }
        if (crag > turf_bare) {
            let shaded = 1.0 - slate_crag(fragment.world + vec2<f32>(0.9, -0.9), slope);
            let lifted = 1.0 - slate_crag(fragment.world - vec2<f32>(0.7, -0.7), slope);
            lit = lit * (1.0 + (0.2 * lifted - 0.4 * shaded) * detail_seen(0.9, footprint));
        }
    }
    // the turf hanging over slate's brow, in the light
    if (hangs && rock == SLATE_ROCK && fragment.bare_sand.y <= 0.0 && slope > beds.brow.x && bare < 1.0) {
        ground = slate_tufts(ground, fragment.world, height, footprint);
    }
    return mix(ground, lit, bare);
}

// The debug view of a rock (`DebugView::Rock`): grey where there is none; on a rock green for turf, brown for the
// brow's soil, white for the bare face (slate blue where the sea covers it at high tide) and orange for its cliff's foot,
// with its bands in blue and its joints (their re-entrants) in red over the face.
fn rock_debug(drawing: vec3<f32>, fragment: GroundFragment, across: vec3<f32>, down: vec3<f32>, slope_pixel: f32) -> vec3<f32> {
    let rock = i32(fragment.rock) & 3;
    let face_height = f32(i32(fragment.rock) >> 2u) * ROCK_FACE_UNIT;
    if (rock <= 0 || rock > ROCK_COUNT) {
        return mix(drawing, vec3<f32>(0.8), 0.6);
    }
    let beds = ROCKS[rock - 1];
    let footprint = max(length(across), length(down));
    let slope = length(fragment.cliff.xy);
    if (slope <= beds.brow.x) {
        return mix(vec3<f32>(0.35, 0.65, 0.3), vec3<f32>(1.0, 0.55, 0.1), fragment.cliff.z);
    }
    if (slope <= rock_soil_until(beds, face_height) && fragment.elevation > beds.brow.w + 1.0) {
        return vec3<f32>(0.5, 0.33, 0.2);
    }
    let world = vec3<f32>(fragment.world, fragment.elevation);
    let up = vec3<f32>(-beds.dip.zw * beds.dip.y, beds.dip.x);
    let bands = rock_bands(world, beds, abs(dot(across, up)) + abs(dot(down, up)), footprint);
    let joints = rock_joints(fragment.world, fragment.elevation, fragment.cliff.xy, beds, face_height, footprint);
    var colour = mix(vec3<f32>(0.95), vec3<f32>(0.1, 0.2, 0.9), bands);
    colour = mix(colour, vec3<f32>(0.9, 0.1, 0.1), joints.w);
    // the face the sea covers at high tide, with its swash: the toe of a wall that stands in the water
    if (fragment.elevation < ROCK_WET_TO) {
        colour = vec3<f32>(0.25, 0.35, 0.5);
    }
    // where the face is not yet wholly bare, at the toe and along the turf's ragged edge, it is turf in part
    let bare = rock_bare(slope, beds.brow.x, fragment.world, slope_pixel, footprint);
    return mix(vec3<f32>(0.35, 0.65, 0.3), colour, bare);
}

// The colour of the mud a falling tide uncovers at `point`, whose bed lies `depth` metres under high water, under
// water the drawing colours `water`: wet all over, as it holds its water between the tides, a pale grey with the
// sky's tint of the water and no gloss (`mud_sky`), darker along its rim by the bank (`mud_rim_light`), with patches
// of green algae (`mud_algae_*`) that are their share of the colour from as far as a patch is not seen.
fn wet_mud(point: vec2<f32>, depth: f32, water: vec3<f32>, footprint: f32) -> vec3<f32> {
    let tinted = mix(look_mud_colour(), water, look_mud_sky());
    let noise = value_noise3(vec3<f32>(point / look_mud_algae_size(), 0.0), 71u);
    let edge = 1.0 - look_mud_algae_share();
    let algae = mix(look_mud_algae_share(), smoothstep(edge - 0.1, edge + 0.1, noise), detail_seen(look_mud_algae_size(), footprint));
    let with_algae = mix(tinted, look_mud_algae_colour(), algae);
    let rim = 1.0 - smoothstep(0.0, look_mud_rim_depth(), depth);
    return with_algae * mix(1.0, look_mud_rim_light(), rim);
}

// The colour of a strand of shale, shingle and weed at `point`, dry: stones of `strand_stone_size` a little lighter
// and darker each, as far as a stone is seen, and patches of weed (`strand_weed_*`) over a share of it.
fn strand(point: vec2<f32>, footprint: f32) -> vec3<f32> {
    let stone = hash4(vec2<i32>(floor(point / look_strand_stone_size())), 81u).x - 0.5;
    let stony = look_strand_colour() * (1.0 + 0.3 * stone * detail_seen(look_strand_stone_size(), footprint));
    let noise = value_noise3(vec3<f32>(point / look_strand_weed_size(), 0.0), 83u);
    let edge = 1.0 - look_strand_weed_share();
    let weed = mix(look_strand_weed_share(), smoothstep(edge - 0.1, edge + 0.1, noise), detail_seen(look_strand_weed_size(), footprint));
    return mix(stony, look_strand_weed_colour(), weed);
}

// The sand the water has just left (`wet_sand_colour`, a greyer tan than dry), and higher over it, as it drains,
// the drawing's sand with its light taken down (`damp_sand_light`, `damp_sand_height`).
fn wet_sand(above_water: f32) -> vec3<f32> {
    let drained = smoothstep(0.0, look_damp_sand_height(), above_water);
    let damp = pow(pow(SAND_COLOUR, vec3<f32>(2.2)) * look_damp_sand_light(), vec3<f32>(1.0 / 2.2));
    // drained sand keeps some of the wet one's grey
    return mix(look_wet_sand_colour(), mix(look_wet_sand_colour(), damp, 0.6), drained);
}

// A colour from an angle: red at east, going through green-yellow at north and cyan at west to violet at south.
fn hue_colour(angle: f32) -> vec3<f32> {
    let turn = angle / TAU;
    return clamp(abs(fract(turn + vec3<f32>(0.0, 2.0 / 3.0, 1.0 / 3.0)) * 6.0 - 3.0) - 1.0, vec3<f32>(0.0), vec3<f32>(1.0));
}

fn ramp3(amount: f32, low: vec3<f32>, middle: vec3<f32>, high: vec3<f32>) -> vec3<f32> {
    return mix(mix(low, middle, saturate(amount * 2.0)), high, saturate(amount * 2.0 - 1.0));
}

// The debug views (`debug_view.rs`): what the shader is given in false colour, in place of the look. `drawing`
// is the picture's own colour, shown dimmed where there is no water, so that the water is seen where it lies.
// Where the shader paints at all is `cover.a`, and where the field says there is water is its wetness, a half or more.
fn debug_colour(view_index: u32, drawing: vec3<f32>, uv: vec2<f32>, point: vec2<f32>, cover: vec4<f32>, footprint: f32) -> vec3<f32> {
    let field = field_at(data_uv(uv));
    let wet = field.w >= 0.5;
    let painted = cover.a > 0.004;
    let dimmed = mix(drawing, vec3<f32>(0.8), 0.6);
    let tint = cover.rgb / max(cover.a, 0.004);
    var colour = dimmed;
    switch view_index {
        // 1, depth: no depth in water is magenta, then shallow yellow to the tables' deepest, dark blue
        case 1u: {
            if (wet || painted) {
                // water the drawing has and the shader paints, with no depth: the bug this view is for (the field's
                // margin past the drawn shore has none either, and is no bug)
                if (field.x < 0.005 && cover.a > 0.5) {
                    colour = vec3<f32>(1.0, 0.0, 0.8);
                } else {
                    colour = ramp3(sqrt(saturate(field.x / TABLE_DEPTH)), vec3<f32>(1.0, 0.95, 0.55), vec3<f32>(0.1, 0.65, 0.6), vec3<f32>(0.1, 0.1, 0.45));
                }
            }
        }
        // 2, flow: the way it goes is the hue and the speed the strength, from grey
        case 2u: {
            if (wet || painted) {
                let flow = current_at(point, data_uv(uv));
                let speed = length(flow);
                colour = vec3<f32>(0.6);
                if (speed > 0.01) {
                    colour = mix(colour, hue_colour(atan2(flow.y, flow.x)), smoothstep(0.0, look_river_full(), speed));
                }
            }
        }
        // 3, kind: the tint of the drawing's water, its differences stretched
        case 3u: {
            if (painted) {
                let lum = dot(tint, vec3<f32>(0.3, 0.59, 0.11));
                colour = saturate(vec3<f32>(lum) + 8.0 * (tint - vec3<f32>(lum)));
            }
        }
        // 4, sea: fresh orange to the sea's blue
        case 4u: {
            if (wet || painted) {
                colour = mix(vec3<f32>(1.0, 0.6, 0.1), vec3<f32>(0.1, 0.3, 0.9), saturate(field.w - 1.0));
            }
        }
        // 5, wetness: the weight the shader paints with in red and whether the field has water in green
        case 5u: {
            if (wet || painted) {
                colour = vec3<f32>(cover.a, select(0.0, 1.0, wet), 0.0);
            }
        }
        // 6, filled: water in the field where the drawing has none
        case 6u: {
            if (wet && cover.a < 0.5) {
                colour = vec3<f32>(1.0, 0.5, 0.0);
            } else if (wet || painted) {
                colour = vec3<f32>(0.7, 0.85, 1.0);
            }
        }
        // 7, shelter: how much of the open sea's wave height gets here past the land upwind, black for none through
        // red and yellow to white for all of it
        case 7u: {
            if (wet && field.w > 1.0) {
                colour = ramp3(reached(point), vec3<f32>(0.0), vec3<f32>(0.9, 0.35, 0.1), vec3<f32>(1.0, 1.0, 0.9));
            }
        }
        // 8, slope: the local slope of the bed over a few metres, black for none to white at 1 in 20
        case 8u: {
            if (wet && field.w > 1.0) {
                colour = vec3<f32>(saturate(bed_steepness(data_uv(uv)) / 0.05));
            }
        }
        // 9, phase: where in its cycle the wave is at time 0, as a ramp from black to white; the crest is where it falls
        // back to black. Blue where the sea is a floor (the plane wave is not drawn here)
        case 9u: {
            if (wet && field.w > 1.0) {
                let steepness = bed_steepness(data_uv(uv));
                let depth = max(smoothed_depth(data_uv(uv)), look_depth_floor());
                // the floor (where the rows give way to the plane wave, over half), a bed steeper than 1 in 33 (a creek's cut, whose
                // phase is crowded by the depth's steepness and is not a jump) and water that is mostly fresh are blue, so that every
                // grey pixel is a phase that is mostly the sea's
                colour = select(vec3<f32>(0.35, 0.45, 0.7), vec3<f32>(fract(surf_phase(depth, 0.0))), near_share(steepness, depth) > 0.5 && field.w > 1.5 && steepness < 0.03);
            }
        }
        // 10, near: how much of the sea is a beach (white) and how much a floor (black)
        case 10u: {
            if (wet && field.w > 1.0) {
                colour = vec3<f32>(near_share(bed_steepness(data_uv(uv)), max(smoothed_depth(data_uv(uv)), look_depth_floor())));
            }
        }
        // 11, detail: the smallest detail that is drawn in full here (`detail_seen`), from white at 3 cm
        // through orange at a metre to dark blue at 30 m, with a dark line at 10 cm, 1 m and 10 m
        case 11u: {
            // with no steps (a pixel that is never reached) everything is drawn, down to a pixel
            let smallest = max(footprint / select(1.0, view.detail.x, view.detail.x < 1.0e29), 0.000001);
            let decades = log(smallest / 0.1) / log(10.0);
            colour = ramp3((decades + 0.5) / 3.0, vec3<f32>(1.0), vec3<f32>(1.0, 0.55, 0.1), vec3<f32>(0.05, 0.1, 0.45));
            if (abs(fract(decades + 0.5) - 0.5) < 0.012) {
                colour = colour * 0.35;
            }
        }
        // 14, breaking: how near the swell's mean wave is to breaking, its height over BREAKER_INDEX of the depth
        // under it at this tide, dark blue for nothing through green to white where it breaks; red over it as much
        // as a current against the waves raises them (full at half as high again)
        case 14u: {
            if (wet && field.w > 1.0) {
                let uv_data = data_uv(uv);
                let fall = min(view.water.z * tide_at(uv_data), fall_at_most(uv_data));
                let depth = smoothed_depth(uv_data) - fall;
                if (field.x - fall > 0.0) {
                    let slope = depth_slope(uv_data);
                    let raised = raised_by_current(max(depth, look_depth_floor()), dot(current_at(point, uv_data), slope / max(length(slope), 1e-5)));
                    let ratio = world.sea.x * reached(point) * shoaling_at(max(depth, look_depth_floor())) * raised / (BREAKER_INDEX * max(depth, 0.02));
                    colour = ramp3(saturate(ratio), vec3<f32>(0.05, 0.1, 0.4), vec3<f32>(0.2, 0.7, 0.4), vec3<f32>(1.0));
                    colour = mix(colour, vec3<f32>(0.95, 0.1, 0.1), 0.8 * saturate((raised - 1.0) / 0.5));
                }
            }
        }
        // 15, shore: what the sea does at a steep shore (`steep_shore.rs`), for the sea of the moment's mean wave at the
        // face: green plunging, yellow collapsing or surging, red breaking against a wall, blue standing at a wall (thrown
        // back), grey a shore that spills (a beach's); bright inside the band of white water, darker out to where the shore
        // is looked for, and the water's grey where no steep shore is found
        case 15u: {
            if (wet && field.w > 1.0) {
                let uv_data = data_uv(uv);
                let fall = min(view.water.z * tide_at(uv_data), fall_at_most(uv_data));
                let shore = shore_found(uv_data, field.x - fall, fall);
                // darker grey where no steep shore is near enough to be looked for (`steep_shore::near_map`)
                colour = select(vec3<f32>(0.3, 0.33, 0.37), vec3<f32>(0.45, 0.5, 0.55), shore_distance(uv_data) <= SHORE_MAP_NEAR);
                if (shore.share > 0.0) {
                    let response = shore_response(world.sea.x * reached(point) * face_share(shore), shore.tangent, shore.toe);
                    var kind = vec3<f32>(0.6);
                    if (response.kind > 3.5) {
                        kind = vec3<f32>(0.2, 0.4, 1.0);
                    } else if (response.kind > 2.5) {
                        kind = vec3<f32>(0.95, 0.15, 0.1);
                    } else if (response.kind > 1.5) {
                        kind = vec3<f32>(0.95, 0.85, 0.2);
                    } else if (response.kind > 0.5) {
                        kind = vec3<f32>(0.2, 0.8, 0.3);
                    }
                    let reach = select(response.up * (1.0 - shore.past_top), response.out, shore.across >= 0.0);
                    let inside = select(0.45, 1.0, abs(shore.across) <= reach);
                    colour = mix(colour, kind * inside, shore.share);
                }
            }
        }
        default: {}
    }
    return colour;
}

// Dry sand, after the sketches of a dune and a drift sand, painted whole over the drawing (its contour lines,
// their heights, the hexes and its dots are not on it): warm sand, shaded by the ground's own slope; broad faint
// wavy streaks across the wind, as blown sand lies sorted; a soft olive cast where grass grows on it (`cover`, the
// same shares the plants are given), and where that grass is too small to see, flecks of it that stand in for the
// blades; and the path trodden over it. Numbers by eye, the colours measured off the sketches.
const DUNE_SAND: vec3<f32> = vec3<f32>(0.865, 0.778, 0.59);
const DUNE_PATH: vec3<f32> = vec3<f32>(0.885, 0.825, 0.675);
const DUNE_UNDER: vec3<f32> = vec3<f32>(0.66, 0.62, 0.42);
const DUNE_GRASS: vec3<f32> = vec3<f32>(0.62, 0.61, 0.39);
// How much lighter and darker a slope is for how much more or less of the light falls on it.
const DUNE_SHADE: f32 = 0.3;
// The cast under the grass is this strong at most, and patchy this many metres across.
const DUNE_CAST: f32 = 0.45;
const DUNE_PATCH_ACROSS: f32 = 3.0;
// The short grass's height (`SWARD_HEIGHT` of the plants): as far as that is seen the blades are the grass, and
// from there the flecks, this many metres across.
const DUNE_BLADES: f32 = 0.24;
const DUNE_FLECK_ACROSS: f32 = 0.45;
// and the tussocks and the clumps of them, in metres, how much darker a tussock's far side is, and the green in the middle of a clump, by eye from the sketch.
const DUNE_TUSSOCK_ACROSS: f32 = 1.9;
const DUNE_TUSSOCK_SIDE: f32 = 0.7;
const DUNE_CLUMP_ACROSS: f32 = 5.0;
const DUNE_GRASS_DEEP: vec3<f32> = vec3<f32>(0.56, 0.575, 0.34);
// The streaks: this far apart along the wind and this long across it, in metres, and how much lighter and darker.
const DUNE_STREAK_APART: f32 = 2.4;
const DUNE_STREAK_LONG: f32 = 11.0;
const DUNE_STREAK_TONE: f32 = 0.034;

fn dune_sand(point: vec2<f32>, gradient: vec2<f32>, grown: f32, trodden: f32, footprint: f32) -> vec3<f32> {
    let light = view.light.xyz;
    let facing = normalize(vec3<f32>(-gradient, 1.0));
    let shade = clamp(1.0 + DUNE_SHADE * (dot(facing, light) / max(light.z, 0.3) - 1.0), 0.84, 1.08);
    var wind = view.wind.yz;
    wind = select(vec2<f32>(0.707), normalize(wind), dot(wind, wind) > 0.01);
    let along = vec2<f32>(dot(point, wind) / DUNE_STREAK_APART, dot(point, vec2<f32>(-wind.y, wind.x)) / DUNE_STREAK_LONG);
    let bend = 1.3 * sin(point.x / 4.3 + 1.6 * sin(point.y / 6.1)) + 0.7 * sin(point.y / 2.9 - point.x / 7.7);
    let streak = pasture_noise(along + vec2<f32>(bend * 0.6, 0.0), 2012u) - 0.5;
    var colour = DUNE_SAND * shade * (1.0 + 2.0 * streak * DUNE_STREAK_TONE * detail_seen(DUNE_STREAK_APART, footprint));
    if (grown > 0.0) {
        // one noise for both: its edge ragged and its cast patchy, where that is seen
        let patchy = mix(0.5, pasture_noise(point / DUNE_PATCH_ACROSS, 2013u), detail_seen(DUNE_PATCH_ACROSS, footprint));
        let cover = clamp(grown * (0.3 + 1.4 * patchy), 0.0, 1.0);
        colour = mix(colour, DUNE_UNDER * shade, DUNE_CAST * cover);
        let far = 1.0 - detail_seen(DUNE_BLADES, footprint);
        if (far > 0.0) {
            // tussocks in clumps with sand between, thinning out towards a drift's edge: large enough to be seen
            // from where the blades and the flecks are not, or a drift was one flat patch with an edge
            let clump = mix(0.5, pasture_noise(point / DUNE_CLUMP_ACROSS, 2016u), detail_seen(DUNE_CLUMP_ACROSS, footprint));
            let tussocks_seen = detail_seen(DUNE_TUSSOCK_ACROSS, footprint);
            let raised = pasture_noise(point / DUNE_TUSSOCK_ACROSS, 2017u);
            let tussock = mix(0.5, raised, tussocks_seen);
            let fleck = mix(0.5, pasture_noise(point / DUNE_FLECK_ACROSS, 2014u), detail_seen(DUNE_FLECK_ACROSS, footprint));
            let stands = 0.3 * clump + 0.5 * tussock + 0.2 * fleck;
            let least = 0.72 - 0.34 * grown;
            let amount = smoothstep(least, least + 0.16, stands);
            // a tussock is darker on its side away from the light
            let toward = normalize(light.xy + vec2<f32>(0.0001, 0.0));
            let behind = pasture_noise((point + toward * 0.3 * DUNE_TUSSOCK_ACROSS) / DUNE_TUSSOCK_ACROSS, 2017u);
            let side = clamp((raised - behind) * DUNE_TUSSOCK_SIDE, -0.16, 0.12) * tussocks_seen;
            let grass = mix(DUNE_GRASS, DUNE_GRASS_DEEP, smoothstep(least + 0.05, least + 0.3, stands)) * (1.0 + side);
            colour = mix(colour, grass * shade, 0.75 * amount * far);
        }
    }
    if (trodden > 0.0) {
        // worn pale in its middle, a shade darker along its edges
        let on = smoothstep(0.38, 0.62, trodden + 0.16 * (pasture_noise(point / 0.6, 2015u) - 0.5));
        let rim = 1.0 - 0.1 * smoothstep(0.1, 0.4, trodden) * (1.0 - on);
        colour = mix(colour * rim, DUNE_PATH * shade, on);
    }
    return colour;
}

// A band of shingle lying on sand at the foot of a cliff (the tiles' `back_wall.rs`, told as strand, thickest at the
// wall): the sand under it turned pebbly pale grey, and on it stones of `SHINGLE_STONE` metres across, each at its
// own place in its cell, its own size and grey. More of both the more of a strand it is; from too far to see a
// stone, their share of the ground in their tone. By eye.
const SHINGLE_STONE: f32 = 0.5;
const SHINGLE_PALE: vec3<f32> = vec3<f32>(0.76, 0.74, 0.69);
const SHINGLE_DARK: vec3<f32> = vec3<f32>(0.55, 0.53, 0.49);
fn beach_shingle(sand: vec3<f32>, point: vec2<f32>, much: f32, footprint: f32) -> vec3<f32> {
    // its edge ragged and gone in places, over a few metres
    let ragged = (value_noise3(vec3<f32>(point / 2.3, 0.0), 89u) - 0.5) * 0.9 + (pasture_noise(point / 0.6, 2029u) - 0.5) * 0.4;
    let thick = saturate(much * 1.3 + ragged * min(much * 4.0, 1.0));
    let grain = (value_noise3(vec3<f32>(point / 0.14, 0.0), 91u) - 0.5) * 0.35 * detail_seen(0.14, footprint);
    var ground = mix(sand, SHINGLE_PALE * (1.0 + grain), smoothstep(0.1, 0.8, thick) * 0.7);
    let cell = floor(point / SHINGLE_STONE);
    var cover = 0.0;
    var stone = SHINGLE_PALE;
    for (var x = -1; x <= 1; x++) {
        for (var y = -1; y <= 1; y++) {
            let here = cell + vec2<f32>(f32(x), f32(y));
            let dice = hash4(vec2<i32>(here), 87u);
            if (dice.x >= thick * 0.8) {
                continue;
            }
            let middle = (here + 0.15 + 0.7 * dice.yz) * SHINGLE_STONE;
            let radius = SHINGLE_STONE * (0.2 + 0.55 * dice.w * dice.w);
            // a little longer one way than the other, each its own way
            let way = vec2<f32>(cos(dice.y * 17.0), sin(dice.y * 17.0));
            let offset = point - middle;
            let away = length(vec2<f32>(dot(offset, way), 1.5 * dot(offset, vec2<f32>(-way.y, way.x))));
            let inside = 1.0 - smoothstep(radius - footprint, radius + footprint, away);
            if (inside > cover) {
                cover = inside;
                // lit from the north-west
                let lit = dot(offset / radius, vec2<f32>(-0.7, 0.7)) * 0.18;
                stone = mix(SHINGLE_DARK, SHINGLE_PALE * 1.08, dice.z) * (1.0 + lit);
            }
        }
    }
    let seen = detail_seen(SHINGLE_STONE, footprint);
    ground = mix(ground, mix(SHINGLE_DARK, SHINGLE_PALE, 0.5), thick * 0.35 * (1.0 - seen));
    return mix(ground, stone, cover * seen);
}

// The drawing's colour, or dry sand painted over it (`dune_sand`) where the mesh says sand, with the ripples the
// wind makes in it where it is bare: their crests across the wind (`view.wind`, the way it goes), the gentle side
// facing it; with the living water off the wind is not given and there are none. Left as drawn: water. `by_water`: it may be the
// drawing's line along a beach.
fn dry_sand(drawn: vec3<f32>, fragment: GroundFragment, footprint: f32, by_water: bool) -> vec3<f32> {
    if (!has(LOOK_SAND)) {
        return drawn;
    }
    let point = fragment.world;
    // the edge to other ground is soft and frayed
    var share = fragment.bare_sand.y;
    if (share > 0.0 && share < 1.0) {
        let ragged = (pasture_noise(point / 0.8, 2011u) - 0.5) * 0.5 * detail_seen(0.8, footprint);
        share = smoothstep(0.25, 0.75, share + ragged);
    }
    // the drawing's cream line along a beach is sand to its end, past the mesh's last sample of sand
    if (by_water) {
        share = max(share, smoothstep(0.86, 0.91, drawn.r) * smoothstep(0.05, 0.08, drawn.r - drawn.b)
            * (1.0 - smoothstep(0.17, 0.2, drawn.r - drawn.b)));
    }
    share *= smoothstep(-0.06, -0.02, drawn.r - drawn.b);
    if (share <= 0.0) {
        return drawn;
    }
    var colour = dune_sand(point, fragment.cliff.xy, fragment.grass, fragment.shore.w, footprint);
    let wind = view.wind.yz;
    let bare = fragment.bare_sand.x * (1.0 - fragment.shore.w);
    if (bare > 0.0 && dot(wind, wind) >= 0.25) {
        let amount = bare * ripple_patch(point, 63u);
        colour = colour * ripple_light(point, normalize(wind), DRY_RIPPLE_LENGTH, DRY_RIPPLE_HEIGHT, DRY_RIPPLE_STOSS, amount, 61u, footprint);
    }
    if (has(LOOK_STRAND) && fragment.shore.x > 0.0) {
        colour = beach_shingle(colour, point, fragment.shore.x, footprint);
    }
    return mix(drawn, colour, share);
}

// The ground of a chunk with no water: the picture is transparent outside the map's outline, and what is
// transparent must not hide what is behind it, so how much of it is there decides how many of a pixel's
// samples it covers (alpha to coverage), and the colour, which the picture holds multiplied by its alpha, is
// given back as it was, with the ripples of its bare sand.
@fragment
fn ground_main(fragment: GroundFragment) -> @location(0) vec4<f32> {
    let texel = textureSample(picture, picture_sampler, fragment.uv);
    let footprint = max(length(dpdx(fragment.world)), length(dpdy(fragment.world)));
    let steepness = tramline_steepness(fragment, footprint);
    let ground_normal = terrain_normal(fragment);
    let world = vec3<f32>(fragment.world, fragment.elevation);
    let across = dpdx(world);
    let down = dpdy(world);
    let slope_pixel = fwidth(length(fragment.cliff.xy));
    if (texel.a <= 0.0) {
        discard;
    }
    if (u32(view.water.y + 0.5) == DEBUG_ROCK) {
        return vec4<f32>(rock_debug(texel.rgb / texel.a, fragment, across, down, slope_pixel), texel.a);
    }
    var colour = dry_sand(texel.rgb / texel.a, fragment, footprint, false);
    colour = grown_and_built(colour, fragment, footprint, steepness, ground_normal);
    colour = rock_ground(colour, fragment, across, down, slope_pixel);
    return vec4<f32>(under_the_clouds(rained_ground(colour, fragment, footprint, 0.0), fragment.clip), texel.a);
}

// The drawing's colour of a puddle of damp ground (the tiles' `damp.rs`).
const PUDDLE_DRAWN: vec3<f32> = vec3<f32>(157.0 / 255.0, 181.0 / 255.0, 176.0 / 255.0);
// A puddle's water, the lighter streaks on it, and the darker wet ground round it, matched to the sketch's by eye.
const PUDDLE_WATER: vec3<f32> = vec3<f32>(132.0 / 255.0, 147.0 / 255.0, 108.0 / 255.0);
const PUDDLE_SKY: vec3<f32> = vec3<f32>(143.0 / 255.0, 159.0 / 255.0, 128.0 / 255.0);
const PUDDLE_MUD: vec3<f32> = vec3<f32>(128.0 / 255.0, 138.0 / 255.0, 80.0 / 255.0);
// how many metres across the fray of a puddle's edge is, how far it moves the edge, and the streaks' length and width
const PUDDLE_FRAY_ACROSS: f32 = 0.5;
const PUDDLE_FRAY: f32 = 0.55;
const PUDDLE_BAYS: f32 = 1.3;
const PUDDLE_BAY: f32 = 0.9;
const PUDDLE_STREAK: vec2<f32> = vec2<f32>(0.9, 0.18);

// A puddle and its wet edge over `ground` at `world`, where the drawing's water covers `cover` of a pixel.
fn puddled(ground: vec3<f32>, world: vec2<f32>, cover: f32, footprint: f32) -> vec3<f32> {
    let fray = (pasture_noise(world / PUDDLE_FRAY_ACROSS, 1781u) - 0.5) * PUDDLE_FRAY * detail_seen(PUDDLE_FRAY_ACROSS, footprint);
    let bays = (pasture_noise(world / PUDDLE_BAYS, 1783u) - 0.5) * PUDDLE_BAY * detail_seen(PUDDLE_BAYS, footprint);
    // a round pool of the drawing's is no round puddle: bays and tongues of grass
    let inside = cover + (fray + bays) * smoothstep(0.0, 0.2, cover);
    // under the drawing's soft edge the pale pool colour is taken out again
    let grass = DAMP_GROUND * damp_tint(world, footprint);
    var colour = mix(grass, PUDDLE_MUD, smoothstep(0.05, 0.4, inside));
    colour = mix(ground, colour, smoothstep(0.0, 0.15, cover));
    let streak = smoothstep(0.55, 0.8, pasture_noise(world / PUDDLE_STREAK, 1782u)) * detail_seen(PUDDLE_STREAK.y, footprint);
    let water = mix(PUDDLE_WATER, PUDDLE_SKY, streak);
    return mix(colour, water, smoothstep(0.3, 1.0, inside));
}

// The living water over the fragment, `drawn` its colour in the picture, with the rain on it (`living_water`).
fn water_over(fragment: GroundFragment, drawn: vec3<f32>, footprint: f32) -> vec4<f32> {
    let living = living_water(fragment.world, fragment.uv, drawn, footprint, fragment.stones, fragment.bare_sand.x, fragment.shore.xy);
    return vec4<f32>(rain_on_water(living.rgb, fragment.world, footprint, fragment.footing_and_rain.y), living.a);
}

// How much of the picture's water covers its ground whole: all of it, but for the rounding of a sample.
const WATER_WHOLE: f32 = 0.999;

// The ground with the water of its chunk painted over the picture.
@fragment
fn ground_water_main(fragment: GroundFragment) -> @location(0) vec4<f32> {
    // a path's edge through grass is ragged: its picture is looked up a little off its place
    var picture_uv = fragment.uv;
    if (has(LOOK_PATH) && fragment.shore.w > 0.0) {
        let off = vec2<f32>(pasture_noise(fragment.world / PATH_FRAY_ACROSS, 1751u), pasture_noise(fragment.world / PATH_FRAY_ACROSS, 1752u)) - 0.5;
        picture_uv += off * 2.0 * PATH_FRAY * fragment.shore.w * INNER_SPAN / f32(DATA_CELLS);
    }
    let texel = textureSample(picture, picture_sampler, picture_uv);
    let cover = textureSample(water_cover, water_cover_sampler, fragment.uv);
    // how many metres a pixel is across, the larger way: the screen's derivatives are taken here, where
    // every pixel of a quad takes the same way
    let footprint = max(length(dpdx(fragment.world)), length(dpdy(fragment.world)));
    let steepness = tramline_steepness(fragment, footprint);
    let ground_normal = terrain_normal(fragment);
    let world = vec3<f32>(fragment.world, fragment.elevation);
    let across = dpdx(world);
    let down = dpdy(world);
    let slope_pixel = fwidth(length(fragment.cliff.xy));
    if (texel.a <= 0.0) {
        discard;
    }
    var colour = texel.rgb / texel.a;
    let view_index = u32(view.water.y + 0.5);
    if (view_index == DEBUG_ROCK) {
        return vec4<f32>(rock_debug(colour, fragment, across, down, slope_pixel), texel.a);
    }
    if (view_index != 0u) {
        return vec4<f32>(debug_colour(view_index, colour, fragment.uv, fragment.world, cover, footprint), texel.a);
    }
    let uv_data = data_uv(fragment.uv);
    let wetness = field_at(uv_data).w;
    // a rock's bare wall takes the sea's water only as high as the sea stands at this tide (`rock_over_the_sea`)
    let sea_level = -min(view.water.z * tide_at(uv_data), fall_at_most(uv_data));
    // and slate that the field has no water on (a rib's side, a gully's floor at high water) takes none either:
    // the drawing's blue lay on it in stairs
    var dry_slate = 0.0;
    if (has(LOOK_SLATE) && (i32(fragment.rock) & 3) == SLATE_ROCK) {
        dry_slate = 1.0 - smoothstep(0.01, 0.06, field_at(uv_data).x);
    }
    let in_the_water = (1.0 - rock_over_the_sea(fragment, slope_pixel, footprint, sea_level)) * (1.0 - dry_slate);
    var drawn = cover.rgb / max(cover.a, 0.004);
    var water_share = 1.0;
    // under the open water, most of what is seen of any, the ground is hidden whole, and nothing of it is worked out
    if (cover.a < WATER_WHOLE || wetness < 0.5 || in_the_water < 1.0) {
        // (a cliff's foot and a path are as pale; and only where the drawing is that pale is water looked for)
        let cream_line = has(LOOK_SAND) && fragment.rock == 0.0 && fragment.shore.w <= 0.0 && colour.r > 0.86
            && water_beside(uv_data) > 0.05;
        // a bridge's deck is the drawing's and stays, told by its colour (`BRIDGE_FILL`): redder than any sand or path, and
        // lighter than a thick contour, whose line is as red; over water and as far past it as a deck lies on the bank
        var deck = 0.0;
        if (has(LOOK_SAND) && fragment.bare_sand.y > 0.0) {
            deck = smoothstep(1.13, 1.17, colour.r / max(colour.g, 0.01)) * smoothstep(0.55, 0.59, colour.r);
            if (deck > 0.0) {
                // (the drawing's water, and not the field's, which reaches metres over the bank)
                let past = 2.0 * INNER_SPAN / f32(DATA_CELLS);
                let east = vec2<f32>(past, 0.0);
                let south = vec2<f32>(0.0, past);
                let wet = max(
                    max(textureSampleLevel(water_cover, water_cover_sampler, fragment.uv + east, 0.0).a,
                        textureSampleLevel(water_cover, water_cover_sampler, fragment.uv - east, 0.0).a),
                    max(textureSampleLevel(water_cover, water_cover_sampler, fragment.uv + south, 0.0).a,
                        textureSampleLevel(water_cover, water_cover_sampler, fragment.uv - south, 0.0).a),
                );
                deck *= smoothstep(0.1, 0.4, wet);
            }
        }
        colour = mix(dry_sand(colour, fragment, footprint, cream_line), colour, deck);
        colour = grown_and_built(colour, fragment, footprint, steepness, ground_normal);
        let unmeasured = 1.0 - smoothstep(0.0, 0.05, wetness);
        colour = rock_ground(colour, fragment, across, down, slope_pixel);
        // with the tide out the bed it uncovered reaches as far as the field's water, which is smooth at a
        // metre, and not only as far as the drawing's cover, whose outer 2 m texels drew the old waterline as a
        // stair
        let tide_out = view.water.z > 0.0 && wetness > 0.05;
        // a pool of a bog or damp ground is the drawing's water with no field: its edge is drawn crisp at the middle of
        // the drawing's soft edge, softened over a pixel, and on a bog the soft edge outside it is a ring of wet moss
        let edge = clamp(footprint / POOL_EDGE_SOFT + BOG_POOL_FEATHER * fragment.moss, 0.02, 0.5);
        // the edge frayed, where the fray is seen
        // only on the drawing's soft edge of a pool: away from one the cover is 0 and the fray must not make water there
        let on_the_edge = smoothstep(0.0, 0.12, cover.a) * (1.0 - smoothstep(0.88, 1.0, cover.a));
        let fray_seen = detail_seen(POOL_FRAY_ACROSS, footprint) * fragment.moss * on_the_edge;
        let fray = (moss_noise(fragment.world / POOL_FRAY_ACROSS, 861u).x - 0.5
            + 0.5 * (moss_noise(fragment.world / (0.4 * POOL_FRAY_ACROSS), 862u).x - 0.5)) * POOL_FRAY * fray_seen;
        let crisp = smoothstep(0.5 - edge, 0.5 + edge, cover.a + fray);
        // a fresh water's edge the same way, with bare mud along it
        let fresh = (1.0 - fragment.moss) * textureSampleLevel(water_shore, water_data_sampler, uv_data, 0.0).y
            * smoothstep(0.0, 0.12, cover.a);
        let bank_edge = clamp(footprint / POOL_EDGE_SOFT, 0.04, 0.5);
        let bank_fray = (pasture_noise(fragment.world / BANK_FRAY_ACROSS, 1771u) - 0.5) * BANK_FRAY * on_the_edge
            * detail_seen(BANK_FRAY_ACROSS, footprint);
        let bank_cover = smoothstep(0.5 - bank_edge, 0.5 + bank_edge, cover.a + bank_fray);
        let bare = smoothstep(0.35, 0.65, pasture_noise(fragment.world / BANK_MUD_STRETCH, 1772u));
        // (all of it where the drawing has its own pale water under the edge, or that shows as flecks along the bank)
        let mud_strip = fresh * (1.0 - bank_cover) * max(smoothstep(0.15, 0.4, cover.a),
            BANK_MUD_MOST * smoothstep(0.08, 0.35, cover.a + bank_fray) * mix(0.35, 1.0, bare));
        colour = mix(colour, BANK_MUD * mix(1.0, soil_grain(fragment.world, footprint), 0.5), mud_strip);
        let rim = unmeasured * fragment.moss * smoothstep(0.02, 0.45, cover.a) * (1.0 - crisp);
        colour = mix(colour, look_moss_wet_colour() * POOL_RIM_DARK, 0.65 * rim);
        // water the drawing has and the field has none of, with the field's water beside it, is not a pool: it is ground the
        // drawing painted the sea over (the foot of a sea dike, a strip a few metres wide whose stair-stepped edge is the
        // field's texels), and is the beach's wet sand, as the foreshore it is
        // (a bog's pool, known by the drawing's peat water, is water wherever it lies, beside a pond too)
        let peat = unmeasured * (1.0 - smoothstep(0.04, 0.12, distance(cover.rgb / max(cover.a, 0.004), DRAWN_PEAT_WATER)));
        var land_strip = 0.0;
        if (cover.a > 0.002 && fragment.rock == 0.0) {
            let here = field_at(uv_data);
            let dry_here = (1.0 - smoothstep(0.3, 0.5, here.w)) * (1.0 - smoothstep(0.03, 0.12, here.x));
            if (dry_here > 0.0) {
                land_strip = dry_here * smoothstep(0.3, 0.5, water_beside(uv_data)) * smoothstep(0.002, 0.05, cover.a) * (1.0 - peat);
            }
        }
        colour = mix(colour, wet_sand(0.0), land_strip);
        // a puddle of damp ground, told by the drawing's colour of it: unmeasured as a bog's pool is, but shallow and still
        // in the grass, grey blue green, its edge going softly over into it (after `docs/sketches/field-kinds-v2.png`)
        let puddle = unmeasured * (1.0 - fragment.moss) * (1.0 - land_strip)
            * (1.0 - smoothstep(0.02, 0.04, distance(cover.rgb / max(cover.a, 0.004), PUDDLE_DRAWN)));
        let water_cover = mix(mix(cover.a, crisp, unmeasured), bank_cover, fresh) * (1.0 - land_strip) * (1.0 - puddle);
        if (puddle > 0.0 && cover.a > 0.004) {
            colour = mix(colour, puddled(colour, fragment.world, cover.a, footprint), puddle);
        }
        colour = rained_ground(colour, fragment, footprint, deck);
        // where that leaves the drawing's own water showing (by a stream's mouth, on the sand beside the rock, whose
        // triangles carry a number mixed between their corners) it is wet sand
        if (dry_slate > 0.0 && map_has_slate()) {
            let drawn_water = smoothstep(0.002, 0.05, cover.a)
                * (1.0 - smoothstep(0.03, 0.12, distance(colour, cover.rgb / max(cover.a, 0.004))));
            colour = mix(colour, wet_sand(0.0), dry_slate * drawn_water);
        }
        // a bog's pool, known by the drawing's peat water: the sketch's lighter, warmer brown, darker under its bank
        let under_bank = 1.0 - smoothstep(0.55, 1.0, cover.a + fray);
        drawn = mix(drawn, look_bog_pool_colour() * (1.0 - BOG_POOL_UNDER_BANK * under_bank), peat);
        water_share = select(-1.0, water_cover, (water_cover > 0.004 || tide_out) && in_the_water > 0.0);
    }
    // (the one place the living water is worked out: a second made every pixel of the ground dearer)
    if (water_share >= 0.0) {
        let water = water_over(fragment, drawn, footprint);
        // where the drawing's water thins out towards its shore the bed the tide uncovered is still all
        // wet sand, or the drawing's water shows through it as a band along the old waterline
        colour = mix(colour, water.rgb, max(water_share, water.a) * in_the_water);
    }
    return vec4<f32>(under_the_clouds(colour, fragment.clip), texel.a);
}

