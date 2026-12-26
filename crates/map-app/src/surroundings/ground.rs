//! The ground and the sea past the map: a strip from the rim, which follows its surface, to the rectangle round the
//! map, and from there a grid of rings that widen with the distance, out to where the clearest day's sight ends.

use super::coast::COAST_ENDS;
use super::land::{tone, trees_height, Field, Land};
use super::mesh::{facing, Corner, Mesh};
use super::noise::chance;
use super::{Surface, Tones};
use crate::rim::Side;
use crate::walls;

/// How far out the grid goes, in metres: past the horizon of an eye 100 m over the sea (38.6 km).
const FURTHEST: f64 = 40_000.0;

/// How wide the first rings are in metres, and how much wider they get with the distance: with the sectors, a slope of
/// the hills is some degrees across from wherever it is seen.
const FIRST_RING: f64 = 22.0;
const RINGS_WIDEN: f64 = 0.065;

/// The sectors' width, in radians, and that of the ones along a coast, which is seen nearly end on.
const SECTOR: f64 = 2.0 * std::f64::consts::PI / 180.0;
const SECTOR_BY_A_COAST: f64 = SECTOR / 4.0;

/// How far under the surface at the rim the near edge lies, in metres: under it, so the wall stands over the joint and
/// no hair of sky shows, and too little to be seen from eye height.
pub const UNDER_THE_SURFACE: f64 = 0.05;

/// How far the edges of two parts of the ground hang down where they meet, in metres.
pub const HEM: f64 = 12.0;

/// How far the near edge may lie off the surface between two of its points, in metres.
const NEAR_EDGE_WITHIN: f64 = 0.04;

/// Within this of a shore the ground is the coast's own strip (`coast.rs`), in metres.
pub const UNDER_THE_COAST: f64 = 225.0;

/// The grid: its rings' distances past the rectangle, its sectors' directions, and what it has at each crossing.
pub struct Grid {
    pub rings: Vec<f64>,
    pub sectors: Vec<f64>,
    /// For each ring and sector, how high the land stands.
    heights: Vec<f64>,
    /// How far inland each crossing is.
    inland: Vec<f64>,
    /// What grows in the cell out from each ring and on from each sector, and which lot it is of; none on the sea.
    pub lots: Vec<Option<Lot>>,
}

/// A field, a wood or a stretch of wild land: some cells of the grid, so its borders are straight.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lot {
    pub number: usize,
    pub field: Field,
}

/// How deep and how wide a lot is, in metres: the least, and how much more by chance. By eye: a polder's lots are some
/// 100 by 400 m, the fields of the two others 100 to 300 m.
const LOT_DEEP: [f64; 2] = [110.0, 150.0];
const LOT_WIDE: [f64; 2] = [130.0, 260.0];

impl Grid {
    pub fn of(land: &Land) -> Grid {
        let mut rings = vec![0.0];
        let mut out: f64 = 0.0;
        while out < FURTHEST {
            out += FIRST_RING.max(RINGS_WIDEN * (out + 150.0));
            rings.push(out);
        }
        let sectors = sectors(land);
        let mut heights = Vec::with_capacity(rings.len() * sectors.len());
        let mut inland = Vec::with_capacity(heights.capacity());
        for out in &rings {
            for angle in &sectors {
                let point = land.outline.point(*angle, *out);
                let by = land.shores.by(point);
                heights.push(land.height_by(point, by));
                inland.push(by.inland);
            }
        }
        let lots = lots(land, &rings, &sectors);
        Grid {
            rings,
            sectors,
            heights,
            inland,
            lots,
        }
    }

    pub fn at(&self, ring: usize, sector: usize) -> usize {
        ring * self.sectors.len() + sector % self.sectors.len()
    }

    pub fn height(&self, ring: usize, sector: usize) -> f64 {
        self.heights[self.at(ring, sector)]
    }

    /// How far inland the cell's crossing nearest the sea is.
    pub fn least_inland(&self, ring: usize, sector: usize) -> f64 {
        self.corners(ring, sector)
            .map(|(ring, sector)| self.inland[self.at(ring, sector)])
            .into_iter()
            .fold(f64::MAX, f64::min)
    }

