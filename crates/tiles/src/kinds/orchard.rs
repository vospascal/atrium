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
        swales: None,
    }),
    pattern: None,
    trees: Some(TreeRules {
        cell: 7.0,
        jitter: 0.08,
        radius: (2.2, 2.6),
        height: (3.0, 4.5),
        chance: 1.0,
        scrub: 0.0,
        core: None,
        fringe: None,
    }),
    pools: None,
    creeks: None,
};
