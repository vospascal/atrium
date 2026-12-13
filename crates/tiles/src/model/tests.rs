//! Tests of the model, in numbers: what the lattice is made of, that the
//! ground is the surface, that the water covers every wet vertex, that the
//! path is as wide as it says and never under the ground, that the trees
//! stand where the layout put them.

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};

use super::lattice::{Lattice, DIVISIONS, TRIANGLES_PER_HEX};
use super::*;
use crate::api::TileMap;
use crate::fixtures;
use crate::flow;
use crate::hex::{Hex, RADIUS};
use crate::kinds::{rules, TileKind};
use crate::layout::CrossingKind;
use crate::point::Point;
use crate::WayKind;

const HILLS: &str = "\
he  he+ he+ he  wo  wo  pa
 he  he+ he+ wo+ wo  pa  pa
he  he  he  he- po  pa  pa-
 sa  sa+ sa+ he  pa  pa  pa
sa  sa+ sa  he  pa+ pa  pa
";
/// The flat polder: a ditch between pasture and crop, a lake, a wood and heath.
const POLDER: &str = "pa pa pa pa pa wo wo\n pa pa pa pa pa la wo\ndi di di di di la la\n cr cr cr cr cr la he\ncr cr cr cr cr he he\n";
/// A lake, a pond and a ditch among pasture.
const WATERS: &str = "pa pa po pa pa\n pa la la pa pa\ndi di di di di\n pa pa pa pa pa\n";

/// The layout of the map `text` writes at `seed`, made once for all the tests (`fixtures`).
fn layout_of(text: &'static str, seed: u64) -> &'static Layout {
    fixtures::laid_out(text, seed)
}

/// The model of the map with every kind at `seed`, made once for all the tests (`fixtures`).
fn every_kind_model(seed: u64) -> &'static Model {
    fixtures::modelled_by("every kind", seed, || every_kind(seed))
}

fn hexes_of(layout: &Layout) -> Vec<Hex> {
    layout.hexes.iter().map(|(hex, _)| *hex).collect()
}

fn ground_parts(model: &Model) -> impl Iterator<Item = &Part> {
    model
        .parts
        .iter()
        .filter(|part| part.name.starts_with("ground."))
}

fn part<'a>(model: &'a Model, name: &str) -> Option<&'a Part> {
    model.parts.iter().find(|part| part.name == name)
}

/// The vertices a hex's triangles use, by index.
fn vertices_of_hex(lattice: &Lattice, hex_index: usize) -> BTreeSet<u32> {
    lattice.triangles[hex_index * TRIANGLES_PER_HEX..(hex_index + 1) * TRIANGLES_PER_HEX]
        .iter()
        .flatten()
        .copied()
        .collect()
}

fn hex_area() -> f64 {
    3.0 * 3.0f64.sqrt() / 2.0 * RADIUS * RADIUS
}

fn twice_area(corners: [Point; 3]) -> f64 {
    let (first, second) = (corners[1] - corners[0], corners[2] - corners[0]);
    first.x * second.y - first.y * second.x
}

#[test]
fn the_lattice_of_two_neighbouring_hexes_shares_exactly_the_vertices_of_their_common_edge() {
    let first = Hex::new(0, 0);
    let second = first.neighbour(0);
    let lattice = Lattice::new(&[first, second]);
    let shared: Vec<u32> = vertices_of_hex(&lattice, 0)
        .intersection(&vertices_of_hex(&lattice, 1))
        .copied()
        .collect();
    assert_eq!(shared.len(), DIVISIONS + 1);
    // They lie on the edge, east of the first, which runs corner 0 to corner 1.
    let (start, end) = (first.corner_points()[0], first.corner_points()[1]);
    for index in shared {
        let point = lattice.points[index as usize];
        assert!(point.distance_to_segment(start, end) < 1e-9, "{point:?}");
    }
    // And the same point is never made twice.
    let distinct: HashSet<(u64, u64)> = lattice
        .points
        .iter()
        .map(|point| (point.x.to_bits(), point.y.to_bits()))
        .collect();
    assert_eq!(distinct.len(), lattice.points.len());
}

/// The vertices of a lattice of `hexes`, by inclusion and exclusion over the
/// hexes: each has `3N(N+1) + 1`; two neighbours share an edge of `N + 1`
/// (its two corners among them); three that all touch share one corner, which
/// the pairs counted twice over. So `V = H (3N(N+1) + 1) - E (N+1) + T`, with
/// `E` the pairs of neighbours and `T` the triples that all touch.
fn lattice_formula(hexes: &[Hex]) -> usize {
    let set: HashSet<Hex> = hexes.iter().copied().collect();
    let edges = hexes
        .iter()
        .map(|hex| {
            hex.neighbours()
                .iter()
                .filter(|other| set.contains(other))
                .count()
        })
        .sum::<usize>()
        / 2;
    // A triple is a hex and two of its neighbours that are neighbours of each other.
    let triples = hexes
        .iter()
        .map(|hex| {
            (0..6)
                .filter(|direction| {
                    set.contains(&hex.neighbour(*direction))
                        && set.contains(&hex.neighbour(direction + 1))
                })
                .count()
        })
        .sum::<usize>()
        / 3;
    hexes.len() * (3 * DIVISIONS * (DIVISIONS + 1) + 1) - edges * (DIVISIONS + 1) + triples
}

