// The small plants of the ground: grass and the flowers in it, rush, reed, heather and marram (`plants.rs` has the rule and
// the numbers; `plants_shader.rs` writes the constants in front of this file).
//
// A tuft is seven triangles, a strip from its foot to its tip, and has no vertices of its own: its
// place, its size and its colour are worked out here from its number and the chunk's field, once a frame in a compute
// pass (`make_tufts`), and its points only shape it. A chunk's tufts are in blocks, each with its own run of numbers; a block's are drawn as its
// first so many, and each is given no size where it is not to be seen: where nothing grows, where it
// is one too many for the scale it stands at, and where it is too small on the screen to be a thing.
//
// Its colour is its kind of ground's in the drawing, a darker foot and a lighter tip, and a flower has a
// head of its own colour. It is lit as the side of the soft round mound of grass it grows in faces, not as
// its strip does, in three hard tones as a crown's leaves are (lit and warm, its own, a cool shade), so
// light falls on a field in round shapes and not as noise from the strips. `detail_seen` takes them away as
// the tuft gets small and leaves the drawing's colour at its foot, so a field from afar is the drawing.

struct PlantChunk {
    // where the chunk's north-west corner is: metres east, metres north
    corner: vec4<f32>,
}

@group(2) @binding(0) var plant_field: texture_2d<f32>;
@group(2) @binding(1) var<uniform> plant_chunk: PlantChunk;

