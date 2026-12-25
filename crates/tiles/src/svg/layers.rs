//! One function for each layer of the drawing, bottom to top. Each returns the
//! shapes of its layer, in a fixed order, as a group of the sheet (`sheet`); what
//! is written of them is the writers' business.
//!
//! A layer asks the `Drawing` where a point goes on the page and never does
//! the arithmetic of a view itself: a point stands on the ground, at the
//! water level, or at a height of its own.

use std::collections::BTreeSet;

use crate::hex::Hex;
use crate::kinds::{rules, Role, TileKind};
use crate::layout::{Chain, Line, REED_HEIGHT};
use crate::meet::Border;
use crate::point::Point;
use crate::prop::PropKind;

use super::border::{border_drawing, stroke_attributes, tapered, BorderDrawing, BorderStyle};
use super::drawing::Drawing;
use super::format::number;
use super::palette::*;
use super::sheet::{Circle, Group, Paint, Part, PathShape, Shape};
use super::view::View;

/// How much of a layer of water is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Seen {
    /// All of it, as the drawing of the map has it.
    Whole,
    /// The water alone, for the sheet of a consumer that paints its own water
    /// over the drawing (`Pieces::water`): no pattern, no casing and no
    /// outline. Those stay in the drawing, under the consumer's water, as the
    /// bank and the shore.
    WaterOnly,
}

/// The patterns of the kinds that are on the map, defined once. A view that
/// flattens the ground flattens them the same way, so that their rows still
/// run on across tiles.
pub(super) fn defs(kinds: &[TileKind], view: View, others: &str) -> String {
    let mut svg = String::new();
    for kind in kinds {
        let kind_rules = rules(*kind);
        if let Some(pattern) = kind_rules.pattern {
            let mut transform: Vec<String> = view.flattening().into_iter().collect();
            if pattern.rotation != 0.0 {
                transform.push(format!("rotate({})", number(pattern.rotation)));
            }
            let turned = if transform.is_empty() {
                String::new()
            } else {
                format!(" patternTransform=\"{}\"", transform.join(" "))
            };
            svg.push_str(&format!(
                "<pattern id=\"pattern-{}\" patternUnits=\"userSpaceOnUse\" width=\"{}\" height=\"{}\"{turned}>{}</pattern>\n",
                kind_rules.name,
                number(pattern.width),
                number(pattern.height),
                pattern.content
            ));
        }
    }
    svg.push_str(others);
    if svg.is_empty() {
        svg
    } else {
        format!("<defs>\n{svg}</defs>\n")
    }
}

/// The regions of land, or of open water: fill, then the kind's pattern (not
/// for `Seen::WaterOnly`). Land lies on the ground, open water at the water level.
pub(super) fn regions(drawing: &Drawing, open_water: bool, seen: Seen) -> Option<Group> {
    let mut shapes = Vec::new();
    for (place, region) in drawing.layout.regions.iter().enumerate() {
        if matches!(rules(region.ground).role, Role::OpenWater(_)) != open_water {
            continue;
        }
        let parts: Vec<Part> = region
            .rings
            .iter()
            .map(|ring| {
                let outline = if open_water {
                    drawing.line_at(ring, 0.0)
                } else {
                    drawing.line_on_ground(ring, true, 0.0)
                };
                Part::line(outline, true)
            })
            .collect();
        let region_rules = rules(region.ground);
        // a salt marsh (a marsh on a shore of the sea, or a slufter) is salt meadow, grazed grass and no reed, though its
        // ground is a marsh's: a pasture's fill with no marsh pattern; a slufter's sand plain and the drifts of sea
        // lavender are the shading's (`shading.rs`)
        let salt = drawing.layout.surface.is_a_salt_marsh(place);
        let patterned = region_rules.pattern.is_some() && seen == Seen::Whole && !salt;
        let pattern_parts = if patterned { parts.clone() } else { Vec::new() };
        // a region of bulbs is grass where it is no planted field, on the bank of its ditches and the foot of its
        // dikes: a pasture's, as the map app grows it there; its fields are drawn over it (`bulb_fields`)
        let fill = if region.ground == TileKind::Bulbs || salt {
            rules(TileKind::Pasture).fill
        } else {
            region_rules.fill
        };
        shapes.push(PathShape::shape(
            format!(
                "fill=\"{fill}\" fill-rule=\"evenodd\" stroke=\"{fill}\" stroke-width=\"{}\" stroke-linejoin=\"round\"",
                number(OUTLINE_WIDTH),
            ),
            Paint::Filled,
            parts,
        ));
        if patterned {
            shapes.push(PathShape::patterned(
                format!(
                    "fill=\"url(#pattern-{})\" fill-rule=\"evenodd\" stroke=\"none\"",
                    region_rules.name
                ),
                region.ground,
                pattern_parts,
            ));
        }
    }
    if !open_water {
        shapes.extend(bulb_fields(drawing));
    }
    Group::bare(shapes)
}