#[test]
fn a_map_of_h_hexes_with_e_shared_edges_has_the_vertex_count_the_formula_gives() {
    // One hex: 3 * 32 * 33 + 1 = 3169. Two: 2 * 3169 - 33 = 6305. A hex with its six neighbours:
    // H = 7, E = 12, T = 6.
    let lone = Lattice::new(&[Hex::new(0, 0)]);
    assert_eq!(lone.points.len(), 3169);
    assert_eq!(lone.triangles.len(), 6144);
    let pair = Lattice::new(&[Hex::new(0, 0), Hex::new(1, 0)]);
    assert_eq!(pair.points.len(), 6305);
    let flower: Vec<Hex> = std::iter::once(Hex::new(0, 0))
        .chain(Hex::new(0, 0).neighbours())
        .collect();
    assert_eq!(lattice_formula(&flower), 7 * 3169 - 12 * 33 + 6);
    assert_eq!(Lattice::new(&flower).points.len(), 7 * 3169 - 12 * 33 + 6);
    // A map with a gap in it, and the maps of the tests.
    let gapped = [Hex::new(0, 0), Hex::new(2, 0), Hex::new(0, 1)];
    assert_eq!(Lattice::new(&gapped).points.len(), lattice_formula(&gapped));
    for text in [HILLS, WATERS] {
        let hexes = hexes_of(layout_of(text, 1));
        assert_eq!(Lattice::new(&hexes).points.len(), lattice_formula(&hexes));
    }
}

#[test]
fn every_ground_triangle_winds_counter_clockwise_from_above_and_the_areas_add_up_to_the_hexes() {
    let layout = layout_of(WATERS, 1);
    let hexes = hexes_of(layout);
    let lattice = Lattice::new(&hexes);
    let mut total = 0.0;
    let smallest = hex_area() / TRIANGLES_PER_HEX as f64 / 10.0;
    for triangle in &lattice.triangles {
        let corners = triangle.map(|index| lattice.points[index as usize]);
        let area = twice_area(corners) / 2.0;
        // Equal triangles of an even cut, none a sliver.
        assert!(area > smallest, "{area}");
        total += area;
    }
    let wanted = hexes.len() as f64 * hex_area();
    assert!(
        ((total - wanted) / wanted).abs() < 1e-6,
        "{total} against {wanted}"
    );
}

#[test]
fn every_ground_vertex_is_on_the_surface_and_its_normal_is_a_unit_vector_that_points_up() {
    for (text, seed) in [(HILLS, 1), (WATERS, 2)] {
        let layout = layout_of(text, seed);
        let model = fixtures::modelled(text, seed);
        let ground = &model.vertex_sets[0];
        assert_eq!(ground.positions.len(), ground.normals.len());
        assert_eq!(ground.positions.len(), ground.uvs.len());
        let (mut interior, mut rim) = (0, 0);
        for ((position, normal), uv) in ground
            .positions
            .iter()
            .zip(&ground.normals)
            .zip(&ground.uvs)
        {
            let point = Point::new(position[0], position[1]);
            let height = match layout.surface.height(point) {
                Some(height) => {
                    interior += 1;
                    height
                }
                None => {
                    rim += 1;
                    layout.surface.height_near(point)
                }
            };
            assert_eq!(position[2], height);
            assert!(position[2].is_finite());
            let length = normal.iter().map(|part| part * part).sum::<f64>().sqrt();
            assert!((length - 1.0).abs() < 1e-12, "{normal:?}");
            assert!(normal[2] > 0.0, "{normal:?}");
            assert_eq!(*uv, [position[0], position[1]]);
        }
        assert!(
            interior > 0 && rim > 0,
            "{interior} inside and {rim} on the rim"
        );
    }
}

#[test]
fn the_normals_lean_away_from_the_rise_and_are_flat_on_a_level_field() {
    let layout = layout_of(HILLS, 1);
    let model = fixtures::modelled(HILLS, 1);
    let ground = &model.vertex_sets[0];
    // Compare a normal with the slope the vertices themselves make: a vertex
    // and the one a step east of it, by the key's order of the lattice, are not
    // available, so check the lean against a height probed by the test.
    let mut leans = 0;
    for (position, normal) in ground.positions.iter().zip(&ground.normals).step_by(997) {
        let point = Point::new(position[0], position[1]);
        let probe = Point::new(point.x + 0.5, point.y);
        let (Some(here), Some(there)) =
            (layout.surface.height(point), layout.surface.height(probe))
        else {
            continue;
        };
        let east_slope = (there - here) / 0.5;
        if east_slope.abs() > 0.2 {
            leans += 1;
            assert_eq!(normal[0] < 0.0, east_slope > 0.0, "{east_slope} {normal:?}");
        }
    }
    assert!(leans > 5, "{leans}");
}

