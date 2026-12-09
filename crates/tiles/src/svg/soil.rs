//! The cut face of the block along the southern rim, for the tilted view.
//!
//! The map is a block of ground. Seen from the south, the faces of the block
//! that look south show their cut: soil from the ground's height at the rim
//! down to a flat base `BELOW_LOWEST` under the lowest height of the map,
//! with the lowest part darker, and water from the water level down to the bed
//! wherever the ground is under it (a lake or the sea at the rim, a ditch, a
//! pond). A hex edge looks south when its outward normal does; the edges that
//! look east or west are edge-on, and those that look north are hidden.
//!
//! All faces are drawn first, before any ground, so that what is nearer covers
//! what hangs behind it, and the faces among themselves from north to south.
//! The top of a face follows the ground: it is sampled every 2 m along the
//! edge.

use std::collections::BTreeSet;

use crate::hex::Hex;
use crate::kinds::{rules, Role};
use crate::point::Point;

use super::drawing::Drawing;
use super::palette::{BELOW_LOWEST, SOIL, SOIL_DEEP, WATER_FILL};
use super::sheet::{Group, Paint, Part, PathShape, Shape};

/// How far apart the heights of an edge are sampled, in metres.
const SAMPLE_SPACING: f64 = 2.0;
/// How far inside the hex a point on its edge is moved to ask about the ground:
/// the rim itself belongs to no region.
const INSIDE: f64 = 1e-4;

/// One hex edge that looks south.
struct Face {
    from: Point,
    to: Point,
    /// A unit vector from the edge into its hex.
    inward: Point,
}

/// What the ground is at one sample along a face.
struct Sample {
    point: Point,
    /// The height of the ground, in metres above the water; the bed where it is under water.
    height: f64,
    /// The colour of the water over it, if the ground is open water.
    water: &'static str,
}

