//! What a wave does where the sea meets a steep shore: a rock, the side of a groyne, a mound, a wall, a cliff.
//!
//! The sea's surf (`waves.rs`) is rows made for a gently shelving sand beach, where a wave spills and goes on
//! as a bore to the shore. On a steep face the surf zone is narrower than a wavelength: the wave plunges,
//! collapses or surges on the face, runs up it and falls back, and some of it is reflected; against a wall in
//! water deep enough it does not break at all but is thrown back, and the water in front stands up and down.
//! This says which of these happens at a shore and how far its white water reaches, from published figures,
//! with no device: the shader (`water.wgsl`, `shore_response`) does the same sums with these constants
//! (`constants`), kept equal to `response` by reading, as `waves::mark_velocity` is.
//!
//! The sources, each where it is used:
//! - the breaker type from the surf similarity (Iribarren) number on the deep-water height, ξ0 = tan α /
//!   sqrt(H0 / L0): spilling under 0.5, plunging to 3.3, collapsing or surging above (Battjes 1974, *Surf
//!   similarity*, ICCE 14, as the Coastal Engineering Manual II-4 quotes it);
//! - the run-up on a slope, Ru2% / Hm0 = 1.65 γf ξm-1,0 and at most γf (4.0 − 1.5 / sqrt(ξm-1,0)) (EurOtop
//!   2018, eqs. 5.1 and 5.2, with Tm-1,0 = Tp / 1.1), with γf for rough rock;
//! - whether a wave breaks against a wall (impulsive) or is thrown back by it (non-impulsive, a standing
//!   wave): h² / (Hm0 Lm-1,0) at the wall's toe, impulsive under 0.23 (EurOtop 2018), with a transition between
//!   0.2 and 0.3 (EurOtop 2007's band of the same number, then called h*);
//! - how much is reflected from a slope of rock, Kr = 0.6 ξ0² / (6.6 + ξ0²) (Seelig and Ahrens 1981, CERC
//!   TP 81-1, their figures for rubble mounds), and from a wall all of it (their smooth slope's limit, 1).

use std::f64::consts::PI;
use std::fmt::Write;

use crate::waves::{self, BREAKER_INDEX};

/// The surf similarity number from which a wave plunges rather than spills, and from which it collapses or
/// surges rather than plunges (Battjes 1974, on the deep-water height).
pub const PLUNGING_FROM: f64 = 0.5;
pub const SURGING_FROM: f64 = 3.3;

/// The run-up on a slope: its linear coefficient, and the two numbers of its most (EurOtop 2018, 5.1 and 5.2).
const RUN_UP_LINEAR: f64 = 1.65;
const RUN_UP_MOST: f64 = 4.0;
const RUN_UP_MOST_FALL: f64 = 1.5;

/// How much rough rock takes off the run-up, γf: EurOtop 2018 gives about 0.55 for rock on an impermeable
/// core and 0.40 on a permeable one. A rock or a cliff of the map has no core to soak up the water: 0.55.
const ROCK_ROUGHNESS: f64 = 0.55;

/// The mean period over the spectrum's first negative moment, Tm-1,0, that the run-up and the wall's numbers are
/// in, from the peak period the map's sea has: Tp / 1.1 (EurOtop 2018).
const SPECTRAL_PERIOD_SHARE: f64 = 1.0 / 1.1;

/// Between these two values of h² / (H Lm-1,0) at a wall's toe the wave goes over from breaking against it to
/// standing in front of it (EurOtop 2007's band; the 2018 edition's single line, 0.23, is inside it).
pub const IMPACT_BELOW: f64 = 0.2;
pub const STANDING_ABOVE: f64 = 0.3;

/// Seelig and Ahrens's reflection from a slope of rubble, Kr = a ξ0² / (b + ξ0²).
const RUBBLE_REFLECTION_A: f64 = 0.6;
const RUBBLE_REFLECTION_B: f64 = 6.6;

/// How much of a wave a wall throws back that it does not break on: all of it (an impermeable vertical face;
/// Seelig and Ahrens's smooth slope tends to 1 as it steepens).
pub const WALL_REFLECTION: f64 = 1.0;

/// From which slope of the face at the waterline a shore is steep, and from which it is steep in full, as tan α.
/// A choice: steeper than anything of sand the generator makes (its beach is at most 1 in 50, its bar's flanks
/// about 1 in 10 and the cut of a creek 1 in 5), so that a sand beach keeps its own surf; the sea dike's face
/// (1 in 2.5), a groyne's side (1 in 2) and the offshore lighthouse's mound (1 in 1) are steep.
pub const STEEP_FROM: f64 = 0.25;
pub const STEEP_FULL: f64 = 0.33;

/// From which slope a face is a wall, and from which wholly one, as tan α: 2 in 1 (63 degrees) and 4 in 1 (76).
/// A choice: EurOtop's run-up is for slopes and its wall chapter for faces near the vertical; between them the
/// two are blended.
pub const WALL_FROM: f64 = 2.0;
pub const WALL_FULL: f64 = 4.0;