struct TuftFragment {
    @builtin(position) clip: vec4<f32>,
    // how far along it this is, from 0 at the foot to 1 at the tip
    @location(0) along: f32,
    // how much of the sun reaches it among its neighbours (`bed_sunlit`): 1 but in a bed of tulips
    @location(1) sunlit: f32,
    // its colours, the same over the whole of it (`Tuft::paint`)
    @location(2) @interpolate(flat) number: u32,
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
// how a plant takes the wind (`wind_at`): a wind of `WIND_FOR_FULL_LEAN` m/s lays grass over as far as it goes, a
// share of its height; a swaying blade is this much more and less over, as a share of that, at its own rate and in
// waves over its stand (`wave_at`); each plant's swing is this much of a turn before or after its neighbours'. How
// much of the grass's lean a stiffer plant takes and how fast each swings, in swings a second, is by eye
// (the README, "The wind over the land").
const WIND_FOR_FULL_LEAN: f32 = 25.0;
const MOST_WIND_LEAN: f32 = 0.5;
const GRASS_WAVE: f32 = 0.55;
const OWN_PHASE: f32 = 0.18;
// no tuft is on the sequence's own place, which has rows the eye finds: each is off it by up to this
// share of the room it has (the distance between the tufts when it is the last one drawn)
const OFF_ITS_PLACE: f32 = 1.0;
// a dike's grass (the `DIKE` form, `dijk-en-wiel-map.png`) is a pasture's (the `PASTURE` form, by `pasture_place`), with
// the deeper tone of its slope (`dike_tone`). On a slope there are this much fewer tufts, its blades are this much
// longer and slimmer, and lie down it as far as this share of their height (by eye, for all)
const DIKE_FEWER_TUFTS: f32 = 0.35;
// its tufts stand this share of a pasture's: at their full height they read as a grid on the dike's face
const DIKE_TUFT_HEIGHT: f32 = 0.8;
const DIKE_LONGER: f32 = 0.7;
const DIKE_SLIMMER: f32 = 0.4;
const DIKE_LIE: f32 = 1.1;
// the slope a blade is shaped and coloured by is taken over this many samples either way, as the ground's is smoothed
const DIKE_SLOPE_REACH: i32 = 2;
// a flower: where its head begins along it, and how wide its stem and its head are as shares of a tuft
const HEAD_FROM: f32 = 0.78;
const STEM_WIDTH: f32 = 0.28;
const HEAD_WIDTH: f32 = 1.7;
// reed (the `REED` form): how much of a tuft's lean a stiff stem has, how much less it narrows to its
// tip, its green (the year's shoots, by eye from the pond sketch), how much taller last year's buff
// stems stand, and their old plumes' colours (each plume one between the pale and the dark, darker at its
// foot by the share below), how wide it is (it begins where a flower's head does) and how far it nods
// over, as a share of the stem's height
const REED_LEAN: f32 = 0.3;
// the share of the reed sheaves that stand in a marsh's pools all the same
const MARSH_POOL_SHEAVES: f32 = 0.15;
const REED_TAPER: f32 = 0.5;
const REED_GREEN: vec3<f32> = vec3<f32>(0.56, 0.61, 0.29);
// The upper part of a shoot goes over to straw, more in some shoots than in others (the sketches' reeds are a deep green at
// the foot and gold at the tip).
const REED_STRAW: vec3<f32> = vec3<f32>(0.84, 0.74, 0.42);
const REED_STRAW_LEAST: f32 = 0.35;
const REED_STRAW_FROM: f32 = 0.35;
// Reed stands in sheaves, as every sketch draws it: one in each cell of a lattice this many metres across, this wide at most,
// its shoots drawn in to one foot and fanning out from it, this far at its edge as a share of their height; a shoot is a
// broad leaf, this much wider than a tuft of grass.
const REED_SPACING: f32 = 1.2;
const REED_WIDEST: f32 = 0.95;
const REED_GATHER: f32 = 1.9;
const REED_FAN: f32 = 0.42;
const REED_WIDTH: f32 = 1.9;
const OLD_REED_TALLER: f32 = 1.45;
const PLUME_PALE: vec3<f32> = vec3<f32>(0.83, 0.71, 0.49);
const PLUME_DARK: vec3<f32> = vec3<f32>(0.60, 0.47, 0.32);
const PLUME_FOOT: f32 = 0.75;
const PLUME_WIDTH: f32 = 2.3;
const PLUME_NOD: f32 = 0.22;
// soft rush (the `RUSHY` form, after the damp pasture of Pascal's `docs/sketches/field-kinds-v2.png`): tussocks
// about this many metres apart, this share of the places having one (one in 9 m2, as the sketch's), each this wide
// across at most. A rush's feet are drawn in towards the tussock's middle by this much and its stems fan out this
// far at the edge, as a share of their height (`RUSH_HEIGHT`, 30 to 150 cm, most near 0.8), so a clump reads as
// one with blades of its own; it is dark at its foot and goes to a light yellow green at its tips (`EVEN_BLADE`), and a
// few stems carry a brown flower head. A rush tuft is this much wider than a grass one. The grass between them is
// grazed short (the row's height), its blades light at their tips and a fifth lighter or darker than each other.
// The colours are matched to the sketch's by eye and by measuring both.
const TUSSOCK_SPACING: f32 = 2.1;
const TUSSOCK_WIDEST: f32 = 1.9;
// they gather in loose groups with open ground between: the share of the cells that have one goes from few to nearly
// all with a slow noise this many metres across, about half on average (one in 9 m2, as before)
const TUSSOCK_GROUP: f32 = 7.0;
const RUSH_GATHER: f32 = 1.8;
const RUSH_FAN: f32 = 1.0;
const RUSH_WIDTH: f32 = 1.8;
const RUSH_GREEN: vec3<f32> = vec3<f32>(0.42, 0.49, 0.23);
const RUSH_TIP: vec3<f32> = vec3<f32>(0.64, 0.65, 0.33);
const RUSH_HEAD: vec3<f32> = vec3<f32>(0.58, 0.44, 0.27);
const RUSH_HEADS: f32 = 0.09;
// this share of a tussock's tufts are its short old leaves round its foot, dark and broad: the shade a clump stands in
const RUSH_FOOT_SHARE: f32 = 0.3;
const RUSH_FOOT_HEIGHT: f32 = 0.28;
const RUSH_FOOT_WIDTH: f32 = 1.7;
const RUSH_FOOT_GREEN: vec3<f32> = vec3<f32>(0.38, 0.44, 0.20);
// The grass between them is a grazed sward with small tufts in it, built as a pasture's: the ground's own colour and
// patches (`damp_tint`), its blades slender and leaning, little lighter or darker than each other and than the ground,
// so it reads as a soft texture. A tuft may stand in each cell of a lattice this many metres across, on this share of
// them, this wide at most, its blades drawn in and arching out, this tall; the sward between is the row's height to
// this much more.
const DAMP_SPACING: f32 = 0.8;
const DAMP_TUFTS: f32 = 0.65;
const DAMP_WIDEST: f32 = 0.6;
const DAMP_GATHER: f32 = 1.4;
const DAMP_TUFT_HEIGHT: f32 = 0.22;
const DAMP_SWARD_TALLEST: f32 = 1.3;
const DAMP_BLADE_WIDTH: f32 = 0.9;
const DAMP_BLADE_SHADE: f32 = 0.11;
// a blade is painted by `EVEN_BLADE`, dark at its foot and light at its tip: its foot is lifted and its tip lowered
// by these, so it stands out little from the ground
const DAMP_FOOT: f32 = 1.03;
const DAMP_TIP: f32 = 1.03;
// a tuft of it stands out a little deeper than the sward
const DAMP_TUFT_TINT: vec3<f32> = vec3<f32>(0.93, 0.96, 0.9);
// heather (the `HEATHER` form, ling, by eye from Pascal's `docs/sketches/open-heide-tile.png` and the pictures of
// single plants he showed: a bush is many thin shoots fanning out from one foot, the outer ones arching out,
// each a leafy green lower part and a long flower spike, often with a green tip). The heath is in the drifts
// the generator lays (`plants::in_the_drifts`, the field's share of flowers in a heath's row); in a drift a
// bush may stand in each cell of a lattice this many metres across, this share of the places having one (less
// towards the drift's edge), each this wide across at most, so
// neighbours grow into each other. A shoot is this much wider than a grass tuft (it stands for several); its
// leaves yellow-green; its spike begins this far along it and its green tip this far. Some bushes are in full
// flower and some hardly (by age and season; ling flowers from August, drawn in flower by choice as the
// sketches have it): this share of the bushes flower, a flowering bush's shoots this share to all in flower,
// the rest at most that share. The flowers' mauve, each spike between the pale and the deep. How far a shoot
// leans out at the bush's middle and at its edge, as a share of its height, and how round a bush's light is.
const BUSH_SPACING: f32 = 0.7;
const BUSH_SHARE: f32 = 1.0;
const BUSH_WIDEST: f32 = 1.3;
const SHOOT_WIDTH: f32 = 2.4;
const HEATHER_GREEN: vec3<f32> = vec3<f32>(0.46, 0.49, 0.28);
const SPIKE_FROM: f32 = 0.38;
const GREEN_TIP_FROM: f32 = 0.93;
const FLOWERING_BUSHES: f32 = 0.75;
const FLOWERING_SHOOTS: f32 = 0.6;
const GREEN_BUSH_SHOOTS: f32 = 0.2;
const HEATHER_PALE: vec3<f32> = vec3<f32>(0.81, 0.59, 0.66);
const HEATHER_DEEP: vec3<f32> = vec3<f32>(0.64, 0.43, 0.52);
const SHOOT_LEAN_MIDDLE: f32 = 0.1;
const SHOOT_ARCH: f32 = 0.6;
const BUSH_RELIEF: f32 = 1.2;
// marram (the `MARRAM` form, helmgras, by eye from the dune of Pascal's
// `docs/sketches/dutch-3d-layouts-poldermolen-and-dunes.png`: tussocks of long rolled blades arching out from one
// foot, olive, with bare sand between). It is in the drifts the generator lays on the dunes (the field's share
// of flowers in a sand's row); in a drift a tussock may stand in each cell of a lattice this many metres across,
// this share of the places having one (less towards the drift's edge), each this wide across at most. A blade is
// this much wider than a grass tuft (it stands for several); its olive green, and the straw of the dead blades a
// tussock keeps, from none to this share of a tussock's; how far a blade leans out at the tussock's middle and at
// its edge, as a share of its height, how much of the wind's and its patch's lean a stiff blade takes, and how
// round a tussock's light is. In summer a tussock may hold up its flowering spikes, narrow and pale straw to buff
// (7 to 22 cm on a stiff stem over the leaves, Heukels' Flora): this share of the tussocks has them, on this share
// of its blades' places, each stem this much taller than the blades, its spike this wide as a share of a tuft
// (by eye from Pascal's photographs, 2026-12-15).
const TUFT_SPACING: f32 = 1.6;
const TUFT_SHARE: f32 = 0.95;
const TUFT_WIDEST: f32 = 1.6;
const BLADE_WIDTH: f32 = 1.5;
const MARRAM_GREEN: vec3<f32> = vec3<f32>(0.62, 0.62, 0.36);
const MARRAM_DRY: vec3<f32> = vec3<f32>(0.84, 0.77, 0.56);
const MOST_DEAD_BLADES: f32 = 0.25;
const BLADE_LEAN_MIDDLE: f32 = 0.25;
const BLADE_ARCH: f32 = 1.0;
const BLADE_STIFF: f32 = 0.5;
const TUFT_RELIEF: f32 = 1.0;
// a raised bog's tussocks (the `BOG` form, by eye from the "Hoogveen" of Pascal's
// `docs/sketches/dutch-nature-tiles-set-2.png` and photographs of the Fochteloërveen and Bargerveen): hare's-tail
// cotton grass (Eriophorum vaginatum) and purple moor grass in tussocks 0.5 to 0.9 m across, their blades arching
// out as marram's do (`BLADE_*`), bright yellow green, with some straw of last year's. A tussock may stand in each cell
// of a lattice this many metres across, on this share of the places, this wide at most; the sphagnum between them is
// the ground's (`moss` in `water.wgsl`). In late May and June cotton grass is in fruit: this share of the tussocks
// hold up white heads, on this share of their places, each on a stem this tall in metres (to 0.5 m, Heukels' Flora);
// in the wet hollows between, common cotton grass (E. angustifolium) stands singly on this share of the places, in and
// round the tussocks' groups.
const BOG_SPACING: f32 = 1.8;
const BOG_SHARE: f32 = 0.7;
// the groups the tussocks stand in: a noise this many metres across, and the value from which they are thick (above
// half, so about a third of the bog has them; Pascal 2026-12-15: "group them a bit more")
const BOG_GROUP: f32 = 7.0;
const BOG_GROUP_FROM: f32 = 0.5;
const BOG_WIDEST: f32 = 1.1;
const MOOR_GREEN: vec3<f32> = vec3<f32>(0.66, 0.68, 0.42);
// A slufter's salt meadow (`SALT_MEADOW`, `plants::salt_meadow`): the grey green of salt grass and sea plantain, and
// sea lavender's flowers over it, a pale to a deeper lilac, 20 to 40 cm high (Heukels' Flora; colours by eye from
// Pascal's photograph of De Slufter in flower).
const SALT_GREEN: vec3<f32> = vec3<f32>(0.61, 0.65, 0.42);
const SEA_LAVENDER_PALE: vec3<f32> = vec3<f32>(0.70, 0.60, 0.82);
const SEA_LAVENDER_DEEP: vec3<f32> = vec3<f32>(0.52, 0.40, 0.68);
const SEA_LAVENDER_HEIGHT: f32 = 0.3;
const MOOR_DRY: vec3<f32> = vec3<f32>(0.80, 0.68, 0.46);
const COTTON_TUSSOCKS: f32 = 0.2;
const COTTON_STEMS: f32 = 0.1;
const COTTON_HEIGHT: f32 = 0.42;
const COTTON_SCATTER: f32 = 0.005;
const COTTON_WHITE: vec3<f32> = vec3<f32>(0.97, 0.97, 0.93);
const MOSS_SHOOT_SHADE: vec3<f32> = vec3<f32>(0.42, 0.41, 0.20);
const MOSS_SHOOT_LIGHT: vec3<f32> = vec3<f32>(0.64, 0.61, 0.33);
// a tussock is far denser than grass: the blades' places this many times its reach from its middle are drawn in to it,
// so it has this squared times the blades (by eye, Pascal: "fuller tussocks", "bit more dense")
const TUFT_GATHER: f32 = 1.8;
// a pasture (the `PASTURE` form, by eye from the ground of `docs/sketches/eendenkooi-swans-tile.png`): a tuft may stand in
// each cell of a lattice this many metres across, on this share of the places on lush ground and this on the rest,
// this wide at most, its blades drawn in and arching out as marram's; its green against the pasture's own colour. This
// share of the places in the middle of a drift is a flower, and this anywhere; a flower's head this much wider than a
// meadow's. On worn ground this share of the grass is left.
const PASTURE_SPACING: f32 = 1.5;
const PASTURE_TUFTS_LUSH: f32 = 0.8;
const PASTURE_TUFTS: f32 = 0.55;
const PASTURE_WIDEST: f32 = 0.95;
// a blade of a tuft is this much wider than the sward's, so a tuft reads as one from the height the sketches are seen from
const PASTURE_TUFT_WIDTH: f32 = 1.5;
const PASTURE_GATHER: f32 = 1.5;
const PASTURE_TUFT_TINT: vec3<f32> = vec3<f32>(0.95, 0.98, 0.82);
// The blades between the tufts stand up to this many times the grazed height: the ones a cow passed by.
const PASTURE_SWARD_TALLEST: f32 = 2.2;
// a flower meadow (the `WILDFLOWER` form, by eye from the "Wildflower meadow" of Pascal's
// `docs/sketches/field-kinds-v2.png`, its grass measured 150, 144, 70): loose blades wider than a sward's, leaning
// further and each its own way, each between the dark and the light green, a share of them last year's straw.
const MEADOW_DARK: vec3<f32> = vec3<f32>(0.52, 0.51, 0.24);
const MEADOW_LIGHT: vec3<f32> = vec3<f32>(0.80, 0.75, 0.41);
const MEADOW_STRAW: vec3<f32> = vec3<f32>(0.82, 0.72, 0.45);
const MEADOW_TIP: vec3<f32> = vec3<f32>(0.88, 0.84, 0.52);
const MEADOW_STRAW_SHARE: f32 = 0.16;
const MEADOW_BLADE_WIDTH: f32 = 2.3;
const MEADOW_LOOSE: f32 = 0.55;
// Its flowers, mixed all through it, each kind thicker here and thinner there by a smooth noise this many metres
// across of its own: the row's share of flowers is shared among cream umbels (yarrow, wild carrot), buttercups,
// red clover and lilac spikes by these; and this share of the other places holds a grass's straw seed head. The
// heights in metres are the plants' (Heukels' Flora), a head's width its real one, and a head too small to see
// is its stem's colour (`detail_seen`).
const MEADOW_DRIFT: f32 = 4.0;
const MEADOW_UMBELS: f32 = 0.27;
const MEADOW_BUTTERCUPS: f32 = 0.28;
const MEADOW_CLOVER: f32 = 0.32;
const MEADOW_SEEDS: f32 = 0.08;
const UMBEL_HEIGHT: f32 = 0.68;
const BUTTERCUP_HEIGHT: f32 = 0.60;
const CLOVER_HEIGHT: f32 = 0.55;
const LILAC_HEIGHT: f32 = 0.70;
const SEED_HEIGHT: f32 = 0.75;
const UMBEL_WIDTH: f32 = 0.18;
const BUTTERCUP_WIDTH: f32 = 0.11;
const CLOVER_WIDTH: f32 = 0.10;
const LILAC_WIDTH: f32 = 0.09;
const SEED_WIDTH: f32 = 0.06;
const UMBEL_CREAM: vec3<f32> = vec3<f32>(0.95, 0.92, 0.74);
const BUTTERCUP_YELLOW: vec3<f32> = vec3<f32>(0.93, 0.78, 0.16);
const CLOVER_PINK: vec3<f32> = vec3<f32>(0.80, 0.43, 0.53);
const MEADOW_LILAC: vec3<f32> = vec3<f32>(0.70, 0.60, 0.74);
const SEED_STRAW: vec3<f32> = vec3<f32>(0.86, 0.75, 0.48);
// a head fades as if it were this share of its width
const MEADOW_HEAD_SEEN: f32 = 0.65;
// which of them a meadow's head is (`Tuft::flags`)
const UMBEL: u32 = 1u;
const BUTTERCUP: u32 = 2u;
const CLOVER: u32 = 3u;
const LILAC: u32 = 4u;
const SEED_HEAD: u32 = 5u;
// The foot and the tip of a blade of a pasture or of reed against its own colour, going over evenly from one to the other
// (the three hard tones of the other grasses were dark blocks at every foot of so short a grass).
const BLADE_FOOT: f32 = 0.74;
const BLADE_TIP: f32 = 1.14;
// How much lighter or darker a blade of a pasture is than its ground, either way: this is what makes it grass and not a
// green sheet.
const PASTURE_BLADE_SHADE: f32 = 0.2;
// The share of a pasture's plants that flower in the middle of a drift of lilac, which stands as a bush.
const PASTURE_LILAC_IN_FLOWER: f32 = 0.9;
const PASTURE_IN_FLOWER: f32 = 0.75;
const PASTURE_STRAY_FLOWERS: f32 = 0.006;
// a far flower is its head alone, from this far up: its stem is thinner than a pixel there
const PASTURE_FAR_HEAD_FROM: f32 = 0.35;
const PASTURE_FAR_HEAD_WIDER: f32 = 1.5;
const PASTURE_WORN_GRASS: f32 = 0.25;
// slate's cliff turf (`CLIFF_TURF`): a blade of grass up to this many times the grazed height; a flower of a drift, its
// height in metres, on this share of the places in the middle of one; a gorse bush draws its tufts in from this many
// times its radius, this much wider than a grass tuft, on this share of them a flower
const CLIFF_SWARD_TALLEST: f32 = 2.8;
const CLIFF_BLADE_SHADE: f32 = 0.18;
const CLIFF_IN_FLOWER: f32 = 0.85;
// thrift and campion grow in cushions and red fescue in tussocks: one in each cell of a lattice this many metres across, on
// this share of the places off a drift, this wide at most, its blades drawn in from this many times its radius, a
// fescue's tussock this tall; a flower's head this much wider than a meadow's, standing for a cluster
const CUSHION_SPACING: f32 = 0.75;
const CUSHION_SHARE: f32 = 0.45;
const CUSHION_WIDEST: f32 = 0.7;
const CUSHION_GATHER: f32 = 1.5;
const FESCUE_TALL: f32 = 0.24;
// over the tallest cushion or flower (`LING_TALL` and its spread)
const CLIFF_TALLEST: f32 = 0.4;
const CLIFF_HEAD_WIDER: f32 = 2.2;
const THRIFT_TALL: f32 = 0.16;
const CAMPION_TALL: f32 = 0.13;
const LING_TALL: f32 = 0.28;
const GORSE_GATHER: f32 = 1.5;
const GORSE_WIDTH: f32 = 2.2;
const GORSE_BLOOM: f32 = 0.3;
// an orchard (the pasture's grass, `orchard_ground` in `shader.wgsl`): many more small flowers than a pasture, this
// share of the places white daisies and yellow ones anywhere, standing this low; under a tree this much less of the
// grass and its flowers, and this much shorter.
const ORCHARD_STRAY_FLOWERS: f32 = 0.09;
const ORCHARD_BUTTERCUP_HEIGHT: f32 = 0.17;
const ORCHARD_DAISY_HEIGHT: f32 = 0.11;
const ORCHARD_UNDER_THINNED: f32 = 0.55;
const ORCHARD_UNDER_SHORTER: f32 = 0.45;
const SPIKED_TUSSOCKS: f32 = 0.55;
const SPIKE_STEMS: f32 = 0.12;
const SPIKE_TALLER: f32 = 1.3;
const SPIKE_WIDTH: f32 = 1.2;
const SPIKE_PALE: vec3<f32> = vec3<f32>(0.92, 0.86, 0.64);
const SPIKE_BUFF: vec3<f32> = vec3<f32>(0.76, 0.66, 0.46);
// grey dune grass behind the foredune (`plants::GREY_DUNE_HEIGHT`, 0.25 m, in a sand's row where the generator lays
// its drifts): the row's height is below this where it grows (marram's is 0.8 m); its olive, by eye from the
// sketches' dunes; and where a smooth noise this many metres across is above this, bare sand, the drawing's own colour
const GREY_DUNE_BELOW: f32 = 0.45;
const GREY_DUNE_GREEN: vec3<f32> = vec3<f32>(0.66, 0.64, 0.41);
const GREY_DUNE_PATCH: f32 = 3.0;
const GREY_DUNE_BARE_FROM: f32 = 0.8;
// the short grass of the sand, grey dune grass and what stands between the marram's tussocks (the ground's shader
// paints under it, `dune_sand`): this tall, in tufts this far apart, this wide, this share of the places in a
// cell having one where the cover is whole, and nothing outside one; a blade this much of a
// grass tuft's width; and between the marram this share of its drift's cover (by eye)
const SWARD_HEIGHT: f32 = 0.24;
const SWARD_SPACING: f32 = 0.7;
const SWARD_WIDEST: f32 = 0.65;
const SWARD_SHARE: f32 = 0.75;
const SWARD_WIDTH: f32 = 1.0;
const SWARD_UNDER_MARRAM: f32 = 0.7;
// a tuft of the sand's head value: from afar it is its own colour and not the drawing's under it
const DUNE_HEAD: f32 = 5.0;
// wheat (the `WHEAT` form, ripe by choice, by eye from Pascal's photographs of a stand of wheat and the front left
// field of `docs/sketches/polder-crop-fields-wide.png`): straw stems standing close, each a leafy lower part, a bare
// stem and its ear from where a flower's head begins. A stem is this much wider than a grass tuft (it stands for
// several); the straw, and each ear between the pale and the deep gold. A tramline is the two wheel tracks of the
// sprayer, `TRAMLINE_TRACKS` apart and `TRACK_WIDTH` wide, where nothing grows (the ground's shader paints them
// bare soil); where
// the tramlines run is the field's own, round its headland and back and forth across it (`Grounds::tramline` in
// the tiles, given as the wheat's share of flowers: the metres to a tramline's middle, up to `TRAMLINE_TOLD`). It stops at the field's margin (`plants::near_the_edge`), whose grass has the margin's
// flowers: a poppy's red, chamomile's and yarrow's white, a cornflower's blue, corn marigold's yellow, phacelia's
// mauve (`margin_colour`, by eye from Pascal's photographs of veldzomen).
const WHEAT_WIDTH: f32 = 1.4;
// a drill sows its wheat in rows (`DRILL_ROWS` in `shader.wgsl`), a stem this share of a row's width to either side
const ROW_WANDER: f32 = 0.6;
// single poppies through the wheat (Pascal's sketch "Crop field", `docs/sketches/field-kinds-v2.png`): this share
// of the stems, on the mean, thicker in patches this many metres across, standing this much over the ears
const CROP_POPPIES: f32 = 0.005;
const CROP_POPPY_PATCH: f32 = 6.0;
const CROP_POPPY_TALLER: f32 = 1.08;
// a crop's verge of grass and flowers against its ground, for what of it is too small to see
const VERGE_TINT: vec3<f32> = vec3<f32>(0.7, 0.8, 0.7);
// stubble (`plants::STUBBLE_HEIGHT`, 0.15 m, in a crop's row on a harvested field): the row's height is below this
// where it is (standing wheat's is 0.85 m); a cut stem, bare of leaf and ear, of this pale bleached straw, as
// thin as this share of a standing stem, on this share of the stems' places, so the ground shows between them
// (by eye, from photographs of wheat stubble)
const STUBBLE_BELOW: f32 = 0.4;
const STUBBLE_STRAW: vec3<f32> = vec3<f32>(0.9, 0.83, 0.62);
const STUBBLE_THIN: f32 = 0.45;
const STUBBLE_SHARE: f32 = 0.6;
const WHEAT_STRAW: vec3<f32> = vec3<f32>(0.8, 0.64, 0.3);
const EAR_PALE: vec3<f32> = vec3<f32>(0.86, 0.7, 0.34);
const EAR_DEEP: vec3<f32> = vec3<f32>(0.72, 0.53, 0.22);
const POPPY_RED: vec3<f32> = vec3<f32>(0.86, 0.16, 0.1);
const CORNFLOWER_BLUE: vec3<f32> = vec3<f32>(0.33, 0.45, 0.85);
const CHAMOMILE_WHITE: vec3<f32> = vec3<f32>(0.97, 0.96, 0.9);
const MARIGOLD_YELLOW: vec3<f32> = vec3<f32>(0.96, 0.8, 0.15);
const PHACELIA_MAUVE: vec3<f32> = vec3<f32>(0.62, 0.55, 0.82);
// the stems that stand this far beside a track are in its shade, their colour times this, so the tracks read as
// lines where the drawing under them is the wheat's own gold (by eye, as the sketch draws them)
const TRACK_SHADE_WIDTH: f32 = 0.5;
const TRACK_SHADE: f32 = 0.72;
// tulips (the `TULIP` form, in flower by choice, by eye from Pascal's pictures of a stand of red tulips and of
// fields in bands of colour): a clump may stand in each cell of a lattice this many metres across, on this share of
// the places, and the tufts' places within this many metres across of its middle are its flowers, drawn in towards
// the middle by this share of their way, each a stem and a flower with a broad leaf of its own ("tulips also have
// leafes", "they are like groups right not just stalks with a flower", "bigger leafs might help"). The clumps stand
// close, in beds, and none along the edge between two beds, where the path is (`BED_PATH`; "thats packed to tight",
// of a field covered edge to edge). A tulip is this much wider than a grass tuft at its flower's widest, 7 cm; its
// foot, where its leaf sheathes it, its stem and its flower's top are these shares of that. The bare stem ends and
// the flower begins this far along it (11 cm of a 54 cm tulip, a large flower's), and the flower is widest this
// far along. A leaf's tip is this share of the plant's height out from its foot and that share up, each more or
// less by a third. Its green is the grey green of a tulip's leaf. A flower is the colour of its bed (`BED_COLOURS`,
// the drawing's stripes; `bed_across` in `shader.wgsl` says which, as the ground's shader asks it), each
// clump a little lighter or darker by this much.
const TULIP_SPACING: f32 = 0.22;
const TULIP_PLANTS: f32 = 0.95;
const TULIP_GATHER: f32 = 0.32;
const TULIP_DRAWN_IN: f32 = 0.6;
const TULIP_WIDTH: f32 = 2.0;
const TULIP_FOOT: f32 = 1.2;
const TULIP_STEM: f32 = 0.2;
const TULIP_TOP: f32 = 0.5;
const TULIP_STEM_UNTIL: f32 = 0.8;
const TULIP_WIDEST: f32 = 0.9;
const TULIP_LEAF_OUT: f32 = 0.5;
const TULIP_LEAF_UP: f32 = 0.62;
const TULIP_GREEN: vec3<f32> = vec3<f32>(0.52, 0.55, 0.33);
const TULIP_SHADE: f32 = 0.12;
// between the drifts: wavy hair-grass this tall in metres, in its ground's colour (`heath_grass_colour`) times this, on
// this share of the tufts' places,
// and only this share of them where a smooth noise this many metres across is above this (the grass wears thin)
const HEATH_GRASS_HEIGHT: f32 = 0.3;
const HEATH_GRASS_TONE: vec3<f32> = vec3<f32>(0.97, 1.01, 0.95);
const HEATH_GRASS_SHARE: f32 = 1.0;
const BARE_PATCH: f32 = 4.0;
const BARE_FROM: f32 = 0.85;
const HEATH_GRASS_THIN: f32 = 0.35;
// the mounds grass grows in: a smooth noise about this many metres across, a second this share of it
// turned across the first, and how steep they are (their slopes times this)
const MOUND: f32 = 2.0;
const MOUND_SECOND: f32 = 0.47;
const MOUND_RELIEF: f32 = 4.0;
// the three tones: lit above this light, mixed this much with the warm light; shaded below that, times
// a cool blue-green. Under the drawing's light, high in the north-west, a third of a field is shaded and
// a third lit (measured over the mounds; a low sun shades more)
const GRASS_LIT_FROM: f32 = 0.87;
const GRASS_LIGHT_MIX: f32 = 0.18;
const GRASS_WARM: vec3<f32> = vec3<f32>(1.0, 0.97, 0.6);
const GRASS_SHADE_BELOW: f32 = 0.72;
const GRASS_SHADE: vec3<f32> = vec3<f32>(0.78, 0.81, 0.66);
// the field's bands of taller and shorter grass: a slow noise about this many metres across, cut into this
// many flat levels; the shortest band's tufts are this share of the kind's height and the tallest's that,
// and their colour times these, shorter grass lighter and yellower, taller deeper and bluer
const BAND: f32 = 9.0;
const BAND_STEPS: f32 = 4.0;
const BAND_LOW: f32 = 0.65;
const BAND_HIGH: f32 = 1.25;
const BAND_SHORT_TONE: vec3<f32> = vec3<f32>(1.05, 1.01, 0.86);
const BAND_TALL_TONE: vec3<f32> = vec3<f32>(0.88, 0.92, 0.82);
// now and then the grass is drier: where a slow noise about this many metres across is above this, its
// colour mixed this much with straw
const DRY_PATCH: f32 = 3.0;
const DRY_FROM: f32 = 0.82;
const DRY_MIX: f32 = 0.35;
const DRY: vec3<f32> = vec3<f32>(0.84, 0.77, 0.47);

// a cut hay meadow (the `HAY` form, by eye from "Hay meadow, cut" of `docs/sketches/field-kinds-v2.png`; its
// colours and its windrows are the ground's, `shader.wgsl`). Stubble stands on this share of the tufts' places, in
// this tone against the ground; small clumps of new grass, one at most in each cell of a lattice this many metres
// across on this share of them, this wide, this tall, in this green. In a windrow the straw lies along the row: a
// blade's tip this far along it from its foot, as a share of its height, and that much across at most; a blade is
// this much thinner than a grass tuft, and pales to this much of the straw's colour at its tip.
const HAY_STUBBLE_SHARE: f32 = 0.45;
const HAY_STUBBLE_TONE: f32 = 0.9;
const HAY_CLUMP_SPACING: f32 = 1.5;
const HAY_CLUMP_SHARE: f32 = 0.55;
const HAY_CLUMP_WIDE: f32 = 0.55;
const HAY_CLUMP_HEIGHT: f32 = 0.2;
const HAY_CLUMP_GREEN: vec3<f32> = vec3<f32>(0.55, 0.58, 0.25);
const HAY_LIE: f32 = 1.3;
const HAY_ACROSS: f32 = 0.45;
const HAY_BLADE_WIDTH: f32 = 0.75;
const HAY_CLUMP_BLADE: f32 = 1.4;
const HAY_PALE: f32 = 1.12;

// an alder carr's floor (the `SEDGE` form, by eye from "Elzenbroekbos" of Pascal's
// `docs/sketches/dutch-nature-tiles-set-2.png`): a tussock of sedge may stand in each cell of a lattice this many metres
// across, on this share of the places that are a hummock and not water (`carr_level`), this wide at most, its blades
// drawn in and arching out as marram's; this share of the tussocks are a fern, lower, its leaves broader and arching
// further. Between them short grass on this share of the hummocks' places. The colours: sedge pale olive with paler
// tips, a fern a fresher green.
const SEDGE_SPACING: f32 = 1.15;
const SEDGE_SHARE: f32 = 0.7;
const SEDGE_WIDEST: f32 = 0.85;
const SEDGE_GATHER: f32 = 1.6;
const SEDGE_GRASS_SHARE: f32 = 0.1;
const SEDGE_GRASS_HEIGHT: f32 = 0.14;
const SEDGE_GREEN: vec3<f32> = vec3<f32>(0.55, 0.545, 0.27);
const SEDGE_TIP: vec3<f32> = vec3<f32>(0.76, 0.71, 0.42);
const FERNS: f32 = 0.18;
const FERN_HEIGHT: f32 = 0.8;
const FERN_GREEN: vec3<f32> = vec3<f32>(0.40, 0.49, 0.21);
const FERN_WIDTH: f32 = 3.3;
// a tussock's blade is this much wider than a tuft of grass
const SEDGE_WIDTH: f32 = 2.9;

fn plant_hash(value: u32) -> u32 {
    let state = value * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

fn unit(value: u32) -> f32 {
    return f32(value >> 8u) / 16777216.0;
}

// A smooth noise, 0 to 1, from the corners of the cell of a unit lattice it is in, and its slope: how much it
// rises per unit along x and along y. `salt` makes another noise.
fn noise_and_slope(at: vec2<f32>, salt: u32) -> vec3<f32> {
    let cell = floor(at);
    let within = at - cell;
    let eased = within * within * (3.0 - 2.0 * within);
    let eased_slope = 6.0 * within * (1.0 - within);
    let corner = vec2<i32>(cell);
    let north_west = unit(plant_hash(bitcast<u32>(corner.x) + plant_hash(bitcast<u32>(corner.y) + salt)));
    let north_east = unit(plant_hash(bitcast<u32>(corner.x + 1) + plant_hash(bitcast<u32>(corner.y) + salt)));
    let south_west = unit(plant_hash(bitcast<u32>(corner.x) + plant_hash(bitcast<u32>(corner.y + 1) + salt)));
    let south_east = unit(plant_hash(bitcast<u32>(corner.x + 1) + plant_hash(bitcast<u32>(corner.y + 1) + salt)));
    let twist = north_west - north_east - south_west + south_east;
    return vec3<f32>(
        north_west + (north_east - north_west) * eased.x + (south_west - north_west) * eased.y + twist * eased.x * eased.y,
        eased_slope.x * ((north_east - north_west) + twist * eased.y),
        eased_slope.y * ((south_west - north_west) + twist * eased.x),
    );
}

// The band of grass at `at`: 0 the shortest, 1 the tallest, in `BAND_STEPS` flat levels with hard edges
// between, as the bands of a mown or grazed field are.
fn band_at(at: vec2<f32>) -> f32 {
    let noise = 0.65 * noise_and_slope(at / BAND, 509u).x + 0.35 * noise_and_slope(at / BAND * 2.3 + 17.0, 509u).x;
    // the two octaves gather near the middle; spread them back over 0 to 1
    let spread = clamp((noise - 0.5) * 2.2 + 0.5, 0.0, 0.999);
    return floor(spread * BAND_STEPS) / (BAND_STEPS - 1.0);
}

// The mound of grass at `at` (metres east and north): the normal of a smooth noise of `MOUND` metres and of
// a smaller one turned across it, so there are no cells for the eye to find (one mound in each cell of a
// lattice was seen as a net of hexagons), and in w how dry the grass is there, 0 to 1.
fn mound_at(at: vec2<f32>) -> vec4<f32> {
    let first = noise_and_slope(at / MOUND, 131u).yz / MOUND;
    let turned = vec2<f32>(0.8 * at.x - 0.6 * at.y, 0.6 * at.x + 0.8 * at.y);
    let across = noise_and_slope(turned / (MOUND * MOUND_SECOND) + 31.0, 137u).yz / (MOUND * MOUND_SECOND);
    // the second's slope turned back to east and north
    let second = vec2<f32>(0.8 * across.x + 0.6 * across.y, -0.6 * across.x + 0.8 * across.y);
    let slope = first + 0.5 * second;
    let dry = noise_and_slope(at / DRY_PATCH + 57.0, 733u).x;
    return vec4<f32>(normalize(vec3<f32>(-slope * MOUND_RELIEF, 1.0)), dry);
}

// The tussock of rush at `at` (metres east and north), if it stands in one: in xy the way out from the
// tussock's middle, in z how far out, 0 at the middle and 1 at its edge, and in w its radius, 0 outside one.
// One may stand in each cell of a lattice of `TUSSOCK_SPACING` metres, in loose groups (`TUSSOCK_GROUP`), of its own size, its middle anywhere in
// the cell's inner 80 % (in less, the eye found the rows). A tussock reaches less than half a cell, so the point's
// cell and the nearer one beside it each way are looked at, and the one the point is furthest inside of is it.
fn tussock_at(at: vec2<f32>) -> vec4<f32> {
    let home = floor(at / TUSSOCK_SPACING);
    let nearer = select(vec2<f32>(0.0), vec2<f32>(-1.0), at / TUSSOCK_SPACING - home < vec2<f32>(0.5));
    var best = vec4<f32>(0.0, 0.0, 1.0, 0.0);
    for (var beside = 0u; beside < 4u; beside++) {
        let cell = home + nearer + vec2<f32>(f32(beside & 1u), f32(beside >> 1u));
        let seed = plant_hash(bitcast<u32>(i32(cell.x)) + plant_hash(bitcast<u32>(i32(cell.y)) + 911u));
        let middle = (cell + 0.1 + 0.8 * vec2<f32>(unit(plant_hash(seed + 1u)), unit(plant_hash(seed + 2u)))) * TUSSOCK_SPACING;
        let grouped = smoothstep(0.35, 0.65, noise_and_slope(middle / TUSSOCK_GROUP + 41.0, 1797u).x);
        if (unit(seed) >= 0.25 + 0.6 * grouped) {
            continue;
        }
        let radius = 0.5 * TUSSOCK_WIDEST * (0.4 + 0.6 * unit(plant_hash(seed + 3u)));
        let out = at - middle;
        let distance = length(out);
        if (distance < radius * best.z) {
            best = vec4<f32>(out / max(distance, 0.0001), distance / radius, radius);
        }
    }
    return best;
}

// A bush of heather a shoot stands in, or a tussock of marram a blade does.
struct Bush {
    // the way out from its middle, and how far out, 0 at the middle and 1 at its edge
    out: vec2<f32>,
    far: f32,
    // its size, 0.55 to 1, and a number of its own, 0 to 1; size 0 is no bush
    size: f32,
    pick: f32,
}

// The bush at `at` (metres east and north), if one stands there: one may stand in each cell of a lattice
// `spacing` metres across, in `share` of them, `widest` across at most, `salt` making the lattice apart from
// another plant's. Bushes overlap, so the cell the point is in and its eight neighbours are looked at, and the one
// the point is furthest inside of is it. Only in a drift: `in_drift` is how far in one the point is, 0 to 1, and a
// drift thins out over its edge into single bushes.
fn bush_at(at: vec2<f32>, in_drift: f32, spacing: f32, share: f32, widest: f32, salt: u32) -> Bush {
    var best = Bush(vec2<f32>(0.0), 2.0, 0.0, 0.0);
    if (in_drift <= 0.0) {
        return best;
    }
    let kept = share * in_drift;
    let home = floor(at / spacing);
    // a bush that reaches no further than half a cell is in the point's cell or the nearer one beside it each way
    let nearer = vec2<i32>(select(vec2<f32>(0.0), vec2<f32>(-1.0), at / spacing - home < vec2<f32>(0.5)));
    let narrow = widest <= spacing;
    let first = select(vec2<i32>(-1), nearer, narrow);
    let last = select(vec2<i32>(1), nearer + 1, narrow);
    for (var east = first.x; east <= last.x; east++) {
        for (var south = first.y; south <= last.y; south++) {
            let cell = home + vec2<f32>(f32(east), f32(south));
            let seed = plant_hash(bitcast<u32>(i32(cell.x)) + plant_hash(bitcast<u32>(i32(cell.y)) + salt));
            if (unit(seed) >= kept) {
                continue;
            }
            let middle = (cell + vec2<f32>(unit(plant_hash(seed + 1u)), unit(plant_hash(seed + 2u)))) * spacing;
            let size = 0.55 + 0.45 * unit(plant_hash(seed + 3u));
            let out = at - middle;
            let distance = length(out);
            let far = distance / (0.5 * widest * size);
            if (far < best.far) {
                best = Bush(out / max(distance, 0.0001), far, size, unit(plant_hash(seed + 4u)));
            }
        }
    }
    if (best.far >= 1.0) {
        best.size = 0.0;
    }
    return best;
}

// The share of a bush of heather's shoots in flower, from its own number: most bushes flower, from
// `FLOWERING_SHOOTS` of their shoots to all, and the rest hardly.
fn flowering(pick: f32) -> f32 {
    if (pick < FLOWERING_BUSHES) {
        return mix(FLOWERING_SHOOTS, 1.0, pick / FLOWERING_BUSHES);
    }
    return GREEN_BUSH_SHOOTS * (pick - FLOWERING_BUSHES) / (1.0 - FLOWERING_BUSHES);
}

// A flower of a crop field's margin: poppies and the white of chamomile and yarrow most, then cornflowers, corn
// marigold and phacelia.
fn margin_colour(pick: f32) -> vec3<f32> {
    if (pick < 0.3) {
        return POPPY_RED;
    } else if (pick < 0.58) {
        return CHAMOMILE_WHITE;
    } else if (pick < 0.78) {
        return CORNFLOWER_BLUE;
    } else if (pick < 0.9) {
        return MARIGOLD_YELLOW;
    }
    return PHACELIA_MAUVE;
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

// Which head a flower meadow's tuft at `world` holds, `UMBEL` to `SEED_HEAD` or 0 for none: a flower on the
// `share` of the places that have one (by `pick`), its kind by `which` among their shares, each more or less
// where its own noise is; a seed head on some of the rest.
fn meadow_head(world: vec2<f32>, share: f32, pick: f32, which: f32) -> u32 {
    let turned = vec2<f32>(0.8 * world.x - 0.6 * world.y, 0.6 * world.x + 0.8 * world.y) / MEADOW_DRIFT;
    let umbels = MEADOW_UMBELS * (0.2 + 1.6 * noise_and_slope(turned, 2011u).x);
    let buttercups = MEADOW_BUTTERCUPS * (0.2 + 1.6 * noise_and_slope(turned + 7.3, 2027u).x);
    let clover = MEADOW_CLOVER * (0.2 + 1.6 * noise_and_slope(turned + 13.1, 2029u).x);
    let lilac = (1.0 - MEADOW_UMBELS - MEADOW_BUTTERCUPS - MEADOW_CLOVER)
        * (0.2 + 1.6 * noise_and_slope(turned + 23.7, 2039u).x);
    if (pick >= share) {
        return select(0u, SEED_HEAD, pick < share + MEADOW_SEEDS);
    }
    let at = which * (umbels + buttercups + clover + lilac);
    if (at < umbels) {
        return UMBEL;
    } else if (at < umbels + buttercups) {
        return BUTTERCUP;
    } else if (at < umbels + buttercups + clover) {
        return CLOVER;
    }
    return LILAC;
}

// What a tuft is, worked out once for all its points (`make_tufts`) and read by each of them (`tuft_point`): with
// everything asked again at each of a strip's nine points, the plants were most of a frame.
struct Tuft {
    foot: vec3<f32>,
    // what it is (`SEEN` and the bits after it), and in the high half a tulip's leaf tip's height, as a share
    flags: u32,
    // how tall and how wide it is, in metres
    size: vec2<f32>,
    // how far its tip is from over its foot, as a share of its height (of a moss shoot, in metres)
    lean: vec2<f32>,
    // its colours, worked out as far as they are the same over the whole of it (`painted`): what is seen of the ground's
    // colour in its place, its own, its head's (`packed_colour`), and how it is painted (`PLAIN` and so on) with `LIT`
    // and, in the high half, the share that is seen of its own
    paint: vec4<u32>,
    // how far out a tulip's leaf tip is, in metres
    leaf: u32,
    // of a tulip, where in the beds it is, and which way across they lie with how tall they stand
    beds: vec2<u32>,
}

// The bits of a tuft's flags; one with none of them is not seen.
const SEEN: u32 = 1u;
const FAR: u32 = 2u;
const IS_REED: u32 = 4u;
const IS_RUSH: u32 = 8u;
const IS_HEATHER: u32 = 16u;
const IS_MARRAM: u32 = 32u;
const IS_SPIKE: u32 = 64u;
const IS_WHEAT: u32 = 128u;
const IS_STUBBLE: u32 = 256u;
const IS_FLOWER: u32 = 512u;
const IS_TULIP: u32 = 1024u;
const IS_PASTURE: u32 = 2048u;
const MOSS_SHOOT: u32 = 4096u;
// A blade of a short sward (a pasture's, a salt meadow's) is one solid strip some 3.5 cm wide, which where it is no
// taller than this many of its widths is seen near as a squat cone. Such a blade is marked, and where it is seen this
// many pixels wide or more its strip draws three fine blades from one foot instead (`CLUMP_FOOT` of a width half
// across the foot). In the bits a tulip's leaf uses, which a sward has not. By eye.
const CLUMP: u32 = 65536u;
const CLUMP_SQUAT: f32 = 4.0;
const CLUMP_PIXELS: f32 = 4.0;
const CLUMP_FOOT: f32 = 0.55;
// a meadow's head (`UMBEL` and so on) in the three bits from here
const MEADOW_HEAD: u32 = 13u;

// What a head is of a blade that is shaded evenly from its foot to its tip.
const EVEN_BLADE: f32 = 0.25;
// And of a dike's blade, shaded the same, whose colour from afar is its own head's and not the drawing's, which has
// stripes and contour lines on a dike.
const DIKE_BLADE: f32 = 0.125;

// How a tuft is painted from its foot to its tip (`tuft_colour`): a darker foot and a lighter tip; so with a flower's
// head on it; with an old reed's plume or an ear, darker where it begins, lit as the stem; with heather's flowers up its
// spike; a tulip, whose flower is its bed's colour, in its bed's shade; a blade shaded evenly, over into its tip's
// colour; and a moss shoot.
const PLAIN: u32 = 0u;
const HEADED: u32 = 1u;
const PLUMED: u32 = 2u;
const SPIKED: u32 = 3u;
const BEDDED: u32 = 4u;
const EVEN: u32 = 5u;
const MOSSY: u32 = 6u;

// Added to that where its mound faces the light.
const LIT: u32 = 256u;

// A colour in ten bits a channel, from 0 to 2: a white flower is lighter than 1 until the weather darkens it.
fn packed_colour(colour: vec3<f32>) -> u32 {
    let steps = vec3<u32>(clamp(colour * 512.0 + 0.5, vec3<f32>(0.0), vec3<f32>(1023.0)));
    return steps.r | (steps.g << 10u) | (steps.b << 20u);
}

fn unpacked_colour(colour: u32) -> vec3<f32> {
    return vec3<f32>((vec3<u32>(colour) >> vec3<u32>(0u, 10u, 20u)) & vec3<u32>(1023u)) / 512.0;
}

// the light on its mound (`lit`: half Lambert, 0 facing away, 1 facing the light), in three hard tones
fn on_its_mound(colour: vec3<f32>, lit: f32) -> vec3<f32> {
    if (lit > GRASS_LIT_FROM) {
        return mix(colour, GRASS_WARM * view.sun.rgb, GRASS_LIGHT_MIX * view.sun.w);
    }
    return colour * select(vec3<f32>(1.0), GRASS_SHADE, lit < GRASS_SHADE_BELOW);
}

// A tuft's paint: `own` and `head` its colours (what the head is in w), `afar` what it goes to where it is too small to
// see, and `seen` the share of its own that is. All of a tuft is one size on the screen and stands on one spot, so this
// is asked once for it and not at each of its pixels (it was most of what a field of tufts cost).
fn painted(own: vec3<f32>, head: vec4<f32>, lit: f32, afar: vec3<f32>, seen: f32) -> vec4<u32> {
    let ground = afar * (1.0 - seen);
    let share = u32(seen * 65535.0) << 16u;
    let dike = abs(head.w - DIKE_BLADE) < 0.05;
    if (dike || abs(head.w - EVEN_BLADE) < 0.05) {
        let light = seen * mix(0.86, 1.06, smoothstep(0.6, 0.95, lit));
        return vec4<u32>(packed_colour(ground), packed_colour(own * light),
            packed_colour(select(head.rgb, own, dike) * light), share | EVEN);
    }
    let kind = select(u32(head.w + 0.5), PLAIN, head.w > 4.5);
    // a plume and heather's flowers are lit as the stem is
    let tip = select(head.rgb, on_its_mound(head.rgb, lit), kind == PLUMED || kind == SPIKED);
    return vec4<u32>(packed_colour(ground), packed_colour(ground + seen * on_its_mound(own, lit)),
        packed_colour(ground + seen * tip), share | kind | select(0u, LIT, lit > GRASS_LIT_FROM));
}

// The tufts one workgroup makes: from tuft `first` of the chunk, into the tufts of the frame from `into`, so many, and
// whether each is a far one.
struct Job {
    first: u32,
    into: u32,
    count: u32,
    far: u32,
    // which of its tufts are seen, a bit each (`make_tufts`), and where in the list the first of them is (`add_up`)
    seen: vec2<u32>,
    listed: u32,
}

@group(3) @binding(0) var<storage, read_write> jobs: array<Job>;
@group(3) @binding(1) var<storage, read_write> made_tufts: array<Tuft>;

var<workgroup> seen_here: array<atomic<u32>, 2>;

@compute @workgroup_size(TUFTS_IN_A_JOB)
fn make_tufts(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) index: u32) {
    let job = jobs[group.x];
    if (index < job.count) {
        let made = made_tuft(job.first + index, job.far != 0u);
        if ((made.flags & SEEN) != 0u && on_the_screen(made)) {
            made_tufts[job.into + index] = made;
            atomicOr(&seen_here[index / 32u], 1u << (index % 32u));
        }
    }
    workgroupBarrier();
    if (index == 0u) {
        jobs[group.x].seen = vec2<u32>(atomicLoad(&seen_here[0]), atomicLoad(&seen_here[1]));
    }
}

// Whether any of a tuft can be on the screen: a ball round its foot, as far as any of its points goes (`tuft_point`: up
// to 1.15 of its height, bent by its lean, and an umbel's head 2.6 widths to a side), is not wholly past one side.
fn on_the_screen(tuft: Tuft) -> bool {
    let bent = length(tuft.lean);
    let reach = tuft.size.x * (1.2 + 1.4 * bent) + bent + 3.0 * tuft.size.y + length(unpack2x16float(tuft.leaf));
    let clip = project(tuft.foot);
    let depth = view.row_depth.xyz;
    let wide = reach * vec2<f32>(length(view.row_x.xyz + depth), length(view.row_x.xyz - depth));
    let tall = reach * vec2<f32>(length(view.row_y.xyz + depth), length(view.row_y.xyz - depth));
    return clip.w + clip.x > -wide.x && clip.w - clip.x > -wide.y
        && clip.w + clip.y > -tall.x && clip.w - clip.y > -tall.y;
}

// The tufts that are seen are listed, in the order they were asked for, and only those are drawn: an unseen one drawn
// as nothing still ran its nine points, and they were half to three quarters of those asked.

// `Run` in `tufts_gpu.rs`: the jobs one draw is of, and where its part of the list begins
struct Run {
    first_job: u32,
    jobs: u32,
    listed: u32,
    far: u32,
}

@group(3) @binding(2) var<storage, read> runs: array<Run>;
@group(3) @binding(3) var<storage, read_write> list: array<u32>;
// a run's points, instances, first point and first instance
@group(3) @binding(4) var<storage, read_write> run_draws: array<vec4<u32>>;

const ADDERS: u32 = 64u;
var<workgroup> sums: array<u32, ADDERS>;

fn seen_of(job: u32) -> u32 {
    let seen = countOneBits(jobs[job].seen);
    return seen.x + seen.y;
}

// Where each job's tufts are in the list, and how many a run draws: each of the group adds up its share of the run's
// jobs, and then knows from the shares before its own where they begin.
@compute @workgroup_size(ADDERS)
fn add_up(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) index: u32) {
    let run = runs[group.x];
    let share = (run.jobs + ADDERS - 1u) / ADDERS;
    let first = run.first_job + min(index * share, run.jobs);
    let end = run.first_job + min((index + 1u) * share, run.jobs);
    var sum = 0u;
    for (var job = first; job < end; job++) {
        sum += seen_of(job);
    }
    sums[index] = sum;
    workgroupBarrier();
    var before = 0u;
    for (var earlier = 0u; earlier < index; earlier++) {
        before += sums[earlier];
    }
    for (var job = first; job < end; job++) {
        jobs[job].listed = run.listed + before;
        before += seen_of(job);
    }
    if (index == ADDERS - 1u) {
        run_draws[group.x] = select(
            vec4<u32>(TUFT_VERTICES, before, 0u, 0u),
            vec4<u32>(TRIANGLE_VERTICES * before, 1u, 0u, 0u),
            run.far != 0u,
        );
    }
}

@compute @workgroup_size(TUFTS_IN_A_JOB)
fn list_tufts(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) index: u32) {
    let job = jobs[group.y * JOBS_IN_A_ROW + group.x];
    let bit = 1u << (index % 32u);
    if (index < job.count && (job.seen[index / 32u] & bit) != 0u) {
        let earlier = countOneBits(job.seen & select(vec2<u32>(bit - 1u, 0u), vec2<u32>(0xffffffffu, bit - 1u), index >= 32u));
        list[job.listed + earlier.x + earlier.y] = job.into + index;
    }
}