/// The fields of bulbs as the layout lays them (`BulbFields::drawn`): each its outline in bare soil, the headland,
/// and over it its planted beds, each its colour, along the field's own way. One path for the soil and one for
/// each colour.
fn bulb_fields(drawing: &Drawing) -> Vec<Shape> {
    let fields = drawing.layout.bulb_fields().drawn();
    if fields.is_empty() {
        return Vec::new();
    }
    let beds = TileKind::Bulbs.beds().expect("a bulb field lies in beds");
    let hex = |[red, green, blue]: [u8; 3]| format!("#{red:02x}{green:02x}{blue:02x}");
    let filled = |colour: [u8; 3], parts: Vec<Part>| {
        PathShape::shape(
            format!(
                "fill=\"{}\" fill-rule=\"evenodd\" stroke=\"none\"",
                hex(colour)
            ),
            Paint::Filled,
            parts,
        )
    };
    let soil: Vec<Part> = fields
        .iter()
        .flat_map(|field| &field.outline)
        .map(|ring| Part::line(drawing.line_on_ground(ring, true, 0.0), true))
        .collect();
    let mut shapes = vec![filled(beds.soil, soil)];
    for (index, colour) in beds.colours.iter().enumerate() {
        let parts: Vec<Part> = fields
            .iter()
            .flat_map(|field| &field.beds)
            .filter(|(_, count)| count.rem_euclid(beds.colours.len() as i64) as usize == index)
            .map(|(corners, _)| Part::line(drawing.line_on_ground(corners, true, 0.0), true))
            .collect();
        if !parts.is_empty() {
            shapes.push(filled(*colour, parts));
        }
    }
    shapes
}

/// The contours on land, or those below the water, each at its own level: the
/// ordinary lines in one thin path and the index lines (every fourth level, bar
/// the foot line), heavier and more opaque, in another over it. The half-way
/// lines are not here: only some stretches of them are drawn (`Annotations`).
pub(super) fn contours(drawing: &Drawing, below_water: bool) -> Option<Group> {
    let (colour, light_opacity, heavy_opacity) = if below_water {
        (
            CONTOUR_WATER,
            CONTOUR_WATER_OPACITY,
            CONTOUR_INDEX_WATER_OPACITY,
        )
    } else {
        (
            CONTOUR_LAND,
            CONTOUR_LAND_OPACITY,
            CONTOUR_INDEX_LAND_OPACITY,
        )
    };
    let mut shapes = Vec::new();
    for (index, width, opacity) in [
        (false, CONTOUR_WIDTH, light_opacity),
        (true, CONTOUR_INDEX_WIDTH, heavy_opacity),
    ] {
        let parts: Vec<Part> = drawing
            .layout
            .relief()
            .contours
            .iter()
            .filter(|contour| {
                !contour.is_halfway()
                    && contour.below_water() == below_water
                    && contour.is_index() == index
            })
            .map(|contour| {
                Part::line(
                    drawing.line_at(&contour.points, contour.level),
                    contour.closed,
                )
            })
            .collect();
        if parts.is_empty() {
            continue;
        }
        shapes.push(PathShape::shape(
            format!(
                "fill=\"none\" stroke=\"{colour}\" stroke-width=\"{}\" stroke-opacity=\"{}\" stroke-linejoin=\"round\"",
                number(width),
                number(opacity)
            ),
            Paint::Line,
            parts,
        ));
    }
    Group::clipped(shapes)
}