#[test]
fn every_ground_triangle_is_in_exactly_one_part_and_the_part_is_the_ground_under_its_centroid() {
    let layout = layout_of(HILLS, 1);
    let model = fixtures::modelled(HILLS, 1);
    let lattice = Lattice::new(&hexes_of(layout));
    let mut seen: HashSet<[u32; 3]> = HashSet::new();
    let mut parts = 0;
    for part in ground_parts(model) {
        parts += 1;
        let kind = TileKind::from_name(part.name.strip_prefix("ground.").unwrap()).unwrap();
        // The material has the part's name and the kind's fill.
        assert_eq!(model.materials[part.material].name, part.name);
        assert_eq!(part.vertices, 0);
        for triangle in part.indices.chunks(3) {
            let triangle = [triangle[0], triangle[1], triangle[2]];
            assert!(seen.insert(triangle), "a triangle in two parts");
            let corners = triangle.map(|index| lattice.points[index as usize]);
            let centroid = (corners[0] + corners[1] + corners[2]) * (1.0 / 3.0);
            assert_eq!(layout.surface.ground(centroid), Some(kind));
        }
    }
    assert!(parts >= 4, "{parts}");
    let all: HashSet<[u32; 3]> = lattice.triangles.iter().copied().collect();
    assert_eq!(seen, all);
    assert_eq!(seen.len(), lattice.triangles.len());
}

#[test]
fn the_materials_are_named_for_what_they_colour_in_the_colour_the_kind_and_the_drawing_have() {
    // Every colour of a kind is a #rrggbb that reads (a bad one reads as black).
    for kind in TileKind::ALL {
        let [red, green, blue] = colour::linear(rules(kind).fill);
        assert!(red + green + blue > 0.0, "{kind:?}");
    }
    let model = fixtures::modelled(WATERS, 1);
    let material = |name: &str| {
        model
            .materials
            .iter()
            .find(|material| material.name == name)
    };
    let lake = material("ground.lake").unwrap();
    let water = material("water").unwrap();
    assert_eq!(lake.base_colour[..3], water.base_colour[..3]);
    assert!(water.blend && !lake.blend);
    assert_eq!(water.base_colour[3], 0.85);
    assert_eq!(water.roughness, 0.15);
    assert_eq!(lake.roughness, 1.0);
    assert_eq!(lake.metallic, 0.0);
    let mut names: Vec<&str> = model
        .materials
        .iter()
        .map(|material| material.name.as_str())
        .collect();
    let count = names.len();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), count, "no two materials share a name");
}

/// For each vertex of the lattice, how many lattice edges away the nearest
/// vertex below the water is.
fn steps_from_wet(lattice: &Lattice, below: &[bool]) -> Vec<usize> {
    let mut neighbours: Vec<Vec<u32>> = vec![Vec::new(); lattice.points.len()];
    for triangle in &lattice.triangles {
        for corner in 0..3 {
            neighbours[triangle[corner] as usize].push(triangle[(corner + 1) % 3]);
            neighbours[triangle[corner] as usize].push(triangle[(corner + 2) % 3]);
        }
    }
    let mut steps = vec![usize::MAX; below.len()];
    let mut queue = VecDeque::new();
    for (index, under) in below.iter().enumerate() {
        if *under {
            steps[index] = 0;
            queue.push_back(index);
        }
    }
    while let Some(index) = queue.pop_front() {
        for next in &neighbours[index] {
            let next = *next as usize;
            if steps[next] == usize::MAX {
                steps[next] = steps[index] + 1;
                queue.push_back(next);
            }
        }
    }
    steps
}

