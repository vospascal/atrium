//! The white stork (ooievaar): Pascal's model of one in flight (`docs/sketches/stork-fly.glb`, 445,708
//! triangles), made light and given a skeleton in Blender (`art/map/birds/white-stork.glb`, 800 triangles,
//! a picture of 512 pixels, five bones, the clips `Glide`, `Soar` and `Flap`); neck stretched forward and
//! legs trailing as the scan has them. It is also the stork of the meadows (`animals/stork.rs`) in the air, so
//! the last step gives it the nine bones and three clips it needs to run, lift off and land (`Outing`):
//!
//! ```sh
//! Blender -b -P scripts/optimize-model.py -- docs/sketches/stork-fly.glb <light.glb> 800 512 bake
//! Blender -b -P scripts/rig-bird.py -- <light.glb> <rigged.glb> white-stork
//! python3 scripts/bird-afoot.py <rigged.glb> art/map/birds/white-stork.glb white-stork
//! ```

use super::habit::{Habit, Soaring};
use super::outing::Grounded;
use super::Form;

/// A stork soars as a buzzard does, larger and slower, and between thermals glides long with a few slow deep
/// beats. It is the rarest of the birds (`choice.rs`).
///
/// - Circling at 9.5 m/s round 21.7 m, a bank of 23 degrees: white storks tracked by GPS (Akos and others,
///   "Thermal soaring flight of birds and UAVs", 2010, from Akos and others, PNAS 105, 2008).
/// - 16 m/s in flapping flight (Alerstam and others, PLoS Biology 5, 2007, Protocol S1, `Ciconia ciconia`,
///   6 radar tracks of Bruderer and Boldt); it glides at 13, by eye under that.
/// - 2.9 beats a second, worked out (`scripts/rig-bird.py`).
/// - A climb of 1 m/s and a sink of 0.8, by eye.
///
/// Put up by a walker (`Grounded`):
/// - It lifts off at 8.0 m/s through the air, worked out: 3.4 kg on 0.54 m² of wing at a lift coefficient of 1.5 to
///   1.6. What the wind does not give it runs, at 4.5 m/s at the most, and its beating wings do the rest.
/// - It goes round as it soars. How it quickens, climbs, sinks and touches down is by eye.
pub const FORM: Form = Form {
    name: "white-stork",
    model: include_bytes!("../../../../art/map/birds/white-stork.glb"),
    span: 1.91,
    grounded: Some(Grounded {
        stands: 0.6,
        stride: 1.4,
        white: 0.96,
        runs: 4.5,
        quickens: 3.0,
        lifts_at: 8.0,
        climbs_at: 11.0,
        comes_in_at: 11.0,
        touches_at: 7.5,
        climbs: 2.0,
        climbs_round: 1.3,
        sinks: 2.2,
        circles_at: 9.5,
        radius: 21.7,
    }),
    habit: Habit::Soars(Soaring {
        circles_at: 9.5,
        glides_at: 13.0,
        radius: 21.7,
        turns: [1.5, 2.5],
        climbs: 1.0,
        sinks: 0.8,
        glides_for: 12.0,
        beats_a_second: 2.9,
        flaps_circling: (0, 0),
        flaps_gliding: &[(2.0, 3), (7.5, 4)],
    }),
};
