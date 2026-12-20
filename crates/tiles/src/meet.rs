//! What stands where two grounds meet, and what a path needs to cross it.
//!
//! A ground is a kind whose role is land or open water; a pond or a line has
//! the ground of its banks, so only grounds ever meet. The decision is two
//! steps: an explicit list of kind pairs that are different from what their
//! classes say, and then one exhaustive `match` on the two classes, with no
//! wildcard, so that a new class does not compile until each of its pairs is
//! decided.

use crate::kinds::{rules, Class, Role, TileKind};

/// The cross-section of a border that is a raised bank: a flat crest within
/// `flat` metres of the chain on either side, then slopes down to the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Embankment {
    /// How far the crest stands above the ground, in metres.
    pub(crate) rise: f64,
    /// How far from the chain the crest is flat, in metres.
    pub(crate) flat: f64,
    /// Metres the slope runs for each metre of rise.
    pub(crate) slope_run: f64,
}

/// What stands on the line between two grounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Border {
    Fence,
    Hedge,
    /// A strip of grass.
    Verge,
    Scrub,
    Reeds,
    /// Alders: wet woodland at the edge of open water.
    Alders,
    /// A peat edge.
    Peat,
    Beach,
    Mud,
    /// A sea dike, between the sea and farmland.
    Dike,
    /// Nothing stands there: the one ground runs into the other.
    Fade,
}

impl Border {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Border::Fence => "fence",
            Border::Hedge => "hedge",
            Border::Verge => "verge",
            Border::Scrub => "scrub",
            Border::Reeds => "reeds",
            Border::Alders => "alders",
            Border::Peat => "peat",
            Border::Beach => "beach",
            Border::Mud => "mud",
            Border::Dike => "dike",
            Border::Fade => "fade",
        }
    }

    /// The bank this border is, if it is one: only the sea dike is.
    pub(crate) fn embankment(self) -> Option<Embankment> {
        match self {
            Border::Dike => Some(Embankment {
                rise: 3.0,
                flat: 2.0,
                slope_run: 2.5,
            }),
            Border::Fence
            | Border::Hedge
            | Border::Verge
            | Border::Scrub
            | Border::Reeds
            | Border::Alders
            | Border::Peat
            | Border::Beach
            | Border::Mud
            | Border::Fade => None,
        }
    }

    /// How tall the plants that stand on this border grow, in metres, if it
    /// is a plant: a hedge, scrub, alders. A fence, a verge, a beach and the
    /// rest lie on the ground.
    pub(crate) fn standing_height(self) -> Option<f64> {
        match self {
            Border::Hedge => Some(1.8),
            Border::Scrub => Some(1.2),
            Border::Alders => Some(5.0),
            Border::Fence
            | Border::Verge
            | Border::Reeds
            | Border::Peat
            | Border::Beach
            | Border::Mud
            | Border::Dike
            | Border::Fade => None,
        }
    }

    /// Whether a path that crosses this border needs a gate in it.
    pub(crate) fn needs_gate(self) -> bool {
        match self {
            Border::Fence | Border::Hedge => true,
            Border::Verge
            | Border::Scrub
            | Border::Reeds
            | Border::Alders
            | Border::Peat
            | Border::Beach
            | Border::Mud
            | Border::Dike
            | Border::Fade => false,
        }
    }
}

/// A ground as the table of classes sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Terrain {
    Land(Class),
    Water,
}

fn terrain(kind: TileKind) -> Option<Terrain> {
    match rules(kind).role {
        Role::Ground(land) => Some(Terrain::Land(land.class)),
        Role::OpenWater(_) => Some(Terrain::Water),
        Role::Pool(_) | Role::Line(_) => None,
    }
}

/// The border between two grounds. It is the same whichever is named first,
/// and between a ground and itself nothing stands. Two kinds that are not both
/// grounds never meet (a pond has its banks' ground), and get `Fade`.
pub(crate) fn meet(first: TileKind, second: TileKind) -> Border {
    if first == second {
        return Border::Fade;
    }
    if let Some(border) = overridden(first, second) {
        return border;
    }
    match (terrain(first), terrain(second)) {
        (Some(first), Some(second)) => by_class(first, second),
        (None, _) | (_, None) => Border::Fade,
    }
}