/// How deep the water is, in metres, where a steep shore's line is taken to be: the bed shallower than this is
/// the shore's, where the swash runs. By eye, the depth the beach's own swash fades over (`water.wgsl`, `swell`).
pub const WATERLINE_DEPTH: f64 = 0.15;

/// How far, in metres, the shader looks from a point for a steep shore's line: under the field's margin of the
/// neighbours' water (16 m), so that a chunk and its neighbour find the same line and the band has no seam.
pub const LOOK_METRES: i32 = 12;

/// From how far from its line, in metres, a steep shore's band and the waves it throws back fade, and from how far
/// there is none: the shader's `share` and the mirrored wave go to nothing between these.
pub const FADE_FROM: f64 = 6.0;
pub const REACH: f64 = 11.0;

/// The steepest step from one sample of the field to the next, in metres a metre, that cannot be part of a steep
/// shore: the shader reads a face's slope from the field filtered between its samples, whose slope is at most
/// √2 times the steepest step between two samples side by side, so a face it reads as steep as `STEEP_FROM` has
/// a step of at least `STEEP_FROM / √2` (0.177) somewhere. A little under that.
pub const MAP_STEP_FROM: f32 = 0.17;

/// How deep the shallower sample of a step may lie and still be part of a steep shore's face, in metres under
/// high water: the line is at `WATERLINE_DEPTH` under the tide's lowest water, and the face is read out to 4 m
/// from it, where it may have gone down another metre at `STEEP_FROM`. A steep step deeper (the wall of a
/// channel in deep water) is no shore at any tide.
pub const MAP_DEEPEST: f32 =
    (atrium_tiles::TIDE_RANGE_METRES + WATERLINE_DEPTH + 4.0 * STEEP_FROM) as f32;

/// How far from a step of a steep shore, in metres, a point can be and have any of the shore's white water or the
/// waves it throws back: `REACH` from the line, the line up to the 4 m the face is read over from the step, a
/// sample's width, and the metre the map's filtering can be off by (a distance filtered between samples is off
/// by at most half a diagonal). The shader looks for no shore farther than this from one.
pub const MAP_NEAR: f32 = (REACH + 4.0 + 1.0 + 1.0) as f32;

/// The distance the map holds, in metres, beyond which a texel is only "far": a little over `MAP_NEAR`, so the
/// filtering across the step from far to near is beyond the gate.
pub const MAP_FAR: f32 = 20.0;

/// Where a steep shore is near, for the water's field (`WaterField::shore_bytes`): for each of its texels, `depths`
/// row by row and `across` a row with `sea` saying which have the sea's water and `outside` which are past the
/// map's rim, how near the nearest step of a steep shore is, as a byte: 255 on the step, 0 at `MAP_FAR` and
/// beyond (so a texture of nothing is far). A step is two samples side by side of the map, at least one of the
/// sea, `MAP_STEP_FROM` or more apart in depth, the shallower `MAP_DEEPEST` or less (dry ground is 0 deep: a
/// wall's top is a step). Past the rim the sea is carried on a way and then stops at nothing, which is no shore. `None` where no texel is
/// nearer than `MAP_FAR`: most chunks, which the renderer gives a texel of nothing. The distance is exact
/// (Euclidean, from the nearest step's sample), found a row at a time and then over the rows within `MAP_FAR`.
pub fn near_map(depths: &[f32], sea: &[bool], outside: &[bool], across: usize) -> Option<Vec<u8>> {
    let mut step = vec![false; depths.len()];
    let mut any = false;
    for row in 0..across {
        for column in 0..across {
            let here = row * across + column;
            for other in [
                (column + 1 < across).then(|| here + 1),
                (row + 1 < across).then(|| here + across),
            ]
            .into_iter()
            .flatten()
            {
                let (a, b) = (depths[here], depths[other]);
                if (sea[here] || sea[other])
                    && !(outside[here] || outside[other])
                    && (a - b).abs() >= MAP_STEP_FROM
                    && a.min(b) <= MAP_DEEPEST
                {
                    step[here] = true;
                    step[other] = true;
                    any = true;
                }
            }
        }
    }
    if !any {
        return None;
    }
    // along each row, how far the nearest step is, in samples (`far` where there is none within the map's reach)
    let far = MAP_FAR.ceil() as usize + 1;
    let mut along = vec![far; depths.len()];
    for row in 0..across {
        let line = &step[row * across..(row + 1) * across];
        let out = &mut along[row * across..(row + 1) * across];
        let mut last: Option<usize> = None;
        for column in 0..across {
            if line[column] {
                last = Some(column);
            }
            if let Some(last) = last {
                out[column] = (column - last).min(far);
            }
        }
        last = None;
        for column in (0..across).rev() {
            if line[column] {
                last = Some(column);
            }
            if let Some(last) = last {
                out[column] = out[column].min(last - column);
            }
        }
    }
    let mut bytes = vec![0u8; depths.len()];
    let mut near = false;
    for row in 0..across {
        for column in 0..across {
            let first = row.saturating_sub(far);
            let last = (row + far).min(across - 1);
            let mut nearest = f32::INFINITY;
            for other in first..=last {
                let sideways = along[other * across + column];
                if sideways < far {
                    let down = other.abs_diff(row) as f32;
                    nearest = nearest.min((down * down + (sideways * sideways) as f32).sqrt());
                }
            }
            let nearness = 1.0 - (nearest / MAP_FAR).min(1.0);
            bytes[row * across + column] = (nearness * 255.0).round() as u8;
            near |= nearest < MAP_FAR;
        }
    }
    near.then_some(bytes)
}

