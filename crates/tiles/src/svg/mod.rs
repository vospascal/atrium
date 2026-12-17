//! The layout as an SVG document, in metres, six pixels to the metre.
//!
//! Everything in the map is drawn inside one group flipped so that north is
//! up; the legend and its scale bar are outside it, so the text is not
//! mirrored. The legend has a column of its own to the left of the map, so it
//! never covers a tile. Numbers have two decimals and elements come in a fixed
//! order, so the same layout is always the same bytes.
//!
//! The layers do not write text. Each makes a group of shapes, which know where
//! they lie (`sheet`), `assemble` puts the groups in order, and the whole drawing
//! is written from them (`whole`), as are the pieces of ground the top view is
//! cut into (`pieces`, `cut`, `margin`).
//!
//! The document is drawn in one of two views (`View`). Every point goes through
//! `View::project`, and the layers ask the `Drawing` where a point goes rather
//! than do any arithmetic of a view; see `view`. In the tilted view the page is
//! made to hold everything that was projected, and nothing else.
//!
//! Layers, bottom to top: background, the cut faces of the block along the
//! southern rim (tilted view only), land regions, the shading of the land, the
//! contours on land, their half-way lines and ticks, dikes, lanes, water lines, open water (so it covers the
//! ends of the lines that run under it), its tint, the contours below the
//! water, the faint hex grid, the rim, borders, pools and the tint of the
//! ponds, the chevrons of the flow, reeds, the path, trees, gates and bridges, and the legend.
//!
//! A dark line is drawn only where something is: along the map's rim and along
//! a border that has something standing on it. Where one ground fades into
//! another (pasture into heath) the two fills simply meet.

mod annotations;
mod assemble;
mod border;
mod by_piece;
mod contour_numbers;
mod cut;
mod drawing;
mod flow_arrows;
#[cfg(test)]
mod flow_tests;
mod format;
mod halfway;
#[cfg(test)]
mod height_tests;
#[cfg(test)]
mod join_tests;
mod labels;
mod layers;
mod legend;
mod line_walk;
mod margin;
mod outline;
mod palette;
mod pieces;
#[cfg(test)]
mod rim_tests;
mod shading;
mod sheet;
mod soil;
mod spot_heights;
#[cfg(test)]
mod tests;
mod ticks;
mod tree;
mod view;
#[cfg(test)]
mod water_tests;
mod whole;

use std::collections::BTreeSet;

use crate::kinds::TileKind;
use crate::layout::{Kept, Layout};
use crate::meet::Border;
use crate::steps::{Clock, StepTimes};
use crate::water::Sources;

use annotations::Annotations;
use assemble::{assemble, Trees};
use border::border_drawing;
use drawing::Drawing;
use format::number;
use legend::ContourKey;
use palette::{BACKGROUND, LEGEND_LINE, LEGEND_WIDTH, MARGIN, SCALE};
use shading::Shading;

use pieces::Carried;
pub use pieces::Pieces;
pub use view::View;

// What the model colours its path and trees with, so that the two outputs agree.
pub(crate) use palette::{PATH_FILL, TRUNK};
pub(crate) use tree::colours as tree_colours;

impl Layout {
    /// The layout as an SVG document seen from `view`: regions, their shading,
    /// contours, dikes, lanes, water lines, open water, a faint hex grid,
    /// borders, pools, reeds, the path, trees, gates and bridges, and a legend.
    /// The tilted view also has the cut face of the map along its southern
    /// rim, and plants that stand.
    ///
    /// The drawing's `viewBox` is in metres. In `View::Top` a point `east`,
    /// `north` of the layout is at `(east, -north)` in the SVG's user units, so
    /// a consumer that shows the drawing can tell which `Place` a point of it
    /// is (`Place::at`).
    pub fn svg(&self, view: View) -> String {
        self.drawn(view, true)
    }