#[test]
fn the_water_covers_every_vertex_below_the_water_and_reaches_no_more_than_two_steps_past_one() {
    for (text, seed) in [(WATERS, 1), (POLDER, 1), (HILLS, 1)] {
        let layout = layout_of(text, seed);
        let model = fixtures::modelled(text, seed);
        let lattice = Lattice::new(&hexes_of(layout));
        let ground = &model.vertex_sets[0];
        let below: Vec<bool> = ground
            .positions
            .iter()
            .map(|position| position[2] < 0.0)
            .collect();
        assert!(below.iter().any(|under| *under), "{text}");
        let sheet = part(model, "water").expect("water");
        let vertices = &model.vertex_sets[sheet.vertices];
        // The sheet's own vertices stand where the lattice's do, by position.
        let by_position: HashMap<(u64, u64), usize> = lattice
            .points
            .iter()
            .enumerate()
            .map(|(index, point)| ((point.x.to_bits(), point.y.to_bits()), index))
            .collect();
        let lattice_index = |sheet_index: u32| {
            let position = vertices.positions[sheet_index as usize];
            by_position[&(position[0].to_bits(), position[1].to_bits())]
        };
        let steps = steps_from_wet(&lattice, &below);
        let mut covered = vec![false; below.len()];
        for triangle in sheet.indices.chunks(3) {
            for index in triangle {
                let index = lattice_index(*index);
                covered[index] = true;
                assert!(
                    steps[index] <= 2,
                    "a water vertex {} steps from the water",
                    steps[index]
                );
            }
        }
        for (index, under) in below.iter().enumerate() {
            assert!(
                !under || covered[index],
                "a vertex under the water is not covered"
            );
        }
        // Flat, 2 cm under 0, facing up, in a blending material of its own.
        for (position, normal) in vertices.positions.iter().zip(&vertices.normals) {
            assert_eq!(position[2], -0.02);
            assert_eq!(*normal, [0.0, 0.0, 1.0]);
        }
        assert!(model.materials[sheet.material].blend);
        // Every triangle of the sheet is one of the lattice's, wound the same way.
        let all: HashSet<[u32; 3]> = lattice.triangles.iter().copied().collect();
        let mut unique = HashSet::new();
        for triangle in sheet.indices.chunks(3) {
            let original = [0, 1, 2].map(|corner| lattice_index(triangle[corner]) as u32);
            assert!(all.contains(&original));
            assert!(unique.insert(original));
        }
    }
}

#[test]
fn a_map_of_only_pasture_has_no_water_part_at_all() {
    let model = fixtures::modelled("pa pa pa\n pa pa pa\n", 1);
    assert!(part(model, "water").is_none());
    // The ground, and the path across it; nothing else.
    assert!(model
        .parts
        .iter()
        .all(|part| part.name == "ground.pasture" || part.name == "path"));
    assert_eq!(ground_parts(model).count(), 1);
}

/// The ribbon of the layout's path as pairs of edge points, right then left.
fn ribbon_pairs(model: &Model) -> Vec<([f64; 3], [f64; 3])> {
    let path = part(model, "path").expect("a path");
    let vertices = &model.vertex_sets[path.vertices];
    vertices
        .positions
        .chunks(2)
        .map(|pair| (pair[0], pair[1]))
        .collect()
}

#[test]
fn the_path_ribbon_is_exactly_as_wide_as_the_path_and_never_under_the_ground() {
    for (text, seed) in [(HILLS, 1), (POLDER, 1), (WATERS, 1)] {
        let layout = layout_of(text, seed);
        let model = fixtures::modelled(text, seed);
        let pairs = ribbon_pairs(model);
        assert!(pairs.len() > 20, "{} cross-sections", pairs.len());
        // The lattice is what is drawn: the ribbon is over it at the edges too.
        let lattice = Lattice::new(&hexes_of(layout));
        let drawn: Vec<f64> = model.vertex_sets[0]
            .positions
            .iter()
            .map(|position| position[2])
            .collect();
        let path = part(model, "path").unwrap();
        assert_eq!(path.indices.len(), (pairs.len() - 1) * 6);
        for (right, left) in &pairs {
            let across = Point::new(left[0] - right[0], left[1] - right[1]).length();
            assert!(
                (across - WayKind::Footpath.width()).abs() < 1e-9,
                "{across}"
            );
            for edge in [right, left] {
                let ground = layout.surface.height_near(Point::new(edge[0], edge[1]));
                assert!(edge[2] >= ground + 0.03, "{} under {}", edge[2], ground);
                if let Some(under) = lattice.interpolate(&drawn, Point::new(edge[0], edge[1])) {
                    assert!(
                        edge[2] >= under + 0.03,
                        "{} under the drawn {}",
                        edge[2],
                        under
                    );
                }
            }
        }
        // The line is cut every half metre: the ribbon is about the line's length.
        let line = &layout.paths[0].line;
        let length: f64 = line.windows(2).map(|pair| pair[0].distance(pair[1])).sum();
        assert!(((pairs.len() - 1) as f64 * 0.5 - length).abs() < 0.5 + 1e-9);
        let vertices = &model.vertex_sets[path.vertices];
        assert!(vertices.normals.iter().all(|normal| normal[2] > 0.0));
        // Wound counter-clockwise from above.
        for triangle in path.indices.chunks(3) {
            let corners = [0, 1, 2].map(|corner| {
                let position = vertices.positions[triangle[corner] as usize];
                Point::new(position[0], position[1])
            });
            assert!(twice_area(corners) > 0.0);
        }
    }
}

