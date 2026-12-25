//! The small plants of the ground: grass and the flowers in it, and reed. What grows on which
//! kind of ground and how tall, where in a chunk, and how many of them are drawn at a scale.
//! Pure; the drawing is `plants.wgsl`, which is given these numbers (`plants_shader.rs`).
//!
//! **A kind of ground is a row of a table** (`growth`): a pasture is short grass, a hay field
//! tall grass with a few flowers, a marsh reed. Another biome (a heath's heather) is another row
//! and, where it looks different, another form in the shader (`Form`); nothing else is new.
//!
//! **What is drawn is a tuft, not a blade.** A real blade of grass is a few millimetres wide and
//! a pasture has thousands to the square metre; nothing draws that. A tuft stands for the blades
//! round it, and how many tufts there are goes by their size on the screen (`by_size.rs`): a
//! tuft is drawn at least `thing` pixels wide, so from further away there are fewer of them, each
//! wider by as much, and the ground they cover is the same. Any first so many of a chunk's tufts
//! are spread evenly over it (`spot`), so "fewer" is "the first so many" and costs nothing. A
//! tuft whose height is under `thing` pixels is not drawn at all, and a chunk none of whose
//! plants is that tall on the screen draws none.
//!
//! **Nothing is held for a tuft.** A tuft's place, size and colour are worked out in the vertex
//! shader from its number and the chunk's field (`PlantField`): a small texture of the ground's
//! height, the height of what grows and the share of flowers, a sample every metre. A chunk of
//! 128 m has room for 786 432 tufts and holds 133 kB for them.
//!
//! **A chunk's tufts are in blocks of 16 m**, each with its own run of numbers, so that a block
//! out of sight, one nothing grows in and one too far for its plants to be seen draw nothing, and
//! a block further away draws fewer than a near one of the same chunk. Without the blocks a
//! chunk with a corner in view worked out all of its tufts: the first frames of a meadow seen
//! from 40 m took 20 ms where the ground alone took 6.

use atrium_tiles::{Drift, Heights, Piece, Stretch, TileKind};
use serde::Serialize;

use crate::by_size::Steps;
use crate::ground::Ground;
use crate::looks::Looks;
use crate::water_field::half_bits;

/// How many steps of a crop's `rows_way` make one row of the plant field's fourth number: a half float holds them
/// for a row under 16 (`PlantField`'s texels), and `Grounds::ROW_DIRECTIONS` of them stay under half a row.
pub const ROWS_WAY_STEPS: f32 = 128.0;

/// What grows on a kind of ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Growth {
    /// Which row of the kinds that grow something it is: the shader has the row's colour.
    pub row: usize,
    /// How tall it stands, in metres.
    pub height: f64,
    /// The share of the tufts that are a flower.
    pub flowers: f64,
    /// Whether it stands thin over a reed marsh's pools (`marsh_wet` in `shader.wgsl`).
    pub thinned_over_pools: bool,
    /// Which way the drill rows of a crop field run, in steps of `Grounds::ROW_DIRECTIONS` in a half turn; 0
    /// where nothing is drilled.
    pub rows_way: u8,
}

/// What a plant field's kind number has added to it where the plants stand thin over pools (`plants.wgsl`'s
/// `THINNED_OVER_POOLS`): more than any row's number.
pub const THINNED_OVER_POOLS: u32 = 100;

/// What grows on `kind`, or `None` for a ground with no small plants here.
///
/// The heights are the usual ones of Dutch grassland, not measured for this map: a grazed
/// pasture is kept at about a hand's width, a hay field is cut to its stubble and its windrows
/// (`HAY_STUBBLE_HEIGHT`), damp grassland with its rushes is knee high, a flower meadow about that,
/// and a dike is grazed or mown short. The shares of flowers are by eye.
///
/// Damp grassland has tussocks of soft rush in it, the usual sign of wet ground in a Dutch
/// pasture; the shader places them (`Form::Rushy`).
///
/// A marsh is common reed (*Phragmites australis*) on 1 June: the year's green shoots about
/// 1.5 m, half their summer height of 2 to 3 m, and among them last year's dead stems still
/// standing, taller and buff, with their old plumes (the new ones come out in August). Its
/// "flowers" are those old stems; their share is by eye.
///
/// A heath is ling (*Calluna vulgaris*) in low round cushions, 30 to 50 cm, in drifts with wavy
/// hair-grass and bare sand between, as Dutch heaths are now that grass has come into them and as
/// the sketches draw it (`docs/sketches/bos-heide-map.png`). Its height is the cushions'; the
/// generator lays the drifts (`Pieces::drifts`) and the shader places the bushes in them and the
/// grass between (`Form::Heather`). It has no meadow flowers: in its row the field's share of flowers
/// is how far a sample is in a drift (`in_the_drifts`). The bushes' own flowers are the shader's:
/// ling flowers from August, so on 1 June there would be none, and they are drawn in flower by
/// choice, as the sketches have it.
///
/// Sand grows marram (*Ammophila arenaria*, helmgras) on the dunes, 60 to 120 cm, in tussocks of long
/// rolled blades with bare sand between, as the sketch's dune has it
/// (`docs/sketches/dutch-3d-layouts-poldermolen-and-dunes.png`, "Zeeduin"): only in the drifts the
/// generator lays above the beach (`Pieces::drifts`), nowhere else on the sand; in its row too the
/// field's share of flowers is how far a sample is in a drift.
///
/// A bulb field is tulips in flower, as the drawing's stripes of colour have it (in the bulb region late
/// April; on 1 June they would be headed and green, and are drawn in flower by choice, as the heather is):
/// 40 to 60 cm in the field for the usual cut and bedding kinds, each a stem with its broad leaves low
/// down and one flower (`Form::Tulip`).
pub fn growth(kind: TileKind) -> Option<Growth> {
    let row = ROWS
        .iter()
        .position(|(grows, .., form)| *grows == kind && *form != Form::SaltMeadow)?;
    Some(row_of(row))
}

fn row_of(row: usize) -> Growth {
    let (_, height, flowers, _) = ROWS[row];
    Growth {
        row,
        height,
        flowers,
        thinned_over_pools: false,
        rows_way: 0,
    }
}

/// Plain grass of a meadow's colour with a few flowers, for ground that is not a flower meadow but grows
/// its grass: a ditch's bank beside wheat and the grass on a dune.
pub fn plain_grass() -> Growth {
    let row = ROWS
        .iter()
        .position(|(kind, .., form)| *kind == TileKind::Meadow && *form == Form::Grass)
        .expect("a row of plain grass");
    row_of(row)
}

/// What grows on a salt marsh's meadow (`atrium_tiles::SaltMarshFloor`), a slufter's or one on a shore of the sea,
/// `sea_lavender` far in a drift of sea lavender, from 0 to 1. Its ground is a marsh's, but no reed grows there: grazed salt grass, sea plantain and
/// glasswort, a hand high, with sea lavender (*Limonium vulgare*) flowering over them, 20 to 40 cm, July to
/// August (texel.net; drawn in flower by choice, as the heather is). In a whole drift this share of the tufts
/// is one in flower: by eye, from Pascal's photograph of De Slufter, where a drift is purple with the green
/// through.
pub fn salt_meadow(sea_lavender: f64) -> Growth {
    const SEA_LAVENDER_FLOWERS: f64 = 0.35;
    let row = ROWS
        .iter()
        .position(|(.., form)| *form == Form::SaltMeadow)
        .expect("a row of salt meadow");
    let (_, height, ..) = ROWS[row];
    Growth {
        row,
        height,
        flowers: SEA_LAVENDER_FLOWERS * sea_lavender.clamp(0.0, 1.0),
        thinned_over_pools: false,
        rows_way: 0,
    }
}

/// How tall the grey dune's grass stands behind the foredune, in metres: buntgras and sand sedge, 10 to 30 cm
/// (Heukels' Flora). The shader tells it from marram, 0.8 m, by its height (`GREY_DUNE_BELOW`).
pub const GREY_DUNE_HEIGHT: f64 = 0.25;

/// How tall a pasture's tufts stand, in metres: the grass round old dung that cattle do not graze, and tufted
/// hair-grass, 20 to 50 cm. The row's own height is the grazed sward between them.
pub const PASTURE_TUFT_HEIGHT: f64 = 0.45;
/// How tall a pasture's buttercups and cuckoo flowers stand, in metres (meadow buttercup 30 to 70 cm, cuckoo flower
/// 15 to 40 cm, Heukels' Flora), and its daisies (5 to 15 cm).
pub const PASTURE_FLOWER_HEIGHT: f64 = 0.32;
pub const PASTURE_DAISY_HEIGHT: f64 = 0.13;
/// And its cuckoo flowers, which stand close together as a low bush of lilac (0.3 to 0.5 m in Heukels' Flora).
pub const PASTURE_LILAC_HEIGHT: f64 = 0.36;

/// How tall the rank tufts of chalk downland stand, in metres: tussocks of fescue and tor-grass the sheep leave, at the
/// low end of their 20 to 60 cm (Natural England, lowland calcareous grassland); taller, and every chunk of a down was
/// asked for plants from far off, which doubled the tufts' cost. And how tall its thyme's mats in flower (5 to 10 cm), and its
/// white flowers (ox-eye daisy and wild carrot, 20 to 60 cm, grazed low here), by eye within those.
pub const DOWNLAND_TUFT_HEIGHT: f64 = 0.25;
pub const DOWNLAND_THYME_HEIGHT: f64 = 0.11;
pub const DOWNLAND_FLOWER_HEIGHT: f64 = 0.22;

