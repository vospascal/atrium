//! The shader of the map with the living water in it. The physics of the water is in `waves.rs`
//! as numbers; the shader is text. This puts the numbers into the text, in front of the
//! water's own shader (`water.wgsl`), so that there is one place for each of them and a wave
//! on the screen is as long and as fast as the tests of `waves.rs` say.

use std::fmt::Write;

use crate::chunks::INNER_UV;
use crate::water_field::{WaterField, MARGIN_METRES};
use crate::waves;
use crate::wind::Wind;
use atrium_tiles::Heights;

/// How many intervals the tables of the swell have, which are evenly spaced in the square root of the depth.
pub const TABLE_STEPS: usize = 64;

/// How many intervals the table of ripples has, which are evenly spaced in the logarithm of the fetch.
pub const RIPPLE_STEPS: usize = 16;

/// A number as a WGSL float: always with a point or an exponent, or it would be an integer.
pub(crate) fn float(value: f64) -> String {
    let text = format!("{:?}", value as f32);
    if text.contains(['.', 'e']) {
        text
    } else {
        format!("{text}.0")
    }
}

/// The constants the water's shader reads, as WGSL: the ones that are the same for every wind.
pub fn constants() -> String {
    let mut text = crate::looks::constants();
    let mut constant = |name: &str, value: f64| {
        let _ = writeln!(text, "const {name}: f32 = {};", float(value));
    };
    // the tint's deepest depth (the generator's sea floor) and the deepest depth of the wave tables
    constant("SEA_FLOOR", waves::SEA_FLOOR_METRES);
    constant("TABLE_DEPTH", waves::TABLE_DEPTH_METRES);
    constant("WAVES_IN_A_STORM", waves::WAVES_IN_A_STORM);
    // how far into each water the mouth's blend of the two reaches (the sea share's width is twice this)
    constant("MOUTH_BLEND", crate::water_field::MOUTH_BLEND_METRES as f64);
    constant("BREAKER_INDEX", waves::BREAKER_INDEX);
    constant("FOAM_LIFETIME", waves::FOAM_LIFETIME_SECONDS);
    constant("RESIDUAL_FOAM", waves::RESIDUAL_FOAM_SECONDS);
    // the windows of time back up the current the generator says how shallow the bed was in
    constant("UPSTREAM_SOONEST", atrium_tiles::UPSTREAM_AGES[0]);
    constant("UPSTREAM_LATER", atrium_tiles::UPSTREAM_AGES[1]);
    // the sea the generator solved the sea's current for, and the least the bed holds it back by
    // (`sea_current.rs`; the tides it was solved at are the map's, in the uniform)
    constant("CURRENT_WAVE_HEIGHT", atrium_tiles::CURRENT_WAVE_HEIGHT);
    constant(
        "CURRENT_LEAST_STIRRING",
        atrium_tiles::CURRENT_LEAST_STIRRING,
    );
    constant("GRAVITY", waves::GRAVITY);
    // how fast the surface goes with the wind, as a share of it
    constant("CURRENT_SHARE", waves::WIND_CURRENT_FRACTION);
    constant("RIPPLE_REACH", waves::RIPPLE_REACH_METRES);
    constant("ONSET", waves::ONSET_METRES_PER_SECOND);
    constant(
        "CURRENT_TABLE_MOST",
        crate::wave_current::CURRENT_TABLE_MOST,
    );
    // how far the water of the field reaches past the generator's own shore: its fill and half a texel
    constant("FIELD_MARGIN", crate::water_field::FILL_METRES as f64 + 0.5);
    // how much light the sea takes out each metre, which decides how much of the sand shows through
    constant(
        "LIGHT_FALLS_PER_METRE",
        crate::clarity::LIGHT_FALLS_PER_METRE,
    );
    constant(
        "FLOW_FOLLOWED_AT",
        waves::FLOW_FOLLOWED_AT_METRES_PER_SECOND,
    );
    // where the chunk's picture has the chunk and where its field has its first sample
    constant("INNER_MIN", f64::from(INNER_UV[0]));
    constant("INNER_SPAN", f64::from(INNER_UV[2] - INNER_UV[0]));
    // the colour of a meadow in the drawing, which ground grown over with grass it does not have is
    // greened towards, and of the concrete round a lighthouse's foot (`landmarks`)
    let meadow = atrium_tiles::TileKind::Meadow.colour();
    constant("MEADOW_RED", f64::from(meadow[0]));
    constant("MEADOW_GREEN", f64::from(meadow[1]));
    constant("MEADOW_BLUE", f64::from(meadow[2]));
    // the colour of a pasture in the drawing, which a bulb field's bank is
    let pasture = atrium_tiles::TileKind::Pasture.colour();
    constant("PASTURE_RED", f64::from(pasture[0]));
    constant("PASTURE_GREEN", f64::from(pasture[1]));
    constant("PASTURE_BLUE", f64::from(pasture[2]));
    // a crop's ground (`Ground::with_crop`)
    constant("CROP_SAMPLE", f64::from(crate::ground::CROP_SAMPLE));
    constant("CROP_HARVESTED", f64::from(crate::ground::CROP_HARVESTED));
    constant(
        "ROW_DIRECTIONS",
        f64::from(atrium_tiles::Grounds::ROW_DIRECTIONS),
    );
    let concrete = crate::landmarks::FOOTING_COLOUR;
    constant("FOOTING_RED", f64::from(concrete[0]));
    constant("FOOTING_GREEN", f64::from(concrete[1]));
    constant("FOOTING_BLUE", f64::from(concrete[2]));
    // a crop's tramlines: the ground's mesh says how far each point is from one's middle, as a share of this, and
    // its two wheel tracks are bare soil (`plants`)
    constant("TRAMLINE_TOLD", atrium_tiles::Grounds::TRAMLINE_TOLD);
    constant("TRAMLINE_TRACKS", crate::plants::TRAMLINE_TRACKS);
    constant("TRACK_WIDTH", crate::plants::TRACK_WIDTH);
    let soil = crate::plants::SOIL_COLOUR;
    constant("SOIL_RED", f64::from(soil[0]));
    constant("SOIL_GREEN", f64::from(soil[1]));
    constant("SOIL_BLUE", f64::from(soil[2]));
    // the bare soil of a bulb field's headland and paths (the tiles' `Beds::soil`)
    let bed_soil = atrium_tiles::TileKind::Bulbs
        .beds()
        .expect("a bulb field lies in beds")
        .soil;
    constant("BED_SOIL_RED", f64::from(bed_soil[0]));
    constant("BED_SOIL_GREEN", f64::from(bed_soil[1]));
    constant("BED_SOIL_BLUE", f64::from(bed_soil[2]));
    // how tall a bulb field's tulips stand: a bed's shadow on the path beside it is that tall a block's
    constant(
        "TULIPS_HEIGHT",
        crate::plants::growth(atrium_tiles::TileKind::Bulbs).map_or(0.0, |tulips| tulips.height),
    );
    // the ripples the waves leave in the sand of the beach (`sand.rs`)
    let ripple = crate::sand::wave_ripple();
    constant("WAVE_RIPPLE_LENGTH", ripple.length);
    constant("WAVE_RIPPLE_HEIGHT", ripple.height);
    // and the ripples the wind makes in dry sand
    let ripple = crate::sand::wind_ripple();
    constant("DRY_RIPPLE_LENGTH", ripple.length);
    constant("DRY_RIPPLE_HEIGHT", ripple.height);
    constant("DRY_RIPPLE_STOSS", ripple.stoss);
    // the rocks of the cliffs' faces (`rock.rs`), and the debug view that shows what the shader is given of them
    text.push_str(&crate::rock::constants());
    text.push_str(&crate::slate_stone::constants());
    let _ = writeln!(
        text,
        "const DEBUG_ROCK: u32 = {}u;",
        crate::debug_view::DebugView::Rock.index()
    );
    let _ = writeln!(text, "const TABLE_STEPS: i32 = {TABLE_STEPS};");
    let _ = writeln!(text, "const RIPPLE_STEPS: i32 = {RIPPLE_STEPS};");
    // the table of how much a current against the waves raises them (`wave_current.rs`)
    let _ = writeln!(
        text,
        "const CURRENT_STEPS: i32 = {};",
        crate::wave_current::CURRENT_STEPS
    );
    let _ = writeln!(text, "const CURRENT_VECS: i32 = {CURRENT_VECS};");

    // the field: its texels a side, the chunk's metres a side, and the margin of the neighbours' round them
    let _ = writeln!(text, "const DATA_ACROSS: i32 = {};", WaterField::ACROSS);
    let _ = writeln!(text, "const DATA_CELLS: i32 = {};", Heights::ACROSS - 1);
    let _ = writeln!(text, "const DATA_MARGIN: i32 = {MARGIN_METRES};");
    // the colour of sand in the drawing, which the bed a falling tide uncovers is drawn in, wet (`tide.rs`)
    let [red, green, blue] = atrium_tiles::TileKind::Sand
        .colour()
        .map(|channel| f64::from(channel) / 255.0);
    let _ = writeln!(
        text,
        "const SAND_COLOUR: vec3<f32> = vec3<f32>({}, {}, {});",
        float(red),
        float(green),
        float(blue)
    );
    // what the sea does at a steep shore (`steep_shore.rs`)
    text.push_str(&crate::steep_shore::constants());
    // and how it looks in a strong wind (`storm.rs`)
    text.push_str(&crate::storm::constants());
    // the look: how many numbers, and a function for each (`look.rs`)
    text.push_str(&crate::plants::bed_constants());
    text.push_str(&crate::plants::hay_constants());
    text.push_str(&crate::plants::orchard_constants());
    text.push_str(&crate::look::WATER.wgsl());
    text
}

