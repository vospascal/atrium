//! The water of a piece of ground: what a consumer needs to paint living water
//! over the piece's drawing (`Pieces::water`).
//!
//! The piece's drawing shows the water as a painter does, flat, with its bank
//! and shore lines. A consumer that moves and shines its own water needs three
//! more things: where the water is, how deep, and which way it moves. This holds
//! them: the water alone as an SVG of the same square, what the drawing draws over
//! the water (bridges, reeds, banks) to put back on top of it, and a grid of samples laid
//! on the grid of `Heights`, each with the depth of the water there, which water
//! it is, and its flow.
//!
//! Depth is read from the same samples the heights are, so it is the depth the
//! contours below the water and the tint of the lake are made from. The flow is
//! the one the 3D model gives the vertices of its water (`flow`). Both are known
//! only where a sample is: a ditch narrower than a metre may fall between two.

use std::fmt::{self, Debug, Write};
use std::sync::Arc;

use crate::flow;
use crate::heights::{grid_of, Heights};
use crate::kinds::{rules, LineFamily, Role, TileKind, TIDE_RANGE_METRES};
use crate::layout::TRICKLE;
use crate::layout::{Circulation, LakeField, Layout, Line, Origin, Pool, SeaCurrent};
use crate::piece::Piece;
use crate::point::Point;

/// A kind of water of the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WaterKind {
    /// Open water of the sea kind.
    Sea,
    /// Open water of the lake kind.
    Lake,
    /// The pond of a pond tile.
    Pond,
    /// A water line of the stream kind.
    Stream,
    /// A water line of the ditch kind.
    Ditch,
    /// A water line of the canal kind.
    Canal,
    /// A tidal creek that a marsh grows.
    Creek,
    /// The sea's water over the floor of a slufter, the marsh behind a zwin, where it lies under high water: it
    /// comes in at high tide and is gone at low tide, and lies still, as the waves break on the sand of the
    /// slufter's mouth.
    Slufter,
}

/// The water of a piece of ground: its drawing alone, and for each sample of the
/// grid of `Heights` how deep the water is, which water it is and which way it
/// moves.
///
/// A sample has water exactly where its depth is more than 0, and then it has a
/// kind. Where two waters overlap, the open water wins over a pond and a pond
/// over a water line: a ditch that runs into a lake is the lake where it is
/// under it, as the bed of the lake is. Between water lines the nearest wins,
/// as it does for the flow.
#[derive(Debug, Clone, PartialEq)]
pub struct Water {
    svg: String,
    over_svg: String,
    /// Row by row from the north side, like `Heights`.
    depths: Vec<f32>,
    kinds: Vec<Option<WaterKind>>,
    /// Which samples are outside the map.
    outside: Vec<bool>,
    /// East and north, in metres per second.
    flows: Vec<[f32; 2]>,
    /// How much of the tide's fall reaches each sample, from 0 to 1.
    tides: Vec<f32>,
    /// How far below high water the water falls at most at each sample, in metres.
    falls: Vec<f32>,
    /// How shallow the bed was that the sea's water went over between each two of `UPSTREAM_AGES`
    /// seconds ago, in metres at high water; infinite where it did not come over the beach then (not NaN,
    /// which would make a water unequal to itself).
    upstream: Vec<[f32; 2]>,
    /// What the sea's current at each sample is made of (`SeaCurrent`), or nothing at all where no sample has
    /// any: most pieces, which hold no beach's sea.
    currents: Vec<SeaCurrent>,
    /// A print of what the samples were read from at the piece itself (`Read`).
    read: u64,
}

/// What the samples of a piece's water are read from that is of the whole map and not of the
/// piece: with a piece's own `Read` and its grounds, everything `Water::over` asks the layout.
#[derive(Debug, Clone)]
pub(crate) struct Sources {
    /// The sea's current: the flow of a sample of sea, and where its water came from.
    currents: Option<Arc<Circulation>>,
    /// The lakes' fields: the flow of a sample of a lake.
    lakes: Vec<Arc<LakeField>>,
    /// Prints of what the tide at a sample of sea and at a sample of a lake is read from
    /// (`Surface::tide_prints`).
    tides: (u64, u64),
}

