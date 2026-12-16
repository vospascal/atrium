//! What nearer crowns hide: a coarse grid over the view, each cell holding how deep what covers all of it
//! reaches. The trees are judged nearest first; a tree is left out when every cell its ball touches is covered
//! nearer than its nearest point, and a tree that is drawn covers the cells wholly inside the solid middle of
//! its crown (Pascal 2026-12-16: "do we draw the wood stems and the shadow of the trees on the ground if we cant
//! see it", "i would still love to not render them").
//!
//! Pure: the view is in its own terms, across and up from -1 to 1 at its edges, so the grid is the same at any
//! number of pixels. The rule is conservative both ways it can be: a tree's rectangle takes every cell it
//! touches, and a crown covers only the cells wholly inside its outline (at `scene::SOLID_CROWN` of it), so what
//! is left out is behind what is drawn. Measured on the 70x70 map: from a walk the picture was the same to the
//! pixel, over a wood 12 pixels of 6.8 million differed.

/// A rectangle of the view in its own terms: across and up from -1 to 1 at its edges.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewRect {
    pub left: f64,
    pub right: f64,
    pub bottom: f64,
    pub top: f64,
}

/// The cells across the view: a far crown of a wood seen across a field is a few pixels, and a cell of the
/// view's 2,600 pixels across at 512 is about 5 of them.
pub const COLUMNS: usize = 512;

/// The grid, each cell holding how deep (metres along the way the camera looks) the nearest thing that covers
/// all of it reaches; uncovered, infinitely deep.
#[derive(Debug, Clone)]
pub struct Cover {
    columns: usize,
    rows: usize,
    depth: Vec<f32>,
}

impl Cover {
    /// A grid of `columns` across a view `aspect` times as wide as it is high, nothing covered.
    pub fn new(columns: usize, aspect: f64) -> Cover {
        let rows = ((columns as f64 / aspect.max(1e-3)).round() as usize).clamp(1, 4 * columns);
        Cover {
            columns,
            rows,
            depth: vec![f32::INFINITY; columns * rows],
        }
    }

    /// The columns and rows `rect` touches, clipped to the view; `None` when it is wholly outside.
    fn touched(&self, rect: ViewRect) -> Option<(usize, usize, usize, usize)> {
        let (columns, rows) = (self.columns as f64, self.rows as f64);
        let left = ((rect.left + 1.0) / 2.0 * columns).floor().max(0.0);
        let right = ((rect.right + 1.0) / 2.0 * columns).ceil().min(columns);
        let top = ((1.0 - rect.top) / 2.0 * rows).floor().max(0.0);
        let bottom = ((1.0 - rect.bottom) / 2.0 * rows).ceil().min(rows);
        (left < right && top < bottom).then_some((
            left as usize,
            right as usize,
            top as usize,
            bottom as usize,
        ))
    }

    /// Whether all of `rect` that is in the view is covered by things that reach no deeper than `nearest`:
    /// what lies there from `nearest` on is hidden. A rectangle wholly outside the view is not hidden: that
    /// is for the test of the view's edges to say.
    pub fn hides(&self, rect: ViewRect, nearest: f64) -> bool {
        let Some((left, right, top, bottom)) = self.touched(rect) else {
            return false;
        };
        (top..bottom).all(|row| {
            self.depth[row * self.columns + left..row * self.columns + right]
                .iter()
                .all(|&covered| f64::from(covered) < nearest)
        })
    }