/// How many `vec4`s of numbers the shader reads of the wind: the wind itself, the sea it
/// raises, how much of a storm it is (`storm::words`), the four tables (each `TABLE_STEPS + 1` numbers, so 17 `vec4`s with a spare slot) and
/// the table of the waves on a current.
pub const WIND_VECS: usize = 3 + 4 * TABLE_VECS + CURRENT_VECS;

/// The `vec4`s the table of the waves on a current takes: `CURRENT_STEPS + 1` currents at each of the
/// `TABLE_STEPS + 1` depths.
const CURRENT_VECS: usize =
    ((TABLE_STEPS + 1) * (crate::wave_current::CURRENT_STEPS + 1)).div_ceil(4);

/// The `vec4`s of the world before the look: the wind's, then one that says where the grid of the
/// shelter is (`Shelter::place`), which the renderer writes when it uploads a shelter, then the map's tides of
/// the sea's current (`tides`), then one for the coast: in x whether any ground of the map is slate, off which
/// the white water lies in patches among the rocks. A shader with every look has slate's code on every map, so
/// this is told and not compiled in.
pub const WORLD_VECS: usize = WIND_VECS + 1 + TIDES_VECS + 1;

/// The `vec4`s the tides of the sea's current take: the three of the current square to the shore and the one
/// its bar's crest dries at, then the four of the current along the shore.
pub const TIDES_VECS: usize = 2;

