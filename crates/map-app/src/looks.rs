//! Which looks a piece of land has. The ground's shader and the tufts' hold the look of every kind of land, and a
//! pixel of plain pasture pays for the heath, the dike and the tulips in them though it draws none. So a shader is
//! built with a number that says which looks are in it (`LOOKS`, an `override` of the WGSL), what is not is left out
//! by the GPU's compiler, and a chunk is drawn with a version that has its looks (`look_pipelines.rs`).
//!
//! **There are a few versions (`GROUND_MIXES`, `TUFT_MIXES`), not one for each mix of looks a chunk has**: a map has
//! 40 to 130 such mixes and a version takes the compiler about a third of a second, while six looks more than a chunk
//! needs cost it a tenth of a millisecond.

use std::fmt::Write;

use atrium_tiles::Heights;

use crate::ground::{Ground, CROP_SAMPLE, DIKE_MARK, HEATH_MARK, MEADOW_MARK};
use crate::plants::Form;
use crate::terrain::MeshVertex;

/// A set of looks, a bit each: of the ground's (`GroundLook`), or of the tufts' (`plants::Form`).
pub type Looks = u32;

/// Every look: the shader as it is with the number not set.
pub const ALL: Looks = Looks::MAX;

/// The name of the shaders' number.
pub const NAME: &str = "LOOKS";

/// A look of the ground that a chunk may not have, and the name `water.wgsl` has for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GroundLook {
    Crop,
    Pasture,
    Damp,
    SaltMarsh,
    Chalk,
    Slate,
    Hay,
    Carr,
    Orchard,
    ReedMarsh,
    Dike,
    Meadow,
    Heath,
    Bog,
    Floor,
    Strand,
    Bulbs,
    Sand,
    Path,
    /// Not a kind of land: the sea's look in a rough wind (`storm.wgsl`), which the renderer asks for.
    Storm,
}

const GROUND: [(GroundLook, &str); 20] = [
    (GroundLook::Crop, "CROP"),
    (GroundLook::Pasture, "PASTURE"),
    (GroundLook::Damp, "DAMP"),
    (GroundLook::SaltMarsh, "SALT_MARSH"),
    (GroundLook::Chalk, "CHALK"),
    (GroundLook::Slate, "SLATE"),
    (GroundLook::Hay, "HAY"),
    (GroundLook::Carr, "CARR"),
    (GroundLook::Orchard, "ORCHARD"),
    (GroundLook::ReedMarsh, "REED_MARSH"),
    (GroundLook::Dike, "DIKE"),
    (GroundLook::Meadow, "MEADOW"),
    (GroundLook::Heath, "HEATH"),
    (GroundLook::Bog, "BOG"),
    (GroundLook::Floor, "FLOOR"),
    (GroundLook::Strand, "STRAND"),
    (GroundLook::Bulbs, "BULBS"),
    (GroundLook::Sand, "SAND"),
    (GroundLook::Path, "PATH"),
    (GroundLook::Storm, "STORM"),
];

/// The number and what asks it, in front of a shader's own text.
pub fn constants() -> String {
    let mut text = format!(
        "override {NAME}: u32 = {ALL}u;\n\
         // whether any of `looks` is in this shader\n\
         fn has(looks: u32) -> bool {{\n    return ({NAME} & looks) != 0u;\n}}\n"
    );
    for (look, name) in GROUND {
        let _ = writeln!(text, "const LOOK_{name}: u32 = {}u;", 1u32 << look as u32);
    }
    text
}

/// The look of a rough sea, which a chunk with water is drawn with while the wind makes one.
pub const STORM: Looks = 1 << GroundLook::Storm as u32;

/// The number of slate in the low bits of a rock's byte (`rock::rock_byte`).
const SLATE_ROCK: u8 = 2;

/// Whether some of a chunk's ground is slate.
pub fn ground_has_slate(ground: &Ground) -> bool {
    (0..Heights::ACROSS)
        .any(|row| (0..Heights::ACROSS).any(|column| ground.rock(column, row)[0] & 3 == SLATE_ROCK))
}

/// The looks of a chunk's ground. What the shader asks of a point is mixed between the corners of a triangle, or one
/// corner's, so a look none of the vertices has is at no point of it.
pub fn of_ground(vertices: &[MeshVertex]) -> Looks {
    vertices.iter().fold(0, |looks, vertex| {
        let rock = vertex.rock[0];
        GROUND
            .iter()
            .filter(|(look, _)| match look {
                GroundLook::Crop => vertex.bed_direction >= CROP_SAMPLE,
                GroundLook::Pasture => vertex.pasture,
                GroundLook::Damp => vertex.damp,
                // (its share is in the byte of a cliff's foot, which may be mixed into a triangle of no rock)
                GroundLook::SaltMarsh => vertex.rock[1] > 0,
                GroundLook::Chalk => rock & 3 == 1,
                GroundLook::Slate => rock & 3 == SLATE_ROCK,
                GroundLook::Hay => vertex.hay,
                GroundLook::Carr => vertex.carr > 0.0,
                GroundLook::Orchard => vertex.orchard > 0.0,
                GroundLook::ReedMarsh => vertex.reed_marsh > 0.0,
                GroundLook::Dike => rock == DIKE_MARK,
                GroundLook::Meadow => rock == MEADOW_MARK,
                GroundLook::Heath => rock == HEATH_MARK,
                GroundLook::Bog => vertex.moss,
                GroundLook::Floor => vertex.floor,
                GroundLook::Strand => vertex.strand > 0.0,
                GroundLook::Bulbs => vertex.bulbs > 0.0,
                GroundLook::Sand => vertex.sand || vertex.bare_sand,
                GroundLook::Path => vertex.earth_path > 0.0,
                GroundLook::Storm => false,
            })
            .fold(looks, |looks, (look, _)| looks | 1 << *look as u32)
    })
}

