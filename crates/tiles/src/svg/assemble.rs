//! The layers put together: every layer in order, bottom to top, on one sheet.

use std::sync::Arc;

use super::annotations::Annotations;
use super::drawing::Drawing;
use super::layers::Seen;
use super::shading::Shading;
use super::sheet::Sheet;
use super::{flow_arrows, labels, layers, soil, tree};

/// What the layers made.
pub(super) struct Assembled {
    pub(super) sheet: Sheet,
    /// The water of the sheet alone, in the order and the colours the drawing has it: the
    /// lines (without their casing), the open water and its tint, the ponds and pools
    /// (without their outline) and the tint of the ponds. No pattern, contour, chevron,
    /// shore line, reed, bridge or label, and no paper. What a consumer that paints its own
    /// water over a piece draws it with (`Pieces::water`).
    pub(super) water: Sheet,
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
    shading: Shading,
    trees: Trees,
) -> Assembled {
    let mut sheet = Sheet::default();
    let mut water = Sheet::default();
    sheet.add(soil::soil_sides(drawing));
    sheet.add(layers::regions(drawing, false, Seen::Whole));
    let [land, open_water, ponds] = shading.layers(drawing);
    sheet.add(land);
    sheet.add(layers::contours(drawing, false));
    sheet.add(notes.halfway_lines(drawing));
    sheet.add(notes.ticks(drawing));
    sheet.add(layers::dikes(drawing));
    sheet.add(layers::lanes(drawing));
    sheet.add(layers::water_lines(drawing, Seen::Whole));
    water.add(layers::water_lines(drawing, Seen::WaterOnly));
    sheet.add(layers::regions(drawing, true, Seen::Whole));
    water.add(layers::regions(drawing, true, Seen::WaterOnly));
    // The tints are the costly layers to write, and are the same in both.
    let open_water = open_water.map(Arc::new);
    water.add_shared(open_water.as_ref());
    sheet.add_shared(open_water.as_ref());
    sheet.add(layers::contours(drawing, true));
    sheet.add(layers::hex_grid(drawing));
    sheet.add_over(layers::rim(drawing));
    sheet.add_over(layers::borders(drawing));
    sheet.add(layers::pools(drawing, Seen::Whole));
    water.add(layers::pools(drawing, Seen::WaterOnly));
    let ponds = ponds.map(Arc::new);
    water.add_shared(ponds.as_ref());
    sheet.add_shared(ponds.as_ref());
    let flowing = flow_arrows::arrows(drawing);
    let has_flow = flowing.is_some();
    sheet.add(flowing);
    sheet.add_over(layers::reeds(drawing));
    sheet.add_over(layers::path(drawing));
    if trees == Trees::Drawn {
        sheet.add(tree::trees(drawing));
    }
    sheet.add_over(layers::crossings(drawing));
    // Written after the flipped group so that the text is not mirrored, and
    // over everything, so that no tree covers a number.
    sheet.labels = labels::group(&notes.labels);
    Assembled {
        sheet,
        water,
        flowing: has_flow,
    }
}
