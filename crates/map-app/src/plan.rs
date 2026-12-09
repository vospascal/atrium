//! What an edit asks of the pictures, decided from two lists of fingerprints and
//! nothing else: which pieces to draw (new ones, and ones whose drawing is not
//! the text the picture shown was made from) and which pictures to throw away
//! (pieces the drawing no longer reaches into). The generator guarantees that a
//! piece with the same fingerprint is the same drawing, so a picture of it that
//! is shown is exactly right and is left alone.

use std::collections::BTreeMap;

use atrium_tiles::Piece;

use crate::chunks::nearest_first;
use crate::sight::Sight;

/// The fingerprint of every piece the drawing has.
pub type Fingerprints = BTreeMap<Piece, u64>;

#[derive(Debug, PartialEq)]
pub struct Plan {
    /// To draw, those in sight first and then the nearest to its middle.
    pub draw: Vec<Piece>,
    /// Shown, and no longer in the drawing.
    pub dropped: Vec<Piece>,
}

/// `shown` is what has been drawn and handed to the window, `now` the drawing
/// of the map as it is.
pub fn plan(shown: &Fingerprints, now: &Fingerprints, visible: &Sight) -> Plan {
    let wanted = now
        .iter()
        .filter(|(piece, fingerprint)| shown.get(piece) != Some(fingerprint))
        .map(|(piece, _)| *piece);
    Plan {
        draw: nearest_first(wanted, visible),
        dropped: shown
            .keys()
            .filter(|piece| !now.contains_key(piece))
            .copied()
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunks::ground;

    fn piece(row: i32, column: i32) -> Piece {
        Piece::new(column, row)
    }

    /// Rows 0..3 and columns 0..4, each with a fingerprint of its own.
    fn page() -> Fingerprints {
        (0..3)
            .flat_map(|row| {
                (0..4)
                    .map(move |column| (piece(row, column), 100 + row as u64 * 10 + column as u64))
            })
            .collect()
    }

    fn everywhere() -> Sight {
        Sight::of_rect(crate::geometry::MetreRect {
            west: -1000.0,
            south: -2000.0,
            east: 2000.0,
            north: 1000.0,
        })
    }

    #[test]
    fn nothing_changed_draws_and_drops_nothing() {
        let shown = page();
        assert_eq!(
            plan(&shown, &page(), &everywhere()),
            Plan {
                draw: vec![],
                dropped: vec![]
            }
        );
    }

    #[test]
    fn a_piece_whose_fingerprint_changed_is_drawn_and_the_others_are_left() {
        let shown = page();
        let mut now = page();
        now.insert(piece(1, 2), 9999);
        now.insert(piece(2, 0), 8888);
        let plan = plan(&shown, &now, &everywhere());
        let mut draw = plan.draw.clone();
        draw.sort();
        assert_eq!(draw, [piece(1, 2), piece(2, 0)]);
        assert!(plan.dropped.is_empty());
    }

    #[test]
    fn a_page_that_grew_on_every_side_draws_the_new_pieces_and_only_those() {
        let shown = page();
        for (side, grown) in [
            ("north", (-1..3, 0..4)),
            ("south", (0..4, 0..4)),
            ("west", (0..3, -1..4)),
            ("east", (0..3, 0..5)),
            ("all round", (-1..4, -1..5)),
        ] {
            let mut now = Fingerprints::new();
            for row in grown.0.clone() {
                for column in grown.1.clone() {
                    // the old pieces keep their fingerprints, the new ones have their own
                    let fingerprint = shown.get(&piece(row, column)).copied().unwrap_or(
                        1000 + row.unsigned_abs() as u64 * 10 + column.unsigned_abs() as u64,
                    );
                    now.insert(piece(row, column), fingerprint);
                }
            }
            let plan = plan(&shown, &now, &everywhere());
            assert!(plan.dropped.is_empty(), "{side}");
            assert_eq!(plan.draw.len(), now.len() - shown.len(), "{side}");
            assert!(
                plan.draw.iter().all(|piece| !shown.contains_key(piece)),
                "{side}: a piece that was there is not drawn again"
            );
        }
    }

    #[test]
    fn a_page_that_shrank_drops_the_pictures_of_what_it_no_longer_reaches() {
        let shown = page();
        let now: Fingerprints = shown
            .iter()
            .filter(|(piece, _)| piece.column() < 3 && piece.row() > 0)
            .map(|(piece, fingerprint)| (*piece, *fingerprint))
            .collect();
        let plan = plan(&shown, &now, &everywhere());
        assert!(plan.draw.is_empty());
        assert_eq!(plan.dropped.len(), shown.len() - now.len());
        assert!(plan
            .dropped
            .iter()
            .all(|piece| piece.column() == 3 || piece.row() == 0));
    }

    #[test]
    fn a_piece_can_be_dropped_while_another_changes_in_the_same_edit() {
        let shown = page();
        let mut now = page();
        now.remove(&piece(0, 0));
        now.insert(piece(2, 3), 1);
        let plan = plan(&shown, &now, &everywhere());
        assert_eq!(plan.draw, [piece(2, 3)]);
        assert_eq!(plan.dropped, [piece(0, 0)]);
    }

    #[test]
    fn with_nothing_shown_every_piece_is_drawn_and_those_in_view_come_first() {
        let now = page();
        // the view is on the piece at row 1, column 3
        let visible = Sight::of_rect(ground(piece(1, 3)));
        let plan = plan(&Fingerprints::new(), &now, &visible);
        assert_eq!(plan.draw.len(), now.len());
        assert!(plan.dropped.is_empty());
        assert_eq!(plan.draw[0], piece(1, 3));
        // and the rest nearest first: the next ones are its neighbours
        let near: Vec<Piece> = plan.draw[1..4].to_vec();
        for neighbour in [piece(0, 3), piece(2, 3), piece(1, 2)] {
            assert!(near.contains(&neighbour), "{neighbour:?}");
        }
    }

    #[test]
    fn the_order_does_not_depend_on_how_the_fingerprints_were_collected() {
        let one = plan(&Fingerprints::new(), &page(), &everywhere());
        let reversed: Fingerprints = page().into_iter().rev().collect();
        assert_eq!(one, plan(&Fingerprints::new(), &reversed, &everywhere()));
    }
}
