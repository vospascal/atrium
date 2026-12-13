//! What the trees' shader (`trees.wgsl`) is given from Rust: its constants, written in front of it,
//! so that a number `trees.rs` tests is the number in the shader.

use std::fmt::Write as _;

use crate::tree_species;

/// A tree seen near is made of clumps of leaf rosettes on a branching trunk, as the sketches' trees are
/// (`docs/sketches/campsite-sheep-tile.png`): how many clumps, and how many rosettes each (by eye).
pub const CLUMPS: u32 = 6;
pub const LEAVES_PER_CLUMP: u32 = 30;

/// A tree seen near but small on the screen (`Steps::leaves`) has this many rosettes a clump, each as much
/// larger as covers the clump as the full number do (by eye, 2026-12-13): the rosettes are most of a tree's
/// quads, and so most of what a wood seen near costs.
pub const FEW_LEAVES_PER_CLUMP: u32 = 8;

/// The quads of a crown seen near: two of trunk and a branch to each clump, a dark inside to each clump,
/// and its rosettes, `leaves` a clump.
const fn crown_quads(leaves: u32) -> u32 {
    TRUNK_PIECES + CLUMPS + CLUMPS + CLUMPS * leaves
}

/// The quads of a willow seen near: the trunk's pieces, a branch to each clump, the inside of each, and each strand
/// in two pieces.
const WILLOW_QUADS: u32 =
    TRUNK_PIECES + WILLOW_CLUMPS + WILLOW_CLUMPS + 2 * WILLOW_CLUMPS * STRANDS_PER_CLUMP;

/// The quads every tree seen near is drawn with, with `leaves` rosettes a clump: as many as the one with
/// the most needs; one with fewer makes the rest into nothing. An apple tree is a crown's and its apples;
/// a birch the trunk's pieces, a branch to each clump and the rosettes; an alder its trunk, roots and
/// limbs, a branch to each clump and the rosettes; a pine the trunk's pieces, a branch to each pad, the
/// inside of each and the rosettes; a tree of the reference sheets (`tree_species`) the trunk's pieces,
/// its limbs, a branch to each clump, the inside of each and the rosettes, for the most limbs and clumps
/// one has.
const fn near_quads(leaves: u32) -> u32 {
    let apple = crown_quads(leaves) + APPLES;
    let birch = TRUNK_PIECES + BIRCH_CLUMPS + BIRCH_CLUMPS * leaves;
    let alder = TRUNK_PIECES
        + ALDER_ROOTS
        + ALDER_LIMBS
        + ALDER_LIMBS * ALDER_LEVELS
        + ALDER_LIMBS * ALDER_LEVELS * leaves;
    let pine = TRUNK_PIECES + PINE_PADS + PINE_PADS + PINE_PADS * leaves;
    let species = TRUNK_PIECES
        + tree_species::MOST_LIMBS
        + tree_species::MOST_CLUMPS
        + tree_species::MOST_CLUMPS
        + tree_species::MOST_CLUMPS * leaves;
    most(
        most(most(apple, WILLOW_QUADS), species),
        most(pine, most(birch, alder)),
    )
}

const fn most(one: u32, other: u32) -> u32 {
    if one > other {
        one
    } else {
        other
    }
}

/// The vertices of a tree seen near: two triangles a quad.
pub const NEAR_VERTICES: u32 = near_quads(LEAVES_PER_CLUMP) * 6;

/// The vertices of a tree seen near with `FEW_LEAVES_PER_CLUMP`: drawn as the vertices after the first
/// `NEAR_VERTICES`, which is how the shader knows it.
pub const FEW_LEAVES_VERTICES: u32 = near_quads(FEW_LEAVES_PER_CLUMP) * 6;