// Whether a tuft's `form` is `wanted`, which it is not in a chunk that grows none (`has`).
fn is_a(form: u32, wanted: u32) -> bool {
    return has(1u << wanted) && form == wanted;
}

// How far the wind lays a tuft of `form` at `foot` over now, downwind, as a share of its height; `own` 0 to 1 is
// its own place in the swing.
fn wind_lean(foot: vec2<f32>, form: u32, height: f32, own: f32, wheat: bool, stubble: bool) -> f32 {
    let speed = wind_at(foot);
    if (wheat) {
        let wave = wave_at(foot, WHEAT_HEIGHT, WHEAT_SWING, (own - 0.5) * OWN_PHASE);
        // a cut stem, short and stiff, hardly moves
        return wheat_bend(speed, wave) * select(1.0, 0.08, stubble);
    }
    // how much of grass's lean it takes, and how often it swings
    var takes = 1.0;
    var rate = 1.6;
    if (is_a(form, WILDFLOWER)) {
        takes = 1.2;
        rate = 1.3;
    } else if (is_a(form, REED)) {
        takes = 0.9;
        rate = 1.0;
    } else if (is_a(form, TULIP)) {
        takes = 0.25;
        rate = 2.8;
    } else if (is_a(form, HEATHER)) {
        takes = 0.15;
        rate = 3.0;
    } else if (is_a(form, MARRAM)) {
        takes = 0.45;
        rate = 1.8;
    } else if (is_a(form, RUSHY) || is_a(form, CLIFF_TURF)) {
        takes = 0.4;
        rate = 2.2;
    }
    let wave = wave_at(foot, max(height, 0.2), rate, (own - 0.5) * 2.0 * OWN_PHASE);
    return takes * MOST_WIND_LEAN * min(speed / WIND_FOR_FULL_LEAN, 1.0) * (0.75 + GRASS_WAVE * wave);
}

