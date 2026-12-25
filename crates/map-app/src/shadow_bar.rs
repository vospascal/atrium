//! A bar: what casts the shadow of anything straight and thin, a rail of a fence, a post, the boards of a bridge, a
//! bird's wing. The trees' shadow pass asks it from the same lists as a crown (`sun_grid.rs`).
//!
//! Seen from the sun a bar is a flat shape with six sides at most, two and two alike: what three strips across the
//! sun's way have in common, one along each of the bar's three ways. How much of the sun's disc a strip covers is
//! worked out from both its sides, so a rail thinner than the soft edge of its shadow gives a part of the shade and not
//! the whole of it, less the further off it falls, and the shadow of a fence never closes to a wall.
//!
//! Pure: `bar_shadow` in `passes.wgsl` reads what is worked out here.

use bytemuck::{Pod, Zeroable};

use crate::sun;

/// How soft the edge of a bar's shadow is where it is looked for the furthest, in the half widths of its thinner side.
/// A strip covers `1.5 / 8` of the sun there; the shadow is let go over the further half of the way.
const WASHED_OUT: f32 = 8.0;

/// A second way this many times as long as the third makes a board of a bar: its face is a plane, not a line.
const BOARD: f32 = 4.0;

/// What the soft edge of a shadow widens by a metre from what casts it (`SUN_SPREAD` in `passes.wgsl`).
pub fn sun_spread() -> f32 {
    sun::ANGULAR_RADIUS_DEGREES.to_radians().tan() as f32
}

/// A bar in the world.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bar {
    pub middle: [f32; 3],
    /// From its middle to its sides, the longest way first and the thinnest last. They need not be square to one
    /// another: a rail that follows a slope has upright ends.
    pub half: [[f32; 3]; 3],
    /// How much of its shadow is drawn, 0 to 1.
    pub strength: f32,
    /// How far behind it, in metres, its shadow begins: what is nearer is itself, which has tones of its own.
    pub clear: f32,
}

/// The ways of the sun's light: towards it, and the two across it.
#[derive(Debug, Clone, Copy)]
pub struct Ways {
    pub towards: [f32; 3],
    pub level: f32,
    pub aside: [f32; 2],
    pub upwards: [f32; 3],
}

impl Ways {
    pub fn of(towards: [f32; 3]) -> Ways {
        let level = towards[0].hypot(towards[1]);
        let away = if level > 1.0e-4 {
            [-towards[0] / level, -towards[1] / level]
        } else {
            [1.0, 0.0]
        };
        Ways {
            towards,
            level,
            aside: [-away[1], away[0]],
            upwards: [away[0] * towards[2], away[1] * towards[2], level],
        }
    }

    /// A way of the world across the sun's: aside and upwards.
    pub fn across(&self, [east, north, up]: [f32; 3]) -> [f32; 2] {
        [
            east * self.aside[0] + north * self.aside[1],
            east * self.upwards[0] + north * self.upwards[1] + up * self.upwards[2],
        ]
    }

    /// And along it.
    pub fn along(&self, way: [f32; 3]) -> f32 {
        (0..3).map(|side| way[side] * self.towards[side]).sum()
    }
}

/// `Bar` of `passes.wgsl`: a bar as the sun sees it.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Seen {
    /// Its middle across the sun's way, and how far towards the sun it is.
    at: [f32; 2],
    towards: f32,
    strength: f32,
    /// How its face goes towards the sun a metre across it, how far that is at most, and from its middle to its back.
    slope: [f32; 2],
    most: f32,
    thick: f32,
    /// How far across from its middle its shadow is looked for, and how far behind it.
    extent: [f32; 2],
    reach: f32,
    clear: f32,
    /// Each strip: the way across it, and half its width.
    strips: [[f32; 4]; 3],
}

