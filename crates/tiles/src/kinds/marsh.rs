//! The rules of the marsh kind.

use super::definition::{Channel, Class, CreekRules, KindRules, Land, Pattern, Role};

pub(super) const RULES: KindRules = KindRules {
    name: "marsh",
    code: "ma",
    walk_cost: None,
    fill: "#a99f7c",
    role: Role::Ground(Land {
        clump: 0.85,
        class: Class::Rough,
        level: 0.5,
        roughness: 0.1,
        wavelength: 15.0,
        rise: 0.4,
        foredune: false,
        cliff: None,
        downs: None,
        bare: None,
        swales: None,
    }),
    pattern: Some(Pattern {
        width: 10.0,
        height: 10.0,
        rotation: 0.0,
        content: r##"<ellipse cx="3" cy="3" rx="2" ry="1" fill="#8f8468" fill-opacity="0.5"/><ellipse cx="7.5" cy="7" rx="1.6" ry="0.8" fill="#8f8468" fill-opacity="0.5"/>"##,
    }),
    trees: None,
    pools: None,
    creeks: Some(CreekRules {
        trunk_width: 4.5,
        reach_width: 2.5,
        tip_width: 1.4,
        tiles_per_mouth: 4.5,
        carrying: (0.5, 0.65),
        joint: (2.5, 7.5),
        door_margin: 2.0,
        swing: 3.0,
        swing_per_width: 1.1,
        meander_per_width: 11.0,
        channel: Channel {
            depth: 0.4,
            bank_run: 2.0,
            speed: 0.3,
        },
    }),
};
