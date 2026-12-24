//! How each tree of Pascal's reference sheets (`atrium_tiles::Species`) is shaped seen near: one row
//! of numbers each, drawn by one general tree in `trees.wgsl` (`species_part`), so a tree of the
//! sheets is a row here and not a shader of its own. The rows are written in front of the shader
//! as an array (`SPECIES`), in the order of `Species::ALL`.
//!
//! The general tree: a trunk, which either forks into a few limbs (an oak's, a beech's) or goes on
//! to the top as a leader (a poplar's, a fir's); a crown whose outline is a width at each height,
//! from where the crown starts to the top; and clumps of leaf rosettes on that outline, each on a
//! branch from its limb or from the leader, as the crown trees' are. Every number is by eye, from
//! the sheets' silhouettes, in the style the sketches set.

use std::fmt::Write;

use atrium_tiles::Species;

/// The most limbs a forking trunk has, and the most clumps a crown has: the quads the general tree
/// is drawn with are for these many.
pub const MOST_LIMBS: u32 = 4;
pub const MOST_CLUMPS: u32 = 18;

/// The bark of a species: the drawing's trunk colour tinted, or a colour of its own; with the long
/// dark lines of furrowed bark, smooth, or light with short dark marks across it (a birch's, a
/// white poplar's).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Bark {
    Furrowed(Colour),
    Smooth(Colour),
    Marked(Colour),
}

/// A colour: times the drawing's (`Tint`), or its own (`Own`), 0 to 1 as the drawing's colours are
/// (sRGB, so `Own([0.5; 3])` is 808080).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Colour {
    Tint([f64; 3]),
    Own([f64; 3]),
}

impl Colour {
    /// The colour's numbers and 1 if they are its own, 0 if a tint, as the shader reads them.
    fn with_own(self) -> ([f64; 3], f64) {
        match self {
            Colour::Tint(tint) => (tint, 0.0),
            Colour::Own(own) => (own, 1.0),
        }
    }
}

/// The shape of a species. Shares of the tree's height or of its crown's radius, as said.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Shape {
    /// The trunk goes on to the top (a leader) instead of forking.
    leader: bool,
    /// Where a forking trunk forks, a share of the height.
    fork_at: f64,
    /// The trunk's width, a share of a crown tree's.
    trunk: f64,
    /// How many limbs a forking trunk forks into (at most `MOST_LIMBS`), and how far out they reach.
    limbs: u32,
    limb_out: f64,
    /// The outline: the crown from `crown_from` of the height to the top; widest at `widest` of
    /// the crown's height; `bottom` as wide at its bottom as there; and above, a superellipse of
    /// power `top` (1 a cone's point, 2 round, more than 2 flat-topped).
    crown_from: f64,
    widest: f64,
    bottom: f64,
    top: f64,
    /// How many clumps (at most `MOST_CLUMPS`), how big (a share of the radius), how high to how
    /// wide (under 1 a flat pad), how unevenly they stand in from the outline, how dark their
    /// inside (0: none, an airy crown), and how far above a clump its branch leaves the leader (a
    /// share of the clump's radius: a fir's branches hang).
    clumps: u32,
    clump: f64,
    flatten: f64,
    ragged: f64,
    inside: f64,
    droop: f64,
    /// The clumps are tiers round the leader, each as wide as the crown at its height (a conifer's),
    /// and the trunk stands straight.
    tiers: bool,
    /// The leaves hang from each clump in strands, a weeping willow's (`strand_part`), not rosettes.
    hangs: bool,
    /// How much it gives to the wind, as a share of a broadleaf's (`trees.wgsl`): conifers least.
    give: f64,
    /// How its bend grows up its height: 2 as a beam's, more for one that bends at its top.
    curve: f64,
    /// The leaves: a tint of the drawing's crown colour, or their own, for leaves that are not green (a
    /// tint of green cannot make red: it only darkens towards brown).
    leaves: Colour,
    bark: Bark,
}

/// A crown tree's: the dark inside of a clump.
const DENSE: f64 = crate::trees_shader::DEEP;
/// A lighter inside, for an open crown.
const OPEN: f64 = 0.8;
/// The drawing's trunk and leaves as they are.
const SAME: [f64; 3] = [1.0, 1.0, 1.0];

