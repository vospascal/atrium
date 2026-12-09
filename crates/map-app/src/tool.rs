//! What a chosen row does to the tile it is put on. The map's own rules (what
//! cannot be raised, where it cannot grow) are the tiles crate's, and their
//! reason is passed on as it is written; the one rule here is where a kind
//! may add a tile.

use atrium_tiles::{Lift, Place, TileMap};

use crate::palette::Choice;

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
            if map.kind(place).is_none() && !touches_a_tile(map, place) {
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
    };
    match result {
        Ok(changed) if &changed == map => Outcome::Unchanged,
        Ok(changed) => Outcome::Changed(changed),
        Err(why) => Outcome::Refused(why.to_string()),
    }
}

fn touches_a_tile(map: &TileMap, place: Place) -> bool {
    neighbours(place)
        .into_iter()
        .any(|neighbour| map.kind(neighbour).is_some())
}

/// The six places that share an edge with `place`. They are found from the
/// place's own corners: across the middle of each edge lies the neighbour's
/// centre, as far past the edge as the place's centre is before it.
fn neighbours(place: Place) -> [Place; 6] {
    let (centre_east, centre_north) = place.centre();
    let corners = place.corners();
    std::array::from_fn(|at| {
        let (from_east, from_north) = corners[at];
        let (to_east, to_north) = corners[(at + 1) % 6];
        let middle_east = (from_east + to_east) / 2.0;
        let middle_north = (from_north + to_north) / 2.0;
        Place::at(
            2.0 * middle_east - centre_east,
            2.0 * middle_north - centre_north,
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use atrium_tiles::TileKind;

    fn map(text: &str) -> TileMap {
        TileMap::parse(text).unwrap()
    }

    #[test]
    fn the_neighbours_are_six_other_places_that_have_the_place_as_a_neighbour() {
        for row in 0..6 {
            for column in 0..6 {
                let place = Place::new(row, column);
                let around = neighbours(place);
                for (at, neighbour) in around.iter().enumerate() {
                    assert_ne!(*neighbour, place);
                    assert!(neighbours(*neighbour).contains(&place));
                    assert!(!around[..at].contains(neighbour), "twice: {neighbour:?}");
                }
            }
        }
    }

    #[test]
    fn an_even_row_place_touches_the_ones_beside_it_and_the_rows_above_and_below() {
        let around = neighbours(Place::new(2, 3));
        for expected in [
            Place::new(2, 2),
            Place::new(2, 4),
            Place::new(1, 2),
            Place::new(1, 3),
            Place::new(3, 2),
            Place::new(3, 3),
        ] {
            assert!(around.contains(&expected), "{expected:?} in {around:?}");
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
