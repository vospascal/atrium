//! The lakes of a layout and the water that runs through them: what goes in, what
//! comes out, and the field the solve makes of it.
//!
//! Water comes into a lake from the rim of the map where a river reaches it
//! (at the speed of a lowland river, `Bed::inflow_speed`) and from the lines that end
//! in it (their own discharge: speed times width times depth). It leaves by the sea
//! when the lake has a mouth, or by the stretch of rim chosen by `stretches` when the lake
//! reaches the rim twice or more: a river across the map. Those two are outlets that
//! can take a river, and decide the lake's rim; a line that starts in the lake takes
//! only its own discharge from it. A lake with neither has only the lines: what they
//! bring leaves by a line that starts in the lake (which takes whatever arrives), and
//! with no such line the lake stands still.

use crate::hex::Hex;
use crate::kinds::{rules, LineFamily, Role};
use crate::layout::height::Surface;
use crate::layout::lines::{Flow, Line};
use crate::layout::regions::Region;
use crate::point::Point;
use crate::random::cell_hash;

use super::basin::{Basin, Edge};
use super::field::Field;
use super::grid::{centre_of, SIDE};
use super::rim::Rim;
use super::solve::{solve, Beyond, Cell};
use super::stretches::{roles, Role as StretchRole};

/// The way the east, north, west and south faces of a cell look.
const FACE_LOOKS: [(f64, f64); 4] = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)];

/// The least share of a speed a face on the rim takes; a face that looks along the rim
/// more than across it is a bank.
const MIN_SHARE: f64 = 0.05;

const SALT_RIM: u64 = 0x6c61_6b65_0001;

/// How near a line's end has to be to a lake for the line to end in it, in metres.
const TOUCH: f64 = 0.5;

/// The velocity fields of the lakes of a layout.
#[derive(Debug)]
pub(crate) struct Lakes {
    fields: Vec<Field>,
}

impl Lakes {
    /// The lakes among `regions`, with the water that runs through them: at high water, ideal (the
    /// water the map shows), or with `low_water` its surface that many metres below high water at a
    /// point and held back by the bed (the water that shapes it, `height/scour.rs`). `lines` have
    /// their flow decided already.
    pub(crate) fn new(
        regions: &[Region],
        lines: &[Line],
        surface: &Surface,
        hexes: &[Hex],
        seed: u64,
        low_water: Option<&(dyn Fn(Point) -> f64 + Sync)>,
    ) -> Lakes {
        let rim = Rim::new(hexes);
        let sea_rings: Vec<&Vec<Point>> = regions
            .iter()
            .filter(|region| bed_of(region).is_some_and(|bed| bed.sea))
            .flat_map(|region| &region.rings)
            .collect();
        // each lake is solved on its own, so on its own core: the fields are the same and in the same order
        let lakes: Vec<(usize, &Region)> = regions
            .iter()
            .enumerate()
            .filter(|(_, region)| bed_of(region).is_some_and(|bed| !bed.sea))
            .collect();
        let around = Around {
            lines,
            sea_rings: &sea_rings,
            surface,
            rim: &rim,
            seed,
        };
        let fields = crate::parallel::in_parallel(&lakes, |(index, region)| {
            field_of(*index, region, &around, low_water)
        })
        .into_iter()
        .flatten()
        .collect();
        Lakes { fields }
    }

    /// The velocity of the water at `point`, `(east, north)` in metres per second;
    /// `[0, 0]` where no lake carries water.
    pub(crate) fn velocity(&self, point: Point) -> [f64; 2] {
        self.fields.iter().fold([0.0, 0.0], |sum, field| {
            let velocity = field.velocity(point);
            [sum[0] + velocity[0], sum[1] + velocity[1]]
        })
    }
}

fn bed_of(region: &Region) -> Option<crate::kinds::Bed> {
    match rules(region.ground).role {
        Role::OpenWater(bed) => Some(bed),
        _ => None,
    }
}

/// What every lake of a map is solved among: the lines that end in it, the sea's rings, the
/// surface, the rim of the map and the map's seed.
struct Around<'a> {
    lines: &'a [Line],
    sea_rings: &'a [&'a Vec<Point>],
    surface: &'a Surface,
    rim: &'a Rim,
    seed: u64,
}

