//! What stands on the land past the map: woods, rows of trees and hedges, and a village with its church. Over a flat
//! horizon they are all there is to see: a wood of 17 m is 12 pixels high at 2 km in a window of 1700, and the field
//! before it less than one.

use atrium_tiles::TileKind;

use super::country::Country;
use super::ground::{Grid, UNDER_THE_COAST};
use super::land::Land;
use super::mesh::{Corner, Mesh};
use super::noise::chance;

/// How wide a tree's crown is, in metres, and the least it is drawn at as a share of its distance (over two pixels in
/// a window of 1700): further off a line of trees has fewer, wider bumps.
const CROWN: f64 = 9.0;
const CROWN_SEEN: f64 = 0.0035;

/// How far a wood's top stands up and down over its mean, as a share of its height.
const BROKEN: f64 = 0.16;

/// Past this far out nothing stands: at 9 km a wood is 2 pixels and lost in the haze of all but the clearest day.
const NOTHING_PAST: f64 = 9_000.0;

/// The lit top of a wood and the shade under its crowns, as the map's own from some hundreds of metres.
const LEAVES: [f64; 3] = [0.49, 0.55, 0.25];
const UNDER_LEAVES: [f64; 3] = [0.29, 0.33, 0.15];

const BRICK: [f64; 3] = [0.58, 0.43, 0.36];
const STONE: [f64; 3] = [0.60, 0.58, 0.53];
const TILES: [f64; 3] = [0.55, 0.36, 0.29];
const SLATES: [f64; 3] = [0.40, 0.43, 0.47];

/// The woods on the grid's cells: a canopy over each, and a wall of trees where a wood ends towards the map or to the
/// side.
pub fn woods(mesh: &mut Mesh, land: &Land, grid: &Grid) {
    let count = grid.sectors.len();
    for ring in 1..grid.rings.len() - 1 {
        if grid.rings[ring] > NOTHING_PAST {
            break;
        }
        for sector in 0..count {
            let Some(tall) = grid.trees(ring, sector) else {
                continue;
            };
            let place = |(ring, sector): (usize, usize)| {
                let point = grid.point(land, ring, sector);
                [
                    point.0,
                    point.1,
                    grid.height(ring, sector) - land.curved_away(point),
                ]
            };
            let own = grid.lots[grid.at(ring, sector)].map_or(0.0, |lot| lot.field.own);
            let round = grid.corners(ring, sector).map(place);
            // under the lowest dip between two of the walls' crowns, or the sky shows between the two
            let top = tall * ROUND[0] * (1.0 - BROKEN);
            mesh.quad(round.map(|[east, north, height]| Corner {
                place: [east, north, height + top],
                tone: shaded(LEAVES, own),
                facing: [0.0, 0.0],
                mottled: false,
            }));
            let next = (sector + 1) % count;
            let previous = (sector + count - 1) % count;
            let [near_left, far_left, far_right, near_right] = round;
            if grid.trees(ring - 1, sector).is_none() {
                wall(mesh, land, near_left, near_right, tall, own);
            }
            if grid.trees(ring, previous).is_none() {
                wall(mesh, land, near_left, far_left, tall, own);
            }
            if grid.trees(ring, next).is_none() {
                wall(mesh, land, far_right, near_right, tall, own);
            }
        }
    }
}

fn shaded(tone: [f64; 3], own: f64) -> [f64; 3] {
    tone.map(|part| part * (0.94 + 0.12 * own))
}

/// The top of a line of crowns as shares of each one's height, over a crown from one side of it to the other: seen
/// near, a crown is round; far off two points tell it from its neighbours.
const ROUND: [f64; 4] = [0.80, 0.955, 1.0, 0.945];
const POINTED: [f64; 2] = [0.90, 1.0];
/// Nearer the map than this a crown is round, in metres.
const ROUND_WITHIN: f64 = 2600.0;