impl Sources {
    /// Those of `layout`.
    pub(crate) fn of(layout: &Layout) -> Sources {
        Sources {
            currents: layout.currents_shared(),
            lakes: layout.lakes.fields().to_vec(),
            tides: layout.surface.tide_prints(),
        }
    }

    /// The lakes' fields that reach into the square of `piece`, in order: the others give its
    /// samples no flow.
    fn lakes_over(&self, piece: Piece) -> impl Iterator<Item = &Arc<LakeField>> {
        let (east, north) = piece.corner();
        let low = Point::new(east, north - Piece::SIDE);
        let high = Point::new(east + Piece::SIDE, north);
        self.lakes
            .iter()
            .filter(move |field| field.reaches(low, high))
    }
}

/// A number made of the bytes `Debug` writes, with no text kept.
struct Print(u64);

impl Print {
    const START: u64 = 0xcbf2_9ce4_8422_2325;

    fn mix(&mut self, bits: u64) {
        self.0 = (self.0 ^ bits).wrapping_mul(0x0000_0100_0000_01b3);
    }

    /// Everything `value` prints as, which names every part of it and tells two numbers apart
    /// when their bits differ.
    fn take(&mut self, value: &impl Debug) {
        write!(self, "{value:?}").expect("a print takes any text");
    }
}

impl Write for Print {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        for byte in text.bytes() {
            self.mix(u64::from(byte));
        }
        Ok(())
    }
}

/// What the water of a piece is read from at the piece itself: which of its samples are outside
/// the map, which are wet (the sample, where it is and how deep its bed), and the ponds and water
/// lines that can reach those; and a print of all of it.
struct Read<'a> {
    outside: Vec<bool>,
    wet: Vec<(usize, Point, f64)>,
    near: Near<'a>,
    print: u64,
    /// Whether every wet sample is where the piece's grid of grounds has its sample, to the bit
    /// (`Grounds::over`): then the ground under each is the one noted there. The pieces along the
    /// line north 0 with water on it are not: their corner is -0.0 and the sample's place 0.0, and
    /// that the ground is the same at both is not for this to say, so their water is read again.
    on_the_grounds: bool,
}

impl<'a> Read<'a> {
    fn of(piece: Piece, layout: &'a Layout) -> Read<'a> {
        let samples = &layout.relief().samples;
        let grid = grid_of(piece, samples);
        let (east, north) = piece.corner();
        let count = Heights::ACROSS * Heights::ACROSS;
        let mut outside = vec![false; count];
        // Water is where the bed is under the surface, at 0. The samples outside the map are
        // not water; asking is_inside first keeps the means given to those just past the rim out.
        let mut wet: Vec<(usize, Point, f64)> = Vec::new();
        let mut print = Print(Print::START);
        let mut on_the_grounds = true;
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                let index = row * Heights::ACROSS + column;
                let inside =
                    grid(column, row).filter(|(across, up)| samples.is_inside(*across, *up));
                let Some((across, up)) = inside else {
                    outside[index] = true;
                    // a bed's bits have the sign set, so neither this nor a dry sample's 0 is one
                    print.mix(1);
                    continue;
                };
                let bed = samples.grown(across, up);
                if bed < 0.0 {
                    let point = samples.point(across, up);
                    on_the_grounds &= point.x.to_bits()
                        == (east + column as f64 * Heights::STEP).to_bits()
                        && point.y.to_bits() == (north - row as f64 * Heights::STEP).to_bits();
                    print.mix(bed.to_bits());
                    wet.push((index, point, -bed));
                } else {
                    print.mix(0);
                }
            }
        }
        let near = if wet.is_empty() {
            Near {
                ponds: Vec::new(),
                lines: Vec::new(),
            }
        } else {
            Near::of(layout, wet.iter().map(|(_, point, _)| *point))
        };
        print.take(&near.ponds);
        print.take(&near.lines);
        Read {
            outside,
            wet,
            near,
            print: print.0,
            on_the_grounds,
        }
    }
}

impl Water {
    /// The piece's water alone, as an SVG of the same square and `viewBox` as
    /// `Pieces::svg`, and transparent where there is none. It has the open
    /// water with its tint, the water of the lines and the ponds and pools with
    /// their tint, in the colours and the order of the drawing; and nothing
    /// else: not the pattern of the sea, the casing of a line, the outline of a
    /// pond, the contours, the chevrons, the reeds, the bridges or the labels.
    pub fn svg(&self) -> &str {
        &self.svg
    }