    /// The trees on a cell, if it is grown with them and lies clear of a coast.
    pub fn trees(&self, ring: usize, sector: usize) -> Option<f64> {
        if ring + 1 >= self.rings.len() || self.least_inland(ring, sector) < UNDER_THE_COAST {
            return None;
        }
        let lot = self.lots[self.at(ring, sector)]?;
        trees_height(lot.field.kind)
    }

    /// The crossings round a cell, the near ones first and last.
    pub fn corners(&self, ring: usize, sector: usize) -> [(usize, usize); 4] {
        [
            (ring, sector),
            (ring + 1, sector),
            (ring + 1, sector + 1),
            (ring, sector + 1),
        ]
    }

    pub fn point(&self, land: &Land, ring: usize, sector: usize) -> (f64, f64) {
        land.outline
            .point(self.sectors[sector % self.sectors.len()], self.rings[ring])
    }

    /// The way the land faces at a crossing, from the crossings round it.
    fn facing(&self, land: &Land, ring: usize, sector: usize) -> [f64; 2] {
        let count = self.sectors.len();
        let (near, far) = (ring.saturating_sub(1), (ring + 1).min(self.rings.len() - 1));
        let (before, after) = ((sector + count - 1) % count, (sector + 1) % count);
        let slope = |one: (usize, usize), two: (usize, usize)| {
            let (from, to) = (
                self.point(land, one.0, one.1),
                self.point(land, two.0, two.1),
            );
            let (east, north) = (to.0 - from.0, to.1 - from.1);
            let length = east.hypot(north).max(1.0);
            let rise = (self.height(two.0, two.1) - self.height(one.0, one.1)) / length;
            ((east / length, north / length), rise)
        };
        let ((out, out_rise), (on, on_rise)) = (
            slope((near, sector), (far, sector)),
            slope((ring, before), (ring, after)),
        );
        // the slope whose rise along both ways is what was found: they are all but square to each other
        let cross = out.0 * on.1 - out.1 * on.0;
        if cross.abs() < 0.1 {
            return [0.0, 0.0];
        }
        facing([
            (out_rise * on.1 - on_rise * out.1) / cross,
            (on_rise * out.0 - out_rise * on.0) / cross,
        ])
    }
}

/// The land cut into lots: the rings into belts, and each belt all round.
fn lots(land: &Land, rings: &[f64], sectors: &[f64]) -> Vec<Option<Lot>> {
    let mut lots = vec![None; rings.len() * sectors.len()];
    let mut number = 0;
    let mut near = 0;
    while near + 1 < rings.len() {
        let own = |what: i64, salt: u64| chance(land.seed, near as i64, what, salt);
        let deep = LOT_DEEP[0] + LOT_DEEP[1] * own(0, 31);
        let mut far = near + 1;
        while far + 1 < rings.len() && rings[far] - rings[near] < deep {
            far += 1;
        }
        let out = (rings[near] + rings[far]) / 2.0;
        let mut from = 0;
        while from < sectors.len() {
            let wide = LOT_WIDE[0] + LOT_WIDE[1] * own(from as i64, 32);
            let mut to = from + 1;
            while to < sectors.len()
                && (sectors[to] - sectors[from]) * (land.outline.reach(sectors[from]) + out) < wide
            {
                to += 1;
            }
            let on = turned(sectors, to - 1);
            // what a field nearest the map is, is what stands at its near edge
            let field = land.field((sectors[from] + on) / 2.0, out, own(from as i64, 33));
            for ring in near..far {
                for sector in from..to {
                    let heart = land.outline.point(
                        (sectors[sector] + turned(sectors, sector)) / 2.0,
                        (rings[ring] + rings[ring + 1]) / 2.0,
                    );
                    if land.shores.by(heart).inland > 0.0 {
                        lots[ring * sectors.len() + sector] = Some(Lot { number, field });
                    }
                }
            }
            number += 1;
            from = to;
        }
        near = far;
    }
    lots
}

/// The direction of the sector after `sector`, past a whole turn after the last.
fn turned(sectors: &[f64], sector: usize) -> f64 {
    sectors
        .get(sector + 1)
        .copied()
        .unwrap_or(sectors[0] + std::f64::consts::TAU)
}

