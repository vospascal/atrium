//! The herring gull (zilvermeeuw): Pascal's model of one in flight (`docs/sketches/zeemeeuw.glb`, 466,404
//! triangles), made light and given a skeleton in Blender (`art/map/birds/zeemeeuw-overhead.glb`, 600 triangles,
//! a picture of 512 pixels, five bones, the clips `Glide` and `Flap`):
//!
//! ```sh
//! Blender -b -P scripts/optimize-model.py -- docs/sketches/zeemeeuw.glb <light.glb> 600 512 bake
//! Blender -b -P scripts/rig-bird.py -- <light.glb> art/map/birds/zeemeeuw-overhead.glb herring-gull
//! ```
//!
//! 600 triangles is by eye, from above: at 1,500 it looks the same, at 300 the bake tears by the body.

use super::Form;

/// A herring gull going somewhere flaps steadily at about 12 m/s through the air (remembered from the radar
/// speeds of Alerstam and others, "Flight speeds among bird species", PLoS Biology 5, 2007; not looked up
/// again). Soaring it circles on still wings, slower, to sink less: 10 m/s is by eye, and so is twice round
/// over a place before it flies on.
pub const FORM: Form = Form {
    name: "herring-gull",
    model: include_bytes!("../../../../art/map/birds/zeemeeuw-overhead.glb"),
    soars_at: 10.0,
    travels_at: 12.0,
    turns: 2.0,
};