    /// The same drawing without the legend: the map alone, with the same
    /// margin on every side, for a consumer that has a key of its own and
    /// shows the map to be pointed at. The frame is that of `svg`.
    pub fn map_svg(&self, view: View) -> String {
        self.drawn(view, false)
    }

    /// The top-view drawing as pieces of ground (`Piece`): the map's drawing cut
    /// to squares fixed to the world, each written as an SVG of its own, so that
    /// a change to one tile changes only the pieces it reaches. Every piece is cut and
    /// written here, on every core. A piece has no paper and no legend, and its
    /// drawing has no trees: they stand on it (`Pieces::trees`), on ground that
    /// rises (`Pieces::heights`). Its water is also given alone, with its depth
    /// and flow, to paint over the drawing (`Pieces::water`).
    pub fn pieces(&self) -> Pieces {
        self.pieces_timed().0
    }

    /// The pieces, as `pieces` makes them, and how long each step of making them took.
    pub fn pieces_timed(&self) -> (Pieces, StepTimes) {
        self.pieces_timed_after(None, None)
    }

    /// The pieces, as `pieces_timed` makes them, with what was `kept` of the layout the map had
    /// before an edit (`Layout::kept`) and the pieces cut of it, `earlier`: what the edit does not
    /// reach is taken from there and not made again. A piece of `earlier` gives its text when what
    /// the drawing gives the piece is what it gave it then, after any edit, and the samples of its
    /// water when all they are read from is the same (`pieces::cut`, `Water::read_again`). The
    /// pieces are the same with them and without, to the bit.
    pub fn pieces_timed_after(
        &self,
        kept: Option<&Kept>,
        earlier: Option<&Pieces>,
    ) -> (Pieces, StepTimes) {
        let mut clock = Clock::new();
        self.relief_after(kept);
        clock.step("relief");
        // The sea's currents, which the water of a piece of sea asks for: solved once, here, and not by
        // the first piece of sea while every other piece's thread waits for it; and taken from the
        // layout before when they are solved from the same.
        self.currents_after(kept);
        clock.step("the sea's currents");
        let drawing = Drawing::new(self, View::Top);
        clock.step("drawing");
        // The notes of the heights alone, and the shading, are the earlier pieces' when they were cut
        // of the same ground.
        let notes = Annotations::on(
            &drawing,
            earlier.and_then(|earlier| earlier.notes(self.ground_id()).cloned()),
        );
        let of_ground = notes.of_ground();
        clock.step("notes");
        // The shading is of the heights, the ponds and the pools: the earlier pieces' when they were
        // cut of the same ground (`Layout::timed_after`) with the same pools, and else theirs in
        // every run of rows the edit left as it was (`shading::Kept::of`).
        let pools = pieces::pools_print(&self.pools);
        let shading = match earlier.and_then(|earlier| earlier.shading(self.ground_id(), pools)) {
            Some(kept) => kept.taken_whole(),
            None => shading::Kept::of(&drawing, earlier.map(Pieces::shading_of_its_ground)),
        };
        clock.step("shading");
        let assembled = assemble(&drawing, &notes, &shading.layers, Trees::LeftOut);
        // The sheet has its own parts of the notes, and the pieces are cut without them.
        drop(notes);
        clock.step("sheet");
        let rings = outline::clip_rings(&drawing);
        clock.step("clip rings");
        let sources = Sources::of(self);
        clock.step("what the water is read from");
        let pieces = pieces::cut(
            &assembled.sheet,
            &assembled.water,
            &rings,
            margin::margin(),
            self,
            (
                earlier,
                Carried {
                    shading: (pools, shading),
                    notes: of_ground,
                    sources,
                },
            ),
            &mut clock,
        );
        (pieces, clock.done())
    }