impl Bar {
    /// As the sun of `ways` sees it, its shadow looked for down to `lowest` metres; `half_a_pixel` is half a pixel's
    /// width where a shadow so long from the bar is furthest from the camera.
    pub fn seen(&self, ways: &Ways, lowest: f32, half_a_pixel: impl Fn(f32) -> f32) -> Seen {
        let across = self.half.map(|half| ways.across(half));
        let along = self.half.map(|half| ways.along(half));
        let strips = across.map(|[aside, upwards]| {
            let long = aside.hypot(upwards);
            if long < 1.0e-5 {
                // it points at the sun: the other two have all of the outline
                return [0.0, 0.0, 1.0e6, 0.0];
            }
            let over = [-upwards / long, aside / long];
            let wide: f32 = across
                .iter()
                .map(|way| (way[0] * over[0] + way[1] * over[1]).abs())
                .sum();
            [over[0], over[1], wide, 0.0]
        });
        let (slope, most, thick) = face(&self.half, &across, &along);
        let thin = strips
            .iter()
            .fold(f32::INFINITY, |least, strip| least.min(strip[2]));
        let rise: f32 = self.half.iter().map(|half| half[2].abs()).sum();
        let reach = WASHED_OUT * thin / sun_spread();
        let slant = (self.middle[2] + rise - lowest) / ways.towards[2].max(1.0e-3);
        let far = slant.min(reach);
        let soft = (far * sun_spread()).max(half_a_pixel(far).min(WASHED_OUT * thin));
        let extent =
            [0, 1].map(|side| across.iter().map(|way| way[side].abs()).sum::<f32>() + soft);
        Seen {
            at: ways.across(self.middle),
            towards: ways.along(self.middle),
            strength: self.strength,
            slope,
            most,
            thick,
            extent,
            reach,
            clear: self.clear,
            strips,
        }
    }
}

/// The face of a bar of three `half` ways, given `across` the sun's way and `along` it: how it goes towards the sun a
/// metre across, how far that is at most, and how far its back lies behind it.
fn face(half: &[[f32; 3]; 3], across: &[[f32; 2]; 3], along: &[f32; 3]) -> ([f32; 2], f32, f32) {
    let length = |way: &[f32; 3]| way.iter().map(|part| part * part).sum::<f32>().sqrt();
    let [first, second, _] = across;
    // how far a way leads off the face, along the light
    let off = |slope: [f32; 2], way: usize| {
        (along[way] - slope[0] * across[way][0] - slope[1] * across[way][1]).abs()
    };
    let turn = first[0] * second[1] - first[1] * second[0];
    let of_both = first[0].hypot(first[1]) * second[0].hypot(second[1]);
    // (a board seen on its edge has no face to speak of)
    if length(&half[1]) > BOARD * length(&half[2]) && turn.abs() > 1.0e-3 * of_both {
        let slope = [
            (along[0] * second[1] - along[1] * first[1]) / turn,
            (along[1] * first[0] - along[0] * second[0]) / turn,
        ];
        return (slope, along[0].abs() + along[1].abs(), off(slope, 2));
    }
    let square = (first[0] * first[0] + first[1] * first[1]).max(1.0e-10);
    let slope = first.map(|part| part * along[0] / square);
    (slope, along[0].abs(), off(slope, 1) + off(slope, 2))
}

impl Seen {
    /// Where its shadow is across the sun's way: the least corner and the greatest.
    pub fn rectangle(&self) -> [[f32; 2]; 2] {
        [
            [self.at[0] - self.extent[0], self.at[1] - self.extent[1]],
            [self.at[0] + self.extent[0], self.at[1] + self.extent[1]],
        ]
    }

    /// Whether a point `across` the sun's way is in its outline.
    #[cfg(test)]
    pub fn outlines(&self, across: [f32; 2]) -> bool {
        let from = [across[0] - self.at[0], across[1] - self.at[1]];
        self.strips
            .iter()
            .all(|strip| (from[0] * strip[0] + from[1] * strip[1]).abs() <= strip[2])
    }

