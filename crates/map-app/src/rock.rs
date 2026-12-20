//! The bare rock of a cliff, drawn as a face (Pascal 2026-12-19): where a kind's ground is steeper than turf holds
//! (`TileKind::bare_from`), the ground's shader paints it from the world's position and height (`rock_ground` in
//! `water.wgsl`), not from the chunk's picture, which is a top view at a pixel a metre: on a face of 75 degrees a
//! metre of mesh rises 3.7 m, and anything that changes with height has to be computed there, never sampled.
//!
//! What differs between one rock and another is here, one `Rock` each, and written in front of the shader as a
//! table (`constants`): how its beds lie (their dip and the way they dip), its bands of harder stone in them (their
//! heights and thicknesses, how they break into nodules and into stretches), its joints (how far apart), and the height
//! of the splash zone at its foot. Its colours are choices of the eye and are keys of
//! `water.look` under the rock's name (`chalk_face`, `chalk_flint`, ...), read by the shader's `rock_palette`. What
//! the brow is, the soil over the face and how far down its stain runs, is the generator's shape of the brow
//! (`crates/tiles`, `layout/height/cliff.rs`) read as slopes, and checked against the cliff the generator makes
//! (`the_chalk_cliffs_soil_spans_about_a_metre_and_a_half_and_it_has_a_foot`).
//!
//! Chalk and slate are the rocks. Another is a `Rock` in `ROCKS` (the mesh's byte has room for one more), its kind's
//! `bare_from`, its keys in `water.look` and a case of `rock_palette`.

use std::fmt::Write;

use atrium_tiles::TileKind;

/// The steepest slope, either way and in each direction, the mesh carries to the shader (`gradient_byte`): steeper
/// than any face the generator makes (75 degrees, 3.73).
pub const GRADIENT_MOST: f64 = 4.0;

/// How far the cliff's foot stands over the water at most, in metres: the generator's foot rises at 1 in 10 over
/// its width, 4 m along a straight shore and up to 15 m in a bay (the tiles' `height/foot.rs`, chalk's `foot` and
/// `bay_foot`), so to 1.5 m at a bay's head, and ground of a rock under this that is near the sea and not bare is
/// the foot. 1.6 m: over the widest foot's top.
pub const FOOT_UNDER: f32 = 1.6;
/// How near the sea ground of a rock must be to be its cliff's foot, in metres: the foot is up to 15 m wide in a
/// bay, and the field's sea ends at the drawing's shore, which a sample of the foot may lie a little past.
pub const FOOT_SEA_REACH: usize = 17;
/// How far past a cliff's foot the shore is its foot too, in samples: the samples of the sea beside the foot's last,
/// so no triangle of the mesh between the foot and the shore is the drawing's ground.
pub const FOOT_SHORE_REACH: usize = 2;

/// From what slope, rise over run, the ground is the face when its height is measured (`Ground::with_rock`): steeper
/// than 45 degrees, so the brow's rounding and the foot are not, and the generator's face of 75 degrees is.
pub const FACE_SLOPE: f64 = 1.0;
/// How far up or down a face its height is looked for, in metres along the ground: more than any cliff's face is
/// across (100 m at 75 degrees is 27 m).
pub const FACE_REACH: usize = 120;
/// How far round a sample of a rock the slopes are summed for the way its face looks, in samples (`Ground::with_rock`):
/// a face at a slant to the samples is a staircase of them, its steps a few samples long, each turned to one of their
/// ways by up to 45 degrees, which the light drew as strips down the face (Pascal 2026-12-19, "wood poles"). Seven
/// samples across take in a step of a face at one in six to the samples; by eye on `chalk-cliff-tiles`.
pub const FACE_WAY_REACH: usize = 3;
/// The metres one step of a face's height stands for in the byte the mesh carries (`rock_byte`): six bits of it, so
/// up to 126 m, over the highest cliff the generator makes.
pub const FACE_HEIGHT_UNIT: f64 = 2.0;
/// How many rocks the byte has room for: two bits, the rock's number from 1 (0 is no rock).
const ROCK_NUMBERS: usize = 3;

/// The byte the mesh carries of a rock and its face: the rock's number (1 for the first of `ROCKS`, 0 for none) in
/// its low two bits and the height of the face the sample is on (from its foot to its brow, `Ground::with_rock`) in
/// its high six, in steps of `FACE_HEIGHT_UNIT`. The shader reads it whole for each triangle (`rock_ground`).
pub fn rock_byte(number: u8, face_height: f64) -> u8 {
    if number == 0 {
        return 0;
    }
    let steps = (face_height / FACE_HEIGHT_UNIT).round().clamp(0.0, 63.0) as u8;
    number | (steps << 2)
}

