//! What a chosen row does to the tile it is put on. The map's own rules (what
//! cannot be raised, where it cannot grow) are the tiles crate's, and their
//! reason is passed on as it is written; the one rule here is where a kind
//! may add a tile, which `spots.rs` has.

use atrium_tiles::{Lift, Place, TileMap};

use crate::palette::Choice;
use crate::spots;

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Changed(TileMap),
    /// The tile is already as the choice would make it.
    Unchanged,
    /// The reason, to show as it is.
    Refused(String),
}

pub fn apply(choice: Choice, map: &TileMap, place: Place) -> Outcome {
    let result: Result<TileMap, atrium_tiles::TilesError> = match choice {
        Choice::Kind(kind) => {
            if map.kind(place).is_none() && !spots::is_spot(map, place) {
                return Outcome::Refused(
                    "a tile can be added only next to a tile that is already on the map".into(),
                );
            }
            Ok(map.painted(place, kind))
        }
        Choice::Raise => map.marked(place, Some(Lift::Raised)),
        Choice::Lower => map.marked(place, Some(Lift::Lowered)),
        Choice::Level => map.marked(place, None),
        Choice::Erase => map.erased(place),
        Choice::Footpath | Choice::Track | Choice::ErasePath => {
            return Outcome::Refused(
                "a path is drawn over the map and not on one tile: drag with the path tool in the window, or use the way and erase_way tools"
                    .into(),
            );
        }
    };
    match result {
        Ok(changed) if &changed == map => Outcome::Unchanged,
        Ok(changed) => Outcome::Changed(changed),
        Err(why) => Outcome::Refused(why.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use atrium_tiles::TileKind;

    fn map(text: &str) -> TileMap {
        TileMap::parse(text).unwrap()
    }

    #[test]
    fn a_kind_is_accepted_on_every_spot_and_refused_everywhere_else_without_a_tile() {
        let map = map("pa pa\n.. pa");
        let spots = spots::of(&map);
        for row in -3..6 {
            for column in -3..6 {
                let place = Place::new(row, column);
                if map.kind(place).is_some() {
                    continue;
                }
                let outcome = apply(Choice::Kind(TileKind::Wood), &map, place);
                assert_eq!(
                    matches!(outcome, Outcome::Changed(_)),
                    spots.contains(&place),
                    "{place:?}"
                );
            }
        }
    }

    #[test]
    fn a_kind_changes_a_tile_and_the_same_kind_again_changes_nothing() {
        let before = map("pa pa");
        let Outcome::Changed(after) =
            apply(Choice::Kind(TileKind::Wood), &before, Place::new(0, 1))
        else {
            panic!("a tile changes kind");
        };
        assert_eq!(after.kind(Place::new(0, 1)), Some(TileKind::Wood));
        assert_eq!(
            apply(Choice::Kind(TileKind::Wood), &after, Place::new(0, 1)),
            Outcome::Unchanged
        );
    }

    #[test]
    fn a_kind_adds_a_tile_next_to_the_map_and_not_far_from_it() {
        let before = map("pa pa");
        let Outcome::Changed(after) =
            apply(Choice::Kind(TileKind::Wood), &before, Place::new(0, 2))
        else {
            panic!("a tile is added beside the map");
        };
        assert_eq!(after.kind(Place::new(0, 2)), Some(TileKind::Wood));
        let Outcome::Refused(why) = apply(Choice::Kind(TileKind::Wood), &before, Place::new(0, 5))
        else {
            panic!("a tile far from the map is refused");
        };
        assert!(why.contains("next to"), "{why}");
    }

    #[test]
    fn a_tile_can_be_added_north_and_west_of_the_map() {
        let before = map("pa pa");
        for place in [Place::new(-1, 0), Place::new(0, -1)] {
            let Outcome::Changed(after) = apply(Choice::Kind(TileKind::Wood), &before, place)
            else {
                panic!("the map grows to {place:?}");
            };
            assert_eq!(after.kind(place), Some(TileKind::Wood));
            assert_eq!(after.kind(Place::new(0, 0)), Some(TileKind::Pasture));
        }
    }

    #[test]
    fn the_tiles_crates_reason_is_passed_on_as_it_is() {
        let before = map("pa la");
        let Outcome::Refused(why) = apply(Choice::Raise, &before, Place::new(0, 1)) else {
            panic!("water cannot be raised");
        };
        assert_eq!(
            why,
            before
                .marked(Place::new(0, 1), Some(Lift::Raised))
                .unwrap_err()
                .to_string()
        );
    }

    #[test]
    fn a_path_tool_is_not_a_tile_edit() {
        let before = map("pa pa");
        for choice in [Choice::Footpath, Choice::Track, Choice::ErasePath] {
            let Outcome::Refused(why) = apply(choice, &before, Place::new(0, 0)) else {
                panic!("{choice:?} is not applied to a tile");
            };
            assert!(why.contains("path"), "{why}");
        }
    }

    #[test]
    fn raise_lower_and_level_mark_the_tile_and_erase_takes_it_away() {
        let before = map("pa pa pa");
        let place = Place::new(0, 1);
        let Outcome::Changed(raised) = apply(Choice::Raise, &before, place) else {
            panic!();
        };
        assert_eq!(raised.lift(place), Some(Lift::Raised));
        let Outcome::Changed(lowered) = apply(Choice::Lower, &raised, place) else {
            panic!();
        };
        assert_eq!(lowered.lift(place), Some(Lift::Lowered));
        let Outcome::Changed(level) = apply(Choice::Level, &lowered, place) else {
            panic!();
        };
        assert_eq!(level, before);
        assert_eq!(apply(Choice::Level, &level, place), Outcome::Unchanged);
        let Outcome::Changed(erased) = apply(Choice::Erase, &before, Place::new(0, 2)) else {
            panic!();
        };
        assert_eq!(erased.kind(Place::new(0, 2)), None);
    }
}