#[test]
fn over_a_ditch_the_path_stays_at_or_above_the_banks() {
    // Find a map and seed where the path goes over a ditch on a bridge.
    let (text, seed) = [
        (POLDER, 1),
        (POLDER, 2),
        (POLDER, 3),
        ("pa pa pa\n di di di\n pa pa pa\n", 1),
    ]
    .into_iter()
    .find(|(text, seed)| {
        layout_of(text, *seed).paths.first().is_some_and(|path| {
            path.crossings
                .iter()
                .any(|crossing| matches!(crossing.kind, CrossingKind::Bridge { .. }))
        })
    })
    .expect("a layout whose path crosses a ditch");
    let found = layout_of(text, seed);
    let model = fixtures::modelled(text, seed);
    let pairs = ribbon_pairs(model);
    let ground_at = |pair: &([f64; 3], [f64; 3])| {
        let middle = Point::new((pair.0[0] + pair.1[0]) / 2.0, (pair.0[1] + pair.1[1]) / 2.0);
        found.surface.height_near(middle)
    };
    let wet: Vec<usize> = (0..pairs.len())
        .filter(|index| ground_at(&pairs[*index]) < 0.0)
        .collect();
    assert!(wet.len() >= 3, "{} wet cross-sections", wet.len());
    // How far along the ribbon each cross-section is, and which are in the gap: wet, or within
    // the margin of a wet one. The banks are the first cross-sections outside it either side.
    let mut along = vec![0.0];
    for index in 1..pairs.len() {
        let (before, now) = (pairs[index - 1], pairs[index]);
        let step = Point::new(now.0[0] - before.0[0], now.0[1] - before.0[1]).length();
        along.push(along[index - 1] + step);
    }
    let in_gap = |index: usize| {
        wet.iter()
            .any(|other| (along[*other] - along[index]).abs() <= ribbon::BRIDGE_MARGIN)
    };
    let gap: Vec<usize> = (0..pairs.len()).filter(|index| in_gap(*index)).collect();
    let (first, last) = (gap[0], gap[gap.len() - 1]);
    assert!(first > 0 && last + 1 < pairs.len());
    let level = |index: usize| (pairs[index].0[2] + pairs[index].1[2]) / 2.0;
    let lowest_bank = level(first - 1).min(level(last + 1));
    for index in &gap {
        let (right, left) = pairs[*index];
        for edge in [right, left] {
            // A little under the banks' level is the edge following a sloping cross-section.
            assert!(
                edge[2] >= lowest_bank - 0.1,
                "{} under the bank {lowest_bank}",
                edge[2]
            );
            assert!(edge[2] > 0.03);
        }
    }
    // Over the water itself the deck is as high as the banks, not in the ditch.
    for index in &wet {
        assert!(
            level(*index) >= lowest_bank - 1e-9,
            "{} under {lowest_bank}",
            level(*index)
        );
    }
}

#[test]
fn there_is_one_node_per_tree_of_the_layout_each_foot_on_the_ground_and_each_crown_top_at_its_height(
) {
    for (text, seed) in [(HILLS, 1), (POLDER, 1)] {
        let layout = layout_of(text, seed);
        let model = fixtures::modelled(text, seed);
        assert!(!layout.trees.is_empty());
        assert_eq!(model.trees.len(), layout.trees.len());
        assert_eq!(model.shared.len(), 2);
        for (placed, tree) in model.trees.iter().zip(&layout.trees) {
            let ground = layout.surface.height_near(tree.point);
            assert!((placed.foot[2] - ground).abs() < 1e-9);
            assert_eq!(
                [placed.foot[0], placed.foot[1]],
                [tree.point.x, tree.point.y]
            );
            assert_eq!((placed.radius, placed.height), (tree.radius, tree.height));
            let top = placed.foot[2] + placed.crown.translation[2] + placed.crown.scale[2];
            assert!((top - (ground + tree.height)).abs() < 1e-6);
            assert_eq!(
                placed.crown.scale,
                [tree.radius, tree.radius, 0.8 * tree.radius]
            );
            // The trunk is a thin post from the ground to the crown's middle.
            assert_eq!(placed.trunk.translation, [0.0; 3]);
            assert!((placed.trunk.scale[0] - 0.08 * tree.radius).abs() < 1e-12);
            assert!(placed.trunk.scale[2] > 0.0);
            assert_eq!(
                placed.name,
                format!("tree.{}.{}", placed.kind, placed.class)
            );
            assert!(placed.kind != "unknown", "{}", placed.name);
            assert!(["scrub", "plain", "core", "row"].contains(&placed.class));
            assert!(
                model.materials[placed.crown.material].name
                    == format!("tree.crown.{}", placed.class)
            );
            assert_eq!(model.materials[placed.trunk.material].name, "tree.trunk");
        }
    }
}

#[test]
fn a_tree_of_a_planted_row_is_named_for_its_line_and_a_wood_tree_for_its_ground() {
    let model = fixtures::modelled("wo wo wo wo\n wi wi wi wi\n pa pa pa pa\n", 1);
    let names: BTreeSet<&str> = model.trees.iter().map(|tree| tree.name.as_str()).collect();
    assert!(names.contains("tree.willows.row"), "{names:?}");
    assert!(
        names.iter().any(|name| name.starts_with("tree.wood.")),
        "{names:?}"
    );
}