/// All by eye, read off the sketches' trees. Where the clumps are, as shares of the crown's radius and
/// half height: the top one's size and how far up it is, the ring's out, how far up its least and most,
/// and its clumps' size.
const TOP_CLUMP: f64 = 0.48;
const TOP_CLUMP_UP: f64 = 0.5;
const RING_OUT: f64 = 0.72;
const RING_UP_LEAST: f64 = -0.2;
const RING_UP_MOST: f64 = 0.3;
const RING_CLUMP: f64 = 0.4;
/// The trunk: how far under the crown's middle it forks (a share of the half height), how far its fork
/// leans out and its knee bends back (shares of the radius), and a branch's width as a share of the trunk's.
const FORK_UNDER: f64 = 0.85;
const TRUNK_LEAN: f64 = 0.15;
const TRUNK_BEND: f64 = 0.08;
const BRANCH_WIDTH: f64 = 0.7;
/// A clump's dark inside: its radius and how far behind the clump's middle, shares of the clump's radius.
const INSIDE: f64 = 0.8;
const INSIDE_BACK: f64 = 0.2;
/// A rosette: how far out on its clump's ball, its half size (shares of the clump's radius), and how much
/// its shade differs either way. A rosette's shape: the middle's radius, the petals' radius and how far out.
const LEAF_OUT: f64 = 0.95;
const LEAF_SIZE: f64 = 0.4;
const LEAF_SHADE: f64 = 0.06;
const PETAL_MIDDLE: f64 = 0.32;
const PETAL: f64 = 0.4;
const PETAL_OUT: f64 = 0.52;
/// The light on a rosette: how much the crown's ball counts beside its clump's; above `LIT_FROM` (half
/// Lambert, 0 facing away, 1 facing the light) it is the lit tone, below `SHADE_BELOW` the shaded one. Its
/// petals' rim: how wide (a share of the rosette's half size) and how much darker.
const CROWN_LIGHT: f64 = 1.0;
const PETAL_RIM: f64 = 0.06;
const RIM_SHADE: f64 = 0.82;
const LIT_FROM: f64 = 0.72;
const SHADE_BELOW: f64 = 0.42;
/// A willow, all by eye from Pascal's reference picture (a weeping willow drawn as the crowns are). Its
/// trunk's width as a share of a crown tree's. Its clumps: how many (one on top, the rest in a ring), the
/// top one's radius (a share of the crown's) and how far up (a share of the half height), the ring's out
/// (a share of the radius), how far up its least and most, and its clumps' radius. Its strands: how many a
/// clump, how low on its dome they start (a share of up to level, negative under it), how far round the
/// dome they go before they hang (radians), how far they hang and how far out they go (shares of the
/// clump's radius), their width at the top (the same), how much the
/// light turns down along one, and the width of its darker rim.
pub const WILLOW_CLUMPS: u32 = 5;
pub const STRANDS_PER_CLUMP: u32 = 60;
const WILLOW_TRUNK: f64 = 1.3;
const WILLOW_TOP_CLUMP: f64 = 0.5;
const WILLOW_TOP_UP: f64 = 0.35;
const WILLOW_RING_OUT: f64 = 0.62;
const WILLOW_RING_UP_LEAST: f64 = -0.1;
const WILLOW_RING_UP_MOST: f64 = 0.2;
const WILLOW_RING_CLUMP: f64 = 0.45;
const STRANDS_LOWEST: f64 = 0.2;
const STRAND_LONG: f64 = 2.2;
const STRAND_OUT: f64 = 0.25;
const STRAND_ARC: f64 = 0.7;
const STRAND_WIDE: f64 = 0.15;
const STRAND_TURN_DOWN: f64 = 1.6;
const STRAND_RIM: f64 = 0.15;

/// A pine, all by eye from the sketches' heath pines ("Stuifzand"). Its trunk's width as a share of a crown
/// tree's; how high it forks and how far the fork leans out (shares of the height and the radius). Its pads:
/// how many (one on top, the rest round it), how flat (height over width), the top one's radius and height,
/// the others' radius, how far out, and how high their lowest and highest (shares of the radius and the
/// height). Each pad is a crown's clump, `LEAVES_PER_CLUMP` rosettes.
pub const PINE_PADS: u32 = 5;
const PINE_TRUNK: f64 = 1.1;
const PINE_FORK_AT: f64 = 0.55;
const PINE_LEAN: f64 = 0.25;
const PAD_FLAT: f64 = 0.38;
const PINE_TOP_PAD: f64 = 0.4;
const PINE_TOP_PAD_AT: f64 = 0.92;
const PINE_PAD: f64 = 0.36;
const PINE_PAD_OUT: f64 = 0.95;
const PINE_PAD_LOWEST: f64 = 0.62;
const PINE_PAD_HIGHEST: f64 = 0.85;