/// The general tree's rows: a broad, forking tree, which the others change.
const BROADLEAF: Shape = Shape {
    leader: false,
    fork_at: 0.3,
    trunk: 1.2,
    limbs: 4,
    limb_out: 0.5,
    crown_from: 0.3,
    widest: 0.4,
    bottom: 0.75,
    top: 2.0,
    clumps: 18,
    clump: 0.4,
    flatten: 0.85,
    ragged: 0.15,
    inside: DENSE,
    droop: 0.0,
    tiers: false,
    hangs: false,
    give: 1.0,
    curve: 2.0,
    leaves: Colour::Tint(SAME),
    bark: Bark::Furrowed(Colour::Tint(SAME)),
};

/// A conifer: a leader to the top and a cone of hanging tiers.
const CONIFER: Shape = Shape {
    leader: true,
    fork_at: 0.0,
    trunk: 1.2,
    limbs: 0,
    limb_out: 0.0,
    crown_from: 0.15,
    widest: 0.0,
    bottom: 1.0,
    top: 1.0,
    clumps: 18,
    clump: 0.37,
    flatten: 0.45,
    ragged: 0.12,
    inside: DENSE,
    droop: 0.4,
    tiers: true,
    hangs: false,
    give: 0.4,
    curve: 2.0,
    leaves: Colour::Tint([0.72, 0.84, 0.9]),
    bark: Bark::Furrowed(Colour::Tint([0.9, 0.85, 0.85])),
};

const GREY_SMOOTH: Bark = Bark::Smooth(Colour::Own([0.5, 0.5, 0.47]));