/// Dikes: a wide body with round ends, then a narrow crest, which is the
/// height of the line. A dike that runs off the map ends flat at the rim.
pub(super) fn dikes(drawing: &Drawing) -> Option<Group> {
    let mut shapes = Vec::new();
    let dikes = || {
        drawing
            .layout
            .lines
            .iter()
            .filter(|line| line.family.is_raised())
    };
    for (colour, width_of) in [(DIKE_BODY, None), (DIKE_CREST, Some(DIKE_CREST_WIDTH))] {
        for line in dikes() {
            shapes.push(round_stroke(
                colour,
                width_of.unwrap_or(line.width),
                Part::line(on_the_ground(drawing, line), line.closed),
            ));
        }
    }
    Group::clipped(shapes)
}

/// Planted lanes: a pale track with a slightly darker edge.
pub(super) fn lanes(drawing: &Drawing) -> Option<Group> {
    let mut shapes = Vec::new();
    for (colour, extra) in [(LANE_EDGE, 2.0 * OUTLINE_WIDTH), (LANE_FILL, 0.0)] {
        for line in drawing
            .layout
            .lines
            .iter()
            .filter(|line| line.family.row().is_some())
        {
            shapes.push(round_stroke(
                colour,
                line.width + extra,
                Part::line(on_the_ground(drawing, line), line.closed),
            ));
        }
    }
    Group::clipped(shapes)
}

/// A line in `colour`, `width` metres wide, with round caps and joins.
fn round_stroke(colour: &str, width: f64, part: Part) -> Shape {
    PathShape::shape(
        format!(
            "fill=\"none\" stroke=\"{colour}\" stroke-width=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"",
            number(width)
        ),
        Paint::Line,
        vec![part],
    )
}

fn on_the_ground(drawing: &Drawing, line: &Line) -> Vec<Point> {
    drawing.line_on_ground(&line.points, line.closed, 0.0)
}

/// Water lines, the widest first so that a narrow one lies over it: every
/// casing (not for `Seen::WaterOnly`), then every fill. They lie at the water
/// level, and one that runs off the map ends flat at the rim.
pub(super) fn water_lines(drawing: &Drawing, seen: Seen) -> Option<Group> {
    let mut water: Vec<&Line> = drawing
        .layout
        .lines
        .iter()
        .filter(|line| line.family.is_water())
        .collect();
    water.sort_by(|first, second| second.width.total_cmp(&first.width));
    let mut shapes = Vec::new();
    for (colour, extra) in [(OUTLINE, 2.0 * OUTLINE_WIDTH), (WATER_FILL, 0.0)] {
        if seen == Seen::WaterOnly && colour == OUTLINE {
            continue;
        }
        for line in &water {
            shapes.push(round_stroke(
                colour,
                line.width + extra,
                Part::line(drawing.line_at(&line.points, 0.0), line.closed),
            ));
        }
    }
    Group::clipped(shapes)
}

/// A faint grid of the hexes.
pub(super) fn hex_grid(drawing: &Drawing) -> Option<Group> {
    let shapes = drawing
        .layout
        .hexes
        .iter()
        .map(|(hex, _)| {
            PathShape::shape(
                format!(
                    "fill=\"none\" stroke=\"{OUTLINE}\" stroke-width=\"0.15\" stroke-dasharray=\"1 1\" opacity=\"0.3\""
                ),
                Paint::Dashed,
                vec![Part::line(
                    drawing.line_on_ground(&hex.corner_points(), true, 0.0),
                    true,
                )],
            )
        })
        .collect();
    Group::bare(shapes)
}

/// The rim: every hex edge with no hex on its other side.
pub(super) fn rim(drawing: &Drawing) -> Option<Group> {
    let present: BTreeSet<Hex> = drawing.layout.hexes.iter().map(|(hex, _)| *hex).collect();
    let mut shapes = Vec::new();
    for (hex, _) in &drawing.layout.hexes {
        let corners = hex.corner_points();
        for direction in 0..6 {
            if !present.contains(&hex.neighbour(direction)) {
                let edge = [corners[direction], corners[(direction + 1) % 6]];
                shapes.push(PathShape::shape(
                    format!(
                        "fill=\"none\" stroke=\"{OUTLINE}\" stroke-width=\"{}\" stroke-linecap=\"round\"",
                        number(OUTLINE_WIDTH)
                    ),
                    Paint::Line,
                    vec![Part::line(
                        drawing.line_on_ground(&edge, false, 0.0),
                        false,
                    )],
                ));
            }
        }
    }
    Group::bare(shapes)
}