/// How tall a cliff top's gorse stands, in metres: *Ulex europaeus* grows to 2 m or more, cut down to about 1 m by the
/// sea wind (by eye). It does not count towards how far a block of slate is asked (`tallest_of`): with it, four times
/// the tufts were made in a far view, and from there the ground paints the bushes.
pub const GORSE_HEIGHT: f64 = 1.1;

/// How tall a soft rush of a tussock in damp grassland stands, in metres: 30 to 150 cm, most near 0.8.
pub const RUSH_HEIGHT: f64 = 0.8;

/// The share of a block's places for tufts an alder carr's sedge uses: its tussocks' blades are few and broad, and
/// a place asked for and left empty costs as much to draw. The shader leaves the rest empty (`Form::Sedge`).
pub const SEDGE_SLOTS: f64 = 0.3;

/// The share of a block's places for tufts that `growth` uses.
fn slots_of(growth: Growth) -> f32 {
    if ROWS[growth.row].3 == Form::Sedge {
        SEDGE_SLOTS as f32
    } else {
        1.0
    }
}

/// How tall the tallest plant of `growth` stands, in metres: a pasture's tufts, and a downland's, stand over its
/// grazed grass, and damp grassland's rushes over its own.
fn tallest_of(growth: Growth) -> f64 {
    match ROWS[growth.row].3 {
        Form::Pasture => growth.height.max(PASTURE_TUFT_HEIGHT),
        // a dike's tufts and blades are a pasture's, longer on its slope (`DIKE_LONGER` in `plants.wgsl`)
        Form::Dike => growth.height.max(1.45 * PASTURE_TUFT_HEIGHT),
        Form::Downland => growth.height,
        Form::Rushy => growth.height.max(RUSH_HEIGHT),
        Form::Hay => growth.height.max(HAY_WINDROW_HEIGHT),
        _ => growth.height,
    }
}

/// How far from an apple tree's trunk the ground still knows of it, in metres: past a standard's crown
/// (2.2 to 2.6 m in radius, the orchard's `TreeRules`), where its last apples lie.
pub const ORCHARD_TRUNK_REACH: f64 = 4.0;

/// How close each sample of the chunk whose north-west corner is at `corner` (east, north, metres) is to the
/// nearest of `trunks` (east, north): 1 at a trunk, 0 from `ORCHARD_TRUNK_REACH` on, straight in between. Row
/// by row from the north side. The trunks of the pieces round a chunk are given too, or its side shows.
pub fn trunk_closeness(corner: (f64, f64), trunks: impl Iterator<Item = (f64, f64)>) -> Vec<f32> {
    let across = Heights::ACROSS;
    let mut closeness = vec![0.0_f32; across * across];
    // the samples within reach of a place this many steps from the chunk's side, along one side
    let near = |steps: f64| {
        let reach = ORCHARD_TRUNK_REACH / Heights::STEP;
        let first = (steps - reach).ceil().max(0.0) as usize;
        let last = (steps + reach).floor().min((across - 1) as f64);
        first..if last < 0.0 { 0 } else { last as usize + 1 }
    };
    for (east, north) in trunks {
        let column_of = (east - corner.0) / Heights::STEP;
        let row_of = (corner.1 - north) / Heights::STEP;
        for row in near(row_of) {
            for column in near(column_of) {
                let away = (column as f64 - column_of).hypot(row as f64 - row_of) * Heights::STEP;
                let at = &mut closeness[row * across + column];
                *at = at.max((1.0 - away / ORCHARD_TRUNK_REACH).max(0.0) as f32);
            }
        }
    }
    closeness
}

/// The constants of an orchard's ground as WGSL, for every shader that has `shader.wgsl`.
pub fn orchard_constants() -> String {
    format!(
        "const ORCHARD_REACH: f32 = {ORCHARD_TRUNK_REACH:?};\n\
         const ORCHARD_LEAST: f32 = {:?};\n",
        crate::ground::ORCHARD_LEAST
    )
}

/// How tall the stubble of a harvested field stands, in metres: a combine cuts wheat 10 to 20 cm over the ground
/// (Pascal 2026-12-15: "harvested field, same tracks but crops cut off"). The shader tells it from standing wheat,
/// 0.85 m, by its height (`STUBBLE_BELOW`).
pub const STUBBLE_HEIGHT: f64 = 0.15;

/// A hay meadow that is cut, as the sketch has it (`docs/sketches/field-kinds-v2.png`, "Hay meadow, cut"): the
/// stubble a mower leaves, 5 to 8 cm, and the windrows of drying hay, loose heaps about a metre wide and 30 to
/// 40 cm high, lying east and west the tiles' `HAY_WINDROW_SPACING` apart (`hay_windrow` in `shader.wgsl`).
pub const HAY_STUBBLE_HEIGHT: f64 = 0.07;
pub const HAY_WINDROW_HEIGHT: f64 = 0.35;
pub const HAY_WINDROW_WIDTH: f64 = 1.0;

/// The constants of a hay meadow as WGSL, for the shader of the plants and of the ground, which both ask
/// `hay_windrow` (`shader.wgsl`) where a windrow runs.
pub fn hay_constants() -> String {
    format!(
        "const HAY_SPACING: f32 = {:?};\n\
         const HAY_WIDTH: f32 = {HAY_WINDROW_WIDTH:?};\n\
         const HAY_STUBBLE_HEIGHT: f32 = {HAY_STUBBLE_HEIGHT:?};\n\
         const HAY_ROW_HEIGHT: f32 = {HAY_WINDROW_HEIGHT:?};\n",
        atrium_tiles::HAY_WINDROW_SPACING,
    )
}

/// What grows in a crop field's margin and on its ditch's edge: the tall grass and wild flowers of a meadow
/// left standing, in the hay's colour, as tall as hay before it is cut.
pub fn crop_margin(flowers: f64) -> Growth {
    let row = ROWS
        .iter()
        .position(|(grows, .., form)| *grows == TileKind::Hay && *form == Form::Grass)
        .expect("a row of crop margin");
    let (_, height, ..) = ROWS[row];
    Growth {
        row,
        height,
        flowers,
        thinned_over_pools: false,
        rows_way: 0,
    }
}

/// The kinds of ground something grows on, each with how tall it is in metres, the share of its
/// tufts that are flowers, and its form. A kind that is to grow something is a row here.
const ROWS: [(TileKind, f64, f64, Form); 18] = [
    (TileKind::Pasture, 0.10, 0.01, Form::Pasture),
    // the flowers' share is of all its kinds together; which is which is the shader's (`MEADOW_*` in `plants.wgsl`)
    (TileKind::Meadow, 0.50, 0.115, Form::Wildflower),
    (TileKind::Hay, HAY_STUBBLE_HEIGHT, 0.0, Form::Hay),
    (TileKind::Damp, 0.13, 0.005, Form::Rushy),
    (TileKind::Dike, 0.20, 0.015, Form::Dike),
    (TileKind::Marsh, 1.5, 0.12, Form::Reed),
    (TileKind::Heath, 0.4, 0.0, Form::Heather),
    (TileKind::Sand, 0.8, 0.0, Form::Marram),
    (TileKind::Crop, 0.85, 0.0, Form::Wheat),
    (TileKind::Bog, 0.45, 0.0, Form::Bog),
    // an orchard's floor is mostly low grass (Pascal 2026-12-16: "orchard mostly have just low grass as base"),
    // a pasture's, and grazed as one; in its row the field's share of flowers is how close a trunk is
    // (`trunk_closeness`)
    (TileKind::Orchard, 0.10, 0.0, Form::Pasture),
    (TileKind::Bulbs, 0.54, 0.0, Form::Tulip),
    // a slufter's salt meadow (`salt_meadow`), which `growth` does not give for a marsh
    (TileKind::Marsh, 0.10, 0.0, Form::SaltMeadow),
    // chalk downland's turf, grazed short by sheep and rabbits: 2 to 10 cm, with thyme, bird's-foot trefoil and
    // harebell in it (Natural England, lowland calcareous grassland), and the rank tufts left in it
    // (`DOWNLAND_TUFT_HEIGHT`); the share of flowers by eye. None grows
    // where the chalk is too steep for turf (`TileKind::bare_from`, in `land.rs`).
    (TileKind::Chalk, 0.08, 0.04, Form::Downland),
    // slate's cliff-top turf: the maritime grassland of a cliff top is short and grazed (H7's mat is 2 to 3 cm,
    // `docs/cornwall-coast-figures.md` section 10); its thrift, sea campion, heather and gorse are the shader's, in
    // their own drifts. None grows where the slate is too steep for turf (`bare_from`).
    (TileKind::Slate, 0.06, 0.0, Form::CliffTurf),
    // a crop field's margin (`crop_margin`), which `growth` does not give for hay
    (TileKind::Hay, 0.60, 0.03, Form::Grass),
    // an alder carr's sedge: tussock and elongated sedge (*Carex paniculata*, *C. elongata*), 0.4 to 0.8 m
    (TileKind::Carr, 0.65, 0.0, Form::Sedge),
    // `plain_grass`, which `growth` does not give for a meadow
    (TileKind::Meadow, 0.40, 0.08, Form::Grass),
];