fn sectors(land: &Land) -> Vec<f64> {
    let whole = std::f64::consts::TAU;
    let mut sectors: Vec<f64> = (0..(whole / SECTOR).round() as usize)
        .map(|at| at as f64 * SECTOR)
        .chain(land.outline.corners())
        .collect();
    for coast in 0..land.shores.coasts.len() {
        for end in 0..2 {
            let ahead = land
                .outline
                .angle_of(land.shores.point(coast, end, 4000.0, 0.0));
            sectors.extend(
                (-24..=24).map(|at| (ahead + f64::from(at) * SECTOR_BY_A_COAST).rem_euclid(whole)),
            );
        }
    }
    sectors.sort_by(f64::total_cmp);
    // the rectangle's corners stay: its sides are straight between them
    let corners = land.outline.corners();
    let mut kept: Vec<f64> = Vec::with_capacity(sectors.len());
    for angle in sectors {
        let is_corner = |angle: f64| corners.contains(&angle);
        match kept.last().copied() {
            Some(before) if angle - before < 0.004 => {
                if is_corner(angle) && !is_corner(before) {
                    kept.pop();
                    kept.push(angle);
                }
            }
            _ => kept.push(angle),
        }
    }
    kept
}

/// The strip from the rim to the rectangle: its near edge follows the surface along each outer side, as the wall's top
/// does (`walls::bends`), so between two corners no dip of a dune is a window of sky.
pub fn strip(
    mesh: &mut Mesh,
    sides: &[Side],
    outer: impl Fn(&Side) -> bool,
    surface: Surface,
    land: &Land,
    grid: &Grid,
    tones: Tones,
) {
    let flat = [0.0, 0.0];
    for side in sides.iter().filter(|side| outer(side)) {
        let sea = side.kind.is_sea();
        let place = |at: f64| {
            (
                side.from.0 + (side.to.0 - side.from.0) * at,
                side.from.1 + (side.to.1 - side.from.1) * at,
            )
        };
        let edge: Vec<[f64; 3]> = walls::bends(side)
            .into_iter()
            .map(|at| {
                let (east, north) = place(at);
                let height = surface(east, north).unwrap_or(0.0);
                [east, north, (height - UNDER_THE_SURFACE).max(0.0)]
            })
            .collect();
        let edge = crossed_by_sectors(&thinned(&edge), land, grid);
        for pair in edge.windows(2) {
            let corner = |near: [f64; 3], far: bool| {
                let point = (near[0], near[1]);
                let angle = land.outline.angle_of(point);
                let place = if far {
                    let point = land.outline.point(angle, 0.0);
                    [point.0, point.1, on_the_rectangle(grid, angle)]
                } else {
                    near
                };
                let ground = if sea {
                    tones.sea
                } else {
                    tone(land.field(angle, 1.0, 0.5))
                };
                Corner {
                    place,
                    tone: ground,
                    facing: flat,
                    mottled: !sea,
                }
            };
            mesh.quad([
                corner(pair[0], false),
                corner(pair[0], true),
                corner(pair[1], true),
                corner(pair[1], false),
            ]);
            // the ground from there on has its corners elsewhere: this hangs down behind where it is lower
            let hung = |near: [f64; 3]| {
                let mut hung = corner(near, true);
                hung.place[2] -= HEM;
                hung
            };
            mesh.quad([
                corner(pair[0], true),
                corner(pair[1], true),
                hung(pair[1]),
                hung(pair[0]),
            ]);
        }
    }
}

/// The height of the grid's first ring in a direction, on the straight line between its crossings.
fn on_the_rectangle(grid: &Grid, angle: f64) -> f64 {
    let after = grid.sectors.partition_point(|sector| *sector <= angle);
    let before = (after + grid.sectors.len() - 1) % grid.sectors.len();
    let from = grid.sectors[before];
    let width = turned(&grid.sectors, before) - from;
    let share = ((angle - from).rem_euclid(std::f64::consts::TAU) / width).clamp(0.0, 1.0);
    grid.height(0, before) * (1.0 - share) + grid.height(0, before + 1) * share
}

/// The points of an edge it cannot do without: between two of them it lies within `NEAR_EDGE_WITHIN` of all others.
fn thinned(edge: &[[f64; 3]]) -> Vec<[f64; 3]> {
    let mut kept = vec![edge[0]];
    let mut from = 0;
    while from + 1 < edge.len() {
        let mut to = from + 1;
        while to + 1 < edge.len() && lies_along(&edge[from..=to + 1]) {
            to += 1;
        }
        kept.push(edge[to]);
        from = to;
    }
    kept
}

