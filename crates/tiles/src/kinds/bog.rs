//! The rules of the bog kind.

use super::definition::{Class, KindRules, Land, Pattern, PoolRules, Role, TreeRules};

pub(super) const RULES: KindRules = KindRules {
    name: "bog",
    code: "bo",
    walk_cost: Some(3.0),
    fill: "#a8845e",
    role: Role::Ground(Land {
        clump: 0.8,
        class: Class::Rough,
        level: 1.5,
        roughness: 0.2,
        wavelength: 6.0,
        rise: 1.0,
        foredune: false,
        cliff: None,
        downs: None,
        bare: None,
        swales: None,
    }),
    pattern: Some(Pattern {
        width: 5.0,
        height: 5.0,
        rotation: 0.0,
        content: r##"<circle cx="1" cy="1.2" r="0.4" fill="#c2603f"/><circle cx="3.6" cy="2.6" r="0.4" fill="#c2603f"/><circle cx="2" cy="4.2" r="0.4" fill="#c2603f"/>"##,
    }),
    trees: Some(TreeRules {
        cell: 20.0,
        jitter: 1.0,
        // downy birches at the bog's edge (`fringe`), as the sketch's "Hoogveen" has them: tall and slim,
        // 6 to 9 m (they grow 5 to 10 m there; the stunted ones out on the open bog are not drawn)
        radius: (1.3, 1.8),
        height: (6.0, 9.0),
        chance: 0.25,
        scrub: 0.0,
        core: None,
        fringe: Some(8.0),
    }),
    pools: Some(PoolRules {
        cell: 14.0,
        chance: 0.47,
        middle: Some(12.0),
        radius: (2.0, 5.0),
        // Peat water seen under an overcast sky, by eye from the Hoogveen sketch.
        fill: "#65594c",
        troughs: None,
        // a bog pool is no round hole but bulges and bays, as the moss grows round it (Pascal 2026-12-15: "the
        // ponds a bit more of an organic shape as well"; the moss clumps' gentle lobes)
        lobes: Some(0.6),
    }),
    creeks: None,
};