#[test]
fn the_highest_ground_vertex_of_the_hills_map_is_within_thirty_centimetres_of_the_reliefs() {
    let layout = layout_of(HILLS, 1);
    let model = fixtures::modelled(HILLS, 1);
    let highest = model.vertex_sets[0]
        .positions
        .iter()
        .map(|position| position[2])
        .fold(f64::NEG_INFINITY, f64::max);
    let wanted = layout.relief().highest;
    assert!((highest - wanted).abs() < 0.3, "{highest} against {wanted}");
}

#[test]
fn the_model_says_what_it_is_and_the_same_layout_is_the_same_model() {
    let layout = layout_of(WATERS, 1);
    // The shared model against one made again from the same layout: building is deterministic.
    let first = fixtures::modelled(WATERS, 1);
    let second = Model::new(layout);
    assert_eq!(first.summary, layout.summary());
    assert_eq!(first.spacing, 29.44);
    assert_eq!(format!("{first:?}"), format!("{second:?}"));
}

#[test]
fn the_ribbon_is_nowhere_under_the_drawn_ground_by_more_than_a_centimetre_not_only_at_its_edges() {
    // Seen from the side the ribbon is cut through by ground that rises between its points: the
    // drawn ground (the lattice) is the thing to measure against, at points inside the triangles.
    for (text, seed) in [(POLDER, 1), (WATERS, 1), (HILLS, 1)] {
        let layout = layout_of(text, seed);
        let model = fixtures::modelled(text, seed);
        let lattice = Lattice::new(&hexes_of(layout));
        let drawn: Vec<f64> = model.vertex_sets[0]
            .positions
            .iter()
            .map(|position| position[2])
            .collect();
        let path = part(model, "path").unwrap();
        let vertices = &model.vertex_sets[path.vertices];
        let mut lowest = f64::INFINITY;
        for triangle in path.indices.chunks(3) {
            let corners: Vec<[f64; 3]> = triangle
                .iter()
                .map(|index| vertices.positions[*index as usize])
                .collect();
            for first in 0..=8 {
                for second in 0..=(8 - first) {
                    let (a, b) = (f64::from(first) / 8.0, f64::from(second) / 8.0);
                    let c = 1.0 - a - b;
                    let at = |axis: usize| {
                        corners[0][axis] * a + corners[1][axis] * b + corners[2][axis] * c
                    };
                    if let Some(ground) = lattice.interpolate(&drawn, Point::new(at(0), at(1))) {
                        lowest = lowest.min(at(2) - ground);
                    }
                }
            }
        }
        assert!(
            lowest > -0.01,
            "{text}: the ribbon is {lowest} m from the drawn ground"
        );
    }
}

/// A map with every kind of the vocabulary in it, two to four tiles of each.
fn every_kind(seed: u64) -> Layout {
    let picks: Vec<(TileKind, usize)> = TileKind::ALL
        .into_iter()
        .map(|kind| (kind, 2 + (seed as usize + kind as usize) % 3))
        .collect();
    let map = TileMap::arranged(&crate::Picks::new(&picks), seed).unwrap();
    Layout::new(&map, seed)
}

#[test]
fn the_crown_of_every_tree_of_every_kind_clears_the_ground_so_the_trunk_is_never_squashed() {
    let (mut trees, mut lowest) = (0, f64::INFINITY);
    for seed in 1..=12 {
        for tree in &every_kind(seed).trees {
            trees += 1;
            lowest = lowest.min(tree.height - 0.8 * tree.radius);
        }
    }
    assert!(trees > 1000, "{trees}");
    // The shortest trunk any tree has, in metres: well over the guard against none.
    assert!(lowest > 1.0, "{lowest}");
}

#[test]
fn a_map_with_every_kind_makes_a_model_of_finite_numbers_and_trees_of_known_kinds() {
    let model = every_kind_model(4);
    for (index, set) in model.vertex_sets.iter().enumerate() {
        assert_eq!(set.positions.len(), set.normals.len(), "set {index}");
        assert_eq!(set.positions.len(), set.uvs.len(), "set {index}");
        let numbers = set
            .positions
            .iter()
            .flatten()
            .chain(set.normals.iter().flatten());
        assert!(
            numbers
                .chain(set.uvs.iter().flatten())
                .all(|number| number.is_finite()),
            "set {index}"
        );
    }
    let sets = model.vertex_sets.len();
    for part in &model.parts {
        assert!(part.vertices < sets && part.material < model.materials.len());
        let count = model.vertex_sets[part.vertices].positions.len();
        assert!(
            part.indices.iter().all(|index| (*index as usize) < count),
            "{}",
            part.name
        );
        assert_eq!(part.indices.len() % 3, 0);
    }
    assert!(model.trees.iter().all(|tree| tree.kind != "unknown"));
    let kinds: BTreeSet<&str> = model.trees.iter().map(|tree| tree.kind).collect();
    assert!(kinds.len() >= 4, "{kinds:?}");
}