// tuft `tuft` of the chunk, `far` if it is to be one triangle
fn made_tuft(tuft: u32, far: bool) -> Tuft {
    // not seen until it is known to be
    var made = Tuft();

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
    let nearest = textureLoad(plant_field, vec2<i32>(metres + 0.5), 0);
    // its kind's number, with `THINNED_OVER_POOLS` added in a reed marsh
    let code = i32(nearest.w + 0.5);
    let thinned_over_pools = code >= THINNED_OVER_POOLS;
    let row = code % THINNED_OVER_POOLS - 1;
    // (the fraction of the row's number is which way a crop's drill rows run, `plants::ROWS_WAY_STEPS`)
    let rows_way = round((nearest.w - floor(nearest.w + 0.5)) * ROWS_WAY_STEPS);
    if (grown.y <= 0.01 || row < 0) {
        return made;
    }
    // the ground is the mesh's two triangles of the cell (`terrain.rs`), so a foot is on it
    var ground = north_west.x + (north_east.x - north_west.x) * within.x + (south_east.x - north_east.x) * within.y;
    if (within.y >= within.x) {
        ground = north_west.x + (south_west.x - north_west.x) * within.y + (south_east.x - south_west.x) * within.x;
    }
    var foot = vec3<f32>(plant_chunk.corner.x + metres.x, plant_chunk.corner.y - metres.y, ground);
    // metres up per metre east and per metre north (the field's rows go south), from the cell's four heights
    let up_east = mix(north_east.x - north_west.x, south_east.x - south_west.x, within.y);
    let up_north = -mix(south_west.x - north_west.x, south_east.x - north_east.x, within.x);

    // its patch's numbers
    let patch_cell = vec2<i32>(floor(foot.xy / PATCH));
    let patch_seed = plant_hash(bitcast<u32>(patch_cell.x) + plant_hash(bitcast<u32>(patch_cell.y) + 77u));
    let patch_turn = unit(patch_seed) * 6.2831853;

    // how much of the chunk's tufts the scale here keeps, and whether this is one of them and a thing
    let depth = max(dot(foot - view.position.xyz, view.row_depth.xyz), 0.01);
    let scale = view.plants.x / depth;
    let kept = min(1.0, scale * view.plants.y);
    // one too many for this scale: before any of what it would be is worked out
    if (f32(number) >= kept * f32(TUFTS_IN_A_BLOCK)) {
        return made;
    }
    // indexed once, not copied into a `var` and indexed again and again: with eleven rows that copy came out wrong on
    // Metal for the far tufts only (a heath's far shoots got a meadow's flowers, 2026-12-16), while ten were right
    let form = ROW_FORMS[row];
    let reed = is_a(form, REED);
    // a carr's sedge uses only the first of its places (`plants::SEDGE_SLOTS`), which are spread evenly too
    if (is_a(form, SEDGE) && f32(number) >= SEDGE_SLOTS * kept * f32(TUFTS_IN_A_BLOCK)) {
        return made;
    }
    var tussock = vec4<f32>(0.0);
    if (is_a(form, RUSHY)) {
        tussock = tussock_at(foot.xy);
    }
    let rush = tussock.w > 0.0;
    let heath = is_a(form, HEATHER);
    let dune = is_a(form, MARRAM);
    let wheat = is_a(form, WHEAT);
    let bog = is_a(form, BOG);
    let tulip = is_a(form, TULIP);
    let salt_meadow = is_a(form, SALT_MEADOW);
    // chalk downland is drawn by the pasture's way, with its own patches, colours and heights
    let downland = is_a(form, DOWNLAND);
    let dike = is_a(form, DIKE);
    let pasture = is_a(form, PASTURE) || downland || dike;
    let cliff = is_a(form, CLIFF_TURF);
    let hay = is_a(form, HAY);
    let sedge = is_a(form, SEDGE);
    // a dike's smoothed slope, east and north, and how much of a slope that is
    var dike_gradient = vec2<f32>(0.0);
    var steep = 0.0;
    if (dike) {
        let at = vec2<i32>(metres + 0.5);
        let low = max(at - DIKE_SLOPE_REACH, vec2<i32>(0));
        let high = min(at + DIKE_SLOPE_REACH, vec2<i32>(i32(CHUNK_SIDE)));
        let east = textureLoad(plant_field, vec2<i32>(high.x, at.y), 0).x - textureLoad(plant_field, vec2<i32>(low.x, at.y), 0).x;
        let south = textureLoad(plant_field, vec2<i32>(at.x, high.y), 0).x - textureLoad(plant_field, vec2<i32>(at.x, low.y), 0).x;
        dike_gradient = vec2<f32>(east, -south) / vec2<f32>(max(high - low, vec2<i32>(1)));
        steep = dike_steep(foot.xy, dike_gradient);
    }
    let wild = is_a(form, WILDFLOWER);
    let stubble = wheat && grown.y < STUBBLE_BELOW;
    let long = bed_lie(rows_way, ROW_DIRECTIONS);
    if (wheat) {
        // a drill sows its wheat in rows: the stem stands on the nearest, a little to either side
        let across_way = vec2<f32>(-long.y, long.x);
        let across = dot(foot.xy, across_way);
        let drilled = (floor(across / DRILL_ROWS) + 0.5 + (unit(plant_hash(sixth)) - 0.5) * ROW_WANDER) * DRILL_ROWS;
        let shift = across_way * (drilled - across);
        foot = foot + vec3<f32>(shift, up_east * shift.x + up_north * shift.y);
    }
    if (rush) {
        // drawn in to the tussock's middle, on the ground as it slopes here
        let shift = -tussock.xy * tussock.z * tussock.w * (1.0 - 1.0 / RUSH_GATHER);
        foot = foot + vec3<f32>(shift, up_east * shift.x + up_north * shift.y);
    }
    var bush = Bush(vec2<f32>(0.0), 2.0, 0.0, 0.0);
    if (heath) {
        bush = bush_at(foot.xy, grown.z, BUSH_SPACING, BUSH_SHARE, BUSH_WIDEST, 1193u);
    }
    // behind the foredune, short grey grass in a sand's row (lower than marram)
    let grey_dune = dune && grown.y < GREY_DUNE_BELOW;
    if (dune && !grey_dune) {
        bush = bush_at(foot.xy, grown.z, TUFT_SPACING, TUFT_SHARE, TUFT_WIDEST * TUFT_GATHER, 1301u);
        if (bush.size > 0.0) {
            // drawn in to the tussock, keeping its share of the way out, on the ground as it slopes here
            let shift = -bush.out * bush.far * 0.5 * TUFT_WIDEST * bush.size * (TUFT_GATHER - 1.0);
            foot = foot + vec3<f32>(shift, up_east * shift.x + up_north * shift.y);
        }
    }
    // the short grass of the sand: where no tussock of marram stands, thinning out with its drift's cover
    let sward = dune && (grey_dune || bush.size <= 0.0);
    if (sward) {
        let cover = grown.z * select(SWARD_UNDER_MARRAM, 1.0, grey_dune);
        if (noise_and_slope(foot.xy / GREY_DUNE_PATCH + 13.0, 1409u).x > GREY_DUNE_BARE_FROM) {
            return made;
        }
        // the tufts thin out with the cover, each whole
        bush = bush_at(foot.xy, cover, SWARD_SPACING, SWARD_SHARE, SWARD_WIDEST * TUFT_GATHER, 1303u);
        if (bush.size > 0.0) {
            let shift = -bush.out * bush.far * 0.5 * SWARD_WIDEST * bush.size * (TUFT_GATHER - 1.0);
            foot = foot + vec3<f32>(shift, up_east * shift.x + up_north * shift.y);
        } else {
            return made;
        }
    }
    var group = 0.0;
    if (bog) {
        // the tussocks grow in groups: thick where a slow noise is high, none where it is low
        group = smoothstep(BOG_GROUP_FROM, BOG_GROUP_FROM + 0.15, noise_and_slope(foot.xy / BOG_GROUP + 23.0, 1513u).x);
        bush = bush_at(foot.xy, group, BOG_SPACING, BOG_SHARE, BOG_WIDEST * TUFT_GATHER, 1511u);
        if (bush.size > 0.0) {
            let shift = -bush.out * bush.far * 0.5 * BOG_WIDEST * bush.size * (TUFT_GATHER - 1.0);
            foot = foot + vec3<f32>(shift, up_east * shift.x + up_north * shift.y);
        }
    }
    if (tulip) {
        // a clump: every tuft's place within its reach is a flower of it, drawn in towards its middle
        bush = bush_at(foot.xy, 1.0, TULIP_SPACING, TULIP_PLANTS, TULIP_GATHER, 1607u);
        if (bush.size > 0.0) {
            let shift = -bush.out * bush.far * 0.5 * TULIP_GATHER * bush.size * TULIP_DRAWN_IN;
            foot = foot + vec3<f32>(shift, up_east * shift.x + up_north * shift.y);
        }
    }
    if (reed) {
        bush = bush_at(foot.xy, 1.0, REED_SPACING, 1.0, REED_WIDEST * REED_GATHER, 1801u);
        if (bush.size <= 0.0) {
            return made;
        }
        // in a reed marsh a sheaf whose middle is in a pool is left out, but for some that stand in the water
        let middle = foot.xy - bush.out * bush.far * 0.5 * REED_WIDEST * REED_GATHER * bush.size;
        if (thinned_over_pools && bush.pick > MARSH_POOL_SHEAVES && marsh_wet(middle, ground).x > MARSH_POOL_FROM) {
            return made;
        }
        let shift = -bush.out * bush.far * 0.5 * REED_WIDEST * bush.size * (REED_GATHER - 1.0);
        foot = foot + vec3<f32>(shift, up_east * shift.x + up_north * shift.y);
    }
    // an orchard's grass is a pasture's, but for its tones, its flowers and the ground worn under its trees
    let orchard = pasture && row == i32(ORCHARD_ROW);
    var under = 0.0;
    let damp = is_a(form, RUSHY) && !rush;
    if (damp) {
        bush = bush_at(foot.xy, 1.0, DAMP_SPACING, DAMP_TUFTS, DAMP_WIDEST * DAMP_GATHER, 1801u + 2u);
        if (bush.size > 0.0) {
            let shift = -bush.out * bush.far * 0.5 * DAMP_WIDEST * bush.size * (DAMP_GATHER - 1.0);
            foot = foot + vec3<f32>(shift, up_east * shift.x + up_north * shift.y);
        }
    }
    var place_in_pasture = PasturePlace(0.0, 0.0, vec2<f32>(0.0));
    if (pasture) {
        let world = foot.xy;
        if (orchard) {
            under = orchard_under(world, orchard_away(grown.z));
            place_in_pasture = orchard_place(world);
        } else if (downland) {
            place_in_pasture = downland_place(world);
        } else {
            place_in_pasture = pasture_place(world);
        }
        bush = bush_at(world, mix(PASTURE_TUFTS, PASTURE_TUFTS_LUSH, place_in_pasture.lush) * (1.0 - under)
                * (1.0 - DIKE_FEWER_TUFTS * steep), PASTURE_SPACING, 1.0,
            PASTURE_WIDEST * PASTURE_GATHER, 1753u);
        if (bush.size > 0.0) {
            let shift = -bush.out * bush.far * 0.5 * PASTURE_WIDEST * bush.size * (PASTURE_GATHER - 1.0);
            foot = foot + vec3<f32>(shift, up_east * shift.x + up_north * shift.y);
        } else if (downland && place_in_pasture.drift.x == 0.0 && unit(second) >= DOWNLAND_SWARD_SHARE) {
            // a grazed sward of a few centimetres is the ground's colour; only its tufts and flowers cost a blade
            return made;
        } else if (unit(second) < max(place_in_pasture.worn * (1.0 - PASTURE_WORN_GRASS), under * ORCHARD_UNDER_THINNED)) {
            return made;
        }
    }
    var place_on_cliff = CliffPlace(0.0, 0.0, 0.0, 0.0, 0.0);
    var gorse = vec4<f32>(0.0, 0.0, 9.0, 0.0);
    if (cliff) {
        gorse = cliff_gorse(foot.xy);
        // nothing here is taller than the turf's cushions but gorse: where those are too small to see, no more is asked
        if (gorse.z >= GORSE_GATHER && CLIFF_TALLEST * scale < view.plants.z) {
            return made;
        }
        if (slate_crag(foot.xy, length(vec2<f32>(up_east, up_north))) > 0.5) {
            return made;
        }
        if (gorse.z < GORSE_GATHER) {
            // drawn in to the bush, on the ground as it slopes there
            let radius = mix(GORSE_LEAST, GORSE_MOST, 0.5);
            let shift = -gorse.xy * gorse.z * radius * (1.0 - 1.0 / GORSE_GATHER);
            foot = foot + vec3<f32>(shift, up_east * shift.x + up_north * shift.y);
            gorse.z = gorse.z / GORSE_GATHER;
        }
        place_on_cliff = cliff_place(foot.xy);
        let cushioned = max(place_on_cliff.thrift, place_on_cliff.campion) > 0.15;
        bush = bush_at(foot.xy, 1.0, CUSHION_SPACING, select(CUSHION_SHARE, 1.0, cushioned),
            CUSHION_WIDEST * CUSHION_GATHER, 1953u);
        if (bush.size > 0.0 && gorse.z >= 1.0) {
            let shift = -bush.out * bush.far * 0.5 * CUSHION_WIDEST * bush.size * (CUSHION_GATHER - 1.0);
            foot = foot + vec3<f32>(shift, up_east * shift.x + up_north * shift.y);
        }
    }
    let cushion = cliff && bush.size > 0.0 && gorse.z >= 1.0;
    let in_gorse = cliff && gorse.z < 1.0;
    // the drift that is most here, and which: 0 thrift, 1 sea campion, 2 heather
    let drift = max(place_on_cliff.thrift, max(place_on_cliff.campion, place_on_cliff.heather));
    let drifted = select(select(2.0, 1.0, place_on_cliff.campion >= place_on_cliff.heather), 0.0,
        place_on_cliff.thrift >= max(place_on_cliff.campion, place_on_cliff.heather));
    // in a windrow, or else on the stubble: a clump of new grass, or a sparse stem
    var windrow = vec2<f32>(0.0);
    var in_windrow = false;
    if (hay) {
        windrow = hay_windrow(foot.xy);
        in_windrow = abs(windrow.x) < 0.5 * HAY_WIDTH;
        if (!in_windrow) {
            bush = bush_at(foot.xy, 1.0, HAY_CLUMP_SPACING, HAY_CLUMP_SHARE, HAY_CLUMP_WIDE, 1823u);
            if (bush.size <= 0.0 && unit(second) >= HAY_STUBBLE_SHARE) {
                return made;
            }
        }
    }
    if (sedge) {
        // a tussock stands whole where its middle is on a hummock, and the grass only where its own place is
        bush = bush_at(foot.xy, 1.0, SEDGE_SPACING, SEDGE_SHARE, SEDGE_WIDEST * SEDGE_GATHER, 2131u);
        var stands = foot.xy;
        if (bush.size > 0.0) {
            stands = foot.xy - bush.out * bush.far * 0.5 * SEDGE_WIDEST * SEDGE_GATHER * bush.size;
        }
        if (bush.size <= 0.0 && unit(second) >= SEDGE_GRASS_SHARE) {
            return made;
        }
        if (carr_level(stands, grown.z) < 0.04) {
            return made;
        }
        if (bush.size > 0.0) {
            let shift = -bush.out * bush.far * 0.5 * SEDGE_WIDEST * bush.size * (SEDGE_GATHER - 1.0);
            foot = foot + vec3<f32>(shift, up_east * shift.x + up_north * shift.y);
        }
    }
    let tussocked = sedge && bush.size > 0.0;
    let fern = tussocked && bush.pick < FERNS;
    let heather = heath && bush.size > 0.0;
    // a stem of cotton grass with its white head: in a tussock that holds them up, or alone in a hollow
    let cotton = bog
        && select(unit(second) < COTTON_SCATTER * min(2.0 * group, 1.0),
                  fract(bush.pick * 5.17) < COTTON_TUSSOCKS && unit(first) < COTTON_STEMS,
                  bush.size > 0.0);
    // marram's blades, and a bog tussock's, which arch out as they do
    let marram = (dune || bog) && bush.size > 0.0 && !cotton;
    // At close range short sphagnum shoots fill gaps between the larger plants.
    if (bog && !marram && !cotton) {
        let visible = smoothstep(25.0, 60.0, scale);
        if (far || visible == 0.0) {
            return made;
        }
        let mat = bog_mat(foot.xy);
        let cover = mix(0.10, 0.97, mat);
        if (unit(first) >= cover * visible) {
            return made;
        }
        let height = mix(0.022, 0.055, unit(second)) * mix(0.80, 1.0, mat);
        let width = mix(0.029, 0.060, unit(third));
        let lean_angle = 6.2831853 * unit(fourth);
        made.foot = foot;
        made.flags = SEEN | MOSS_SHOOT;
        made.size = vec2<f32>(height, width);
        made.lean = vec2<f32>(cos(lean_angle), sin(lean_angle)) * height * 0.27;
        made.paint.y = packed_colour(mix(MOSS_SHOOT_SHADE, MOSS_SHOOT_LIGHT, mix(mat, unit(fifth), 0.45)));
        made.paint.w = MOSSY;
        return made;
    }
    // a flowering stem of marram (the share of tussocks with spikes keyed to its own number, apart from its dead blades')
    let spike = marram && dune && !sward && fract(bush.pick * 7.31) < SPIKED_TUSSOCKS && unit(first) < SPIKE_STEMS;
    // between the drifts the hair-grass, thin where it wears
    if (heath && !heather
        && unit(second) >= select(HEATH_GRASS_SHARE, HEATH_GRASS_THIN, noise_and_slope(foot.xy / BARE_PATCH + 7.0, 1201u).x > BARE_FROM)) {
        return made;
    }
    // a tramline's wheel tracks are bare: how far off a track, from how far the tramline's middle is
    // the distance is signed, so it runs straight through the tramline's middle; between two samples on either
    // side of the turn between two lines it goes from far one way to far the other and is no distance
    let spread = max(max(north_west.z, north_east.z), max(south_west.z, south_east.z))
        - min(min(north_west.z, north_east.z), min(south_west.z, south_east.z));
    let off_the_track = select(TRAMLINE_TOLD, abs(abs(grown.z) - 0.5 * TRAMLINE_TRACKS) - 0.5 * TRACK_WIDTH, spread < 3.0);
    if (wheat && off_the_track < 0.0) {
        return made;
    }
    if (stubble && unit(second) >= STUBBLE_SHARE) {
        return made;
    }
    // no plant here, or it stands on the path between two beds
    // (which way across its field's beds lie is told in the tulips' share of flowers, the nearest sample's)
    let beds = bed_across(foot.xy, bed_lie(nearest.z, BED_DIRECTIONS), BED_WIDTH);
    if (tulip && (bush.size <= 0.0 || abs(beds - round(beds)) * BED_WIDTH < 0.5 * BED_PATH)) {
        return made;
    }
    let in_flower = heather && unit(first) < flowering(bush.pick);
    // (a heath's share of flowers is how far in a drift of heather it is, not meadow flowers)
    // (an orchard's is how close a trunk is, and under one there are few flowers)
    let in_bloom = select(grown.z, (select(PASTURE_STRAY_FLOWERS, ORCHARD_STRAY_FLOWERS, orchard)
        + select(PASTURE_IN_FLOWER, PASTURE_LILAC_IN_FLOWER, place_in_pasture.drift.y > 1.5) * place_in_pasture.drift.x)
        * (1.0 - under * ORCHARD_UNDER_THINNED), pasture);
    let cliff_bloom = cliff && unit(first) < select(CLIFF_IN_FLOWER * drift, GORSE_BLOOM, in_gorse);
    // a poppy among the wheat (its share of flowers is its tramline's distance, not flowers): single ones, thicker
    // where a slow noise is high
    let poppy = wheat && !stubble && unit(plant_hash(sixth + 1u))
        < CROP_POPPIES * 2.0 * smoothstep(0.35, 0.75, noise_and_slope(foot.xy / CROP_POPPY_PATCH + 31.0, 1907u).x);
    let rush_head = rush && unit(first) < RUSH_HEADS;
    let rush_foot = rush && !rush_head && unit(fifth) < RUSH_FOOT_SHARE;
    var meadow = 0u;
    if (wild) {
        meadow = meadow_head(foot.xy, grown.z, unit(first), unit(fourth));
    }
    let flower = (unit(first) < in_bloom && !rush && !heath && !dune && !bog && !sedge && !wheat && !wild) || meadow != 0u || poppy || cotton || cliff_bloom || rush_head;
    // a blade of a pasture's tuft
    let pasture_tuft = pasture && bush.size > 0.0 && !flower;
    // which of a pasture's flowers: its drift's, or any where it stands alone
    let bloom = select(floor(unit(fourth) * select(3.0, 2.0, orchard)), place_in_pasture.drift.y, place_in_pasture.drift.x > 0.0);
    let band = band_at(foot.xy);
    var height = grown.y * (0.85 + 0.3 * unit(second)) * mix(BAND_LOW, BAND_HIGH, band);
    let damp_tuft = damp && bush.size > 0.0 && !flower;
    if (damp) {
        // grazed short, the tufts in it a little over it
        height = grown.y * mix(0.8, DAMP_SWARD_TALLEST, unit(second));
        if (damp_tuft) {
            height = DAMP_TUFT_HEIGHT * (0.75 + 0.25 * unit(second)) * (0.55 + 0.45 * bush.size) * (0.6 + 0.4 * sqrt(1.0 - bush.far * bush.far));
        }
    }
    if (heath) {
        if (heather) {
            // the middle shoots stand tallest, the outer ones arch out lower; a bigger bush is taller
            height = grown.y * (0.8 + 0.4 * unit(second)) * (0.6 + 0.4 * bush.size) * (0.55 + 0.45 * sqrt(1.0 - bush.far * bush.far));
        } else {
            height = HEATH_GRASS_HEIGHT * (0.7 + 0.6 * unit(second));
        }
    }
    if (marram) {
        // the middle blades stand tallest, the outer ones arch out lower; a bigger tussock is taller
        height = grown.y * (0.75 + 0.5 * unit(second)) * (0.6 + 0.4 * bush.size) * (0.6 + 0.4 * sqrt(1.0 - bush.far * bush.far));
        if (spike) {
            // a stiff stem standing over the leaves
            height = grown.y * SPIKE_TALLER * (0.85 + 0.3 * unit(second)) * (0.7 + 0.3 * bush.size);
        }
    }
    if (wheat) {
        // a field of wheat stands even
        height = grown.y * (0.92 + 0.16 * unit(second));
    }
    if (poppy) {
        height = height * CROP_POPPY_TALLER;
    }
    if (tulip) {
        // a bed of one kind of tulip stands nearly even; the plant's own height, the same for each of its tufts
        height = grown.y * (0.88 + 0.24 * bush.pick);
    }
    if (reed) {
        // a sheaf: its middle shoots stand tallest, a bigger one is taller
        height = grown.y * (0.9 + 0.4 * unit(second)) * (0.55 + 0.45 * bush.size) * (0.65 + 0.35 * sqrt(1.0 - bush.far * bush.far));
        if (flower) {
            height = height * OLD_REED_TALLER;
        }
    }
    if (salt_meadow && flower) {
        // sea lavender stands over the salt grass
        height = SEA_LAVENDER_HEIGHT * (0.75 + 0.5 * unit(second));
    }
    if (cotton) {
        height = COTTON_HEIGHT * (0.8 + 0.4 * unit(second));
    }
    if (pasture) {
        // lower where the pasture ends, as its grass is
        let whole = min(grown.y / select(PASTURE_HEIGHT, DOWNLAND_HEIGHT, downland), 1.0);
        if (flower && downland) {
            height = whole * select(DOWNLAND_FLOWER_HEIGHT, DOWNLAND_THYME_HEIGHT, bloom > 1.5) * (0.75 + 0.5 * unit(second));
        } else if (flower) {
            height = whole * select(select(PASTURE_FLOWER_HEIGHT, PASTURE_DAISY_HEIGHT, bloom > 0.5), PASTURE_LILAC_HEIGHT, bloom > 1.5) * (0.75 + 0.5 * unit(second));
        } else if (pasture_tuft) {
            height = whole * select(PASTURE_TUFT_HEIGHT, DOWNLAND_TUFT_HEIGHT, downland) * (0.75 + 0.25 * unit(second)) * (0.55 + 0.45 * bush.size)
                * (0.6 + 0.4 * sqrt(1.0 - bush.far * bush.far));
        } else {
            height = whole * select(PASTURE_HEIGHT, DOWNLAND_HEIGHT, downland) * mix(0.8, PASTURE_SWARD_TALLEST, unit(second) * unit(second));
        }
        if (orchard) {
            if (flower && bloom < 1.5) {
                height = whole * select(ORCHARD_BUTTERCUP_HEIGHT, ORCHARD_DAISY_HEIGHT, bloom > 0.5) * (0.75 + 0.5 * unit(second));
            }
            height = height * (1.0 - under * ORCHARD_UNDER_SHORTER);
        }
    }
    if (cliff) {
        if (in_gorse) {
            height = GORSE_HEIGHT * (0.65 + 0.35 * unit(second)) * (0.35 + 0.65 * sqrt(1.0 - gorse.z * gorse.z));
        } else if (cushion) {
            // a dome: tallest in the middle
            let dome = 0.45 + 0.55 * sqrt(1.0 - bush.far * bush.far);
            let kind_tall = select(select(select(LING_TALL, CAMPION_TALL, drifted > 0.5), THRIFT_TALL, drifted < 0.5),
                FESCUE_TALL, drift < 0.15);
            height = kind_tall * (0.75 + 0.5 * unit(second)) * dome;
        } else if (flower) {
            height = select(select(LING_TALL, CAMPION_TALL, drifted > 0.5), THRIFT_TALL, drifted < 0.5) * (0.7 + 0.6 * unit(second));
        } else {
            height = grown.y * mix(0.8, CLIFF_SWARD_TALLEST, unit(second) * unit(second));
        }
    }
    if (sedge) {
        if (tussocked) {
            height = grown.y * (0.75 + 0.4 * unit(second)) * (0.55 + 0.45 * bush.size)
                * (0.6 + 0.4 * sqrt(1.0 - bush.far * bush.far)) * select(1.0, FERN_HEIGHT, fern);
        } else {
            height = SEDGE_GRASS_HEIGHT * (0.7 + 0.6 * unit(second));
        }
    }
    if (wild && meadow != 0u) {
        let heights = array<f32, 5>(UMBEL_HEIGHT, BUTTERCUP_HEIGHT, CLOVER_HEIGHT, LILAC_HEIGHT, SEED_HEIGHT);
        // lower where the meadow ends, as its grass is
        height = heights[meadow - 1u] * min(grown.y / MEADOW_HEIGHT, 1.0) * (0.8 + 0.4 * unit(second));
    }
    if (rush) {
        // shorter towards the tussock's edge, as the stems there lean out
        height = RUSH_HEIGHT * (0.8 + 0.4 * unit(second)) * (1.0 - 0.25 * tussock.z) * (0.5 + tussock.w / TUSSOCK_WIDEST);
        if (rush_head) {
            height = height * 1.15;
        }
        if (rush_foot) {
            height = height * RUSH_FOOT_HEIGHT;
        }
    }
    if (hay) {
        // lower where the hay ends, as its grass is
        let whole = min(grown.y / HAY_STUBBLE_HEIGHT, 1.0);
        if (in_windrow) {
            // a heap, round across
            let out = 2.0 * windrow.x / HAY_WIDTH;
            height = whole * HAY_ROW_HEIGHT * (0.5 + 0.5 * unit(second)) * sqrt(max(1.0 - out * out, 0.2));
        } else if (bush.size > 0.0) {
            height = whole * HAY_CLUMP_HEIGHT * (0.7 + 0.6 * unit(second));
        } else {
            height = whole * HAY_STUBBLE_HEIGHT * (0.7 + 0.6 * unit(second));
        }
    }
    if (!flower) {
        height = height * (1.0 + DIKE_LONGER * steep) * select(1.0, DIKE_TUFT_HEIGHT, dike && pasture_tuft);
    }
    if (sward) {
        height = SWARD_HEIGHT * (0.7 + 0.6 * unit(second));
    }
    if (height * scale < view.plants.z) {
        return made;
    }
    let width = TUFT_WIDTH / kept * select(1.0, PASTURE_TUFT_WIDTH, pasture_tuft) * select(1.0, GORSE_WIDTH, in_gorse)
        * select(1.0, CLIFF_HEAD_WIDER, cliff && flower && !in_gorse)
        * select(1.0, HAY_BLADE_WIDTH, in_windrow) * select(1.0, HAY_CLUMP_BLADE, hay && !in_windrow && bush.size > 0.0)
        * select(1.0, select(SEDGE_WIDTH, FERN_WIDTH, fern), tussocked)
        * select(1.0, DAMP_BLADE_WIDTH, damp) * select(1.0, RUSH_FOOT_WIDTH, rush_foot)
        * (1.0 - select(DIKE_SLIMMER * steep, 0.0, flower))
        * select(1.0, MEADOW_BLADE_WIDTH, wild && !flower)
        * select(1.0, SWARD_WIDTH, sward);
    // which way its tip is from over its foot: its patch's way, its own, and then the wind's
    var lean = vec2<f32>(cos(patch_turn), sin(patch_turn)) * PATCH_LEAN * unit(plant_hash(patch_seed + 1u))
        + (vec2<f32>(unit(third), unit(fourth)) - 0.5) * 2.0 * OWN_LEAN;
    if (flower) {
        lean = lean * 0.5;
    } else if (wild) {
        // loose grass, each blade its own way
        lean = lean + (vec2<f32>(unit(fifth), unit(sixth)) - 0.5) * 2.0 * MEADOW_LOOSE;
    }
    if (reed) {
        // a stiff stem: its patch and its own lean much less
        lean = lean * REED_LEAN + bush.out * bush.far * REED_FAN;
        if (flower) {
            // an old plume nods over its own way, the stem bending most near its top
            let nod_turn = unit(plant_hash(fourth + 3u)) * 6.2831853;
            lean = lean + vec2<f32>(cos(nod_turn), sin(nod_turn)) * PLUME_NOD;
        }
    }
    if (tulip || wheat) {
        // stiff stems: their patch and their own lean much less
        lean = lean * REED_LEAN;
        if (stubble) {
            lean = lean * REED_LEAN;
        }
    }
    if (rush) {
        // a stiff stem fanning out from the tussock's middle, more the further out it stands
        lean = lean * REED_LEAN + tussock.xy * tussock.z * RUSH_FAN;
    }
    if (heather) {
        // stiff woody shoots fanning out from the bush's foot, the outer ones arching far out
        lean = lean * REED_LEAN + bush.out * mix(SHOOT_LEAN_MIDDLE, SHOOT_ARCH, bush.far);
    }
    if (marram) {
        // long blades arching out from the tussock's foot, the outer ones nearly to the sand
        lean = lean * BLADE_STIFF + bush.out * mix(BLADE_LEAN_MIDDLE, BLADE_ARCH, bush.far);
        if (spike) {
            // a stiff stem leans out little
            lean = lean * REED_LEAN + bush.out * BLADE_LEAN_MIDDLE * bush.far;
        }
    }
    if (cushion) {
        lean = lean * BLADE_STIFF + bush.out * mix(BLADE_LEAN_MIDDLE, BLADE_ARCH, bush.far);
    }
    if (in_gorse) {
        lean = lean * REED_LEAN + gorse.xy * mix(0.1, 0.7, gorse.z);
    }
    if (pasture_tuft || tussocked || damp_tuft) {
        lean = lean * BLADE_STIFF + bush.out * mix(BLADE_LEAN_MIDDLE, BLADE_ARCH, bush.far);
    }
    if (in_windrow) {
        // straw lying either way along its row, a little across it
        let way = normalize(vec2<f32>(1.0, windrow.y)) * select(-1.0, 1.0, unit(third) < 0.5);
        lean = way * HAY_LIE * (0.6 + 0.4 * unit(fourth)) + vec2<f32>(-way.y, way.x) * (unit(fifth) - 0.5) * 2.0 * HAY_ACROSS;
    } else if (hay && bush.size > 0.0) {
        lean = lean + bush.out * bush.far * 0.6;
    }
    if (dike && !flower) {
        // the sward hangs down the slope it grows on
        lean = lean - dike_gradient / max(length(dike_gradient), 0.0001) * steep * DIKE_LIE;
    }
    // the wind, after all the plant's own shape, which it adds to; straw lying on the ground does not move
    if (view.wind.x > 0.0 && !in_windrow) {
        lean = lean + view.wind.yz * wind_lean(foot.xy, form, height, unit(sixth), wheat, stubble);
    }
    // a crop field's margin has far more flowers than a meadow, and its own
    let margin = !wheat && grown.z > 0.75 * MARGIN_FLOWERS;
    var head = vec4<f32>(select(head_colour(unit(fourth)), margin_colour(unit(fourth)), margin), select(0.0, 1.0, flower));

    var tint = vec3<f32>(1.0);
    // what a standing wheat stem and the ground under it are multiplied by for the wind (`wheat_light`)
    var paler = vec3<f32>(1.0);
    // (a dike's grass has the pasture's colour, row 0)
    var colour = select(ROW_COLOURS[row], ROW_COLOURS[0], dike);
    if (reed) {
        // the year's shoots are green; last year's stems are the drawing's marsh, buff, under an old plume
        colour = select(REED_GREEN, colour, flower);
        let plume = mix(PLUME_PALE, PLUME_DARK, unit(plant_hash(fourth + 5u))) * (1.0 + (unit(plant_hash(fourth + 9u)) - 0.5) * 0.16);
        head = vec4<f32>(plume, select(EVEN_BLADE, 2.0, flower));
    }
    if (reed && !flower) {
        // its tip's colour (`EVEN_BLADE`)
        head = vec4<f32>(mix(colour, REED_STRAW, mix(REED_STRAW_LEAST, 1.0, unit(plant_hash(fourth + 13u)))), EVEN_BLADE);
    }
    if (is_a(form, GRASS) || is_a(form, RUSHY)) {
        tint = grass_tone(colour);
        colour = colour * tint;
    }
    let shade = (unit(third) - 0.5) * 2.0 * OWN_SHADE + (unit(plant_hash(patch_seed + 2u)) - 0.5) * 2.0 * OWN_SHADE;
    var own = colour * (1.0 + shade) * select(mix(BAND_SHORT_TONE, BAND_TALL_TONE, band), vec3<f32>(1.0), reed || pasture);
    if (hay) {
        // what a blade too small to see goes to is the ground the shader paints there, and not the drawing's fill
        tint = select(HAY_STUBBLE, HAY_STRAW, in_windrow) / colour;
        own = select(HAY_STUBBLE * HAY_STUBBLE_TONE, HAY_CLUMP_GREEN, bush.size > 0.0) * (1.0 + shade);
        if (in_windrow) {
            own = HAY_STRAW * (1.0 + 2.0 * shade);
        }
        head = vec4<f32>(own * HAY_PALE, EVEN_BLADE);
    }
    if (sedge) {
        // a blade too small to see goes to the hummock the ground's shader paints, and not to the drawing's fill
        tint = CARR_SEDGE / colour;
        own = select(CARR_SEDGE, select(SEDGE_GREEN, FERN_GREEN, fern), tussocked) * (1.0 + shade);
        head = vec4<f32>(select(own, SEDGE_TIP * (1.0 + shade), tussocked && !fern), EVEN_BLADE);
    }
    if (wild) {
        // a blade's own green, or straw; its tip goes over towards straw
        let dry = unit(plant_hash(fourth + 13u)) < MEADOW_STRAW_SHARE;
        let green = mix(MEADOW_DARK, MEADOW_LIGHT, unit(plant_hash(fourth + 11u)));
        let patches = meadow_patches(foot.xy, 1.0 / scale);
        own = select(green, MEADOW_STRAW, dry) * (1.0 + shade) * mix(BAND_SHORT_TONE, BAND_TALL_TONE, band) * patches;
        // what a tuft too small to see goes to: the meadow's mean, as its ground does
        tint = MEADOW_MEAN * patches / colour;
        head = vec4<f32>(mix(own, MEADOW_TIP, 0.6), EVEN_BLADE);
        if (meadow != 0u) {
            let colours = array<vec3<f32>, 5>(UMBEL_CREAM, BUTTERCUP_YELLOW, CLOVER_PINK, MEADOW_LILAC, SEED_STRAW);
            let widths = array<f32, 5>(UMBEL_WIDTH, BUTTERCUP_WIDTH, CLOVER_WIDTH, LILAC_WIDTH, SEED_WIDTH);
            // the head's colour fades into its stem's as the head goes under what the screen shows
            // (earlier than its width says: from far the cream dots were busier than the sketch's). Its width as it is
            // drawn: from far one tuft stands for many, its head as wide as theirs together
            let seen = detail_seen(MEADOW_HEAD_SEEN * widths[meadow - 1u] * width / TUFT_WIDTH, 1.0 / scale);
            let bright = colours[meadow - 1u] * (1.0 + shade);
            // lit as its stem (a lilac spike is coloured up its stem, as heather's is)
            head = vec4<f32>(mix(own, bright, seen), select(1.0, 3.0, meadow == LILAC && !far));
        }
    }
    if (rush) {
        own = RUSH_GREEN * (1.0 + shade);
        head = vec4<f32>(RUSH_TIP * (1.0 + 2.0 * shade), EVEN_BLADE);
        if (rush_head) {
            head = vec4<f32>(RUSH_HEAD, 1.0);
        }
        if (rush_foot) {
            own = RUSH_FOOT_GREEN * (1.0 + shade);
            head = vec4<f32>(RUSH_GREEN, EVEN_BLADE);
        }
    }
    if (damp) {
        // the ground's own patches, so blade and ground are one colour
        tint = damp_tint(foot.xy, 1.0 / scale);
        own = colour * tint * (1.0 + (unit(plant_hash(fourth + 11u)) - 0.5) * 2.0 * DAMP_BLADE_SHADE);
        if (damp_tuft) {
            own = own * DAMP_TUFT_TINT;
        }
        head = vec4<f32>(select(own * DAMP_TIP, head.rgb, flower), select(EVEN_BLADE, 1.0, flower));
        own = own * DAMP_FOOT;
    }
    if (heath) {
        own = HEATHER_GREEN;
        if (!heather) {
            own = heath_grass_colour(heath_bent(foot.xy), 1.0 / scale) * HEATH_GRASS_TONE;
        }
        own = own * (1.0 + shade);
    }
    if (sward) {
        own = GREY_DUNE_GREEN * (1.0 + shade);
    }
    if (wheat) {
        let streaks = crop_streaks(foot.xy, long, 1.0 / scale, stubble);
        own = WHEAT_STRAW * streaks * (1.0 + shade) * select(1.0, TRACK_SHADE, off_the_track < TRACK_SHADE_WIDTH);
        let ear = mix(EAR_PALE, EAR_DEEP, unit(plant_hash(fourth + 5u)));
        head = vec4<f32>(ear * streaks * select(1.0, TRACK_SHADE, off_the_track < TRACK_SHADE_WIDTH), 2.0);
        if (poppy) {
            head = vec4<f32>(POPPY_RED, 1.0);
        }
        if (stubble) {
            own = STUBBLE_STRAW * streaks * (1.0 + shade);
            head = vec4<f32>(own, 0.0);
        } else {
            // bent over in the wind it shows its paler side, as the ground under it does
            paler = wheat_light(foot.xy, 1.0 / scale);
            own = own * paler;
            if (!poppy) {
                head = vec4<f32>(head.rgb * paler, head.w);
            }
        }
    }
    if (tulip) {
        own = TULIP_GREEN * (1.0 + shade);
        // its flower is its bed's colour, this much lighter or darker
        let flower_shade = 1.0 + (fract(bush.pick * 7.31) - 0.5) * 2.0 * TULIP_SHADE;
        head = vec4<f32>(BED_COLOURS[bed_number(beds, BED_COUNT)] * flower_shade, 4.0);
    }
    if (pasture) {
        // the ground's own patches in its grass, and in what a tuft too small to see goes to
        if (orchard) {
            own = own / colour * ORCHARD_GROUND;
            colour = ORCHARD_GROUND;
        }
        if (downland) {
            tint = downland_tint(foot.xy, place_in_pasture, colour, 1.0 / scale);
        } else {
            tint = pasture_tint(foot.xy, place_in_pasture, colour, 1.0 / scale)
                * mix(vec3<f32>(1.0), ORCHARD_UNDER_TINT, under);
        }
        if (dike) {
            tint = tint * dike_tone(steep, dike_gradient);
        }
        own = own * tint;
        if (pasture_tuft) {
            own = colour * select(PASTURE_TUFT_TINT, DOWNLAND_TUFT_TINT, downland) * tint;
        }
        own = own * (1.0 + (unit(plant_hash(fourth + 11u)) - 0.5) * 2.0 * PASTURE_BLADE_SHADE);
        // lilac is a spike of flowers up its stem, the others a head on theirs
        head = vec4<f32>(select(own, pasture_flower(bloom) * (1.0 + 2.0 * shade), flower),
            select(select(EVEN_BLADE, DIKE_BLADE, dike), select(1.0, 3.0, bloom > 1.5 && !far), flower));
        if (orchard) {
            // what multiplies the drawing under a tuft too small to see takes it to the orchard's ground
            tint = tint * ORCHARD_GROUND / ROW_COLOURS[row];
        }
    }
    if (cliff) {
        tint = cliff_tint(foot.xy, place_on_cliff, colour, 1.0 / scale);
        own = colour * tint * (1.0 + (unit(plant_hash(fourth + 11u)) - 0.5) * 2.0 * CLIFF_BLADE_SHADE);
        let bloom_colour = select(select(LING_COLOUR, CAMPION_COLOUR, drifted > 0.5), THRIFT_HEAD, drifted < 0.5);
        if (in_gorse) {
            own = GORSE_DEEP * (1.0 + 2.5 * shade);
        }
        // heather's spike up its stem, thrift's and campion's heads on theirs
        head = vec4<f32>(
            select(own, select(bloom_colour, GORSE_GOLD, in_gorse) * (1.0 + 2.0 * shade), flower),
            select(EVEN_BLADE, select(1.0, 3.0, !in_gorse && drifted > 1.5 && !far), flower),
        );
    }
    if (cotton) {
        own = MOOR_GREEN * (1.0 + shade);
        head = vec4<f32>(COTTON_WHITE, 1.0);
    }
    if (salt_meadow) {
        own = SALT_GREEN * (1.0 + shade);
        let lilac = mix(SEA_LAVENDER_PALE, SEA_LAVENDER_DEEP, unit(plant_hash(fourth + 5u)));
        head = vec4<f32>(lilac, select(0.0, 1.0, flower));
    }
    if (marram && bog) {
        // a tussock keeps last year's straw, some more than others
        let dead = unit(plant_hash(fourth + 7u)) < MOST_DEAD_BLADES * bush.pick;
        own = select(MOOR_GREEN, MOOR_DRY, dead) * (1.0 + shade);
    }
    if (marram && !bog) {
        // a tussock keeps its dead blades, some more than others
        let dead = unit(plant_hash(fourth + 7u)) < MOST_DEAD_BLADES * bush.pick;
        own = select(MARRAM_GREEN, MARRAM_DRY, dead) * (1.0 + shade);
        if (spike) {
            own = mix(MARRAM_GREEN, MARRAM_DRY, 0.5) * (1.0 + shade);
            let ear = mix(SPIKE_PALE, SPIKE_BUFF, unit(plant_hash(fourth + 5u)));
            head = vec4<f32>(ear, 2.0);
        }
    }
    if (in_flower) {
        let mauve = mix(HEATHER_PALE, HEATHER_DEEP, unit(plant_hash(fourth + 5u)));
        head = vec4<f32>(mauve, 3.0);
    }
    if (dune && head.w == 0.0) {
        head = vec4<f32>(own, DUNE_HEAD);
    }
    // its mound stands on the ground as it slopes here
    let along_east = normalize(vec3<f32>(1.0, 0.0, up_east));
    let along_north = normalize(vec3<f32>(0.0, 1.0, up_north));
    // (a pasture's grass has no mounds: grazed, its patches are its ground's)
    var mound = vec4<f32>(0.0, 0.0, 1.0, 0.0);
    if (!pasture && !cliff && !sedge && !damp) {
        mound = mound_at(foot.xy);
    }
    var surface = mound.xyz;
    if (heather || marram || pasture_tuft || reed || tussocked) {
        // lit as its bush's dome faces, so a bush or a tussock shades as one round mass
        let rise = sqrt(max(1.0 - bush.far * bush.far, 0.0));
        surface = normalize(vec3<f32>(bush.out * bush.far * select(TUFT_RELIEF, BUSH_RELIEF, heather), rise));
    }
    if (cushion) {
        surface = normalize(vec3<f32>(bush.out * bush.far * TUFT_RELIEF, sqrt(max(1.0 - bush.far * bush.far, 0.0))));
    }
    if (in_gorse) {
        let rise = sqrt(max(1.0 - gorse.z * gorse.z, 0.0));
        surface = normalize(vec3<f32>(gorse.xy * gorse.z * BUSH_RELIEF, rise));
    }
    if (wheat || tulip || hay) {
        // a field of wheat, and a bed of tulips, is level at its top, lit as the ground under it is, with no mounds
        surface = vec3<f32>(0.0, 0.0, 1.0);
    }
    let on_ground = normalize(surface.x * along_east + surface.y * along_north + surface.z * normalize(cross(along_east, along_north)));
    let lit = 0.5 + 0.5 * dot(on_ground, view.light.xyz);
    if (mound.w > DRY_FROM && !rush && !heath && !marram && !dune && !wheat && !tulip && !hay && !sedge) {
        // drier grass, gone a little to straw
        own = mix(own, DRY, DRY_MIX);
    }
    var leaf = vec2<f32>(0.0);
    var leaf_up = 0.0;
    // what a tuft too small to see goes to is the drawing's colour: a crop's verge is grass, as its ground is
    // (a heath's and a sand's drifts share the number that says it is a margin: a margin's row is a grass)
    if (margin && is_a(form, GRASS)) {
        tint = VERGE_TINT;
    }
    if (wheat) {
        // (a crop's own ground, streaked as the ground's shader streaks it, is what it goes to)
        tint = select(CROP_GROUND, STUBBLE_GROUND, stubble) * crop_streaks(foot.xy, long, 1.0 / scale, stubble) * paler;
    }
    // the wind's gusts over grass and meadow, on each tuft as on the ground under it
    if (pasture || damp_tuft || meadow != 0u) {
        let gusts = grass_light(foot.xy);
        own = own * gusts;
        head = vec4<f32>(head.rgb * gusts, head.w);
        tint = tint * gusts;
    }
    if (tulip) {
        // its leaf's tip: how far out from the foot on the ground's plane, and how far up
        let turn = unit(fifth) * 6.2831853;
        leaf = vec2<f32>(cos(turn), sin(turn)) * height * TULIP_LEAF_OUT * (0.67 + 0.66 * unit(sixth));
        leaf_up = TULIP_LEAF_UP * (0.67 + 0.66 * unit(first));
        made.beds = vec2<u32>(bitcast<u32>(beds), pack2x16float(vec2<f32>(nearest.z, grown.y)));
    }
    // what a tuft too small to see goes to: the drawing's own colour, which is the field's average, or what the ground's
    // shader paints in its place: a crop's own ground and a heath's, a dike's grass, a dune's, and a bed's colour
    // (the drawing's own stripes are straight where the beds bend)
    let texel = textureSampleLevel(picture, picture_sampler, vec2<f32>(PICTURE_MIN) + PICTURE_SPAN * metres / CHUNK_SIDE, 0.0);
    if (texel.a <= 0.0) {
        return made;
    }
    var afar = texel.rgb / texel.a * tint;
    if (wheat) {
        afar = tint;
    }
    if (heath) {
        afar = heath_colour(foot.xy, grown.z, vec2<f32>(up_east, up_north), 1.0 / scale);
    }
    if (head.w > 3.5 || abs(head.w - DIKE_BLADE) < 0.05) {
        afar = head.rgb;
    }
    // the metres a pixel is across where it stands
    let footprint = max(dot(foot - view.position.xyz, view.row_depth.xyz), 0.01) / view.plants.x;
    made.foot = foot;
    made.flags = SEEN
        | select(0u, FAR, far)
        | select(0u, IS_REED, reed)
        | select(0u, IS_RUSH, rush)
        | select(0u, IS_HEATHER, heather)
        | select(0u, IS_MARRAM, marram)
        | select(0u, IS_SPIKE, spike)
        | select(0u, IS_WHEAT, wheat)
        | select(0u, IS_STUBBLE, stubble)
        | select(0u, IS_FLOWER, flower)
        | select(0u, IS_TULIP, tulip)
        // (a cliff's flowers are drawn as a pasture's are: a head from afar, heather's spike)
        | select(0u, IS_PASTURE, pasture || cliff)
        | (meadow << MEADOW_HEAD)
        | (u32(leaf_up * 65535.0) << 16u)
        | select(0u, CLUMP, !far && !flower && (salt_meadow || pasture) && height < CLUMP_SQUAT * width);
    made.size = vec2<f32>(height, width);
    made.lean = lean;
    made.leaf = pack2x16float(leaf);
    made.paint = painted(own, head, lit, afar, detail_seen(height, footprint));
    return made;
}