/// A border with something on it: a thin dark line, then what stands there.
/// A line-borne chain has nothing drawn: the line is the border. A plant that
/// stands (a hedge, scrub, alders) is drawn in a view that shows height as it
/// stands: once on the ground in a darker tone, and once lifted by its height,
/// with the tone between where the two do not meet.
pub(super) fn borders(drawing: &Drawing) -> Option<Group> {
    let mut shapes = Vec::new();
    for (place, chain) in drawing.layout.chains.iter().enumerate() {
        let border = match chain.border {
            // a slufter's mouth is the sea's sand, so where it meets the sea the shore is a beach's, not a marsh's mud
            Some(Border::Mud) if borders_a_slufter(drawing, &chain.line) => Some(Border::Beach),
            // alders do not stand in salt water: on a shore of the sea a wood has none (`height/tidal.rs`); up a
            // river, where the tide moves fresh water, they do
            Some(Border::Alders) if drawing.layout.surface.is_a_salt_shore(place) => None,
            border => border,
        };
        let Some(drawing_of) = border.and_then(border_drawing) else {
            continue;
        };
        // Where a line of water runs into the water this chain is the shore of, there is no bank
        // across the water that comes in: the chain is drawn in the pieces that are left.
        let drawn = Drawn::of(drawing, &chain.line, chain.closed);
        shapes.push(PathShape::shape(
            format!(
                "fill=\"none\" stroke=\"{OUTLINE}\" stroke-width=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"",
                number(OUTLINE_WIDTH)
            ),
            Paint::Line,
            drawn.parts(drawing, 0.0),
        ));
        let BorderDrawing::Stroke(style) = drawing_of else {
            continue;
        };
        let standing = border
            .and_then(Border::standing_height)
            .filter(|_| drawing.view.shows_height());
        let Some(height) = standing else {
            shapes.extend(border_shape(
                drawing,
                chain,
                &drawn,
                &style,
                style.colour,
                0.0,
            ));
            continue;
        };
        // Strokes lifted by less than their own width run into each other; a
        // taller plant gets the tone of its base between them, so no gap shows.
        let across = drawing.view.project(Point::default(), height).y;
        let between = ((across / style.width).ceil() as usize).saturating_sub(1);
        let base = darkened(style.colour, BASE_SHADE);
        for step in 0..=between {
            let above = height * step as f64 / (between + 1) as f64;
            shapes.extend(border_shape(drawing, chain, &drawn, &style, &base, above));
        }
        shapes.extend(border_shape(
            drawing,
            chain,
            &drawn,
            &style,
            style.colour,
            height,
        ));
    }
    Group::bare(shapes)
}

/// Whether the chain along `line` has a slufter's floor on one side (`Surface::in_a_slufter`), asked a metre
/// to each side of the middle of its longest stretch.
fn borders_a_slufter(drawing: &Drawing, line: &[Point]) -> bool {
    let Some(longest) = line.windows(2).max_by(|one, other| {
        one[0]
            .distance(one[1])
            .total_cmp(&other[0].distance(other[1]))
    }) else {
        return false;
    };
    let (from, to) = (longest[0], longest[1]);
    let length = from.distance(to);
    if length == 0.0 {
        return false;
    }
    let middle = (from + to) * 0.5;
    let side = Point::new(-(to.y - from.y) / length, (to.x - from.x) / length);
    [middle + side, middle - side]
        .into_iter()
        .any(|point| drawing.layout.surface.in_a_slufter(point))
}

/// A line as it is drawn: whole, or in the pieces that are left when the water of the lines that
/// run into the water it borders is taken out of it.
struct Drawn {
    pieces: Vec<Vec<Point>>,
    closed: bool,
}

impl Drawn {
    fn of(drawing: &Drawing, points: &[Point], closed: bool) -> Drawn {
        match drawing
            .layout
            .surface
            .without_arriving_water(points, closed)
        {
            Some(pieces) => Drawn {
                pieces,
                closed: false,
            },
            None => Drawn {
                pieces: vec![points.to_vec()],
                closed,
            },
        }
    }