/// The map's tides of the sea's current as the shader reads them (`TIDES_VECS`).
pub fn tides(tides: &atrium_tiles::CurrentTides) -> [[f32; 4]; TIDES_VECS] {
    let [high, middle, low] = tides.square.map(|fall| fall as f32);
    [
        [high, middle, low, tides.gone as f32],
        tides.angled.map(|fall| fall as f32),
    ]
}

/// The `vec4`s of the whole uniform: the wind's numbers, the shelter's place, then the look's (`look.rs`).
pub fn uniform_vecs() -> usize {
    WORLD_VECS + crate::look::WATER.schema().len()
}

/// The `vec4`s a table of 65 numbers takes.
const TABLE_VECS: usize = (TABLE_STEPS + 1).div_ceil(4);

/// Everything the shader knows of the wind and the sea, as the numbers of a uniform buffer (`WaterWorld` in
/// `water.wgsl`), made from the physics of `waves.rs`, with the swell of a storm `days_since_storm` ago. A change
/// of wind or of the storm's days is a new one of these written over the old: no pipeline and no texture changes
/// with it.
///
/// - `wind`: its speed, the direction it goes in (east, north), and the speed of the surface
///   current it drives;
/// - `sea`: the height and period of the sea the wind raises on the coast's fetch for its
///   direction with the storm's swell (`waves::with_swell`), the length of a stretch of its crests that break
///   together, and the fetch;
/// - the travel time of that wave to the shore up a beach of slope 1, its wavelength and its
///   shoaling coefficient at the depths of the tables (to `TABLE_DEPTH_METRES`), and the ripples at the fetches of the ripple table (height,
///   wavelength, group speed, cover);
/// - how much higher the wave is on a current against it, at those depths and the currents of
///   `wave_current.rs`, depth after depth.
pub fn world(wind: Wind, days_since_storm: Option<u32>) -> Vec<[f32; 4]> {
    let speed = wind.speed();
    let [east, north] = wind.towards();
    let fetch = waves::sea_fetch(wind.bearing_degrees());
    let sea = waves::with_swell(
        waves::sea_state(speed, fetch),
        waves::storm_swell(days_since_storm),
    );
    let mut words = Vec::with_capacity(WIND_VECS);
    words.push([
        speed as f32,
        east as f32,
        north as f32,
        (speed * waves::WIND_CURRENT_FRACTION) as f32,
    ]);
    let sea_words = [
        sea.height as f32,
        sea.period as f32,
        waves::crest_stretch(sea.period) as f32,
        fetch as f32,
    ];
    words.push(sea_words);
    words.push(crate::storm::words(speed));
    let mut table = |values: &[f64]| {
        for chunk in values.chunks(4) {
            let mut word = [0.0f32; 4];
            for (slot, value) in word.iter_mut().zip(chunk) {
                *slot = *value as f32;
            }
            words.push(word);
        }
    };
    table(&waves::travel_time_table(TABLE_STEPS, sea.period));
    table(&waves::wavelength_table(TABLE_STEPS, sea.period));
    table(&waves::shoaling_table(TABLE_STEPS, sea.period));
    for ripples in waves::ripple_table(speed, RIPPLE_STEPS) {
        words.push([
            ripples.height as f32,
            ripples.wavelength as f32,
            ripples.group_speed as f32,
            ripples.cover as f32,
        ]);
    }
    let raised = crate::wave_current::height_table(TABLE_STEPS, sea.period);
    for chunk in raised.chunks(4) {
        let mut word = [0.0f32; 4];
        for (slot, value) in word.iter_mut().zip(chunk) {
            *slot = *value as f32;
        }
        words.push(word);
    }
    debug_assert_eq!(words.len(), WIND_VECS);
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_written_as_floats_whatever_they_are() {
        assert_eq!(float(5.0), "5.0");
        assert_eq!(float(0.0766), "0.0766");
        assert_eq!(float(-1.0), "-1.0");
        assert_eq!(float(0.0), "0.0");
        assert!(float(1.0e-7).contains('e'));
    }

    #[test]
    fn the_shaders_constants_are_the_physics_numbers() {
        let text = constants();
        assert!(text.contains("const SEA_FLOOR: f32 = 2.5;"));
        assert!(text.contains("const BREAKER_INDEX: f32 = 0.78;"));
        assert!(text.contains(&format!(
            "const RIPPLE_REACH: f32 = {};",
            float(waves::RIPPLE_REACH_METRES)
        )));
        assert!(text.contains("const TABLE_STEPS: i32 = 64;"));
        assert!(text.contains("const RIPPLE_STEPS: i32 = 16;"));
        // the ripples in sand are the sizes of `sand.rs`
        assert!(text.contains(&format!(
            "const WAVE_RIPPLE_LENGTH: f32 = {};",
            float(crate::sand::wave_ripple().length)
        )));
        assert!(text.contains("const DRY_RIPPLE_LENGTH: f32 = 0.1;"));
        // nothing about the wind is written into the text: it is a uniform
        for name in ["WIND", "SWELL", "MARK_DRIFT", "PERIOD"] {
            assert!(!text.contains(name), "{name}");
        }
    }

    #[test]
    fn the_world_is_the_wind_the_sea_and_four_tables_of_one_size_whatever_the_wind() {
        for wind in [
            Wind::default(),
            Wind::new(0.0, 0.0).unwrap(),
            Wind::new(17.0, 90.0).unwrap(),
            Wind::new(30.0, 270.0).unwrap(),
        ] {
            let words = world(wind, None);
            assert_eq!(words.len(), WIND_VECS);
            assert!(
                words.iter().flatten().all(|number| number.is_finite()),
                "{wind}"
            );
        }
    }

    #[test]
    fn a_storm_leaves_a_swell_that_raises_the_sea_and_settles_over_the_days() {
        let wind = Wind::new(4.0, 225.0).unwrap();
        let calm = world(wind, None)[1][0];
        let heights: Vec<f32> = [0, 1, 2, 7]
            .map(|days| world(wind, Some(days))[1][0])
            .to_vec();
        // the day it passes a metre and a half of swell over the breeze's sea, then less each day, gone by a week
        assert!(heights[0] > 1.5 && heights[0] < 1.6, "{heights:?}");
        assert!(heights[0] > heights[1] && heights[1] > heights[2] && heights[2] > calm);
        assert_eq!(heights[3], calm);
        // and its period is the swell's more than the breeze's
        assert!(world(wind, Some(0))[1][1] > 7.0);
    }

    #[test]
    fn the_worlds_numbers_are_the_physics_of_the_wind() {
        let wind = Wind::new(8.0, 225.0).unwrap();
        let words = world(wind, None);
        // speed, direction, the surface current
        assert_eq!(words[0][0], 8.0);
        assert!((words[0][1] - 0.5f32.sqrt()).abs() < 1e-6);
        assert!((words[0][3] - 0.24).abs() < 1e-6);
        // the sea of the south west's fetch
        let sea = waves::sea_state(8.0, waves::sea_fetch(225.0));
        assert_eq!(words[1][0], sea.height as f32);
        assert_eq!(words[1][1], sea.period as f32);
        assert_eq!(words[1][3], 150_000.0);
        assert_eq!(words[1][2], waves::crest_stretch(sea.period) as f32);
        // and how much of a storm the wind is
        assert_eq!(words[2], crate::storm::words(8.0));
        // the travel time table starts at the shore with none and ends at the tables' deepest depth
        assert_eq!(words[3][0], 0.0);
        let last = TABLE_STEPS;
        assert_eq!(
            words[3 + last / 4][last % 4],
            waves::GENERATORS_BEACH.travel_time(waves::TABLE_DEPTH_METRES, sea.period) as f32
        );
        // the ripple table's first entry is a metre's fetch and its last the reach's
        let ripples = 3 + 3 * TABLE_VECS;
        assert_eq!(words[ripples][3], waves::ripples(8.0, 1.0).cover as f32);
        assert_eq!(
            words[ripples + RIPPLE_STEPS][1],
            waves::ripples(8.0, waves::RIPPLE_REACH_METRES).wavelength as f32
        );
    }

    #[test]
    fn a_change_of_wind_changes_numbers_and_nothing_that_is_a_shape() {
        let calm = world(Wind::new(0.0, 225.0).unwrap(), None);
        let gale = world(Wind::new(17.0, 225.0).unwrap(), None);
        assert_ne!(calm, gale);
        assert_eq!(calm.len(), gale.len());
        // no wind, no waves
        assert_eq!(calm[1][0], 0.0);
        assert!(gale[1][0] > 1.0);
        // and glassy: no ripple covers the water
        assert!(calm[3 + 3 * TABLE_VECS..3 + 4 * TABLE_VECS]
            .iter()
            .all(|word| word[3] == 0.0));
    }
}
