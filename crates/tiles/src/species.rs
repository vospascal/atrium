//! The trees of Pascal's two reference sheets (`docs/sketches/tree-species-sheet.md`,
//! `docs/sketches/tree-silhouettes-summer.md`, 2026-12-12), his weeping willow
//! (`docs/sketches/weeping-willow.md`) and the Lombardy poplar of the pictures he showed in the
//! conversation (2026-12-13), each drawn seen near by its own row of numbers in the map app: what
//! tree it is, and which of them a wood is a mix of.
//!
//! The birch, the black alder and the Scots pine of the sheets are not here: they have shapes of
//! their own (`Growth::Birch`, `Growth::Alder`, `Growth::Pine`).

use crate::random::cell_unit;

/// A tree of the reference sheets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Species {
    Oak,
    Beech,
    CopperBeech,
    Hornbeam,
    Ash,
    SycamoreMaple,
    SmallLeavedLime,
    LargeLeavedLime,
    Elm,
    ColumnarElm,
    WhiteElm,
    HorseChestnut,
    SweetChestnut,
    Walnut,
    Plane,
    Robinia,
    HoneyLocust,
    WildCherry,
    GreyPoplar,
    WhitePoplar,
    LombardyPoplar,
    Aspen,
    WhiteWillow,
    WeepingWillow,
    DouglasFir,
    NorwaySpruce,
    Larch,
}

impl Species {
    /// Every species, in this order: its place in it is its number (`index`). A new species goes
    /// at the end, so the others keep their numbers (a tree's is in its piece's fingerprint).
    pub const ALL: [Species; 27] = [
        Species::Oak,
        Species::Beech,
        Species::CopperBeech,
        Species::Hornbeam,
        Species::Ash,
        Species::SycamoreMaple,
        Species::SmallLeavedLime,
        Species::LargeLeavedLime,
        Species::Elm,
        Species::ColumnarElm,
        Species::WhiteElm,
        Species::HorseChestnut,
        Species::SweetChestnut,
        Species::Walnut,
        Species::Plane,
        Species::Robinia,
        Species::HoneyLocust,
        Species::WildCherry,
        Species::GreyPoplar,
        Species::WhitePoplar,
        Species::Aspen,
        Species::WhiteWillow,
        Species::DouglasFir,
        Species::NorwaySpruce,
        Species::Larch,
        Species::WeepingWillow,
        Species::LombardyPoplar,
    ];

    /// Its place in `ALL`.
    pub fn index(self) -> usize {
        Species::ALL
            .iter()
            .position(|species| *species == self)
            .expect("every species is in ALL")
    }

    /// Its name in a scenario of the map app's bench, in lower case with dashes.
    pub fn name(self) -> &'static str {
        match self {
            Species::Oak => "oak",
            Species::Beech => "beech",
            Species::CopperBeech => "copper-beech",
            Species::Hornbeam => "hornbeam",
            Species::Ash => "ash",
            Species::SycamoreMaple => "sycamore-maple",
            Species::SmallLeavedLime => "small-leaved-lime",
            Species::LargeLeavedLime => "large-leaved-lime",
            Species::Elm => "elm",
            Species::ColumnarElm => "columnar-elm",
            Species::WhiteElm => "white-elm",
            Species::HorseChestnut => "horse-chestnut",
            Species::SweetChestnut => "sweet-chestnut",
            Species::Walnut => "walnut",
            Species::Plane => "plane",
            Species::Robinia => "robinia",
            Species::HoneyLocust => "honey-locust",
            Species::WildCherry => "wild-cherry",
            Species::GreyPoplar => "grey-poplar",
            Species::WhitePoplar => "white-poplar",
            Species::LombardyPoplar => "lombardy-poplar",
            Species::Aspen => "aspen",
            Species::WhiteWillow => "white-willow",
            Species::WeepingWillow => "weeping-willow",
            Species::DouglasFir => "douglas-fir",
            Species::NorwaySpruce => "norway-spruce",
            Species::Larch => "larch",
        }
    }

    /// The species named `name` (`name`'s inverse).
    pub fn named(name: &str) -> Option<Species> {
        Species::ALL
            .into_iter()
            .find(|species| species.name() == name)
    }

    /// The tree of a wood standing with its foot at `(east, north)`: a Dutch mixed wood of
    /// broadleaves, oak and beech the most. The shares are a choice, by eye, not a count of the
    /// Dutch woods; the tree at a place is always the same one.
    pub(crate) fn of_a_wood((east, north): (f64, f64)) -> Species {
        const MIX: [(Species, f64); 6] = [
            (Species::Oak, 0.35),
            (Species::Beech, 0.25),
            (Species::Ash, 0.1),
            (Species::SycamoreMaple, 0.1),
            (Species::Hornbeam, 0.1),
            (Species::SmallLeavedLime, 0.1),
        ];
        // centimetres, so two trees a little apart draw apart
        let unit = cell_unit(
            0,
            (east * 100.0).round() as i64,
            (north * 100.0).round() as i64,
            0x7ee5,
        );
        let mut below = 0.0;
        for (species, share) in MIX {
            below += share;
            if unit < below {
                return species;
            }
        }
        MIX[0].0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_species_has_its_own_name_and_number_and_is_found_by_its_name() {
        for (index, species) in Species::ALL.into_iter().enumerate() {
            assert_eq!(species.index(), index);
            assert_eq!(Species::named(species.name()), Some(species));
        }
        let mut names: Vec<_> = Species::ALL.iter().map(|species| species.name()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), Species::ALL.len());
    }

    #[test]
    fn a_wood_is_a_mix_mostly_of_oak_and_beech_and_a_place_always_has_the_same_tree() {
        let mut counts = std::collections::HashMap::new();
        for across in 0..40 {
            for up in 0..40 {
                let at = (f64::from(across) * 4.3, f64::from(up) * -3.7);
                let species = Species::of_a_wood(at);
                assert_eq!(Species::of_a_wood(at), species);
                *counts.entry(species).or_insert(0) += 1;
            }
        }
        assert_eq!(counts.len(), 6, "{counts:?}");
        let oak = counts[&Species::Oak];
        let beech = counts[&Species::Beech];
        assert!(oak > beech && beech > counts[&Species::Ash], "{counts:?}");
        assert!((480..640).contains(&oak), "{oak} oaks of 1600");
    }
}