/// A wall of trees from one point of the ground to another, `tall` metres high with a broken top, dark at its foot.
fn wall(mesh: &mut Mesh, land: &Land, from: [f64; 3], to: [f64; 3], tall: f64, own: f64) {
    let across = (to[0] - from[0], to[1] - from[1]);
    let length = across.0.hypot(across.1);
    let to_map = (
        land.outline.middle.0 - from[0],
        land.outline.middle.1 - from[1],
    );
    let away = to_map.0.hypot(to_map.1);
    // a low hedge's bushes are as wide as it is tall
    let crown = CROWN.min(1.6 * tall).max(CROWN_SEEN * away);
    // a row seen end on is one or two crowns wide: all of its own behind one another were a comb on the skyline
    let square_on = (across.0 * to_map.1 - across.1 * to_map.0).abs() / (length * away).max(1e-9);
    let crowns = (length * square_on.max(0.12) / crown)
        .round()
        .clamp(1.0, 64.0) as i64;
    let shape: &[f64] = if away < ROUND_WITHIN {
        &ROUND
    } else {
        &POINTED
    };
    let pieces = crowns * shape.len() as i64;
    // towards the map, and up as a crown's side is
    let square = (-across.1 / length.max(1e-9), across.0 / length.max(1e-9));
    let sign = if square.0 * to_map.0 + square.1 * to_map.1 < 0.0 {
        -1.0
    } else {
        1.0
    };
    let facing = [0.7 * square.0 * sign, 0.7 * square.1 * sign];
    let at = |piece: i64| {
        let share = piece as f64 / pieces as f64;
        let place: [f64; 3] =
            std::array::from_fn(|part| from[part] + (to[part] - from[part]) * share);
        let bump = chance(
            land.seed,
            from[0].round() as i64 + piece / shape.len() as i64,
            from[1].round() as i64,
            51,
        );
        let round = shape[(piece % shape.len() as i64) as usize];
        (place, tall * round * (1.0 + BROKEN * (2.0 * bump - 1.0)))
    };
    let mut before = at(0);
    for piece in 1..=pieces {
        let after = at(piece);
        let ((left, left_top), (right, right_top)) = (before, after);
        let corner = |place: [f64; 3], up: f64, tone: [f64; 3]| Corner {
            place: [place[0], place[1], place[2] + up],
            tone: shaded(tone, own),
            facing,
            mottled: false,
        };
        // the ground under a wall falls and rises between its ends
        let foot = -2.0;
        mesh.quad([
            corner(left, foot, UNDER_LEAVES),
            corner(right, foot, UNDER_LEAVES),
            corner(right, right_top, LEAVES),
            corner(left, left_top, LEAVES),
        ]);
        before = after;
    }
}

/// What stands on the borders of the fields: the share of them that have a hedge or a row of trees, how tall, and how
/// far out.
struct Borders {
    share: f64,
    tall: [f64; 2],
    end: f64,
}

fn borders_of(country: Country) -> Borders {
    match country {
        // rows of poplars and willows along the polder's lanes; its fields are parted by ditches, which from eye
        // height are not seen past the first field
        Country::Low => Borders {
            share: 0.13,
            tall: [9.0, 19.0],
            end: 6500.0,
        },
        // the thorn hedges of the fields under the downs, with trees in them
        Country::Chalk => Borders {
            share: 0.7,
            tall: [3.0, 9.0],
            end: 4500.0,
        },
        // Cornish hedges, banks with thorn on them
        Country::Slate => Borders {
            share: 0.85,
            tall: [2.0, 4.5],
            end: 4000.0,
        },
    }
}

/// The hedges and rows of trees on the borders between lots, one or none on a border as the two lots' numbers say.
pub fn rows(mesh: &mut Mesh, land: &Land, grid: &Grid) {
    let borders = borders_of(land.country);
    let count = grid.sectors.len();
    let ground = |ring: usize, sector: usize| {
        let point = grid.point(land, ring, sector);
        [
            point.0,
            point.1,
            grid.height(ring, sector) - land.curved_away(point),
        ]
    };
    for ring in 1..grid.rings.len() - 1 {
        if grid.rings[ring] > borders.end {
            break;
        }
        for sector in 0..count {
            // with the lot before it, and with the one beside it
            let beside = (sector + count - 1) % count;
            for (other, to) in [
                (grid.at(ring - 1, sector), (ring, sector + 1)),
                (grid.at(ring, beside), (ring + 1, sector)),
            ] {
                let (Some(lot), Some(other)) = (grid.lots[grid.at(ring, sector)], grid.lots[other])
                else {
                    continue;
                };
                if lot.number == other.number
                    || wild(lot.field.kind)
                    || wild(other.field.kind)
                    || grid.least_inland(ring, sector) < UNDER_THE_COAST
                {
                    continue;
                }
                let own = |what: u64| {
                    chance(land.seed, lot.number as i64, other.number as i64, 60 + what)
                };
                if own(0) < borders.share {
                    let tall = borders.tall[0] + (borders.tall[1] - borders.tall[0]) * own(1);
                    wall(
                        mesh,
                        land,
                        ground(ring, sector),
                        ground(to.0, to.1),
                        tall,
                        own(2),
                    );
                }
            }
        }
    }
}

/// Whether no lane or hedge crosses a lot of this kind: a wood, a heath, a down or a cliff's top.
fn wild(kind: TileKind) -> bool {
    matches!(
        kind,
        TileKind::Wood
            | TileKind::Carr
            | TileKind::Heath
            | TileKind::Bog
            | TileKind::Lake
            | TileKind::Chalk
            | TileKind::Slate
            | TileKind::Marsh
    )
}

/// The villages: how many and how far off.
fn villages_of(country: Country) -> &'static [[f64; 2]] {
    match country {
        Country::Low => &[[1400.0, 2200.0], [2600.0, 3800.0], [4200.0, 5600.0]],
        Country::Chalk | Country::Slate => &[[1500.0, 2600.0], [3000.0, 4500.0]],
    }
}