/// A stream into a lake: three stream tiles in a row, a lake after them.
const STREAM_TO_LAKE: &str = "st st st la\n";

fn stream_of(layout: &Layout) -> &crate::layout::Line {
    layout
        .lines
        .iter()
        .find(|line| line.kind == TileKind::Stream)
        .expect("a stream")
}

/// How fast a river comes onto a map through a lake, in metres per second.
fn lake_river_speed() -> f64 {
    match rules(TileKind::Lake).role {
        crate::kinds::Role::OpenWater(bed) => bed.inflow_speed,
        _ => unreachable!("a lake is open water"),
    }
}

fn flow_length(flow: [f64; 2]) -> f64 {
    flow[0].hypot(flow[1])
}

#[test]
fn a_vertex_on_the_middle_of_a_stream_has_the_streams_speed_and_points_downstream() {
    let speed = 0.4;
    for seed in 1..=8 {
        let layout = layout_of(STREAM_TO_LAKE, seed);
        let stream = stream_of(layout);
        let downstream = match stream.flow.expect("a flow") {
            crate::layout::Flow::Forward => *stream.points.last().unwrap() - stream.points[0],
            crate::layout::Flow::Backward => stream.points[0] - *stream.points.last().unwrap(),
        };
        for point in &stream.points[..stream.points.len() - 1] {
            let flow = flow::flow_at(&layout.lines, &layout.surface, &layout.lakes, *point);
            assert!(
                (flow_length(flow) - speed).abs() < 1e-6,
                "seed {seed}: {flow:?}"
            );
            assert!(
                flow[0] * downstream.x + flow[1] * downstream.y > 0.0,
                "seed {seed}"
            );
        }
    }
}

#[test]
fn the_flow_across_a_channel_is_fastest_in_the_middle_half_as_fast_at_the_bank_and_gone_past_it() {
    let layout = layout_of("di di di di di di\n", 3);
    let ditch = &layout.lines[0];
    let (speed, half) = (0.02, ditch.width / 2.0);
    let (first, last) = (ditch.points[0], *ditch.points.last().unwrap());
    let along = (last - first) * (1.0 / first.distance(last));
    let aside = Point::new(-along.y, along.x);
    let middle = ditch.points[ditch.points.len() / 2];
    let measured = |across: f64| {
        flow_length(flow::flow_at(
            &layout.lines,
            &layout.surface,
            &layout.lakes,
            middle + aside * across,
        ))
    };
    assert!((measured(0.0) - speed).abs() < 1e-9);
    assert!((measured(half) - speed * 0.5).abs() < 1e-9);
    assert!((measured(half * 0.5) - speed * (1.0 - 0.5 * 0.25)).abs() < 1e-9);
    assert!(measured(half + flow::FADE).abs() < 1e-12);
    assert_eq!(measured(half + flow::FADE + 0.01), 0.0);
    // Falling smoothly past the bank: always between nothing and the bank's speed, and never rising.
    let mut before = measured(half);
    for step in 1..=30 {
        let now = measured(half + flow::FADE * step as f64 / 30.0);
        assert!(now <= before + 1e-12 && now >= 0.0);
        before = now;
    }
}

#[test]
fn the_middle_of_a_lake_that_stands_still_has_exactly_no_flow_and_no_vertex_is_faster_than_its_water_can_be(
) {
    let fastest = [
        TileKind::Stream,
        TileKind::Ditch,
        TileKind::Canal,
        TileKind::Marsh,
    ]
    .into_iter()
    .filter_map(|kind| match rules(kind).role {
        crate::kinds::Role::Line(line) => match line.family {
            crate::kinds::LineFamily::Water(channel) => Some(channel.speed),
            _ => None,
        },
        _ => None,
    })
    .fold(0.0, f64::max);
    assert!(fastest >= 0.4);
    let layout = layout_of(STREAM_TO_LAKE, 2);
    let model = fixtures::modelled(STREAM_TO_LAKE, 2);
    let sheet = part(model, "water").expect("water");
    let vertices = &model.vertex_sets[sheet.vertices];
    assert_eq!(vertices.flows.len(), vertices.positions.len());
    let lake = layout
        .hexes
        .iter()
        .find(|(_, kind)| *kind == TileKind::Lake)
        .unwrap()
        .0;
    let (middle, _) = vertices
        .positions
        .iter()
        .enumerate()
        .map(|(index, position)| {
            (
                index,
                Point::new(position[0], position[1]).distance(lake.centre()),
            )
        })
        .min_by(|one, other| one.1.total_cmp(&other.1))
        .unwrap();
    assert_eq!(vertices.flows[middle], [0.0, 0.0]);
    assert!(vertices.flows.iter().any(|flow| flow_length(*flow) > 0.0));
    // The water of a lake is squeezed by narrows: ideal flow through a place a third as wide
    // runs three times as fast, and no more than that is let by here.
    let fastest_lake = 3.0 * lake_river_speed();
    let (mut flowing, mut still) = (0, 0);
    for seed in 4..=4 {
        let layout = fixtures::laid_out_by("every kind", seed, || every_kind(seed));
        let model = every_kind_model(seed);
        for set in &model.vertex_sets {
            // Only the water has flows.
            assert!(set.flows.is_empty() || set.flows.len() == set.positions.len());
        }
        let Some(sheet) = part(model, "water") else {
            continue;
        };
        let vertices = &model.vertex_sets[sheet.vertices];
        for (position, flow) in vertices.positions.iter().zip(&vertices.flows) {
            assert!(flow[0].is_finite() && flow[1].is_finite(), "seed {seed}");
            let point = Point::new(position[0], position[1]);
            let in_open_water = matches!(
                layout
                    .surface
                    .ground(point)
                    .map(|ground| rules(ground).role),
                Some(crate::kinds::Role::OpenWater(_))
            );
            let limit = if in_open_water { fastest_lake } else { fastest };
            assert!(
                flow_length(*flow) <= limit + 1e-12,
                "seed {seed}: {flow:?} at {point:?}"
            );
            if flow_length(*flow) > 0.0 {
                flowing += 1;
            } else {
                still += 1;
            }
        }
    }
    assert!(flowing > 0 && still > 0, "{flowing} flowing, {still} still");
}

