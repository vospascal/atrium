//! What casts a part's shadow by the sun: its members as bars (`shadow_bar.rs`), in the part's own axes, at the sizes
//! `scripts/timber-props.py` makes them. The test holds them against the models' outlines from several sides.
//!
//! A wire bay casts nothing: its strands are drawn 3 cm thick to be seen at all, and a real one of 3 mm takes a third of
//! the sun from a line of grass one centimetre wide.

use super::{Instance, Part};
use crate::shadow_bar::Bar;

/// How far behind a piece of timber its shadow begins, in metres.
const CLEAR: f32 = 0.02;

/// A member of a part: its middle, and from there to its sides.
struct Member {
    middle: [f32; 3],
    half: [[f32; 3]; 3],
}

/// From `from` to `to`, and from its middle line `one` and `other` to its sides.
fn member(from: [f32; 3], to: [f32; 3], one: [f32; 3], other: [f32; 3]) -> Member {
    Member {
        middle: [0, 1, 2].map(|axis| 0.5 * (from[axis] + to[axis])),
        half: [
            [0, 1, 2].map(|axis| 0.5 * (to[axis] - from[axis])),
            one,
            other,
        ],
    }
}

/// Along x from `from` to `to`, `side` out and `up` high, `half` as thick each way.
fn rail([from, to]: [f32; 2], side: f32, up: f32, [half_side, half_up]: [f32; 2]) -> Member {
    member(
        [from, side, up],
        [to, side, up],
        [0.0, 0.0, half_up],
        [0.0, half_side, 0.0],
    )
}

/// Upright at `at`, from one height to the other.
fn upright(at: [f32; 2], [low, high]: [f32; 2], half: [f32; 2]) -> Member {
    member(
        [at[0], at[1], low],
        [at[0], at[1], high],
        [half[0], 0.0, 0.0],
        [0.0, half[1], 0.0],
    )
}

/// Across, along y.
fn tread(along: f32, [from, to]: [f32; 2], up: f32, [half_along, half_up]: [f32; 2]) -> Member {
    member(
        [along, from, up],
        [along, to, up],
        [half_along, 0.0, 0.0],
        [0.0, 0.0, half_up],
    )
}

fn gate(wide: f32) -> Vec<Member> {
    let mut members = vec![
        upright([0.0875, 0.0], [0.12, 1.135], [0.0525, 0.035]),
        upright([wide - 0.0875, 0.0], [0.12, 1.135], [0.0525, 0.035]),
    ];
    for (up, tall) in [
        (0.19, 0.054),
        (0.37, 0.054),
        (0.55, 0.054),
        (0.74, 0.054),
        (1.02, 0.06),
    ] {
        members.push(rail([0.075, wide - 0.075], 0.0, up, [0.021, tall]));
    }
    let (from, to) = ([0.105, -0.038, 0.17], [wide - 0.105, -0.038, 1.0]);
    let (along, up) = (to[0] - from[0], to[2] - from[2]);
    let long = along.hypot(up);
    members.push(member(
        from,
        to,
        [-0.055 * up / long, 0.0, 0.055 * along / long],
        [0.0, 0.018, 0.0],
    ));
    members
}

fn members(part: Part) -> Vec<Member> {
    match part {
        Part::Post => vec![upright([0.0; 2], [-0.2, 1.07], [0.075; 2])],
        // (a rail hangs through a little: its middle in the mean)
        Part::RailBay => [0.445, 0.895]
            .map(|up| rail([0.0, 1.0], 0.0, up, [0.026, 0.0575]))
            .into(),
        Part::WireBay => Vec::new(),
        Part::HandrailBay => vec![
            rail([0.0, 1.0], 0.0, 0.927, [0.0425, 0.0475]),
            rail([0.0, 1.0], 0.0, 0.516, [0.0225, 0.055]),
        ],
        Part::BridgePost => vec![upright([0.0; 2], [-1.6, 1.02], [0.07; 2])],
        Part::GateNarrow => gate(1.2),
        Part::GateWide => gate(3.2),
        Part::Stile => {
            let mut members: Vec<Member> = [0.45, 0.90]
                .map(|up| rail([0.0, 1.0], 0.0, up, [0.0275, 0.055]))
                .into();
            for (way, up, along) in [(-1.0, 0.30, 0.4575), (1.0, 0.57, 0.5575)] {
                members.push(tread(along, [way * 0.02, way * 0.59], up, [0.085, 0.035]));
                for leg in [-0.055, 0.055] {
                    members.push(upright(
                        [along + leg, way * 0.51],
                        [-0.2, up - 0.035],
                        [0.04; 2],
                    ));
                }
            }
            members
        }
        // the planks as one board: the sun through the two centimetres between them is a line a hand wide of half light
        Part::BridgeDeck => vec![
            member(
                [0.0, 0.0, -0.0275],
                [1.2, 0.0, -0.0275],
                [0.0, 0.6, 0.0],
                [0.0, 0.0, 0.0275],
            ),
            rail([0.0, 1.2], -0.565, -0.135, [0.035, 0.08]),
            rail([0.0, 1.2], 0.565, -0.135, [0.035, 0.08]),
        ],
        // its sill lies in the bank
        Part::BridgeEnd => vec![member(
            [0.14, -0.62, -0.0255],
            [0.14, 0.62, -0.0255],
            [0.16, 0.0, 0.0],
            [0.0, 0.0, 0.0295],
        )],
        // round: a square one as wide in the mean, without its tip
        Part::BridgePile => vec![upright([0.0; 2], [-1.65, 0.26], [0.098; 2])],
    }
}

