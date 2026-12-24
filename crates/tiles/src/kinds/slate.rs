//! The rules of the slate kind: the Cornish killas coast, short maritime grass and heath over dark grey-brown
//! slate, which ends in a slope-over-wall cliff where it meets the sea (the sketches
//! `docs/sketches/cornwall-headland-wide.png`, `cornwall-tin-coast-wide.png` and `cornwall-cove-wide.png`; the
//! published figures in `docs/cornwall-coast-figures.md`, cited by section).
//!
//! Plain slate is a low coast of about 24 m, a cliff of 20 to 30 m with the wander; raised slate climbs by rings
//! to the real height of the north coast, 100 m (Pentire Point's cliffs are 80 to 100 m, section 1). The sketches
//! draw their cliffs three to four times too low (the figures' last section): the heights here are the real ones.

use super::definition::{
    Bare, Class, Cliff, Downs, KindRules, Land, Reefs, Role, SlopeOverWall, STEEPEST_FACE,
};

/// The foot of the slate coast, broken into "ribs, reefs and stacks along the structure"
/// (`docs/cornwall-coast-figures.md` section 4). No size of any of them is published there: all by eye from
/// the sketches `docs/sketches/cornwall-*-wide.png` unless said.
const REEFS: Reefs = Reefs {
    // the beds run out to the west-south-west, one way along the whole coast
    strike: 215.0 * std::f64::consts::PI / 180.0,
    // rocky and open stretches of the order of 100 m, two to five tiles
    stretch: 90.0,
    spacing: 14.0,
    bend: 4.0,
    narrow: (4.0, 10.0),
    broad: (20.0, 35.0),
    broad_share: 0.22,
    gap_share: 0.28,
    // awash at high water at the outer end, and bare further out as the tide falls
    height: (3.0, 6.0),
    // most ribs are short and a few reach far (`layout/height/reefs.rs`). Hartland's platforms reach 300 m at
    // 160 m mean (section 4); what stands clear of the water here are the near ribs of such a platform
    reach: (22.0, 75.0),
    broken: 1.2,
    apron: (10.0, 28.0),
    apron_height: 3.2,
    islet_apart: 24.0,
    islet_share: 0.35,
    islet_out: (8.0, 55.0),
    islet_radius: (2.0, 8.0),
    islet_top: (-0.5, 2.0),
    shoulder: 26.0,
    boulder_reach: 9.0,
    boulder_apart: 6.0,
    boulder_share: 0.8,
    // 4 to 6 m long, few and close against the rock, by eye: larger than most measured (section 4: 0.5 to 2 m
    // at Bedruthan), which from the map's height were dark specks
    boulder_radius: (2.0, 3.2),
    boulder_top: (1.0, 1.7),
};

/// How much higher a raised slate tile stands for each ring of raised slate between it and the edge of its raised
/// area, in metres. A slope of 0.34 to 0.39 between two tile centres (19 to 21 degrees), so the land climbing
/// inland is well under the cliff's slope of head (45 degrees) and the cliff stays the steep part of the coast,
/// as the plateau behind the Cornish cliffs is (section 1: Penwith's "degraded plateau"); and it puts the
/// Rumps' 63 m (section 7) at the fourth ring, Penwith's commonly 50 to 90 m at the third to the seventh.
const RISE_PER_RING: f64 = 10.0;