/// The versions of the ground's shader besides the whole one: each of these also with the sea of a rough wind, for a chunk with water. They are the eight that together leave the least in for the
/// chunks of nine start maps (the three coasts, three seeds, 40 by 34 tiles), which have 2.7 looks each on average and
/// are drawn with 5.8 of the 19. A chunk that fits none is drawn with the whole shader.
pub fn ground_mixes() -> Vec<Looks> {
    use GroundLook::*;
    let calm = [
        // a chunk with no look of its own: plain water, or plain grass
        &[][..],
        &[SaltMarsh, Chalk],
        &[Slate, Heath, Floor, Sand],
        &[Crop, Pasture, SaltMarsh, Hay, Meadow, Floor],
        &[Pasture, Slate, Hay, Heath, Floor, Strand, Path],
        &[
            Crop, Pasture, SaltMarsh, Chalk, Hay, Meadow, Heath, Floor, Path,
        ],
        &[
            Pasture, SaltMarsh, Hay, Carr, Meadow, Heath, Bog, Floor, Sand, Path,
        ],
        &[
            Crop, Pasture, Damp, SaltMarsh, Hay, Dike, Meadow, Heath, Floor, Bulbs, Sand, Path,
        ],
    ]
    .map(|looks| looks.iter().fold(0, |mix, look| mix | 1 << *look as u32));
    calm.iter().flat_map(|mix| [*mix, mix | STORM]).collect()
}

/// The versions of the tufts' shader besides the whole one, found the same way: 2.9 forms a chunk, drawn with 6.1 of
/// the 16.
pub fn tuft_mixes() -> [Looks; 8] {
    use Form::*;
    [
        &[Downland, CliffTurf][..],
        &[Reed, Heather, Pasture, Wildflower],
        &[Reed, Heather, Marram, Downland, CliffTurf],
        &[Grass, Wheat, Pasture, Hay, Wildflower],
        &[Reed, Tulip, SaltMeadow, Pasture, Downland, Hay, Wildflower],
        &[
            Grass, Reed, Heather, Wheat, Pasture, Downland, CliffTurf, Hay, Wildflower,
        ],
        &[
            Reed, Rushy, Heather, Marram, Tulip, Pasture, Hay, Sedge, Dike, Wildflower,
        ],
        &[
            Grass, Reed, Rushy, Heather, Marram, Wheat, SaltMeadow, Pasture, Hay, Dike, Wildflower,
        ],
    ]
    .map(|forms| forms.iter().fold(0, |mix, form| mix | 1 << *form as u32))
}

/// Which of the shaders `held` to draw what has `wanted` with: the one with the fewest looks that has them all.
pub fn best(held: impl Iterator<Item = Looks>, wanted: Looks) -> Option<usize> {
    held.enumerate()
        .filter(|(_, looks)| looks & wanted == wanted)
        .min_by_key(|(_, looks)| looks.count_ones())
        .map(|(place, _)| place)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_best_has_every_look_that_is_wanted_and_the_fewest_others() {
        let held = [ALL, 0b0111, 0b0011, 0b1000];
        let best = |wanted| best(held.into_iter(), wanted);
        assert_eq!(best(0b0001), Some(2));
        assert_eq!(best(0b0100), Some(1));
        assert_eq!(best(0b1000), Some(3));
        assert_eq!(best(0b1001), Some(0));
        assert_eq!(super::best([0b1].into_iter(), 0b10), None);
    }

    #[test]
    fn every_look_of_the_ground_has_a_bit_of_its_own_in_the_order_of_the_list() {
        for (place, (look, _)) in GROUND.iter().enumerate() {
            assert_eq!(*look as usize, place);
        }
    }

    /// A look with no switch in the shader would cost every chunk, and be missing from none.
    #[test]
    fn the_shader_asks_for_every_look() {
        let water = include_str!("water.wgsl");
        for (look, name) in GROUND {
            assert!(water.contains(&format!("LOOK_{name}")), "{look:?}");
        }
    }

    #[test]
    fn the_mixes_are_different_and_none_is_near_the_whole_shader() {
        for mixes in [&ground_mixes()[..], &tuft_mixes()[..]] {
            for (place, mix) in mixes.iter().enumerate() {
                assert!(!mixes[..place].contains(mix));
                assert!(mix.count_ones() <= 13);
            }
        }
    }
}
