//! The rules of the chalk kind: downland, short grass on chalk, which ends in a cliff where it meets the sea
//! (Pascal 2026-12-19, with four sketches: `docs/sketches/chalk-ledges-wide.png`, `chalk-cove-wide.png`,
//! `dover-south-foreland-wide.png` and `dover-langdon-bay-wide.png`).
//!
//! Plain chalk is a down of about 16 m, so by the sea a bluff of 10 to 25 m as in the ledges and the cove;
//! raised chalk grows with how deep it lies in its raised area to Dover's height, about 100 m
//! (`layout/height/downs.rs`). The real cliffs at Dover stand to 110 m (Shakespeare Cliff 106 m, the South
//! Foreland about 100 m: Ordnance Survey heights).

use super::definition::{
    Bare, Blocks, Class, Cliff, Downs, KindRules, Land, Role, Slips, STEEPEST_FACE,
};

/// How much higher a raised chalk tile stands for each ring of raised chalk between it and the edge of its
/// raised area, in metres: Pascal's figure, for a scarp of about 1 in 2.5 over the 25.5 to 29.4 m from one
/// ring of hexes to the next.
const RISE_PER_RING: f64 = 12.0;

/// The figures of chalk's landslip where the person lowers it at the sea (`Slips`; `layout/height/ledges.rs`): chalk
/// over clay slips at Folkestone Warren and Cow Gap (`docs/chalk-coast-figures.md` section 10).
const SLIPS: Slips = Slips {
    // up to 15 m at the Warren; 8 m by eye from the ledges sketch
    sea_cliff: 8.0,
    tread_slope: 0.05,
    // about 72 degrees: a small face of chalk, as the sketch's risers are; by eye
    riser_slope: 3.0,
    // 69 degrees
    join_slope: 2.6,
    riser_height: (5.0, 8.0),
    step_spacing: 27.5,
    wobble: 2.0,
    steps: 2,
    wavelength: 90.0,
};

pub(super) const RULES: KindRules = KindRules {
    name: "chalk",
    code: "ch",
    walk_cost: Some(1.2),
    // short downland grass: the khaki olive of the turf at Haven Brow in late summer sun (its hue from the median
    // `#7e7a40` of `docs/coast-look-references.md`, section 2; never a lawn's green), at the lightness of the map's
    // own grounds (pasture is `#b4bb62`, far lighter than a photograph's pasture): at the photograph's own
    // lightness the down stood as a dark stain beside every other ground of the map (by eye)
    fill: "#a8a15c",
    role: Role::Ground(Land {
        clump: 0.8,
        // unimproved grassland, as a heath is: it fades into pasture, a verge against a field, scrub against a wood
        class: Class::Rough,
        // a down's level: by the sea a bluff of 10 to 25 m with the wander (Pascal's figures, the ledges sketch)
        level: 16.0,
        // a slow roll of a few metres over a long wavelength: the downs' swell and not a dune's hummocks; by eye
        roughness: 4.0,
        wavelength: 140.0,
        // a raised chalk tile is a down (`downs`); this is what its sixths give a raised tile of another kind
        // whose banks are chalk (a dike through the downs), one ring of the down
        rise: RISE_PER_RING,
        foredune: false,
        cliff: Some(Cliff {
            // a few metres of shingle along a straight shore, by eye from the sketches (the ledges have a strip of
            // it); "narrow and intermittent" under the Seven Sisters (GCR28, `docs/chalk-coast-figures.md` section 6)
            foot: 4.0,
            // the shingle at the head of a bay: Birling Gap's beach is about 15 to 25 m wide at mid tide, measured
            // on a photograph against people (`docs/coast-look-references.md` section 3; no published width was
            // found, nor in the Beachy Head to Selsey Bill SMP's baseline appendix); the dry part above high water
            // is the narrower end of that, by eye
            bay_foot: 15.0,
            // 1 in 10: a gravel beach's face is "1 in 10 or steeper" (the usual figure for gravel beaches against
            // sand's 1 in 50); at the head of a bay the foot so stands 1.5 m where the face begins, the height of
            // a pocket beach's berm (`pocket::BERM`)
            foot_slope: 0.10,
            // the wave-cut platform: 1 in 60 at Beachy Head and Hope Gap (Hurst et al. 2016), about 200 m wide at
            // Dover running below low tide (GCR28); `docs/chalk-coast-figures.md` section 5. With the map's tide
            // of 1.4 m (`TIDE_RANGE_METRES`, the Dutch coast's) it dries 84 m out at low water, where Dover's range
            // of 5.8 m uncovers some 200 m: the slope is the rock's, the tide the map's
            platform: Some(1.0 / 60.0),
            // real chalk cliffs are all but vertical: as steep as the heights carry
            face_slope: STEEPEST_FACE,
            // the face runs from the foot to the top: no slope over it
            slope_over_wall: None,
            // a convex brow of turf about 3 m across and 1.5 m under the corner, by eye from the South Foreland
            // sketch
            brow: 6.0,
            // chalk's platform is smooth and its foot lies in fallen blocks, not ribs
            reefs: None,
            blocks: Some(&Blocks {
                // some 30 boulder arcs along 1,500 m south of St Margaret's under cliffs of 70 to 100 m: one every
                // 50 m (GCR28, `docs/chalk-coast-figures.md` section 7); a bigger cliff sheds more, a lower one
                // less, in proportion to its height, by eye
                spacing: 50.0,
                face: 70.0,
                // a valley's mouth or a cliff's end has no face to shed them, by eye: ground under 10 m 10 m
                // inland of the top
                inland: 10.0,
                // a heap's middle 3 to 7 m out from the face's foot, by eye from the photographs of a fan
                // (`docs/coast-look-references.md`, "Fallen blocks and fans")
                seaward: (3.0, 7.0),
                // lying about square to the face, up to 25 degrees either way, by eye
                turn: 25.0 * std::f64::consts::PI / 180.0,
            }),
            // chalk lowered at the sea slips, in ledges
            slips: Some(&SLIPS),
        }),
        downs: Some(Downs {
            rise_per_ring: RISE_PER_RING,
            // the top at about 100 m, the South Foreland's
            highest: 85.0,
            // a chalk scarp; Pascal's figure, the steepest the rings give
            scarp_slope: 0.4,
        }),
        bare: Some(Bare {
            // turf holds on chalk to about 45 degrees; steeper the chalk shows (Pascal's figure)
            slope: 1.0,
            // the cream white of the chalk in the sketches, by eye
            tone: "#e9e3cf",
        }),
        swales: None,
    }),
    pattern: None,
    // no trees on the down in this round: the sketches have a few low bushes of scrub at most
    trees: None,
    pools: None,
    creeks: None,
};