    /// The parts of a path along it, `above` metres over the ground.
    fn parts(&self, drawing: &Drawing, above: f64) -> Vec<Part> {
        self.pieces
            .iter()
            .map(|piece| {
                Part::line(
                    drawing.line_on_ground(piece, self.closed, above),
                    self.closed,
                )
            })
            .collect()
    }
}

/// One drawing of the border of a chain in `colour`, `above` metres over the
/// ground; none for a ribbon of no length.
fn border_shape(
    drawing: &Drawing,
    chain: &Chain,
    drawn: &Drawn,
    style: &BorderStyle,
    colour: &str,
    above: f64,
) -> Option<Shape> {
    if style.tapers() && !chain.closed {
        let outlines: Vec<Vec<Point>> = drawn
            .pieces
            .iter()
            .map(|piece| tapered(piece, style.width))
            .filter(|outline| !outline.is_empty())
            .collect();
        if outlines.is_empty() {
            return None;
        }
        Some(PathShape::shape(
            format!("fill=\"{colour}\""),
            Paint::Filled,
            outlines
                .iter()
                .map(|outline| Part::line(drawing.line_on_ground(outline, true, above), true))
                .collect(),
        ))
    } else {
        Some(PathShape::shape(
            stroke_attributes(style, colour),
            if style.dash.is_some() {
                Paint::Dashed
            } else {
                Paint::Line
            },
            drawn.parts(drawing, above),
        ))
    }
}

/// Ponds, then the pools of bogs and the puddles of damp meadows, each with the
/// thin outline (not for `Seen::WaterOnly`). A pond lies at the water level. A pool is perched on the
/// ground and follows it: each point of its outline is at the ground's height
/// there, not at the height of the pool's middle, which on a slope floated the
/// high side of the pool up to the 0.3 m the placement allows over the ground
/// (a fifth of a metre on the page tilted) and sank the low side.
pub(super) fn pools(drawing: &Drawing, seen: Seen) -> Option<Group> {
    let layout = drawing.layout;
    let mut shapes = Vec::new();
    for (pool, perched) in layout
        .ponds
        .iter()
        .map(|pond| (pond, false))
        .chain(layout.pools.iter().map(|pool| (pool, true)))
    {
        let source = rules(pool.source);
        let fill = source.pools.map_or(source.fill, |pools| pools.fill);
        let outline = if perched {
            drawing.line_on_ground(&pool.outline, true, 0.0)
        } else {
            drawing.line_at(&pool.outline, 0.0)
        };
        // Where a line of water runs into a pond there is no bank across the water that comes in:
        // the outline is drawn in the pieces that are left, and the fill is a shape of its own.
        let arrivals = if perched || seen == Seen::WaterOnly {
            None
        } else {
            layout.surface.without_arriving_water(&pool.outline, true)
        };
        if let Some(pieces) = arrivals {
            shapes.push(PathShape::shape(
                format!("fill=\"{fill}\" stroke=\"none\""),
                Paint::Filled,
                vec![Part::line(outline, true)],
            ));
            shapes.push(PathShape::shape(
                format!(
                    "fill=\"none\" stroke=\"{OUTLINE}\" stroke-width=\"{}\" stroke-linejoin=\"round\"",
                    number(OUTLINE_WIDTH)
                ),
                Paint::Line,
                pieces
                    .iter()
                    .map(|piece| Part::line(drawing.line_at(piece, 0.0), false))
                    .collect(),
            ));
            continue;
        }
        let attributes = match seen {
            Seen::Whole => format!(
                "fill=\"{fill}\" stroke=\"{OUTLINE}\" stroke-width=\"{}\" stroke-linejoin=\"round\"",
                number(OUTLINE_WIDTH)
            ),
            Seen::WaterOnly => format!("fill=\"{fill}\""),
        };
        shapes.push(PathShape::shape(
            attributes,
            Paint::Filled,
            vec![Part::line(outline, true)],
        ));
    }
    Group::bare(shapes)
}