fn shape(species: Species) -> Shape {
    match species {
        // broad, irregular, a heavy trunk forking low into spreading limbs
        Species::Oak => Shape {
            trunk: 1.35,
            limb_out: 0.65,
            crown_from: 0.32,
            widest: 0.5,
            bottom: 0.85,
            clumps: 14,
            clump: 0.42,
            ragged: 0.38,
            inside: OPEN,
            bark: Bark::Furrowed(Colour::Tint([0.85, 0.85, 0.85])),
            ..BROADLEAF
        },
        // a dense, smooth dome down low on a smooth grey trunk
        Species::Beech => Shape {
            fork_at: 0.18,
            limb_out: 0.4,
            crown_from: 0.18,
            widest: 0.35,
            bottom: 0.85,
            top: 2.2,
            clump: 0.44,
            flatten: 0.9,
            ragged: 0.08,
            leaves: Colour::Tint([0.9, 0.95, 0.9]),
            bark: Bark::Smooth(Colour::Own([0.55, 0.55, 0.52])),
            ..BROADLEAF
        },
        // the leaves' own dark purple-red, 6e3238, by eye from the real tree in summer: the generated sheet
        // paints it a dark brown (4f3b25), and a tint of the drawing's green could only make brown
        Species::CopperBeech => Shape {
            leaves: Colour::Own([0.43, 0.2, 0.22]),
            ..shape(Species::Beech)
        },
        Species::Hornbeam => Shape {
            fork_at: 0.25,
            limb_out: 0.4,
            crown_from: 0.25,
            widest: 0.45,
            bottom: 0.7,
            clumps: 16,
            clump: 0.42,
            ragged: 0.12,
            leaves: Colour::Tint([1.05, 1.08, 1.0]),
            bark: GREY_SMOOTH,
            ..BROADLEAF
        },
        // an upright oval, open
        Species::Ash => Shape {
            fork_at: 0.35,
            limbs: 3,
            limb_out: 0.45,
            crown_from: 0.38,
            widest: 0.45,
            bottom: 0.6,
            clumps: 14,
            clump: 0.36,
            ragged: 0.2,
            inside: OPEN,
            leaves: Colour::Tint([1.05, 1.1, 1.0]),
            bark: Bark::Furrowed(Colour::Own([0.5, 0.5, 0.46])),
            ..BROADLEAF
        },
        Species::SycamoreMaple => Shape {
            crown_from: 0.3,
            widest: 0.45,
            leaves: Colour::Tint([1.0, 1.05, 0.95]),
            bark: Bark::Smooth(Colour::Own([0.52, 0.48, 0.42])),
            ..BROADLEAF
        },
        // a regular egg, the trunk running up into it
        Species::SmallLeavedLime => Shape {
            fork_at: 0.2,
            crown_from: 0.2,
            widest: 0.35,
            bottom: 0.8,
            top: 1.6,
            ragged: 0.08,
            ..BROADLEAF
        },
        Species::LargeLeavedLime => Shape {
            top: 1.8,
            leaves: Colour::Tint([1.06, 1.1, 1.0]),
            ..shape(Species::SmallLeavedLime)
        },
        // tall and ovate, open in tiers
        Species::Elm => Shape {
            fork_at: 0.3,
            limbs: 3,
            crown_from: 0.3,
            widest: 0.5,
            bottom: 0.6,
            top: 1.6,
            clumps: 16,
            clump: 0.35,
            flatten: 0.75,
            ragged: 0.2,
            ..BROADLEAF
        },
        // a narrow column on a leader
        Species::ColumnarElm => Shape {
            leader: true,
            crown_from: 0.12,
            widest: 0.4,
            bottom: 0.7,
            top: 1.6,
            clumps: 16,
            clump: 0.55,
            ragged: 0.1,
            ..BROADLEAF
        },
        Species::WhiteElm => Shape {
            crown_from: 0.3,
            widest: 0.45,
            bottom: 0.8,
            top: 2.2,
            ragged: 0.2,
            ..BROADLEAF
        },
        // a big dense dome of bulging clumps
        Species::HorseChestnut => Shape {
            fork_at: 0.22,
            trunk: 1.4,
            crown_from: 0.22,
            bottom: 0.85,
            top: 2.3,
            clumps: 16,
            clump: 0.47,
            ragged: 0.12,
            leaves: Colour::Tint([0.95, 1.05, 0.9]),
            ..BROADLEAF
        },
        // tiers of big clumps
        Species::SweetChestnut => Shape {
            fork_at: 0.25,
            trunk: 1.4,
            crown_from: 0.25,
            bottom: 0.85,
            clumps: 14,
            clump: 0.47,
            flatten: 0.65,
            ..BROADLEAF
        },
        // broad, in flat layered pads
        Species::Walnut => Shape {
            limb_out: 0.6,
            crown_from: 0.35,
            widest: 0.5,
            bottom: 0.85,
            top: 3.0,
            clumps: 16,
            flatten: 0.45,
            inside: OPEN,
            bark: Bark::Furrowed(Colour::Own([0.55, 0.53, 0.5])),
            ..BROADLEAF
        },
        // a tall egg, finely and evenly leaved, on pale bark
        Species::Plane => Shape {
            fork_at: 0.15,
            crown_from: 0.15,
            bottom: 0.8,
            top: 1.8,
            flatten: 0.9,
            ragged: 0.06,
            bark: Bark::Smooth(Colour::Own([0.64, 0.62, 0.5])),
            ..BROADLEAF
        },
        // open, crooked, in flat pads with light between them
        Species::Robinia => Shape {
            limb_out: 0.65,
            crown_from: 0.35,
            widest: 0.55,
            bottom: 0.7,
            top: 2.5,
            clumps: 14,
            clump: 0.35,
            flatten: 0.45,
            ragged: 0.25,
            inside: 0.0,
            leaves: Colour::Tint([1.1, 1.15, 0.95]),
            bark: Bark::Furrowed(Colour::Tint([0.85, 0.8, 0.8])),
            ..BROADLEAF
        },
        Species::HoneyLocust => Shape {
            clumps: 16,
            clump: 0.31,
            flatten: 0.55,
            leaves: Colour::Tint([1.12, 1.15, 0.9]),
            ..shape(Species::Robinia)
        },
        // an oval on a leader, banded red-brown bark
        Species::WildCherry => Shape {
            leader: true,
            crown_from: 0.3,
            widest: 0.4,
            bottom: 0.65,
            clumps: 16,
            clump: 0.36,
            flatten: 0.8,
            bark: Bark::Smooth(Colour::Own([0.45, 0.3, 0.27])),
            ..BROADLEAF
        },
        // tall broad ovals of grey-green on pale marked bark
        Species::GreyPoplar => Shape {
            leader: true,
            crown_from: 0.28,
            widest: 0.45,
            bottom: 0.65,
            top: 1.8,
            leaves: Colour::Tint([1.05, 1.12, 1.1]),
            bark: Bark::Marked(Colour::Own([0.7, 0.7, 0.66])),
            ..BROADLEAF
        },
        Species::WhitePoplar => Shape {
            leader: true,
            crown_from: 0.25,
            bottom: 0.6,
            top: 1.8,
            clumps: 16,
            leaves: Colour::Tint([1.15, 1.2, 1.2]),
            bark: Bark::Marked(Colour::Own([0.82, 0.82, 0.78])),
            ..BROADLEAF
        },
        // the Lombardy poplar of Dutch roads and dikes (Italiaanse populier), from the pictures Pascal showed:
        // a tall narrow column from low on a straight grey trunk, leaves up to a blunt point
        Species::LombardyPoplar => Shape {
            leader: true,
            trunk: 1.3,
            crown_from: 0.12,
            widest: 0.3,
            bottom: 0.55,
            top: 1.1,
            curve: 3.5,
            clumps: 18,
            clump: 0.85,
            flatten: 0.9,
            ragged: 0.1,
            leaves: Colour::Tint([0.92, 1.0, 0.92]),
            bark: Bark::Furrowed(Colour::Own([0.5, 0.48, 0.42])),
            ..BROADLEAF
        },
        // narrow and open, in tiers
        Species::Aspen => Shape {
            leader: true,
            crown_from: 0.25,
            bottom: 0.55,
            top: 1.7,
            clumps: 16,
            clump: 0.34,
            flatten: 0.7,
            ragged: 0.2,
            inside: OPEN,
            bark: Bark::Marked(Colour::Own([0.62, 0.63, 0.55])),
            ..BROADLEAF
        },
        // broad and uneven, domes of silvery green on spreading limbs
        Species::WhiteWillow => Shape {
            fork_at: 0.25,
            limb_out: 0.6,
            widest: 0.55,
            bottom: 0.8,
            clumps: 16,
            clump: 0.42,
            flatten: 0.7,
            ragged: 0.25,
            leaves: Colour::Tint([1.12, 1.12, 1.05]),
            ..BROADLEAF
        },
        // Pascal's weeping willow (`docs/sketches/weeping-willow.md`): a heavy trunk forking low into limbs
        // arching up and out, layered domes, and from each a curtain of strands almost to the ground, yellow-green
        Species::WeepingWillow => Shape {
            trunk: 1.6,
            fork_at: 0.22,
            limbs: 4,
            limb_out: 0.55,
            crown_from: 0.4,
            widest: 0.5,
            bottom: 0.8,
            top: 1.4,
            clumps: 9,
            clump: 0.38,
            flatten: 0.8,
            ragged: 0.15,
            hangs: true,
            leaves: Colour::Tint([0.97, 1.13, 0.85]),
            ..BROADLEAF
        },
        Species::DouglasFir => Shape {
            trunk: 1.3,
            crown_from: 0.2,
            ..CONIFER
        },
        // a neat, dense, dark cone from near the ground
        Species::NorwaySpruce => Shape {
            crown_from: 0.06,
            clump: 0.38,
            flatten: 0.5,
            ragged: 0.05,
            droop: 0.5,
            leaves: Colour::Tint([0.7, 0.82, 0.85]),
            ..CONIFER
        },
        // an airy light-green cone in level tiers
        Species::Larch => Shape {
            top: 1.1,
            clumps: 16,
            clump: 0.32,
            ragged: 0.15,
            inside: 0.0,
            droop: 0.2,
            leaves: Colour::Tint([1.12, 1.2, 0.95]),
            ..CONIFER
        },
    }
}

