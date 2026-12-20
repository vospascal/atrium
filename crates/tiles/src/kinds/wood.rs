//! The rules of the wood kind.

use super::definition::{Class, Core, KindRules, Land, Role, TreeRules};

pub(super) const RULES: KindRules = KindRules {
    name: "wood",
    code: "wo",
    walk_cost: Some(1.5),
    fill: "#7f9650",
    role: Role::Ground(Land {
        clump: 0.9,
        class: Class::Woody,
        level: 1.1,
        roughness: 0.3,
        wavelength: 18.0,
        rise: 5.0,
        foredune: false,
        cliff: None,
        downs: None,
        bare: None,
        swales: None,
    }),
    pattern: None,
    trees: Some(TreeRules {
        cell: 4.5,
        jitter: 1.0,
        radius: (2.0, 4.0),
        height: (10.0, 18.0),
        chance: 1.0,
        scrub: 3.0,
        core: Some(Core {
            from: 15.0,
            scale: 1.3,
        }),
        fringe: None,
    }),
    pools: None,
    creeks: None,
};