    /// What the drawing draws over the water of this piece, as an SVG of the same square and
    /// `viewBox`, transparent elsewhere: a consumer that paints its own water over `svg()`
    /// draws this on top again. It has the rim, the borders (banks included), the reeds, the
    /// path, the bridges and gates, and the labels, in the drawing's colours and order; and
    /// not the signs on the water that the consumer's water replaces: the contours below the
    /// water, the hex grid, the chevrons of the flow and the pattern of the sea.
    pub fn over_svg(&self) -> &str {
        &self.over_svg
    }

    /// How deep the water is at the sample `column` from the west side and
    /// `row` from the north side, in metres below its surface: 0 on land, outside
    /// the map and beyond the last column or row. It is minus the height the
    /// relief has there, so for a water line it is only as deep as the samples
    /// know it, and a scattered pool, which the relief does not know, has none.
    pub fn depth(&self, column: usize, row: usize) -> f32 {
        Self::index(column, row).map_or(0.0, |index| self.depths[index])
    }

    /// Which way the water moves at a sample, in metres per second east and
    /// north; (0, 0) where it is still: on land, in a lake, a pond or the sea,
    /// and beyond the last column or row.
    pub fn flow(&self, column: usize, row: usize) -> (f32, f32) {
        Self::index(column, row).map_or((0.0, 0.0), |index| {
            let [east, north] = self.flows[index];
            (east, north)
        })
    }

    /// How much of the tide's fall reaches a sample, from 0 to 1: all of it in the sea and over a slufter's
    /// floor, in a river up from its mouth less the farther up, to none 250 m up; none in any other water, on land and
    /// beyond the last column or row. The water is drawn at high water: at low water the sea and the
    /// river's mouth stand the tide's range times this lower.
    pub fn tide(&self, column: usize, row: usize) -> f32 {
        Self::index(column, row).map_or(0.0, |index| self.tides[index])
    }

    /// How far below high water the water at a sample falls at most, in metres, however low the
    /// tide: the tide's range (`TIDE_RANGE_METRES`), or less in a groove a stream runs down over the
    /// sea's sand, which keeps the stream's water when the tide is out.
    pub fn fall_at_most(&self, column: usize, row: usize) -> f32 {
        Self::index(column, row).map_or(TIDE_RANGE_METRES as f32, |index| self.falls[index])
    }

    /// How shallow the bed was, at its shallowest, that the sea's water at a sample went over between
    /// each two of `UPSTREAM_AGES` seconds ago, in metres below high water, following the current a
    /// beach's waves drive back (`None` for a window it did not come over the beach in, and for every
    /// other water). Where the bed was shallow the waves broke, and the current carries their foam.
    pub fn upstream(&self, column: usize, row: usize) -> [Option<f32>; 2] {
        Self::index(column, row).map_or([None; 2], |index| {
            self.upstream[index].map(|depth| depth.is_finite().then_some(depth))
        })
    }

    /// What the sea's current at a sample is made of, for the consumer's tide and sea (`SeaCurrent`): all of it
    /// nothing where no sandy beach's waves drive the sea, in every other water, on land and beyond the last
    /// column or row. `flow` is its square current at the middle tide.
    pub fn sea_current(&self, column: usize, row: usize) -> SeaCurrent {
        Self::index(column, row)
            .and_then(|index| self.currents.get(index).copied())
            .unwrap_or_default()
    }

    /// Which water is at a sample, or `None` where there is none: on land,
    /// outside the map and beyond the last column or row.
    pub fn kind(&self, column: usize, row: usize) -> Option<WaterKind> {
        Self::index(column, row).and_then(|index| self.kinds[index])
    }

    /// Whether a sample is outside the map: past its rim, where there is neither land nor
    /// water, and beyond the last column or row. A water that reaches the rim runs on past it,
    /// so a sample with no water beside one with water is a bank only if it is inside the map.
    /// A sample just outside the map can have a height (`Heights::at`) and is outside all the same.
    pub fn is_outside(&self, column: usize, row: usize) -> bool {
        Self::index(column, row).is_none_or(|index| self.outside[index])
    }

