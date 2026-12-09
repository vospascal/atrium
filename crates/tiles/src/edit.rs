//! Changing a map by hand, one tile at a time: paint a kind, raise or lower,
//! erase. Each gives a new map and leaves the old one as it was, so a history
//! of maps is an undo list.
//!
//! A change leaves every other tile where it was. The layout draws a tile by
//! where it lies (the wobble of a border, where a tree stands), so a map that
//! moved to a new corner when a tile was added north of it would be drawn anew
//! from end to end for that one tile. A changed map is therefore not moved to
//! its corner: it grows to the north and the west into negative rows and
//! columns, and its text says where it lies (`api.rs`).

use crate::api::{Tile, TileMap};
use crate::kinds::TileKind;
use crate::lift::Lift;
use crate::place::Place;
use crate::TilesError;

impl TileMap {
    /// The kind of the tile at `place`, or `None` where there is no tile.
    pub fn kind(&self, place: Place) -> Option<TileKind> {
        self.kind_at(place.hex())
    }

    /// Whether the tile at `place` is raised or lowered; `None` where it is
    /// neither or there is no tile.
    pub fn lift(&self, place: Place) -> Option<Lift> {
        self.tile_at(place.hex()).and_then(|tile| tile.lift)
    }

    /// The map with a tile of `kind` at `place`: the tile there changes kind,
    /// or a tile is added where there was none. A raised or lowered tile stays
    /// so when the new kind can be (land, a dike, a willow lane) and loses its
    /// mark when it cannot (water stands at one level).
    ///
    /// The place may lie anywhere, also north of row 0 and west of column 0
    /// and apart from the other tiles: a map need not be connected.
    pub fn painted(&self, place: Place, kind: TileKind) -> TileMap {
        let lift = self
            .lift(place)
            .filter(|_| Lift::refused_on(kind).is_none());
        let mut tiles = self.tile_table();
        tiles.insert(place.hex(), Tile { kind, lift });
        TileMap::at_their_places(tiles)
    }

    /// The map with the tile at `place` raised (`Some(Lift::Raised)`), lowered
    /// (`Some(Lift::Lowered)`) or level again (`None`).
    ///
    /// Refused where there is no tile, and for open water, a pond and a water
    /// line, which cannot be raised or lowered. Lowering is also refused for a
    /// tile that touches water of any kind: a hollow there has nothing to hold
    /// the water back and would fill.
    pub fn marked(&self, place: Place, lift: Option<Lift>) -> Result<TileMap, TilesError> {
        let tile = self.tile_at(place.hex()).ok_or_else(|| no_tile(place))?;
        if lift.is_some() {
            if let Some(water) = Lift::refused_on(tile.kind) {
                return Err(TilesError::new(format!(
                    "{} is {water}, which cannot be raised or lowered",
                    tile.kind.name()
                )));
            }
        }
        if lift == Some(Lift::Lowered) {
            let beside = place
                .hex()
                .neighbours()
                .into_iter()
                .filter_map(|hex| self.tile_at(hex))
                .find(|neighbour| Lift::refused_on(neighbour.kind).is_some());
            if let Some(neighbour) = beside {
                // There is one sea and many lakes.
                let article = if neighbour.kind == TileKind::Sea {
                    "the"
                } else {
                    "a"
                };
                return Err(TilesError::new(format!(
                    "this {} touches {article} {}, so a hollow here would fill with water: \
                     land beside water cannot be lowered",
                    tile.kind.name(),
                    neighbour.kind.name()
                )));
            }
        }
        let mut tiles = self.tile_table();
        tiles.insert(
            place.hex(),
            Tile {
                kind: tile.kind,
                lift,
            },
        );
        Ok(TileMap::at_their_places(tiles))
    }

    /// The map without the tile at `place`. The other tiles stay where they
    /// are, also when the north row or the west column is emptied.
    ///
    /// Refused where there is no tile, and for the last tile of the map.
    pub fn erased(&self, place: Place) -> Result<TileMap, TilesError> {
        let mut tiles = self.tile_table();
        if tiles.remove(&place.hex()).is_none() {
            return Err(no_tile(place));
        }
        if tiles.is_empty() {
            return Err(TilesError::new("the last tile of a map cannot be erased"));
        }
        Ok(TileMap::at_their_places(tiles))
    }
}

