//! The kinds of tile and the rules each carries. One file per kind holds its
//! rules; `dispatch.rs` holds the one exhaustive `match` that finds them, so
//! the compiler refuses a kind nobody has written rules for.
//!
//! `TileKind` lives here and not in `api.rs` so that the facade depends on the
//! kinds and the kinds never depend back on the facade.

mod bog;
mod bulbs;
mod canal;
mod carr;
mod crop;
mod damp;
mod definition;
mod dike;
mod dispatch;
mod ditch;
mod hay;
mod heath;
mod lake;
mod marsh;
mod meadow;
mod orchard;
mod pasture;
mod pond;
mod sand;
mod sea;
mod stream;
mod willows;
mod wood;

pub(crate) use definition::{
    Bed, Channel, Class, CreekRules, Land, LineFamily, LineRules, Ridge, Role, Row, Swales,
    TreeRules,
};
pub(crate) use dispatch::rules;
pub use sea::TIDE_RANGE_METRES;

/// What a tile is. A tile has nothing else: its look and what stands on it
/// come from the layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TileKind {
    Pasture,
    Meadow,
    Hay,
    Damp,
    Crop,
    Bulbs,
    Orchard,
    Wood,
    Carr,
    Heath,
    Bog,
    Sand,
    Marsh,
    Lake,
    Sea,
    Pond,
    Stream,
    Ditch,
    Canal,
    Dike,
    Willows,
}

impl TileKind {
    /// Every kind, in the order the layout breaks ties in.
    pub const ALL: [TileKind; 21] = [
        TileKind::Pasture,
        TileKind::Meadow,
        TileKind::Hay,
        TileKind::Damp,
        TileKind::Crop,
        TileKind::Bulbs,
        TileKind::Orchard,
        TileKind::Wood,
        TileKind::Carr,
        TileKind::Heath,
        TileKind::Bog,
        TileKind::Sand,
        TileKind::Marsh,
        TileKind::Lake,
        TileKind::Sea,
        TileKind::Pond,
        TileKind::Stream,
        TileKind::Ditch,
        TileKind::Canal,
        TileKind::Dike,
        TileKind::Willows,
    ];

    /// The kind's name, such as "pasture" or "stream".
    pub fn name(self) -> &'static str {
        rules(self).name
    }

    /// The kind called `name`, if there is one.
    pub fn from_name(name: &str) -> Option<TileKind> {
        TileKind::ALL
            .into_iter()
            .find(|kind| rules(*kind).name == name)
    }

    /// The colour of the kind in the drawing, as red, green and blue: what a
    /// consumer fills a tile with before the layout has drawn it.
    pub fn colour(self) -> [u8; 3] {
        let fill = rules(self).fill;
        let channel = |at: usize| {
            u8::from_str_radix(&fill[at..at + 2], 16).expect("a fill is written #rrggbb")
        };
        [channel(1), channel(3), channel(5)]
    }

    /// The kind written as `code` in the text form of a map.
    pub(crate) fn from_code(code: &str) -> Option<TileKind> {
        TileKind::ALL
            .into_iter()
            .find(|kind| rules(*kind).code == code)
    }
}

/// The ground a hex that is not a ground (a pond, a line) takes when the map
/// has no ground to take it from.
pub(crate) const FALLBACK_GROUND: TileKind = TileKind::Pasture;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kind_s_colour_is_its_fill_in_the_drawing() {
        for kind in TileKind::ALL {
            let [red, green, blue] = kind.colour();
            assert_eq!(
                format!("#{red:02x}{green:02x}{blue:02x}"),
                rules(kind).fill,
                "{kind:?}"
            );
        }
        assert_eq!(TileKind::Pasture.colour(), [0xb4, 0xbb, 0x62]);
    }

    #[test]
    fn names_and_codes_are_unique_two_characters_and_found_again() {
        for kind in TileKind::ALL {
            assert_eq!(TileKind::from_name(kind.name()), Some(kind));
            assert_eq!(TileKind::from_code(rules(kind).code), Some(kind));
            assert_eq!(rules(kind).code.chars().count(), 2, "{kind:?}");
            assert!(rules(kind)
                .code
                .chars()
                .all(|letter| letter.is_ascii_lowercase()));
        }
        assert_eq!(TileKind::from_name("water"), None);
        assert_eq!(TileKind::from_code("xx"), None);
        assert_eq!(TileKind::from_code(".."), None);
        assert_eq!(TileKind::from_code("."), None);
        for (index, first) in TileKind::ALL.iter().enumerate() {
            for second in &TileKind::ALL[index + 1..] {
                assert_ne!(rules(*first).name, rules(*second).name);
                assert_ne!(rules(*first).code, rules(*second).code);
            }
        }
        let names: Vec<&str> = TileKind::ALL.iter().map(|kind| kind.name()).collect();
        assert_eq!(
            names,
            [
                "pasture", "meadow", "hay", "damp", "crop", "bulbs", "orchard", "wood", "carr",
                "heath", "bog", "sand", "marsh", "lake", "sea", "pond", "stream", "ditch", "canal",
                "dike", "willows"
            ]
        );
    }

    #[test]
    fn walk_costs_follow_the_roles() {
        for kind in TileKind::ALL {
            let rules = rules(kind);
            let clump = match rules.role {
                Role::Ground(land) => Some(land.clump),
                Role::OpenWater(bed) => Some(bed.clump),
                Role::Pool(basin) => Some(basin.clump),
                Role::Line(_) => None,
            };
            assert!(
                clump.is_none_or(|clump| (0.0..=1.0).contains(&clump)),
                "{kind:?}"
            );
            match rules.role {
                Role::Ground(_) => {
                    assert_eq!(
                        rules.walk_cost.is_none(),
                        kind == TileKind::Marsh,
                        "{kind:?}"
                    )
                }
                Role::OpenWater(_) | Role::Pool(_) => {
                    assert!(rules.walk_cost.is_none(), "{kind:?}")
                }
                Role::Line(line) => match line.family {
                    LineFamily::Water(_) => assert!(rules.walk_cost.is_none(), "{kind:?}"),
                    LineFamily::Raised(_) => assert_eq!(rules.walk_cost, Some(0.5)),
                    LineFamily::Planted(_) => assert_eq!(rules.walk_cost, Some(0.6)),
                },
            }
        }
    }

    #[test]
    fn the_roles_are_as_the_vocabulary_says() {
        let count = |wanted: fn(Role) -> bool| {
            TileKind::ALL
                .iter()
                .filter(|kind| wanted(rules(**kind).role))
                .count()
        };
        assert_eq!(count(|role| matches!(role, Role::Ground(_))), 13);
        assert_eq!(count(|role| matches!(role, Role::OpenWater(_))), 2);
        assert_eq!(count(|role| matches!(role, Role::Pool(_))), 1);
        assert_eq!(count(|role| matches!(role, Role::Line(_))), 5);
        assert_eq!(count(Role::is_ground), 15);
    }
}