/// How what grows in a row is drawn: the shader's form for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// A tuft of grass, leaning as its patch does; its flowers are heads of meadow flowers.
    Grass = 0,
    /// A dike's grass: a pasture's, tufts, patches and flowers, and on its slope deeper green, longer and lying
    /// down it (`dike_tone` in `shader.wgsl`, which the ground's shader asks too).
    Dike = 14,
    /// Reed: stiff upright stems, green; its flowers are last year's taller buff stems with a
    /// plume at the top, the colour of the drawing's marsh.
    Reed = 1,
    /// Grass with tussocks of soft rush (*Juncus effusus*) standing in it here and there: dark
    /// green, upright, about 0.8 m, its stems fanning out from the tussock's middle.
    Rushy = 2,
    /// Ling: bushes of shoots fanning out from one foot, each a leafy stem and a mauve flower spike,
    /// in the generator's drifts (the field's share of flowers is how far in one a sample is);
    /// between them wavy hair-grass and bare sand.
    Heather = 3,
    /// Marram: tussocks of long, rolled, grey-green blades arching out from one foot, in the generator's
    /// drifts on the dunes (the field's share of flowers is how far in one a sample is); bare sand between.
    /// Behind the foredune the same row is short grey dune grass where the generator's drifts of it are
    /// (`GREY_DUNE_HEIGHT`; the shader tells the two apart by the height).
    Marram = 4,
    /// Wheat, ripe (drawn so by choice, as Pascal's sketch and photographs have it; on 1 June it would still
    /// be green): straw stems standing close, each with its ear, with the paired wheel tracks of the
    /// tramlines where the generator lays them in each field (`Grounds::tramline`, given as the share of
    /// flowers). It stops at the field's margin, a strip of grass and wild flowers
    /// (`near_the_edge`). On a harvested field (`Grounds::harvested`) the same row is its stubble, short cut
    /// stems with no ears (`STUBBLE_HEIGHT`; the shader tells the two apart by the height), and its straw is in
    /// round bales lying on it (`LandmarkKind::RoundBale`). Its stems stand in the drill's rows along the field's
    /// long way (`Growth::rows_way`), with single poppies among them.
    Wheat = 5,
    /// A raised bog's tussocks (Pascal 2026-12-15, "Hoogveen" in `docs/sketches/dutch-nature-tiles-set-2.png`):
    /// hare's-tail cotton grass and purple moor grass in bright green tussocks over the sphagnum, some holding up
    /// the white heads of cotton grass, and a scattered head in the wet hollows between them. Sphagnum covers the
    /// ground (`Ground::with_moss`) and has tiny shoots between those plants at close range.
    Bog = 6,
    /// Tulips in flower (Pascal 2026-12-17: "Tulip Fields are next", with a picture of red tulips, round heads on
    /// green stems with their leaves, and one of fields in stripes of red, yellow and purple): a stem with its
    /// broad grey-green leaves low down and one egg-shaped flower at its top, standing even as a crop does. A
    /// flower is the colour of the drawing's stripe under it, deepened, so a field's stripes from near are the
    /// drawing's from afar, whatever stripes the generator draws.
    Tulip = 7,
    /// A slufter's salt meadow (`salt_meadow`; Pascal 2026-12-18, with a photograph of De Slufter in flower):
    /// short grey-green salt grass, and the tufts that are flowers sea lavender, standing taller with a spray of
    /// lilac at the top.
    SaltMeadow = 8,
    /// A grazed pasture (Pascal 2026-12-24, the ground of `docs/sketches/eendenkooi-swans-tile.png`): short grass,
    /// the taller tufts cattle leave standing (`PASTURE_TUFT_HEIGHT`), flowers in drifts, and worn patches with
    /// hardly any grass.
    Pasture = 9,
    /// Chalk downland (`docs/sketches/dover-langdon-bay-wide.png` and the other chalk sketches): a short warm olive
    /// sward, rank tufts standing in it (`DOWNLAND_TUFT_HEIGHT`), mats of thyme and drifts of white flowers. The
    /// shader draws it by the pasture's way (`downland_place`, `downland_tint`).
    Downland = 10,
    /// Slate's cliff-top turf (the sketches of the Cornish coast, `docs/sketches/cornwall-*-wide.png`): short grazed
    /// grass, cushions of thrift and sea campion and mats of heather in drifts, low gorse, and no tuft on a crag of
    /// bare slate. The drifts, bushes and crags are functions of the world's metres in `shader.wgsl`, asked by the
    /// ground too.
    CliffTurf = 11,
    /// A cut hay meadow (`hay_constants`): sparse short stubble with little clumps of new grass, and in the
    /// windrows loose straw lying along the row.
    Hay = 12,
    /// An alder carr's floor (`carr.rs`): tussocks of sedge and here and there a fern on its hummocks, a little short
    /// grass between them, nothing in its water (the field's share of flowers is how much of a sample is carr, which
    /// `carr_level` needs).
    Sedge = 13,
    /// A flower meadow (the "Wildflower meadow" of `docs/sketches/field-kinds-v2.png`): tall loose grass with
    /// cream umbels, buttercups, clover, lilac spikes and straw seed heads mixed all through it.
    Wildflower = 15,
}

/// The colour of what grows in each row: the kind's own in the drawing, so a field of tufts is
/// the colour the drawing has it, whatever mark of the drawing a tuft stands on.
pub fn colours() -> impl Iterator<Item = [u8; 3]> {
    ROWS.iter().map(|(kind, ..)| kind.colour())
}

/// How wide the margin of a crop field is, in samples (metres): a strip of grass and wild flowers along its edge
/// (the veldzoom, akkerrand), where the crop does not reach to the ditch, the path or the next ground (Pascal
/// 2026-12-15: "they have not these crops to the edge", "so small strip and not to the waters edge"). The share of
/// its tufts that are a flower, far more than a meadow's, which tells the shader to give them the margin's
/// flowers (`MARGIN_FLOWERS` in `plants.wgsl`'s constants): poppy, chamomile and yarrow, cornflower, corn
/// marigold, phacelia; it grows as tall as hay, 60 to 90 cm in Pascal's photographs. By eye.
pub const MARGIN_WIDTH: usize = 3;
pub const MARGIN_FLOWERS: f64 = 0.3;
/// Along water the margin is not on the bank: first plain grass this many samples (metres) from the water and
/// from the bank's reed, the ditch's mown bank, then the margin out to that many from the water (Pascal 2026-12-15: "the water it self should
/// have bigger margin like 3 meters or so", "so veldzoom is not directly on the reeds").
pub const BANK_GRASS_WIDTH: usize = 2;
pub const WATER_MARGIN_WIDTH: usize = 5;
/// A tramline is the sprayer's two wheel tracks, this many metres apart, each this wide (1.8 to 2 m between the
/// wheels is the usual; the width by eye). Nothing grows in a track: it is bare soil, in the colour the drawing
/// has a footpath's dry earth in (the tiles' `PATH_FILL`, `#d9c9a0`; Pascal 2026-12-15: "bare soil", then of a
/// darker brown "bit too dark, probably more like the foot tracks").
pub const TRAMLINE_TRACKS: f64 = 1.9;
pub const TRACK_WIDTH: f64 = 0.45;
pub const SOIL_COLOUR: [u8; 3] = [0xd9, 0xc9, 0xa0];
/// A bulb field's tulips stand in beds (the tiles' `Beds`, the stripes of the drawing) with a path of bare soil this many
/// metres wide along each edge between two of them, half on either side (by eye from Pascal's pictures of fields in
/// bands of colour with paths between, 2026-12-17: "they are like groups right not just stalks with a flower").
pub const BED_PATH: f64 = 0.7;

/// The constants of a bulb field's beds as WGSL, for the shader of the plants and of the ground, which both ask
/// `bed_across` (`shader.wgsl`) where a point is in the beds: a bed's width, how many ways across a field's beds
/// can lie (the tiles' `Grounds::BED_DIRECTIONS`), the path, the beds' colours and their mean, which is the
/// colour of a planted field from so far that a bed is not seen.
///
/// The beds are straight and lie as their field does (the tiles' `beds.rs`). They bent in two slow waves for a
/// day (Pascal 2026-12-17: "little less straight", of stripes that ran one way over the whole map); a bed that
/// bends does not lie along a straight ditch, and the next day's word was "farmers plant these efficiently".
pub fn bed_constants() -> String {
    let beds = TileKind::Bulbs.beds().expect("a bulb field lies in beds");
    let shares: Vec<[f64; 3]> = beds
        .colours
        .iter()
        .map(|colour| colour.map(|channel| f64::from(channel) / 255.0))
        .collect();
    let colours: Vec<String> = shares
        .iter()
        .map(|[red, green, blue]| format!("vec3<f32>({red:?}, {green:?}, {blue:?})"))
        .collect();
    let mean: [f64; 3] = std::array::from_fn(|channel| {
        shares.iter().map(|colour| colour[channel]).sum::<f64>() / shares.len() as f64
    });
    format!(
        "const BED_WIDTH: f32 = {:?};\n\
         const BED_DIRECTIONS: f32 = {:?};\n\
         const BED_PATH: f32 = {BED_PATH:?};\n\
         const BED_COUNT: i32 = {};\n\
         const BED_COLOURS: array<vec3<f32>, {}> = array<vec3<f32>, {}>({});\n\
         const BED_MEAN: vec3<f32> = vec3<f32>({:?}, {:?}, {:?});\n",
        beds.across,
        f64::from(atrium_tiles::Grounds::BED_DIRECTIONS),
        colours.len(),
        colours.len(),
        colours.len(),
        colours.join(", "),
        mean[0],
        mean[1],
        mean[2],
    )
}

