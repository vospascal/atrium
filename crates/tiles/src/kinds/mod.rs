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
mod chalk;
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
mod slate;
mod stream;
mod willows;
mod wood;

pub(crate) use definition::{
    Bare, Bed, Blocks, Channel, Class, Cliff, CreekRules, Downs, Land, LineFamily, LineRules,
    Reefs, Ridge, Role, Row, Slips, Swales, TreeRules,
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
    Chalk,
    Slate,
}

/// The beds of a bulb field: straight strips side by side, each `across` wide and of one of `colours`, with bare
/// soil round them. Which way they lie is each field's (`Grounds::beds`, `Grounds::bed_across`).
#[derive(Debug, Clone, PartialEq)]
pub struct Beds {
    /// How wide a bed is, in metres.
    pub across: f64,
    /// The colour of each bed, as red, green and blue, in the order they lie across the field, again and again.
    pub colours: Vec<[u8; 3]>,
    /// The colour of the bare soil of a field's headland and of the paths between its beds.
    pub soil: [u8; 3],
}

impl TileKind {
    /// Every kind, in the order the layout breaks ties in.
    pub const ALL: [TileKind; 23] = [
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
        TileKind::Chalk,
        TileKind::Slate,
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

    /// How fast the water of a line of the kind runs in the middle of its channel, in metres a second: a stream's
    /// 0.4, a ditch's 0.02. `None` for a kind that lays no line of water.
    pub fn flow_speed(self) -> Option<f64> {
        match rules(self).role {
            Role::Line(line) => match line.family {
                LineFamily::Water(channel) => Some(channel.speed),
                _ => None,
            },
            _ => None,
        }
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

    /// The beds a field of the kind lies in, if it lies in beds: a bulb field's, so a consumer can paint each its
    /// colour and leave the paths between them free of flowers.
    pub fn beds(self) -> Option<Beds> {
        (self == TileKind::Bulbs).then(|| Beds {
            across: bulbs::BED_WIDTH,
            colours: bulbs::BED_COLOURS.to_vec(),
            soil: bulbs::SOIL,
        })
    }

    /// The slope from which the kind's ground is bare, in metres up for each metre across, if it has one:
    /// chalk's and slate's, steeper than turf holds (their cliffs' faces). A consumer that grows plants grows
    /// none steeper, as the drawing shows the bare ground there.
    pub fn bare_from(self) -> Option<f64> {
        self.bare().map(|bare| bare.slope)
    }

    /// Where the kind's ground is bare and what shows there, if it ever is (`Bare`).
    pub(crate) fn bare(self) -> Option<Bare> {
        match rules(self).role {
            Role::Ground(land) => land.bare,
            Role::OpenWater(_) | Role::Pool(_) | Role::Line(_) => None,
        }
    }

    /// How the kind's cliff stands where lowered ground at the sea has slipped, if it can slip (`Slips`): chalk's does.
    pub(crate) fn slips(self) -> Option<Slips> {
        match rules(self).role {
            Role::Ground(land) => land.cliff.and_then(|cliff| cliff.slips).copied(),
            Role::OpenWater(_) | Role::Pool(_) | Role::Line(_) => None,
        }
    }

    /// Whether the kind is water of any sort (the sea, a lake, a pond, a ditch, a canal, a stream): it stands
    /// at the water's level, so it cannot be raised or lowered, and a height it was given is not used. Everything else is ground.
    pub fn is_water(self) -> bool {
        rules(self).role.water().is_some()
    }

    /// Whether the kind is the sea, open water whose bed is the sea's.
    pub fn is_sea(self) -> bool {
        matches!(rules(self).role, Role::OpenWater(bed) if bed.sea)
    }

    /// The two letters the text form of a map writes the kind as (`pa` for pasture, `se` for the sea).
    pub fn code(self) -> &'static str {
        rules(self).code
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
    fn a_bulb_field_lies_in_beds_and_no_other_kind_does() {
        for kind in TileKind::ALL {
            assert_eq!(kind.beds().is_some(), kind == TileKind::Bulbs, "{kind:?}");
        }
        let beds = TileKind::Bulbs.beds().unwrap();
        assert_eq!(beds.across, 4.0);
        assert_eq!(beds.colours.len(), 4);
        // the drawing draws the beds, not a pattern over the region
        assert!(rules(TileKind::Bulbs).pattern.is_none());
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
                "dike", "willows", "chalk", "slate"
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
        assert_eq!(count(|role| matches!(role, Role::Ground(_))), 15);
        assert_eq!(count(|role| matches!(role, Role::OpenWater(_))), 2);
        assert_eq!(count(|role| matches!(role, Role::Pool(_))), 1);
        assert_eq!(count(|role| matches!(role, Role::Line(_))), 5);
        assert_eq!(count(Role::is_ground), 17);
    }
}
