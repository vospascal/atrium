//! Tests of the share code: that a map comes back exactly, that a code stays
//! short, that a wrong code is refused and never read as another map, and that
//! what a number in a code means does not change under it.

use std::collections::BTreeMap;

use super::base32;
use super::bits::{BitReader, BitWriter};
use super::format::{self, Change, Code, Reach, FORMAT_VERSION, MOST_ROWS_OR_COLUMNS};
use super::tile_code::KINDS;
use super::way_code::Paths;
use crate::api::{column_of, hex_at, Tile, TileMap};
use crate::kinds::TileKind;
use crate::lift::Lift;
use crate::start::Coast;

/// The start version of the codes the tests forge: the Dutch coast's, coast number 0.
fn start_version() -> u64 {
    Coast::Dutch.version()
}
use crate::way::{Way, WayKind};
use crate::{Place, Start};

const SEEDS: u64 = 20;

fn start(columns: usize, rows: usize) -> Start {
    Start::new(columns, rows).unwrap()
}

/// The characters of a code, without the dashes.
fn characters(code: &str) -> usize {
    code.chars().filter(|character| *character != '-').count()
}

/// Where each tile of `map` is, as (row, column) in the text form.
fn places(map: &TileMap) -> BTreeMap<(i32, i32), Tile> {
    map.tiles()
        .map(|(hex, tile)| ((hex.r, column_of(hex)), tile))
        .collect()
}

fn map_of(places: BTreeMap<(i32, i32), Tile>) -> TileMap {
    TileMap::from_tiles(
        places
            .into_iter()
            .map(|((row, column), tile)| (hex_at(row, column), tile))
            .collect(),
    )
}

/// A small deterministic dice, so that the changes of a test are the same on every run.
struct Dice(u64);

impl Dice {
    fn below(&mut self, count: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % count
    }
}

/// `start` with `count` tiles changed: another kind, a mark, a tile taken away (never one of the
/// first row or column, which would move the whole map) or a tile added beyond the start's
/// rectangle (to the east and the south of it), mixed by the dice.
fn changed(start_map: &TileMap, columns: usize, rows: usize, count: usize, seed: u64) -> TileMap {
    let mut places = places(start_map);
    let mut dice = Dice(seed);
    let mut touched = 0;
    while touched < count {
        let place = match dice.below(10) {
            // Beyond the rectangle: east of it, or below it.
            0 => (
                dice.below(rows + 3) as i32,
                (columns + dice.below(4)) as i32,
            ),
            1 => ((rows + dice.below(3)) as i32, dice.below(columns) as i32),
            _ => (
                1 + dice.below(rows - 1) as i32,
                1 + dice.below(columns - 1) as i32,
            ),
        };
        let kind = KINDS[dice.below(KINDS.len())];
        let tile = match dice.below(4) {
            0 if place.0 < rows as i32 && place.1 < columns as i32 => None,
            1 if Lift::refused_on(kind).is_none() => Some(Tile {
                kind,
                lift: Some(Lift::Raised),
            }),
            2 if Lift::refused_on(kind).is_none() => Some(Tile {
                kind,
                lift: Some(Lift::Lowered),
            }),
            _ => Some(Tile::plain(kind)),
        };
        if places.get(&place).copied() == tile {
            continue;
        }
        match tile {
            Some(tile) => places.insert(place, tile),
            None => places.remove(&place),
        };
        touched += 1;
    }
    map_of(places)
}

#[test]
fn a_start_map_shared_with_its_own_start_and_seed_is_a_short_code_that_reads_back_the_same_map() {
    let start = start(30, 26);
    let mut longest = 0;
    for seed in 1..=SEEDS {
        let map = TileMap::started(&start, seed);
        let code = map.shared(&start, seed);
        longest = longest.max(characters(&code));
        // 15 characters for a seed under 8 and 16 for one under 64 (44 or 48 bits of header, 5 of
        // paths, 4 of the days since a storm, 4 of the coast and the checksum, in characters of
        // five bits): a seed under 8 is 4 bits and under 64 is 8. It was 12 for both in format 1,
        // which had one number for how far a map reaches and not three, 12 and 13 in format 2,
        // which had no paths, 13 and 14 in format 3, which had no days since a storm, and 14 and
        // 15 in formats 4 and 5, which had no coast.
        assert!(characters(&code) <= 16, "seed {seed}: {code}");
        assert_eq!(TileMap::from_shared(&code).unwrap(), map, "seed {seed}");
    }
    assert_eq!(longest, 16);
}