/// The bars of `part` placed by `instance`, as `vertex_prop` in `props.wgsl` places its corners.
pub(super) fn of(part: Part, instance: &Instance) -> impl Iterator<Item = Bar> {
    let Instance {
        origin, along, up, ..
    } = *instance;
    let across = [
        up[1] * along[2] - up[2] * along[1],
        up[2] * along[0] - up[0] * along[2],
        up[0] * along[1] - up[1] * along[0],
    ];
    let wide = instance.side / across.iter().map(|part| part * part).sum::<f32>().sqrt();
    let placed = move |way: [f32; 3]| {
        [0, 1, 2]
            .map(|axis| along[axis] * way[0] + across[axis] * wide * way[1] + up[axis] * way[2])
    };
    members(part).into_iter().map(move |member| {
        let middle = placed(member.middle);
        let mut half = member.half.map(placed);
        let length = |way: &[f32; 3]| way.iter().map(|part| part * part).sum::<f32>();
        half.sort_by(|one, other| length(other).total_cmp(&length(one)));
        Bar {
            middle: [0, 1, 2].map(|axis| origin[axis] + middle[axis]),
            half,
            strength: 1.0,
            clear: CLEAR,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shadow_bar::Ways;

    /// How much of a square metre of the sun's light the part's model takes and its bars do not, or the other way
    /// round, and how much the model takes.
    fn off(part: Part, ways: &Ways) -> (f32, f32) {
        // a bay is a unit long and is stretched from post to post
        let long = match part {
            Part::RailBay | Part::WireBay | Part::HandrailBay => 2.4,
            _ => 1.0,
        };
        let instance = Instance {
            origin: [0.0; 3],
            side: 1.0,
            along: [long, 0.0, 0.0],
            tone: 1.0,
            up: [0.0, 0.0, 1.0],
        };
        let bars: Vec<_> = of(part, &instance)
            .map(|bar| bar.seen(ways, -100.0, |_| 0.0))
            .collect();
        // (the plates that hold a rail lie on the faces of its posts, which shade more than they do, and a bridge's
        // sill lies in the bank)
        let left_out = |triangle: &[super::super::part::PartVertex]| match part {
            Part::RailBay | Part::HandrailBay => triangle
                .iter()
                .all(|corner| corner.position[1].abs() > 0.06),
            Part::BridgeEnd => triangle.iter().any(|corner| corner.position[2] < -0.056),
            _ => false,
        };
        let corners: Vec<[f32; 2]> = part
            .vertices()
            .chunks(3)
            .filter(|triangle| !left_out(triangle))
            .flatten()
            .map(|vertex| {
                let [x, y, z] = vertex.position;
                ways.across([long * x, y, z])
            })
            .collect();
        crate::shadow_bar::outlines_apart(&corners, &bars, 0.015)
    }

    /// Each part's bars have its model's outline, whichever side the sun is on.
    #[test]
    fn a_part_s_shadow_is_its_own_shape_from_every_side() {
        for part in Part::ALL {
            if part == Part::WireBay {
                assert!(members(part).is_empty());
                continue;
            }
            for (degrees, turn) in [
                (8.0_f32, 80.0_f32),
                (30.0, 20.0),
                (30.0, 130.0),
                (59.0, 250.0),
            ] {
                let (up, level) = degrees.to_radians().sin_cos();
                let (sin, cos) = turn.to_radians().sin_cos();
                let (differ, taken) = off(part, &Ways::of([cos * level, sin * level, up]));
                // (a sag, a chamfer, a brace and a pile's tip are left out; a bridge's end has no face on the deck's side)
                let most = if part == Part::BridgeEnd { 0.35 } else { 0.22 };
                assert!(
                    differ < most * taken,
                    "{part:?} at {degrees}, {turn}: {differ} of {taken} square metres"
                );
            }
        }
    }
}
