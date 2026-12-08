//! The materials of a model, each made once and found by its name.

use super::colour;
use super::parts::Material;

/// The materials made so far.
#[derive(Debug, Default)]
pub(super) struct Materials {
    list: Vec<Material>,
}

impl Materials {
    /// The index of `material`, made if no material of that name is there yet.
    pub(super) fn id(&mut self, material: Material) -> usize {
        if let Some(found) = self.list.iter().position(|each| each.name == material.name) {
            debug_assert_eq!(self.list[found], material, "{}", material.name);
            return found;
        }
        self.list.push(material);
        self.list.len() - 1
    }

    pub(super) fn into_list(self) -> Vec<Material> {
        self.list
    }
}

/// An opaque, non-metallic material of the colour `hex`, a `#rrggbb`.
pub(super) fn matte(name: impl Into<String>, hex: &str, roughness: f64) -> Material {
    let [red, green, blue] = colour::linear(hex);
    Material {
        name: name.into(),
        base_colour: [red, green, blue, 1.0],
        roughness,
        metallic: 0.0,
        blend: false,
    }
}