/// One place along a steep shore where a storm throws spray up, as the shader is given it: where it is in
/// world metres, the way into the land from it as an angle (radians from east, anticlockwise) and how deep the
/// water is at the face's foot.
pub type SpraySite = [f32; 4];

/// The least depth within a few metres off a shore's line for it to be a face the waves slam into, in metres: a
/// beach of 1 in 50 has a few centimetres there.
const SPRAY_FOOT_FROM: f32 = 0.4;
/// How near a step of a steep shore the line must be for spray, as `near_map` holds it: within about 4 m. A
/// deep river bank or a channel's edge without a step is no wall.
const SPRAY_NEAR_FROM: u8 = 200;
/// One site to a square of this many metres.
const SPRAY_APART: usize = 3;

/// The sites along the steep shores of a square field of `across` by `across` samples a metre apart (`depths`,
/// `sea`), those whose sample lies in `inner` rows and columns, so that neighbouring chunks do not both have a
/// site. `near` is the field's `near_map`, and `first` the world place of the field's first sample; rows go
/// south.
pub fn spray_sites(
    near: &[u8],
    depths: &[f32],
    sea: &[bool],
    outside: &[bool],
    across: usize,
    inner: std::ops::Range<usize>,
    first: (f64, f64),
) -> Vec<SpraySite> {
    let at = |column: isize, row: isize| {
        (column >= 0 && row >= 0 && (column as usize) < across && (row as usize) < across)
            .then(|| depths[row as usize * across + column as usize])
    };
    let mut sites = Vec::new();
    for square_row in inner.clone().step_by(SPRAY_APART) {
        for square_column in inner.clone().step_by(SPRAY_APART) {
            let square = (0..SPRAY_APART * SPRAY_APART)
                .map(|step| {
                    (
                        square_column + step % SPRAY_APART,
                        square_row + step / SPRAY_APART,
                    )
                })
                .filter(|(column, row)| inner.contains(column) && inner.contains(row));
            let found = square.into_iter().find_map(|(column, row)| {
                let here = row * across + column;
                let line = WATERLINE_DEPTH as f32;
                if !sea[here]
                    || outside[here]
                    || depths[here] <= line
                    || near[here] < SPRAY_NEAR_FROM
                {
                    return None;
                }
                let (column, row) = (column as isize, row as isize);
                // the way to a dry neighbour, and the water the other way
                [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .into_iter()
                    .find_map(|(east, south)| {
                        let dry = at(column + east, row + south)? <= line;
                        // past the rim of the map is no face
                        if outside[(row + south) as usize * across + (column + east) as usize] {
                            return None;
                        }
                        let toe = (1..=8)
                            .filter_map(|off| at(column - off * east, row - off * south))
                            .fold(0.0, f32::max);
                        (dry && toe >= SPRAY_FOOT_FROM).then_some((column, row, east, south, toe))
                    })
            });
            if let Some((column, row, east, south, toe)) = found {
                let (first_east, first_north) = first;
                sites.push([
                    (first_east + column as f64 + 0.5 * east as f64) as f32,
                    (first_north - row as f64 - 0.5 * south as f64) as f32,
                    f32::atan2(-south as f32, east as f32),
                    toe,
                ]);
            }
        }
    }
    sites
}

/// What happens to the waves at a shore.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The wave spills: a gentle beach, drawn by the sea's rows and not here.
    Spilling,
    /// It curls over and plunges onto the face.
    Plunging,
    /// It collapses at the foot of the face or surges up it without breaking.
    CollapsingOrSurging,
    /// It breaks against a wall.
    Impact,
    /// A wall throws it back and the water in front of it stands up and down.
    Standing,
}

/// What a sea does at one shore: which of the kinds, and the band of white water it leaves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Response {
    pub kind: Kind,
    /// The surf similarity number of the face on the deep-water height.
    pub surf_similarity: f64,
    /// How far the white water reaches out from the waterline over the water, and up the face from it, in
    /// metres along the ground.
    pub out: f64,
    pub up: f64,
    /// How much of the wave's energy is broken into white water there, from 0 to 1.
    pub strength: f64,
    /// How much of its height is thrown back, from 0 to 1.
    pub reflection: f64,
}

