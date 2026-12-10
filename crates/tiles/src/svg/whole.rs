//! The whole drawing written from the sheet: every group in order, every shape as it has always been
//! written, byte for byte. The pieces of ground are written from the same sheet (`pieces`).

use super::labels::group_attributes;
use super::outline::clip_attribute;
use super::shading::SOFTEN_ID;
use super::sheet::{Group, Part, Shape, Sheet, Wrap};

/// The groups of the map, in the flipped group of the document.
pub(super) fn map_text(sheet: &Sheet) -> String {
    sheet.map.iter().map(|group| group_text(group)).collect()
}

/// The labels, which go after the flipped group, or nothing for no labels.
pub(super) fn labels_text(sheet: &Sheet) -> String {
    sheet.labels.as_ref().map(group_text).unwrap_or_default()
}

/// A group with all its shapes.
pub(super) fn group_text(group: &Group) -> String {
    let mut text = opening(group);
    for shape in &group.shapes {
        text.push_str(&shape_text(shape));
    }
    text.push_str(closing(group));
    text
}

/// A shape with all its parts.
fn shape_text(shape: &Shape) -> String {
    match shape {
        Shape::Path(path) => {
            let data: Vec<String> = path.parts.iter().map(Part::data).collect();
            path.written(&data)
        }
        Shape::Circle(circle) => circle.written(),
        Shape::Placed(placed) => placed.text.clone(),
    }
}

/// The element that opens a group, or nothing for a bare one.
pub(super) fn opening(group: &Group) -> String {
    match group.wrap {
        Wrap::Bare => String::new(),
        Wrap::Clipped => format!("<g{}>\n", clip_attribute()),
        Wrap::Softened => format!("<g filter=\"url(#{SOFTEN_ID})\"{}>\n", clip_attribute()),
        Wrap::Labels => format!("<g {}>\n", group_attributes()),
    }
}

/// The element that closes it.
pub(super) fn closing(group: &Group) -> &'static str {
    match group.wrap {
        Wrap::Bare => "",
        Wrap::Clipped | Wrap::Softened | Wrap::Labels => "</g>\n",
    }
}