/// The species' rows, written as WGSL in front of `trees.wgsl`: the struct, the counts and the
/// array, in the order of `Species::ALL`.
pub fn wgsl() -> String {
    let mut text = String::new();
    let _ = writeln!(text, "const MOST_LIMBS: u32 = {MOST_LIMBS}u;");
    let _ = writeln!(text, "const MOST_CLUMPS: u32 = {MOST_CLUMPS}u;");
    let _ = writeln!(
        text,
        "struct Species {{ leader: f32, fork_at: f32, trunk: f32, limbs: f32, limb_out: f32, \
         crown_from: f32, widest: f32, bottom: f32, top: f32, clumps: f32, clump: f32, \
         flatten: f32, ragged: f32, inside: f32, droop: f32, tiers: f32, hangs: f32, bark_kind: f32, \
         give: f32, curve: f32, \
         leaves: vec4<f32>, bark: vec4<f32> }}"
    );
    let count = Species::ALL.len();
    let _ = write!(
        text,
        "const SPECIES: array<Species, {count}> = array<Species, {count}>("
    );
    for species in Species::ALL {
        let shape = shape(species);
        let (bark_kind, colour) = match shape.bark {
            Bark::Furrowed(colour) => (0.0, colour),
            Bark::Smooth(colour) => (1.0, colour),
            Bark::Marked(colour) => (2.0, colour),
        };
        let ([red, green, blue], own) = colour.with_own();
        let ([leaf_red, leaf_green, leaf_blue], leaf_own) = shape.leaves.with_own();
        let numbers = [
            f64::from(u8::from(shape.leader)),
            shape.fork_at,
            shape.trunk,
            f64::from(shape.limbs),
            shape.limb_out,
            shape.crown_from,
            shape.widest,
            shape.bottom,
            shape.top,
            f64::from(shape.clumps),
            shape.clump,
            shape.flatten,
            shape.ragged,
            shape.inside,
            shape.droop,
            f64::from(u8::from(shape.tiers)),
            f64::from(u8::from(shape.hangs)),
            bark_kind,
            shape.give,
            shape.curve,
        ]
        .map(|number| format!("{number:?}"))
        .join(", ");
        let _ = write!(
            text,
            "Species({numbers}, vec4<f32>({leaf_red:?}, {leaf_green:?}, {leaf_blue:?}, {leaf_own:?}), \
             vec4<f32>({red:?}, {green:?}, {blue:?}, {own:?})), "
        );
    }
    let _ = writeln!(text, ");");
    // how a tree of `TreeInstance::growth` gives to the wind: how much of what a broadleaf does (none for what is
    // no tree, a negative growth), and how its bend grows up it
    let _ = writeln!(
        text,
        "fn tree_bend(growth: f32) -> vec2<f32> {{\n    if (growth < 0.0) {{\n        return vec2<f32>(0.0, 2.0);\n    }}\n    \
         if (growth > 4.5) {{\n        let species = SPECIES[u32(growth - 5.0 + 0.5)];\n        \
         return vec2<f32>(species.give, species.curve);\n    }}\n    \
         let pine = growth > 0.5 && growth < 1.5;\n    return vec2<f32>(select(1.0, {PINE_GIVE:?}, pine), 2.0);\n}}"
    );
    text
}

/// What a pine gives to the wind of what a broadleaf does (`Shape::give` for the species).
const PINE_GIVE: f64 = 0.4;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_species_fits_the_quads_and_its_outline_is_a_crown() {
        for species in Species::ALL {
            let shape = shape(species);
            let name = species.name();
            assert!(shape.clumps >= 6 && shape.clumps <= MOST_CLUMPS, "{name}");
            assert!(
                shape.leader || (1..=MOST_LIMBS).contains(&shape.limbs),
                "{name}"
            );
            assert!((0.0..1.0).contains(&shape.crown_from), "{name}");
            assert!((0.0..1.0).contains(&shape.widest), "{name}");
            assert!(shape.bottom > 0.0 && shape.bottom <= 1.0, "{name}");
            assert!(shape.top >= 1.0, "{name}");
            assert!(
                shape.leader || shape.fork_at <= shape.crown_from,
                "{name}: forks above its crown"
            );
        }
    }

    #[test]
    fn the_rows_are_written_one_a_species_in_the_order_of_all() {
        let text = wgsl();
        assert_eq!(text.matches("Species(").count(), Species::ALL.len());
        assert!(text.contains(&format!("array<Species, {}>", Species::ALL.len())));
    }
}