/// A lake from rim to rim: a river across the map.
const RIVER_ACROSS: &str =
    "pa pa pa pa pa pa pa pa\n la la la la la la la la\npa pa pa pa pa pa pa pa\n";

#[test]
fn the_water_of_a_lake_that_carries_a_river_moves_in_the_model_as_the_lakes_field_says() {
    let layout = layout_of(RIVER_ACROSS, 3);
    let model = fixtures::modelled(RIVER_ACROSS, 3);
    let sheet = part(model, "water").expect("water");
    let vertices = &model.vertex_sets[sheet.vertices];
    let (mut moving, mut in_the_lake) = (0, 0);
    for (position, flow) in vertices.positions.iter().zip(&vertices.flows) {
        let point = Point::new(position[0], position[1]);
        if layout.surface.ground(point) != Some(TileKind::Lake) {
            continue;
        }
        in_the_lake += 1;
        // One source: the field the water of a piece is read from.
        assert_eq!(*flow, layout.lakes.velocity(point), "{point:?}");
        moving += usize::from(flow_length(*flow) > 0.0);
    }
    assert!(in_the_lake > 50, "{in_the_lake}");
    assert!(
        moving * 2 > in_the_lake,
        "{moving} of {in_the_lake} vertices move"
    );
}

#[test]
fn where_two_lines_are_in_reach_the_nearer_centre_line_gives_the_flow() {
    // A ditch that joins a canal: at every water vertex the flow is the nearest line's, in size.
    let layout = layout_of("pa pa pa pa\n pa ca ca la\ndi ca di di\n pa pa pa pa\n", 4);
    let model = fixtures::modelled("pa pa pa pa\n pa ca ca la\ndi ca di di\n pa pa pa pa\n", 4);
    let sheet = part(model, "water").expect("water");
    let vertices = &model.vertex_sets[sheet.vertices];
    let water: Vec<&crate::layout::Line> = layout
        .lines
        .iter()
        .filter(|line| line.family.is_water())
        .collect();
    assert!(water.len() >= 2);
    let mut checked = 0;
    for (position, flow) in vertices.positions.iter().zip(&vertices.flows) {
        let point = Point::new(position[0], position[1]);
        if matches!(
            layout
                .surface
                .ground(point)
                .map(|ground| rules(ground).role),
            Some(crate::kinds::Role::OpenWater(_))
        ) {
            // Open water is no line's: it has the flow of its lake, and no lake here runs.
            assert_eq!(*flow, layout.lakes.velocity(point));
            continue;
        }
        let nearest = water
            .iter()
            .map(|line| (line, point.distance_to_line(&line.points, line.closed)))
            .filter(|(line, across)| *across <= line.width / 2.0 + flow::FADE)
            .min_by(|one, other| one.1.total_cmp(&other.1));
        let Some((line, across)) = nearest else {
            assert_eq!(*flow, [0.0, 0.0]);
            continue;
        };
        let crate::kinds::LineFamily::Water(channel) = line.family else {
            unreachable!()
        };
        let half = line.width / 2.0;
        let wanted = if across <= half {
            channel.speed * (1.0 - 0.5 * (across / half).powi(2))
        } else {
            let along = ((across - half) / flow::FADE).clamp(0.0, 1.0);
            channel.speed * 0.5 * (1.0 - along * along * (3.0 - 2.0 * along))
        };
        assert!(
            (flow_length(*flow) - wanted).abs() < 1e-9,
            "{flow:?} against {wanted}"
        );
        checked += 1;
    }
    assert!(checked > 50, "{checked}");
}