#[test]
fn a_code_is_lower_case_base32_in_groups_of_five_joined_by_dashes() {
    let start = start(30, 26);
    let map = changed(&TileMap::started(&start, 3), 30, 26, 100, 5);
    let code = map.shared(&start, 3);
    let groups: Vec<&str> = code.split('-').collect();
    assert!(groups.len() > 20);
    for (index, group) in groups.iter().enumerate() {
        assert!(
            group.len() == 5 || (index == groups.len() - 1 && (1..=5).contains(&group.len())),
            "{code}"
        );
        assert!(
            group
                .chars()
                .all(|character| "0123456789abcdefghjkmnpqrstvwxyz".contains(character)),
            "{code}"
        );
    }
}

#[test]
fn changing_one_ten_and_a_hundred_tiles_reads_back_exactly_and_costs_three_characters_a_tile_at_most(
) {
    let start = start(30, 26);
    let (mut grown, mut tiles) = (0, 0);
    for (count, most_a_tile) in [(1, 5.0), (10, 3.5), (100, 3.0)] {
        let mut growth_of_these = 0;
        for seed in 1..=SEEDS {
            let started = TileMap::started(&start, seed);
            let crafted = changed(&started, 30, 26, count, seed * 977 + count as u64);
            assert_ne!(crafted, started);
            let code = crafted.shared(&start, seed);
            assert_eq!(
                TileMap::from_shared(&code).unwrap(),
                crafted,
                "{count} changes, seed {seed}"
            );
            growth_of_these += characters(&code) - characters(&started.shared(&start, seed));
        }
        // One tile cannot be written in less than its position (about ten bits) and its tile
        // (seven bits): over three characters, so it is allowed five. Ten tiles spread over the whole
        // start are 8 bits of position and 7 of tile each: 3.3 characters measured, where the
        // least any code could take is about 3 (the 7 bits of the tile and 8 of the position
        // among some 800); a hundred are close together and cost 2.4, one 3.6 (a whole position).
        // Together the three are 2.5 a tile, under three.
        let a_tile = growth_of_these as f64 / (SEEDS as usize * count) as f64;
        assert!(a_tile <= most_a_tile, "{count} changes: {a_tile} a tile");
        grown += growth_of_these;
        tiles += SEEDS as usize * count;
    }
    assert!(grown as f64 / tiles as f64 <= 3.0);
}

#[test]
fn tiles_removed_and_added_beyond_the_rectangle_of_the_start_are_in_the_code() {
    let start = start(20, 16);
    let started = TileMap::started(&start, 4);
    let mut places = places(&started);
    // The first row and column stay: the map is moved to its corner.
    places.remove(&(5, 7));
    places.remove(&(6, 7));
    places.insert((20, 3), Tile::plain(TileKind::Wood));
    places.insert((3, 45), Tile::plain(TileKind::Sea));
    let crafted = map_of(places);
    let code = crafted.shared(&start, 4);
    assert_eq!(TileMap::from_shared(&code).unwrap(), crafted);
    // Four changed tiles, and positions counted in a width of 66 columns, because of the tile at
    // column 45 (a gap in a wider map is a bigger number): 25 characters.
    assert!(characters(&code) <= 30, "{code}");
}

#[test]
fn a_map_that_moves_to_its_corner_is_still_the_map_that_was_shared() {
    // Take away the whole first row and the whole first column: the map is moved, and every
    // tile of it differs from the start's, and it still reads back as it is.
    let start = start(20, 16);
    let started = TileMap::started(&start, 2);
    let places: BTreeMap<(i32, i32), Tile> = places(&started)
        .into_iter()
        .filter(|((row, column), _)| *row > 0 && *column > 0)
        .collect();
    let crafted = map_of(places);
    assert_eq!(
        TileMap::from_shared(&crafted.shared(&start, 2)).unwrap(),
        crafted
    );
}

