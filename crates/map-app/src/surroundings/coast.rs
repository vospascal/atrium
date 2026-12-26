//! The coast going on past the map, as a strip of its own along the shore: a beach and dunes, or a cliff with its
//! foreland. The grid's cells are far too wide for a beach.

use super::country::Country;
use super::ground::{HEM, UNDER_THE_COAST};
use super::land::{tone, Land};
use super::mesh::{facing, Corner, Mesh};

/// How far the strip goes on past the map, in metres: past it a cliff of 80 m is under 10 pixels.
pub const COAST_ENDS: f64 = 13_000.0;

/// How long its first pieces are in metres, and how much longer they get with the distance.
const FIRST_PIECE: f64 = 12.0;
const PIECES_LENGTHEN: f64 = 0.03;

/// How far back from where the coast leaves the map the strip is begun, in metres: the coast may leave it aslant, and
/// its inner lines then come out from under the map before its shore does.
const BEGUN_BEFORE: f64 = 320.0;

/// How far the strip lies over the edge of the ground round the map, so no gap shows between the two, in metres.
const OVER_THE_EDGE: f64 = 1.0;

/// A corner this near to where the strip is cut off is on the cut, in metres.
const CUT_WITHIN: f64 = 0.1;

const BEACH: [f64; 3] = [0.87, 0.78, 0.58];
const MARRAM: [f64; 3] = [0.66, 0.65, 0.43];
/// The faces, as the map's own from some hundreds of metres.
const CHALK_FACE: [f64; 3] = [0.84, 0.82, 0.76];
const SLATE_FACE: [f64; 3] = [0.53, 0.50, 0.46];

/// How far inland the strip has its lines, from the shore on.
fn lines(country: Country) -> &'static [f64] {
    match country {
        Country::Low => &[
            0.0, 12.0, 25.0, 34.0, 42.0, 48.0, 65.0, 90.0, 125.0, 165.0, 210.0, 255.0,
        ],
        Country::Chalk => &[
            0.0, 3.3, 8.0, 15.0, 24.0, 40.0, 70.0, 105.0, 140.0, 175.0, 205.0, 230.0, 255.0,
        ],
        // the slope over the wall ends where the plateau begins, 40 to 80 m inland: a tile's width between two lines
        // there cut up to 9 m off the cliff's top
        Country::Slate => &[
            0.0, 3.3, 8.0, 15.0, 24.0, 34.0, 44.0, 52.0, 60.0, 68.0, 78.0, 90.0, 110.0, 140.0,
            175.0, 205.0, 230.0, 255.0,
        ],
    }
}

pub fn strips(mesh: &mut Mesh, land: &Land) {
    for coast in 0..land.shores.coasts.len() {
        for end in 0..2 {
            strip(mesh, land, coast, end);
        }
    }
}

fn strip(mesh: &mut Mesh, land: &Land, coast: usize, end: usize) {
    let lines = lines(land.country);
    let mut past = -BEGUN_BEFORE;
    let mut before: Option<Vec<Placed>> = None;
    while past < COAST_ENDS {
        let row: Vec<Placed> = lines
            .iter()
            .map(|inland| placed(land, coast, end, past, *inland))
            .collect();
        if let Some(before) = &before {
            for at in 0..lines.len() - 1 {
                let round = [before[at], row[at], row[at + 1], before[at + 1]];
                piece(mesh, land, round, [lines[at], lines[at + 1]]);
            }
            let (one, two) = (before[lines.len() - 1], row[lines.len() - 1]);
            if one.there >= 0.0 && two.there >= 0.0 {
                let hung = |corner: Placed| Placed {
                    height: corner.height - HEM,
                    ..corner
                };
                let line = lines[lines.len() - 1];
                piece(
                    mesh,
                    land,
                    [one, two, hung(two), hung(one)],
                    [line, line + HEM],
                );
            }
        }
        before = Some(row);
        past += FIRST_PIECE.max(PIECES_LENGTHEN * past);
    }
}

#[derive(Debug, Clone, Copy)]
struct Placed {
    point: (f64, f64),
    height: f64,
    facing: [f64; 2],
    /// How far the point is, in metres, from where the strip is cut off: at the map's edge, and in another coast's
    /// sea; less than 0 past it.
    there: f64,
}

