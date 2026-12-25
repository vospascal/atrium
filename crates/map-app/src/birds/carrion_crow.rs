//! The carrion crow (zwarte kraai): Pascal's model of one in flight (`docs/sketches/crow.glb`, 761,798
//! triangles), made light and given a skeleton in Blender (`art/map/birds/carrion-crow.glb`, 798 triangles,
//! a picture of 512 pixels, five bones, the clips `Glide` and `Flap`):
//!
//! ```sh
//! Blender -b -P scripts/optimize-model.py -- docs/sketches/crow.glb <light.glb> 800 512 bake
//! Blender -b -P scripts/rig-bird.py -- <light.glb> art/map/birds/carrion-crow.glb carrion-crow
//! ```

use super::habit::{Habit, Passing};
use super::Form;

/// A crow never soars: it goes somewhere, straight, beating steadily and deep, alone or with one or two
/// strung out behind it, and lower than the gulls.
///
/// - 13.5 m/s in flapping flight, standard deviation 2.6 (Alerstam and others, "Flight speeds among bird
///   species", PLoS Biology 5, 2007, Protocol S1, `Corvus corone`, 5 radar tracks); it flies at 11, the slow
///   end of that, as the gull does: going somewhere by day a crow does not hurry as a migrating one does.
/// - 3.4 beats a second, the rook's measured rate (`scripts/rig-bird.py`).
/// - The changes of course, at most 0.2 radians a second (a bank of 13 degrees) and 0.3 radians from the way
///   it came, are by eye.
pub const FORM: Form = Form {
    name: "carrion-crow",
    model: include_bytes!("../../../../art/map/birds/carrion-crow.glb"),
    span: 0.91,
    grounded: None,
    habit: Habit::Passes(Passing {
        speed: 11.0,
        turns_most: 0.2,
        strays_most: 0.3,
        holds: [2.0, 4.5],
    }),
};
