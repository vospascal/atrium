//! What the plants' shader (`plants.wgsl`) is given from Rust: its constants, written in front of
//! it, so that a number `plants.rs` tests is the number in the shader.

use std::fmt::Write as _;

use atrium_tiles::{Grounds, Piece, TileKind};

use crate::chunks::INNER_UV;
use crate::plants;

/// The constants the plants' shader reads, as WGSL.
pub fn constants() -> String {
    let mut text = crate::looks::constants();
    let [east, south] = plants::SPOT_MULTIPLIERS;
    let pasture = plants::growth(TileKind::Pasture).expect("a pasture grows grass");
    let downland = plants::growth(TileKind::Chalk).expect("chalk grows grass");
    let meadow = plants::growth(TileKind::Meadow).expect("a meadow grows grass");
    let numbers = [
        // how wide a tuft is when all are drawn, and the sides of a chunk and of a block of it
        ("TUFT_WIDTH", plants::TUFT_WIDTH_METRES),
        ("CHUNK_SIDE", Piece::SIDE),
        ("BLOCK_SIDE", plants::BLOCK_SIDE),
        // where the chunk's picture has the chunk
        ("PICTURE_MIN", f64::from(INNER_UV[0])),
        ("PICTURE_SPAN", f64::from(INNER_UV[2] - INNER_UV[0])),
        // the share of flowers of a crop field's margin
        ("MARGIN_FLOWERS", plants::MARGIN_FLOWERS),
        // the way of a crop's drill rows, and how the plant field carries it beside its row
        ("ROW_DIRECTIONS", f64::from(Grounds::ROW_DIRECTIONS)),
        ("ROWS_WAY_STEPS", f64::from(plants::ROWS_WAY_STEPS)),
        // how far from a tramline's middle a crop's field tells the distance, in metres
        ("TRAMLINE_TOLD", Grounds::TRAMLINE_TOLD),
        // the two wheel tracks of a tramline
        ("TRAMLINE_TRACKS", plants::TRAMLINE_TRACKS),
        ("TRACK_WIDTH", plants::TRACK_WIDTH),
        // a pasture's grazed grass, the tufts left in it and its flowers, tall and low
        ("GORSE_HEIGHT", plants::GORSE_HEIGHT),
        ("SEDGE_SLOTS", plants::SEDGE_SLOTS),
        ("PASTURE_HEIGHT", pasture.height),
        ("PASTURE_TUFT_HEIGHT", plants::PASTURE_TUFT_HEIGHT),
        ("RUSH_HEIGHT", plants::RUSH_HEIGHT),
        ("PASTURE_FLOWER_HEIGHT", plants::PASTURE_FLOWER_HEIGHT),
        ("PASTURE_DAISY_HEIGHT", plants::PASTURE_DAISY_HEIGHT),
        ("PASTURE_LILAC_HEIGHT", plants::PASTURE_LILAC_HEIGHT),
        // chalk downland's sward, its rank tufts and its flowers
        ("DOWNLAND_HEIGHT", downland.height),
        ("DOWNLAND_TUFT_HEIGHT", plants::DOWNLAND_TUFT_HEIGHT),
        ("DOWNLAND_THYME_HEIGHT", plants::DOWNLAND_THYME_HEIGHT),
        ("DOWNLAND_FLOWER_HEIGHT", plants::DOWNLAND_FLOWER_HEIGHT),
        // a flower meadow's grass
        ("MEADOW_HEIGHT", meadow.height),
    ];
    for (name, value) in numbers {
        let _ = writeln!(text, "const {name}: f32 = {value:?};");
    }
    let _ = writeln!(
        text,
        "const THINNED_OVER_POOLS: i32 = {};",
        plants::THINNED_OVER_POOLS
    );
    text.push_str(&plants::bed_constants());
    text.push_str(&plants::hay_constants());
    text.push_str(&plants::orchard_constants());
    let counts = [
        // how many tufts a block has room for, and the blocks along a chunk's side
        ("TUFTS_IN_A_BLOCK", plants::tufts_in_a_block()),
        ("BLOCKS_ACROSS", plants::BLOCKS_ACROSS as u32),
        // the row of the orchard's grass, which is a pasture's with its own tones and flowers
        (
            "ORCHARD_ROW",
            plants::growth(TileKind::Orchard)
                .expect("an orchard grows grass")
                .row as u32,
        ),
        // and the tufts one workgroup makes
        ("TUFTS_IN_A_JOB", crate::tufts_gpu::TUFTS_IN_A_JOB),
        ("JOBS_IN_A_ROW", crate::tufts_gpu::JOBS_IN_A_ROW),
        // the points a tuft is drawn with, in full and far
        ("TUFT_VERTICES", crate::tufts_gpu::TUFT_VERTICES),
        ("TRIANGLE_VERTICES", crate::tufts_gpu::TRIANGLE_VERTICES),
        // the two numbers a tuft's place is made from (`plants::spot`)
        ("SPOT_EAST", east),
        ("SPOT_SOUTH", south),
    ];
    for (name, value) in counts {
        let _ = writeln!(text, "const {name}: u32 = {value}u;");
    }
    // the colour of what grows in each row of the kinds that grow something
    let colours: Vec<String> = plants::colours()
        .map(|colour| {
            let [red, green, blue] = colour.map(|byte| f64::from(byte) / 255.0);
            format!("vec3<f32>({red:?}, {green:?}, {blue:?})")
        })
        .collect();
    let _ = writeln!(
        text,
        "const ROW_COLOURS: array<vec3<f32>, {}> = array<vec3<f32>, {}>({});",
        colours.len(),
        colours.len(),
        colours.join(", ")
    );
    // the form of each row (`plants::Form`), and the number of each form
    let forms: Vec<String> = plants::forms()
        .map(|form| format!("{}u", form as u32))
        .collect();
    let _ = writeln!(
        text,
        "const ROW_FORMS: array<u32, {}> = array<u32, {}>({});",
        forms.len(),
        forms.len(),
        forms.join(", ")
    );
    for (name, form) in [
        ("GRASS", plants::Form::Grass),
        ("REED", plants::Form::Reed),
        ("RUSHY", plants::Form::Rushy),
        ("HEATHER", plants::Form::Heather),
        ("MARRAM", plants::Form::Marram),
        ("WHEAT", plants::Form::Wheat),
        ("BOG", plants::Form::Bog),
        ("TULIP", plants::Form::Tulip),
        ("SALT_MEADOW", plants::Form::SaltMeadow),
        ("PASTURE", plants::Form::Pasture),
        ("DOWNLAND", plants::Form::Downland),
        ("CLIFF_TURF", plants::Form::CliffTurf),
        ("HAY", plants::Form::Hay),
        ("SEDGE", plants::Form::Sedge),
        ("DIKE", plants::Form::Dike),
        ("WILDFLOWER", plants::Form::Wildflower),
    ] {
        let _ = writeln!(text, "const {name}: u32 = {}u;", form as u32);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_constants_are_the_numbers_of_the_rule() {
        let text = constants();
        assert!(
            text.contains("const TUFTS_IN_A_BLOCK: u32 = 12288u;"),
            "{text}"
        );
        assert!(text.contains("const BLOCKS_ACROSS: u32 = 8u;"), "{text}");
        assert!(
            text.contains("const ROW_COLOURS: array<vec3<f32>, 18> = "),
            "{text}"
        );
        assert!(text.contains("const TUFT_WIDTH: f32 = 0.035;"), "{text}");
        assert!(
            text.contains("const ROW_FORMS: array<u32, 18> = "),
            "{text}"
        );
        assert!(text.contains("const REED: u32 = 1u;"), "{text}");
        assert!(text.contains("const RUSHY: u32 = 2u;"), "{text}");
        assert!(text.contains("const HEATHER: u32 = 3u;"), "{text}");
        assert!(text.contains("const MARRAM: u32 = 4u;"), "{text}");
        assert!(text.contains("const WHEAT: u32 = 5u;"), "{text}");
        assert!(text.contains("const TULIP: u32 = 7u;"), "{text}");
        assert!(text.contains("const SALT_MEADOW: u32 = 8u;"), "{text}");
        assert!(text.contains("const TRAMLINE_TOLD: f32 = 4.0;"), "{text}");
        assert!(text.contains("const CHUNK_SIDE: f32 = 128.0;"), "{text}");
        assert!(
            text.contains("const SPOT_EAST: u32 = 3242174889u;"),
            "{text}"
        );
    }
}