pub(super) const RULES: KindRules = KindRules {
    name: "slate",
    code: "sl",
    // short turf and low heath, rougher underfoot than a grazed down, as a heath; by eye
    walk_cost: Some(1.3),
    // maritime grass and heath, a duller olive-brown than chalk's downland turf (`#a3a85e`): the mean of four
    // medians measured on photographs of the cliff tops (`docs/coast-look-references.md` section 7: summer grass
    // #656b39, bleached grass #7b7253 and #7c7555, the heath at the Crowns #696140). Thrift does not colour the turf
    // from a distance; heather, gorse and the winter brown are a later round's.
    fill: "#716d48",
    role: Role::Ground(Land {
        clump: 0.8,
        // unimproved grass and heath: it fades into pasture, a verge against a field, scrub against a wood
        class: Class::Rough,
        // a low coast of the order of 20 to 30 m with the wander: Hartland's lowest cliffs just over 30 m at a
        // valley mouth, Backways Cove's 15 m, the hanging valleys of the slate coast at 14 to 37 m (section 1 and
        // 6); the level is by eye in that range
        level: 24.0,
        // rougher than a down: hummocks about a tile apart and a few metres high, by eye from the sketches (a
        // down's swell is 4 m over 140 m)
        roughness: 5.0,
        wavelength: 60.0,
        // a raised slate tile is a down (`downs`); this is what its sixths give a raised tile of another kind whose
        // banks are slate, one ring of the down
        rise: RISE_PER_RING,
        foredune: false,
        cliff: Some(Cliff {
            // no beach foot: the rock runs into the water (the sea's bed and its reefs are a later round's)
            foot: 0.0,
            // nor in a cove: a slate cove's beach is its sand (`layout/height/pocket.rs`)
            bay_foot: 0.0,
            foot_slope: 0.0,
            // no figure for the slope of a Cornish platform ("narrow steps" at Tintagel, "tend to be steep" at Land's
            // End: `docs/cornwall-coast-figures.md` section 4); the sea's own bed until one is found
            platform: None,
            // the wall is near vertical (section 1: "a vertical bedrock lower cliff"; "a near vertical cliff"), as
            // steep as the heights carry
            face_slope: STEEPEST_FACE,
            slope_over_wall: Some(SlopeOverWall {
                // How high the sea works the rock on an exposed coast: at Porth Nanven, on the exposed west, the
                // vertical cliff is water-worn up to about 12 m (section 1, GCR14, measured). The wall's height
                // against the slope's was found for no Cornish site; on a sheltered coast the head comes down
                // nearly to the platform (Boscawen, 12 m of head over a platform at 3.5 m), so the wall is lower
                // there: the map has no exposure per shore yet, and every slate shore is the exposed one.
                wall: 12.0,
                // 45 degrees: at Tintagel the faults dipping seawards at about 45 degrees give the slope its angle
                // (section 1, GCR28)
                slope: 1.0,
            }),
            // the convex top of the slope: it rounds over the last 20 m of height into the top, by eye from the
            // sketches (the grass curls over the top of the rock); on plain slate, where the cliff stands less than
            // that over the wall, the whole slope is convex, steepening down to the wall's top
            brow: 20.0,
            // slate's wall is worked by the sea and its head slides: no fallen blocks of rock are modelled (the
            // models are chalk's)
            reefs: Some(&REEFS),
            blocks: None,
            // slate fails along its joints and does not slip in steps (no figure for it was looked for)
            slips: None,
        }),
        downs: Some(Downs {
            rise_per_ring: RISE_PER_RING,
            // the top at 100 m: Pentire Point's cliffs are 80 to 100 m, Tintagel's over 100 m (section 1)
            highest: 76.0,
            // the steep-sided valleys of the slate country (section 6, no figure): 1 in 2, by eye
            scarp_slope: 0.5,
        }),
        bare: Some(Bare {
            // The slope of head is grown over at its 45 degrees (section 1), so turf holds on slate to past it;
            // the drawing shows the bare rock from 0.85 times this, 1.06, just over the slope, and all of it from
            // 1.2 times, 1.5 (56 degrees): the wall and nothing else. By eye.
            slope: 1.25,
            // the rock at mid height, one tone for the whole wall: the Rumps' walls, brown-grey, measured on a
            // photograph (`docs/coast-look-references.md` section 7, #6f5f52). This tone is the drawing's alone:
            // the map app paints the wall in its zones, dark at the water, orange lichen over it, pale grey higher
            // up (its `rock::SLATE`).
            tone: "#6f5f52",
        }),
        swales: None,
    }),
    pattern: None,
    // the headland and its hinterland are "devoid of trees" (section 7); the gorse and heather are a later round's
    trees: None,
    pools: None,
    creeks: None,
};