/// A band of harder stone in a rock's beds: at what height of the beds it lies and how thick it is, in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Band {
    pub height: f64,
    pub thickness: f64,
}

/// A rock whose bare ground the ground's shader draws as a face.
pub struct Rock {
    /// The kind of ground whose bare ground it is.
    pub kind: TileKind,
    /// How steeply its beds dip from level, in degrees, and the way they dip down towards, in degrees
    /// counter-clockwise from east.
    pub dip_degrees: f64,
    pub dip_towards_degrees: f64,
    /// Its bands, by the height of the beds, lowest first: from well under the sea to well over the highest cliff
    /// so that the dip never runs the face out of them, or over one repeat (`bands_repeat`).
    pub bands: fn() -> Vec<Band>,
    /// How long a nodule of a band is along it, in metres, and how much of a band is gaps between them.
    pub nodule_length: f64,
    pub nodule_gaps: f64,
    /// Over how many metres a band runs on and then breaks off, and how much of its length it is there: a seam is
    /// semi-continuous.
    pub seam_stretch: f64,
    pub seam_present: f64,
    /// How far apart its joints are on average, in metres: the re-entrants between its buttresses, upright.
    pub joint_spacing: f64,
    /// Down to what slope of the brow the soil caps the face, and from what slope under that the face is the face,
    /// rise over run (the brow's slope runs from the bare slope at the turf's edge to the face's): the soil's wash
    /// stains the brow's rounding between the two, and from the second on the face's fall lines are straight.
    pub soil_until_slope: f64,
    pub face_from_slope: f64,
    /// How high the splash zone's algae or lichens stain the face over the water, in metres.
    pub splash_height: f64,
    /// Over how many metres of the beds its bands repeat, or 0 where `bands` covers every height there is: beds that
    /// dip steeply cross the map's whole width in their heights, more than one list of bands can hold.
    pub bands_repeat: f64,
    /// Whether its cliff has a foot of shingle at the sea (`Cliff::foot` of its kind in `crates/tiles`): chalk's
    /// has, slate's wall stands in the water.
    pub foot: bool,
}

/// The rocks, in the order of the numbers the mesh carries: the first is 1 (0 is no rock).
pub const ROCKS: [Rock; 2] = [CHALK, SLATE];
const _: () = assert!(
    ROCKS.len() <= ROCK_NUMBERS,
    "the mesh's byte has room for three rocks"
);

/// Chalk, as the cliffs of Kent and Sussex (`docs/chalk-coast-figures.md`).
const CHALK: Rock = Rock {
    kind: TileKind::Chalk,
    // about 1 degree at Thanet and Folkestone (GCR28, measured), so its bands are level to the eye; the way is by
    // eye, as no map gives one way for the whole coast
    dip_degrees: 1.0,
    dip_towards_degrees: 45.0,
    bands: chalk_bands,
    // a flint nodule is a few to some tens of centimetres long, in a row with gaps (the seams are "nodular and
    // tabular", BGS Lexicon); by eye
    nodule_length: 0.35,
    nodule_gaps: 0.3,
    // "semi-continuous" seams (BGS Lexicon, Seaford Chalk), which from a few hundred metres are "thin grey dotted
    // lines" (`docs/coast-look-references.md`, P): stretches of a few metres, by eye
    seam_stretch: 3.0,
    seam_present: 0.6,
    // no spacing in metres is published (figures, section 4); on photographs the face is a row of rounded buttresses
    // 0.3 to 0.6 times the cliff's height apart, 30 to 60 m at Fan Bay's 100 m, with shallow gullies 0.15 to 0.3 times
    // it apart (P): a cell of 28 m makes both. Dover's main set is upright (205 to 210 degrees, vertical: Middlemiss
    // 1983 in GCR28), so they stand upright
    joint_spacing: 28.0,
    // about 1.5 m of calcareous downwash caps the chalk at Dover (GCR28, measured), which on the generator's brow is
    // from the turf's edge to a slope of 2.1 (measured on its cliff, the test below); the rounding under that ends at
    // about 3.3, some 4 m further down, where the face is nearly its 3.73 (tan 75 degrees, the generator's)
    soil_until_slope: 2.1,
    face_from_slope: 3.3,
    // the splash zone's orange, brown and black algae (JNCC 2008, "Intertidal Chalk"), a green-brown band standing 3
    // to 7 m over the shingle at Haven Brow, 5 to 10 per cent of the height (P): the middle
    splash_height: 5.0,
    // its bands are nearly level, so the heights of `chalk_bands` hold every one
    bands_repeat: 0.0,
    foot: true,
};