#[test]
fn any_map_can_be_shared_against_any_start_and_reads_back_exactly_the_eighteen_sketches_on_a_20_by_16_start(
) {
    let folder = format!(
        "{}/../../art/map/tiles/sketches",
        env!("CARGO_MANIFEST_DIR")
    );
    let mut paths: Vec<_> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "map"))
        .collect();
    paths.sort();
    assert_eq!(paths.len(), 18, "{paths:?}");
    let start = start(20, 16);
    for path in paths {
        let map = TileMap::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let code = map.shared(&start, 1);
        assert_eq!(
            TileMap::from_shared(&code).unwrap(),
            map,
            "{}: {code}",
            path.display()
        );
    }
}

#[test]
fn every_kind_with_every_mark_it_can_carry_reads_back_and_the_kind_numbers_are_the_first_codes() {
    // A new kind goes at the end of `KINDS` and this list, and raises the format version.
    let names: Vec<&str> = KINDS.iter().map(|kind| kind.name()).collect();
    assert_eq!(
        names,
        [
            "pasture", "meadow", "hay", "damp", "crop", "bulbs", "orchard", "wood", "carr",
            "heath", "bog", "sand", "marsh", "lake", "sea", "pond", "stream", "ditch", "canal",
            "dike", "willows", "chalk", "slate"
        ]
    );
    for kind in TileKind::ALL {
        assert!(KINDS.contains(&kind), "{kind:?} has no number in a code");
    }
    assert_eq!(FORMAT_VERSION, 6);
    let mut text = String::new();
    for kind in KINDS {
        let code = crate::kinds::rules(kind).code;
        text.push_str(&format!("{code} "));
        if Lift::refused_on(kind).is_none() {
            text.push_str(&format!("{code}+ {code}- "));
        }
    }
    let map = TileMap::parse(&text).unwrap();
    let start = start(20, 16);
    let code = map.shared(&start, 9);
    assert_eq!(TileMap::from_shared(&code).unwrap(), map);
}

#[test]
fn reading_ignores_case_spaces_and_dashes_and_reads_o_as_0_and_i_and_l_as_1() {
    let start = start(30, 26);
    // A code with a 0 and a 1 in it, and with changes, so that it is not the shortest.
    let (map, code) = (1..)
        .map(|seed| {
            let map = changed(&TileMap::started(&start, seed), 30, 26, 10, seed);
            let code = map.shared(&start, seed);
            (map, code)
        })
        .find(|(_, code)| code.contains('0') && code.contains('1'))
        .unwrap();
    let plain: String = code.chars().filter(|character| *character != '-').collect();
    for variant in [
        code.to_uppercase(),
        plain.clone(),
        plain.to_uppercase(),
        code.replace('-', " "),
        code.replace('-', "  \n\t"),
        format!("  {code}  "),
        code.replace('0', "o"),
        code.replace('0', "O"),
        code.replace('1', "i"),
        code.replace('1', "I"),
        code.replace('1', "l"),
        code.replace('1', "L").to_uppercase(),
        code.replace('0', "o").replace('1', "l").to_uppercase(),
    ] {
        assert_eq!(TileMap::from_shared(&variant).unwrap(), map, "{variant:?}");
    }
}

#[test]
fn a_character_that_is_not_base32_is_refused_and_named() {
    let start = start(20, 16);
    let code = TileMap::started(&start, 1).shared(&start, 1);
    for wrong in ['u', 'U', '!', '_', 'é', '+'] {
        let message = TileMap::from_shared(&format!("{code}{wrong}"))
            .unwrap_err()
            .to_string();
        assert!(
            message.contains(&format!("`{wrong}` is not a character of a share code")),
            "{message}"
        );
    }
}

