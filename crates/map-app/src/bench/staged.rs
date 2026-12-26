//! A scene ready to be shown: the chunks of the ground with everything the renderer is given
//! of each, as the pipeline gives it for a map of the generator (`pipeline::Drawn`). Whatever made
//! them, a map of the generator (`tiles.rs`) or shapes written by hand (`faked.rs`), a scene reaches
//! the shader as this and nothing else, and `Staged::show` puts it on a screen and a renderer the one way.

use std::collections::BTreeSet;

use atrium_tiles::Piece;

use crate::geometry::MetreRect;
use crate::pipeline::Drawn;
use crate::renderer::Renderer;
use crate::screen::Screen;

pub struct Staged {
    /// The ground the scene covers.
    pub extent: MetreRect,
    pub pieces: BTreeSet<Piece>,
    pub chunks: Vec<(Piece, Drawn)>,
    /// The sides of tiles with no tile beside them, where the map's slab shows; none of a faked ground.
    pub rim: Vec<crate::rim::Side>,
    /// What its sea is besides the wind's (`Screen::set_map_sea`).
    pub map_sea: crate::screen::MapSea,
    /// What its tiles are, which says which birds come over it; nothing of a faked ground.
    pub underfoot: crate::birds::Underfoot,
    /// The seed it is laid out with (`Screen::set_seed`).
    pub seed: u64,
}

impl Staged {
    /// Gives the scene to the screen and the renderer, in place of the one before it (`earlier`: the
    /// pieces that had been shown).
    pub fn show(self, screen: &mut Screen, renderer: &mut Renderer, earlier: &BTreeSet<Piece>) {
        for piece in earlier {
            renderer.remove_chunk(*piece);
        }
        let drawn: Vec<Piece> = self.chunks.iter().map(|(piece, _)| *piece).collect();
        screen.page_arrived(1, self.extent, self.pieces, &drawn);
        screen.set_map_sea(self.map_sea);
        screen.set_underfoot(self.underfoot);
        screen.set_seed(self.seed);
        for (piece, chunk) in self.chunks {
            if screen.chunk_arrived(piece, &chunk.land) {
                renderer.set_chunk(piece, &chunk.levels);
                renderer.set_ground(piece, &chunk.land.heights);
                renderer.set_plants(piece, chunk.land.plants.as_deref());
                renderer.set_water(
                    piece,
                    chunk.land.water.as_deref().zip(chunk.water.as_deref()),
                );
                if let Some(stand) = screen.stand(piece) {
                    renderer.set_trees(piece, &stand);
                }
            }
        }
    }
}
