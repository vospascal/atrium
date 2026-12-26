//! A scene of a few real tiles: the map text of the scenario run through the generator and the
//! app's own pipeline (`pipeline::Pipeline`), which is what `--picture` does with a map. The
//! scene is seen from near, so each chunk's picture is the one a camera is given at once
//! (`detail::AT_ONCE`, four pixels to the metre), not the one every chunk of a map has.

use std::sync::atomic::AtomicBool;

use atrium_tiles::TileMap;

use crate::bench::staged::Staged;
use crate::detail::{Want, AT_ONCE};
use crate::piece_draw::draw_details;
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
    let wants: Vec<Want> = chunks
        .iter()
        .map(|(piece, _)| Want {
            piece: *piece,
            level: AT_ONCE,
            depth: 0.0,
        })
        .collect();
    let mut failure = None;
    draw_details(
        pipeline.pieces().ok_or("the pipeline kept no pieces")?,
        &wants,
        threads,
        &AtomicBool::new(false),
        |want, sharper| match sharper {
            Ok(sharper) => {
                if let Ok(at) = chunks.binary_search_by_key(&want.piece, |(piece, _)| *piece) {
                    chunks[at].1.levels = sharper.levels;
                    chunks[at].1.water = sharper.water;
                }
            }
            Err(why) => {
                failure.get_or_insert(why);
            }
        },
    );
    if let Some(why) = failure {
        return Err(why);
    }
    let map_sea =
        crate::screen::MapSea::of(pipeline.pieces().ok_or("the pipeline kept no pieces")?);
    Ok(Staged {
        extent,
        pieces,
        chunks,
        rim: crate::rim::of(&map),
        underfoot: crate::birds::Underfoot::of(&map),
        map_sea,
        seed,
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