// The frame's tufts, as `make_tufts` made them, and the numbers of those a draw draws (`list_tufts`).
@group(2) @binding(2) var<storage, read> tufts: array<Tuft>;
@group(2) @binding(3) var<storage, read> seen_tufts: array<u32>;

// a tuft in full: an instance a tuft, the strip of `TUFT_VERTICES`
@vertex
fn vertex_tuft(@builtin(vertex_index) vertex: u32, @builtin(instance_index) tuft: u32) -> TuftFragment {
    return tuft_point(seen_tufts[tuft], vertex);
}

// a far tuft, one triangle (`plants::as_triangles`): its two feet and its tip, three points a tuft
// in one list
@vertex
fn vertex_far_tuft(@builtin(vertex_index) listed: u32) -> TuftFragment {
    let corner = listed % 3u;
    return tuft_point(seen_tufts[listed / 3u], select(corner, 8u, corner == 2u));
}

// the area of a strip of a tuft one metre wide and tall, from its widths at its five levels
fn strip_area(places: array<f32, 5>, widths: array<f32, 5>) -> f32 {
    var area = 0.0;
    for (var level = 0u; level < 4u; level++) {
        area += (places[level + 1u] - places[level]) * 0.5 * (widths[level] + widths[level + 1u]);
    }
    return area;
}
// point `point` of the strip of the frame's tuft `number`, or of its one triangle if it is a far one
fn tuft_point(number: u32, point: u32) -> TuftFragment {
    var fragment: TuftFragment;
    let tuft = tufts[number];
    let flags = tuft.flags;
    let foot = tuft.foot;
    let height = tuft.size.x;
    let width = tuft.size.y;
    let lean = tuft.lean;
    let footprint = max(dot(foot - view.position.xyz, view.row_depth.xyz), 0.01) / view.plants.x;
    fragment.number = number;
    fragment.sunlit = 1.0;
    if (has(1u << BOG) && (flags & MOSS_SHOOT) != 0u) {
        // Two short shoots in the tuft strip, with repeated vertices between their triangles.
        let is_second = point >= 4u;
        let tip = point == 2u || point == 3u || point >= 7u;
        let across = array<f32, 9>(-0.8, -0.1, -0.95, -0.95, 0.02, 0.02, 0.7, 0.92, 0.92);
        let right = normalize(vec3<f32>(view.row_x.xy, 0.0) + vec3<f32>(0.00001, 0.0, 0.0));
        let rise = select(0.0, height * select(1.0, 0.71, is_second), tip);
        let place = foot + vec3<f32>(select(vec2<f32>(0.0), lean, tip), rise) + right * across[point] * width;
        fragment.clip = project(place);
        fragment.along = select(0.0, 1.0, tip);
        return fragment;
    }
    let far = (flags & FAR) != 0u;
    let reed = has(1u << REED) && (flags & IS_REED) != 0u;
    let rush = has(1u << RUSHY) && (flags & IS_RUSH) != 0u;
    let heather = has(1u << HEATHER) && (flags & IS_HEATHER) != 0u;
    let marram = has((1u << MARRAM) | (1u << BOG)) && (flags & IS_MARRAM) != 0u;
    let spike = has(1u << MARRAM) && (flags & IS_SPIKE) != 0u;
    let wheat = has(1u << WHEAT) && (flags & IS_WHEAT) != 0u;
    let stubble = has(1u << WHEAT) && (flags & IS_STUBBLE) != 0u;
    let flower = (flags & IS_FLOWER) != 0u;
    let tulip = has(1u << TULIP) && (flags & IS_TULIP) != 0u;
    let pasture = (flags & IS_PASTURE) != 0u;

    // the strip (drawn as one, `TUFT_VERTICES`): two points a level for four levels, and the tip
    let level = min(point / 2u, 4u);
    var side = select(-1.0, 1.0, point % 2u == 1u);
    var along = f32(level) / 4.0;
    var across = width * (1.0 - 0.9 * along * along);
    var taper = 1.0;
    if (reed) {
        taper = REED_TAPER;
        across = width * REED_WIDTH * (1.0 - 0.9 * REED_TAPER * along * along);
    }
    if (rush) {
        across = width * RUSH_WIDTH * (1.0 - 0.9 * along * along);
    }
    // a far tuft is one triangle of the strip's area, so a field seen from far has as much in it
    if (far) {
        // the strip is `1 - 0.9 * taper * along²` of its foot wide, on average `1 - 0.3 * taper`
        across = across * 2.0 * (1.0 - 0.3 * taper);
    }
    if (heather) {
        // a shoot: a thin leafy stem, then the spike, widest where it begins, to a fine green tip
        let places = array<f32, 5>(0.0, 0.2, SPIKE_FROM, 0.85, 1.0);
        let widths = array<f32, 5>(0.45, 0.55, 0.85, 0.7, 0.0);
        along = places[level];
        across = width * SHOOT_WIDTH * widths[level];
        if (far) {
            along = select(f32(level) / 4.0, 1.0, level == 4u);
            across = width * SHOOT_WIDTH * 2.0 * strip_area(places, widths);
        }
    }
    if (marram) {
        // a blade: long and narrow, tapering evenly to a fine point
        let places = array<f32, 5>(0.0, 0.3, 0.6, 0.85, 1.0);
        let widths = array<f32, 5>(0.5, 0.45, 0.32, 0.18, 0.0);
        along = places[level];
        across = width * BLADE_WIDTH * widths[level];
        if (far) {
            along = select(f32(level) / 4.0, 1.0, level == 4u);
            across = width * BLADE_WIDTH * 2.0 * strip_area(places, widths);
        }
        if (spike) {
            // a thin stem, then the spike, narrow and long, to a point
            let places = array<f32, 5>(0.0, 0.4, HEAD_FROM, 0.5 * (HEAD_FROM + 1.0), 1.0);
            let widths = array<f32, 5>(STEM_WIDTH, STEM_WIDTH, SPIKE_WIDTH, SPIKE_WIDTH, 0.0);
            along = places[level];
            across = width * widths[level];
            if (far) {
                along = select(1.0, 0.0, level == 4u);
                across = width * 2.0 * strip_area(places, widths);
            }
        }
    }
    if (wheat) {
        // a stem: its leaves low down, then bare, then its ear, to the awns' point
        let places = array<f32, 5>(0.0, 0.35, HEAD_FROM, 0.5 * (HEAD_FROM + 1.0), 1.0);
        let widths = array<f32, 5>(1.0, 0.6, 0.3, 0.75, 0.0);
        along = places[level];
        across = width * WHEAT_WIDTH * widths[level];
        if (far) {
            along = select(1.0, 0.0, level == 4u);
            across = width * WHEAT_WIDTH * 2.0 * strip_area(places, widths);
        }
        if (stubble) {
            // a cut stem: as thick at its top as at its foot
            let cut = array<f32, 5>(0.0, 0.25, 0.5, 0.75, 1.0);
            let even = array<f32, 5>(STUBBLE_THIN, STUBBLE_THIN, STUBBLE_THIN, STUBBLE_THIN, STUBBLE_THIN * 0.8);
            along = cut[level];
            across = width * WHEAT_WIDTH * even[level];
            if (far) {
                along = select(1.0, 0.0, level == 4u);
                across = width * WHEAT_WIDTH * 2.0 * strip_area(cut, even);
            }
        }
    }
    if (flower) {
        var places = array<f32, 5>(0.0, 0.4, HEAD_FROM, 0.5 * (HEAD_FROM + 1.0), 1.0);
        var widths = array<f32, 5>(STEM_WIDTH, STEM_WIDTH, STEM_WIDTH, HEAD_WIDTH, 0.0);
        if (reed) {
            places = array<f32, 5>(0.0, 0.45, HEAD_FROM, 0.5 * (HEAD_FROM + 1.0), 1.0);
            widths = array<f32, 5>(0.7, 0.6, 0.6, PLUME_WIDTH, 0.0);
        }
        if (pasture && (tuft.paint.w & 255u) == SPIKED) {
            places = array<f32, 5>(0.0, 0.3, SPIKE_FROM + 0.1, 0.8, 1.0);
            widths = array<f32, 5>(0.4, 0.4, 1.3, 1.0, 0.0);
        }
        along = places[level];
        across = width * widths[level];
        if (far) {
            // a head on a thin stem: the triangle stands on its point, as wide as its head at its top
            along = select(1.0, 0.0, level == 4u);
            across = width * 2.0 * strip_area(places, widths);
            if (pasture) {
                along = select(1.0, PASTURE_FAR_HEAD_FROM, level == 4u);
                across = width * HEAD_WIDTH * PASTURE_FAR_HEAD_WIDER;
            }
        }
    }
    let meadow = (flags >> MEADOW_HEAD) & 7u;
    if (meadow != 0u) {
        // a flower meadow's heads: an umbel is flat and wide at the top of its stem, a buttercup and a clover a
        // small round head, a lilac spike long up its stem, a seed head narrow and long; a head is its real
        // width, or more where one tuft stands for many
        let head_width = array<f32, 5>(UMBEL_WIDTH, BUTTERCUP_WIDTH, CLOVER_WIDTH, LILAC_WIDTH, SEED_WIDTH)[meadow - 1u]
            * width / TUFT_WIDTH;
        let begins = array<f32, 5>(HEAD_FROM, 0.85, 0.83, SPIKE_FROM, 0.76)[meadow - 1u];
        let stem = STEM_WIDTH * TUFT_WIDTH;
        // an umbel, a buttercup and a clover are round: as wide over the middle of the head; a lilac spike and a
        // seed head are long, widest towards their tip
        let round_head = meadow <= CLOVER;
        let step = (1.0 - begins) / 3.0;
        var places = array<f32, 5>(0.0, 0.6 * begins, begins, 0.5 * (begins + 1.0), 1.0);
        var widths = array<f32, 5>(stem, stem, 0.6 * head_width, head_width, 0.0);
        if (round_head) {
            places = array<f32, 5>(0.0, begins, begins + step, begins + 2.0 * step, 1.0);
            widths = array<f32, 5>(stem, stem, head_width, head_width, 0.0);
        }
        along = places[level];
        // (the stem as wide as a tuft of the distance is, the head its own)
        across = widths[level] * select(1.0, width / TUFT_WIDTH, widths[level] == stem);
        if (far) {
            // a head on a thin stem: one triangle standing on its point, as wide as its head
            along = select(1.0, begins * 0.8, level == 4u);
            across = head_width;
        }
    }
    if (level == 4u) {
        side = 0.0;
    }
    // a tulip's leaf tip: how far out from the foot, on the ground's plane
    var leaf_out = vec2<f32>(0.0);
    if (tulip) {
        // the strip's nine points: a leaf's tip, then two by two the foot, the stem's top, the flower's widest and its
        // top, so its seven triangles are the leaf, the stem, and the flower as an egg with a blunt top
        let alongs = array<f32, 5>(0.0, 0.0, TULIP_STEM_UNTIL, TULIP_WIDEST, 1.0);
        let widths = array<f32, 5>(0.0, TULIP_FOOT, TULIP_STEM, 1.0, TULIP_TOP);
        let pair = (point + 1u) / 2u;
        along = alongs[pair];
        across = width * TULIP_WIDTH * widths[pair];
        side = select(1.0, -1.0, point % 2u == 1u);
        if (point == 0u) {
            leaf_out = unpack2x16float(tuft.leaf);
            along = f32(tuft.flags >> 16u) / 65535.0;
        }
        if (far) {
            // a flower on a stem: one triangle standing on its point, with the area of the stem and the flower
            let stem = 0.5 * (TULIP_FOOT + TULIP_STEM) * TULIP_STEM_UNTIL;
            let flower_low = 0.5 * (TULIP_STEM + 1.0) * (TULIP_WIDEST - TULIP_STEM_UNTIL);
            let flower_high = 0.5 * (1.0 + TULIP_TOP) * (1.0 - TULIP_WIDEST);
            along = select(1.0, 0.0, point == 8u);
            side = select(select(1.0, -1.0, point == 0u), 0.0, point == 8u);
            across = width * TULIP_WIDTH * 2.0 * (stem + flower_low + flower_high);
            leaf_out = vec2<f32>(0.0);
        }
    }

    if (!tulip && (flags & CLUMP) != 0u && width > CLUMP_PIXELS * footprint) {
        // a tip, the foot's two sides, then the other two tips, each with the same two
        let sides = array<f32, 9>(-1.6, -CLUMP_FOOT, CLUMP_FOOT, 0.3, -CLUMP_FOOT, CLUMP_FOOT, 1.7, 1.7, 1.7);
        let heights = array<f32, 9>(0.85, 0.0, 0.0, 1.15, 0.0, 0.0, 0.7, 0.7, 0.7);
        along = heights[point];
        side = sides[point];
        across = width;
    }

    // it turns its width to the camera, as a tuft, which is round, does
    let right = normalize(vec3<f32>(view.row_x.xy, 0.0) + vec3<f32>(0.00001, 0.0, 0.0));
    var place = foot
        + vec3<f32>(lean * along * along * height + leaf_out, height * along * (1.0 - 0.2 * dot(lean, lean) * along))
        + right * side * across * 0.5;
    if (tulip && !far && point >= 3u) {
        // a tulip's flower is a closed cup, round about its stem: drawn as it is seen from the eye, an egg as long
        // as the cup along its stem seen from the side and a round as wide as it seen down its stem from above,
        // where an upright card stood edge on and was a sliver
        let stem_top = foot + vec3<f32>(lean * TULIP_STEM_UNTIL * TULIP_STEM_UNTIL * height,
            height * TULIP_STEM_UNTIL * (1.0 - 0.2 * dot(lean, lean) * TULIP_STEM_UNTIL));
        let axis = normalize(vec3<f32>(lean * 2.0 * TULIP_STEM_UNTIL * height,
            height * (1.0 - 0.4 * dot(lean, lean) * TULIP_STEM_UNTIL)));
        let cup_long = (1.0 - TULIP_STEM_UNTIL) * height;
        let cup_wide = width * TULIP_WIDTH;
        let middle = stem_top + axis * 0.5 * cup_long;
        let seen_along = normalize(middle - view.position.xyz);
        let down_it = dot(axis, seen_along);
        var up_seen = axis - seen_along * down_it;
        if (length(up_seen) < 0.001) {
            up_seen = view.row_y.xyz - seen_along * dot(view.row_y.xyz, seen_along);
        }
        up_seen = normalize(up_seen);
        let across_seen = normalize(cross(seen_along, up_seen));
        let seen_long = sqrt(cup_long * cup_long * (1.0 - down_it * down_it) + cup_wide * cup_wide * down_it * down_it);
        let up_the_cup = (along - TULIP_STEM_UNTIL) / (1.0 - TULIP_STEM_UNTIL);
        place = middle + up_seen * (up_the_cup - 0.5) * seen_long + across_seen * side * across * 0.5;
    }

    fragment.clip = project(place);
    // (a pasture's far flower is its head alone)
    fragment.along = select(along, 1.0, pasture && flower && far);
    if (tulip) {
        // the sun among the bed's leaves, at this point's height in it
        let bed = unpack2x16float(tuft.beds.y);
        fragment.sunlit = bed_sunlit(bitcast<f32>(tuft.beds.x), BED_WIDTH, BED_PATH, bed_lie(bed.x, BED_DIRECTIONS), bed.y - height * along);
    }
    return fragment;
}