fn placed(land: &Land, coast: usize, end: usize, past: f64, inland: f64) -> Placed {
    on(land, land.shores.point(coast, end, past, inland), inland)
}

/// What the strip has at a point of its line `inland` metres in from the shore.
fn on(land: &Land, point: (f64, f64), inland: f64) -> Placed {
    let by = land.shores.by(point);
    let height = land.height(point);
    let step = 3.0;
    let slope =
        |east: f64, north: f64| (land.height((point.0 + east, point.1 + north)) - height) / step;
    Placed {
        point,
        height,
        facing: facing([slope(step, 0.0), slope(0.0, step)]),
        there: (land.outline.out(point) + OVER_THE_EDGE).min(by.inland - inland + 40.0),
    }
}

/// The part of a piece that is there, as the points round it.
fn cut(land: &Land, round: [Placed; 4], [from, to]: [f64; 2]) -> Vec<Placed> {
    let line = [from, from, to, to];
    let mut left = Vec::with_capacity(6);
    for at in 0..4 {
        let next = (at + 1) % 4;
        let (one, two) = (round[at], round[next]);
        if one.there >= 0.0 {
            left.push(one);
        }
        if (one.there >= 0.0) != (two.there >= 0.0) {
            let between = |share: f64| {
                let point = (
                    one.point.0 + (two.point.0 - one.point.0) * share,
                    one.point.1 + (two.point.1 - one.point.1) * share,
                );
                on(land, point, line[at] + (line[next] - line[at]) * share)
            };
            let (mut inside, mut outside) = if one.there >= 0.0 {
                (0.0, 1.0)
            } else {
                (1.0, 0.0)
            };
            for _ in 0..12 {
                let middle = (inside + outside) / 2.0;
                if between(middle).there >= 0.0 {
                    inside = middle;
                } else {
                    outside = middle;
                }
            }
            left.push(between(inside));
        }
    }
    left
}

fn piece(mesh: &mut Mesh, land: &Land, round: [Placed; 4], [from, to]: [f64; 2]) {
    let heart = round.iter().fold((0.0, 0.0), |sum, corner| {
        (sum.0 + corner.point.0 / 4.0, sum.1 + corner.point.1 / 4.0)
    });
    let own = super::noise::chance(
        land.seed,
        (heart.0 / 180.0) as i64,
        (heart.1 / 180.0) as i64,
        42,
    );
    let turf = tone(land.field(land.outline.angle_of(heart), land.outline.out(heart), own));
    let inland = (from + to) / 2.0;
    // rock where it rises steeper than turf holds, inland from the shore
    let rise = (round[2].height + round[3].height - round[0].height - round[1].height) / 2.0;
    let steep = rise / (to - from);
    let ground = match land.country {
        Country::Low if inland < 38.0 => BEACH,
        Country::Low if inland < UNDER_THE_COAST => {
            // the marram stands in drifts on bare sand
            let bare = 0.5 + 0.5 * super::noise::waves(land.seed, heart, 70.0, 41);
            std::array::from_fn(|at| MARRAM[at] + (BEACH[at] - MARRAM[at]) * bare * 0.7)
        }
        Country::Chalk if steep > 1.4 => CHALK_FACE,
        Country::Slate if steep > 1.4 => SLATE_FACE,
        _ => turf,
    };
    let mottled = ![BEACH, CHALK_FACE, SLATE_FACE].contains(&ground);
    let corner = |corner: &Placed| Corner {
        place: [
            corner.point.0,
            corner.point.1,
            corner.height - land.curved_away(corner.point),
        ],
        tone: ground,
        facing: corner.facing,
        mottled,
    };
    let left = cut(land, round, [from, to]);
    for at in 1..left.len().saturating_sub(1) {
        mesh.triangle([&left[0], &left[at], &left[at + 1]].map(corner));
    }
    // where it is cut off it hangs down over what it meets, which has its corners elsewhere
    if round.iter().any(|corner| corner.there < 0.0) {
        for (at, one) in left.iter().enumerate() {
            let two = &left[(at + 1) % left.len()];
            if one.there.max(two.there) < CUT_WITHIN {
                let hung = |corner_of: &Placed| {
                    let mut hung = corner(corner_of);
                    hung.place[2] -= HEM;
                    hung
                };
                mesh.quad([corner(one), corner(two), hung(two), hung(one)]);
            }
        }
    }
}