/// An apple tree, all by eye from the sketch's orchard ("Polderboomgaard"): its trunk's width as a share of a
/// crown tree's; how many apples, how far out on their clump (a share of its radius), half their size (a
/// share of the crown's radius: far larger than a real apple, a drawn one, as the sketch's are), and their
/// colour.
pub const APPLES: u32 = 16;
const APPLE_TRUNK: f64 = 1.7;
const APPLE_OUT: f64 = 1.02;
const APPLE_SIZE: f64 = 0.055;
const APPLE_COLOUR: [f64; 3] = [0.78, 0.36, 0.16];

/// A birch, all by eye from the sketch's bog birches ("Hoogveen"): how many clumps; its trunk's width as a
/// share of a crown tree's, how far it leans out at the top (a share of the radius); where the clumps start
/// and end along it (shares of the height); how far out the widest go and how big they are (shares of the
/// radius); how far below its clump a branch leaves the trunk (a share of the height); the bark's colour
/// and its marks' colour, how far apart they are (metres) and how thick (a share of that).
pub const BIRCH_CLUMPS: u32 = 12;
const BIRCH_TRUNK: f64 = 0.75;
const BIRCH_LEAN: f64 = 0.15;
const BIRCH_CROWN_FROM: f64 = 0.4;
const BIRCH_CROWN_TO: f64 = 0.95;
const BIRCH_OUT: f64 = 0.8;
const BIRCH_CLUMP: f64 = 0.3;
const BIRCH_BRANCH_DROP: f64 = 0.06;
const BIRCH_BARK: [f64; 3] = [0.86, 0.85, 0.80];
const BARK_MARK: [f64; 3] = [0.20, 0.19, 0.18];
const BARK_MARK_EVERY: f64 = 0.35;
const BARK_MARK_THICK: f64 = 0.22;

/// An alder, all by eye from the sketch's carr ("Elzenbroekbos"): how many limbs, how many clumps along each
/// and how many roots; its trunk's width as a share of a crown tree's; how high it forks and where its limbs
/// end (shares of the height) and how far out (a share of the radius); where along a limb its clumps start
/// (a share of the limb); how far out the widest go and how big they are (shares of the radius); how high
/// on the trunk its roots leave it and how far out they reach (shares of the trunk's width).
pub const ALDER_LIMBS: u32 = 3;
pub const ALDER_LEVELS: u32 = 5;
pub const ALDER_ROOTS: u32 = 6;
const ALDER_TRUNK: f64 = 1.3;
const ALDER_FORK_AT: f64 = 0.3;
const ALDER_TOP: f64 = 0.9;
const ALDER_LIMB_OUT: f64 = 0.4;
const ALDER_CLUMPS_FROM: f64 = 0.15;
const ALDER_OUT: f64 = 0.55;
const ALDER_CLUMP: f64 = 0.3;
const ALDER_ROOT_UP: f64 = 0.8;
const ALDER_ROOT_OUT: f64 = 2.5;

/// The three tones, read off the sketches: the lit one is the crown's colour moved towards a warm
/// yellow-green (`WARM`, times the sun's colour) by `LIGHT_MIX`; the shaded one the crown's times `SHADE`;
/// a clump's inside the crown's times `DEEP`; the wood's shaded side its colour times `WOOD_SHADE`, and its lit
/// side, where it faces the light more than `WOOD_LIT_FROM`, times `WOOD_LIT` (the sketches' trunk: lit 8c704f,
/// its own colour 7b6244, by eye).
const WARM: [f64; 3] = [0.95, 1.0, 0.45];
const LIGHT_MIX: f64 = 0.45;
/// The lit tone of leaves of their own colour, not green (a copper beech's): their colour times this, so lighter
/// in their own hue. By eye.
const OWN_LEAF_LIT: f64 = 1.5;
const SHADE: f64 = 0.62;
const DEEP: f64 = 0.55;
const WOOD_SHADE: f64 = 0.65;
const WOOD_LIT: f64 = 1.15;
const WOOD_LIT_FROM: f64 = 0.45;

