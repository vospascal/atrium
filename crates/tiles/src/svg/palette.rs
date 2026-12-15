//! The sizes and colours of the drawing that belong to no kind.

use crate::drift::Plant;

/// Metres of margin round the map.
pub(super) const MARGIN: f64 = 6.0;
/// Pixels to the metre.
pub(super) const SCALE: f64 = 6.0;
/// Metres the legend's column takes, left of the map.
pub(super) const LEGEND_WIDTH: f64 = 48.0;
/// Metres from one legend line to the next.
pub(super) const LEGEND_LINE: f64 = 4.5;

pub(super) const BACKGROUND: &str = "#f4f1ea";
pub(super) const OUTLINE: &str = "#5d5a4a";
pub(super) const OUTLINE_WIDTH: f64 = 0.35;
pub(super) const WATER_FILL: &str = "#8fb0ad";
/// The chevrons that show which way water flows: a darker tone of the water, thin and see-through.
pub(super) const FLOW_ARROW: &str = "#3d6470";
pub(super) const FLOW_ARROW_WIDTH: f64 = 0.22;
pub(super) const FLOW_ARROW_OPACITY: f64 = 0.65;
pub(crate) const PATH_FILL: &str = "#d9c9a0";
pub(super) const PATH_EDGE: &str = "#9a8a6a";
pub(super) const TREE_FILL: &str = "#5f7a3a";
pub(super) const TREE_EDGE: &str = "#3f5526";
pub(super) const GATE_FILL: &str = "#7a5a3a";
pub(super) const BRIDGE_FILL: &str = "#a08660";
pub(super) const DIKE_BODY: &str = "#8f9a4c";
pub(super) const DIKE_CREST: &str = "#c3c670";
/// How wide the crest of a dike is drawn, in metres.
pub(super) const DIKE_CREST_WIDTH: f64 = 2.0;
pub(super) const REED_FILL: &str = "#c9c36a";
pub(super) const REED_EDGE: &str = "#8a8a3a";
/// A drift of plants, in its plant's colour: heather the mauve the heath's dots had, marram a pale green, dune
/// grass a greyer one (by eye); see-through, laid twice (the whole drift and its inner part) so its edge is soft;
/// and how much of it the inner part is.
pub(super) const DRIFT_FILLS: [(Plant, &str); 3] = [
    (Plant::Heather, "#b79ac0"),
    (Plant::Marram, "#b4b886"),
    (Plant::DuneGrass, "#aab093"),
];
pub(super) const DRIFT_OPACITY: f64 = 0.35;
pub(super) const DRIFT_INNER: f64 = 0.7;
/// How far across a bridge is, in metres, and how much longer than the water it is.
pub(super) const BRIDGE_ACROSS: f64 = 2.2;
pub(super) const BRIDGE_OVERHANG: f64 = 2.5;
/// The contours on land, thin and brown, and those below the water, thin and pale.
pub(super) const CONTOUR_LAND: &str = "#7a5a3a";
pub(super) const CONTOUR_WATER: &str = "#e4f0ef";
pub(super) const CONTOUR_WIDTH: f64 = 0.12;
pub(super) const CONTOUR_LAND_OPACITY: f64 = 0.4;
pub(super) const CONTOUR_WATER_OPACITY: f64 = 0.7;
/// The index lines (every fourth level) are heavier and more opaque.
pub(super) const CONTOUR_INDEX_WIDTH: f64 = 0.30;
pub(super) const CONTOUR_INDEX_LAND_OPACITY: f64 = 0.85;
pub(super) const CONTOUR_INDEX_WATER_OPACITY: f64 = 0.95;
/// The half-way lines on gentle ground are as thin as the others but a little
/// more opaque, because a dashed line looks fainter than a whole one.
pub(super) const HALFWAY_OPACITY: f64 = 0.55;
/// The ticks that point downhill from a ring.
pub(super) const TICK_WIDTH: f64 = 0.2;
pub(super) const TICK_OPACITY: f64 = 0.85;
/// The numbers on the index lines and the spot heights: dark brown, with a halo of the paper's colour.
pub(super) const LABEL_TEXT: &str = "#4a3622";
pub(super) const LABEL_HALO: &str = BACKGROUND;
pub(super) const LABEL_HALO_WIDTH: f64 = 0.9;
pub(super) const LABEL_HALO_OPACITY: f64 = 0.85;
/// The font size of those numbers, in metres.
pub(super) const LABEL_FONT_SIZE: f64 = 2.2;
/// The trees deep in a patch are darker than the rest, and their outline darker
/// still, so that the crowns of a core can be told apart.
pub(super) const TREE_CORE_FILL: &str = "#47622d";
pub(super) const TREE_CORE_EDGE: &str = "#243417";
/// The lane of a planted line is a pale track, its trees the yellow-green of the
/// sketches' willows (the mean of the willows of `docs/sketches/dutch-landscape-tiles.png`,
/// Pascal's choice 2026-12-12), not the green of a wood's; their edge that at three fifths.
pub(super) const LANE_FILL: &str = "#d8dcae";
pub(super) const LANE_EDGE: &str = "#aeb283";
pub(super) const ROW_TREE_FILL: &str = "#9b965c";
pub(super) const ROW_TREE_EDGE: &str = "#5d5a37";
/// The overlays of the shading: white where the ground faces the light, black
/// where it faces away, and a dark blue-green over deep water.
pub(super) const SHADE_LIGHT: &str = "#ffffff";
pub(super) const SHADE_DARK: &str = "#000000";
pub(super) const WATER_TINT: &str = "#0b2d3a";
/// The cut face of the block along the southern rim in the tilted view: soil,
/// and a darker soil in the 1.5 m under the lowest point of the map.
pub(super) const SOIL: &str = "#917a57";
pub(super) const SOIL_DEEP: &str = "#6e5a41";
/// How far under the lowest height of the map the block goes, in metres.
pub(super) const BELOW_LOWEST: f64 = 1.5;
/// A tree standing in the tilted view: its trunk and the shadow under its crown. The trunk is the
/// sketches' trunk brown, the middle of its three tones (Pascal's trunk round, 2026-12-12; was a darker
/// 4a3b2a, darker than the sketches' shaded side).
pub(crate) const TRUNK: &str = "#7b6244";
pub(super) const SHADOW: &str = "#1d2814";
pub(super) const SHADOW_OPACITY: f64 = 0.25;
/// What a crown is lit with on the side that faces the light, over its own colour.
pub(super) const CROWN_LIGHT: &str = "#ffffff";
pub(super) const CROWN_LIGHT_OPACITY: f64 = 0.16;
/// How much of its colour a plant keeps where it meets the ground, standing in the tilted view.
pub(super) const BASE_SHADE: f64 = 0.7;

/// `colour`, a `#rrggbb`, as red, green and blue.
pub(super) fn rgb(colour: &str) -> [u8; 3] {
    let channel = |from: usize| {
        u8::from_str_radix(&colour[from..from + 2], 16).expect("a colour is written #rrggbb")
    };
    [channel(1), channel(3), channel(5)]
}

/// `colour`, a `#rrggbb`, with each channel multiplied by `keep` (0 to 1).
pub(super) fn darkened(colour: &str, keep: f64) -> String {
    let channel = |from: usize| {
        let value = u8::from_str_radix(&colour[from..from + 2], 16).unwrap_or(0);
        (f64::from(value) * keep).round().clamp(0.0, 255.0) as u8
    };
    format!("#{:02x}{:02x}{:02x}", channel(1), channel(3), channel(5))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_is_darkened_channel_by_channel_and_black_stays_black() {
        assert_eq!(darkened("#4f6a2c", 0.5), "#283516");
        assert_eq!(darkened("#ffffff", 1.0), "#ffffff");
        assert_eq!(darkened("#000000", 0.7), "#000000");
        assert_eq!(darkened("#102030", 0.0), "#000000");
    }
}