/// Slate, as the killas of the Cornish north coast (`docs/cornwall-coast-figures.md`, F, and
/// `docs/coast-look-references.md` section 7, P): a wall of 12 m standing in the sea under a slope of 45 degrees.
const SLATE: Rock = Rock {
    kind: TileKind::Slate,
    // "steep ribs and slabs along the bedding, tilted at 40 to 70 degrees" on Pentire and the Rumps (P): the
    // middle; Tintagel's beds "dip generally west" (F, section 3). No measured dip is published for Pentire, Botallack
    // or Porthcurno (F)
    dip_degrees: 55.0,
    dip_towards_degrees: 180.0,
    bands: slate_bands,
    // a bed of harder sandstone or siltstone in the slate is a lens some metres long, nearly continuous; by eye
    nodule_length: 6.0,
    nodule_gaps: 0.1,
    seam_stretch: 25.0,
    seam_present: 0.8,
    // no spacing of joints is published for slate (F, section 3); a wall of 12 m has no buttresses (`RELIEF_FROM` in
    // `water.wgsl`), so this only sets how far apart its rills' cells are: as chalk's
    joint_spacing: 28.0,
    // the slope over the wall is grown over to 1.25 (`kinds/slate.rs`); the thin soil of the slope (shillet, "thin
    // soil on the two hills' western flanks", F) caps the wall's top down to a slope of 1.6, and from 3 on the wall
    // is its face (the generator's wall is 3.73); by eye on `slate-bluff-tiles`'s debug view
    soil_until_slope: 1.6,
    face_from_slope: 3.0,
    // the whole splash and lichen zone stands tens of metres up cliffs on very exposed coasts (JNCC, F section 2), and
    // every slate shore is the exposed one (`kinds/slate.rs`): the black band and the orange lichen over it reach
    // most of the 12 m wall, the grey over it (on photographs: dark at the water, orange flecks on the ledges, pale
    // grey higher, P). The height of each band is not published (F): by eye, three quarters of the wall
    splash_height: 9.0,
    // its beds dip at 55 degrees, so their heights run over the whole map
    bands_repeat: SLATE_BANDS_REPEAT,
    // "no beach foot: the rock runs into the water" (`kinds/slate.rs`)
    foot: false,
};

/// The rock whose bare ground a kind has, if it has one, and its number on the mesh (1 for the first of `ROCKS`).
pub fn rock_of(kind: TileKind) -> Option<(u8, &'static Rock)> {
    ROCKS
        .iter()
        .enumerate()
        .find(|(_, rock)| rock.kind == kind)
        .map(|(index, rock)| (index as u8 + 1, rock))
}

/// The heights of the beds the chalk's bands are at, lowest first. Measured spacings within a group: 3.7 m (the
/// Exceat and Buckle bands) and 2 m (the two Cuckmere bands over the Seven Sisters band), GCR23. No mean spacing of
/// a formation is published, and Kent has far fewer bands than Sussex, with Dover's lower chalk poor in flint
/// (GCR23): so the bands come in groups of up to four with plain chalk between (gaps of 7 to 16 m, by eye), and in
/// the lowest 30 m of the beds (by eye: the lower third of Dover's 100 m) a group is one band and the gaps are wider.
/// Thicknesses from the logs: a tabular flint about 75 mm, bands of over 150 mm and zones of 300 mm (GCR23); the
/// share of each is by eye.
fn chalk_bands() -> Vec<Band> {
    const WITHIN_GROUP: [f64; 2] = [2.0, 3.7];
    const THICKNESSES: [f64; 3] = [0.075, 0.15, 0.3];
    const POOR_BELOW: f64 = 30.0;
    const LOWEST: f64 = -60.0;
    const HIGHEST: f64 = 230.0;
    let mut random = Lcg(CHALK_SEED);
    let mut bands = Vec::new();
    let mut height = LOWEST;
    while height < HIGHEST {
        let poor = height < POOR_BELOW;
        let in_group = if poor { 1 } else { 1 + random.below(4) };
        let mut at = height;
        for band in 0..in_group {
            if band > 0 {
                at += WITHIN_GROUP[random.below(2)];
            }
            // a thin tabular flint, a band, or a zone: one in four, two in four, one in four
            let thickness = THICKNESSES[[0, 1, 1, 2][random.below(4)]];
            bands.push(Band {
                height: at,
                thickness,
            });
        }
        let (least, most) = if poor { (12.0, 22.0) } else { (7.0, 16.0) };
        height = at + least + (most - least) * random.unit();
    }
    bands
}