/// A trunk, as the sketches draw one, all by eye: how many pieces its curve is drawn in; how much wider it
/// is at its foot than its line of widths would give (the flare, falling off over the lowest part); its
/// bark's lines: how many across it, how wide (a share of its half-width) and how dark.
pub const TRUNK_PIECES: u32 = 5;
const TRUNK_FLARE: f64 = 0.6;
const BARK_LINES: f64 = 3.0;
const BARK_LINE_WIDE: f64 = 0.06;
const BARK_LINE_DARK: f64 = 0.78;

/// The constants the trees' shader reads, as WGSL.
pub fn constants() -> String {
    let mut text = String::new();
    let _ = writeln!(text, "const CLUMPS: u32 = {CLUMPS}u;");
    let _ = writeln!(text, "const LEAVES_PER_CLUMP: u32 = {LEAVES_PER_CLUMP}u;");
    let _ = writeln!(text, "const WILLOW_CLUMPS: u32 = {WILLOW_CLUMPS}u;");
    let _ = writeln!(text, "const PINE_PADS: u32 = {PINE_PADS}u;");
    let _ = writeln!(text, "const APPLES: u32 = {APPLES}u;");
    let _ = writeln!(text, "const BIRCH_CLUMPS: u32 = {BIRCH_CLUMPS}u;");
    let _ = writeln!(text, "const ALDER_LIMBS: u32 = {ALDER_LIMBS}u;");
    let _ = writeln!(text, "const ALDER_LEVELS: u32 = {ALDER_LEVELS}u;");
    let _ = writeln!(text, "const ALDER_ROOTS: u32 = {ALDER_ROOTS}u;");
    for (name, [red, green, blue]) in [("BIRCH_BARK", BIRCH_BARK), ("BARK_MARK", BARK_MARK)] {
        let _ = writeln!(
            text,
            "const {name}: vec3<f32> = vec3<f32>({red:?}, {green:?}, {blue:?});"
        );
    }
    let [red, green, blue] = APPLE_COLOUR;
    let _ = writeln!(
        text,
        "const APPLE_COLOUR: vec3<f32> = vec3<f32>({red:?}, {green:?}, {blue:?});"
    );
    let _ = writeln!(text, "const STRANDS_PER_CLUMP: u32 = {STRANDS_PER_CLUMP}u;");
    let _ = writeln!(
        text,
        "const FEW_LEAVES_PER_CLUMP: u32 = {FEW_LEAVES_PER_CLUMP}u;"
    );
    let _ = writeln!(text, "const NEAR_VERTICES: u32 = {NEAR_VERTICES}u;");
    let _ = writeln!(text, "const TRUNK_PIECES: u32 = {TRUNK_PIECES}u;");
    let [red, green, blue] = WARM;
    let _ = writeln!(
        text,
        "const WARM: vec3<f32> = vec3<f32>({red:?}, {green:?}, {blue:?});"
    );
    for (name, value) in [
        ("TOP_CLUMP", TOP_CLUMP),
        ("TOP_CLUMP_UP", TOP_CLUMP_UP),
        ("RING_OUT", RING_OUT),
        ("RING_UP_LEAST", RING_UP_LEAST),
        ("RING_UP_MOST", RING_UP_MOST),
        ("RING_CLUMP", RING_CLUMP),
        ("FORK_UNDER", FORK_UNDER),
        ("TRUNK_LEAN", TRUNK_LEAN),
        ("TRUNK_BEND", TRUNK_BEND),
        ("BRANCH_WIDTH", BRANCH_WIDTH),
        ("INSIDE", INSIDE),
        ("INSIDE_BACK", INSIDE_BACK),
        ("LEAF_OUT", LEAF_OUT),
        ("LEAF_SIZE", LEAF_SIZE),
        ("LEAF_SHADE", LEAF_SHADE),
        ("PETAL_MIDDLE", PETAL_MIDDLE),
        ("PETAL", PETAL),
        ("PETAL_OUT", PETAL_OUT),
        ("CROWN_LIGHT", CROWN_LIGHT),
        ("PETAL_RIM", PETAL_RIM),
        ("RIM_SHADE", RIM_SHADE),
        ("LIT_FROM", LIT_FROM),
        ("SHADE_BELOW", SHADE_BELOW),
        ("LIGHT_MIX", LIGHT_MIX),
        ("OWN_LEAF_LIT", OWN_LEAF_LIT),
        ("SHADE", SHADE),
        ("DEEP", DEEP),
        ("WOOD_SHADE", WOOD_SHADE),
        ("WOOD_LIT", WOOD_LIT),
        ("WOOD_LIT_FROM", WOOD_LIT_FROM),
        ("TRUNK_FLARE", TRUNK_FLARE),
        ("BARK_LINES", BARK_LINES),
        ("BARK_LINE_WIDE", BARK_LINE_WIDE),
        ("BARK_LINE_DARK", BARK_LINE_DARK),
        ("WILLOW_TRUNK", WILLOW_TRUNK),
        ("WILLOW_TOP_CLUMP", WILLOW_TOP_CLUMP),
        ("WILLOW_TOP_UP", WILLOW_TOP_UP),
        ("WILLOW_RING_OUT", WILLOW_RING_OUT),
        ("WILLOW_RING_UP_LEAST", WILLOW_RING_UP_LEAST),
        ("WILLOW_RING_UP_MOST", WILLOW_RING_UP_MOST),
        ("WILLOW_RING_CLUMP", WILLOW_RING_CLUMP),
        ("STRANDS_LOWEST", STRANDS_LOWEST),
        ("STRAND_LONG", STRAND_LONG),
        ("STRAND_OUT", STRAND_OUT),
        ("STRAND_ARC", STRAND_ARC),
        ("STRAND_WIDE", STRAND_WIDE),
        ("STRAND_TURN_DOWN", STRAND_TURN_DOWN),
        ("STRAND_RIM", STRAND_RIM),
        ("ALDER_TRUNK", ALDER_TRUNK),
        ("ALDER_FORK_AT", ALDER_FORK_AT),
        ("ALDER_TOP", ALDER_TOP),
        ("ALDER_LIMB_OUT", ALDER_LIMB_OUT),
        ("ALDER_CLUMPS_FROM", ALDER_CLUMPS_FROM),
        ("ALDER_OUT", ALDER_OUT),
        ("ALDER_CLUMP", ALDER_CLUMP),
        ("ALDER_ROOT_UP", ALDER_ROOT_UP),
        ("ALDER_ROOT_OUT", ALDER_ROOT_OUT),
        ("BIRCH_TRUNK", BIRCH_TRUNK),
        ("BIRCH_LEAN", BIRCH_LEAN),
        ("BIRCH_CROWN_FROM", BIRCH_CROWN_FROM),
        ("BIRCH_CROWN_TO", BIRCH_CROWN_TO),
        ("BIRCH_OUT", BIRCH_OUT),
        ("BIRCH_CLUMP", BIRCH_CLUMP),
        ("BIRCH_BRANCH_DROP", BIRCH_BRANCH_DROP),
        ("BARK_MARK_EVERY", BARK_MARK_EVERY),
        ("BARK_MARK_THICK", BARK_MARK_THICK),
        ("APPLE_TRUNK", APPLE_TRUNK),
        ("APPLE_OUT", APPLE_OUT),
        ("APPLE_SIZE", APPLE_SIZE),
        ("PINE_TRUNK", PINE_TRUNK),
        ("PINE_FORK_AT", PINE_FORK_AT),
        ("PINE_LEAN", PINE_LEAN),
        ("PAD_FLAT", PAD_FLAT),
        ("PINE_TOP_PAD", PINE_TOP_PAD),
        ("PINE_TOP_PAD_AT", PINE_TOP_PAD_AT),
        ("PINE_PAD", PINE_PAD),
        ("PINE_PAD_OUT", PINE_PAD_OUT),
        ("PINE_PAD_LOWEST", PINE_PAD_LOWEST),
        ("PINE_PAD_HIGHEST", PINE_PAD_HIGHEST),
    ] {
        let _ = writeln!(text, "const {name}: f32 = {value:?};");
    }
    text.push_str(&tree_species::wgsl());
    text
}