/// Whether the border between two grounds is laid out by people, as a line
/// between fields: both grounds are farmed (grass or arable, an orchard
/// included) and a fence, a hedge or a verge stands between them. Such a
/// border runs in straight stretches; the rest grows, and is smooth. The edge
/// of a wood, a carr, a heath or a bog grows even where a hedge or a verge
/// stands on it against a field: laid out in straight stretches it follows
/// the steps of the tiles as a row of saw teeth, where a grown edge turns
/// those steps into a slope.
pub(crate) fn is_laid_out(first: TileKind, second: TileKind) -> bool {
    let is_farmed = |kind: TileKind| {
        matches!(
            terrain(kind),
            Some(Terrain::Land(Class::Grass | Class::Arable))
        )
    };
    match meet(first, second) {
        Border::Fence | Border::Hedge | Border::Verge => is_farmed(first) && is_farmed(second),
        Border::Scrub
        | Border::Reeds
        | Border::Alders
        | Border::Peat
        | Border::Beach
        | Border::Mud
        | Border::Dike
        | Border::Fade => false,
    }
}

/// The pairs of kinds whose border is not what their classes say.
fn overridden(first: TileKind, second: TileKind) -> Option<Border> {
    use TileKind::{Carr, Damp, Lake, Marsh, Meadow, Pasture, Sand, Sea};
    let is_class = |kind: TileKind, wanted: &[Class]| matches!(rules(kind).role, Role::Ground(land) if wanted.contains(&land.class));
    // ground that ends in a cliff at the sea (chalk, slate) has nothing drawn along its edge with open water: its
    // foot is the cliff's (`layout/height/cliff.rs`), and a peat edge, a rough ground's, is no foot of a cliff
    let has_cliff =
        |kind: TileKind| matches!(rules(kind).role, Role::Ground(land) if land.cliff.is_some());
    match (first, second) {
        (Lake | Sea, other) | (other, Lake | Sea) if has_cliff(other) => Some(Border::Fade),
        (Pasture | Meadow, Damp) | (Damp, Pasture | Meadow) => Some(Border::Fade),
        (Carr, other) | (other, Carr) if is_class(other, &[Class::Grass]) => Some(Border::Scrub),
        (Lake | Sea, Sand) | (Sand, Lake | Sea) => Some(Border::Beach),
        (Lake | Sea, Marsh) | (Marsh, Lake | Sea) => Some(Border::Mud),
        (Sea, other) | (other, Sea) if is_class(other, &[Class::Grass, Class::Arable]) => {
            Some(Border::Dike)
        }
        _ => None,
    }
}