fn lies_along(edge: &[[f64; 3]]) -> bool {
    let (first, last) = (edge[0], edge[edge.len() - 1]);
    let along = |point: [f64; 3]| (point[0] - first[0]).hypot(point[1] - first[1]);
    let length = along(last).max(1e-9);
    edge.iter().all(|point| {
        let height = first[2] + (last[2] - first[2]) * along(*point) / length;
        (point[2] - height).abs() < NEAR_EDGE_WITHIN
    })
}

/// The edge with a point more wherever a sector's direction crosses it, so that each stretch lies in one sector and its
/// far end on the straight line between two crossings of the grid.
fn crossed_by_sectors(edge: &[[f64; 3]], land: &Land, grid: &Grid) -> Vec<[f64; 3]> {
    let middle = land.outline.middle;
    let mut crossed = vec![edge[0]];
    for pair in edge.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        let mut shares: Vec<f64> = grid
            .sectors
            .iter()
            .filter_map(|angle| {
                let (sine, cosine) = angle.sin_cos();
                let across =
                    |point: [f64; 3]| (point[1] - middle.1) * cosine - (point[0] - middle.0) * sine;
                let along =
                    |point: [f64; 3]| (point[0] - middle.0) * cosine + (point[1] - middle.1) * sine;
                let (one, two) = (across(from), across(to));
                ((one > 0.0) != (two > 0.0) && along(from) > 0.0).then(|| one / (one - two))
            })
            .filter(|share| *share > 1e-6 && *share < 1.0 - 1e-6)
            .collect();
        shares.sort_by(f64::total_cmp);
        crossed.extend(
            shares
                .into_iter()
                .map(|share| std::array::from_fn(|at| from[at] + (to[at] - from[at]) * share)),
        );
        crossed.push(to);
    }
    crossed
}

/// How far under the coast's strip the grid's edge lies where the two overlap, in metres.
const UNDER_THE_STRIP: f64 = 1.5;

/// The grid's cells: the sea wherever a cell touches it, and the land from where the coast's own strip ends.
pub fn cells(mesh: &mut Mesh, land: &Land, grid: &Grid, tones: Tones) {
    let level =
        |point: (f64, f64), height: f64| [point.0, point.1, height - land.curved_away(point)];
    for ring in 0..grid.rings.len() - 1 {
        let clear_of_the_coast = if grid.rings[ring + 1] < COAST_ENDS {
            UNDER_THE_COAST
        } else {
            0.0
        };
        for sector in 0..grid.sectors.len() {
            let corners = grid.corners(ring, sector);
            if grid.least_inland(ring, sector) < 0.0 {
                mesh.quad(corners.map(|corner| Corner {
                    place: level(grid.point(land, corner.0, corner.1), 0.0),
                    tone: tones.sea,
                    facing: [0.0, 0.0],
                    mottled: false,
                }));
            }
            let Some(Lot { field, .. }) = grid.lots[grid.at(ring, sector)] else {
                continue;
            };
            let ground = tone(field);
            let inland = corners.map(|(ring, sector)| grid.inland[grid.at(ring, sector)]);
            let mut round: Vec<Corner> = Vec::with_capacity(6);
            for at in 0..4 {
                let (here, next) = (corners[at], corners[(at + 1) % 4]);
                let (from, to) = (
                    grid.point(land, here.0, here.1),
                    grid.point(land, next.0, next.1),
                );
                let way = grid.facing(land, here.0, here.1 % grid.sectors.len());
                let (one, two) = (
                    inland[at] - clear_of_the_coast,
                    inland[(at + 1) % 4] - clear_of_the_coast,
                );
                if one >= 0.0 {
                    round.push(Corner {
                        place: level(from, grid.height(here.0, here.1)),
                        tone: ground,
                        facing: way,
                        mottled: true,
                    });
                }
                if (one >= 0.0) != (two >= 0.0) {
                    let share = one / (one - two);
                    let point = (
                        from.0 + (to.0 - from.0) * share,
                        from.1 + (to.1 - from.1) * share,
                    );
                    round.push(Corner {
                        place: level(point, (land.height(point) - UNDER_THE_STRIP).max(0.0)),
                        tone: ground,
                        facing: way,
                        mottled: true,
                    });
                }
            }
            for at in 1..round.len().saturating_sub(1) {
                mesh.triangle([round[0], round[at], round[at + 1]]);
            }
        }
    }
}
