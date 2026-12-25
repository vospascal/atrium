//! The buzzard (buizerd): Pascal's model of one in flight (`docs/sketches/buizerd.glb`, 1,328,004 triangles),
//! made light and given a skeleton in Blender (`art/map/birds/buzzard.glb`, 800 triangles, a picture of 512
//! pixels, seven bones with the tail's two halves, the clips `Glide`, `Soar` and `Flap`):
//!
//! ```sh
//! Blender -b -P scripts/optimize-model.py -- docs/sketches/buizerd.glb <light.glb> 800 512 bake
//! Blender -b -P scripts/rig-bird.py -- <light.glb> art/map/birds/buzzard.glb buzzard
//! ```
//!
//! The scan was belly up and nose down; the rig script turns it over and levels it.

use super::habit::{Habit, Soaring};
use super::Form;

/// A buzzard soars: wide circles on a thermal, wings in a shallow V and tail fanned, climbing, hardly a beat,
/// sometimes two together, and it leaves in a long straight glide.
///
/// - 11.6 m/s in flapping flight, standard deviation 2.7 (Alerstam and others, "Flight speeds among bird
///   species", PLoS Biology 5, 2007, Protocol S1, `Buteo buteo`, 10 radar tracks); it glides away at 11, the
///   slow end of that, as the gull does.
/// - It circles at 8 m/s, by eye under its flapping speed, round 15 m: the radius at which it banks as the
///   white stork was measured to, 23 degrees (Akos and others, "Thermal soaring flight of birds and UAVs",
///   2010). Pennycuick's finding that the radius grows with the load on the wing would give a buzzard, loaded
///   half as much as a stork, 11 m at a slower speed.
/// - 3.4 beats a second, worked out (`scripts/rig-bird.py`).
/// - A climb of 1 m/s and a sink of 0.8, by eye; migrating steppe buzzards climb 1.9 m/s in Israel's thermals.
pub const FORM: Form = Form {
    name: "buzzard",
    model: include_bytes!("../../../../art/map/birds/buzzard.glb"),
    span: 1.24,
    grounded: None,
    habit: Habit::Soars(Soaring {
        circles_at: 8.0,
        glides_at: 11.0,
        radius: 15.0,
        turns: [2.0, 3.0],
        climbs: 1.0,
        sinks: 0.8,
        glides_for: 10.0,
        beats_a_second: 3.4,
        flaps_circling: (2, 2),
        flaps_gliding: &[],
    }),
};
