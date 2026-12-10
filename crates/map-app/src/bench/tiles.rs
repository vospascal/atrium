//! A scene of a few real tiles: the map text of the scenario run through the generator and the
//! app's own pipeline (`pipeline::Pipeline`), which is what `--picture` does with a map.

use atrium_tiles::TileMap;

use crate::bench::staged::Staged;
use crate::pipeline::Pipeline;

pub fn staged(map_text: &str, seed: u64) -> Result<Staged, String> {
    let map = TileMap::parse(map_text).map_err(|why| format!("the scenario's map: {why}"))?;
    let threads = std::thread::available_parallelism().map_or(1, |threads| threads.get());
    let mut pipeline = Pipeline::new(seed, threads);
    let mut laid = None;
    let mut chunks = Vec::new();
    pipeline.rebuild(
        &map,
        None,
        |page| laid = Some((page.extent, page.on_page.clone())),
        |piece, drawn| chunks.push((piece, drawn)),
    )?;
    let (extent, pieces) = laid.ok_or("the pipeline laid nothing out")?;
    chunks.sort_by_key(|(piece, _)| *piece);
    Ok(Staged {
        extent,
        pieces,
        chunks,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn a_tiny_map_is_drawn_into_chunks_with_their_land_and_a_sea_with_water() {
        let scene = staged("se se sa\n se se sa\n", 1).unwrap();
        assert!(!scene.chunks.is_empty());
        assert_eq!(scene.chunks.len(), scene.pieces.len());
        assert!(scene
            .chunks
            .iter()
            .any(|(_, drawn)| drawn.land.water.is_some() && drawn.water.is_some()));
    }

    #[test]
    fn a_map_that_does_not_read_is_an_error_that_says_so() {
        assert!(staged("zz zz", 1)
            .err()
            .unwrap()
            .contains("the scenario's map"));
    }
}