    fn drawn(&self, view: View, with_legend: bool) -> String {
        let (kinds, borders) = self.legend_entries();
        let relief = self.relief();
        let drawing = Drawing::new(self, view);
        let notes = Annotations::new(&drawing);
        let contour_key = (!relief.contours.is_empty()).then(|| ContourKey {
            interval: relief.interval,
            heavy: relief
                .contours
                .iter()
                .any(|contour| contour.is_index())
                .then(|| relief.index_spacing()),
            halfway: notes.has_halfway(),
            ticks: notes.has_ticks(),
        });

        let shading = Shading::new(&drawing);
        let blur = shading.definitions();
        let layers = shading.layers(&drawing);
        let assembled = assemble(&drawing, &notes, &layers, Trees::Drawn);
        let map = whole::map_text(&assembled.sheet);
        let flowing = assembled.flowing;

        // The kinds, the borders, the contours and the scale bar, a line each
        // (the contours' lines wrap).
        let legend_height = LEGEND_LINE
            * (kinds.len()
                + borders.len()
                + legend::contour_lines(contour_key.as_ref())
                + usize::from(flowing)
                + legend::scale_lines(view.scale_label())) as f64
            + 2.0 * MARGIN;
        // What the document defines for the clip and the blur: asked for while
        // the map was drawn, and projected before the page is measured.
        let mut others = blur;
        if assembled.sheet.uses_clip() {
            others.push_str(&outline::clip_definition(&outline::clip_rings(&drawing)));
        }
        let (low, high) = self.bounds;
        // The map is as high as its hexes from above, and as high as everything
        // that was projected, the ground, the trees and the cut faces, tilted.
        let (lowest, highest) = if view.shows_height() {
            drawing.reach().unwrap_or((low.y, high.y))
        } else {
            (low.y, high.y)
        };
        // The legend has a column of its own west of the map, and the page is
        // at least as high as the legend is long.
        let (legend_width, legend_height) = if with_legend {
            (LEGEND_WIDTH, legend_height)
        } else {
            (0.0, 0.0)
        };
        let (left, top) = (low.x - MARGIN - legend_width, -(highest + MARGIN));
        let width = high.x - low.x + 2.0 * MARGIN + legend_width;
        let height = (highest - lowest + 2.0 * MARGIN).max(legend_height);
        let mut svg = String::new();
        svg.push_str(&format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{} {} {} {}\" width=\"{}\" height=\"{}\">\n",
            number(left),
            number(top),
            number(width),
            number(height),
            number(width * SCALE),
            number(height * SCALE)
        ));
        svg.push_str(&layers::defs(&kinds, view, &others));
        svg.push_str(&format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{BACKGROUND}\"/>\n",
            number(left),
            number(top),
            number(width),
            number(height)
        ));
        svg.push_str("<g transform=\"scale(1,-1)\">\n");
        svg.push_str(&map);
        svg.push_str("</g>\n");
        // Written after the flipped group so that the text is not mirrored, and
        // over everything, so that no tree covers a number.
        svg.push_str(&whole::labels_text(&assembled.sheet));
        if with_legend {
            svg.push_str(&legend::legend(
                left,
                top,
                &kinds,
                &borders,
                contour_key.as_ref(),
                flowing,
                view.scale_label(),
            ));
        }
        svg.push_str("</svg>\n");
        svg
    }

    /// What the legend lists: the kinds on the map and the borders that are
    /// drawn, which are those that have something standing on them. A line-borne
    /// chain has nothing drawn and so no entry.
    fn legend_entries(&self) -> (Vec<TileKind>, Vec<Border>) {
        let kinds: Vec<TileKind> = TileKind::ALL
            .into_iter()
            .filter(|kind| self.hexes.iter().any(|(_, present)| present == kind))
            .collect();
        let borders: BTreeSet<Border> = self
            .chains
            .iter()
            .filter_map(|chain| chain.border)
            .collect();
        let borders: Vec<Border> = borders
            .into_iter()
            .filter(|border| border_drawing(*border).is_some())
            .collect();
        (kinds, borders)
    }
}
