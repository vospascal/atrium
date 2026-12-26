//! The grey seal, hauled out: males 1.95 to 2.3 m and females 1.6 to 1.95 m long in the east Atlantic (Wikipedia,
//! "Grey seal"), a few together on a sandbank or a quiet beach above the water's edge. It lies, lifts its head
//! and now and then shuffles. A bank the tide covers has none. It does not swim yet. Speeds and how often are
//! by eye.
use super::habitat::{HAUL, SEA};
use super::species::{Clip, Deed, Home, Species};
use super::wary::{Foul, Wary};

pub static SPECIES: Species = Species {
    name: "grey-seal",
    near: include_bytes!("../../../../art/map/animals/grey-seal.glb"),
    far: include_bytes!("../../../../art/map/animals/grey-seal-far.glb"),
    other_coat: None,
    length: 1.9,
    shadow: [0.8, 0.4],
    bird: false,
    walk_speed: 0.25,
    graze_speed: 0.1,
    swim_speed: 0.0,
    turn_rate: 25.0,
    spacing: 3.0,
    wander: 0.6,
    size_spread: 0.1,
    home: Home::Territory {
        ground: HAUL,
        span: 1,
        share: 0.25,
        group: [2, 4],
        least_samples: 200,
        round: 300.0,
        rest: Clip::Lie,
        out_at_noon: 1.0,
        deeds: &[
            (0.55, Deed::Stay(Clip::Lie, [20.0, 60.0])),
            (0.22, Deed::Stay(Clip::Look, [8.0, 8.0])),
            (0.13, Deed::Move(Clip::Walk, [0.4, 1.2], 1.0)),
            (0.1, Deed::Stay(Clip::Stand, [4.0, 10.0])),
        ],
    },
    flies: None,
    wary: Wary {
        flight: [100.0, 165.0],
        alert: 1.5,
        reaction: [1.0, 2.5],
        alarm: Clip::Look,
        edges: false,
        speed: 0.9,
        far: 45.0,
        cover: SEA,
        over: HAUL | SEA,
        together: true,
        foul: Foul::Unmoved,
    },
};