    fn index(column: usize, row: usize) -> Option<usize> {
        (column < Heights::ACROSS && row < Heights::ACROSS).then(|| row * Heights::ACROSS + column)
    }

    /// How many bytes the water holds: its two drawings' text and its samples.
    pub(crate) fn held_bytes(&self) -> usize {
        self.svg.capacity()
            + self.over_svg.capacity()
            + std::mem::size_of_val(self.depths.as_slice())
            + std::mem::size_of_val(self.kinds.as_slice())
            + std::mem::size_of_val(self.outside.as_slice())
            + std::mem::size_of_val(self.flows.as_slice())
            + std::mem::size_of_val(self.tides.as_slice())
            + std::mem::size_of_val(self.falls.as_slice())
            + std::mem::size_of_val(self.upstream.as_slice())
            + std::mem::size_of_val(self.currents.as_slice())
    }

    /// The water over `piece`, with `svg` as its drawing and `over_svg` as what is drawn over it,
    /// read from `layout`.
    pub(crate) fn over(piece: Piece, svg: String, over_svg: String, layout: &Layout) -> Water {
        Water::read(svg, over_svg, layout, Read::of(piece, layout))
    }

    /// The water with those drawings whose samples are read from `layout` as `read` says.
    fn read(svg: String, over_svg: String, layout: &Layout, read: Read) -> Water {
        let Read {
            outside,
            wet,
            near,
            print,
            ..
        } = read;
        let count = Heights::ACROSS * Heights::ACROSS;
        let mut water = Water {
            svg,
            over_svg,
            depths: vec![0.0; count],
            kinds: vec![None; count],
            outside,
            flows: vec![[0.0; 2]; count],
            tides: vec![0.0; count],
            falls: vec![TIDE_RANGE_METRES as f32; count],
            upstream: vec![[f32::INFINITY; 2]; count],
            currents: Vec::new(),
            read: print,
        };
        for (index, point, depth) in wet {
            let Some((kind, flow, line)) = near.kind_at(layout, point) else {
                continue;
            };
            water.depths[index] = depth as f32;
            water.kinds[index] = Some(kind);
            water.flows[index] = [flow[0] as f32, flow[1] as f32];
            water.tides[index] = match kind {
                WaterKind::Sea | WaterKind::Lake => {
                    layout.surface.tide_share(point, kind == WaterKind::Sea) as f32
                }
                WaterKind::Slufter => 1.0,
                // the tide runs up a line from where it ends in tidal water, and the line's water falls with it
                // to a trickle over the floor of its channel (`height/tidal.rs`)
                WaterKind::Stream | WaterKind::Ditch | WaterKind::Canal | WaterKind::Creek => {
                    let Some(line) = line else {
                        unreachable!("the water of a line is found by its line")
                    };
                    let share = layout.surface.line_tide_share(line, point);
                    if share > 0.0 {
                        if let LineFamily::Water(channel) = line.family {
                            water.falls[index] = (channel.depth - TRICKLE).max(0.0) as f32;
                        }
                    }
                    share as f32
                }
                WaterKind::Pond => 0.0,
            };
            // a groove over the sea's sand keeps a stream's water (the river's lake has its own level)
            if kind == WaterKind::Sea {
                water.falls[index] = layout.surface.fall_at_most(point, depth) as f32;
                if flow != [0.0, 0.0] {
                    water.upstream[index] = layout
                        .sea_upstream(point)
                        .map(|depth| depth.map_or(f32::INFINITY, |depth| depth as f32));
                }
                let current = layout.sea_current(point);
                if current != SeaCurrent::default() {
                    if water.currents.is_empty() {
                        water.currents = vec![SeaCurrent::default(); count];
                    }
                    water.currents[index] = current;
                }
            }
        }
        water
    }