/// The field of the lake that is `region`, `None` when it stands still.
fn field_of(
    index: usize,
    region: &Region,
    around: &Around,
    low_water: Option<&(dyn Fn(Point) -> f64 + Sync)>,
) -> Option<Field> {
    let Around {
        lines,
        sea_rings,
        surface,
        rim,
        seed,
    } = *around;
    let bed = bed_of(region)?;
    let basin = Basin::new(region, surface, rim, &|point| {
        low_water.map_or(0.0, |level| level(point))
    });
    if basin.cells.is_empty() {
        return None;
    }
    let count = basin.cells.len();

    // The rim and the mouth decide whether a river runs through the lake at all.
    let has_mouth = basin.edges.iter().any(|edges| edges.contains(&Edge::Sea));
    let crow_distances: Vec<f64> = basin
        .stretch_middles
        .iter()
        .map(|middle| {
            sea_rings
                .iter()
                .map(|ring| middle.distance_to_line(ring, true))
                .fold(f64::INFINITY, f64::min)
        })
        .collect();
    let stretch_roles = roles(
        &crow_distances,
        has_mouth,
        cell_hash(seed, index as i64, 0, SALT_RIM),
    );
    let has_big_outlet = has_mouth || stretch_roles.contains(&StretchRole::Outlet);

    // The lines that end in the lake: the water they bring, and the ones that take it away.
    let mut source = vec![0.0; count];
    let mut held = vec![false; count];
    for line in lines {
        let (LineFamily::Water(channel), Some(flow), false) = (line.family, line.flow, line.closed)
        else {
            continue;
        };
        let (Some(first), Some(last)) = (line.points.first(), line.points.last()) else {
            continue;
        };
        let (upstream, downstream) = match flow {
            Flow::Forward => (*first, *last),
            Flow::Backward => (*last, *first),
        };
        for (end, arrives) in [(downstream, true), (upstream, false)] {
            if !holds(region, end) {
                continue;
            }
            let near = cells_at(&basin, end, line.width / 2.0 + SIDE / 2.0);
            if near.is_empty() {
                continue;
            }
            for position in &near {
                let share = channel.speed * line.width * channel.depth / near.len() as f64;
                if arrives {
                    source[*position] += share;
                } else if has_big_outlet {
                    // Beside an outlet that takes the river, a line takes what it can carry.
                    source[*position] -= share;
                } else {
                    held[*position] = true;
                }
            }
        }
    }

    let cells: Vec<Cell> = (0..count)
        .map(|position| {
            let mut beyond = [Beyond::Bank; 4];
            for (face, edge) in basin.edges[position].iter().enumerate() {
                beyond[face] = match edge {
                    Edge::Cell(other) => Beyond::Cell(*other),
                    Edge::Bank => Beyond::Bank,
                    Edge::Sea => Beyond::Outlet,
                    Edge::Rim(stretch) => match stretch_roles[*stretch] {
                        // The river crosses the stretch along its normal: the face has the part of
                        // that speed that points through it, and a face that looks along the rim
                        // more than across it has none and is a bank.
                        StretchRole::Inlet => {
                            let share = FACE_LOOKS[face].0 * basin.stretch_normals[*stretch].x
                                + FACE_LOOKS[face].1 * basin.stretch_normals[*stretch].y;
                            if share <= MIN_SHARE {
                                Beyond::Bank
                            } else {
                                Beyond::Inflow(bed.inflow_speed * share)
                            }
                        }
                        StretchRole::Outlet => Beyond::Outlet,
                        StretchRole::Bank => Beyond::Bank,
                    },
                };
            }
            Cell {
                depth: basin.depths[position],
                beyond,
                source: source[position],
                held: held[position],
            }
        })
        .collect();
    let solved = solve(&cells, SIDE, low_water.is_some())?;
    Some(Field::new(&basin.cells, &solved))
}

/// Whether `point` is in the lake or at its shore.
fn holds(region: &Region, point: Point) -> bool {
    point.inside(&region.rings)
        || region
            .rings
            .iter()
            .any(|ring| point.distance_to_line(ring, true) <= TOUCH)
}

/// The cells of `basin` within `reach` metres of `point`; the nearest one alone if none
/// is, and none if even that is more than two cells away.
fn cells_at(basin: &Basin, point: Point, reach: f64) -> Vec<usize> {
    let distance = |position: usize| centre_of(basin.cells[position]).distance(point);
    let Some(nearest) = (0..basin.cells.len()).min_by(|one, other| {
        distance(*one)
            .total_cmp(&distance(*other))
            .then(one.cmp(other))
    }) else {
        return Vec::new();
    };
    if distance(nearest) > 2.0 * SIDE {
        return Vec::new();
    }
    let within: Vec<usize> = (0..basin.cells.len())
        .filter(|position| distance(*position) <= reach)
        .collect();
    if within.is_empty() {
        vec![nearest]
    } else {
        within
    }
}