/// ξ0 = tan α / sqrt(H0 / L0), the surf similarity number of a face of slope `tangent` for a wave of
/// `height` metres in deep water and `period` seconds.
pub fn surf_similarity(tangent: f64, height: f64, period: f64) -> f64 {
    tangent / (height / waves::deep_wavelength(period)).max(1e-9).sqrt()
}

/// The breaker type of a surf similarity number (Battjes 1974).
pub fn breaker(surf_similarity: f64) -> Kind {
    if surf_similarity < PLUNGING_FROM {
        Kind::Spilling
    } else if surf_similarity < SURGING_FROM {
        Kind::Plunging
    } else {
        Kind::CollapsingOrSurging
    }
}

/// How high the waves of `height` metres at the toe run up a rock face of slope `tangent`, in metres over the
/// still water: the height two waves in a hundred reach (EurOtop 2018, 5.1 and 5.2).
pub fn run_up(height: f64, period: f64, tangent: f64) -> f64 {
    if height <= 0.0 {
        return 0.0;
    }
    let length = waves::deep_wavelength(period * SPECTRAL_PERIOD_SHARE);
    let similarity = tangent / (height / length).sqrt();
    let linear = RUN_UP_LINEAR * ROCK_ROUGHNESS * similarity;
    let most = ROCK_ROUGHNESS * (RUN_UP_MOST - RUN_UP_MOST_FALL / similarity.sqrt());
    height * linear.min(most).max(0.0)
}

/// How much of the time a wave of `height` metres stands in front of a wall with `toe_depth` metres of water
/// at its foot, rather than breaking against it, from 0 to 1: by h² / (H Lm-1,0) (EurOtop).
pub fn standing_share(toe_depth: f64, height: f64, period: f64) -> f64 {
    if height <= 0.0 {
        return 1.0;
    }
    let length = waves::deep_wavelength(period * SPECTRAL_PERIOD_SHARE);
    let number = toe_depth.max(0.0).powi(2) / (height * length);
    smoothstep(IMPACT_BELOW, STANDING_ABOVE, number)
}

/// How much of the height a slope of rock throws back (Seelig and Ahrens 1981).
pub fn rubble_reflection(surf_similarity: f64) -> f64 {
    let squared = surf_similarity * surf_similarity;
    RUBBLE_REFLECTION_A * squared / (RUBBLE_REFLECTION_B + squared)
}