    /// This water, of `piece`, as it is on `layout`, a layout of another ground on which it is drawn
    /// as it was (the same text): its samples are taken as they are when all they are read from is
    /// the same, and read again when not. `same_grounds` says whether the piece's grounds are what
    /// they were, `before` is what the samples were read from of the whole map and `now` what they
    /// would be. With the water comes whether its samples were taken.
    ///
    /// A sample is read from its bed and from the ponds and lines near it (`Read`, whose print is
    /// kept), from the ground under it (the piece's grounds, sample for sample), and then by its
    /// kind: a sample of sea from the current, the beach and the carved channels, a sample of a
    /// lake from the lakes' fields over the piece and the mouth's borders. With the first three the
    /// same every sample has the kind it had, so the kinds this water holds say which of the rest
    /// it asks. Reading is 4 ms a piece of sea, most of it how far the tide falls (the nearest of
    /// the beach's shores, for every sample), and after an edit inland nothing of it has changed.
    pub(crate) fn read_again(
        &self,
        piece: Piece,
        layout: &Layout,
        same_grounds: bool,
        (before, now): (&Sources, &Sources),
    ) -> (Water, bool) {
        let read = Read::of(piece, layout);
        let has = |kind: WaterKind| self.kinds.contains(&Some(kind));
        let same_current = match (&before.currents, &now.currents) {
            (Some(before), Some(now)) => Arc::ptr_eq(before, now),
            (None, None) => true,
            _ => false,
        };
        let same_sea = || before.tides.0 == now.tides.0 && same_current;
        let same_lakes = || {
            let (before_over, now_over): (Vec<_>, Vec<_>) = (
                before.lakes_over(piece).collect(),
                now.lakes_over(piece).collect(),
            );
            before.tides.1 == now.tides.1
                && before_over.len() == now_over.len()
                && before_over
                    .iter()
                    .zip(&now_over)
                    .all(|(before, now)| Arc::ptr_eq(before, now))
        };
        if same_grounds
            && read.on_the_grounds
            && read.print == self.read
            && (!has(WaterKind::Sea) || same_sea())
            && (!has(WaterKind::Lake) || same_lakes())
            // the tide's share up a line is read from where it ends in tidal water (`Surface::tide_prints`)
            && (![WaterKind::Stream, WaterKind::Ditch, WaterKind::Canal, WaterKind::Creek]
                .into_iter()
                .any(has)
                || before.tides.1 == now.tides.1)
        {
            return (self.clone(), true);
        }
        let again = Water::read(self.svg.clone(), self.over_svg.clone(), layout, read);
        (again, false)
    }

    /// `hash` with this water mixed in, its drawing and its samples, for a
    /// piece's fingerprint.
    pub(crate) fn mixed_into(&self, hash: u64) -> u64 {
        let mix = |hash: u64, bits: u64| (hash ^ bits).wrapping_mul(0x0000_0100_0000_01b3);
        let hash = self
            .svg
            .bytes()
            .chain(self.over_svg.bytes())
            .fold(hash, |hash, byte| mix(hash, u64::from(byte)));
        let hash = self
            .depths
            .iter()
            .fold(hash, |hash, depth| mix(hash, u64::from(depth.to_bits())));
        let hash = self.kinds.iter().fold(hash, |hash, kind| {
            mix(hash, kind.map_or(0, |kind| kind as u64 + 1))
        });
        let hash = self.flows.iter().flatten().fold(hash, |hash, component| {
            mix(hash, u64::from(component.to_bits()))
        });
        let currents = self.currents.iter().flat_map(|current| {
            current
                .square
                .iter()
                .chain(current.angled.iter().flatten())
                .flatten()
        });
        self.tides
            .iter()
            .chain(&self.falls)
            .chain(self.upstream.iter().flatten())
            .chain(currents)
            .fold(hash, |hash, value| mix(hash, u64::from(value.to_bits())))
    }
}

/// The ponds and the water lines that can reach the wet samples of one piece:
/// the flow function looks at every segment of every line it is given, so it is
/// given these and no others.
struct Near<'a> {
    ponds: Vec<&'a Pool>,
    lines: Vec<&'a Line>,
}

