//! The rules of the orchard kind.

use super::definition::{Class, KindRules, Land, Role, TreeRules};

pub(super) const RULES: KindRules = KindRules {
    name: "orchard",
    code: "or",
    walk_cost: Some(1.5),
    fill: "#aab85e",
    role: Role::Ground(Land {
        clump: 0.9,
        class: Class::Arable,
        level: 1.0,
        roughness: 0.08,
        wavelength: 20.0,
        rise: 2.0,
        foredune: false,
        cliff: None,
        downs: None,
        bare: None,
        swales: None,
    }),
    pattern: None,
    trees: Some(TreeRules {
        cell: 7.0,
        jitter: 0.08,
        radius: (2.2, 2.6),
        // standard trees (hoogstam), as the sketches' orchard is: the crown is a ball 0.8 times as high as
        // its radius is wide (`standing::FLATTENING`), on a clear trunk of about 2 m, the 1.8 m a
        // standard's stem is at the least, so 5.5 to 6.5 m in all; real ones grow to 6 to 8 m
        height: (5.5, 6.5),
        chance: 1.0,
        scrub: 0.0,
        core: None,
        fringe: None,
    }),
    pools: None,
    creeks: None,
};