/// The drifts of plants, heather on the heaths, marram and dune grass on the dunes: a soft patch each in its plant's
/// colour (`DRIFT_FILLS`), the whole of every drift of a plant as one shape and their inner parts as a second
/// over it, on the ground (in a view that shows height, at its height). One shape of many outlines writes its
/// colour once, not once a drift, and where drifts overlap it is filled once, not darker.
pub(super) fn drifts(drawing: &Drawing) -> Option<Group> {
    const POINTS: usize = 16;
    let shapes: Vec<_> = DRIFT_FILLS
        .iter()
        .flat_map(|(plant, fill)| {
            let of_the_plant: Vec<_> = drawing
                .layout
                .drifts
                .iter()
                .filter(|drift| drift.plant() == *plant)
                .collect();
            let shapes = if of_the_plant.is_empty() {
                Vec::new()
            } else {
                [1.0, DRIFT_INNER].to_vec()
            };
            shapes.into_iter().map(move |share| {
                let outlines = of_the_plant
                    .iter()
                    .map(|drift| {
                        let outline = (0..POINTS)
                            .map(|step| {
                                let angle = step as f64 / POINTS as f64 * std::f64::consts::TAU;
                                let (east, north) = drift.edge_point(angle, share);
                                let point = Point::new(east, north);
                                let height = if drawing.view.shows_height() {
                                    drawing.ground_height(point)
                                } else {
                                    0.0
                                };
                                drawing.at(point, height)
                            })
                            .collect();
                        // in the shortest relative data: a drift has many points and no use for more
                        Part::relative(outline)
                    })
                    .collect();
                PathShape::shape(
                    format!(
                        "fill=\"{fill}\" fill-opacity=\"{}\" stroke=\"none\"",
                        number(DRIFT_OPACITY)
                    ),
                    Paint::Filled,
                    outlines,
                )
            })
        })
        .collect();
    if shapes.is_empty() {
        return None;
    }
    Group::clipped(shapes)
}

/// Clumps of reeds: from above a dot, in a view that shows height a short
/// upright stroke from the ground up.
pub(super) fn reeds(drawing: &Drawing) -> Option<Group> {
    if drawing.view.shows_height() {
        let strokes: Vec<Part> = drawing
            .layout
            .reeds
            .iter()
            .map(|reed| {
                let ground = drawing.ground_height(*reed);
                let foot = drawing.at(*reed, ground);
                let top = drawing.at(*reed, ground + REED_HEIGHT);
                Part::line(vec![foot, top], false)
            })
            .collect();
        if strokes.is_empty() {
            return None;
        }
        return Group::clipped(vec![PathShape::shape(
            format!(
                "fill=\"none\" stroke=\"{REED_EDGE}\" stroke-width=\"0.45\" stroke-linecap=\"round\""
            ),
            Paint::Line,
            strokes,
        )]);
    }
    let shapes = drawing
        .layout
        .reeds
        .iter()
        .map(|reed| {
            Circle::shape(
                drawing.at(*reed, 0.0),
                0.7,
                format!(
                    "r=\"0.7\" fill=\"{REED_FILL}\" stroke=\"{REED_EDGE}\" stroke-width=\"0.15\""
                ),
            )
        })
        .collect();
    Group::clipped(shapes)
}

/// How far along `line` the point of it nearest `to` is, and how far off `to` is.
fn nearest_along(line: &[Point], to: Point) -> (f64, f64) {
    let (mut far, mut nearest) = (0.0, (0.0, f64::INFINITY));
    for pair in line.windows(2) {
        let way = pair[1] - pair[0];
        let length = way.length();
        let share = if length > 0.0 {
            (((to - pair[0]).x * way.x + (to - pair[0]).y * way.y) / (length * length))
                .clamp(0.0, 1.0)
        } else {
            0.0
        };
        let off = to.distance(pair[0] + way * share);
        if off < nearest.1 {
            nearest = (far + length * share, off);
        }
        far += length;
    }
    nearest
}

