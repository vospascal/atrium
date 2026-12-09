//! What the window shows of the page: the ground it covers, which pieces the
//! drawing has, and which of their chunks are in. Chunks arrive one at a time
//! in the order they finish, which is not the order they were asked for, so the
//! rule is only that a chunk counts if its piece is on the page. This is that
//! rule, without the GPU, so that it can be tested.

use std::collections::BTreeSet;

use atrium_tiles::Piece;

use crate::geometry::MetreRect;

#[derive(Debug, Default)]
pub struct ShownPage {
    page: Option<Page>,
    /// The chunks that are in the window.
    chunks: BTreeSet<Piece>,
}

#[derive(Debug)]
struct Page {
    revision: u64,
    extent: MetreRect,
    /// The pieces the drawing of the map of `revision` has.
    pieces: BTreeSet<Piece>,
}

impl ShownPage {
    /// The revision of the newest page, which is the map as the page is meant to be.
    pub fn revision(&self) -> Option<u64> {
        self.page.as_ref().map(|page| page.revision)
    }

    /// The ground the page covers.
    pub fn extent(&self) -> Option<MetreRect> {
        self.page.as_ref().map(|page| page.extent)
    }

    /// The chunks that are in, in order.
    pub fn chunks(&self) -> Vec<Piece> {
        self.chunks.iter().copied().collect()
    }

    /// Whether the chunk of the piece is in.
    pub fn has_chunk(&self, piece: Piece) -> bool {
        self.chunks.contains(&piece)
    }

    /// The page of the map of `revision`: it covers `extent` and its drawing has
    /// `pieces`. A page older than the one held does not count. Otherwise the
    /// chunks of pieces the drawing no longer has are forgotten, and this lists
    /// them so that the window can drop their pictures.
    pub fn page_arrived(
        &mut self,
        revision: u64,
        extent: MetreRect,
        pieces: BTreeSet<Piece>,
    ) -> Option<Vec<Piece>> {
        if self.revision().is_some_and(|held| held > revision) {
            return None;
        }
        let dropped: Vec<Piece> = self.chunks.difference(&pieces).copied().collect();
        for piece in &dropped {
            self.chunks.remove(piece);
        }
        self.page = Some(Page {
            revision,
            extent,
            pieces,
        });
        Some(dropped)
    }

    /// A chunk arrived. It counts, and is to be given to the renderer, if its
    /// piece is on the page; a chunk of a piece the page has dropped, or one
    /// that comes before any page, does not. A chunk of a piece that is in
    /// already replaces the one there.
    pub fn chunk_arrived(&mut self, piece: Piece) -> bool {
        let on_page = self
            .page
            .as_ref()
            .is_some_and(|page| page.pieces.contains(&piece));
        if on_page {
            self.chunks.insert(piece);
        }
        on_page
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extent() -> MetreRect {
        MetreRect {
            west: 0.0,
            south: -300.0,
            east: 400.0,
            north: 0.0,
        }
    }

    fn piece(row: i32, column: i32) -> Piece {
        Piece::new(column, row)
    }

    /// `rows` by `columns` pieces from the origin south and east.
    fn page(rows: i32, columns: i32) -> BTreeSet<Piece> {
        (0..rows)
            .flat_map(|row| (0..columns).map(move |column| piece(row, column)))
            .collect()
    }

    #[test]
    fn a_chunk_that_arrives_before_the_page_or_for_a_piece_not_on_it_does_not_count() {
        let mut shown = ShownPage::default();
        assert!(!shown.chunk_arrived(piece(0, 0)));
        shown.page_arrived(0, extent(), page(3, 4));
        assert!(!shown.chunk_arrived(piece(0, 7)));
        assert!(!shown.chunk_arrived(piece(5, 0)));
        assert!(shown.chunks().is_empty());
    }

    #[test]
    fn chunks_count_in_any_order_and_a_second_one_of_a_piece_replaces_the_first() {
        let mut shown = ShownPage::default();
        shown.page_arrived(0, extent(), page(3, 4));
        for at in [(2, 3), (0, 0), (1, 2), (0, 0)] {
            assert!(shown.chunk_arrived(piece(at.0, at.1)));
        }
        assert_eq!(
            shown.chunks(),
            [piece(0, 0), piece(1, 2), piece(2, 3)],
            "three pieces, in key order, however they came"
        );
    }

    #[test]
    fn a_page_that_grew_keeps_all_its_chunks_and_takes_the_new_ones() {
        let mut shown = ShownPage::default();
        shown.page_arrived(0, extent(), page(3, 4));
        for chunk in page(3, 4) {
            assert!(shown.chunk_arrived(chunk));
        }
        let before = shown.chunks();
        assert_eq!(
            shown.page_arrived(1, extent(), page(3, 5)),
            Some(Vec::new())
        );
        assert_eq!(shown.chunks(), before);
        assert!(shown.chunk_arrived(piece(0, 4)));
        assert_eq!(shown.chunks().len(), before.len() + 1);
    }

    #[test]
    fn a_page_that_grew_to_the_north_and_west_keeps_its_chunks_too() {
        let mut shown = ShownPage::default();
        shown.page_arrived(0, extent(), page(3, 4));
        for chunk in page(3, 4) {
            shown.chunk_arrived(chunk);
        }
        let mut grown = page(3, 4);
        grown.extend([piece(-1, 0), piece(-1, -1), piece(0, -1)]);
        assert_eq!(shown.page_arrived(1, extent(), grown), Some(Vec::new()));
        assert_eq!(shown.chunks().len(), 12);
        assert!(shown.chunk_arrived(piece(-1, -1)));
    }

    #[test]
    fn a_page_that_shrank_forgets_the_chunks_it_no_longer_has_and_says_which() {
        let mut shown = ShownPage::default();
        shown.page_arrived(0, extent(), page(3, 4));
        for chunk in page(3, 4) {
            shown.chunk_arrived(chunk);
        }
        let dropped = shown.page_arrived(1, extent(), page(3, 2)).unwrap();
        assert_eq!(dropped.len(), 2 * 3);
        assert!(dropped.iter().all(|chunk| chunk.column() >= 2));
        assert!(shown.chunks().iter().all(|chunk| chunk.column() < 2));
        // a chunk of one of them, arriving late, is not taken
        assert!(!shown.chunk_arrived(piece(0, 3)));
    }

    #[test]
    fn a_page_older_than_the_one_held_does_not_count() {
        let mut shown = ShownPage::default();
        shown.page_arrived(5, extent(), page(3, 4));
        assert_eq!(shown.page_arrived(4, extent(), page(1, 1)), None);
        assert_eq!(shown.revision(), Some(5));
        assert_eq!(shown.extent(), Some(extent()));
        assert!(shown.chunk_arrived(piece(2, 3)));
    }
}
