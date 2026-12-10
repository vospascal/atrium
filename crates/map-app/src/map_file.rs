//! The map's file: the text form the tiles crate reads and writes.

use std::path::Path;

use atrium_tiles::{Place, TileKind, TileMap};

use crate::requests::MapSource;

/// The map in the file if there is one, otherwise the start map of the
/// source's size and seed. A file that exists and does not read is an error
/// that says why, not a quiet fall back to the start: the person would paint
/// on a map that is not theirs and save over their file.
pub fn load(source: &MapSource) -> Result<TileMap, String> {
    match &source.file {
        Some(path) if path.exists() => {
            let text = std::fs::read_to_string(path)
                .map_err(|why| format!("{} does not read: {why}", path.display()))?;
            TileMap::parse(&text).map_err(|why| format!("{}: {why}", path.display()))
        }
        _ => Ok(match source.blank {
            Some(kind) => one_tile(kind),
            None => TileMap::started(&source.start, source.seed),
        }),
    }
}

/// A map of one tile at row 0, column 0.
pub fn one_tile(kind: TileKind) -> TileMap {
    TileMap::parse("pa")
        .expect("one pasture tile is a map")
        .painted(Place::new(0, 0), kind)
}

pub fn save(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|why| format!("{} does not save: {why}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use atrium_tiles::Start;

    fn source(file: Option<std::path::PathBuf>) -> MapSource {
        MapSource {
            start: Start::new(20, 16).unwrap(),
            start_size: (20, 16),
            seed: 3,
            file,
            blank: None,
        }
    }

    fn scratch(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("atrium-map-test-{}-{name}", std::process::id()))
    }

    #[test]
    fn without_a_file_or_with_a_file_that_is_not_there_the_start_map_is_used() {
        let started = TileMap::started(&Start::new(20, 16).unwrap(), 3);
        assert_eq!(load(&source(None)).unwrap(), started);
        assert_eq!(load(&source(Some(scratch("absent.map")))).unwrap(), started);
    }

    #[test]
    fn a_blank_source_is_one_tile_of_the_kind_at_row_0_column_0() {
        let mut blank = source(None);
        blank.blank = Some(TileKind::Wood);
        let map = load(&blank).unwrap();
        assert_eq!(map.kind(Place::new(0, 0)), Some(TileKind::Wood));
        assert_eq!(crate::extent::tiles(&map), [Place::new(0, 0)]);
    }

    #[test]
    fn a_saved_map_is_read_back_equal() {
        let path = scratch("round.map");
        let map = TileMap::parse("pa he+ wo\n la pa-\n").unwrap();
        save(&path, &map.to_string()).unwrap();
        assert_eq!(load(&source(Some(path.clone()))).unwrap(), map);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_file_that_does_not_read_is_an_error_and_not_the_start_map() {
        let path = scratch("broken.map");
        std::fs::write(&path, "pa zz\n").unwrap();
        let error = load(&source(Some(path.clone()))).unwrap_err();
        assert!(error.contains("broken.map"), "{error}");
        std::fs::remove_file(path).unwrap();
    }
}