/// Which samples of a piece's field are within `reach` samples of one that `inside` says is not the same field
/// (another ground, water, a path), looked for within the piece: row by row from the north side, as a field's.
pub fn near_the_edge(inside: impl Fn(usize, usize) -> bool, reach: usize) -> Vec<bool> {
    let across = PlantField::ACROSS;
    let mut near = vec![false; across * across];
    for row in 0..across {
        for column in 0..across {
            if !inside(column, row) {
                continue;
            }
            let rows = row.saturating_sub(reach)..(row + reach + 1).min(across);
            near[row * across + column] = rows.clone().any(|other_row| {
                (column.saturating_sub(reach)..(column + reach + 1).min(across))
                    .any(|other_column| !inside(other_column, other_row))
            });
        }
    }
    near
}

/// How far from a bog's pool reed grows round it, in samples (metres), and the share of the bank that has it: the
/// bank is broken into stands this many metres along, a stand kept on that share of them (Pascal 2026-12-15: "we
/// need to add the reeds round the water", "less reed", "more scattered"); in a stand reed stands on
/// `POOL_REED_THICK` of the samples ("patches are ok but a bit thinner"). By eye.
pub const POOL_REED_WIDTH: usize = 2;
/// How many samples (metres) from a bog's pool nothing but reed grows: the pool's frayed edge reaches about this far.
pub const POOL_RIM_CLEAR: usize = 2;
pub const POOL_REED_STAND: f64 = 1.4;
pub const POOL_REED_SHARE: f64 = 0.35;
pub const POOL_REED_THICK: f64 = 0.5;

/// Which samples of a piece whose north-west corner is `corner` (metres east, metres north) are reed round a bog's
/// pools: within `POOL_REED_WIDTH` of a sample `in_a_pool` says is in one, on ground `bog` says is bog and not in the
/// pool, in a kept stand. Row by row from the north side, as a field's.
pub fn round_the_pools(
    in_a_pool: impl Fn(usize, usize) -> bool,
    bog: impl Fn(usize, usize) -> bool,
    corner: (f64, f64),
) -> Vec<bool> {
    let across = PlantField::ACROSS;
    let reach = POOL_REED_WIDTH as isize;
    let mut reed = vec![false; across * across];
    for row in 0..across {
        for column in 0..across {
            if in_a_pool(column, row) || !bog(column, row) {
                continue;
            }
            // within the width of the pool, measured round
            let near = (-reach..=reach).any(|down| {
                (-reach..=reach).any(|along| {
                    let (other_column, other_row) = (column as isize + along, row as isize + down);
                    along * along + down * down <= reach * reach
                        && (0..across as isize).contains(&other_column)
                        && (0..across as isize).contains(&other_row)
                        && in_a_pool(other_column as usize, other_row as usize)
                })
            });
            if !near {
                continue;
            }
            // the stand: the nearest of points scattered one to a cell of the world's lattice, so stands are
            // rounded and run on across a piece's side
            let (east, north) = (corner.0 + column as f64, corner.1 - row as f64);
            let (home_east, home_north) = (
                (east / POOL_REED_STAND).floor(),
                (north / POOL_REED_STAND).floor(),
            );
            let mut nearest = (f64::MAX, 0.0);
            for cell_east in -1..=1 {
                for cell_north in -1..=1 {
                    let cell = (home_east as i64 + cell_east, home_north as i64 + cell_north);
                    let middle = (
                        (cell.0 as f64 + stand_hash(cell, 1)) * POOL_REED_STAND,
                        (cell.1 as f64 + stand_hash(cell, 2)) * POOL_REED_STAND,
                    );
                    let distance = (middle.0 - east).powi(2) + (middle.1 - north).powi(2);
                    if distance < nearest.0 {
                        nearest = (distance, stand_hash(cell, 3));
                    }
                }
            }
            // and thin in its stand: reed on this share of its samples, moss between
            let sample = (east.floor() as i64, north.floor() as i64);
            reed[row * across + column] =
                nearest.1 < POOL_REED_SHARE && stand_hash(sample, 4) < POOL_REED_THICK;
        }
    }
    reed
}