impl<'a> Near<'a> {
    /// What can reach any of `points`.
    fn of(layout: &'a Layout, points: impl Iterator<Item = Point>) -> Near<'a> {
        let (low, high) = bounds(points);
        // Whether a box with `reach` metres round it touches the box of the points.
        let reaches = |inner_low: Point, inner_high: Point, reach: f64| {
            inner_low.x - reach <= high.x
                && inner_high.x + reach >= low.x
                && inner_low.y - reach <= high.y
                && inner_high.y + reach >= low.y
        };
        let ponds = layout
            .ponds
            .iter()
            .filter(|pond| reaches(pond.centre, pond.centre, pond.reach()))
            .collect();
        let lines = layout
            .lines
            .iter()
            .filter(|line| line.family.is_water() && line.flow.is_some())
            .filter(|line| {
                let (inner_low, inner_high) = bounds(line.points.iter().copied());
                reaches(inner_low, inner_high, line.width / 2.0 + flow::FADE)
            })
            .collect();
        Near { ponds, lines }
    }

    /// Which water is at `point` and which way it moves, with the line it is of if it is a line's, or `None`
    /// where nothing names it.
    fn kind_at(
        &self,
        layout: &Layout,
        point: Point,
    ) -> Option<(WaterKind, [f64; 2], Option<&'a Line>)> {
        if let Some(Role::OpenWater(bed)) = layout
            .surface
            .ground(point)
            .map(|ground| rules(ground).role)
        {
            // The sea runs only along a beach's trough and out through its muis; a lake has the flow
            // its field gives, nothing where it stands still.
            return Some(if bed.sea {
                (WaterKind::Sea, layout.sea_flow(point), None)
            } else {
                (WaterKind::Lake, layout.lakes.velocity(point), None)
            });
        }
        if self.ponds.iter().any(|pond| pond.contains(point)) {
            return Some((WaterKind::Pond, [0.0, 0.0], None));
        }
        let Some(reach) = flow::reaching(self.lines.iter().copied(), point) else {
            // the floor of a slufter under high water is the sea's, still: it comes in over it at high tide
            return layout.surface.in_a_slufter(point).then_some((
                WaterKind::Slufter,
                [0.0, 0.0],
                None,
            ));
        };
        let kind = match (reach.line.origin, reach.line.kind) {
            (Origin::Creek, _) => WaterKind::Creek,
            (Origin::Tiles, TileKind::Stream) => WaterKind::Stream,
            (Origin::Tiles, TileKind::Ditch) => WaterKind::Ditch,
            (Origin::Tiles, TileKind::Canal) => WaterKind::Canal,
            (Origin::Tiles, other) => {
                unreachable!("a water line is a stream, a ditch or a canal, not {other:?}")
            }
        };
        Some((kind, reach.flow(), Some(reach.line)))
    }
}

/// The lowest and the highest corner of the box round `points`.
fn bounds(points: impl Iterator<Item = Point>) -> (Point, Point) {
    points.fold(
        (
            Point::new(f64::INFINITY, f64::INFINITY),
            Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
        ),
        |(low, high), point| {
            (
                Point::new(low.x.min(point.x), low.y.min(point.y)),
                Point::new(high.x.max(point.x), high.y.max(point.y)),
            )
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::laid_out;

    /// A piece of a map with a lake, a stream and a pond, and its water.
    fn some_water() -> Water {
        let layout = laid_out("la la st st po\n la la st st po\n", 3);
        let pieces = layout.pieces();
        let piece = pieces
            .fingerprints()
            .map(|(piece, _)| piece)
            .find(|piece| pieces.water(*piece).is_some())
            .expect("a piece with water");
        pieces.water(piece).expect("water").clone()
    }

    #[test]
    fn water_that_differs_in_its_drawing_depth_kind_or_flow_gives_another_fingerprint() {
        let water = some_water();
        assert_eq!(water.mixed_into(5), water.clone().mixed_into(5));
        assert_ne!(water.mixed_into(5), water.mixed_into(6));
        let wet = water
            .kinds
            .iter()
            .position(Option::is_some)
            .expect("a wet sample");
        let mut other = water.clone();
        other.svg.push(' ');
        assert_ne!(water.mixed_into(5), other.mixed_into(5));
        let mut other = water.clone();
        other.over_svg.push(' ');
        assert_ne!(water.mixed_into(5), other.mixed_into(5));
        let mut other = water.clone();
        other.depths[wet] += 0.5;
        assert_ne!(water.mixed_into(5), other.mixed_into(5));
        let mut other = water.clone();
        other.kinds[wet] = Some(WaterKind::Creek);
        assert_ne!(water.mixed_into(5), other.mixed_into(5));
        let mut other = water.clone();
        other.flows[wet][0] += 0.1;
        assert_ne!(water.mixed_into(5), other.mixed_into(5));
    }
}
