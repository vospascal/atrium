//! The layers put together: every layer in order, bottom to top, on one sheet.

use super::annotations::Annotations;
use super::drawing::Drawing;
use super::shading::Shading;
use super::sheet::Sheet;
use super::{flow_arrows, labels, layers, soil, tree};

/// What the layers made.
pub(super) struct Assembled {
    pub(super) sheet: Sheet,
    /// Whether the map has chevrons for the flow of its water, which the legend explains.
    pub(super) flowing: bool,
}

/// Whether the trees are drawn on the sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Trees {
    /// As the drawing of the whole map has them: crowns from above, or standing.
    Drawn,
    /// Left out, for a consumer that stands the trees on the ground itself
    /// (`Pieces::trees`): a crown drawn on the ground would lie under its own tree.
    LeftOut,
}

/// Every layer of `drawing`, in the order it is drawn.
pub(super) fn assemble(
    drawing: &Drawing,
    notes: &Annotations,
    shading: &Shading,
    trees: Trees,
) -> Assembled {
    let mut sheet = Sheet::default();
    sheet.add(soil::soil_sides(drawing));
    sheet.add(layers::regions(drawing, false));
    sheet.add(shading.land(drawing));
    sheet.add(layers::contours(drawing, false));
    sheet.add(notes.halfway_lines(drawing));
    sheet.add(notes.ticks(drawing));
    sheet.add(layers::dikes(drawing));
    sheet.add(layers::lanes(drawing));
    sheet.add(layers::water_lines(drawing));
    sheet.add(layers::regions(drawing, true));
    sheet.add(shading.open_water(drawing));
    sheet.add(layers::contours(drawing, true));
    sheet.add(layers::hex_grid(drawing));
    sheet.add(layers::rim(drawing));
    sheet.add(layers::borders(drawing));
    sheet.add(layers::pools(drawing));
    sheet.add(shading.ponds(drawing));
    let flowing = flow_arrows::arrows(drawing);
    let has_flow = flowing.is_some();
    sheet.add(flowing);
    sheet.add(layers::reeds(drawing));
    sheet.add(layers::path(drawing));
    if trees == Trees::Drawn {
        sheet.add(tree::trees(drawing));
    }
    sheet.add(layers::crossings(drawing));
    // Written after the flipped group so that the text is not mirrored, and
    // over everything, so that no tree covers a number.
    sheet.labels = labels::group(&notes.labels);
    Assembled {
        sheet,
        flowing: has_flow,
    }
}
