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
//!
//! The ways drawn on a map and the path the generator makes are edited here too, and a change
//! of a tile keeps them as they are.

use crate::api::{Tile, TileMap};
use crate::hex::Hex;
use crate::kinds::{rules, TileKind};
use crate::lift::Lift;
use crate::place::Place;
use crate::point::Point;
use crate::way::Way;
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
        self.with_tiles(tiles)
    }

    /// The map with the tile at `place` raised (`Some(Lift::Raised)`), lowered
    /// (`Some(Lift::Lowered)`) or level again (`None`).
    ///
    /// Refused where there is no tile, and for open water, a pond and a water
    /// line, which cannot be raised or lowered. Lowering is also refused for a
    /// tile that touches water of any kind: a hollow there has nothing to hold
    /// the water back and would fill. The one exception is a tile of a kind whose
    /// cliff can slip (chalk: `kinds::Slips`) that touches the sea and no other
    /// water: it may be lowered there, because what is lowered at the sea is a
    /// landslip, ground that stands metres over the sea in ledges and cannot fill
    /// (`layout/height/ledges.rs`). Beside a lake, a pond or a water line it stays
    /// refused.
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
            let slips = tile.kind.slips().is_some();
            let beside = place
                .hex()
                .neighbours()
                .into_iter()
                .filter_map(|hex| self.tile_at(hex))
                .find(|neighbour| {
                    Lift::refused_on(neighbour.kind).is_some()
                        && !(slips && neighbour.kind.is_sea())
                });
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
        Ok(self.with_tiles(tiles))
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
        Ok(self.with_tiles(tiles))
    }

    /// The map with `way` added to the paths drawn on it.
    ///
    /// Refused when any place of the way, a point every metre along it, is off the map (there is
    /// no tile under it) or in a tile of open water: a lake, the sea or a pond. A water line (a
    /// ditch, a canal, a stream) is no reason: the way crosses it on a bridge. The error says
    /// where the way goes wrong.
    ///
    /// Where an end of the way is at an end of a drawn way of its kind, the two become one, smoothed
    /// through where they met (Pascal 2026-12-13: two paths drawn from left and right that meet
    /// should run smoothly into each other); both ends can join, three ways becoming one. A way
    /// that meets another along its side, a junction, stays a way of its own.
    pub fn with_way(&self, way: Way) -> Result<TileMap, TilesError> {
        self.refusal(&way)?;
        let mut ways = self.ways().to_vec();
        let mut joined = way.clone();
        while let Some((index, longer)) = ways
            .iter()
            .enumerate()
            .find_map(|(index, other)| joined.joined(other).map(|longer| (index, longer)))
        {
            ways.remove(index);
            joined = longer;
        }
        // smoothing the joint moves the line by a metre at most; should that take it into water, the
        // way is added as it was drawn, meeting the other without being joined to it
        if self.refusal(&joined).is_ok() {
            ways.push(joined);
        } else {
            ways = self.ways().to_vec();
            ways.push(way);
        }
        Ok(self.with_ways(ways))
    }

    /// The map with `ways` in place of its own, as they are: none joined to another (they were drawn
    /// with `with_way`, which joins). Refused as `with_way` refuses a way, for the first that cannot be.
    pub(crate) fn with_ways_as_they_are(&self, ways: Vec<Way>) -> Result<TileMap, TilesError> {
        for way in &ways {
            self.refusal(way)?;
        }
        Ok(self.with_ways(ways))
    }

    /// Why `way` cannot be drawn on this map, if it cannot (`with_way`).
    fn refusal(&self, way: &Way) -> Result<(), TilesError> {
        for point in way.sampled() {
            match self.kind_at(Hex::containing(point)) {
                None => {
                    return Err(TilesError::new(format!(
                        "the way leaves the map at {:.1} m east, {:.1} m north: there is no tile there",
                        point.x, point.y
                    )));
                }
                Some(kind) if rules(kind).role.is_still_water() => {
                    return Err(TilesError::new(format!(
                        "the way goes into the {} at {:.1} m east, {:.1} m north: a way crosses a ditch, a canal or a stream on a bridge, but not a lake, a pond or the sea",
                        kind.name(),
                        point.x,
                        point.y
                    )));
                }
                Some(_) => {}
            }
        }
        Ok(())
    }

    /// The map without the parts of its drawn ways that are within `radius` metres of the point
    /// `at` (east and north in metres). A way whose middle is taken away becomes two, a way
    /// with an end taken is shorter, and a piece left shorter than a metre goes too. The map
    /// itself when no way comes that near. The path the generator makes is not touched
    /// (`without_generated_path`).
    pub fn without_ways_near(&self, at: (f64, f64), radius: f64) -> TileMap {
        let centre = Point::new(at.0, at.1);
        let ways = self
            .ways()
            .iter()
            .flat_map(|way| way.without_near(centre, radius))
            .collect();
        self.with_ways(ways)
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
    use crate::way::WayKind;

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
    fn chalk_can_be_lowered_beside_the_sea_for_a_landslip_but_nothing_else_and_not_beside_other_water(
    ) {
        // chalk beside the sea: slipped ground stands metres over the sea and cannot fill
        let coast = map("se ch ch\n ch ch ch\n");
        let chalk = Place::new(0, 1);
        let lowered = coast.marked(chalk, Some(Lift::Lowered)).unwrap();
        assert_eq!(lowered.lift(chalk), Some(Lift::Lowered));
        assert_eq!(lowered.marked(chalk, None).unwrap(), coast);
        // slate cannot slip, and sand has no cliff: both are still refused at the sea
        for kind in ["sl", "sa", "pa"] {
            let other = map(&format!("se {kind} {kind}\n {kind} {kind} {kind}\n"));
            assert!(
                other
                    .marked(Place::new(0, 1), Some(Lift::Lowered))
                    .unwrap_err()
                    .to_string()
                    .contains("touches the sea"),
                "{kind}"
            );
        }
        // chalk beside a lake, a pond or a water line is refused as any land is, and so is chalk
        // that touches the sea and a lake both
        for water in ["la", "po", "di"] {
            let wet = map(&format!("{water} ch ch\n ch ch ch\n"));
            assert!(
                wet.marked(Place::new(0, 1), Some(Lift::Lowered)).is_err(),
                "{water}"
            );
        }
        let both = map("se ch la\n ch ch ch\n");
        assert!(both
            .marked(Place::new(0, 1), Some(Lift::Lowered))
            .unwrap_err()
            .to_string()
            .contains("touches a lake"));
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

    // Ways and the generated path.

    /// Five columns and four rows of pasture with a lake, a pond and the sea among them.
    const MEADOW: &str = "pa pa pa pa pa\n pa pa la pa pa\npa pa pa po pa\n pa pa pa pa se\n";

    fn centre(row: i32, column: i32) -> (f64, f64) {
        Place::new(row, column).centre()
    }

    fn way(kind: WayKind, points: &[(f64, f64)]) -> Way {
        Way::new(kind, points).expect("a way")
    }

    #[test]
    fn a_way_is_part_of_its_map_and_is_written_after_the_rows_and_read_back() {
        let before = map(MEADOW);
        let drawn = way(WayKind::Footpath, &[centre(0, 0), centre(0, 3)]);
        let after = before.with_way(drawn.clone()).unwrap();
        assert!(before.ways().is_empty());
        assert_eq!(after.ways(), std::slice::from_ref(&drawn));
        assert_ne!(after, before);
        assert!(after.has_generated_path());
        let text = after.to_string();
        // The map says where it lies, also in its corner: the points are metres on the grid.
        assert!(text.starts_with("at 0 0\npa "), "{text}");
        assert!(text.ends_with(&format!("{drawn}\n")), "{text}");
        assert_eq!(map(&text), after);
        assert_eq!(map(&text).to_string(), text);
        // A second way follows the first, in the order drawn.
        let track = way(WayKind::Track, &[centre(2, 0), centre(3, 2)]);
        let both = after.with_way(track.clone()).unwrap();
        assert_eq!(both.ways(), [drawn, track]);
        assert_eq!(map(&both.to_string()), both);
    }

    #[test]
    fn a_text_with_ways_keeps_its_tiles_where_it_reads_them_and_one_without_is_moved_as_before() {
        let placed = map(".. pa\n .. wo\nway footpath 40.0,-20.0 60.5,-30.0\n");
        assert_eq!(placed.kind(Place::new(0, 1)), Some(TileKind::Pasture));
        assert_eq!(placed.kind(Place::new(1, 1)), Some(TileKind::Wood));
        assert_eq!(map(&placed.to_string()), placed);
        assert!(placed.to_string().starts_with("at 0 1\n"));
        // Without ways the text is moved to its corner, as it always was.
        assert_eq!(map(".. pa\n .. wo\n"), map("pa\n wo\n"));
        assert_eq!(map("pa\n wo\n").to_string(), "pa\n wo\n");
    }

    #[test]
    fn erasing_the_generated_path_is_written_as_path_off_and_stays_erased() {
        let before = map(MEADOW);
        let erased = before.without_generated_path();
        assert!(before.has_generated_path() && !erased.has_generated_path());
        assert_ne!(erased, before);
        assert_eq!(erased.without_generated_path(), erased);
        let text = erased.to_string();
        assert_eq!(text, format!("{}path off\n", before));
        assert_eq!(map(&text), erased);
        // With a way, the line follows the ways.
        let drawn = erased
            .with_way(way(WayKind::Footpath, &[centre(0, 0), centre(0, 2)]))
            .unwrap();
        assert!(drawn.to_string().ends_with("\npath off\n"));
        assert_eq!(map(&drawn.to_string()), drawn);
        // The word `path` is a line about the path and nothing else.
        let error = TileMap::parse("pa\npath on\n").unwrap_err().to_string();
        assert!(
            error.contains("line 2") && error.contains("path off"),
            "{error}"
        );
    }

    #[test]
    fn the_days_since_a_storm_are_written_as_a_storm_line_and_read_back_and_a_map_without_one_is_as_before(
    ) {
        let before = map(MEADOW);
        assert_eq!(before.days_since_storm(), None);
        let stormy = before.with_days_since_storm(Some(5));
        assert_ne!(stormy, before);
        assert_eq!(stormy.days_since_storm(), Some(5));
        assert_eq!(stormy.to_string(), format!("{before}storm 5\n"));
        assert_eq!(map(&stormy.to_string()), stormy);
        // no line, no say: a map without it is written and read as it always was, and the say can be taken away
        assert_eq!(stormy.with_days_since_storm(None), before);
        assert!(!before.to_string().contains("storm"));
        // after the paths, among them, with ways and the erased path
        let drawn = stormy
            .without_generated_path()
            .with_way(way(WayKind::Footpath, &[centre(0, 0), centre(0, 2)]))
            .unwrap();
        assert!(drawn.to_string().ends_with("path off\nstorm 5\n"));
        assert_eq!(map(&drawn.to_string()), drawn);
        assert_eq!(
            map(&format!("{before}storm 0\npath off\n")).days_since_storm(),
            Some(0)
        );
        // a change of a tile and of a way keeps it
        for after in [
            stormy.painted(Place::new(3, 0), TileKind::Wood),
            stormy.marked(Place::new(3, 0), Some(Lift::Raised)).unwrap(),
            stormy
                .with_way(way(WayKind::Track, &[centre(0, 0), centre(0, 2)]))
                .unwrap(),
        ] {
            assert_eq!(after.days_since_storm(), Some(5));
        }
        // and a line that is no whole number of days, or is there twice, or comes before the rows, is refused
        for (text, wanted) in [
            ("pa\nstorm\n", "storm <days>"),
            ("pa\nstorm 2.5\n", "storm <days>"),
            ("pa\nstorm -1\n", "storm <days>"),
            ("pa\nstorm 3 4\n", "storm <days>"),
            ("pa\nstorm soon\n", "storm <days>"),
            ("pa\nstorm 3\nstorm 4\n", "said once"),
            ("storm 3\npa\n", "before the first row"),
            ("pa\nstorm 3\npa\n", "write the rows first"),
        ] {
            let error = TileMap::parse(text).unwrap_err().to_string();
            assert!(error.contains(wanted), "{text:?}: {error}");
        }
        assert!(TileKind::ALL
            .into_iter()
            .all(|kind| crate::kinds::rules(kind).code != crate::api::STORM_WORD));
    }

    #[test]
    fn a_change_of_a_tile_keeps_the_ways_and_the_erased_path() {
        let drawn = way(WayKind::Track, &[centre(0, 0), centre(0, 2)]);
        let before = map(MEADOW)
            .with_way(drawn.clone())
            .unwrap()
            .without_generated_path();
        for after in [
            before.painted(Place::new(3, 0), TileKind::Wood),
            before.marked(Place::new(3, 0), Some(Lift::Raised)).unwrap(),
            before.erased(Place::new(3, 0)).unwrap(),
        ] {
            assert_eq!(after.ways(), std::slice::from_ref(&drawn));
            assert!(!after.has_generated_path());
        }
    }

    const FIELDS: &str =
        "pa pa pa pa pa\n pa pa pa pa pa\npa pa pa pa pa\n pa pa pa pa pa\npa pa pa pa pa\n";

    /// The ends of `way`, as metres.
    fn ends(way: &Way) -> ((f64, f64), (f64, f64)) {
        let points = way.points();
        (points[0], points[points.len() - 1])
    }

    fn rounded(point: (f64, f64)) -> (f64, f64) {
        (
            (point.0 * 10.0).round() / 10.0,
            (point.1 * 10.0).round() / 10.0,
        )
    }

    #[test]
    fn two_ways_drawn_towards_each_other_become_one_that_bends_smoothly_where_they_met() {
        let fields = map(FIELDS);
        let joint = centre(2, 2);
        // one from the west to the middle, then one from the north to the middle: a right angle
        let from_the_west = way(WayKind::Footpath, &[centre(2, 0), joint]);
        let from_the_north = way(WayKind::Footpath, &[centre(0, 2), joint]);
        let joined = fields
            .with_way(from_the_west)
            .unwrap()
            .with_way(from_the_north)
            .unwrap();
        let [one] = joined.ways() else {
            panic!("one way: {:?}", joined.ways());
        };
        assert_eq!(ends(one), (rounded(centre(0, 2)), rounded(centre(2, 0))));
        // the corner is rounded: the way passes well inside it
        let nearest = one
            .points()
            .iter()
            .map(|point| (point.0 - joint.0).hypot(point.1 - joint.1))
            .fold(f64::MAX, f64::min);
        assert!(nearest > 1.0, "{nearest} m from the corner");
        // it reads back from its text as it is
        assert_eq!(map(&joined.to_string()), joined);
    }

    #[test]
    fn a_way_between_two_ends_joins_both_and_a_junction_or_another_kind_stays_apart() {
        let fields = map(FIELDS);
        let west = way(WayKind::Track, &[centre(2, 0), centre(2, 1)]);
        let east = way(WayKind::Track, &[centre(2, 4), centre(2, 3)]);
        let between = way(WayKind::Track, &[centre(2, 1), centre(2, 3)]);
        let three = fields
            .with_way(west)
            .unwrap()
            .with_way(east)
            .unwrap()
            .with_way(between)
            .unwrap();
        let [one] = three.ways() else {
            panic!("one way: {:?}", three.ways());
        };
        let (first, last) = ends(one);
        let mut both = [first, last];
        both.sort_by(|one, other| one.0.total_cmp(&other.0));
        assert_eq!(both, [rounded(centre(2, 0)), rounded(centre(2, 4))]);
        // a way that ends on its side is a junction: two ways
        let side = way(WayKind::Track, &[centre(0, 2), centre(2, 2)]);
        assert_eq!(three.with_way(side).unwrap().ways().len(), 2);
        // a footpath that ends where a track ends is not the track
        let lone = fields
            .with_way(way(WayKind::Track, &[centre(2, 0), centre(2, 2)]))
            .unwrap()
            .with_way(way(WayKind::Footpath, &[centre(0, 2), centre(2, 2)]))
            .unwrap();
        assert_eq!(lone.ways().len(), 2);
    }

    #[test]
    fn a_way_is_refused_where_it_goes_into_open_water_or_off_the_map_and_the_error_says_where() {
        let before = map(MEADOW);
        // The lake is at row 1, column 2, the pond at row 2, column 3, the sea at row 3, column 4.
        for (place, name) in [((1, 2), "lake"), ((2, 3), "pond"), ((3, 4), "sea")] {
            let (east, north) = centre(place.0, place.1);
            let refusal = before
                .with_way(way(
                    WayKind::Footpath,
                    &[(east - 30.0, north), (east, north)],
                ))
                .unwrap_err()
                .to_string();
            assert!(
                refusal.starts_with(&format!("the way goes into the {name} at ")),
                "{refusal}"
            );
            assert!(refusal.contains("m east,"), "{refusal}");
        }
        // The error names the first place that is wrong, a metre at a time: the way walks
        // from the pasture into the lake.
        let (east, north) = centre(1, 2);
        let message = before
            .with_way(way(
                WayKind::Footpath,
                &[(east - 40.0, north), (east, north)],
            ))
            .unwrap_err()
            .to_string();
        let at: f64 = message
            .split(" at ")
            .nth(1)
            .and_then(|rest| rest.split(" m east").next())
            .and_then(|number| number.parse().ok())
            .expect("a place in the message");
        assert!((east - 40.0..east).contains(&at), "{message}");
        // Off the map: north of row 0 there is no tile.
        let (east, north) = centre(0, 1);
        let off = before
            .with_way(way(
                WayKind::Footpath,
                &[(east, north), (east, north + 60.0)],
            ))
            .unwrap_err()
            .to_string();
        assert!(off.starts_with("the way leaves the map at "), "{off}");
        // Nothing was added by the refusals.
        assert!(before.ways().is_empty());
    }

    #[test]
    fn a_way_may_cross_a_water_line_because_it_is_bridged() {
        let before = map("pa di pa\n pa di pa\npa di pa\n");
        let across = way(WayKind::Footpath, &[centre(1, 0), centre(1, 2)]);
        assert!(before.with_way(across).is_ok());
    }

    #[test]
    fn erasing_the_middle_of_a_way_splits_it_and_the_end_of_a_way_shortens_it() {
        let (west, north) = centre(1, 0);
        let (east, _) = centre(1, 3);
        let (_, south) = centre(2, 0);
        let map = map("pa pa pa pa\n pa pa pa pa\npa pa pa pa\n")
            .with_way(way(WayKind::Track, &[(west, north), (east, north)]))
            .unwrap()
            .with_way(way(WayKind::Footpath, &[(west, south), (east, south)]))
            .unwrap();
        let middle = (west + (east - west) / 2.0, north + 1.0);
        let split = map.without_ways_near(middle, 8.0);
        let kinds: Vec<WayKind> = split.ways().iter().map(Way::kind).collect();
        // The track became two, the footpath a row south is out of reach and is the same.
        assert_eq!(kinds, [WayKind::Track, WayKind::Track, WayKind::Footpath]);
        assert_eq!(split.ways()[2], map.ways()[1]);
        let near_the_middle = |way: &Way| {
            way.points()
                .iter()
                .any(|point| (point.0 - middle.0).hypot(point.1 - middle.1) < 7.9)
        };
        assert!(!split.ways().iter().any(near_the_middle));
        // The text of the result reads back.
        assert_eq!(TileMap::parse(&split.to_string()).unwrap(), split);
        // An end taken off leaves one way, shorter.
        let shorter = map.without_ways_near((west, north), 10.0);
        assert_eq!(shorter.ways().len(), 2);
        assert!(shorter.ways()[0].points()[0].0 > west + 9.0);
        // Nowhere near a way: the same map.
        assert_eq!(map.without_ways_near((west, north + 200.0), 10.0), map);
        // Taking all of a way takes the way; the generated path is not a way.
        let none = map.without_ways_near((west + 20.0, north), 500.0);
        assert!(none.ways().is_empty() && none.has_generated_path());
    }

    #[test]
    fn the_lines_about_the_paths_are_read_strictly_and_say_which_line() {
        for (text, message) in [
            ("way footpath 1,2 3,4\npa\n", "line 1"),
            ("pa\nway footpath 1,2\n", "at least two points"),
            ("pa\nway road 1,2 3,4\n", "`road` is not a kind of way"),
            ("pa\nway footpath 1,2 3;4\n", "`3;4` is not a point"),
            (
                "pa\nway footpath 1,2 3,4\npa\n",
                "comes after a line about the paths",
            ),
        ] {
            let error = TileMap::parse(text).unwrap_err().to_string();
            assert!(error.contains(message), "{text}: {error}");
        }
        assert!(TileMap::parse("pa\n# a note\nway footpath 1,2 3,4\n\npath off\n").is_ok());
        assert!(!TileKind::ALL
            .into_iter()
            .any(|kind| ["way", "path"].contains(&crate::kinds::rules(kind).code)));
    }
}