pub fn villages(mesh: &mut Mesh, land: &Land) {
    for (at, [from, to]) in villages_of(land.country).iter().enumerate() {
        // the first of some places that is dry farmed land away from the shore
        let found = (0..24).find_map(|again| {
            let own = |what: u64| chance(land.seed, at as i64, again, 90 + what);
            let (angle, out) = (own(0) * std::f64::consts::TAU, from + (to - from) * own(1));
            let heart = land.outline.point(angle, out);
            let far_in = land.shores.by(heart).inland > 700.0;
            (far_in && !wild(land.field(angle, out, own(2)).kind)).then_some(heart)
        });
        if let Some(heart) = found {
            village(mesh, land, heart, at as i64);
        }
    }
}

fn village(mesh: &mut Mesh, land: &Land, heart: (f64, f64), at: i64) {
    let own = |house: i64, what: u64| chance(land.seed, at, house, 120 + what);
    let ground = |point: (f64, f64)| land.height(point) - land.curved_away(point);
    // A Dutch village's tower with its spire (45 to 65 m), or the square tower of an English parish church (18 to 24 m)
    let (tower, wide, spire, walls) = if land.country == Country::Low {
        (24.0 + 8.0 * own(0, 0), 7.5, 22.0 + 12.0 * own(0, 1), BRICK)
    } else {
        (18.0 + 6.0 * own(0, 0), 6.5, 0.0, STONE)
    };
    let place = |point: (f64, f64)| [point.0, point.1, ground(point)];
    block(mesh, place(heart), [wide, wide], tower, walls);
    if spire > 0.0 {
        roof(
            mesh,
            place(heart),
            [wide, wide],
            [tower, tower + spire],
            0.0,
            SLATES,
        );
    }
    let nave = (heart.0 + wide / 2.0 + 13.0, heart.1);
    block(mesh, place(nave), [26.0, 12.0], 9.0, walls);
    roof(mesh, place(nave), [26.0, 12.0], [9.0, 18.0], 1.0, SLATES);
    for house in 1..=22 {
        let away = 35.0 + 190.0 * own(house, 0);
        let (sine, cosine) = (own(house, 1) * std::f64::consts::TAU).sin_cos();
        let point = (heart.0 + 1.4 * away * cosine, heart.1 + 0.7 * away * sine);
        if house % 3 == 0 {
            let to = (point.0 + 34.0, point.1 + 12.0);
            wall(
                mesh,
                land,
                place(point),
                place(to),
                11.0 + 5.0 * own(house, 2),
                own(house, 3),
            );
            continue;
        }
        let size = if own(house, 2) < 0.5 {
            [12.0, 8.0]
        } else {
            [8.0, 12.0]
        };
        let roofed = if land.country == Country::Slate {
            SLATES
        } else {
            TILES
        };
        block(mesh, place(point), size, 4.0, walls);
        roof(mesh, place(point), size, [4.0, 9.0], 1.0, roofed);
    }
}

/// The four walls of a building over a point of the ground.
fn block(mesh: &mut Mesh, heart: [f64; 3], size: [f64; 2], tall: f64, tone: [f64; 3]) {
    let round = around(heart, size);
    for side in 0..4 {
        let (from, to) = (round[side], round[(side + 1) % 4]);
        let facing = [[0.0, -1.0], [1.0, 0.0], [0.0, 1.0], [-1.0, 0.0]][side];
        let corner = |[east, north]: [f64; 2], up: f64| Corner {
            place: [east, north, heart[2] + up],
            tone,
            facing,
            mottled: false,
        };
        mesh.quad([
            corner(from, -2.0),
            corner(to, -2.0),
            corner(to, tall),
            corner(from, tall),
        ]);
    }
}

/// A roof from the eaves to the top, whose ridge is the share `ridge` of the longer side: none is a spire's point.
fn roof(
    mesh: &mut Mesh,
    heart: [f64; 3],
    size: [f64; 2],
    [eaves, top]: [f64; 2],
    ridge: f64,
    tone: [f64; 3],
) {
    let round = around(heart, size);
    let half = if size[0] >= size[1] {
        [size[0] / 2.0 * ridge, 0.0]
    } else {
        [0.0, size[1] / 2.0 * ridge]
    };
    for side in 0..4 {
        let (from, to) = (round[side], round[(side + 1) % 4]);
        let facing = [[0.0, -0.7], [0.7, 0.0], [0.0, 0.7], [-0.7, 0.0]][side];
        let corner = |[east, north]: [f64; 2], up: f64| Corner {
            place: [east, north, heart[2] + up],
            tone,
            facing,
            mottled: false,
        };
        // each corner's end of the ridge is the one on its side
        let over = |[east, north]: [f64; 2]| {
            [
                heart[0] + half[0] * (east - heart[0]).signum(),
                heart[1] + half[1] * (north - heart[1]).signum(),
            ]
        };
        mesh.quad([
            corner(from, eaves),
            corner(to, eaves),
            corner(over(to), top),
            corner(over(from), top),
        ]);
    }
}

fn around(heart: [f64; 3], size: [f64; 2]) -> [[f64; 2]; 4] {
    let (east, north) = (size[0] / 2.0, size[1] / 2.0);
    [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]
        .map(|[x, y]| [heart[0] + x * east, heart[1] + y * north])
}
