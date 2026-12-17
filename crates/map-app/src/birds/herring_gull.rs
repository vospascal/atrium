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

use super::flight::Manner;
use super::Form;

/// The speeds are the slow end of what a herring gull flies, from memory and not looked up: going somewhere it
/// flaps steadily at 10 to 13 m/s through the air (the radar speeds of Alerstam and others, "Flight speeds
/// among bird species", PLoS Biology 5, 2007, have it near 12), and soaring it circles on still wings at 8 to
/// 10 m/s, slower, to sink less. They were 12 and 10; seen from afar, the gulls near the eye, Pascal
/// (2026-12-17): "it goes to fast i think". Slower than this a gull does not fly. A visit was "15 sec or so"
/// (Pascal, the same day), and then, seen in the game: "they are gone to fast leave them like 20~45 sec". So it
/// goes 1 to 2.75 times round a circle of 18 m, 14 to 39 seconds, and flies on for 6 seconds, 60 m: 20 to 45
/// seconds in all. How that is shared and the circle's size are by eye.
pub const FORM: Form = Form {
    name: "herring-gull",
    model: include_bytes!("../../../../art/map/birds/zeemeeuw-overhead.glb"),
    manner: Manner {
        soars_at: 8.0,
        travels_at: 10.0,
        turns: [1.0, 2.75],
        leaves_for: 6.0,
    },
    circles_round: 18.0,
    // in the game Pascal found life size "to small" and three times "better", then "between live size and 3x
    // is good", and then: "1.5x and 3.5x or something is fine as well just change sizes up bit once a while
    // they dont all are at same height right" (2026-12-17)
    drawn_at: [1.5, 3.5],
};