    /// How much of the shadow a point is in: `across` the sun's way and `towards` it, where a pixel is `pixel` metres.
    /// `bar_shadow` of `passes.wgsl`, for the tests.
    #[cfg(test)]
    pub fn shadow(&self, across: [f32; 2], towards: f32, pixel: f32) -> f32 {
        let step = |from: f32, to: f32, at: f32| {
            let share = ((at - from) / (to - from)).clamp(0.0, 1.0);
            share * share * (3.0 - 2.0 * share)
        };
        let from = [across[0] - self.at[0], across[1] - self.at[1]];
        let face = (from[0] * self.slope[0] + from[1] * self.slope[1]).clamp(-self.most, self.most);
        let behind = self.towards + face - towards;
        if (0..2).any(|side| from[side].abs() > self.extent[side])
            || behind <= self.thick + self.clear
            || behind >= self.reach
        {
            return 0.0;
        }
        let soft = (behind * sun_spread()).max(0.5 * pixel);
        let covered = self.strips.iter().fold(1.0_f32, |least, strip| {
            let off = from[0] * strip[0] + from[1] * strip[1];
            least.min(step(-soft, soft, off + strip[2]) - step(-soft, soft, off - strip[2]))
        });
        covered
            * self.strength
            * step(self.clear, 2.0 * self.clear, behind - self.thick)
            * (1.0 - step(0.5 * self.reach, self.reach, behind))
    }
}

/// Where the shader must have each of its words.
/// How many square metres across the sun's way triangles take and bars do not, or the other way round, and how
/// many the triangles take, counted in cells `cell` metres wide.
#[cfg(test)]
pub fn outlines_apart(corners: &[[f32; 2]], bars: &[Seen], cell: f32) -> (f32, f32) {
    let edge = |side: usize, most: fn(f32, f32) -> f32| {
        let all = corners.iter().map(|corner| corner[side]);
        all.reduce(most).expect("there are triangles")
    };
    let least = [0, 1].map(|side| edge(side, f32::min) - 0.05);
    let cells = [0, 1].map(|side| ((edge(side, f32::max) + 0.05 - least[side]) / cell) as u32);
    let (mut differ, mut taken) = (0, 0);
    for step in 0..cells[0] * cells[1] {
        let steps = [step % cells[0], step / cells[0]];
        let at = [0, 1].map(|side| least[side] + steps[side] as f32 * cell);
        let modelled = corners.chunks(3).any(|triangle| {
            let side = |from: [f32; 2], to: [f32; 2]| {
                (to[0] - from[0]) * (at[1] - from[1]) - (to[1] - from[1]) * (at[0] - from[0])
            };
            let sides = [
                side(triangle[0], triangle[1]),
                side(triangle[1], triangle[2]),
                side(triangle[2], triangle[0]),
            ];
            sides.iter().all(|side| *side >= 0.0) || sides.iter().all(|side| *side <= 0.0)
        });
        let barred = bars.iter().any(|bar| bar.outlines(at));
        differ += i32::from(modelled != barred);
        taken += i32::from(modelled);
    }
    (differ as f32 * cell * cell, taken as f32 * cell * cell)
}