/// A number from 0 to 1 for a cell of a world lattice and a salt.
fn stand_hash(cell: (i64, i64), salt: u64) -> f64 {
    let mut seed = (cell.0 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (cell.1 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ salt.wrapping_mul(0x1656_67B1_9E37_79F9);
    seed ^= seed >> 31;
    seed = seed.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    seed ^= seed >> 29;
    (seed >> 11) as f64 / ((1u64 << 53) as f64)
}

/// How far round each of the generator's clumps of reeds along the water (`Pieces::reeds`) reed
/// grows, in metres: a patch of the marsh's reed, over what the ground grows. By eye: the
/// drawing's dot is 1.4 m across, and a clump of reed stems spreads wider than a dot.
pub const REED_CLUMP_RADIUS: f64 = 1.7;

/// Which samples of a piece whose north-west corner is `corner` (metres east, metres north) are
/// within `REED_CLUMP_RADIUS` of one of `clumps`: row by row from the north side, as a field's.
pub fn round_the_reeds(clumps: &[(f64, f64)], corner: (f64, f64)) -> Vec<bool> {
    let across = PlantField::ACROSS;
    let mut reed = vec![false; across * across];
    let (west, north) = corner;
    for (east, at_north) in clumps {
        let (column, row) = (east - west, north - at_north);
        let first = |at: f64| (at - REED_CLUMP_RADIUS).ceil().max(0.0) as usize;
        let last = |at: f64| ((at + REED_CLUMP_RADIUS).floor().max(-1.0) + 1.0) as usize;
        for sample_row in first(row)..last(row).min(across) {
            for sample_column in first(column)..last(column).min(across) {
                let (along, down) = (sample_column as f64 - column, sample_row as f64 - row);
                if along * along + down * down <= REED_CLUMP_RADIUS * REED_CLUMP_RADIUS {
                    reed[sample_row * across + sample_column] = true;
                }
            }
        }
    }
    reed
}

/// How much of a drift's reach, out to its edge, its plants thin out over: by eye, so a drift ends in
/// single bushes or tussocks as the drawing's soft patch fades.
pub const DRIFT_EDGE: f64 = 0.3;

/// How far in a drift of plants each sample of a piece whose north-west corner is `corner` (metres
/// east, metres north) is, 0 outside one to 1 a share `DRIFT_EDGE` of the way in from its edge and
/// further in, the most of the `drifts` that reach it: row by row from the north side, as a field's.
pub fn in_the_drifts(drifts: &[Drift], corner: (f64, f64)) -> Vec<f32> {
    let across = PlantField::ACROSS;
    let mut share = vec![0.0_f32; across * across];
    let (west, north) = corner;
    for drift in drifts {
        let (column, row) = (drift.east() - west, north - drift.north());
        let reach = drift.half_length();
        let first = |at: f64| (at - reach).ceil().max(0.0) as usize;
        let last = |at: f64| ((at + reach).floor().max(-1.0) + 1.0) as usize;
        for sample_row in first(row)..last(row).min(across) {
            for sample_column in first(column)..last(column).min(across) {
                let out = drift.reach(west + sample_column as f64, north - sample_row as f64);
                let inside = ((1.0 - out) / DRIFT_EDGE).clamp(0.0, 1.0) as f32;
                let held = &mut share[sample_row * across + sample_column];
                *held = held.max(inside);
            }
        }
    }
    share
}

/// How wide the edge of a drawn path is, in metres: the generator's outline, outside the path's width
/// on each side, which the drawing draws in a darker earth.
pub const PATH_EDGE_WIDTH: f64 = 0.35;

/// Which samples of a piece whose north-west corner is `corner` (metres east, metres north) are on the
/// paths that reach it (`Pieces::paths`), so the grass stops where the drawing's earth does: row by row
/// from the north side, as a field's. A footpath is bare within half its width and its drawn edge
/// (`PATH_EDGE_WIDTH`). A track is bare to the outer edge of its ruts: the strip between them is half a
/// metre wide and the field has a sample a metre, too coarse to grow tufts in it, so it shows the field's
/// drawn ground, as short grass (Pascal 2026-12-13, the ruts' look). A tuft takes its kind from the
/// nearest sample of the field, so the bare strip's edge is the samples' metre steps.
pub fn on_the_path(stretches: &[Stretch], corner: (f64, f64)) -> Vec<bool> {
    from_the_path(stretches, corner)
        .iter()
        .map(|off| *off <= 0.0)
        .collect()
}

/// How far past a path's edge each sample is taken to be on it for `from_the_path`, in metres.
pub const PATH_REACH_PAST: f64 = 1.0;

/// How far off the paths' bare earth (`on_the_path`) each sample of a piece is, in metres, under 0 on it:
/// the nearest of the `stretches` within `PATH_REACH_PAST` of its edge, and more than that where none is.
/// Row by row from the north side, as a field's.
pub fn from_the_path(stretches: &[Stretch], corner: (f64, f64)) -> Vec<f32> {
    let across = PlantField::ACROSS;
    let mut off = vec![f32::MAX; across * across];
    let (west, north) = corner;
    for stretch in stretches {
        let (from, to) = (stretch.from, stretch.to);
        let reach = match stretch.kind.ruts() {
            Some(ruts) => ruts.apart / 2.0 + ruts.width / 2.0 + ruts.edge,
            None => stretch.width() / 2.0 + PATH_EDGE_WIDTH,
        };
        // in the field's columns and rows
        let (from, to) = ((from.0 - west, north - from.1), (to.0 - west, north - to.1));
        let past = reach + PATH_REACH_PAST;
        let (along_column, along_row) = (to.0 - from.0, to.1 - from.1);
        let length_squared = (along_column * along_column + along_row * along_row).max(1e-12);
        let first = |a: f64, b: f64| (a.min(b) - past).ceil().max(0.0) as usize;
        let last = |a: f64, b: f64| ((a.max(b) + past).floor().max(-1.0) + 1.0) as usize;
        for row in first(from.1, to.1)..last(from.1, to.1).min(across) {
            for column in first(from.0, to.0)..last(from.0, to.0).min(across) {
                let (column_off, row_off) = (column as f64 - from.0, row as f64 - from.1);
                let share = ((column_off * along_column + row_off * along_row) / length_squared)
                    .clamp(0.0, 1.0);
                let (across_column, across_row) = (
                    column_off - share * along_column,
                    row_off - share * along_row,
                );
                let here = &mut off[row * across + column];
                *here = here.min((across_column.hypot(across_row) - reach) as f32);
            }
        }
    }
    off
}

/// The form of each row, for the shader.
pub fn forms() -> impl Iterator<Item = Form> {
    ROWS.iter().map(|(.., form)| *form)
}

/// How many tufts a square metre has when every one is drawn. By eye: one every 14 cm.
pub const TUFTS_PER_SQUARE_METRE: f64 = 48.0;

/// How wide a tuft is when every one is drawn, in metres. By eye; with the number above the
/// tufts cover a fifth of the ground seen from above, the rest of the green is the drawing's.
pub const TUFT_WIDTH_METRES: f64 = 0.035;

/// The eye's height over the ground, in metres, from which no small plant is drawn or asked for: the chunk's own
/// picture is the ground there. Pascal's rule (2026-12-20): full detail under about 250 m, grass as a ground texture
/// from 250 to 500 m, past 500 m only the generator's picture. He said 500 might be low, so this is the one number to
/// tune by eye; the plants thin out from half of it to it (`share_at_height`).
pub const NONE_FROM_METRES: f64 = 500.0;

/// The share of the tufts that is drawn with the eye `eye_metres` over the ground: all of them under half of
/// `NONE_FROM_METRES`, none from it, and between them fewer, smoothly, so that the cloud has no edge to see.
pub fn share_at_height(eye_metres: f64) -> f64 {
    let (full, none) = (NONE_FROM_METRES / 2.0, NONE_FROM_METRES);
    let along = ((eye_metres - full) / (none - full)).clamp(0.0, 1.0);
    1.0 - along * along * (3.0 - 2.0 * along)
}

/// How many blocks a chunk has along a side.
pub const BLOCKS_ACROSS: usize = 8;

/// The side of a block, in metres.
pub const BLOCK_SIDE: f64 = Piece::SIDE / BLOCKS_ACROSS as f64;

/// How many tufts a block has room for. The tufts of block `b` (row by row from the north-west,
/// as the field's samples are) are the numbers from `b` times this.
pub fn tufts_in_a_block() -> u32 {
    (TUFTS_PER_SQUARE_METRE * BLOCK_SIDE * BLOCK_SIDE) as u32
}

/// The two numbers a tuft's place is made from: the fractions of the plastic number's sequence
/// (Roberts 2018, "The unreasonable effectiveness of quasirandom sequences"), as the 32 bits a
/// wrapping multiplication keeps. Tuft `n` is at `fract(n * 0.7548...)`, `fract(n * 0.5698...)` of
/// its block, which no first so many leave a hole in.
pub const SPOT_MULTIPLIERS: [u32; 2] = [3_242_174_889, 2_447_445_414];

/// Where tuft `index` of a block is, as shares of the block's side from its west and north
/// sides: what `plants.wgsl` does with the same two numbers.
#[cfg(test)]
pub fn spot(index: u32) -> [f64; 2] {
    SPOT_MULTIPLIERS.map(|multiplier| f64::from(index.wrapping_mul(multiplier)) / 4_294_967_296.0)
}

/// The share of the tufts that is drawn where the screen has `pixels_per_metre`: all of them
/// while a tuft is `Steps::tuft` pixels wide, and from further away as many as are that wide when
/// each is made as much wider.
pub fn kept(pixels_per_metre: f64, steps: &Steps) -> f64 {
    (pixels_per_metre * width_per_pixel(steps)).min(1.0)
}

/// How many of a block's tufts are asked of the GPU: those kept where the block is nearest
/// (`pixels_per_metre` there), or none if its tallest plant is not `thing` pixels tall there.
pub fn asked(tallest_metres: f64, pixels_per_metre: f64, steps: &Steps) -> u32 {
    if tallest_metres <= 0.0 || tallest_metres * pixels_per_metre < steps.thing {
        return 0;
    }
    (kept(pixels_per_metre, steps) * f64::from(tufts_in_a_block())).ceil() as u32
}

/// How a block's tufts are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drawn {
    /// Each its full strip, over ground that is painted first (`near_tuft_main` in `plants.wgsl`).
    Near,
    /// Each its full strip, a pixel painted for the nearest of them alone (`tuft_main`).
    Strips,
    /// Each one triangle.
    Triangles,
}

/// How a block's tufts are drawn: as triangles when its tallest plant is under `plant` pixels tall where the block is
/// nearest, so every tuft on it is too, and as near ones where every tuft there is drawn (`kept`), each as wide as it is.
pub fn drawn_as(tallest_metres: f64, pixels_per_metre: f64, steps: &Steps) -> Drawn {
    if tallest_metres * pixels_per_metre < steps.plant {
        Drawn::Triangles
    } else if kept(pixels_per_metre, steps) >= 1.0 {
        Drawn::Near
    } else {
        Drawn::Strips
    }
}

/// The tufts a frame asks of one block of a chunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Block {
    /// Which block of the chunk, row by row from the north-west.
    pub index: u32,
    /// Its first so many tufts.
    pub tufts: u32,
    pub drawn: Drawn,
}

/// A tuft's width over the least it is drawn at, in metres to the pixel; with no least, a number
/// that keeps every tuft at any scale.
fn width_per_pixel(steps: &Steps) -> f64 {
    if steps.tuft() > 0.0 {
        TUFT_WIDTH_METRES / steps.tuft()
    } else {
        1e30
    }
}

/// What the shader is given with the frame (`View::plants`): the pixels to the metre at a depth
/// of one metre, a tuft's width over the least it is drawn at, and the least height in pixels.
/// Its rule is then, for a tuft `index` of a block's `tufts_in_a_block()` at `depth`:
/// `scale = words[0] / depth`, `kept = min(1, scale * words[1])`, drawn if
/// `index < kept * tufts` and `height * scale >= words[2]`, and `TUFT_WIDTH / kept` wide.
pub fn words(pixels_per_metre_at_one_metre: f64, steps: &Steps) -> [f32; 4] {
    [
        pixels_per_metre_at_one_metre as f32,
        width_per_pixel(steps) as f32,
        steps.thing as f32,
        0.0,
    ]
}

/// What a frame asks of the plants, for `view`'s answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct Counted {
    /// The chunks that draw any, and the blocks of them that do.
    pub chunks: u32,
    pub blocks: u32,
    /// The tufts asked of the GPU: only those that are seen are drawn.
    pub tufts: u64,
    /// Of them, those drawn as one triangle each (`drawn_as`).
    pub as_triangles: u64,
}

impl Counted {
    /// Counts in the blocks of one chunk.
    pub fn add(&mut self, blocks: &[Block]) {
        self.chunks += 1;
        self.blocks += blocks.len() as u32;
        for block in blocks {
            self.tufts += u64::from(block.tufts);
            if block.drawn == Drawn::Triangles {
                self.as_triangles += u64::from(block.tufts);
            }
        }
    }
}

/// Where what grows in a chunk: a sample every metre, as the heights have them, of the ground's
/// height, the height of what grows there (0 for nothing) and the share of flowers. A tuft between
/// four samples has their heights blended, so the grass gets shorter towards a bank and is gone
/// at the water.
#[derive(Debug, Clone, PartialEq)]
pub struct PlantField {
    /// Row by row from the north side: ground, plants, flowers and nothing, as half floats.
    texels: Vec<[u16; 4]>,
    /// The tallest plant of each block, row by row from the north-west; 0 where none grows.
    tallest: [f32; BLOCKS_ACROSS * BLOCKS_ACROSS],
    /// The share of each block's places for tufts that what grows in it uses, the most of its samples'.
    slots: [f32; BLOCKS_ACROSS * BLOCKS_ACROSS],
    /// The forms that grow in it, a bit each (`Form`'s number).
    forms: Looks,
}

impl PlantField {
    /// How many samples there are along a side: both ends are counted.
    pub const ACROSS: usize = Heights::ACROSS;