#[test]
fn changing_any_single_character_of_a_code_to_another_is_refused() {
    let start = start(30, 26);
    let started = TileMap::started(&start, 6);
    let codes = [
        started.shared(&start, 6),
        changed(&started, 30, 26, 10, 1).shared(&start, 6),
        changed(&started, 30, 26, 100, 2).shared(&start, 6),
    ];
    let alphabet: Vec<char> = "0123456789abcdefghjkmnpqrstvwxyz".chars().collect();
    let mut tried = 0;
    for code in codes {
        let plain: Vec<char> = code.chars().filter(|character| *character != '-').collect();
        for at in 0..plain.len() {
            for other in &alphabet {
                if *other == plain[at] {
                    continue;
                }
                let mut mistyped = plain.clone();
                mistyped[at] = *other;
                let text: String = mistyped.into_iter().collect();
                let message = TileMap::from_shared(&text)
                    .expect_err(&format!("character {at} of {code} read as {other}"))
                    .to_string();
                assert!(message.contains("checksum"), "{message}");
                tried += 1;
            }
        }
    }
    assert!(tried > 8000, "{tried} mistyped codes");
}

#[test]
fn a_cut_or_a_lengthened_code_is_refused() {
    let start = start(30, 26);
    let map = changed(&TileMap::started(&start, 6), 30, 26, 10, 3);
    let code = map.shared(&start, 6);
    let plain: String = code.chars().filter(|character| *character != '-').collect();
    for cut in 0..plain.len() {
        assert!(TileMap::from_shared(&plain[..cut]).is_err(), "cut at {cut}");
    }
    for more in ["0", "00000", "z"] {
        assert!(TileMap::from_shared(&format!("{plain}{more}")).is_err());
    }
    let message = TileMap::from_shared("").unwrap_err().to_string();
    assert!(message.contains("too short"), "{message}");
}

/// The text of a code made with bits that `encode` would never write: the nine numbers of the
/// header, then whatever `body` writes.
fn forged(header: [u64; 9], body: impl FnOnce(&mut BitWriter)) -> String {
    let mut writer = BitWriter::default();
    for number in header {
        writer.write_number(number);
    }
    body(&mut writer);
    // no paths: the generated path is not erased and no way is drawn; no days since a storm; the
    // Dutch coast
    writer.write(0, 1);
    writer.write_number(0);
    writer.write_number(0);
    writer.write_number(0);
    format::seal(writer)
}

/// The header of an honest code of a 20 by 16 start at seed 1 with this many changes.
fn header(changes: u64) -> [u64; 9] {
    [FORMAT_VERSION, start_version(), 20, 16, 1, 0, 0, 0, changes]
}

#[test]
fn a_code_with_another_start_version_is_refused_with_the_message_about_an_older_version() {
    let start = start(20, 16);
    let map = TileMap::started(&start, 1);
    let honest = Code {
        format_version: FORMAT_VERSION,
        start_version: start_version(),
        columns: 20,
        rows: 16,
        seed: 1,
        reach: Reach::default(),
        changes: Vec::new(),
        paths: Paths::default(),
        days_since_storm: None,
        coast: 0,
    };
    assert_eq!(TileMap::from_shared(&format::encode(&honest)).unwrap(), map);
    let older = format::encode(&Code {
        start_version: start_version() - 1,
        ..honest.clone()
    });
    let message = TileMap::from_shared(&older).unwrap_err().to_string();
    assert!(
        message.contains("made by an older version of the start maps"),
        "{message}"
    );
    let newer = format::encode(&Code {
        start_version: start_version() + 1,
        ..honest.clone()
    });
    let message = TileMap::from_shared(&newer).unwrap_err().to_string();
    assert!(
        message.contains("made by a newer version of the start maps"),
        "{message}"
    );
    for (format_version, wanted) in [
        (FORMAT_VERSION - 1, "older version of the share format"),
        (FORMAT_VERSION + 1, "newer version of the share format"),
    ] {
        let code = format::encode(&Code {
            format_version,
            ..honest.clone()
        });
        let message = TileMap::from_shared(&code).unwrap_err().to_string();
        assert!(message.contains(wanted), "{message}");
    }
}