fn no_tile(place: Place) -> TilesError {
    TilesError::new(format!(
        "there is no tile at row {}, column {}",
        place.row(),
        place.column()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(text: &str) -> TileMap {
        TileMap::parse(text).expect("a map that reads")
    }

    const SMALL: &str = "pa pa la\n pa he+ pa\nwo pa pa\n";

    #[test]
    fn painting_changes_one_tile_and_leaves_the_map_it_came_from_alone() {
        let before = map(SMALL);
        let after = before.painted(Place::new(0, 1), TileKind::Wood);
        assert_eq!(after, map("pa wo la\n pa he+ pa\nwo pa pa\n"));
        assert_eq!(before, map(SMALL));
        assert_eq!(after.kind(Place::new(0, 1)), Some(TileKind::Wood));
        assert_eq!(before.kind(Place::new(0, 1)), Some(TileKind::Pasture));
    }

    #[test]
    fn painting_beside_the_map_adds_a_tile_to_the_east_and_the_south() {
        let before = map(SMALL);
        assert_eq!(before.kind(Place::new(0, 3)), None);
        let east = before.painted(Place::new(0, 3), TileKind::Hay);
        assert_eq!(east, map("pa pa la ha\n pa he+ pa\nwo pa pa\n"));
        let south = before.painted(Place::new(3, 0), TileKind::Hay);
        assert_eq!(south, map("pa pa la\n pa he+ pa\nwo pa pa\n ha\n"));
    }

    #[test]
    fn the_map_grows_north_and_west_and_no_other_tile_moves() {
        let before = map(SMALL);
        let north = before.painted(Place::new(-1, 0), TileKind::Hay);
        let west = north.painted(Place::new(1, -1), TileKind::Sand);
        for row in 0..3 {
            for column in 0..3 {
                let place = Place::new(row, column);
                assert_eq!(west.kind(place), before.kind(place), "{place:?}");
                assert_eq!(west.lift(place), before.lift(place), "{place:?}");
            }
        }
        assert_eq!(west.kind(Place::new(-1, 0)), Some(TileKind::Hay));
        assert_eq!(west.kind(Place::new(1, -1)), Some(TileKind::Sand));
        // Its text says where it lies, and reads back to the same map at the same places.
        let text = west.to_string();
        assert_eq!(
            text,
            "at -1 -1\n  ..  ha  ..  ..\n..  pa  pa  la\n  sa  pa  he+ pa\n..  wo  pa  pa\n"
        );
        assert_eq!(map(&text), west);
        assert_ne!(west, before);
    }

    #[test]
    fn a_map_in_its_corner_is_written_as_it_always_was_without_a_line_saying_where_it_lies() {
        assert_eq!(
            map(SMALL).to_string(),
            "pa  pa  la\n  pa  he+ pa\nwo  pa  pa\n"
        );
        assert_eq!(map("pa wo\n la pa\n").to_string(), "pa wo\n la pa\n");
        // Without the line a text is moved to its corner, as before.
        assert_eq!(map(".. pa\n .. wo\n"), map("pa\n wo\n"));
        // With it, it lies where it says, also when that is not a corner.
        let placed = map("at 0 1\npa\n wo\n");
        assert_eq!(placed.kind(Place::new(0, 1)), Some(TileKind::Pasture));
        assert_eq!(placed.kind(Place::new(1, 1)), Some(TileKind::Wood));
        assert_eq!(map(&placed.to_string()), placed);
    }

    #[test]
    fn an_odd_first_row_keeps_its_half_hex_to_the_east() {
        // Row -1 is an odd row: its tiles sit half a hex east of row 0's and row -2's.
        let grown = map("pa\n").painted(Place::new(-1, 0), TileKind::Wood);
        let (east_of_origin, _) = Place::new(0, 0).centre();
        let (east_of_north, _) = Place::new(-1, 0).centre();
        assert!(east_of_north > east_of_origin);
        assert_eq!(grown.to_string(), "at -1 0\n wo\npa\n");
        assert_eq!(map(&grown.to_string()), grown);
        let further = grown.painted(Place::new(-2, 0), TileKind::Hay);
        assert_eq!(further.to_string(), "at -2 0\nha\n wo\npa\n");
        assert_eq!(map(&further.to_string()), further);
    }

    #[test]
    fn the_line_that_says_where_a_map_lies_is_read_strictly() {
        for text in [
            "at\npa\n",
            "at 1\npa\n",
            "at one two\npa\n",
            "at 1 2 3\npa\n",
        ] {
            let error = TileMap::parse(text).unwrap_err().to_string();
            assert!(
                error.contains("does not say where the map lies"),
                "{text}: {error}"
            );
        }
        // Only before the first row: after it, `at` is a token that is no tile.
        assert!(TileMap::parse("pa\nat 1 2\n").is_err());
        // A comment and a blank line may come first.
        assert_eq!(
            map("# a note\n\nat 3 4\npa\n").kind(Place::new(3, 4)),
            Some(TileKind::Pasture)
        );
        assert!(TileKind::ALL
            .into_iter()
            .all(|kind| crate::kinds::rules(kind).code != crate::api::ORIGIN_WORD));
    }

    #[test]
    fn a_raised_tile_stays_raised_under_another_land_and_is_level_under_water() {
        let before = map(SMALL);
        let raised = Place::new(1, 1);
        assert_eq!(before.lift(raised), Some(Lift::Raised));
        let wood = before.painted(raised, TileKind::Wood);
        assert_eq!(wood.lift(raised), Some(Lift::Raised));
        let dike = before.painted(raised, TileKind::Dike);
        assert_eq!(dike.lift(raised), Some(Lift::Raised));
        for water in [TileKind::Lake, TileKind::Pond, TileKind::Ditch] {
            let wet = before.painted(raised, water);
            assert_eq!(wet.lift(raised), None, "{water:?}");
            // And the text of it reads back, which a marked water tile would not.
            assert_eq!(map(&wet.to_string()), wet);
        }
    }

    #[test]
    fn land_that_touches_water_cannot_be_lowered_and_can_still_be_raised_and_levelled() {
        // The lake is at row 0, column 2; a ditch at row 2, column 0; the heath touches neither.
        let before = map("pa pa la pa\n pa he pa pa\ndi pa pa pa\n pa pa pa pa\n");
        let by_the_lake = Place::new(0, 1);
        let refusal = before.marked(by_the_lake, Some(Lift::Lowered)).unwrap_err();
        assert_eq!(
            refusal.to_string(),
            "this pasture touches a lake, so a hollow here would fill with water: \
             land beside water cannot be lowered"
        );
        // A water line fills a hollow as open water does.
        let by_the_ditch = Place::new(3, 0);
        assert!(before
            .marked(by_the_ditch, Some(Lift::Lowered))
            .unwrap_err()
            .to_string()
            .contains("touches a ditch"));
        // Raising and levelling beside water are as anywhere.
        let raised = before.marked(by_the_lake, Some(Lift::Raised)).unwrap();
        assert_eq!(raised.lift(by_the_lake), Some(Lift::Raised));
        assert_eq!(raised.marked(by_the_lake, None).unwrap(), before);
        // Away from water a tile is lowered as before.
        let away = Place::new(3, 2);
        let lowered = before.marked(away, Some(Lift::Lowered)).unwrap();
        assert_eq!(lowered.lift(away), Some(Lift::Lowered));
        assert!(map("se sa sa\n sa sa sa\n")
            .marked(Place::new(0, 1), Some(Lift::Lowered))
            .unwrap_err()
            .to_string()
            .starts_with("this sand touches the sea,"));
        // A map that has a hollow beside water already (a start map's dune slack) keeps it and
        // reads back: the rule is for the hand, not for what a map may hold.
        let slack = map("se sa- sa\n sa sa sa\n");
        assert_eq!(slack.lift(Place::new(0, 1)), Some(Lift::Lowered));
        assert_eq!(
            slack
                .marked(Place::new(0, 1), None)
                .unwrap()
                .lift(Place::new(0, 1)),
            None
        );
    }

    #[test]
    fn marking_raises_lowers_and_levels_land_and_refuses_water_in_plain_words() {
        let before = map(SMALL);
        let place = Place::new(0, 0);
        let raised = before.marked(place, Some(Lift::Raised)).unwrap();
        assert_eq!(raised, map("pa+ pa la\n pa he+ pa\nwo pa pa\n"));
        let lowered = raised.marked(place, Some(Lift::Lowered)).unwrap();
        assert_eq!(lowered.lift(place), Some(Lift::Lowered));
        assert_eq!(lowered.marked(place, None).unwrap(), before);

        let lake = before
            .marked(Place::new(0, 2), Some(Lift::Raised))
            .unwrap_err();
        assert_eq!(
            lake.to_string(),
            "lake is open water, which cannot be raised or lowered"
        );
        // Taking a mark off water that has none is nothing, not a refusal.
        assert_eq!(before.marked(Place::new(0, 2), None).unwrap(), before);
        let nothing = before
            .marked(Place::new(5, 5), Some(Lift::Raised))
            .unwrap_err();
        assert_eq!(nothing.to_string(), "there is no tile at row 5, column 5");
    }

    #[test]
    fn erasing_takes_a_tile_away_and_the_others_stay_where_they_are() {
        let before = map(SMALL);
        let after = before.erased(Place::new(1, 1)).unwrap();
        assert_eq!(after, map("pa pa la\n pa .. pa\nwo pa pa\n"));
        assert!(before.erased(Place::new(4, 4)).is_err());

        // The whole north row and the whole west column go, and nothing moves.
        let mut current = before.clone();
        for place in [(0, 0), (0, 1), (0, 2), (1, 0), (2, 0)] {
            current = current.erased(Place::new(place.0, place.1)).unwrap();
        }
        assert_eq!(current.kind(Place::new(1, 1)), Some(TileKind::Heath));
        assert_eq!(current.kind(Place::new(2, 2)), Some(TileKind::Pasture));
        assert_eq!(current.to_string(), "at 1 1\n  he+ pa\npa  pa\n");
        assert_eq!(map(&current.to_string()), current);

        let last = map("pa\n").erased(Place::new(0, 0)).unwrap_err();
        assert!(last.to_string().contains("last tile of a map"), "{last}");
    }
}
