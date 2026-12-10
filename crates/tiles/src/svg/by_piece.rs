//! Which things reach into which piece: a list for every piece of a box of pieces, filled once.
//!
//! A piece was written by going through every shape of the sheet and every ring of the map's
//! outline to see which reach into it, so the pieces of a map of a hundred thousand tiles took
//! 17 s to write. A thing is entered here in the pieces its box can reach, in the order it comes
//! in, and a piece is written from its own list. The list may hold a thing that turns out not to
//! reach the piece (the box is taken a hair wide), never miss one that does: whoever reads it
//! still asks each thing whether it reaches.

use crate::layout::SLACK;
use crate::piece::Piece;
use crate::point::Point;

pub(super) struct ByPiece<T> {
    /// The first and the last piece of the box, in order (row, then column).
    first: Piece,
    last: Piece,
    held: Vec<Vec<T>>,
}

impl<T: Copy> ByPiece<T> {
    /// Empty lists for `pieces`, which are every piece of a box in order (row, then column).
    pub(super) fn over(pieces: &[Piece]) -> ByPiece<T> {
        let first = pieces.first().copied().unwrap_or(Piece::new(0, 0));
        ByPiece {
            first,
            last: pieces.last().copied().unwrap_or(first),
            held: vec![Vec::new(); pieces.len()],
        }
    }

    fn columns(&self) -> usize {
        (self.last.column() - self.first.column() + 1) as usize
    }

    /// Where the list of `piece` is, if it is in the box.
    fn place(&self, piece: Piece) -> Option<usize> {
        let inside = (self.first.column()..=self.last.column()).contains(&piece.column())
            && (self.first.row()..=self.last.row()).contains(&piece.row());
        inside.then(|| {
            (piece.row() - self.first.row()) as usize * self.columns()
                + (piece.column() - self.first.column()) as usize
        })
    }

    /// Enters `item`, whose box in the frame of the map (north up) runs from `low` to `high`, in
    /// every piece whose square grown by `margin` the box can touch.
    pub(super) fn enter(&mut self, low: Point, high: Point, margin: f64, item: T) {
        if self.held.is_empty() {
            return;
        }
        let reach = margin + SLACK;
        let from = Piece::at(low.x - reach, high.y + reach);
        let to = Piece::at(high.x + reach, low.y - reach);
        for row in from.row().max(self.first.row())..=to.row().min(self.last.row()) {
            for column in
                from.column().max(self.first.column())..=to.column().min(self.last.column())
            {
                let place = self
                    .place(Piece::new(column, row))
                    .expect("a piece of the box");
                self.held[place].push(item);
            }
        }
    }

    /// What was entered in `piece`, in the order it was entered.
    pub(super) fn of(&self, piece: Piece) -> &[T] {
        self.place(piece)
            .filter(|_| !self.held.is_empty())
            .map_or(&[], |place| &self.held[place])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::svg::cut::Window;

    #[test]
    fn a_piece_lists_everything_whose_box_touches_its_grown_square() {
        // Boxes of many sizes over a box of pieces, some on the sides of pieces and of their
        // grown squares to the last bit: a piece's list holds every box that touches it.
        let pieces: Vec<Piece> = (-2..=2)
            .flat_map(|row| (-1..=3).map(move |column| Piece::new(column, row)))
            .collect();
        let margin = 6.0;
        let mut boxes: Vec<(Point, Point)> = Vec::new();
        for step in 0..400 {
            let along = f64::from(step);
            let low = Point::new(
                (along * 37.7) % 700.0 - 200.0,
                (along * 91.3) % 700.0 - 400.0,
            );
            let size = Point::new((along * 13.1) % 150.0, (along * 7.9) % 90.0);
            boxes.push((low, low + size));
        }
        for side in [-128.0, 0.0, 128.0, 256.0] {
            // Ending and starting exactly on a side, and exactly on a grown square's side.
            boxes.push((Point::new(side - 10.0, 5.0), Point::new(side, 9.0)));
            boxes.push((Point::new(side + margin, 5.0), Point::new(side + 20.0, 9.0)));
            boxes.push((Point::new(5.0, side - 20.0), Point::new(9.0, side - margin)));
        }
        let mut by_piece: ByPiece<usize> = ByPiece::over(&pieces);
        for (number, (low, high)) in boxes.iter().enumerate() {
            by_piece.enter(*low, *high, margin, number);
        }
        let mut touching = 0;
        for piece in &pieces {
            let (east, north) = piece.corner();
            let grown = Window::new(
                Point::new(east, north - Piece::SIDE),
                Point::new(east + Piece::SIDE, north),
            )
            .grown(margin);
            let listed = by_piece.of(*piece);
            assert!(listed.windows(2).all(|pair| pair[0] < pair[1]));
            for (number, (low, high)) in boxes.iter().enumerate() {
                if grown.touches(*low, *high) {
                    assert!(listed.contains(&number), "{piece:?} {low:?} {high:?}");
                    touching += 1;
                }
            }
        }
        assert!(touching > 400, "{touching}");
        assert!(by_piece.of(Piece::new(9, 9)).is_empty());
    }
}