#[test]
fn a_start_the_start_maps_refuse_a_position_off_the_map_a_tile_that_is_no_kind_and_a_mark_on_water_are_refused_in_words(
) {
    let refused = |code: String, wanted: &str| {
        let message = TileMap::from_shared(&code).unwrap_err().to_string();
        assert!(message.contains(wanted), "{wanted}: {message}");
    };
    // A start of 5 by 5.
    refused(
        forged(
            [FORMAT_VERSION, start_version(), 5, 5, 1, 0, 0, 0, 0],
            |_| {},
        ),
        "at least 20 columns by 16 rows",
    );
    // A change at a row no map has.
    refused(
        forged(header(1), |writer| {
            writer.write_number(MOST_ROWS_OR_COLUMNS * 20);
            writer.write(1, 5);
            writer.write(0, 2);
        }),
        "no map can have one",
    );
    // A kind number that is no kind (24 of 23), a mark that is no mark, a mark on a lake.
    refused(
        forged(header(1), |writer| {
            writer.write_number(0);
            writer.write(24, 5);
            writer.write(0, 2);
        }),
        "is no kind of tile",
    );
    refused(
        forged(header(1), |writer| {
            writer.write_number(0);
            writer.write(1, 5);
            writer.write(3, 2);
        }),
        "neither raised nor lowered",
    );
    refused(
        forged(header(1), |writer| {
            writer.write_number(0);
            writer.write(14, 5);
            writer.write(1, 2);
        }),
        "a changed lake tile is raised or lowered, but open water cannot be",
    );
    // A change that leaves the start's tile as it is: the first tile of the start at seed 1 is the sea.
    let start = start(20, 16);
    let first = *places(&TileMap::started(&start, 1)).get(&(0, 0)).unwrap();
    refused(
        forged(header(1), |writer| {
            writer.write_number(0);
            super::tile_code::write(writer, Some(first));
        }),
        "leaves the tile as the start map has it",
    );
    // More bits than the code says, after its paths, its days since a storm and its coast.
    let mut writer = BitWriter::default();
    for number in header(0) {
        writer.write_number(number);
    }
    writer.write(0, 1);
    writer.write_number(0);
    writer.write_number(0);
    writer.write_number(0);
    writer.write(0b1, 3);
    refused(format::seal(writer), "more in it than it says");
    // A coast number that is no coast.
    let mut writer = BitWriter::default();
    for number in header(0) {
        writer.write_number(number);
    }
    writer.write(0, 1);
    writer.write_number(0);
    writer.write_number(0);
    writer.write_number(Coast::ALL.len() as u64);
    refused(format::seal(writer), "a coast this program does not have");
    // Every tile taken away.
    let everywhere = |writer: &mut BitWriter| {
        for _ in 0..20 * 16 {
            writer.write_number(0);
            writer.write(0, 5);
        }
    };
    refused(
        forged(
            [FORMAT_VERSION, start_version(), 20, 16, 1, 0, 0, 0, 320],
            everywhere,
        ),
        "no tiles",
    );
}

#[test]
fn numbers_in_groups_of_four_bits_read_back_and_a_number_too_big_is_refused() {
    for value in [0, 1, 7, 8, 63, 64, 511, 512, 1 << 31, u64::MAX] {
        let mut writer = BitWriter::default();
        writer.write_number(value);
        let expected_groups = (64 - value.leading_zeros()).max(1).div_ceil(3);
        assert_eq!(writer.len(), expected_groups as usize * 4, "{value}");
        let bits = writer.into_bits();
        let mut reader = BitReader::new(&bits);
        assert_eq!(reader.read_number().unwrap(), value);
        assert!(reader.rest().is_empty());
    }
    // 23 groups of three bits is 69: more than a number has.
    let mut writer = BitWriter::default();
    for _ in 0..22 {
        writer.write(0b1111, 4);
    }
    writer.write(0b0111, 4);
    let bits = writer.into_bits();
    let message = BitReader::new(&bits).read_number().unwrap_err().to_string();
    assert!(message.contains("too big"), "{message}");
    let text = base32::write(&[true, false, false, false, true]);
    assert_eq!(text, "h");
}

