//! The layers put together: every layer in order, bottom to top, on one sheet.

use crate::parallel::in_parallel;

use super::annotations::Annotations;
use super::drawing::Drawing;
use super::layers::Seen;
use super::shading::Layers;
use super::sheet::{Group, Sheet};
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

/// The layers that are written separately, each by one job, from the one that costs most to
/// the one that costs least (at 70x70 tiles: the arrows of the flow 19 ms, the drifts 9, the
/// borders 7, the rest 2 or less): the jobs of `in_parallel` are taken in this order, so the
/// last one taken is a small one, and a layer's place in `Layer::ALL` is where its result is.
#[derive(Clone, Copy)]
enum Layer {
    FlowArrows,
    Trees,
    Drifts,
    Borders,
    Pools,
    Contours,
    ContoursBelowWater,
    Regions,
    RegionsOverWater,
    HexGrid,
    Rim,
    Reeds,
    Path,
    Crossings,
    WaterLines,
    Lanes,
    Dikes,
    Soil,
    HalfwayLines,
    Ticks,
    // What the sheet's water alone has of the layers that are not the same in both.
    WaterOnlyRegions,
    WaterOnlyLines,
    WaterOnlyPools,
}

impl Layer {
    const ALL: [Layer; 23] = [
        Layer::FlowArrows,
        Layer::Trees,
        Layer::Drifts,
        Layer::Borders,
        Layer::Pools,
        Layer::Contours,
        Layer::ContoursBelowWater,
        Layer::Regions,
        Layer::RegionsOverWater,
        Layer::HexGrid,
        Layer::Rim,
        Layer::Reeds,
        Layer::Path,
        Layer::Crossings,
        Layer::WaterLines,
        Layer::Lanes,
        Layer::Dikes,
        Layer::Soil,
        Layer::HalfwayLines,
        Layer::Ticks,
        Layer::WaterOnlyRegions,
        Layer::WaterOnlyLines,
        Layer::WaterOnlyPools,
    ];

    /// The layer as `drawing` has it.
    fn written(self, drawing: &Drawing, notes: &Annotations, trees: Trees) -> Option<Group> {
        match self {
            Layer::FlowArrows => flow_arrows::arrows(drawing),
            Layer::Trees => (trees == Trees::Drawn)
                .then(|| tree::trees(drawing))
                .flatten(),
            Layer::Drifts => layers::drifts(drawing),
            Layer::Borders => layers::borders(drawing),
            Layer::Pools => layers::pools(drawing, Seen::Whole),
            Layer::Contours => layers::contours(drawing, false),
            Layer::ContoursBelowWater => layers::contours(drawing, true),
            Layer::Regions => layers::regions(drawing, false, Seen::Whole),
            Layer::RegionsOverWater => layers::regions(drawing, true, Seen::Whole),
            Layer::HexGrid => layers::hex_grid(drawing),
            Layer::Rim => layers::rim(drawing),
            Layer::Reeds => layers::reeds(drawing),
            Layer::Path => layers::path(drawing),
            Layer::Crossings => layers::crossings(drawing),
            Layer::WaterLines => layers::water_lines(drawing, Seen::Whole),
            Layer::Lanes => layers::lanes(drawing),
            Layer::Dikes => layers::dikes(drawing),
            Layer::Soil => soil::soil_sides(drawing),
            Layer::HalfwayLines => notes.halfway_lines(drawing),
            Layer::Ticks => notes.ticks(drawing),
            Layer::WaterOnlyRegions => layers::regions(drawing, true, Seen::WaterOnly),
            Layer::WaterOnlyLines => layers::water_lines(drawing, Seen::WaterOnly),
            Layer::WaterOnlyPools => layers::pools(drawing, Seen::WaterOnly),
        }
    }
}

/// Every layer of `drawing`, in the order it is drawn.
pub(super) fn assemble(
    drawing: &Drawing,
    notes: &Annotations,
    shading: &Layers,
    trees: Trees,
) -> Assembled {
    // The layers do not depend on one another, only on the drawing, so each is written on its
    // own core, with a drawing of its own (a drawing keeps what it was asked about and how far
    // up the page it reached, which cannot be shared between cores); they are put on the sheet
    // below in their order. Written one after the other they were 40 ms at 70x70 tiles.
    let (layout, view) = (drawing.layout, drawing.view);
    let written = in_parallel(&Layer::ALL, |layer| {
        let own = Drawing::new(layout, view);
        let group = layer.written(&own, notes, trees);
        (group, own.reach())
    });
    let mut made: Vec<Option<Group>> = Vec::with_capacity(written.len());
    for (group, reach) in written {
        if let Some((low, high)) = reach {
            drawing.reach_to(low);
            drawing.reach_to(high);
        }
        made.push(group);
    }
    let mut take = |layer: Layer| made[layer as usize].take();
    let mut sheet = Sheet::default();
    let mut water = Sheet::default();
    sheet.add(take(Layer::Soil));
    sheet.add(take(Layer::Regions));
    sheet.add(take(Layer::Drifts));
    let [land, open_water, ponds] = shading;
    sheet.add_shared(land.as_ref());
    sheet.add(take(Layer::Contours));
    sheet.add(take(Layer::HalfwayLines));
    sheet.add(take(Layer::Ticks));
    sheet.add(take(Layer::Dikes));
    sheet.add(take(Layer::Lanes));
    sheet.add(take(Layer::WaterLines));
    water.add(take(Layer::WaterOnlyLines));
    sheet.add(take(Layer::RegionsOverWater));
    water.add(take(Layer::WaterOnlyRegions));
    // The tints are the costly layers to write, and are the same in both.
    water.add_shared(open_water.as_ref());
    sheet.add_shared(open_water.as_ref());
    sheet.add(take(Layer::ContoursBelowWater));
    sheet.add(take(Layer::HexGrid));
    sheet.add_over(take(Layer::Rim));
    sheet.add_over(take(Layer::Borders));
    sheet.add(take(Layer::Pools));
    water.add(take(Layer::WaterOnlyPools));
    water.add_shared(ponds.as_ref());
    sheet.add_shared(ponds.as_ref());
    let flowing = take(Layer::FlowArrows);
    let has_flow = flowing.is_some();
    sheet.add(flowing);
    sheet.add_over(take(Layer::Reeds));
    sheet.add_over(take(Layer::Path));
    sheet.add(take(Layer::Trees));
    sheet.add_over(take(Layer::Crossings));
    // Written after the flipped group so that the text is not mirrored, and
    // over everything, so that no tree covers a number.
    sheet.labels = labels::group(&notes.labels);
    Assembled {
        sheet,
        water,
        flowing: has_flow,
    }
}

#[cfg(test)]
mod tests {
    use super::Layer;

    #[test]
    fn a_layer_is_listed_at_its_own_number() {
        // `assemble` takes a layer's result at the layer's number in the list of jobs.
        for (place, layer) in Layer::ALL.iter().enumerate() {
            assert_eq!(*layer as usize, place);
        }
    }
}