fn smoothstep(low: f64, high: f64, value: f64) -> f64 {
    let t = ((value - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// What a sea does at a shore whose face rises at `tangent` from water `toe_depth` metres deep at its foot,
/// for a wave of `deep_height` metres in deep water (what of the sea gets to this face) and `period` seconds.
/// `splash` is how far, in wave heights, the water a wall throws up falls back over the sea (a number of the
/// eye, `water.look`'s `shore_splash`).
///
/// - The wave's height at the toe is the deep one shoaled to the toe's depth, and no more than the breaker
///   index of it: a wave too high for the toe broke on the bed before and arrives as a bore.
/// - On a slope it plunges or collapses by ξ0; its white water runs up the face as far as the run-up goes and
///   reaches out over the water to where it broke, `BREAKER_INDEX` of the depth, or as far as the backwash
///   carries it, which is taken as far as it ran up (a choice). What is not reflected is broken: the
///   strength is 1 − Kr², the energy that is not thrown back.
/// - Against a wall it breaks if the toe is shallow for it (h² / (H L) small, or broken before), and the
///   water it throws up falls back `splash` heights out; otherwise it stands, and all of it is thrown back.
/// - Between a slope of 2 in 1 and one of 4 in 1 the two are blended, the numbers and not the kind.
pub fn response(
    deep_height: f64,
    period: f64,
    tangent: f64,
    toe_depth: f64,
    splash: f64,
) -> Response {
    let toe_depth = toe_depth.max(0.0);
    let shoaled = deep_height * waves::shoaling_coefficient(toe_depth.max(0.01), period);
    let broken_before = shoaled > 0.0 && shoaled >= BREAKER_INDEX * toe_depth;
    let at_toe = shoaled.min(BREAKER_INDEX * toe_depth);
    let similarity = surf_similarity(tangent, deep_height, period);
    // a slope: the run-up up the face, the break out over the water
    let up = run_up(at_toe, period, tangent) / tangent;
    let breaks_out = at_toe / BREAKER_INDEX / tangent;
    let slope_reflection = rubble_reflection(similarity);
    let slope_strength = (1.0 - slope_reflection * slope_reflection)
        * smoothstep(PLUNGING_FROM - 0.1, PLUNGING_FROM + 0.1, similarity);
    let slope_out = breaks_out.max(up);
    // a wall: standing or breaking against it
    let standing = if broken_before {
        0.0
    } else {
        standing_share(toe_depth, at_toe, period)
    };
    let wall_out = splash * at_toe * (1.0 - standing);
    let wall_strength = 1.0 - standing;
    let wall_reflection = WALL_REFLECTION * standing;
    let wall = smoothstep(WALL_FROM, WALL_FULL, tangent);
    let kind = if wall >= 0.5 {
        if standing >= 0.5 {
            Kind::Standing
        } else {
            Kind::Impact
        }
    } else {
        breaker(similarity)
    };
    Response {
        kind,
        surf_similarity: similarity,
        out: slope_out + (wall_out - slope_out) * wall,
        up: up * (1.0 - wall),
        strength: slope_strength + (wall_strength - slope_strength) * wall,
        reflection: slope_reflection + (wall_reflection - slope_reflection) * wall,
    }
}

/// How many intervals the table of a face's exposure has, over the angle from the way the waves go.
pub const EXPOSURE_STEPS: usize = 16;

/// How much of the waves' energy reaches a face whose way into the land is `angle` radians from the way the
/// waves go, over what reaches one that faces them square: the sea's directions spread as cos^2s(θ / 2), s = 10
/// (`waves::DIRECTION_SPREAD_S`), and each brings its energy through the face as the cosine of its angle to the
/// face's normal, if it comes from the sea's side. A face square to the waves takes it all; the face along them
/// takes what of the spread comes at it; the lee face none (no diffraction round the rock is reckoned:
/// `water.look`'s `shore_lee` is the least the drawing gives it, by eye).
pub fn exposure(angle: f64) -> f64 {
    let flux = |face: f64| {
        let steps = 720;
        (0..steps)
            .map(|step| {
                let direction = -PI + (step as f64 + 0.5) * 2.0 * PI / steps as f64;
                let spread = (direction / 2.0)
                    .cos()
                    .powf(2.0 * waves::DIRECTION_SPREAD_S);
                spread * (direction - face).cos().max(0.0)
            })
            .sum::<f64>()
    };
    flux(angle) / flux(0.0)
}

/// The exposure at `EXPOSURE_STEPS + 1` angles from 0 to π.
pub fn exposure_table() -> Vec<f64> {
    (0..=EXPOSURE_STEPS)
        .map(|step| exposure(PI * step as f64 / EXPOSURE_STEPS as f64))
        .collect()
}

/// The constants of the steep shore, as WGSL, for the water's shader (`water_shader::constants`).
pub fn constants() -> String {
    let mut text = String::new();
    let float = crate::water_shader::float;
    let mut constant = |name: &str, value: f64| {
        let _ = writeln!(text, "const {name}: f32 = {};", float(value));
    };
    constant("SHORE_PLUNGING_FROM", PLUNGING_FROM);
    constant("SHORE_SURGING_FROM", SURGING_FROM);
    constant("SHORE_RUN_UP_LINEAR", RUN_UP_LINEAR);
    constant("SHORE_RUN_UP_MOST", RUN_UP_MOST);
    constant("SHORE_RUN_UP_MOST_FALL", RUN_UP_MOST_FALL);
    constant("SHORE_ROUGHNESS", ROCK_ROUGHNESS);
    constant("SHORE_SPECTRAL_SHARE", SPECTRAL_PERIOD_SHARE);
    constant("SHORE_IMPACT_BELOW", IMPACT_BELOW);
    constant("SHORE_STANDING_ABOVE", STANDING_ABOVE);
    constant("SHORE_RUBBLE_A", RUBBLE_REFLECTION_A);
    constant("SHORE_RUBBLE_B", RUBBLE_REFLECTION_B);
    constant("SHORE_WALL_REFLECTION", WALL_REFLECTION);
    constant("SHORE_STEEP_FROM", STEEP_FROM);
    constant("SHORE_STEEP_FULL", STEEP_FULL);
    constant("SHORE_WALL_FROM", WALL_FROM);
    constant("SHORE_WALL_FULL", WALL_FULL);
    constant("SHORE_WATERLINE", WATERLINE_DEPTH);
    constant("SHORE_FADE_FROM", FADE_FROM);
    constant("SHORE_REACH", REACH);
    constant("SHORE_MAP_NEAR", f64::from(MAP_NEAR));
    constant("SHORE_MAP_FAR", f64::from(MAP_FAR));
    let _ = writeln!(text, "const SHORE_LOOK: i32 = {LOOK_METRES};");
    let _ = writeln!(text, "const SHORE_EXPOSURE_STEPS: i32 = {EXPOSURE_STEPS};");
    let entries: Vec<String> = exposure_table().into_iter().map(float).collect();
    let _ = writeln!(
        text,
        "const SHORE_EXPOSURE: array<f32, {}> = array<f32, {}>({});",
        EXPOSURE_STEPS + 1,
        EXPOSURE_STEPS + 1,
        entries.join(", ")
    );
    text
}

/// What this sea does at the steep shores the map has, for a report (`--timings` of a picture): the figures
/// the README quotes. `deep_height` and `period` are the sea's.
pub fn report(deep_height: f64, period: f64, splash: f64) -> String {
    let shores = [
        ("a wall in 3 m of water", 10.0, 3.0),
        ("a wall in 1 m of water", 10.0, 1.0),
        ("a rock face of 1 in 1 to 2.5 m", 1.0, 2.5),
        ("a groyne's side of 1 in 2 to 2.5 m", 0.5, 2.5),
        (
            "the sea dike's face of 1 in 2.5, its toe in 0.19 m",
            0.4,
            0.19,
        ),
    ];
    let mut text = String::new();
    for (name, tangent, toe) in shores {
        let answer = response(deep_height, period, tangent, toe, splash);
        let _ = writeln!(
            text,
            "  {name}: {:?}, ξ0 {:.1}, white water {:.1} m out and {:.1} m up the face, {:.0} % broken, {:.0} % thrown back",
            answer.kind,
            answer.surf_similarity,
            answer.out,
            answer.up,
            100.0 * answer.strength,
            100.0 * answer.reflection
        );
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(value: f64, want: f64, within: f64) -> bool {
        (value - want).abs() <= within
    }

    #[test]
    fn the_surf_similarity_number_is_the_slope_over_the_root_of_the_steepness_in_deep_water() {
        // 1 in 3, a metre high, 8 s: L0 = 99.9 m, H0 / L0 = 0.0100, ξ0 = 0.333 / 0.100 = 3.33
        assert!(close(surf_similarity(1.0 / 3.0, 1.0, 8.0), 3.33, 0.01));
        // a beach of 1 in 50 under a 0.5 m, 4 s sea (L0 25 m): 0.02 / 0.141 = 0.14, spilling
        assert!(close(surf_similarity(0.02, 0.5, 4.0), 0.141, 0.002));
    }

    #[test]
    fn the_breaker_types_are_battjes_ranges() {
        assert_eq!(breaker(0.3), Kind::Spilling);
        assert_eq!(breaker(0.5), Kind::Plunging);
        assert_eq!(breaker(3.2), Kind::Plunging);
        assert_eq!(breaker(3.3), Kind::CollapsingOrSurging);
        assert_eq!(breaker(8.0), Kind::CollapsingOrSurging);
    }

    #[test]
    fn the_run_up_is_eurotops_line_and_its_most() {
        // 1 in 3, 2 m at the toe, Tp 6.6 s (Tm-1,0 6 s, L 56.2 m): ξ = 0.333 / sqrt(2 / 56.2) = 1.767.
        // On a smooth slope that is 1.65 ξ = 2.92 heights, over the most 4.0 − 1.5 / sqrt(ξ) = 2.87: 5.74 m.
        // Rock takes 0.55 of both: 3.16 m.
        let height = 2.0;
        let period = 6.6;
        let similarity = (1.0 / 3.0) / (height / waves::deep_wavelength(6.0)).sqrt();
        assert!(close(similarity, 1.767, 0.002));
        let smooth = height * (1.65 * similarity).min(4.0 - 1.5 / similarity.sqrt());
        assert!(close(smooth, 5.74, 0.01));
        assert!(close(
            run_up(height, period, 1.0 / 3.0),
            0.55 * smooth,
            1e-9
        ));
        // gentle: the line, 1.65 γf ξ (1 in 10: ξ 0.53, 1.65 x 0.55 x 0.53 x 2 = 0.96 m)
        let gentle = run_up(height, period, 0.1);
        assert!(close(gentle, 1.65 * 0.55 * 0.530 * 2.0, 0.01), "{gentle}");
        // and never more than γf x 4 heights, however steep
        assert!(run_up(height, period, 20.0) < 0.55 * 4.0 * height);
        assert_eq!(run_up(0.0, period, 1.0), 0.0);
    }

    #[test]
    fn a_wall_in_deep_water_throws_the_wave_back_and_one_in_shallow_water_is_hit() {
        // 1 m, 6 s (Tm-1,0 5.45 s, L 46.4 m): h² / (H L) is 0.23 at h = 3.27 m
        let length = waves::deep_wavelength(6.0 / 1.1);
        assert!(close(length, 46.4, 0.1));
        assert_eq!(standing_share(5.0, 1.0, 6.0), 1.0, "25 / 46.4 = 0.54");
        assert_eq!(standing_share(2.0, 1.0, 6.0), 0.0, "4 / 46.4 = 0.086");
        let at_line = standing_share((0.23_f64 * 46.4).sqrt(), 1.0, 6.0);
        assert!(at_line > 0.2 && at_line < 0.5, "{at_line}");
        // the response: in 5 m it stands, nothing breaks, all of it is thrown back
        let standing = response(1.0, 6.0, 10.0, 5.0, 1.0);
        assert_eq!(standing.kind, Kind::Standing);
        assert_eq!(standing.strength, 0.0);
        assert_eq!(standing.reflection, 1.0);
        assert_eq!(standing.out, 0.0);
        // in 1.5 m it breaks against the wall (a metre shoals to 1.06 m, under 0.78 x 1.5 = 1.17: not broken before)
        let hit = response(1.0, 6.0, 10.0, 1.5, 1.0);
        assert_eq!(hit.kind, Kind::Impact);
        assert_eq!(hit.strength, 1.0);
        assert!(hit.out > 1.0 && hit.out < 1.2, "{}", hit.out);
        // in 1 m it broke on the bed before the wall, and the bore hits it: 0.78 m high
        let bore = response(1.0, 6.0, 10.0, 1.0, 1.0);
        assert_eq!(bore.kind, Kind::Impact);
        assert!(close(bore.out, 0.78, 1e-9));
    }

    #[test]
    fn rock_reflects_as_seelig_and_ahrens_found_and_breaks_the_rest() {
        assert!(close(rubble_reflection(3.0), 0.6 * 9.0 / 15.6, 1e-9));
        assert!(rubble_reflection(0.3) < 0.01);
        assert!(rubble_reflection(100.0) > 0.59);
        // a rock face of 1 in 1 in a breeze's sea (0.4 m, 3 s): ξ0 = 1 / sqrt(0.4 / 14.05) = 5.9, collapsing
        // or surging; Kr = 0.6 x 35.2 / (6.6 + 35.2) = 0.505: half the height thrown back, and 1 - 0.505² =
        // three quarters of the energy broken
        let rock = response(0.4, 3.0, 1.0, 2.5, 1.0);
        assert_eq!(rock.kind, Kind::CollapsingOrSurging);
        assert!(close(rock.surf_similarity, 5.93, 0.02));
        assert!(close(rock.reflection, 0.505, 0.005), "{}", rock.reflection);
        assert!(close(rock.strength, 0.745, 0.005), "{}", rock.strength);
        // its white water is about a metre wide: it runs 0.7 m up the face and falls back as far
        assert!(rock.up > 0.6 && rock.up < 0.8, "{}", rock.up);
        assert_eq!(rock.out, rock.up);
        // the dike's face of 1 in 2.5 under a storm's 2 m, 8 s sea: ξ0 1.8, it plunges
        let dike = response(2.0, 8.0, 0.4, 3.0, 1.0);
        assert_eq!(dike.kind, Kind::Plunging);
    }

    #[test]
    fn the_white_water_grows_with_the_waves_and_is_none_in_a_calm() {
        let calm = response(0.0, 3.0, 1.0, 2.5, 1.0);
        assert_eq!(calm.out, 0.0);
        assert_eq!(calm.up, 0.0);
        let breeze = response(0.4, 3.5, 1.0, 2.5, 1.0);
        let storm = response(1.5, 8.0, 1.0, 2.5, 1.0);
        assert!(storm.out > 2.0 * breeze.out, "{} {}", storm.out, breeze.out);
        assert!(storm.up > 2.0 * breeze.up);
    }

    #[test]
    fn a_face_square_to_the_waves_takes_them_all_one_along_them_a_share_and_the_lee_none() {
        let table = exposure_table();
        assert_eq!(table.len(), EXPOSURE_STEPS + 1);
        assert!(close(table[0], 1.0, 1e-12));
        assert!(table.windows(2).all(|pair| pair[1] <= pair[0] + 1e-12));
        // along the waves: what of the spread of 25.6 degrees comes at the face, about a fifth
        let along = exposure(PI / 2.0);
        assert!(along > 0.1 && along < 0.25, "{along}");
        // the lee: what of the spread comes from behind the face, the tail of cos^2s past 90 degrees
        assert!(table[EXPOSURE_STEPS] < 1e-3, "{}", table[EXPOSURE_STEPS]);
        // 45 degrees: about the cosine
        assert!(close(exposure(PI / 4.0), (PI / 4.0).cos(), 0.05));
    }

    /// A field of `across` squared: the sea `deep` deep west of `column` and `shore(column)` east of it.
    fn field(across: usize, depth: impl Fn(usize) -> f32) -> (Vec<f32>, Vec<bool>) {
        let depths: Vec<f32> = (0..across * across)
            .map(|index| depth(index % across))
            .collect();
        let sea = depths.iter().map(|depth| *depth > 0.0).collect();
        (depths, sea)
    }

    fn inside(across: usize) -> Vec<bool> {
        vec![false; across * across]
    }

    fn distance(bytes: &[u8], index: usize) -> f32 {
        (1.0 - f32::from(bytes[index]) / 255.0) * MAP_FAR
    }

    #[test]
    fn a_wall_is_near_its_own_samples_and_as_far_as_they_are_from_the_rest() {
        // 4 m of sea up to column 40, then dry ground: the wall's step is between 40 and 41
        let across = 97;
        let (depths, sea) = field(across, |column| if column <= 40 { 4.0 } else { 0.0 });
        let map =
            near_map(&depths, &sea, &inside(across), across).expect("a wall is a steep shore");
        let row = 50 * across;
        assert_eq!(map[row + 40], 255);
        assert_eq!(map[row + 41], 255);
        for column in [30, 35, 25, 50] {
            let want = (column as f32 - 40.0)
                .abs()
                .min((column as f32 - 41.0).abs());
            assert!(
                (distance(&map, row + column) - want).abs() < 0.1,
                "{column}: {}",
                distance(&map, row + column)
            );
        }
        // far beyond the map's reach: nothing
        assert_eq!(map[row + 5], 0);
        const { assert!(MAP_NEAR < MAP_FAR) };
    }

    #[test]
    fn no_beach_of_sand_and_no_deep_step_is_a_steep_shore() {
        let across = 97;
        // the generator's beach, 1 in 50, and a bar's flank of 1 in 10
        let (depths, sea) = field(across, |column| 2.0 - column as f32 / 50.0);
        assert!(near_map(&depths, &sea, &inside(across), across).is_none());
        let (depths, sea) = field(across, |column| 1.0 + (column as f32 / 10.0).min(3.0));
        assert!(near_map(&depths, &sea, &inside(across), across).is_none());
        // a channel's wall from 4 to 8 m: no shore at any tide
        let (depths, sea) = field(across, |column| if column < 40 { 8.0 } else { 4.0 });
        assert!(near_map(&depths, &sea, &inside(across), across).is_none());
        // a river's bank is not the sea's
        let depths = vec![1.5; across * across];
        let mut fresh = depths.clone();
        fresh[across * 40 + 40] = 0.0;
        assert!(near_map(
            &fresh,
            &vec![false; across * across],
            &inside(across),
            across
        )
        .is_none());
    }

    #[test]
    fn the_end_of_the_sea_carried_past_the_maps_rim_is_no_shore() {
        let across = 97;
        let (depths, sea) = field(across, |column| if column <= 60 { 4.0 } else { 0.0 });
        let outside: Vec<bool> = (0..across * across)
            .map(|index| index % across > 50)
            .collect();
        assert!(near_map(&depths, &sea, &outside, across).is_none());
    }

    #[test]
    fn a_groynes_ridge_and_a_face_of_1_in_4_are_steep_shores() {
        let across = 97;
        // a crest 0.05 under high water, 4 m wide, sides of 1 in 2 on a bed 0.6 deep
        let groyne = |column: usize| {
            let out = ((column as f32 - 48.0).abs() - 2.0).max(0.0);
            (0.05 + out / 2.0).min(0.6)
        };
        let (depths, sea) = field(across, groyne);
        assert!(near_map(&depths, &sea, &inside(across), across).is_some());
        // 1 in 4: a step of 0.25 a sample
        let (depths, sea) = field(across, |column| (column as f32 * 0.25).min(4.0));
        assert!(near_map(&depths, &sea, &inside(across), across).is_some());
    }

    #[test]
    fn the_report_names_every_shore() {
        let text = report(0.4, 3.0, 1.0);
        assert_eq!(text.lines().count(), 5);
        assert!(text.contains("Standing") || text.contains("Impact"));
    }

    #[test]
    fn spray_is_thrown_at_a_wall_and_not_off_a_beach() {
        let across = 12;
        // water to the east of column 6, land to the west
        let field = |depth_at: fn(usize) -> f32| -> (Vec<f32>, Vec<bool>) {
            let depths: Vec<f32> = (0..across * across).map(|i| depth_at(i % across)).collect();
            let sea = depths.iter().map(|depth| *depth > 0.0).collect();
            (depths, sea)
        };
        let (depths, sea) = field(|column| if column > 5 { 2.0 } else { 0.0 });
        let outside = vec![false; across * across];
        let near = vec![255; across * across];
        let sites = spray_sites(&near, &depths, &sea, &outside, across, 0..12, (100.0, 50.0));
        assert_eq!(sites.len(), 4);
        for [east, _, landward, toe] in sites {
            assert_eq!(east, 105.5);
            assert!((landward.abs() - std::f32::consts::PI).abs() < 1e-5);
            assert_eq!(toe, 2.0);
        }
        let (depths, sea) = field(|column| column.saturating_sub(5) as f32 * 0.02);
        assert!(spray_sites(&near, &depths, &sea, &outside, across, 0..12, (0.0, 0.0)).is_empty());
        let (depths, sea) = field(|column| if column > 5 { 2.0 } else { 0.0 });
        let far = vec![0; across * across];
        assert!(spray_sites(&far, &depths, &sea, &outside, across, 0..12, (0.0, 0.0)).is_empty());
    }
}