#[test]
fn a_map_grown_to_the_north_and_the_west_is_shared_and_read_back_at_the_same_places() {
    let start = start(20, 16);
    let started = TileMap::started(&start, 2);
    let grown = started
        .painted(Place::new(-1, 3), TileKind::Wood)
        .painted(Place::new(-2, 3), TileKind::Heath)
        .painted(Place::new(4, -1), TileKind::Sand)
        .painted(Place::new(4, -2), TileKind::Sea)
        .painted(Place::new(16, 5), TileKind::Hay)
        .painted(Place::new(7, 20), TileKind::Meadow);
    let code = grown.shared(&start, 2);
    let read = TileMap::from_shared(&code).unwrap();
    assert_eq!(read, grown);
    assert_eq!(read.kind(Place::new(-2, 3)), Some(TileKind::Heath));
    assert_eq!(read.kind(Place::new(4, -2)), Some(TileKind::Sea));
    // Every tile of the start is where it was: growing costs the new tiles and nothing else.
    for (hex, tile) in started.tiles() {
        assert_eq!(read.tile_at(hex), Some(tile));
    }
    let growth = characters(&code) - characters(&started.shared(&start, 2));
    assert!(growth <= 6 * 5, "{growth} characters for six tiles: {code}");
}

#[test]
fn a_map_whose_north_row_and_west_column_were_erased_is_shared_as_those_tiles_and_no_more() {
    let start = start(20, 16);
    let started = TileMap::started(&start, 2);
    let mut trimmed = started.clone();
    for column in 0..20 {
        trimmed = trimmed.erased(Place::new(0, column)).unwrap();
    }
    for row in 1..16 {
        trimmed = trimmed.erased(Place::new(row, 0)).unwrap();
    }
    let code = trimmed.shared(&start, 2);
    assert_eq!(TileMap::from_shared(&code).unwrap(), trimmed);
    // 35 tiles taken away; were the map moved to its new corner, all 285 others would differ.
    assert!(characters(&code) <= 12 + 35 * 3, "{code}");
}

#[test]
fn the_bit_layout_of_a_code_is_frozen_a_known_code_is_this_text_and_reads_as_this() {
    // The layout is frozen by this: a change to it that is not a new format version fails here.
    // It does not depend on the start rules, which each coast's `VERSION` and the snapshots of
    // the start tests freeze, so the versions are written out. A code is refused when its start
    // version is not its coast's, so this one is made again, and only its version field and
    // the checksum at the end differ, when the chalk coast's version is raised.
    // Format 2 (2026-12-09) counts how far a map reaches to the north and the west as well as to
    // the east, so the known code has a tile two rows north and one column west of the start.
    // Format 3 (2026-12-13) holds the paths after the tiles: the known code has the generated path
    // erased and a track of four points. Format 4 (2026-12-18) holds the days since a storm after the
    // paths: the known code says 5. Format 5 (2026-12-19) has chalk and slate, kind numbers 22 and 23:
    // the known code has a raised chalk tile. Format 6 (2026-12-20) holds the coast of the start
    // after the days, and the start version is that coast's own: the known code says 1, the chalk
    // coast, at its version 1.
    let code = Code {
        format_version: 6,
        start_version: 1,
        columns: 30,
        rows: 26,
        seed: 7,
        reach: Reach {
            north: 2,
            west: 1,
            east: 3,
        },
        changes: vec![
            Change {
                row: -2,
                column: -1,
                tile: Some(Tile::plain(TileKind::Sand)),
            },
            Change {
                row: 0,
                column: 31,
                tile: Some(Tile::plain(TileKind::Wood)),
            },
            Change {
                row: 4,
                column: 2,
                tile: Some(Tile {
                    kind: TileKind::Heath,
                    lift: Some(Lift::Raised),
                }),
            },
            Change {
                row: 5,
                column: 3,
                tile: Some(Tile {
                    kind: TileKind::Chalk,
                    lift: Some(Lift::Raised),
                }),
            },
            Change {
                row: 27,
                column: 0,
                tile: None,
            },
        ],
        paths: Paths {
            generated_erased: true,
            ways: vec![Way::from_decimetres(
                WayKind::Track,
                vec![(1200, -400), (1210, -410), (1221, -419), (1231, -430)],
            )
            .unwrap()],
        },
        days_since_storm: Some(5),
        coast: 1,
    };
    assert_eq!(format::encode(&code), KNOWN_CODE);
    assert_eq!(format::decode(KNOWN_CODE).unwrap(), code);
}

