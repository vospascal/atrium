//! The rules of the sea kind.

use super::definition::{Bed, KindRules, Pattern, Role};

/// From high water to low water, in metres. The sea's level in a layout is high water; the tide only
/// falls from it. The North Sea's tide turns round an amphidromic point off the Dutch coast, and near
/// Den Helder and Texel, where the sketches are, its range is the smallest of the Dutch coast: 1.4 m is
/// a rounded figure for there, **not measured** (Rijkswaterstaat's tables were not readable when this
/// was written; a day's forecast for Texel in June had ranges of 1.1 to 1.3 m).
pub const TIDE_RANGE_METRES: f64 = 1.4;

pub(super) const RULES: KindRules = KindRules {
    name: "sea",
    code: "se",
    walk_cost: None,
    fill: "#7fa6a8",
    role: Role::OpenWater(Bed {
        clump: 0.95,
        // The sandy Holland coast, simplified to two slopes: 1 in 50 from the shore down to 1.5 m
        // (the beach face and the inner surf zone; Bosboom and Stive, Coastal Dynamics, give 1 in 50
        // near the waterline), then 1 in 100 (the outer surf zone and the upper shoreface: the
        // Dutch lower shoreface literature puts its slopes at 1 in 100 and gentler), down to 2.5 m,
        // 175 m from the shore, which a sea on a start map (165 to 187 m across from its shore at
        // the farthest) reaches. The README has the sources and what is not confirmed.
        slope: 0.02,
        knee: 1.5,
        outer_slope: 0.01,
        deepest: 2.5,
        sea: true,
        // No river comes onto the map through the sea: its water is the waves.
        inflow_speed: 0.0,
    }),
    pattern: Some(Pattern {
        width: 10.0,
        height: 8.0,
        rotation: 0.0,
        content: r##"<path d="M1,2 q1.2,-1 2.5,0 t2.5,0 M5,6 q1.2,-1 2.5,0 t2.5,0" stroke="#a9c4c2" stroke-width="0.3" fill="none" stroke-linecap="round"/>"##,
    }),
    trees: None,
    pools: None,
    creeks: None,
};