/// The seed of the chalk's bands: any number, kept so the cliff is the same every time.
const CHALK_SEED: u64 = 0x5eaf_0f1e;

/// Over how many metres of the beds the slate's bands repeat: long enough that no repeat is seen on a wall (beds of a
/// few metres each), and not a whole number of their spacings.
const SLATE_BANDS_REPEAT: f64 = 47.3;

/// The beds of harder sandstone and siltstone in the slate, over one repeat (`SLATE_BANDS_REPEAT`): the Trevose
/// Slate and its neighbours are slates with thin siltstones and sandstones (F, section 2: "slates, siliceous
/// sandstones"), whose thicknesses and spacings no source gives, so by eye: a bed 0.1 to 0.4 m thick every 0.8 to
/// 3 m.
fn slate_bands() -> Vec<Band> {
    let mut random = Lcg(SLATE_SEED);
    let mut bands = Vec::new();
    let mut height = random.unit();
    while height < SLATE_BANDS_REPEAT - 0.8 {
        bands.push(Band {
            height,
            thickness: 0.1 + 0.3 * random.unit(),
        });
        height += 0.8 + 2.2 * random.unit();
    }
    bands
}

/// The seed of the slate's beds: any number, kept so the cliff is the same every time.
const SLATE_SEED: u64 = 0x51a7_e0b5;

/// A small generator of numbers that are the same every time (Knuth's MMIX constants).
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }

    /// From 0 to 1.
    fn unit(&mut self) -> f64 {
        self.next() as f64 / f64::from(1u32 << 31)
    }

    /// A whole number under `count`.
    fn below(&mut self, count: usize) -> usize {
        (self.next() % count as u64) as usize
    }
}

/// One way of a slope, rise over run, as the byte the mesh carries: 127 is level, and from 0 to 254 it runs over
/// `GRADIENT_MOST` either way, so level is exact.
pub fn gradient_byte(slope: f64) -> u8 {
    (127.0 + slope.clamp(-GRADIENT_MOST, GRADIENT_MOST) * 127.0 / GRADIENT_MOST).round() as u8
}

/// The slope a byte of `gradient_byte` stands for, as the shader reads it (`rock_gradient` in `water.wgsl`).
fn slope_of_byte(byte: u8) -> f64 {
    (f64::from(byte) - 127.0) * GRADIENT_MOST / 127.0
}

/// The steepness, rise over run, of the slope whose two ways are these bytes of `gradient_byte`.
pub fn slope_of_bytes(east: u8, north: u8) -> f64 {
    slope_of_byte(east).hypot(slope_of_byte(north))
}

fn float(value: f64) -> String {
    let text = format!("{:?}", value as f32);
    if text.contains(['.', 'e']) {
        text
    } else {
        format!("{text}.0")
    }
}