const KNOWN_CODE: &str = "c7ht6-wgka1-gqga1-b8n6j-b66v2-124na-qvmzz-tptwz-msjxc-5hq9";

/// A way drawn by hand from `from` to `to`: a wavering line, smoothed as the window smooths one.
fn drawn_way(kind: WayKind, from: (f64, f64), to: (f64, f64)) -> Way {
    let wavering: Vec<(f64, f64)> = (0..=80)
        .map(|step| {
            let along = f64::from(step) / 80.0;
            let wobble = (along * 23.0).sin() * 1.5 + (along * 5.0).cos() * 4.0;
            (
                from.0 + (to.0 - from.0) * along + wobble,
                from.1 + (to.1 - from.1) * along - wobble * 0.5,
            )
        })
        .collect();
    Way::new(kind, &crate::smoothed_line(&wavering)).unwrap()
}

#[test]
fn a_map_with_ways_drawn_on_it_and_its_generated_path_erased_reads_back_exactly() {
    let start = start(30, 26);
    let (centre, east) = (Place::new(13, 12).centre(), Place::new(13, 18).centre());
    let north = Place::new(8, 15).centre();
    let footpath = drawn_way(WayKind::Footpath, centre, east);
    let track = drawn_way(WayKind::Track, north, Place::new(18, 15).centre());
    // one drawn towards the footpath's end from the other side: the two become one
    let end = footpath.decimetres().last().unwrap();
    let joining = drawn_way(
        WayKind::Footpath,
        Place::new(18, 22).centre(),
        (f64::from(end.0) / 10.0, f64::from(end.1) / 10.0),
    );
    let metres = |way: &Way| {
        way.points()
            .windows(2)
            .map(|pair| (pair[1].0 - pair[0].0).hypot(pair[1].1 - pair[0].1))
            .sum::<f64>()
    };
    // the ground under them made pasture first: the code holds those tiles too
    let seed = 1;
    let started = (7..=19)
        .flat_map(|row| (10..=23).map(move |column| Place::new(row, column)))
        .fold(TileMap::started(&start, seed), |map, place| {
            map.painted(place, TileKind::Pasture)
        });
    let drawn = started
        .with_way(footpath)
        .and_then(|map| map.with_way(track))
        .and_then(|map| map.with_way(joining))
        .unwrap();
    let bare = characters(&started.shared(&start, seed));
    assert_eq!(drawn.ways().len(), 2);
    for map in [drawn.clone(), drawn.without_generated_path()] {
        let code = map.shared(&start, seed);
        assert_eq!(TileMap::from_shared(&code).unwrap(), map, "{code}");
    }
    let code = drawn.shared(&start, seed);
    let length: f64 = drawn.ways().iter().map(metres).sum();
    let per_metre = (characters(&code) - bare) as f64 / length;
    eprintln!(
        "{} m of ways: {} characters more than the start's {bare}, {per_metre:.2} a metre",
        length.round(),
        characters(&code) - bare
    );
    // a smoothed way has a point a metre, and a point costs about 5 bits: a character a metre
    assert!(per_metre < 1.1, "{per_metre:.2} characters a metre");
    // the generated path erased and no way: a bit, and the code is as long as the start's
    assert!(characters(&started.without_generated_path().shared(&start, seed)) <= bare + 1);
}