#[cfg(test)]
pub fn laid_out() -> Vec<(String, usize)> {
    crate::shaders::laid_out_in_rust!(
        Seen: at, towards, strength, slope, most, thick, extent, reach, clear, strips
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sun_at(degrees: f32) -> Ways {
        let (up, level) = degrees.to_radians().sin_cos();
        Ways::of([-0.8 * level, 0.6 * level, up])
    }

    fn rail(along: [f32; 3]) -> Bar {
        Bar {
            middle: [100.0, -40.0, 0.9],
            half: [along, [0.0, 0.0, 0.0575], [0.0, 0.026, 0.0]],
            strength: 1.0,
            clear: 0.02,
        }
    }

    /// The shadow of `bar` at a point of the world.
    fn at(bar: &Bar, ways: &Ways, point: [f32; 3]) -> f32 {
        bar.seen(ways, -3.0, |_| 0.001)
            .shadow(ways.across(point), ways.along(point), 0.002)
    }

    /// The point on the ground that `over` is over in the light of `ways`.
    fn below(over: [f32; 3], ways: &Ways) -> [f32; 3] {
        let along = over[2] / ways.towards[2];
        [0, 1, 2].map(|side| over[side] - along * ways.towards[side])
    }

    #[test]
    fn a_rail_s_shadow_lies_where_the_sun_puts_it_and_is_as_long_as_the_rail() {
        for degrees in [8.0, 25.0, 59.0] {
            let ways = sun_at(degrees);
            let bar = rail([1.2, 0.0, 0.1]);
            for (share, seen) in [(-1.3, 0.0), (-0.8, 1.0), (0.0, 1.0), (0.8, 1.0), (1.3, 0.0)] {
                let over = [0, 1, 2].map(|side| bar.middle[side] + share * bar.half[0][side]);
                let found = at(&bar, &ways, below(over, &ways));
                assert!(
                    (found - seen).abs() < 0.12,
                    "{degrees} degrees, {share} along the rail: {found}"
                );
            }
        }
    }

    /// The fault a fence must not have: a shadow thinner than its soft edge drawn as if it covered the sun.
    #[test]
    fn a_shadow_softer_than_its_rail_is_wide_is_fainter_for_it_and_keeps_its_shade_in_all() {
        let ways = sun_at(59.0);
        let shade = |height: f32| {
            let mut bar = rail([1.2, 0.0, 0.0]);
            bar.middle[2] = height;
            let under = below(bar.middle, &ways);
            // across the shadow, in centimetres
            let across: Vec<f32> = (-150..=150)
                .map(|step| at(&bar, &ways, [under[0], under[1] + 0.01 * step as f32, 0.0]))
                .collect();
            let most = across.iter().fold(0.0_f32, |most, one| most.max(*one));
            (most, 0.01 * across.iter().sum::<f32>())
        };
        let (near, near_all) = shade(1.0);
        let (far, far_all) = shade(16.0);
        assert!(near > 0.95, "a metre up: {near}");
        assert!((0.3..0.9).contains(&far), "16 metres up: {far}");
        assert!(
            (near_all - far_all).abs() < 0.15 * near_all,
            "{near_all} then {far_all}"
        );
        // and between the two rails of a fence the sun comes through
        let mut low = rail([1.2, 0.0, 0.0]);
        low.middle[2] = 0.45;
        let over = below([100.0, -40.0, 0.675], &ways);
        assert_eq!(
            at(&low, &ways, over).max(at(&rail([1.2, 0.0, 0.0]), &ways, over)),
            0.0
        );
    }

    #[test]
    fn neither_side_of_a_board_is_in_its_own_shadow_and_the_ground_under_it_is() {
        for degrees in [12.0, 35.0, 59.0] {
            let ways = sun_at(degrees);
            let deck = Bar {
                middle: [10.0, 20.0, 0.6],
                half: [[0.6, 0.0, 0.05], [0.0, 0.6, 0.0], [0.0, 0.0, 0.03]],
                strength: 1.0,
                clear: 0.02,
            };
            for (first, second) in [(-0.9, 0.7), (0.0, 0.0), (0.8, -0.8), (0.9, 0.9)] {
                let on = |third: f32| {
                    [0, 1, 2].map(|side| {
                        deck.middle[side]
                            + first * deck.half[0][side]
                            + second * deck.half[1][side]
                            + third * deck.half[2][side]
                    })
                };
                for face in [-1.0, 1.0] {
                    assert_eq!(
                        at(&deck, &ways, on(face)),
                        0.0,
                        "{degrees}: {first}, {second}"
                    );
                }
                assert!(at(&deck, &ways, below(on(-1.0), &ways)) > 0.4);
            }
        }
    }

    /// However low the sun and however high the bar stands over the paper, it is listed in few cells.
    #[test]
    fn a_bar_is_looked_for_no_wider_than_its_shadow_is_seen() {
        for degrees in 3..=90 {
            for height in [1.0, 45.0] {
                let mut bar = rail([1.2, 0.0, 0.1]);
                bar.middle[2] = height;
                let seen = bar.seen(&sun_at(degrees as f32), -3.0, |_| 5.0);
                let spare = WASHED_OUT * 0.09 + 1.35;
                assert!(
                    seen.extent.iter().all(|extent| *extent < spare),
                    "{degrees} degrees, {height} m: {:?}",
                    seen.extent
                );
            }
        }
    }
}