// Nothing here is left out with a `discard`: with one in its shader the GPU paints every tuft of a pixel, the ground
// under them too, and without one only the nearest.
@fragment
fn tuft_main(fragment: TuftFragment) -> @location(0) vec4<f32> {
    return vec4<f32>(leaves_under_the_weather(tuft_colour(fragment), fragment.clip), 1.0);
}

// The same with a `discard` that no tuft comes to, for tufts seen near (`plants::Drawn::Near`): these leave most of the
// ground open, and its shader costs the GPU more in the slivers between their blades than whole, before them.
@fragment
fn near_tuft_main(fragment: TuftFragment) -> @location(0) vec4<f32> {
    if (fragment.along < -1.0) {
        discard;
    }
    return vec4<f32>(leaves_under_the_weather(tuft_colour(fragment), fragment.clip), 1.0);
}

// Its colour at how far up it a pixel is, of the few that are the same over the whole of it (`painted`).
fn tuft_colour(fragment: TuftFragment) -> vec3<f32> {
    let along = fragment.along;
    let paint = tufts[fragment.number].paint;
    let ground = unpacked_colour(paint.x);
    let own = unpacked_colour(paint.y);
    let head = unpacked_colour(paint.z);
    let seen = f32(paint.w >> 16u) / 65535.0;
    let kind = paint.w & 255u;
    if (has(1u << BOG) && kind == MOSSY) {
        return own * mix(0.86, 1.08, along);
    }
    if (kind == EVEN) {
        return ground + mix(own, head, smoothstep(REED_STRAW_FROM, 1.0, along)) * mix(BLADE_FOOT, BLADE_TIP, along);
    }
    var colour = own;
    if (kind == PLUMED && along > HEAD_FROM) {
        let dark = ground + seen * select(0.0, GRASS_LIGHT_MIX, (paint.w & LIT) != 0u) * view.sun.w * GRASS_WARM * view.sun.rgb;
        colour = mix(dark, head, mix(PLUME_FOOT, 1.0, (along - HEAD_FROM) / (1.0 - HEAD_FROM)));
    }
    // heather in flower: the spike mauve but for its green tip
    if (kind == SPIKED && along > SPIKE_FROM && along < GREEN_TIP_FROM) {
        colour = head;
    }
    if (along < FOOT_UNTIL) {
        colour = mix(ground, colour, FOOT_TONE);
    } else if (along > TIP_FROM) {
        colour = mix(colour, ground + seen * view.sun.rgb, TIP_LIGHT * view.sun.w);
    }
    if (kind == HEADED && along > HEAD_FROM) {
        colour = head;
    }
    if (has(1u << TULIP) && kind == BEDDED) {
        if (along > TULIP_STEM_UNTIL) {
            colour = head;
        }
        // in the shade of the bed's other leaves and flowers where little of the sun reaches it
        colour = mix(ground, colour, in_the_bed_shade(fragment.sunlit));
    }
    return colour;
}