    /// The field of a chunk on `ground`, where `grows(column, row)` is what grows at a sample; or
    /// `None` if nothing grows anywhere on it. Nothing grows where the ground has no height.
    pub fn of(
        ground: &Ground,
        grows: impl Fn(usize, usize) -> Option<Growth>,
    ) -> Option<PlantField> {
        let mut texels = Vec::with_capacity(PlantField::ACROSS * PlantField::ACROSS);
        let mut tallest = [0.0_f32; BLOCKS_ACROSS * BLOCKS_ACROSS];
        let mut slots = [0.0_f32; BLOCKS_ACROSS * BLOCKS_ACROSS];
        let mut forms = 0;
        let cells = (PlantField::ACROSS - 1) / BLOCKS_ACROSS;
        for row in 0..PlantField::ACROSS {
            for column in 0..PlantField::ACROSS {
                let height = ground.at(column, row);
                let growth = height.and_then(|_| grows(column, row));
                let plants = growth.map_or(0.0, |growth| growth.height as f32);
                let tallest_here = growth.map_or(0.0, |growth| tallest_of(growth) as f32);
                let slots_here = growth.map_or(0.0, slots_of);
                // a sample on the side of two blocks is a corner of cells of both
                for block_row in blocks_of(row, cells) {
                    for block_column in blocks_of(column, cells) {
                        let block = &mut tallest[block_row * BLOCKS_ACROSS + block_column];
                        *block = block.max(tallest_here);
                        let block = &mut slots[block_row * BLOCKS_ACROSS + block_column];
                        *block = block.max(slots_here);
                    }
                }
                forms |= growth.map_or(0, |growth| 1 << ROWS[growth.row].3 as u32);
                texels.push([
                    half_bits(height.unwrap_or(0.0)),
                    half_bits(plants),
                    half_bits(growth.map_or(0.0, |growth| growth.flowers as f32)),
                    // which row, from 1; 0 where nothing grows. Its fraction is a crop's `rows_way`, in
                    // `ROWS_WAY_STEPS` to a row: under a half, so the row still rounds to itself
                    half_bits(growth.map_or(0.0, |growth| {
                        let thinned = if growth.thinned_over_pools {
                            THINNED_OVER_POOLS
                        } else {
                            0
                        };
                        (growth.row as u32 + 1 + thinned) as f32
                            + f32::from(growth.rows_way) / ROWS_WAY_STEPS
                    })),
                ]);
            }
        }
        tallest
            .iter()
            .any(|height| *height > 0.0)
            .then_some(PlantField {
                texels,
                tallest,
                slots,
                forms,
            })
    }

    /// The tallest plant of each block of the chunk, in metres, row by row from the north-west;
    /// 0 for a block nothing grows in.
    pub fn tallest(&self) -> &[f32; BLOCKS_ACROSS * BLOCKS_ACROSS] {
        &self.tallest
    }

    /// The share of each block's places for tufts that are used, row by row as `tallest`.
    pub fn slots(&self) -> &[f32; BLOCKS_ACROSS * BLOCKS_ACROSS] {
        &self.slots
    }

    /// The forms that grow in it, a bit each: the looks its shader must have (`looks.rs`).
    pub fn forms(&self) -> Looks {
        self.forms
    }

    /// The texels as bytes for a texture of `PlantField::ACROSS` squared, four half floats each.
    pub fn bytes(&self) -> &[u8] {
        bytemuck::cast_slice(&self.texels)
    }
}