    /// Marks the cells wholly inside the ellipse whose bounding rectangle is `rect` as covered by something
    /// reaching `depth` deep, where nothing nearer covers them already: a crown's outline.
    pub fn cover_ellipse(&mut self, rect: ViewRect, depth: f64) {
        let (columns, rows) = (self.columns as f64, self.rows as f64);
        let (middle_across, middle_up) = (
            (rect.left + rect.right) / 2.0,
            (rect.bottom + rect.top) / 2.0,
        );
        let (half_across, half_up) = (
            (rect.right - rect.left) / 2.0,
            (rect.top - rect.bottom) / 2.0,
        );
        if half_across <= 0.0 || half_up <= 0.0 {
            return;
        }
        let top = ((1.0 - rect.top) / 2.0 * rows).floor().max(0.0) as usize;
        let bottom = ((1.0 - rect.bottom) / 2.0 * rows).ceil().min(rows) as usize;
        let depth = depth as f32;
        for row in top..bottom {
            // the row's two edges, up; the ellipse is narrower at the one further from its middle
            let edge_up = |row: usize| 1.0 - 2.0 * row as f64 / rows;
            let furthest = (edge_up(row) - middle_up)
                .abs()
                .max((edge_up(row + 1) - middle_up).abs());
            let share = 1.0 - (furthest / half_up).powi(2);
            if share <= 0.0 {
                continue;
            }
            let half = half_across * share.sqrt();
            let left = ((middle_across - half + 1.0) / 2.0 * columns)
                .ceil()
                .max(0.0) as usize;
            let right = ((middle_across + half + 1.0) / 2.0 * columns)
                .floor()
                .min(columns) as usize;
            if left < right {
                for cell in &mut self.depth[row * self.columns + left..row * self.columns + right] {
                    *cell = cell.min(depth);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(left: f64, right: f64, bottom: f64, top: f64) -> ViewRect {
        ViewRect {
            left,
            right,
            bottom,
            top,
        }
    }

    #[test]
    fn what_is_behind_a_covered_place_is_hidden_and_what_is_in_front_or_beside_it_is_not() {
        let mut cover = Cover::new(64, 1.0);
        assert!(
            !cover.hides(rect(-0.1, 0.1, -0.1, 0.1), 50.0),
            "nothing covers yet"
        );
        cover.cover_ellipse(rect(-0.8, 0.8, -0.8, 0.8), 20.0);
        assert!(cover.hides(rect(-0.1, 0.1, -0.1, 0.1), 50.0), "behind");
        assert!(
            !cover.hides(rect(-0.1, 0.1, -0.1, 0.1), 10.0),
            "in front of it"
        );
        assert!(
            !cover.hides(rect(0.5, 0.9, -0.1, 0.1), 50.0),
            "half beside it"
        );
        assert!(
            !cover.hides(rect(2.0, 3.0, -0.1, 0.1), 50.0),
            "wholly outside the view: not this test's to say"
        );
        // the part of a place outside the view is not looked at
        cover.cover_ellipse(rect(0.2, 1.8, -0.8, 0.8), 20.0);
        assert!(cover.hides(rect(0.9, 1.4, -0.1, 0.1), 50.0));
    }

    #[test]
    fn a_crown_smaller_than_a_cell_covers_nothing_and_a_tree_takes_every_cell_it_touches() {
        // 8 cells across: each a quarter of the way from -1 to 1 wide
        let mut small = Cover::new(8, 1.0);
        small.cover_ellipse(rect(-0.2, 0.2, -0.2, 0.2), 20.0);
        assert!(!small.hides(rect(-0.01, 0.01, -0.01, 0.01), 50.0));
        let mut cover = Cover::new(8, 1.0);
        cover.cover_ellipse(rect(-1.0, 1.0, -1.0, 1.0), 20.0);
        // the middle four cells are wholly inside; a tree touching a fifth is not hidden
        assert!(cover.hides(rect(-0.5, 0.5, -0.25, 0.25), 50.0));
        assert!(!cover.hides(rect(-0.5, 0.5, 0.25, 0.99), 50.0));
    }

    #[test]
    fn an_ellipse_covers_its_middle_and_not_its_corners() {
        let mut cover = Cover::new(64, 1.0);
        cover.cover_ellipse(rect(-0.5, 0.5, -0.5, 0.5), 20.0);
        assert!(cover.hides(rect(-0.3, 0.3, -0.3, 0.3), 50.0), "the middle");
        assert!(
            cover.hides(rect(-0.45, -0.4, -0.05, 0.05), 50.0),
            "out to its side"
        );
        assert!(
            !cover.hides(rect(0.4, 0.45, 0.4, 0.45), 50.0),
            "a corner of its rectangle"
        );
    }

    #[test]
    fn the_nearer_of_two_covers_is_kept() {
        let mut cover = Cover::new(16, 2.0);
        cover.cover_ellipse(rect(-1.0, 1.0, -1.0, 1.0), 30.0);
        cover.cover_ellipse(rect(-1.0, 1.0, -1.0, 1.0), 60.0);
        assert!(cover.hides(rect(-0.2, 0.2, -0.2, 0.2), 40.0));
    }
}