#[test]
fn a_code_with_a_way_into_open_water_or_of_no_kind_is_refused_in_words() {
    let start = start(20, 16);
    let map = TileMap::started(&start, 1);
    let water = places(&map)
        .into_iter()
        .find(|(_, tile)| matches!(tile.kind, TileKind::Lake | TileKind::Sea))
        .map(|((row, column), _)| Place::new(row, column).centre())
        .expect("a start with open water");
    let code = |ways: Vec<Way>| {
        format::encode(&Code {
            format_version: FORMAT_VERSION,
            start_version: start_version(),
            columns: 20,
            rows: 16,
            seed: 1,
            reach: Reach::default(),
            changes: Vec::new(),
            paths: Paths {
                generated_erased: false,
                ways,
            },
            days_since_storm: None,
            coast: 0,
        })
    };
    let into = Way::new(
        WayKind::Footpath,
        &[(water.0 - 1.0, water.1), (water.0 + 1.0, water.1)],
    )
    .unwrap();
    let message = TileMap::from_shared(&code(vec![into]))
        .unwrap_err()
        .to_string();
    assert!(message.contains("the way goes into the"), "{message}");
    // a kind of way with no number
    let mut writer = BitWriter::default();
    for number in header(0) {
        writer.write_number(number);
    }
    writer.write(0, 1);
    writer.write_number(1);
    writer.write_number(7);
    let message = TileMap::from_shared(&format::seal(writer))
        .unwrap_err()
        .to_string();
    assert!(
        message.contains("is not the number of a kind of way"),
        "{message}"
    );
}

#[test]
fn a_code_carries_the_days_since_a_storm_and_a_map_that_says_none_has_none() {
    let start = start(20, 16);
    let map = TileMap::started(&start, 1);
    for days in [None, Some(0), Some(1), Some(56), Some(u32::MAX)] {
        let said = map.with_days_since_storm(days);
        let back = TileMap::from_shared(&said.shared(&start, 1)).unwrap();
        assert_eq!(back.days_since_storm(), days);
        assert_eq!(back, said);
    }
    // a day costs no more than a character over a map that says none
    assert!(
        characters(&map.with_days_since_storm(Some(5)).shared(&start, 1))
            <= characters(&map.shared(&start, 1)) + 1
    );
    // a number of days beyond any day is refused in words
    let mut writer = BitWriter::default();
    for number in header(0) {
        writer.write_number(number);
    }
    writer.write(0, 1);
    writer.write_number(0);
    writer.write_number(u64::from(u32::MAX) + 2);
    let message = TileMap::from_shared(&format::seal(writer))
        .unwrap_err()
        .to_string();
    assert!(
        message.contains("too many to be a number of days"),
        "{message}"
    );
}

#[test]
fn a_start_map_of_every_coast_is_shared_with_its_coast_and_reads_back_the_same_map() {
    for coast in Coast::ALL {
        let start = start(30, 26).with_coast(coast);
        for seed in 1..=SEEDS {
            let map = TileMap::started(&start, seed);
            let code = map.shared(&start, seed);
            assert!(characters(&code) <= 16, "{coast:?} seed {seed}: {code}");
            assert_eq!(
                TileMap::from_shared(&code).unwrap(),
                map,
                "{coast:?} seed {seed}"
            );
        }
    }
}

#[test]
fn the_start_version_of_a_code_is_its_coasts_own_so_one_coasts_rules_refuse_no_other_coasts_codes()
{
    // A code of the chalk coast that says the Dutch coast's version is not a chalk code of this
    // program: the version is read against the coast the code names.
    let chalk = |start_version: u64| {
        TileMap::from_shared(&format::encode(&Code {
            format_version: FORMAT_VERSION,
            start_version,
            columns: 20,
            rows: 16,
            seed: 1,
            reach: Reach::default(),
            changes: Vec::new(),
            paths: Paths::default(),
            days_since_storm: None,
            coast: Coast::Chalk.number(),
        }))
    };
    assert!(chalk(Coast::Chalk.version()).is_ok());
    assert_ne!(Coast::Chalk.version(), Coast::Dutch.version());
    let message = chalk(Coast::Dutch.version()).unwrap_err().to_string();
    assert!(
        message.contains("version of the start maps") && message.contains("of the chalk coast"),
        "{message}"
    );
}