/// A point on the bed of a stretch of water and the colour of the water.
type BedPoint = (Point, f64, &'static str);

pub(super) fn soil_sides(drawing: &Drawing) -> Option<Group> {
    if !drawing.view.shows_height() {
        return None;
    }
    let layout = drawing.layout;
    let present: BTreeSet<Hex> = layout.hexes.iter().map(|(hex, _)| *hex).collect();
    let mut faces = Vec::new();
    for (hex, _) in &layout.hexes {
        let corners = hex.corner_points();
        let centre = hex.centre();
        for direction in 0..6 {
            if present.contains(&hex.neighbour(direction)) {
                continue;
            }
            let (from, to) = (corners[direction], corners[(direction + 1) % 6]);
            let outward = (from + to) * 0.5 - centre;
            if outward.y < -1e-9 {
                faces.push(Face {
                    from,
                    to,
                    inward: outward * (-1.0 / outward.length()),
                });
            }
        }
    }
    // The farthest first: north down the page.
    faces.sort_by(|first, second| {
        let (first, second) = (
            (first.from + first.to) * 0.5,
            (second.from + second.to) * 0.5,
        );
        second
            .y
            .total_cmp(&first.y)
            .then(first.x.total_cmp(&second.x))
    });
    let lowest = layout.relief().lowest;
    let base = lowest - BELOW_LOWEST;
    Group::bare(
        faces
            .iter()
            .flat_map(|face| draw(drawing, face, base, lowest))
            .collect(),
    )
}

fn draw(drawing: &Drawing, face: &Face, base: f64, lowest: f64) -> Vec<Shape> {
    let surface = &drawing.layout.surface;
    let count = ((face.from.distance(face.to) / SAMPLE_SPACING).ceil() as usize).max(1);
    let samples: Vec<Sample> = (0..=count)
        .map(|index| {
            let point = face.from + (face.to - face.from) * (index as f64 / count as f64);
            let inside = point + face.inward * INSIDE;
            let water = surface
                .ground(inside)
                .and_then(|ground| match rules(ground).role {
                    Role::OpenWater(_) => Some(rules(ground).fill),
                    Role::Ground(_) | Role::Pool(_) | Role::Line(_) => None,
                })
                .unwrap_or(WATER_FILL);
            Sample {
                point,
                height: surface
                    .height(inside)
                    .unwrap_or_else(|| surface.height_near(point)),
                water,
            }
        })
        .collect();

    // The samples at a height each: the top of a part of the face, or its bottom.
    let at = |height: &dyn Fn(&Sample) -> f64| -> Vec<Point> {
        samples
            .iter()
            .map(|sample| drawing.at(sample.point, height(sample)))
            .collect()
    };
    let outline = |top: Vec<Point>, mut bottom: Vec<Point>| -> Vec<Point> {
        let mut outline = top;
        bottom.reverse();
        outline.extend(bottom);
        outline
    };

    let mut shapes = Vec::new();
    // The soil, from the ground (the bed under water) down to the base, and
    // over it the lowest part, under the lowest height of the map, darker.
    let bottom = at(&|_| base);
    shapes.push(fill(
        outline(at(&|sample| sample.height), bottom.clone()),
        SOIL,
    ));
    shapes.push(fill(
        outline(at(&|sample| sample.height.min(lowest)), bottom),
        SOIL_DEEP,
    ));
    for run in water_runs(&samples) {
        let bed: Vec<Point> = run
            .iter()
            .map(|(point, height, _)| drawing.at(*point, *height))
            .collect();
        let surface: Vec<Point> = run
            .iter()
            .map(|(point, _, _)| drawing.at(*point, 0.0))
            .collect();
        shapes.push(fill(outline(surface, bed), run[0].2));
    }
    shapes
}

fn fill(outline: Vec<Point>, colour: &str) -> Shape {
    PathShape::shape(
        format!(
            "fill=\"{colour}\" stroke=\"{colour}\" stroke-width=\"0.10\" stroke-linejoin=\"round\""
        ),
        Paint::Filled,
        vec![Part::line(outline, true)],
    )
}

/// The stretches of the face where the ground is under the water level, each
/// as the points of its bed, from where the ground crosses the water level to
/// where it crosses it again, with the colour of the water.
fn water_runs(samples: &[Sample]) -> Vec<Vec<BedPoint>> {
    let mut runs: Vec<Vec<BedPoint>> = Vec::new();
    for (index, sample) in samples.iter().enumerate() {
        if sample.height >= 0.0 {
            continue;
        }
        let continues = index > 0 && samples[index - 1].height < 0.0;
        if !continues {
            let mut run = Vec::new();
            if index > 0 {
                run.push((crossing(&samples[index - 1], sample), 0.0, sample.water));
            }
            runs.push(run);
        }
        let run = runs.last_mut().expect("a run was started");
        run.push((sample.point, sample.height, sample.water));
        if let Some(next) = samples.get(index + 1).filter(|next| next.height >= 0.0) {
            run.push((crossing(sample, next), 0.0, sample.water));
        }
    }
    runs
}

/// Where between a sample under the water level and one above it the ground is at the water level.
fn crossing(first: &Sample, second: &Sample) -> Point {
    let along = first.height / (first.height - second.height);
    first.point + (second.point - first.point) * along
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(x: f64, height: f64) -> Sample {
        Sample {
            point: Point::new(x, 0.0),
            height,
            water: "#fff",
        }
    }

    #[test]
    fn a_run_of_water_starts_and_ends_where_the_ground_crosses_the_water_level() {
        let samples = [
            sample(0.0, 0.5),
            sample(2.0, -0.5),
            sample(4.0, -1.0),
            sample(6.0, 0.5),
            sample(8.0, 0.5),
            sample(10.0, -0.2),
        ];
        let runs = water_runs(&samples);
        assert_eq!(runs.len(), 2);
        // Between 0.5 and -0.5 the ground is at the water level half way.
        assert_eq!(runs[0][0].0, Point::new(1.0, 0.0));
        assert_eq!(runs[0][0].1, 0.0);
        assert_eq!(runs[0].len(), 4);
        // Between -1.0 and 0.5, two thirds of the way.
        assert!((runs[0][3].0.x - (4.0 + 2.0 * (1.0 / 1.5))).abs() < 1e-12);
        // A run that goes on to the end of the edge ends with the edge.
        assert_eq!(runs[1].len(), 2);
        assert_eq!(runs[1][1].0, Point::new(10.0, 0.0));
        assert!(water_runs(&[sample(0.0, 0.3), sample(2.0, 0.1)]).is_empty());
    }
}