/// The border between two different kinds by class; each unordered pair of
/// classes is written once.
fn by_class(first: Terrain, second: Terrain) -> Border {
    use Class::{Arable, Grass, Rough, Woody};
    use Terrain::{Land, Water};
    match (first, second) {
        (Land(Grass), Land(Grass)) => Border::Fence,
        (Land(Grass), Land(Arable)) | (Land(Arable), Land(Grass)) => Border::Fence,
        (Land(Arable), Land(Arable)) => Border::Verge,
        (Land(Grass), Land(Woody)) | (Land(Woody), Land(Grass)) => Border::Hedge,
        (Land(Arable), Land(Woody)) | (Land(Woody), Land(Arable)) => Border::Hedge,
        (Land(Woody), Land(Woody)) => Border::Fade,
        (Land(Grass), Land(Rough)) | (Land(Rough), Land(Grass)) => Border::Fade,
        (Land(Arable), Land(Rough)) | (Land(Rough), Land(Arable)) => Border::Verge,
        (Land(Woody), Land(Rough)) | (Land(Rough), Land(Woody)) => Border::Scrub,
        (Land(Rough), Land(Rough)) => Border::Fade,
        (Water, Land(Grass)) | (Land(Grass), Water) => Border::Reeds,
        (Water, Land(Arable)) | (Land(Arable), Water) => Border::Verge,
        (Water, Land(Woody)) | (Land(Woody), Water) => Border::Alders,
        (Water, Land(Rough)) | (Land(Rough), Water) => Border::Peat,
        (Water, Water) => Border::Fade,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grounds() -> Vec<TileKind> {
        TileKind::ALL
            .into_iter()
            .filter(|kind| rules(*kind).role.is_ground())
            .collect()
    }

    #[test]
    fn a_border_between_two_fields_is_laid_out_and_the_edge_of_a_wood_a_heath_or_water_is_not() {
        use TileKind::{Crop, Heath, Lake, Orchard, Pasture, Sea, Wood};
        assert!(is_laid_out(Pasture, Crop));
        assert!(is_laid_out(Pasture, Orchard), "an orchard is a field");
        assert!(
            !is_laid_out(Pasture, Wood),
            "the edge of a wood grows, hedge or not"
        );
        assert!(!is_laid_out(Crop, Heath), "the edge of a heath grows");
        assert!(!is_laid_out(Crop, Lake));
        assert!(!is_laid_out(Pasture, Lake));
        assert!(!is_laid_out(Pasture, Sea));
        assert!(!is_laid_out(Pasture, Pasture));
        // Whichever is named first.
        for first in grounds() {
            for second in grounds() {
                assert_eq!(is_laid_out(first, second), is_laid_out(second, first));
            }
        }
    }

    #[test]
    fn the_border_is_the_same_whichever_ground_is_named_first() {
        for first in grounds() {
            for second in grounds() {
                assert_eq!(
                    meet(first, second),
                    meet(second, first),
                    "{first:?} and {second:?}"
                );
            }
        }
    }

    #[test]
    fn the_pairs_are_as_decided() {
        use TileKind::*;
        assert_eq!(meet(Sea, Pasture), Border::Dike);
        assert_eq!(meet(Sea, Crop), Border::Dike);
        assert_eq!(meet(Lake, Pasture), Border::Reeds);
        assert_eq!(meet(Lake, Wood), Border::Alders);
        assert_eq!(meet(Sea, Sand), Border::Beach);
        assert_eq!(meet(Lake, Sand), Border::Beach);
        assert_eq!(meet(Sea, Marsh), Border::Mud);
        assert_eq!(meet(Lake, Marsh), Border::Mud);
        assert_eq!(meet(Pasture, Damp), Border::Fade);
        assert_eq!(meet(Meadow, Damp), Border::Fade);
        assert_eq!(meet(Carr, Meadow), Border::Scrub);
        assert_eq!(meet(Carr, Hay), Border::Scrub);
        assert_eq!(meet(Crop, Bulbs), Border::Verge);
        assert_eq!(meet(Pasture, Hay), Border::Fence);
        assert_eq!(meet(Pasture, Crop), Border::Fence);
        assert_eq!(meet(Pasture, Wood), Border::Hedge);
        assert_eq!(meet(Orchard, Wood), Border::Hedge);
        assert_eq!(meet(Wood, Carr), Border::Fade);
        assert_eq!(meet(Pasture, Heath), Border::Fade);
        assert_eq!(meet(Crop, Heath), Border::Verge);
        assert_eq!(meet(Heath, Wood), Border::Scrub);
        assert_eq!(meet(Marsh, Wood), Border::Scrub);
        assert_eq!(meet(Heath, Bog), Border::Fade);
        assert_eq!(meet(Lake, Sea), Border::Fade);
        assert_eq!(meet(Lake, Crop), Border::Verge);
        assert_eq!(meet(Lake, Carr), Border::Alders);
        assert_eq!(meet(Lake, Heath), Border::Peat);
        assert_eq!(meet(Sea, Wood), Border::Alders);
        assert_eq!(meet(Sea, Heath), Border::Peat);
    }

    #[test]
    fn a_ground_meets_itself_with_nothing() {
        for kind in grounds() {
            assert_eq!(meet(kind, kind), Border::Fade, "{kind:?}");
        }
    }

    #[test]
    fn only_a_hedge_scrub_and_alders_stand_and_they_stand_as_tall_as_those_plants_grow() {
        let standing: Vec<(&str, f64)> = [
            Border::Fence,
            Border::Hedge,
            Border::Verge,
            Border::Scrub,
            Border::Reeds,
            Border::Alders,
            Border::Peat,
            Border::Beach,
            Border::Mud,
            Border::Dike,
            Border::Fade,
        ]
        .into_iter()
        .filter_map(|border| {
            border
                .standing_height()
                .map(|height| (border.name(), height))
        })
        .collect();
        assert_eq!(standing, [("hedge", 1.8), ("scrub", 1.2), ("alders", 5.0)]);
    }

    #[test]
    fn only_a_fence_and_a_hedge_need_a_gate() {
        let needing: Vec<Border> = grounds()
            .into_iter()
            .flat_map(|first| grounds().into_iter().map(move |second| meet(first, second)))
            .filter(|border| border.needs_gate())
            .collect();
        assert!(!needing.is_empty());
        assert!(needing
            .iter()
            .all(|border| matches!(border, Border::Fence | Border::Hedge)));
        assert!(!meet(TileKind::Lake, TileKind::Pasture).needs_gate());
        assert!(!meet(TileKind::Sea, TileKind::Pasture).needs_gate());
    }
}