/// The stretches of a path's line that are on no bridge: a bridge's model is the path there (`Pieces::props`),
/// and the water under it stays water. What lies between a bridge's two ends along the line is on it, however
/// the line bends over the water, and so is what lies close along the deck.
fn off_bridges(line: &[Point], bridges: &[(Point, Point)]) -> Vec<Vec<Point>> {
    // how near a bridge's middle line a path's point is on it: a track's ruts run a metre off it
    const BESIDE: f64 = 1.8;
    // how far in from a bridge's ends the path still runs, so that it meets the deck
    const ONTO: f64 = 0.3;
    const STEP: f64 = 0.25;
    let spans: Vec<(f64, f64)> = bridges
        .iter()
        .filter_map(|(from, to)| {
            let [first, second] = [*from, *to].map(|end| nearest_along(line, end));
            let (low, high) = (first.0.min(second.0), first.0.max(second.0));
            // a line that comes by both ends a long way apart goes round, not over
            (first.1 < BESIDE && second.1 < BESIDE && high - low < 1.5 * from.distance(*to) + 2.0)
                .then_some((low + ONTO, high - ONTO))
        })
        .collect();
    let on_bridge = |point: Point, far: f64| {
        spans
            .iter()
            .any(|(low, high)| (*low..=*high).contains(&far))
            || bridges.iter().any(|(from, to)| {
                let along = *to - *from;
                let length = along.length();
                let on = ((point.x - from.x) * along.x + (point.y - from.y) * along.y) / length;
                (ONTO..=length - ONTO).contains(&on)
                    && point.distance_to_segment(*from, *to) < BESIDE
            })
    };
    let near = |from: Point, to: Point, far: f64| {
        let next = far + from.distance(to);
        spans.iter().any(|(low, high)| next >= *low && far <= *high)
            || bridges.iter().any(|(start, end)| {
                let middle = (*start + *end) * 0.5;
                middle.distance_to_segment(from, to) < start.distance(*end) / 2.0 + BESIDE
            })
    };
    let mut stretches: Vec<Vec<Point>> = Vec::new();
    let mut open: Vec<Point> = Vec::new();
    let mut far = 0.0;
    for (index, point) in line.iter().enumerate() {
        if index > 0 {
            let before = line[index - 1];
            let length = before.distance(*point);
            if near(before, *point, far) {
                let steps = (length / STEP).ceil().max(1.0) as usize;
                for step in 1..steps {
                    let share = step as f64 / steps as f64;
                    let between = before + (*point - before) * share;
                    if on_bridge(between, far + length * share) {
                        stretches.push(std::mem::take(&mut open));
                    } else {
                        open.push(between);
                    }
                }
            }
            far += length;
        }
        if on_bridge(*point, far) {
            stretches.push(std::mem::take(&mut open));
        } else {
            open.push(*point);
        }
    }
    stretches.push(open);
    stretches.retain(|stretch| stretch.len() > 1);
    stretches
}

/// Every path, the generated one and the drawn ways, each as wide as it is: the edges of all of them
/// first and the fills over them, so that where two paths meet the edge of neither shows across
/// the other.
pub(super) fn path(drawing: &Drawing) -> Option<Group> {
    // a footpath is bare earth across its width; a track is its two ruts, the ground between them and
    // along them its field's, with a thinner edge than a path's
    let bridges: Vec<(Point, Point)> = drawing
        .layout
        .props()
        .iter()
        .filter(|prop| matches!(prop.kind(), PropKind::Bridge | PropKind::PlankBridge))
        .map(|prop| {
            let [from, to] = [prop.from(), prop.to()].map(|(east, north)| Point::new(east, north));
            (from, to)
        })
        .collect();
    let mut lines: Vec<(f64, f64, Vec<Point>)> = Vec::new();
    for path in &drawing.layout.paths {
        let (width, edge, ways) = match (path.kind.ruts(), path.ruts()) {
            (Some(ruts), Some(lines_of_ruts)) => (ruts.width, ruts.edge, lines_of_ruts.to_vec()),
            _ => (path.width(), OUTLINE_WIDTH, vec![path.line.clone()]),
        };
        for way in ways {
            for dry in off_bridges(&way, &bridges) {
                lines.push((width, edge, drawing.line_on_ground(&dry, false, 0.0)));
            }
        }
    }
    let edges = lines.iter().map(|(width, edge, points)| {
        round_stroke(
            PATH_EDGE,
            width + 2.0 * edge,
            Part::line(points.clone(), false),
        )
    });
    let fills = lines.iter().map(|(width, _, points)| {
        round_stroke(PATH_FILL, *width, Part::line(points.clone(), false))
    });
    Group::clipped(edges.chain(fills).collect())
}