/// The blocks a sample of row or column `sample` is a corner of a cell of: one, or two where it is on
/// the side between them.
fn blocks_of(sample: usize, cells: usize) -> impl Iterator<Item = usize> {
    let block = (sample / cells).min(BLOCKS_ACROSS - 1);
    let before = (sample.is_multiple_of(cells) && sample > 0 && sample < cells * BLOCKS_ACROSS)
        .then(|| block - 1);
    before.into_iter().chain(std::iter::once(block))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The drawing draws the beds the tiles tell the shaders of: where a sample is well inside a planted bed
    /// (`Grounds::beds`), the drawing there is the colour that bed has (`bed_across` counts it), and where it is
    /// a field's headland, the soil. Asked of the drawing itself, so a field drawn another way is found.
    #[test]
    #[ignore = "lays a map out with the generator and draws its pieces: cargo test -p atrium-map -- --ignored"]
    fn the_drawing_has_the_beds_and_the_headland_the_tiles_tell_of() {
        use atrium_tiles::{Grounds, Layout, TileMap};

        // a field of bulbs with a ditch along it
        let map = TileMap::parse(
            &[
                "bu bu bu bu di bu bu",
                " bu bu bu bu di bu bu",
                "bu bu bu bu di bu bu",
                " bu bu bu bu di bu bu",
                "bu bu bu bu di bu bu",
                " bu bu bu bu di bu bu",
            ]
            .join("\n"),
        )
        .unwrap();
        let pieces = Layout::new(&map, 1).pieces();
        let beds = TileKind::Bulbs.beds().unwrap();
        let (mut in_a_bed, mut bed_right, mut on_soil, mut soil_right) = (0, 0, 0, 0);
        for (piece, _) in pieces.fingerprints() {
            let (Some(svg), Some(grounds)) = (pieces.svg(piece), pieces.grounds(piece)) else {
                continue;
            };
            let picture = crate::rasterise::draw_svg(svg, 1.0).unwrap();
            let pixels_a_metre = f64::from(picture.width) / atrium_tiles::Piece::SIDE;
            let (west, top) = piece.corner();
            let colour = |east: f64, north: f64| {
                let column = ((east - west) * pixels_a_metre) as usize;
                let row = ((top - north) * pixels_a_metre) as usize;
                let at = 4 * (row * picture.width as usize + column);
                [
                    picture.pixels[at],
                    picture.pixels[at + 1],
                    picture.pixels[at + 2],
                ]
            };
            // a height line may cross a place, so near and nearly all
            let near =
                |one: [u8; 3], other: [u8; 3]| (0..3).all(|at| one[at].abs_diff(other[at]) <= 30);
            for row in (4..PlantField::ACROSS - 4).step_by(2) {
                for column in (4..PlantField::ACROSS - 4).step_by(2) {
                    let Some(here) = grounds.beds(column, row) else {
                        continue;
                    };
                    // well inside its part: the same two samples round it
                    let same = (row - 2..=row + 2).all(|row| {
                        (column - 2..=column + 2)
                            .all(|column| grounds.beds(column, row) == Some(here))
                    });
                    if !same {
                        continue;
                    }
                    let (east, north) = (west + column as f64, top - row as f64);
                    if here.planted {
                        let (way_east, way_north) = Grounds::bed_across(here.direction);
                        let count = (east * way_east + north * way_north) / beds.across;
                        // well inside a bed, off the paths between two
                        if (count - count.round()).abs() * beds.across < 1.0 {
                            continue;
                        }
                        in_a_bed += 1;
                        let bed = beds.colours
                            [count.floor().rem_euclid(beds.colours.len() as f64) as usize];
                        bed_right += usize::from(near(colour(east, north), bed));
                    } else {
                        on_soil += 1;
                        soil_right += usize::from(near(colour(east, north), beds.soil));
                    }
                }
            }
        }
        assert!(
            in_a_bed > 200 && on_soil > 50,
            "{in_a_bed} in a bed, {on_soil} on soil"
        );
        assert!(
            bed_right * 100 >= in_a_bed * 95,
            "{bed_right} of {in_a_bed} are their bed's colour"
        );
        assert!(
            soil_right * 100 >= on_soil * 90,
            "{soil_right} of {on_soil} are soil"
        );
    }
    use atrium_tiles::WayKind;

    #[test]
    fn reed_stands_round_a_bogs_pool_within_two_metres_on_the_bog_and_not_all_round() {
        // a pool of 10 m across in the middle of a bog
        let in_a_pool = |column: usize, row: usize| {
            let (east, south) = (column as f64 - 64.0, row as f64 - 64.0);
            east * east + south * south < 25.0
        };
        let reed = round_the_pools(in_a_pool, |_, _| true, (0.0, 0.0));
        let across = PlantField::ACROSS;
        let (mut on_the_bank, mut bank) = (0, 0);
        for row in 0..across {
            for column in 0..across {
                let near = (0..across).any(|other_row| {
                    (0..across).any(|other_column| {
                        in_a_pool(other_column, other_row)
                            && column.abs_diff(other_column).pow(2) + row.abs_diff(other_row).pow(2)
                                <= POOL_REED_WIDTH.pow(2)
                    })
                });
                let here = reed[row * across + column];
                assert!(
                    !(here && in_a_pool(column, row)),
                    "reed in the pool at {column},{row}"
                );
                assert!(!here || near, "reed far from the pool at {column},{row}");
                if near && !in_a_pool(column, row) {
                    bank += 1;
                    on_the_bank += usize::from(here);
                }
            }
        }
        assert!(
            on_the_bank > 0 && on_the_bank < bank,
            "{on_the_bank} of {bank}"
        );
        // none off the bog
        assert!(round_the_pools(in_a_pool, |_, _| false, (0.0, 0.0))
            .iter()
            .all(|reed| !reed));
    }

    #[test]
    fn nothing_grows_within_the_paths_drawn_width_and_its_edge_and_it_grows_just_past_it() {
        // a path running east along the piece's 10th row, from the west side to the east side
        let corner = (0.0, 0.0);
        let path = [Stretch {
            from: (-5.0, -10.0),
            to: (200.0, -10.0),
            kind: WayKind::Footpath,
        }];
        let bare = on_the_path(&path, corner);
        let at = |column: usize, row: usize| bare[row * PlantField::ACROSS + column];
        for column in 0..PlantField::ACROSS {
            assert!(at(column, 10), "on the line at {column}");
            // a metre off the line is within the drawn edge (0.7 + 0.35 m), two metres is not
            assert!(at(column, 9) && at(column, 11));
            assert!(!at(column, 8) && !at(column, 12));
        }
        // a stretch elsewhere leaves this piece alone, and the far end of a stretch is round
        let stretch = |from: (f64, f64), to: (f64, f64)| Stretch {
            from,
            to,
            kind: WayKind::Footpath,
        };
        assert!(
            on_the_path(&[stretch((500.0, -10.0), (600.0, -10.0))], corner)
                .iter()
                .all(|bare| !bare)
        );
        let ending = on_the_path(&[stretch((-5.0, -10.0), (20.0, -10.0))], corner);
        assert!(ending[10 * PlantField::ACROSS + 21] && !ending[10 * PlantField::ACROSS + 22]);
    }

    #[test]
    fn a_track_is_bare_to_the_outer_edge_of_its_ruts_and_where_two_paths_meet_either_keeps_it_bare()
    {
        // a track (3 m) along the line half a metre past the 10th row, so the samples are 0.5, 1.5, 2.5 m
        // off it; and across it a footpath (1.4 m) down the 40th column
        let corner = (0.0, 0.0);
        let along = Stretch {
            from: (-5.0, -10.5),
            to: (200.0, -10.5),
            kind: WayKind::Track,
        };
        let across = Stretch {
            from: (40.0, 5.0),
            to: (40.0, -60.0),
            kind: WayKind::Footpath,
        };
        let at = |bare: &[bool], column: usize, row: usize| bare[row * PlantField::ACROSS + column];
        let track = on_the_path(&[along], corner);
        // the outer edge of a rut is 0.8 + 0.25 + 0.12 = 1.17 m off: 0.5 m off is bare, 1.5 m off grows,
        // nearer than a footpath's verge would (1.05 m) by a sixth of a metre and far nearer than the
        // track's whole width (1.5 m and its edge)
        for column in [0, 20, 100] {
            assert!(at(&track, column, 10) && at(&track, column, 11));
            assert!(
                !at(&track, column, 9) && !at(&track, column, 12),
                "1.5 m off"
            );
        }
        // both: where they meet, what either keeps bare
        let both = on_the_path(&[along, across], corner);
        assert!(at(&both, 40, 30) && at(&both, 41, 30) && !at(&both, 42, 30));
        assert!(at(&both, 20, 10) && !at(&both, 20, 9));
    }

    #[test]
    fn the_margin_is_the_three_metres_of_the_field_along_its_edge_and_not_past_it_nor_off_the_field(
    ) {
        // the field is the samples west of column 10
        let near = near_the_edge(|column, _| column < 10, MARGIN_WIDTH);
        let at = |column: usize| near[20 * PlantField::ACROSS + column];
        assert!(at(9) && at(8) && at(7));
        assert!(!at(6) && !at(3));
        assert!(!at(10) && !at(12));
        // the piece's own side is not an edge: what is past it is not known here
        assert!(!at(0));
    }

    #[test]
    fn grass_grows_on_the_grasslands_reed_in_a_marsh_heather_on_a_heath_marram_on_sand_wheat_on_a_crop_tulips_on_the_bulbs_tussocks_on_a_bog_low_grass_in_an_orchard_sedge_in_a_carr_and_nothing_else_yet(
    ) {
        let grown: Vec<TileKind> = TileKind::ALL
            .into_iter()
            .filter(|kind| growth(*kind).is_some())
            .collect();
        assert_eq!(
            grown,
            [
                TileKind::Pasture,
                TileKind::Meadow,
                TileKind::Hay,
                TileKind::Damp,
                TileKind::Crop,
                TileKind::Bulbs,
                TileKind::Orchard,
                TileKind::Carr,
                TileKind::Heath,
                TileKind::Bog,
                TileKind::Sand,
                TileKind::Marsh,
                TileKind::Dike,
                TileKind::Chalk,
                TileKind::Slate
            ]
        );
        for kind in grown {
            let growth = growth(kind).unwrap();
            assert!(
                (0.05..=1.0).contains(&growth.height) || kind == TileKind::Marsh,
                "{kind:?}"
            );
            assert!((0.0..=0.2).contains(&growth.flowers), "{kind:?}");
        }
        // June's reed is about half its summer height of 2 to 3 m
        let reed = growth(TileKind::Marsh).unwrap();
        assert!((1.0..=2.0).contains(&reed.height));
        assert_eq!(forms().nth(reed.row), Some(Form::Reed));
        // ling stands 30 to 50 cm
        let heather = growth(TileKind::Heath).unwrap();
        assert!((0.3..=0.5).contains(&heather.height));
        assert_eq!(forms().nth(heather.row), Some(Form::Heather));
        // marram stands 60 to 120 cm
        let marram = growth(TileKind::Sand).unwrap();
        assert!((0.6..=1.0).contains(&marram.height));
        assert_eq!(forms().nth(marram.row), Some(Form::Marram));
        // wheat stands 70 to 100 cm
        let wheat = growth(TileKind::Crop).unwrap();
        assert!((0.7..=1.0).contains(&wheat.height));
        assert_eq!(forms().nth(wheat.row), Some(Form::Wheat));
        // a half float holds the way of its drill rows beside its row (`ROWS_WAY_STEPS`)
        assert!(wheat.row + 1 < 16);
        assert!(f32::from(atrium_tiles::Grounds::ROW_DIRECTIONS) <= ROWS_WAY_STEPS / 2.0);
        // tulips stand 40 to 60 cm in the field
        let tulips = growth(TileKind::Bulbs).unwrap();
        assert!((0.4..=0.6).contains(&tulips.height));
        assert_eq!(forms().nth(tulips.row), Some(Form::Tulip));
        // a slufter's salt meadow is a hand high, and is no marsh's reed
        let salt_meadow = salt_meadow(1.0);
        assert!((0.05..=0.15).contains(&salt_meadow.height));
        assert!((0.2..=0.5).contains(&salt_meadow.flowers));
        assert_eq!(super::salt_meadow(0.0).flowers, 0.0);
        assert_eq!(forms().nth(salt_meadow.row), Some(Form::SaltMeadow));
        // a hay field is cut: its stubble is shorter than a grazed pasture, its windrows heaped over both
        assert!(growth(TileKind::Hay).unwrap().height < growth(TileKind::Pasture).unwrap().height);
        assert!(
            tallest_of(growth(TileKind::Hay).unwrap()) > growth(TileKind::Pasture).unwrap().height
        );
        // and a crop's margin is the hay before it is cut
        assert!(crop_margin(MARGIN_FLOWERS).height > 0.5);
        // a row's colour is its kind's in the drawing
        let hay = growth(TileKind::Hay).unwrap().row;
        assert_eq!(colours().nth(hay), Some(TileKind::Hay.colour()));
    }

    #[test]
    fn reed_grows_round_a_clump_and_not_further_and_a_piece_holds_every_clump_that_reaches_it() {
        const { assert!(REED_CLUMP_RADIUS < atrium_tiles::Pieces::REED_MARGIN) };
        let across = PlantField::ACROSS;
        let corner = (128.0, -256.0);
        // a clump 10 m east and 20 m south of the corner, and one just west of the piece
        let reed = round_the_reeds(&[(138.0, -276.0), (127.5, -300.0)], corner);
        let at = |column: usize, row: usize| reed[row * across + column];
        // within 1.7 m: the clump's sample and the eight round it (the diagonals are 1.41 m off), not two metres off
        assert!((9..=11).all(|column| (19..=21).all(|row| at(column, row))));
        assert!(!at(12, 20) && !at(8, 20) && !at(10, 22) && !at(10, 18));
        // half a metre over the west side: the three nearest of the first column and the nearest of the second
        assert!(at(0, 43) && at(0, 44) && at(0, 45) && at(1, 44) && !at(1, 43));
        assert_eq!(reed.iter().filter(|reed| **reed).count(), 9 + 4);
        assert!(round_the_reeds(&[(-50.0, 50.0)], corner)
            .iter()
            .all(|reed| !reed));
    }

    #[test]
    fn any_first_so_many_tufts_are_spread_evenly_over_the_block() {
        assert_eq!(tufts_in_a_block(), 12_288);
        for count in [64_u32, 1000, 12_288] {
            let across = ((f64::from(count) / 16.0).sqrt() as usize).clamp(2, 32);
            let mut cells = vec![0_u32; across * across];
            for index in 0..count {
                let [east, south] = spot(index);
                assert!((0.0..1.0).contains(&east) && (0.0..1.0).contains(&south));
                cells[(south * across as f64) as usize * across
                    + (east * across as f64) as usize] += 1;
            }
            let mean = f64::from(count) / (across * across) as f64;
            let (least, most) = (
                f64::from(*cells.iter().min().unwrap()),
                f64::from(*cells.iter().max().unwrap()),
            );
            assert!(
                least > 0.6 * mean && most < 1.4 * mean,
                "{count} tufts in {across}x{across} cells: {least} to {most} about {mean}"
            );
        }
    }

    #[test]
    fn from_further_away_fewer_tufts_are_drawn_each_as_wide_as_a_thing_is() {
        let steps = Steps::USUAL;
        // close up every tuft: a tuft of 3.5 cm is three pixels at 85.7 pixels to the metre
        assert_eq!(steps.tuft(), 3.0);
        assert_eq!(kept(100.0, &steps), 1.0);
        assert_eq!(kept(steps.tuft() / TUFT_WIDTH_METRES + 0.001, &steps), 1.0);
        // from further away as many as are three pixels wide when each is that much wider
        for pixels_per_metre in [20.0, 5.0, 1.0, 0.2] {
            let kept = kept(pixels_per_metre, &steps);
            let width_on_screen = TUFT_WIDTH_METRES / kept * pixels_per_metre;
            assert!(
                (width_on_screen - steps.tuft()).abs() < 1e-9,
                "{pixels_per_metre}"
            );
        }
        // the ground the tufts cover is the same: their number times their width
        let covered = |pixels_per_metre: f64| {
            let kept = kept(pixels_per_metre, &steps);
            kept * (TUFT_WIDTH_METRES / kept)
        };
        assert!((covered(100.0) - covered(2.0)).abs() < 1e-12);
        // with no steps every tuft is drawn at every scale
        assert_eq!(kept(0.001, &Steps::ALL_IN_FULL), 1.0);
        assert_eq!(asked(0.1, 0.001, &Steps::ALL_IN_FULL), tufts_in_a_block());
        assert_eq!(asked(0.0, 1000.0, &Steps::ALL_IN_FULL), 0);
    }

    #[test]
    fn the_plants_thin_out_between_half_the_height_and_the_height_and_are_none_past_it() {
        assert_eq!(share_at_height(0.0), 1.0);
        assert_eq!(share_at_height(NONE_FROM_METRES / 2.0), 1.0);
        assert_eq!(share_at_height(NONE_FROM_METRES), 0.0);
        assert_eq!(share_at_height(10.0 * NONE_FROM_METRES), 0.0);
        assert!((share_at_height(NONE_FROM_METRES * 0.75) - 0.5).abs() < 1e-12);
        // never more with the eye higher: no step and no rise
        let mut before = 1.0;
        for step in 0..=600 {
            let share = share_at_height(f64::from(step) * 1.0);
            assert!((0.0..=1.0).contains(&share) && share <= before, "{step}");
            before = share;
        }
    }

    #[test]
    fn a_block_asks_for_no_tuft_the_shader_would_not_draw_and_leaves_none_out() {
        let steps = Steps::USUAL;
        let tufts = f64::from(tufts_in_a_block());
        // hay of 0.6 m is a pixel tall at 1.67 pixels to the metre: under that the chunk draws none
        assert_eq!(asked(0.6, 1.6, &steps), 0);
        assert!(asked(0.6, 1.7, &steps) > 0);
        assert_eq!(asked(0.1, 9.9, &steps), 0);
        // what is asked for where the chunk is nearest holds every tuft kept anywhere further on it
        let nearest = 12.0;
        let asked_for = asked(0.6, nearest, &steps);
        for further in [12.0, 9.0, 4.0, 2.0] {
            let [scale_at_one, width_per_pixel, _, _] = words(further, &steps);
            let kept_there = (f64::from(scale_at_one) * f64::from(width_per_pixel)).min(1.0);
            assert!(
                (kept_there * tufts).floor() as u32 <= asked_for,
                "{further}"
            );
        }
        assert_eq!(asked(0.6, 1000.0, &steps), tufts_in_a_block());
    }

    #[test]
    fn a_block_of_carr_alone_asks_for_the_share_of_the_places_its_sedge_uses_and_a_mixed_one_for_all(
    ) {
        // carr west of 16 m, pasture east of it: the first block is carr's (and the sample on its side, both)
        let ground = Ground::from_fn(|_, _| 1.0);
        let field = PlantField::of(&ground, |column, _| {
            growth(if column < 24 {
                TileKind::Carr
            } else {
                TileKind::Pasture
            })
        })
        .unwrap();
        assert_eq!(field.slots()[0], SEDGE_SLOTS as f32);
        assert_eq!(field.slots()[1], 1.0);
        assert_eq!(field.slots()[2], 1.0);
    }

    #[test]
    fn a_block_is_triangles_while_its_tallest_is_under_the_step_and_near_while_every_tuft_is_drawn()
    {
        let steps = Steps {
            plant: 12.0,
            ..Steps::USUAL
        };
        let as_triangles =
            |tallest, scale, steps: &Steps| drawn_as(tallest, scale, steps) == Drawn::Triangles;
        // hay of 0.6 m is 12 pixels tall at 20 pixels to the metre
        assert!(as_triangles(0.6, 19.9, &steps));
        assert!(!as_triangles(0.6, 20.0, &steps));
        // the block's tallest decides: a shorter tuft beside it is as far, so smaller still
        assert!(!as_triangles(1.2, 19.9, &steps));
        // everything in full is never a triangle
        assert!(!as_triangles(0.1, 0.001, &Steps::ALL_IN_FULL));
        // near while a tuft of 3.5 cm is as wide as the least it is drawn at, two pixels here
        let all_from = steps.tuft() / TUFT_WIDTH_METRES;
        assert_eq!(drawn_as(0.6, all_from + 0.1, &steps), Drawn::Near);
        assert_eq!(drawn_as(0.6, all_from - 0.1, &steps), Drawn::Strips);
    }

    #[test]
    fn a_trunk_is_known_as_far_as_its_reach_and_from_past_the_chunks_side() {
        let across = Heights::ACROSS;
        // a trunk 10 m east and 20 m south of the corner, and one 2 m west of the chunk
        let closeness =
            trunk_closeness((100.0, 500.0), [(110.0, 480.0), (98.0, 450.0)].into_iter());
        let at = |column: usize, row: usize| closeness[row * across + column];
        assert_eq!(at(10, 20), 1.0);
        assert!((at(12, 20) - 0.5).abs() < 1e-6);
        assert_eq!(at(14, 20), 0.0);
        assert_eq!(at(30, 30), 0.0);
        // the neighbour's trunk reaches over the side, and no further than its reach
        assert!((at(0, 50) - 0.5).abs() < 1e-6);
        assert_eq!(at(2, 50), 0.0);
        // a trunk a long way off the chunk marks nothing
        assert!(trunk_closeness((0.0, 0.0), [(-900.0, 900.0)].into_iter())
            .iter()
            .all(|closeness| *closeness == 0.0));
    }

    /// The shader makes a pasture's tufts and flowers from its own numbers, over the field's grazed grass: a block that
    /// told only the grass's height would ask for none from where they are still seen.
    #[test]
    fn a_pastures_block_is_as_tall_as_its_tufts_and_flowers_and_no_other_kinds_changes() {
        let ground = Ground::from_fn(|_, _| 1.0);
        let tallest = |kind| {
            let field = PlantField::of(&ground, |_, _| growth(kind)).unwrap();
            f64::from(field.tallest()[0])
        };
        assert!((tallest(TileKind::Pasture) - PASTURE_TUFT_HEIGHT).abs() < 1e-6);
        const { assert!(PASTURE_FLOWER_HEIGHT <= PASTURE_TUFT_HEIGHT) };
        // a dike's are a pasture's, longer on its slope
        assert!((tallest(TileKind::Dike) - 1.45 * PASTURE_TUFT_HEIGHT).abs() < 1e-6);
        // an orchard's grass is grazed as a pasture's, tufts and all
        assert!((tallest(TileKind::Orchard) - PASTURE_TUFT_HEIGHT).abs() < 1e-6);
        let meadow = growth(TileKind::Meadow).unwrap().height;
        assert!((tallest(TileKind::Meadow) - meadow).abs() < 1e-6);
    }

    #[test]
    fn a_field_holds_what_grows_at_each_sample_and_is_none_where_nothing_grows() {
        let ground = Ground::from_fn(|column, _| if column == 0 { f32::NAN } else { 1.5 });
        let hay = Growth {
            rows_way: 0,
            row: 2,
            height: 0.6,
            flowers: 0.03,
            thinned_over_pools: false,
        };
        assert_eq!(PlantField::of(&ground, |_, _| None), None);
        let field = PlantField::of(&ground, |column, _| (column < 64).then_some(hay)).unwrap();
        // the blocks of the west half have hay, and the first east of it too: the sample on
        // their shared side is a corner of its cells; the rest have nothing
        for (block, tallest) in field.tallest().iter().enumerate() {
            let column = block % BLOCKS_ACROSS;
            assert_eq!(*tallest > 0.0, column < 4, "block {block}");
        }
        assert!((field.tallest()[0] - 0.6).abs() < 1e-3);
        assert_eq!(
            field.bytes().len(),
            PlantField::ACROSS * PlantField::ACROSS * 8
        );
        let texel = |column: usize, row: usize| field.texels[row * PlantField::ACROSS + column];
        // no height, no plants, though the rule says hay
        assert_eq!(texel(0, 5), [0, 0, 0, 0]);
        assert_eq!(
            texel(10, 5),
            [
                half_bits(1.5),
                half_bits(0.6),
                half_bits(0.03),
                half_bits(3.0)
            ]
        );
        assert_eq!(texel(100, 5), [half_bits(1.5), 0, 0, 0]);
    }
}