/// The rocks as WGSL constants, written in front of the ground's shader: `ROCKS`, a `RockBeds` each (the struct is
/// `water.wgsl`'s), and `ROCK_BANDS`, every rock's bands one after the other.
pub fn constants() -> String {
    let mut text = String::new();
    let _ = writeln!(
        text,
        "const ROCK_GRADIENT_MOST: f32 = {};",
        float(GRADIENT_MOST)
    );
    let mut bands = Vec::new();
    let mut rocks = Vec::new();
    for rock in &ROCKS {
        let first = bands.len();
        bands.extend((rock.bands)());
        let dip = rock.dip_degrees.to_radians();
        let towards = rock.dip_towards_degrees.to_radians();
        let bare = rock
            .kind
            .bare_from()
            .expect("a rock is the bare ground of a kind that has a slope it is bare from");
        let words = |values: [f64; 4]| format!("vec4<f32>({})", values.map(float).join(", "));
        rocks.push(format!(
            "RockBeds({}, {}, {}, {})",
            words([dip.cos(), dip.sin(), towards.cos(), towards.sin()]),
            words([
                first as f64,
                (bands.len() - first) as f64,
                rock.nodule_length,
                rock.nodule_gaps
            ]),
            words([
                rock.seam_stretch,
                rock.seam_present,
                rock.joint_spacing,
                rock.bands_repeat
            ]),
            words([
                bare,
                rock.soil_until_slope,
                rock.face_from_slope,
                rock.splash_height
            ]),
        ));
    }
    let _ = writeln!(text, "const ROCK_COUNT: i32 = {};", rocks.len());
    let _ = writeln!(
        text,
        "const ROCK_FACE_UNIT: f32 = {};",
        float(FACE_HEIGHT_UNIT)
    );
    let _ = writeln!(
        text,
        "const ROCKS: array<RockBeds, {}> = array<RockBeds, {}>({});",
        rocks.len(),
        rocks.len(),
        rocks.join(", ")
    );
    let _ = writeln!(
        text,
        "const ROCK_BANDS: array<vec2<f32>, {}> = array<vec2<f32>, {}>({});",
        bands.len(),
        bands.len(),
        bands
            .iter()
            .map(|band| format!(
                "vec2<f32>({}, {})",
                float(band.height),
                float(band.thickness)
            ))
            .collect::<Vec<_>>()
            .join(", ")
    );
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_level_slope_is_exact_on_the_mesh_and_a_face_within_two_hundredths() {
        assert_eq!(gradient_byte(0.0), 127);
        assert_eq!(slope_of_byte(gradient_byte(0.0)), 0.0);
        for slope in [-3.732, -1.0, 0.4, 1.0, 2.1, 3.732] {
            let carried = slope_of_byte(gradient_byte(slope));
            assert!((carried - slope).abs() < 0.02, "{slope}: {carried}");
        }
        // steeper than the most is the most, either way
        assert_eq!(gradient_byte(9.0), 254);
        assert_eq!(gradient_byte(-9.0), 0);
    }

    #[test]
    fn every_kind_with_bare_ground_has_a_rock_of_its_own_and_no_other_kind_has_one() {
        assert_eq!(rock_of(TileKind::Chalk).map(|(number, _)| number), Some(1));
        assert_eq!(rock_of(TileKind::Slate).map(|(number, _)| number), Some(2));
        for kind in TileKind::ALL {
            // every kind that has a slope it is bare from has a rock to draw its face
            assert_eq!(
                rock_of(kind).is_some(),
                kind.bare_from().is_some(),
                "{}",
                kind.name()
            );
        }
    }

    #[test]
    fn the_chalk_s_bands_are_in_groups_at_the_measured_spacings_with_plain_chalk_between() {
        let bands = chalk_bands();
        assert!(bands.first().unwrap().height <= -50.0);
        assert!(bands.last().unwrap().height >= 200.0);
        for pair in bands.windows(2) {
            let spacing = pair[1].height - pair[0].height;
            // within a group 2 m or 3.7 m (GCR23), between groups 7 m or more
            assert!(
                (spacing - 2.0).abs() < 1e-9 || (spacing - 3.7).abs() < 1e-9 || spacing >= 7.0,
                "{spacing} at {}",
                pair[0].height
            );
        }
        for band in &bands {
            assert!([0.075, 0.15, 0.3].contains(&band.thickness));
        }
        // fewer bands a metre in the lower 30 m of the beds than above (Dover's lower chalk is poor in flint), and
        // on a 100 m face groups and not an even ladder: some gaps of 7 m and more between them
        let count = |from: f64, to: f64| {
            bands
                .iter()
                .filter(|band| (from..to).contains(&band.height))
                .count() as f64
        };
        let (lower, upper) = (count(0.0, 30.0) / 30.0, count(30.0, 110.0) / 80.0);
        assert!(lower < upper, "{lower} {upper}");
        let on_the_face: Vec<_> = bands
            .iter()
            .filter(|band| (0.0..100.0).contains(&band.height))
            .collect();
        assert!(
            (8..=30).contains(&on_the_face.len()),
            "{}",
            on_the_face.len()
        );
        let groups = on_the_face
            .windows(2)
            .filter(|pair| pair[1].height - pair[0].height >= 7.0)
            .count();
        assert!(groups >= 5, "{groups}");
        // and on a bluff of 16 m at least one band
        assert!(count(0.4, 16.0) >= 1.0);
    }

    /// The brow of the chalk cliff the generator makes, as the mesh is given it: the soil band, from the turf's edge
    /// (the bare slope) down to `soil_until_slope`, spans about the 1.5 m of downwash measured at Dover (GCR28), and
    /// the cliff has a foot of shingle along its sea.
    #[test]
    #[ignore = "makes the chalk cliff's map, slow in a debug build: cargo test -p atrium-map --release -- --ignored"]
    fn the_chalk_cliffs_soil_spans_about_a_metre_and_a_half_and_it_has_a_foot() {
        use crate::bench::scenario::{self, Scene};
        use atrium_tiles::Heights;
        let scenarios = scenario::load_all(&crate::bench::scenarios_directory()).unwrap();
        let cliff = scenarios
            .iter()
            .find(|scenario| scenario.name == "chalk-cliff-tiles")
            .unwrap();
        let Scene::Tiles { map, seed } = &cliff.scene else {
            panic!("a tiles scenario")
        };
        let staged = crate::bench::tiles::staged(map, *seed).unwrap();
        let chalk = &ROCKS[0];
        let bare = TileKind::Chalk.bare_from().unwrap();
        let (mut drops, mut feet) = (Vec::new(), 0usize);
        let across = Heights::ACROSS;
        for (_, chunk) in &staged.chunks {
            let ground = &chunk.land.heights;
            for row in 0..across {
                for column in 0..across {
                    feet += usize::from(ground.cliff_foot(column, row));
                    let (Some(height), slope) = (ground.at(column, row), ground.slope(column, row))
                    else {
                        continue;
                    };
                    // on the brow's soil, well over the splash zone (the face's toe passes the same slopes)
                    if ground.rock(column, row)[0] & 3 == 0
                        || !(bare..chalk.soil_until_slope).contains(&slope)
                        || f64::from(height) < chalk.splash_height + 10.0
                    {
                        continue;
                    }
                    // how far under the turf's edge: the nearest sample of turf, within 4 m
                    let reach = 4isize;
                    let edge = (-reach..=reach)
                        .flat_map(|up| (-reach..=reach).map(move |side| (side, up)))
                        .filter_map(|(side, up)| {
                            let (near_column, near_row) = (
                                usize::try_from(column as isize + side).ok()?,
                                usize::try_from(row as isize + up).ok()?,
                            );
                            let near_height = ground.at(near_column, near_row)?;
                            (near_column < across
                                && near_row < across
                                && ground.slope(near_column, near_row) <= bare)
                                .then_some(((side * side + up * up), near_height))
                        })
                        .min_by_key(|(distance, _)| *distance);
                    if let Some((_, edge_height)) = edge {
                        drops.push(f64::from(edge_height - height));
                    }
                }
            }
        }
        assert!(drops.len() > 100, "{} samples of soil", drops.len());
        drops.sort_by(f64::total_cmp);
        let at = |share: f64| drops[((drops.len() - 1) as f64 * share) as usize];
        // the band reaches about 1.4 m under the turf's edge (slope 1 to 2.1 on the generator's brow), and a sample of
        // turf may be a metre past the edge, a little higher
        let (middle, deep) = (at(0.5), at(0.95));
        assert!(
            (1.0..2.4).contains(&deep),
            "middle {middle}, deepest {deep}"
        );
        assert!(middle < deep, "middle {middle}, deepest {deep}");
        // a foot along the two sides of the headland that meet the sea, a sample or more wide
        assert!(feet > 300, "{feet} samples of the foot");
    }

    #[test]
    fn the_constants_hold_every_rock_and_every_band() {
        let text = constants();
        let bands: usize = ROCKS.iter().map(|rock| (rock.bands)().len()).sum();
        assert!(text.contains(&format!("array<vec2<f32>, {bands}>")));
        assert!(text.contains(&format!("const ROCK_COUNT: i32 = {};", ROCKS.len())));
        // chalk's dip of a degree, as its cosine and sine
        assert!(text.contains("RockBeds(vec4<f32>(0.9998477, 0.017452406"));
        // slate's of 55 degrees, and its beds' repeat after its joints' spacing
        let dip = 55f64.to_radians();
        assert!(text.contains(&format!(
            "RockBeds(vec4<f32>({}, {}",
            float(dip.cos()),
            float(dip.sin())
        )));
        assert!(text.contains(&format!("{}, {})", float(28.0), float(SLATE_BANDS_REPEAT))));
    }

    /// The slate's beds over one repeat: each within it, lowest first, 0.1 to 0.4 m thick and 0.8 to 3 m apart, and
    /// the last far enough under the repeat's end that the first of the next is no nearer than the spacing allows.
    #[test]
    fn the_slate_s_beds_lie_within_a_repeat_at_their_spacings() {
        let bands = slate_bands();
        assert!(bands.len() > 15, "{}", bands.len());
        assert!(bands[0].height >= 0.0);
        for pair in bands.windows(2) {
            let spacing = pair[1].height - pair[0].height;
            assert!((0.8..=3.0).contains(&spacing), "{spacing}");
        }
        for band in &bands {
            assert!((0.1..=0.4).contains(&band.thickness));
        }
        let across_the_end = bands[0].height + SLATE_BANDS_REPEAT - bands.last().unwrap().height;
        assert!((0.8..=4.0).contains(&across_the_end), "{across_the_end}");
    }

    /// Which pixels of a picture of the `rock` debug view by the midday sun are a face: grey-white, or white going red
    /// over a joint; not the turf's green, the soil's brown, the foot's orange, the grey of no rock or the warm paper
    /// round the map.
    fn face_pixels(debug: &crate::image::Image) -> Vec<bool> {
        debug
            .pixels
            .chunks_exact(4)
            .map(|pixel| {
                let [red, green, blue] = [pixel[0], pixel[1], pixel[2]].map(i32::from);
                red > 200 && (green - blue).abs() <= 4 && (red - green <= 4 || green < red - 20)
            })
            .collect()
    }

    /// The upright strips of a face that stand out from the face either side as a post or a plank would: two or more
    /// columns side by side of the picture whose face pixels (at least `TALL` of them) are mostly (`MOSTLY`) darker or
    /// lighter than the face either side by more than `STANDS_OUT`, where the face `BESIDE` pixels to the left and to
    /// the right of each is one face: each side so against the other at most `BESIDE_AT_MOST`. The tone of a side is
    /// the median of its pixels in its column. Calibrated on the pictures before the change (the bluff's three slabs
    /// and the cliff's dark strips at 9, 14 and 19 at 960 by 600, found at five of the six) and after it (none); with
    /// each side's own tone (a corner of a lit face and a shaded one is no post) checked again by drawing the faces
    /// with their way unsmoothed and their light in hard steps, as before the change: strips on both chalk and both
    /// slate scenarios at 9 or 19. Returns each strip's first and last column.
    fn posts_and_planks(picture: &crate::image::Image, face: &[bool]) -> Vec<(u32, u32)> {
        const TALL: usize = 30;
        const STANDS_OUT: f32 = 0.25;
        const BESIDE: u32 = 6;
        const MOSTLY: f32 = 0.5;
        const BESIDE_AT_MOST: f32 = 0.3;
        let width = picture.width;
        let grey = |x: u32, y: u32| {
            let at = ((y * width + x) * 4) as usize;
            let [red, green, blue] =
                [0, 1, 2].map(|channel| f32::from(picture.pixels[at + channel]));
            (0.299 * red + 0.587 * green + 0.114 * blue) / 255.0
        };
        let columns: Vec<Vec<f32>> = (0..width)
            .map(|x| {
                (0..picture.height)
                    .filter(|y| face[(y * width + x) as usize])
                    .map(|y| grey(x, y))
                    .collect()
            })
            .collect();
        let stands_out = |x: u32| {
            let here = &columns[x as usize];
            let (left, right) = (
                &columns[(x - BESIDE) as usize],
                &columns[(x + BESIDE) as usize],
            );
            if here.len() < TALL || left.len() < TALL / 2 || right.len() < TALL / 2 {
                return false;
            }
            let median = |values: &[f32]| {
                let mut sorted = values.to_vec();
                sorted.sort_by(f32::total_cmp);
                sorted[sorted.len() / 2]
            };
            let (left_tone, right_tone) = (median(left), median(right));
            // how much of `values` is darker than `tone` by more than `STANDS_OUT` (`way` -1), or lighter (1)
            let share = |values: &[f32], tone: f32, way: f32| {
                values
                    .iter()
                    .filter(|value| (**value / tone - 1.0) * way > STANDS_OUT)
                    .count() as f32
                    / values.len() as f32
            };
            // the face either side is one face (each side mostly within the other's tone, so not the corner of a
            // lit face and a shaded one), and the strip stands out from both
            [-1.0, 1.0].into_iter().any(|way| {
                share(here, left_tone, way) >= MOSTLY
                    && share(here, right_tone, way) >= MOSTLY
                    && share(left, right_tone, way) <= BESIDE_AT_MOST
                    && share(right, left_tone, way) <= BESIDE_AT_MOST
            })
        };
        let mut strips: Vec<(u32, u32)> = Vec::new();
        for x in (BESIDE..width - BESIDE).filter(|x| stands_out(*x)) {
            match strips.last_mut() {
                Some((_, last)) if *last + 1 == x => *last = x,
                _ => strips.push((x, x)),
            }
        }
        strips.retain(|(first, last)| last > first);
        strips
    }

    /// A face of rock has no posts, planks or poles standing in it (Pascal 2026-12-19, on dark slabs on the chalk
    /// bluff: "the chalk cliffs don't have these wood poles or any poles or any of that"; it holds for every rock): on
    /// the chalk and the slate scenarios, from their own view, close and from above, at 9, 14 and 19, no upright strip
    /// of a face is darker or lighter than the face either side of it most of the way down (`posts_and_planks`).
    /// The face's colours by height (its low colour, the brow's stain, the splash zone) are its colour throughout:
    /// they are level bands of the world, which a wall turning away from the eye shows as an upright strip (the
    /// slate's black at the water, along a bay's side), and a post runs down a face, which only its light and its
    /// marks can draw.
    #[test]
    #[ignore = "needs a GPU adapter: cargo test -p atrium-map -- --ignored"]
    fn a_face_of_rock_has_no_posts_or_planks_standing_in_it_at_any_hour() {
        use crate::bench::{headless_or_loud_skip, scenario, scenarios_directory};
        use crate::debug_view::DebugView;
        // the size `posts_and_planks` is calibrated at
        let Some(mut show) = headless_or_loud_skip((960, 600)) else {
            return;
        };
        let defaults = crate::look::WATER.defaults();
        let mut one_colour = serde_json::Map::new();
        for (rock, by_height) in [
            ("chalk", ["lower", "stain", "splash_dark", "splash_green"]),
            ("slate", ["lower", "stain", "splash_dark", "splash_lichen"]),
        ] {
            let face = defaults.colour(&format!("{rock}_face"));
            for key in by_height {
                one_colour.insert(format!("{rock}_{key}"), serde_json::json!(face));
            }
        }
        show.set_look(std::sync::Arc::new(
            defaults.with_changes(&one_colour).unwrap(),
        ));
        let scenarios = scenario::load_all(&scenarios_directory()).unwrap();
        let views = [
            ("chalk-cliff-tiles", None),
            (
                "chalk-cliff-tiles",
                Some("view=110,-170,150 tilt=68 turn=50"),
            ),
            ("chalk-cliff-tiles", Some("view=110,-170,480 tilt=0 turn=0")),
            ("chalk-bluff-tiles", None),
            ("chalk-bluff-tiles", Some("view=120,-95,90 tilt=55 turn=60")),
            ("chalk-bluff-tiles", Some("view=120,-95,260 tilt=0 turn=0")),
            ("slate-bluff-tiles", None),
            ("slate-bluff-tiles", Some("view=120,-95,90 tilt=55 turn=60")),
            ("slate-bluff-tiles", Some("view=120,-95,260 tilt=0 turn=0")),
            ("slate-headland-tiles", None),
            (
                "slate-headland-tiles",
                Some("view=150,-175,130 tilt=60 turn=20"),
            ),
            (
                "slate-headland-tiles",
                Some("view=170,-170,420 tilt=0 turn=0"),
            ),
        ];
        let scenario = |name: &str, hour: f64, camera: Option<&str>| {
            let scenario = scenarios
                .iter()
                .find(|scenario| scenario.name == name)
                .unwrap();
            scenario.clone().seen(Some(hour), camera).unwrap()
        };
        let mut found = Vec::new();
        let mut faces = 0;
        for (name, camera) in views {
            // where the faces are, by the midday sun, whose light tints the debug view least
            let midday = scenario(name, 14.0, camera);
            show.load(&midday).unwrap();
            show.set_debug(DebugView::Rock);
            let face = face_pixels(&show.picture(midday.times[0], midday.wind).unwrap());
            show.set_debug(DebugView::Off);
            faces += face.iter().filter(|pixel| **pixel).count();
            for hour in [9.0, 14.0, 19.0] {
                let seen = scenario(name, hour, camera);
                show.load(&seen).unwrap();
                let picture = show.picture(seen.times[0], seen.wind).unwrap();
                let strips = posts_and_planks(&picture, &face);
                if !strips.is_empty() {
                    found.push(format!("{name} {camera:?} at {hour}: columns {strips:?}"));
                }
            }
        }
        assert!(faces > 100_000, "only {faces} pixels of faces");
        assert!(found.is_empty(), "posts or planks: {found:#?}");
    }
}
