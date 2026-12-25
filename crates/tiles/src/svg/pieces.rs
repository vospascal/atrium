//! The top view cut into pieces of ground, each written as a drawing of its own.
//!
//! The map app places one tile at a time. Writing the whole drawing again for
//! each change, and reading it, costs seconds on a big map; most of it is
//! unchanged. A piece is a square of ground fixed to the world (`Piece`), so a
//! change to a tile changes only the pieces it reaches, and a consumer that
//! compares the pieces' fingerprints reads and draws only those.
//!
//! A piece is made from the same sheet as the whole drawing (`sheet`): every
//! shape that reaches into the square grown by the margin (`margin`), in the
//! same order, the groups round them as they are in the whole. A shape that lies
//! wholly inside the grown square is written as the whole drawing writes it, a
//! filled or closed one that crosses it is cut to it as a polygon, an open line
//! into the stretches inside, and a dashed line is kept whole so that no dash
//! moves. A piece has no paper: the consumer clears to the colour.

use std::collections::{BTreeMap, BTreeSet};

use crate::drift::Drift;
use crate::grounds::Grounds;
use crate::heights::Heights;
use crate::kinds::TileKind;
use crate::landmark::{Landmark, LandmarkKind};
use crate::layout::{CurrentTides, Layout, Pool};
use crate::parallel::in_parallel;
use crate::piece::Piece;
use crate::point::Point;
use crate::prop::Prop;
use crate::standing::StandingTree;
use crate::steps::Clock;
use crate::stretch::Stretch;
use crate::water::{Sources, Water};

use super::annotations::OfGround;
use super::by_piece::ByPiece;
use super::cut::{line_in, polygon_in, Window};
use super::format::{number, path_data};
use super::layers::defs;
use super::outline::clip_definition;
use super::palette::{rgb, TRUNK};
use super::shading::{self, definition_over};
use super::sheet::{DataStyle, Group, Paint, Part, PathShape, Shape, Sheet, Wrap};
use super::tree;
use super::view::View;
use super::whole::{closing, opening};

/// The side of a piece in pixels: four to the metre.
const PIXELS: f64 = 512.0;

/// The top view of a layout cut into pieces of ground, each written as an SVG
/// of its own, with a fingerprint to tell whether it changed.
#[derive(Debug)]
pub struct Pieces {
    /// The pieces that have anything in them, in order (row, then column).
    entries: Vec<Entry>,
    /// The number of the ground of the layout they were cut of (`Layout::ground_id`).
    ground: u64,
    /// The tides the sea's current of their water was solved at.
    current_tides: CurrentTides,
    /// The days since a storm their map says.
    days_since_storm: Option<u32>,
    /// What they were cut with that the next pieces take again.
    carried: Carried,
    /// How many pieces took their text from the earlier pieces and were not written.
    #[cfg(test)]
    pub(crate) taken: usize,
    /// How many of those took the samples of their water too.
    #[cfg(test)]
    pub(crate) waters_taken: usize,
}

/// What pieces are cut with that the next pieces take again: the shading and the notes on the
/// same ground, and what the water was read from, to say whether it is the same on another.
#[derive(Debug)]
pub(super) struct Carried {
    /// The shading, and a print of the pools it was made with (`pools_print`): on the same ground
    /// it is taken whole when the pools are the same, and else by runs of rows (`shading::Kept`).
    pub(super) shading: (u64, shading::Kept),
    /// What of the notes is of the ground alone.
    pub(super) notes: OfGround,
    /// What the water's samples were read from that is of the whole map.
    pub(super) sources: Sources,
}

#[derive(Debug)]
struct Entry {
    piece: Piece,
    svg: String,
    heights: Heights,
    /// The kind of ground under each sample of the heights.
    grounds: Grounds,
    /// The trees whose foot is on the piece, in the layout's order.
    trees: Vec<StandingTree>,
    /// The clumps of reeds within `Pieces::REED_MARGIN` of the piece's square, in the layout's order.
    reeds: Vec<(f64, f64)>,
    /// The drifts of heather, marram and dune grass that reach the piece's square, in the layout's order.
    drifts: Vec<Drift>,
    /// What stands on the piece drawn from a model of its own: the beach posts, the lighthouse.
    landmarks: Vec<Landmark>,
    /// The fences, gates, stiles, bridges and posts whose middle is on the piece, in the layout's order.
    props: Vec<Prop>,
    /// The stretches of every path that come within `Pieces::PATH_MARGIN` of the piece's square: those
    /// of the generated path first, then those of each drawn way, each from start to end.
    paths: Vec<Stretch>,
    /// The piece's water, or `None` for a piece with no water in it.
    water: Option<Water>,
    fingerprint: u64,
    /// A print of what the drawing and its water gave the piece (`given`): a piece given the same
    /// is written the same, on whatever ground.
    given: u64,
    /// The fingerprint of the drawing's text alone, which a piece taken with its text keeps.
    text: u64,
}

impl Pieces {
    /// The tides the sea's current of their water was solved at, in metres below high water: what a consumer
    /// puts the current together between (`SeaCurrent`, `Water::sea_current`).
    pub fn current_tides(&self) -> CurrentTides {
        self.current_tides
    }

    /// The days since a storm their map says (`TileMap::days_since_storm`): what the sea of their water is
    /// besides the wind's.
    pub fn days_since_storm(&self) -> Option<u32> {
        self.days_since_storm
    }

    /// The shading these pieces were cut with, if they were cut of the ground numbered `ground`
    /// with pools whose print is `pools`.
    pub(super) fn shading(&self, ground: u64, pools: u64) -> Option<&shading::Kept> {
        (self.ground == ground && self.carried.shading.0 == pools)
            .then_some(&self.carried.shading.1)
    }

    /// How many runs of rows of the shading took their strips from the pieces before, and how
    /// many runs there are.
    #[cfg(test)]
    pub(crate) fn shading_runs_taken(&self) -> (usize, usize) {
        let shading = &self.carried.shading.1;
        (shading.runs_taken, shading.runs())
    }

    /// The shading these pieces were cut with, and the number of the ground they were cut of.
    pub(super) fn shading_of_its_ground(&self) -> (&shading::Kept, u64) {
        (&self.carried.shading.1, self.ground)
    }

    /// What of the notes these pieces were cut with is of the ground alone, if they were cut of
    /// the ground numbered `ground`.
    pub(super) fn notes(&self, ground: u64) -> Option<&OfGround> {
        (self.ground == ground).then_some(&self.carried.notes)
    }

    /// The entry of `piece`, if it has one.
    fn entry(&self, piece: Piece) -> Option<&Entry> {
        self.entries
            .binary_search_by_key(&piece, |entry| entry.piece)
            .ok()
            .map(|index| &self.entries[index])
    }

    /// How far outside a piece's square a clump of reeds is still one of its `reeds`, in metres:
    /// so a consumer that grows something round a clump, less wide than this, needs no other piece.
    pub const REED_MARGIN: f64 = 3.0;

    /// How far outside a piece's square a stretch of a path is still one of its `paths`, in metres: more
    /// than half the width of the widest way (a track's 3 m) and its drawn edge, so a consumer that
    /// keeps something off a path needs no other piece.
    pub const PATH_MARGIN: f64 = 2.0;

    /// Every piece the drawing reaches into, in order (row, then column), with its
    /// fingerprint: two pieces with the same fingerprint are the same drawing over the
    /// same heights and grounds with the same trees and the same water on it.
    /// Fingerprints are comparable within one run of the program only.
    pub fn fingerprints(&self) -> impl Iterator<Item = (Piece, u64)> + '_ {
        self.entries
            .iter()
            .map(|entry| (entry.piece, entry.fingerprint))
    }

    /// The SVG of a piece, or `None` where the drawing has nothing. It is a
    /// drawing of its own square: its `viewBox` is the square in the frame of the
    /// top view (a point `east`, `north` is at `(east, -north)`), and it holds
    /// no paper.
    pub fn svg(&self, piece: Piece) -> Option<&str> {
        self.entries
            .binary_search_by_key(&piece, |entry| entry.piece)
            .ok()
            .map(|index| self.entries[index].svg.as_str())
    }

    /// The height of what is seen over a piece, a sample every metre, or `None`
    /// where the drawing has nothing: what lays the piece's drawing over ground
    /// that rises.
    pub fn heights(&self, piece: Piece) -> Option<&Heights> {
        self.entries
            .binary_search_by_key(&piece, |entry| entry.piece)
            .ok()
            .map(|index| &self.entries[index].heights)
    }

    /// The kind of ground under a piece, a sample every metre as the heights have
    /// them, or `None` where the drawing has nothing: what a consumer needs to
    /// know what grows where.
    pub fn grounds(&self, piece: Piece) -> Option<&Grounds> {
        self.entries
            .binary_search_by_key(&piece, |entry| entry.piece)
            .ok()
            .map(|index| &self.entries[index].grounds)
    }

    /// The water of a piece, which a consumer paints its own water over the
    /// drawing with, or `None` where the piece has no water: no shape of water
    /// reaches into it. The piece's drawing (`svg`) shows the water as well and
    /// does not change for it.
    pub fn water(&self, piece: Piece) -> Option<&Water> {
        self.entries
            .binary_search_by_key(&piece, |entry| entry.piece)
            .ok()
            .and_then(|index| self.entries[index].water.as_ref())
    }

    /// The trees that stand on a piece: those whose foot is on it, so every tree
    /// of the map is in one piece. A crown may reach over the side. None where
    /// the drawing has nothing. The piece's drawing does not show them.
    pub fn trees(&self, piece: Piece) -> &[StandingTree] {
        self.entries
            .binary_search_by_key(&piece, |entry| entry.piece)
            .map_or(&[], |index| &self.entries[index].trees)
    }

    /// The clumps of reeds along the water (both sides of a water line, round a pond, along a
    /// shore of reeds) within `REED_MARGIN` of a piece's square, so a clump near a side is one of
    /// both pieces': where each stands, metres east and metres north. The drawing draws each as a
    /// dot, `REED_HEIGHT` tall in a view that shows height.
    pub fn reeds(&self, piece: Piece) -> &[(f64, f64)] {
        self.entries
            .binary_search_by_key(&piece, |entry| entry.piece)
            .map_or(&[], |index| &self.entries[index].reeds)
    }

    /// The drifts of plants that reach a piece's square, heather on the heaths, marram on the dunes and
    /// grey dune grass behind them (a drift's plant says which), so a consumer that grows them where they are needs no other piece. The
    /// drawing draws each as a soft patch of its plant's colour.
    pub fn drifts(&self, piece: Piece) -> &[Drift] {
        self.entry(piece).map_or(&[], |entry| &entry.drifts)
    }

    /// What stands on a piece drawn from a model of its own, whose foot is on the piece, so every one of
    /// the map is in one piece: a beach post (strandpaal) every 250 m along a sandy beach, up the beach
    /// from the high-water line, and the lighthouse on the highest dune behind them. The piece's drawing
    /// does not show them.
    pub fn landmarks(&self, piece: Piece) -> &[Landmark] {
        self.entries
            .binary_search_by_key(&piece, |entry| entry.piece)
            .map_or(&[], |index| &self.entries[index].landmarks)
    }

    /// The timber whose middle is on a piece, so every prop of the map is in one piece: fence posts and
    /// bays, gates, stiles and bridges (`crate::Prop`). The piece's drawing does not show them.
    pub fn props(&self, piece: Piece) -> &[Prop] {
        self.entry(piece).map_or(&[], |entry| &entry.props)
    }

    /// The paths where they come within `PATH_MARGIN` of a piece's square: the stretches of the path the
    /// generator makes, then those of each way drawn on the map, each from one point of the line to the
    /// next (metres east and north) from the path's start to its end, with the width the drawing gives
    /// the path, in the colour of dry earth.
    pub fn paths(&self, piece: Piece) -> &[Stretch] {
        self.entries
            .binary_search_by_key(&piece, |entry| entry.piece)
            .map_or(&[], |index| &self.entries[index].paths)
    }

    /// How many bytes the pieces hold: their drawings' text, their heights and grounds, their
    /// trees, reeds and water, and the shading kept for the next pieces. For a program that says
    /// where its memory is.
    pub fn held_bytes(&self) -> u64 {
        self.entries
            .iter()
            .map(|entry| {
                entry.svg.capacity()
                    + entry.heights.held_bytes()
                    + entry.grounds.held_bytes()
                    + std::mem::size_of_val(entry.trees.as_slice())
                    + std::mem::size_of_val(entry.reeds.as_slice())
                    + std::mem::size_of_val(entry.drifts.as_slice())
                    + std::mem::size_of_val(entry.landmarks.as_slice())
                    + std::mem::size_of_val(entry.props.as_slice())
                    + std::mem::size_of_val(entry.paths.as_slice())
                    + entry.water.as_ref().map_or(0, Water::held_bytes)
            })
            .sum::<usize>() as u64
            + self.shading_bytes()
    }

    /// How many bytes the shading kept for the next pieces holds, its points and its text.
    fn shading_bytes(&self) -> u64 {
        self.carried
            .shading
            .1
            .layers
            .iter()
            .flatten()
            .flat_map(|group| &group.shapes)
            .map(|shape| match shape {
                Shape::Path(path) => {
                    path.attributes.capacity()
                        + path
                            .parts
                            .iter()
                            .map(|part| std::mem::size_of_val(part.points.as_slice()))
                            .sum::<usize>()
                }
                Shape::Circle(circle) => circle.attributes.capacity(),
                Shape::Placed(placed) => placed.text.capacity(),
            })
            .sum::<usize>() as u64
    }
}

/// The round bales of the hay meadows (`hay.rs`), none on or beside a path.
fn hay_bales(rings: &[Vec<Point>], layout: &Layout) -> Vec<Landmark> {
    let (mut low, mut high) = (
        Point::new(f64::INFINITY, f64::INFINITY),
        Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
    );
    for point in rings.iter().flatten() {
        low = Point::new(low.x.min(point.x), low.y.min(point.y));
        high = Point::new(high.x.max(point.x), high.y.max(point.y));
    }
    let on_a_path = |at: Point| {
        layout.paths.iter().any(|walking| {
            walking.line.windows(2).any(|pair| {
                let (from, along) = (pair[0], (pair[1].x - pair[0].x, pair[1].y - pair[0].y));
                let length_squared = (along.0 * along.0 + along.1 * along.1).max(1e-12);
                let share = (((at.x - from.x) * along.0 + (at.y - from.y) * along.1)
                    / length_squared)
                    .clamp(0.0, 1.0);
                (at.x - from.x - share * along.0).hypot(at.y - from.y - share * along.1) < 2.0
            })
        })
    };
    crate::hay::bales(low, high, |at| {
        layout.surface.ground(at) == Some(TileKind::Hay) && !on_a_path(at)
    })
    .into_iter()
    .map(|(at, turn)| Landmark::turned(LandmarkKind::RoundBale, at.x, at.y, turn))
    .collect()
}

/// The sheet cut to pieces on every core, and `water_sheet`, the water of the
/// same drawing alone, cut the same way. `rings` are the rings of the clip path
/// (the map's outline) and `margin` is how far a shape may lie from a piece's
/// square and still go into it. `layout` is what the drawing was made from: its
/// samples are the heights, and its trees are left out of the sheet.
pub(super) fn cut(
    sheet: &Sheet,
    water_sheet: &Sheet,
    rings: &[Vec<Point>],
    margin: f64,
    layout: &Layout,
    (earlier, carried): (Option<&Pieces>, Carried),
    clock: &mut Clock,
) -> Pieces {
    let samples = &layout.relief().samples;
    let mut standing: BTreeMap<Piece, Vec<StandingTree>> = BTreeMap::new();
    for tree in &layout.trees {
        let (crown, outline) = tree::colours(tree.class);
        standing
            .entry(Piece::at(tree.point.x, tree.point.y))
            .or_default()
            .push(StandingTree::new(
                tree,
                rgb(crown),
                rgb(outline),
                rgb(TRUNK),
            ));
    }
    let mut reeds: BTreeMap<Piece, Vec<(f64, f64)>> = BTreeMap::new();
    for reed in &layout.reeds {
        let reach = Pieces::REED_MARGIN;
        let mut reached: Vec<Piece> = [
            (-reach, -reach),
            (reach, -reach),
            (-reach, reach),
            (reach, reach),
        ]
        .into_iter()
        .map(|(east, north)| Piece::at(reed.x + east, reed.y + north))
        .collect();
        reached.sort();
        reached.dedup();
        for piece in reached {
            reeds.entry(piece).or_default().push((reed.x, reed.y));
        }
    }
    let mut drifts: BTreeMap<Piece, Vec<Drift>> = BTreeMap::new();
    for drift in &layout.drifts {
        // every piece the box round it touches: a drift is never longer than its half length out
        let reach = drift.half_length();
        let (south_west, north_east) = (
            Piece::at(drift.east() - reach, drift.north() - reach),
            Piece::at(drift.east() + reach, drift.north() + reach),
        );
        // rows count southward: the north-east corner's piece has the lower row
        for row in north_east.row()..=south_west.row() {
            for column in south_west.column()..=north_east.column() {
                drifts
                    .entry(Piece::new(column, row))
                    .or_default()
                    .push(*drift);
            }
        }
    }
    let mut landmarks: BTreeMap<Piece, Vec<Landmark>> = BTreeMap::new();
    let bales = layout
        .fields()
        .bales()
        .iter()
        .map(|(at, turn)| Landmark::turned(LandmarkKind::RoundBale, at.x, at.y, *turn));
    let hay_bales = hay_bales(rings, layout);
    for landmark in layout
        .surface
        .landmarks(samples)
        .into_iter()
        .chain(bales)
        .chain(hay_bales)
    {
        landmarks
            .entry(Piece::at(landmark.east(), landmark.north()))
            .or_default()
            .push(landmark);
    }
    let mut props: BTreeMap<Piece, Vec<Prop>> = BTreeMap::new();
    for prop in layout.props() {
        let (east, north) = prop.middle();
        props.entry(Piece::at(east, north)).or_default().push(*prop);
    }
    let mut paths: BTreeMap<Piece, Vec<Stretch>> = BTreeMap::new();
    for walking in &layout.paths {
        for pair in walking.line.windows(2) {
            let (from, to) = (pair[0], pair[1]);
            let reach = Pieces::PATH_MARGIN;
            let (west, east) = (from.x.min(to.x) - reach, from.x.max(to.x) + reach);
            let (south, north) = (from.y.min(to.y) - reach, from.y.max(to.y) + reach);
            // rows count southward: the north-east corner's piece has the lower row
            let (south_west, north_east) = (Piece::at(west, south), Piece::at(east, north));
            for row in north_east.row()..=south_west.row() {
                for column in south_west.column()..=north_east.column() {
                    paths
                        .entry(Piece::new(column, row))
                        .or_default()
                        .push(Stretch {
                            from: (from.x, from.y),
                            to: (to.x, to.y),
                            kind: walking.kind,
                        });
                }
            }
        }
    }
    let candidates = candidates(sheet, margin);
    clock.step("trees, reeds, drifts, landmarks and the paths per piece");
    let reaching = Reaching::of(sheet, rings, &candidates, margin);
    let water_reaching = Reaching::of(water_sheet, rings, &candidates, margin);
    clock.step("what reaches each piece");
    // the fields of the crop, which the grounds of a piece of crop ask for: found once, here, and not by the
    // first piece that needs them while the others wait
    layout.fields();
    clock.step("fields of the crop");
    // A piece's text is written from what the sheets give it and from nothing else (`given`), so a
    // piece given what an earlier piece was given takes that piece's text, of its drawing and of its
    // water, whatever was edited elsewhere: turning every number into text is most of what a piece
    // costs (1.3 s of the 2.3 s of thread time the 270 pieces of a 70x70 map took). What is read of
    // the layout and not of the sheets is another matter. The water's samples are the ground's (the
    // bed, the lakes, the lines, the sea), so they are taken on the same ground, and on another when
    // all they are read from is the same (`Water::read_again`); the grounds are of the scatter and the
    // paths too (the pools, the tramlines of a field a path cuts), so they are taken only on the same
    // ground with the same pools where no crop grows.
    let same_ground = earlier.is_some_and(|earlier| earlier.ground == layout.ground_id());
    let same_pools = earlier.is_some_and(|earlier| earlier.carried.shading.0 == carried.shading.0);
    let sources = earlier.map(|earlier| (&earlier.carried.sources, &carried.sources));
    let written = in_parallel(&candidates, |piece| {
        let of_water = given(*piece, water_sheet, &water_reaching, rings, margin, OFFSET);
        let given = given(*piece, sheet, &reaching, rings, margin, of_water);
        let taken = earlier
            .and_then(|earlier| earlier.entry(*piece))
            .filter(|entry| entry.given == given);
        if let Some(entry) = taken {
            let grounds = if same_ground && same_pools && !entry.grounds.has_fields() {
                entry.grounds.clone()
            } else {
                Grounds::over(*piece, layout)
            };
            let (water, _samples_taken) = match (&entry.water, sources) {
                (Some(water), _) if same_ground => (Some(water.clone()), true),
                (Some(water), Some(sources)) => {
                    let same_grounds = grounds.same_kinds(&entry.grounds);
                    let (water, taken) = water.read_again(*piece, layout, same_grounds, sources);
                    (Some(water), taken)
                }
                _ => (None, false),
            };
            return Some(Made {
                svg: entry.svg.clone(),
                text: Some(entry.text),
                water,
                grounds,
                given,
                #[cfg(test)]
                samples_taken: _samples_taken,
            });
        }
        let water_cut = write(*piece, water_sheet, &water_reaching, rings, margin, false);
        let cut = write(*piece, sheet, &reaching, rings, margin, water_cut.is_some())?;
        let water = water_cut
            .zip(cut.over)
            .map(|(water_cut, over)| Water::over(*piece, water_cut.svg, over, layout));
        Some(Made {
            svg: cut.svg,
            text: None,
            water,
            grounds: Grounds::over(*piece, layout),
            given,
            #[cfg(test)]
            samples_taken: false,
        })
    });
    clock.step("pieces written, with their water and grounds");
    #[cfg(test)]
    let (taken, waters_taken) = (
        written
            .iter()
            .flatten()
            .filter(|made| made.text.is_some())
            .count(),
        written
            .iter()
            .flatten()
            .filter(|made| made.samples_taken)
            .count(),
    );
    // the heights of each piece and its fingerprint, which reads all of its water's text: each piece's
    // own, so on every core
    let jobs: Vec<(Piece, Option<Made>)> = candidates.iter().copied().zip(written).collect();
    let fresh = in_parallel(&jobs, |(piece, written)| {
        let made = written.as_ref()?;
        let text = made.text.unwrap_or_else(|| fingerprint(&made.svg));
        let heights = Heights::over(*piece, samples);
        let hash = made.grounds.mixed_into(heights.mixed_into(text));
        let hash = standing
            .get(piece)
            .into_iter()
            .flatten()
            .fold(hash, |hash, tree| tree.mixed_into(hash));
        let hash = reeds
            .get(piece)
            .into_iter()
            .flatten()
            .fold(hash, |hash, (east, north)| mix_point(hash, *east, *north));
        let hash = drifts
            .get(piece)
            .into_iter()
            .flatten()
            .fold(hash, mix_drift);
        let hash = landmarks
            .get(piece)
            .into_iter()
            .flatten()
            .fold(hash, mix_landmark);
        let hash = props.get(piece).into_iter().flatten().fold(hash, mix_prop);
        let hash = paths
            .get(piece)
            .into_iter()
            .flatten()
            .fold(hash, |hash, stretch| stretch.mixed_into(hash));
        let fingerprint = made
            .water
            .as_ref()
            .map_or(hash, |water| water.mixed_into(hash));
        Some((heights, text, fingerprint))
    });
    let entries = jobs
        .into_iter()
        .zip(fresh)
        .filter_map(|((piece, made), fresh)| {
            let piece = &piece;
            made.map(|made| {
                let (heights, text, fingerprint) =
                    fresh.expect("a piece that was made has its heights");
                Entry {
                    piece: *piece,
                    fingerprint,
                    svg: made.svg,
                    heights,
                    grounds: made.grounds,
                    trees: standing.remove(piece).unwrap_or_default(),
                    reeds: reeds.remove(piece).unwrap_or_default(),
                    drifts: drifts.remove(piece).unwrap_or_default(),
                    landmarks: landmarks.remove(piece).unwrap_or_default(),
                    props: props.remove(piece).unwrap_or_default(),
                    paths: paths.remove(piece).unwrap_or_default(),
                    water: made.water,
                    given: made.given,
                    text,
                }
            })
        })
        .collect();
    clock.step("heights and fingerprints");
    Pieces {
        entries,
        ground: layout.ground_id(),
        current_tides: layout.surface.current_tides(),
        days_since_storm: layout.surface.days_since_storm(),
        carried,
        #[cfg(test)]
        taken,
        #[cfg(test)]
        waters_taken,
    }
}

/// A print of `pools`: where each is and its outline, in order.
pub(super) fn pools_print(pools: &[Pool]) -> u64 {
    pools
        .iter()
        .fold(mix(OFFSET, pools.len() as u64), |hash, pool| {
            mix(hash, pool.print())
        })
}

/// A piece as it was made, or taken from the earlier pieces with the fingerprint of its text.
struct Made {
    svg: String,
    text: Option<u64>,
    water: Option<Water>,
    grounds: Grounds,
    given: u64,
    /// Whether the samples of its water were taken with the text.
    #[cfg(test)]
    samples_taken: bool,
}

/// The start of a print (`given`).
const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
/// What a print mixes in where a shape begins.
const SHAPE: u64 = 0x5348_4150_4521;

/// `hash` with `value` mixed in (FNV-1a over a word, as the fingerprints are).
fn mix(hash: u64, value: u64) -> u64 {
    (hash ^ value).wrapping_mul(0x0000_0100_0000_01b3)
}

fn mix_text(hash: u64, text: &str) -> u64 {
    text.bytes()
        .fold(mix(hash, text.len() as u64), |hash, byte| {
            mix(hash, u64::from(byte))
        })
}

fn mix_points(hash: u64, points: &[Point]) -> u64 {
    points
        .iter()
        .fold(mix(hash, points.len() as u64), |hash, point| {
            mix(mix(hash, point.x.to_bits()), point.y.to_bits())
        })
}

/// What a print mixes in for a number that is too near the middle between two hundredths to say
/// here which it is written as.
const BETWEEN: u64 = 0x4245_5457;

/// `hash` with `points` mixed in as `DataStyle::written` writes them in `style`, so that the same
/// print is the same text. Absolute data is every number to two decimals and nothing else, so the
/// hundredths are mixed in and not the numbers' bits: an end of a dashed height line is placed by
/// how far along its whole line it is, and comes out a last bit apart (464.4999999999998 for
/// 464.5000000000002) when that line changed anywhere, which is the same text. A number within a
/// millionth of the middle between two hundredths is mixed in by its bits: which way it is written
/// is then not for a multiplication to say. Relative data (`polygon_data`) leaves out points by a
/// test on the numbers themselves, so there the bits are mixed in.
fn mix_data(hash: u64, points: &[Point], style: DataStyle, closed: bool) -> u64 {
    if style == DataStyle::Relative && closed {
        return mix_points(mix(hash, 1), points);
    }
    let written = |hash: u64, value: f64| {
        let hundredths = value * 100.0;
        let nearest = hundredths.round();
        if (hundredths - nearest).abs() < 0.499_999 {
            mix(hash, nearest as i64 as u64)
        } else {
            mix(mix(hash, BETWEEN), value.to_bits())
        }
    };
    points
        .iter()
        .fold(mix(mix(hash, 0), points.len() as u64), |hash, point| {
            written(written(hash, point.x), point.y)
        })
}

/// What a print mixes in for a part that is written whole, cut as a polygon, or cut as stretches of
/// a line.
const WHOLE: u64 = 0x5748_4f4c;
const POLYGON: u64 = 0x504f_4c59;
const STRETCH: u64 = 0x5354_5245;

/// A print of everything `write` writes `piece` from, mixed into `hash`: the groups of `sheet` that
/// reach into it, and of each shape what is written of it, which is the part as it is when it lies
/// in the piece's grown square (`margin` round it) or is dashed, and else the part cut to that
/// square, as `path_in` cuts it; then the rings of the map's outline, cut as `rings_in` cuts them.
/// `write` is a function of these and the piece alone, so a piece with the same print is written
/// the same, whatever else of the map changed.
///
/// The cut is printed and not the whole part: a strip of the shading runs along its row as far as
/// the tone is the same, a height line and a region's outline cross many pieces, and printed whole
/// a tile painted at one end of them made every piece along them look changed (all 270 of a 70x70
/// map after any tile). Cutting is done twice for a piece that is then written, which costs far
/// less than writing every piece: turning the numbers into text is most of a piece.
///
/// The parts of one path are mixed in whatever their order, as `path_in` sorts their text.
fn given(
    piece: Piece,
    sheet: &Sheet,
    reaching: &Reaching,
    rings: &[Vec<Point>],
    margin: f64,
    hash: u64,
) -> u64 {
    let (east, north) = piece.corner();
    let grown = Window::new(
        Point::new(east, north - Piece::SIDE),
        Point::new(east + Piece::SIDE, north),
    )
    .grown(margin);
    let mut hash = mix(
        hash,
        (sheet.map.len() as u64) << 1 | u64::from(sheet.labels.is_some()),
    );
    for parts in reaching
        .parts
        .of(piece)
        .chunk_by(|one, next| one.group == next.group)
    {
        let index = parts[0].group as usize;
        // The labels are in the frame of the page, north down, as `write` takes them.
        let (group, window) = match sheet.map.get(index) {
            Some(group) => (group.as_ref(), grown),
            None => match &sheet.labels {
                Some(group) => (group, grown.flipped()),
                None => continue,
            },
        };
        // A group none of whose shapes is written leaves nothing in the piece, and a shape none of
        // whose parts is, nothing in its group: they are not in the print either.
        let mut of_group = mix(
            mix(OFFSET, index as u64),
            u64::from(sheet.over.contains(&index)),
        );
        of_group = mix(
            of_group,
            match group.wrap {
                Wrap::Bare => 0,
                Wrap::Clipped => 1,
                Wrap::Softened => 2,
                Wrap::Labels => 3,
            },
        );
        let mut any_shape = false;
        // Where a shape is in its group, and a part in its shape, is left out: a drawing is not
        // written from it, and one shape more early in a group (a label, a clump of reeds) would
        // make every piece with a later one look changed.
        for parts in parts.chunk_by(|one, next| one.shape == next.shape) {
            match &group.shapes[parts[0].shape as usize] {
                Shape::Path(path) => {
                    let (mut of_parts, mut any_part) = (0u64, false);
                    for part in parts {
                        let shape = &path.parts[part.part as usize];
                        if !window.touches(shape.low, shape.high) {
                            continue;
                        }
                        if window.holds(shape.low, shape.high) || path.paint == Paint::Dashed {
                            let print = mix(mix(OFFSET, WHOLE), u64::from(shape.closed));
                            let print = mix_data(print, &shape.points, shape.style, shape.closed);
                            of_parts = of_parts.wrapping_add(print);
                            any_part = true;
                        } else if shape.closed || path.paint == Paint::Filled {
                            let polygon = polygon_in(&shape.points, &window);
                            if polygon.len() >= 3 {
                                let print =
                                    mix_data(mix(OFFSET, POLYGON), &polygon, shape.style, true);
                                of_parts = of_parts.wrapping_add(print);
                                any_part = true;
                            }
                        } else {
                            // each stretch is a line of the path's text on its own
                            for stretch in line_in(&shape.points, &window) {
                                let print = mix(OFFSET, STRETCH);
                                let print = mix_data(print, &stretch, DataStyle::Absolute, false);
                                of_parts = of_parts.wrapping_add(print);
                                any_part = true;
                            }
                        }
                    }
                    if !any_part {
                        continue;
                    }
                    of_group = mix_text(mix(of_group, SHAPE), &path.attributes);
                    of_group = mix(
                        of_group,
                        match path.paint {
                            Paint::Filled => 0,
                            Paint::Line => 1,
                            Paint::Dashed => 2,
                        },
                    );
                    of_group = mix(of_group, path.pattern.map_or(u64::MAX, |kind| kind as u64));
                    of_group = mix(of_group, of_parts);
                }
                Shape::Circle(circle) => {
                    let (low, high) = reach_of(circle.centre, circle.radius);
                    if !window.touches(low, high) {
                        continue;
                    }
                    of_group = mix_points(mix(of_group, SHAPE), &[circle.centre]);
                    of_group = mix(of_group, circle.radius.to_bits());
                    of_group = mix_text(of_group, &circle.attributes);
                }
                Shape::Placed(placed) => {
                    let (low, high) = reach_of(placed.at, placed.reach);
                    if !window.touches(low, high) {
                        continue;
                    }
                    of_group = mix_points(mix(of_group, SHAPE), &[placed.at]);
                    of_group = mix(of_group, u64::from(placed.clipped));
                    of_group = mix_text(of_group, &placed.text);
                }
            }
            any_shape = true;
        }
        if any_shape {
            hash = mix(hash, of_group);
        }
    }
    let near_rings: Vec<&Vec<Point>> = reaching
        .rings
        .of(piece)
        .iter()
        .map(|number| &rings[*number as usize])
        .collect();
    rings_in(&near_rings, &grown)
        .iter()
        .fold(hash, |hash, ring| mix_points(hash, ring))
}

/// A part of a sheet: the group it is in (the labels come after the groups of the map), its shape
/// in the group and, of a path, which of its parts.
#[derive(Clone, Copy)]
struct PartOf {
    group: u32,
    shape: u32,
    part: u32,
}

/// What of a sheet and of the map's outline reaches into each piece.
struct Reaching {
    /// The parts in the order of the sheet.
    parts: ByPiece<PartOf>,
    /// The numbers of the rings of the clip path.
    rings: ByPiece<u32>,
}

impl Reaching {
    fn of(sheet: &Sheet, rings: &[Vec<Point>], pieces: &[Piece], margin: f64) -> Reaching {
        let mut parts = ByPiece::over(pieces);
        let groups = sheet
            .map
            .iter()
            .map(|group| (group.as_ref(), false))
            .chain(sheet.labels.iter().map(|group| (group, true)));
        for (group_number, (group, flipped)) in groups.enumerate() {
            for (shape_number, shape) in group.shapes.iter().enumerate() {
                let mut enter = |part: usize, (low, high): (Point, Point)| {
                    // The labels are in the frame of the page, north down.
                    let (low, high) = if flipped {
                        (Point::new(low.x, -high.y), Point::new(high.x, -low.y))
                    } else {
                        (low, high)
                    };
                    let part = PartOf {
                        group: group_number as u32,
                        shape: shape_number as u32,
                        part: part as u32,
                    };
                    parts.enter(low, high, margin, part);
                };
                match shape {
                    Shape::Path(path) => {
                        for (part_number, part) in path.parts.iter().enumerate() {
                            enter(part_number, (part.low, part.high));
                        }
                    }
                    Shape::Circle(circle) => enter(0, reach_of(circle.centre, circle.radius)),
                    Shape::Placed(placed) => enter(0, reach_of(placed.at, placed.reach)),
                }
            }
        }
        let mut near_rings = ByPiece::over(pieces);
        for (number, ring) in rings.iter().enumerate() {
            let (low, high) = box_round(ring);
            near_rings.enter(low, high, margin, number as u32);
        }
        Reaching {
            parts,
            rings: near_rings,
        }
    }
}

/// The lowest and the highest corner of the box round `points`.
fn box_round(points: &[Point]) -> (Point, Point) {
    points.iter().fold(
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

/// The pieces whose grown square the sheet's shapes reach into, in order, or
/// rather a box of pieces that holds them all: those with nothing are left out
/// when they are written.
fn candidates(sheet: &Sheet, margin: f64) -> Vec<Piece> {
    let Some(extent) = extent(sheet) else {
        return Vec::new();
    };
    let first = Piece::at(extent.low.x - margin, extent.high.y + margin);
    let last = Piece::at(extent.high.x + margin, extent.low.y - margin);
    (first.row()..=last.row())
        .flat_map(|row| (first.column()..=last.column()).map(move |column| Piece::new(column, row)))
        .collect()
}

/// The box round every shape of the sheet, north up.
fn extent(sheet: &Sheet) -> Option<Window> {
    let mut found: Option<Window> = None;
    let mut grow = |low: Point, high: Point| {
        found = Some(match found {
            None => Window::new(low, high),
            Some(window) => Window::new(
                Point::new(window.low.x.min(low.x), window.low.y.min(low.y)),
                Point::new(window.high.x.max(high.x), window.high.y.max(high.y)),
            ),
        });
    };
    for (group, flipped) in sheet
        .map
        .iter()
        .map(|group| (group.as_ref(), false))
        .chain(sheet.labels.iter().map(|group| (group, true)))
    {
        for shape in &group.shapes {
            let (low, high) = bounds(shape);
            if flipped {
                grow(Point::new(low.x, -high.y), Point::new(high.x, -low.y));
            } else {
                grow(low, high);
            }
        }
    }
    found
}

/// The box round a shape, in the frame of its group.
fn bounds(shape: &Shape) -> (Point, Point) {
    match shape {
        Shape::Path(path) => path.parts.iter().fold(
            (
                Point::new(f64::INFINITY, f64::INFINITY),
                Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
            ),
            |(low, high), part| {
                (
                    Point::new(low.x.min(part.low.x), low.y.min(part.low.y)),
                    Point::new(high.x.max(part.high.x), high.y.max(part.high.y)),
                )
            },
        ),
        Shape::Circle(circle) => reach_of(circle.centre, circle.radius),
        Shape::Placed(placed) => reach_of(placed.at, placed.reach),
    }
}

fn reach_of(at: Point, reach: f64) -> (Point, Point) {
    (
        Point::new(at.x - reach, at.y - reach),
        Point::new(at.x + reach, at.y + reach),
    )
}

/// What was written of a piece: its SVG and, when asked for, the SVG of what the
/// sheet draws over the water (`Sheet::over`, and the labels).
struct Cut {
    svg: String,
    over: Option<String>,
}

/// The SVG of `piece`, or `None` when no shape reaches into its grown square.
/// `reaching` is what of `sheet` and of `rings` reaches into each piece.
/// With `with_over` the groups the sheet marks as standing over the water are
/// also made into a document of their own, from the text already written for
/// the piece, so that nothing is cut twice.
fn write(
    piece: Piece,
    sheet: &Sheet,
    reaching: &Reaching,
    rings: &[Vec<Point>],
    margin: f64,
    with_over: bool,
) -> Option<Cut> {
    let (east, north) = piece.corner();
    // The square and the square grown, in the frame of the map (north up).
    let square = Window::new(
        Point::new(east, north - Piece::SIDE),
        Point::new(east + Piece::SIDE, north),
    );
    let grown = square.grown(margin);
    let (mut written, mut over_written) = (Written::default(), Written::default());
    let (mut map, mut over_map) = (String::new(), String::new());
    let mut labels = String::new();
    // The piece's parts group by group, in the order of the sheet; a group with no part here
    // writes nothing.
    for parts in reaching
        .parts
        .of(piece)
        .chunk_by(|one, next| one.group == next.group)
    {
        let index = parts[0].group as usize;
        let mut own = Written::default();
        if let Some(group) = sheet.map.get(index) {
            let text = group_in(group, parts, &grown, &mut own);
            written.merge(&own);
            if with_over && sheet.over.contains(&index) {
                over_map.push_str(&text);
                over_written.merge(&own);
            }
            map.push_str(&text);
        } else if let Some(group) = &sheet.labels {
            labels = group_in(group, parts, &grown.flipped(), &mut own);
            written.merge(&own);
            over_written.merge(&own);
        }
    }
    if map.is_empty() && labels.is_empty() {
        return None;
    }
    let near_rings: Vec<&Vec<Point>> = reaching
        .rings
        .of(piece)
        .iter()
        .map(|number| &rings[*number as usize])
        .collect();
    let document =
        |written: &Written, map: &str| document(piece, &grown, &near_rings, written, map, &labels);
    Some(Cut {
        svg: document(&written, &map),
        over: with_over.then(|| document(&over_written, &over_map)),
    })
}

/// A piece's document: its definitions, the group of the map and the labels.
fn document(
    piece: Piece,
    grown: &Window,
    rings: &[&Vec<Point>],
    written: &Written,
    map: &str,
    labels: &str,
) -> String {
    let (east, north) = piece.corner();
    let kinds: Vec<TileKind> = TileKind::ALL
        .into_iter()
        .filter(|kind| written.patterns.contains(kind))
        .collect();
    let mut others = String::new();
    if written.softened {
        others.push_str(&definition_over(grown));
    }
    if written.clipped {
        others.push_str(&clip_definition(&rings_in(rings, grown)));
    }
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{} {} {} {}\" width=\"{}\" height=\"{}\">\n",
        number(east),
        number(-north),
        number(Piece::SIDE),
        number(Piece::SIDE),
        number(PIXELS),
        number(PIXELS)
    );
    svg.push_str(&defs(&kinds, View::Top, &others));
    if !map.is_empty() {
        svg.push_str("<g transform=\"scale(1,-1)\">\n");
        svg.push_str(map);
        svg.push_str("</g>\n");
    }
    svg.push_str(labels);
    svg.push_str("</svg>\n");
    svg
}

/// What a piece turned out to need besides its shapes.
#[derive(Default)]
struct Written {
    /// The kinds whose patterns its paths are filled with.
    patterns: BTreeSet<TileKind>,
    /// Whether anything is blurred.
    softened: bool,
    /// Whether anything is clipped to the map.
    clipped: bool,
}

impl Written {
    /// Adds what `other` needed.
    fn merge(&mut self, other: &Written) {
        self.patterns.extend(&other.patterns);
        self.softened |= other.softened;
        self.clipped |= other.clipped;
    }
}

/// The group's shapes that reach into `grown`, in a group of their own, or
/// nothing when none does. `grown` is in the frame of the group, and `parts`
/// are the parts of the group that may reach into it, in order.
fn group_in(group: &Group, parts: &[PartOf], grown: &Window, written: &mut Written) -> String {
    let mut shapes = String::new();
    let mut clipped = matches!(group.wrap, Wrap::Clipped | Wrap::Softened);
    for parts in parts.chunk_by(|one, next| one.shape == next.shape) {
        match &group.shapes[parts[0].shape as usize] {
            Shape::Path(path) => {
                let near = parts.iter().map(|part| &path.parts[part.part as usize]);
                if let Some(text) = path_in(path, near, grown) {
                    if let Some(kind) = path.pattern {
                        written.patterns.insert(kind);
                    }
                    shapes.push_str(&text);
                }
            }
            Shape::Circle(circle) => {
                let (low, high) = reach_of(circle.centre, circle.radius);
                if grown.touches(low, high) {
                    shapes.push_str(&circle.written());
                }
            }
            Shape::Placed(placed) => {
                let (low, high) = reach_of(placed.at, placed.reach);
                if grown.touches(low, high) {
                    clipped |= placed.clipped;
                    shapes.push_str(&placed.text);
                }
            }
        }
    }
    if shapes.is_empty() {
        return shapes;
    }
    written.softened |= group.wrap == Wrap::Softened;
    written.clipped |= clipped;
    format!("{}{shapes}{}", opening(group), closing(group))
}

/// The path with those of `parts`, which are parts of it in order, that reach into `grown`, cut
/// to it where they cross it, or nothing when none does.
fn path_in<'a>(
    path: &PathShape,
    parts: impl Iterator<Item = &'a Part>,
    grown: &Window,
) -> Option<String> {
    let mut data: Vec<String> = Vec::new();
    for part in parts {
        if !grown.touches(part.low, part.high) {
            continue;
        }
        if grown.holds(part.low, part.high) || path.paint == Paint::Dashed {
            data.push(part.data());
        } else if part.closed || path.paint == Paint::Filled {
            let polygon = polygon_in(&part.points, grown);
            if polygon.len() >= 3 {
                data.push(part.style.written(&polygon, true));
            }
        } else {
            data.extend(
                line_in(&part.points, grown)
                    .iter()
                    .map(|stretch| path_data(stretch, false)),
            );
        }
    }
    // The parts of one path are drawn as one shape, whatever their order, and the order the
    // layout happens to have them in (the order contours were traced in) is not a property of
    // the ground: with the data in order, a piece is the same text whenever it is the same drawing.
    data.sort_unstable();
    (!data.is_empty()).then(|| path.written(&data))
}

/// Those of `rings`, rings of the clip path in order, that reach into `grown`, cut to it.
fn rings_in(rings: &[&Vec<Point>], grown: &Window) -> Vec<Vec<Point>> {
    rings
        .iter()
        .filter_map(|ring| {
            let (low, high) = box_round(ring);
            if !grown.touches(low, high) {
                return None;
            }
            let cut = if grown.holds(low, high) {
                (*ring).clone()
            } else {
                polygon_in(ring, grown)
            };
            (cut.len() >= 3).then_some(cut)
        })
        .collect()
}

/// `hash` with a point at `east`, `north` mixed in, a clump of reeds (FNV-1a over its bits, as the rest is).
/// A drift mixed into a fingerprint: its middle, its size and its turn. Its ground, which says its plant,
/// follows from where it is, and the piece's grounds are in the fingerprint already.
fn mix_drift(hash: u64, drift: &Drift) -> u64 {
    let hash = mix_point(hash, drift.east(), drift.north());
    let hash = mix_point(hash, drift.half_length(), drift.half_width());
    mix_point(hash, drift.turn(), 0.0)
}

/// A landmark mixed into a fingerprint: where it stands, and what it is unless it is a beach post (so a
/// piece's fingerprint did not change when the posts became landmarks).
fn mix_landmark(hash: u64, landmark: &Landmark) -> u64 {
    let hash = match landmark.kind() {
        LandmarkKind::BeachPost => hash,
        kind => (hash ^ (kind as u64 + 1)).wrapping_mul(0x0000_0100_0000_01b3),
    };
    let hash = mix_point(hash, landmark.east(), landmark.north());
    let hash = match landmark.kind() {
        LandmarkKind::RoundBale
        | LandmarkKind::GroynePoles
        | LandmarkKind::GroyneStones
        | LandmarkKind::ChalkBlocks
        | LandmarkKind::ChalkSingles
        | LandmarkKind::SlateBoulders => {
            (hash ^ landmark.turn().to_bits()).wrapping_mul(0x0000_0100_0000_01b3)
        }
        _ => hash,
    };
    landmark
        .bed()
        .map_or(hash, |bed| mix_point(hash, bed.level, bed.rise))
}

/// A prop mixed into a fingerprint: what it is, its ends and whether a gate stands open.
pub(super) fn mix_prop(hash: u64, prop: &Prop) -> u64 {
    let hash = (hash ^ (prop.kind() as u64 + 1) ^ (u64::from(prop.open()) << 8))
        .wrapping_mul(0x0000_0100_0000_01b3);
    let (from, to) = (prop.from(), prop.to());
    mix_point(mix_point(hash, from.0, from.1), to.0, to.1)
}

pub(super) fn mix_point(hash: u64, east: f64, north: f64) -> u64 {
    [east, north]
        .into_iter()
        .map(f64::to_bits)
        .fold(hash, |hash, bits| {
            (hash ^ bits).wrapping_mul(0x0000_0100_0000_01b3)
        })
}

/// A 64-bit hash of the text (FNV-1a): the same text is always the same
/// number, within a run and between them, and a different text is nearly always
/// a different one.
fn fingerprint(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet, HashSet};

    use super::*;

    #[test]
    fn data_written_the_same_prints_the_same_and_data_written_otherwise_does_not() {
        let print = |points: &[Point], style: DataStyle, closed: bool| {
            mix_data(OFFSET, points, style, closed)
        };
        // the end of a dashed height line, a last bit apart after an edit far along the line
        let (one, other) = (
            [Point::new(464.499_999_999_999_8, -443.492_530_351_753)],
            [Point::new(464.500_000_000_000_2, -443.492_530_351_753)],
        );
        assert_ne!(one[0].x.to_bits(), other[0].x.to_bits());
        assert_eq!(path_data(&one, false), path_data(&other, false));
        assert_eq!(
            print(&one, DataStyle::Absolute, false),
            print(&other, DataStyle::Absolute, false)
        );
        // -0.00 is written 0.00
        let (below, zero) = ([Point::new(-0.001, 1.0)], [Point::new(0.0, 1.0)]);
        assert_eq!(path_data(&below, false), path_data(&zero, false));
        assert_eq!(
            print(&below, DataStyle::Absolute, false),
            print(&zero, DataStyle::Absolute, false)
        );
        // another hundredth is another text
        let next = [Point::new(464.51, -443.492_530_351_753)];
        assert_ne!(path_data(&one, false), path_data(&next, false));
        assert_ne!(
            print(&one, DataStyle::Absolute, false),
            print(&next, DataStyle::Absolute, false)
        );
        // half way between two hundredths the bits say, whichever way it is written
        let (half, by_a_bit) = (
            [Point::new(1.005, 0.0)],
            [Point::new(f64::from_bits(1.005_f64.to_bits() + 1), 0.0)],
        );
        assert_ne!(
            print(&half, DataStyle::Absolute, false),
            print(&by_a_bit, DataStyle::Absolute, false)
        );
        // relative data leaves points out by a test on the numbers themselves: there the bits say
        let ring = |x: f64| {
            [
                Point::new(x, 0.0),
                Point::new(2.0, 0.0),
                Point::new(2.0, 1.0),
            ]
        };
        assert_ne!(
            print(&ring(0.499_999_999_999_999_8), DataStyle::Relative, true),
            print(&ring(0.5), DataStyle::Relative, true)
        );
        // and a line of relative style is written absolute
        assert_eq!(
            print(&one, DataStyle::Relative, false),
            print(&other, DataStyle::Relative, false)
        );
    }
    use crate::fixtures::started_layouts;
    use crate::hex::SPACING;
    use crate::svg::annotations::Annotations;
    use crate::svg::assemble::{assemble, Trees};
    use crate::svg::drawing::Drawing;
    use crate::svg::margin::margin;
    use crate::svg::outline::clip_rings;
    use crate::svg::palette::{BACKGROUND, ROW_TREE_FILL, TREE_CORE_FILL, TREE_FILL};
    use crate::svg::shading::Shading;
    use crate::svg::sheet::Shape;
    use crate::{Layout, Place, TileKind, TileMap};

    /// The start map of 30 by 26 tiles at seed 1, whose drawing the experiment cut into 56 pieces.
    fn start() -> (&'static TileMap, &'static Layout) {
        let started = started_layouts()
            .iter()
            .find(|started| (started.columns, started.rows, started.seed) == (30, 26, 1))
            .expect("the start map of 30 by 26 at seed 1");
        (&started.map, &started.layout)
    }

    /// The pieces of `map` laid out at the seed of the start map.
    fn pieces_of(map: &TileMap) -> Pieces {
        Layout::new(map, 1).pieces()
    }

    /// The fingerprints of every piece of both, and the text where the two differ or only one has it.
    fn pieces_that_differ(before: &Pieces, after: &Pieces) -> (BTreeSet<Piece>, usize) {
        let all: BTreeSet<Piece> = before
            .fingerprints()
            .chain(after.fingerprints())
            .map(|(piece, _)| piece)
            .collect();
        let differing = all
            .iter()
            .filter(|piece| before.svg(**piece) != after.svg(**piece))
            .copied()
            .collect();
        (differing, all.len())
    }

    /// The pieces and what is in them, as the same sheet shows them.
    fn sheet_of(layout: &Layout) -> (Sheet, Vec<Vec<Point>>) {
        let drawing = Drawing::new(layout, View::Top);
        let notes = Annotations::new(&drawing);
        let shading = Shading::new(&drawing);
        let assembled = assemble(&drawing, &notes, &shading.layers(&drawing), Trees::LeftOut);
        (assembled.sheet, clip_rings(&drawing))
    }

    #[test]
    fn the_start_map_is_cut_to_the_pieces_the_experiment_found_and_each_is_a_drawing_of_its_own() {
        let (_, layout) = start();
        let pieces = layout.pieces();
        let all: Vec<(Piece, u64)> = pieces.fingerprints().collect();
        // 56 pieces of 128 m cover the map and its margin.
        assert!((50..=62).contains(&all.len()), "{} pieces", all.len());
        assert!(all.windows(2).all(|pair| pair[0].0 < pair[1].0), "in order");
        assert!(pieces.svg(Piece::new(1000, 1000)).is_none());
        let mut seen = HashSet::new();
        for (piece, print) in &all {
            let svg = pieces
                .svg(*piece)
                .expect("a piece that is listed has a text");
            let heights = pieces
                .heights(*piece)
                .expect("a piece that is listed has heights");
            let grounds = pieces
                .grounds(*piece)
                .expect("a piece that is listed has grounds");
            let with_trees = pieces.trees(*piece).iter().fold(
                grounds.mixed_into(heights.mixed_into(fingerprint(svg))),
                |hash, tree| tree.mixed_into(hash),
            );
            let with_trees = pieces
                .reeds(*piece)
                .iter()
                .fold(with_trees, |hash, (east, north)| {
                    mix_point(hash, *east, *north)
                });
            let with_trees = pieces.drifts(*piece).iter().fold(with_trees, mix_drift);
            let with_trees = pieces
                .landmarks(*piece)
                .iter()
                .fold(with_trees, mix_landmark);
            let with_trees = pieces.props(*piece).iter().fold(with_trees, mix_prop);
            let with_trees = pieces
                .paths(*piece)
                .iter()
                .fold(with_trees, |hash, stretch| stretch.mixed_into(hash));
            let with_water = pieces
                .water(*piece)
                .map_or(with_trees, |water| water.mixed_into(with_trees));
            assert_eq!(*print, with_water);
            seen.insert(*print);
            let (east, north) = piece.corner();
            assert!(
                svg.starts_with(&format!(
                    "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{} {} 128.00 128.00\" width=\"512.00\" height=\"512.00\">\n",
                    number(east),
                    number(-north)
                )),
                "{}",
                svg.lines().next().unwrap()
            );
            // No paper: the consumer clears to its colour.
            assert!(
                !svg.contains(&format!("fill=\"{BACKGROUND}\"/>")),
                "{piece:?}"
            );
            assert!(svg.ends_with("</svg>\n") && !svg.contains("NaN") && !svg.contains("inf"));
            // The defs are what the piece uses and nothing else.
            for name in ["map-outline", "soften"] {
                let defined = svg.contains(&format!("id=\"{name}\""));
                let used = svg.contains(&format!("url(#{name})"));
                assert_eq!(defined, used, "{piece:?} {name}");
            }
            let kinds_drawn: BTreeSet<&str> = svg
                .split("fill=\"url(#pattern-")
                .skip(1)
                .filter_map(|rest| rest.split(')').next())
                .collect();
            let kinds_defined: BTreeSet<&str> = svg
                .split("<pattern id=\"pattern-")
                .skip(1)
                .filter_map(|rest| rest.split('"').next())
                .collect();
            assert_eq!(kinds_drawn, kinds_defined, "{piece:?}");
        }
        // Different pieces have different drawings, so (all but) different prints.
        assert!(seen.len() + 1 >= all.len());
    }

    #[test]
    fn two_calls_give_the_same_pieces_whatever_thread_cut_which() {
        let (_, layout) = start();
        let (first, second) = (layout.pieces(), layout.pieces());
        let texts = |pieces: &Pieces| -> Vec<(Piece, String)> {
            pieces
                .fingerprints()
                .map(|(piece, _)| (piece, pieces.svg(piece).unwrap().to_owned()))
                .collect()
        };
        assert_eq!(texts(&first), texts(&second));
        assert!(first.fingerprints().eq(second.fingerprints()));
    }

    /// Two rows are added north of the map and two columns west of it, in the pasture the
    /// start map has next to them. A piece more than six tiles from the old edge on those two
    /// sides is of ground the change cannot be near; it is measured here how many of them are
    /// the same text. 15 of 20 were on this map: the rest differ in what the generator makes of
    /// a whole line or a whole contour and not of the ground (see the README, "pieces").
    #[test]
    fn pieces_far_from_a_change_are_mostly_the_same_text() {
        let (map, layout) = start();
        let mut grown = map.clone();
        for row in -2..26 {
            for column in -2..30 {
                if row < 0 || column < 0 {
                    grown = grown.painted(Place::new(row, column), TileKind::Pasture);
                }
            }
        }
        let (before, after) = (layout.pieces(), pieces_of(&grown));
        // The old map's west edge and north edge, in metres.
        let west = (0..26)
            .map(|row| Place::new(row, 0).centre().0)
            .fold(f64::INFINITY, f64::min)
            - SPACING / 2.0;
        let north = (0..30)
            .map(|column| Place::new(0, column).centre().1)
            .fold(f64::NEG_INFINITY, f64::max)
            + crate::hex::RADIUS;
        let far = |piece: &Piece| {
            let (east, top) = piece.corner();
            east > west + 6.0 * SPACING && top < north - 6.0 * SPACING
        };
        let (differing, _) = pieces_that_differ(&before, &after);
        let far_pieces: Vec<Piece> = before
            .fingerprints()
            .map(|(piece, _)| piece)
            .filter(far)
            .collect();
        let same = far_pieces
            .iter()
            .filter(|piece| !differing.contains(piece))
            .count();
        eprintln!(
            "{same} of {} pieces far from two added rows and columns are the same text",
            far_pieces.len()
        );
        assert!(far_pieces.len() >= 15, "{} far pieces", far_pieces.len());
        assert!(
            same * 100 >= far_pieces.len() * 60,
            "only {same} of {} far pieces are the same text",
            far_pieces.len()
        );
    }

    /// One tile far from the others is painted: most of the pieces are the same text.
    #[test]
    fn one_tile_painted_far_away_leaves_most_pieces_as_they_were() {
        let (map, layout) = start();
        let before = layout.pieces();
        let after = pieces_of(&map.painted(Place::new(20, 25), TileKind::Wood));
        let (differing, total) = pieces_that_differ(&before, &after);
        eprintln!("{} of {total} pieces change", differing.len());
        // 8 of 56 were different. The tile is far from the north and west of the map, and so
        // are all the pieces that changed; none of the north-west corner may.
        assert!(differing.len() * 100 <= total * 20, "{}", differing.len());
        assert!(differing.iter().all(|piece| piece.column() >= 3));
        assert!(before
            .fingerprints()
            .any(|(piece, _)| !differing.contains(&piece)));
    }

    /// What painting, adding and erasing a tile does to the 56 pieces of the start map.
    #[test]
    fn one_tile_changes_few_of_the_pieces() {
        let (map, layout) = start();
        let before = layout.pieces();
        let edits: Vec<(&str, TileMap, usize)> = vec![
            // The experiment found 6, 1, 10 (2 before the sea's bed), 10 and 12; the ceilings have room for the luck of a seed.
            (
                "paint row 13, column 15 to wood",
                map.painted(Place::new(13, 15), TileKind::Wood),
                10,
            ),
            (
                "add a pasture at row -1, column 10",
                map.painted(Place::new(-1, 10), TileKind::Pasture),
                3,
            ),
            (
                "add a heath at row 8, column -1",
                map.painted(Place::new(8, -1), TileKind::Heath),
                // It was 2 pieces, with a ceiling of 4, before the sea's bed was 175 m long: the west
                // coast this heath moves a little is now read out to 175 m, and not 31, by the sea
                // beside it, and all ten pieces that changed are sea along that coast. It is 13 since
                // the water carves its channels through the mouth (`layout/height/drainage.rs`): the
                // coast it moves is the flats the tide leaves, and their water runs down the channels.
                16,
            ),
            (
                "erase row 0, column 10",
                map.erased(Place::new(0, 10)).unwrap(),
                16,
            ),
            (
                "erase row 13, column 15",
                map.erased(Place::new(13, 15)).unwrap(),
                16,
            ),
        ];
        let changed: Vec<(usize, usize)> =
            crate::parallel::in_parallel(&edits, |(_, edited, _)| {
                let (differing, total) = pieces_that_differ(&before, &pieces_of(edited));
                (differing.len(), total)
            });
        for ((name, _, ceiling), (differing, total)) in edits.iter().zip(&changed) {
            eprintln!("{name}: {differing} of {total} pieces change");
            assert!(differing <= ceiling, "{name}: {differing} of {total}");
            assert!(*differing >= 1, "{name}: nothing changed");
        }
    }

    #[test]
    fn every_tree_of_the_map_stands_on_one_piece_and_no_piece_draws_a_crown() {
        let (_, layout) = start();
        let pieces = layout.pieces();
        let mut standing = 0;
        for (piece, _) in pieces.fingerprints() {
            let (east, north) = piece.corner();
            for tree in pieces.trees(piece) {
                assert!((east..east + Piece::SIDE).contains(&tree.east()));
                assert!(tree.north() <= north && tree.north() > north - Piece::SIDE);
                assert!(tree.height() > 0.0 && tree.radius() > 0.0);
                standing += 1;
            }
            // A crown from above is a circle in a crown's colour; the piece has none.
            let svg = pieces.svg(piece).unwrap();
            for fill in [TREE_FILL, TREE_CORE_FILL, ROW_TREE_FILL] {
                assert!(
                    !svg.contains(&format!("fill=\"{fill}\" fill-opacity=\"0.85\"")),
                    "{piece:?} draws a crown"
                );
            }
        }
        assert_eq!(standing, layout.trees.len());
        assert!(standing > 1000, "{standing} trees");
        // The drawing of the whole map keeps its crowns.
        let whole = layout.map_svg(View::Top);
        assert!(whole.contains(&format!("fill=\"{TREE_FILL}\" fill-opacity=\"0.85\"")));
        assert!(pieces.trees(Piece::new(1000, 1000)).is_empty());
    }

    #[test]
    fn a_piece_has_every_clump_of_reeds_within_its_margin_and_none_further() {
        let (_, layout) = start();
        let pieces = layout.pieces();
        let margin = Pieces::REED_MARGIN;
        let mut held = 0;
        for (piece, _) in pieces.fingerprints() {
            let (west, north) = piece.corner();
            let near = |east: f64, at_north: f64| {
                east >= west - margin
                    && east <= west + Piece::SIDE + margin
                    && at_north <= north + margin
                    && at_north >= north - Piece::SIDE - margin
            };
            for (east, at_north) in pieces.reeds(piece) {
                assert!(
                    near(*east, *at_north),
                    "{piece:?} holds a clump {east}, {at_north}"
                );
            }
            let wanted = layout
                .reeds
                .iter()
                .filter(|reed| {
                    // a clump a little inside the margin, so the corners of its reach decide it alone
                    let inside = margin - 0.01;
                    reed.x >= west - inside
                        && reed.x < west + Piece::SIDE + inside
                        && reed.y <= north + inside
                        && reed.y > north - Piece::SIDE - inside
                })
                .count();
            assert!(pieces.reeds(piece).len() >= wanted, "{piece:?}");
            held += pieces.reeds(piece).len();
        }
        assert!(layout.reeds.len() > 1000, "{} clumps", layout.reeds.len());
        assert!(held >= layout.reeds.len());
        assert!(pieces.reeds(Piece::new(1000, 1000)).is_empty());
    }

    /// Everything that reaches into a piece is in it, and nothing that does not.
    #[test]
    fn every_shape_that_reaches_into_a_piece_is_in_it_and_no_shape_that_does_not() {
        let (_, layout) = start();
        let (sheet, rings) = sheet_of(layout);
        let margin = margin();
        let pieces = cut(
            &sheet,
            &Sheet::default(),
            &rings,
            margin,
            layout,
            (
                None,
                Carried {
                    shading: (0, shading::Kept::of(&Drawing::new(layout, View::Top), None)),
                    notes: Annotations::new(&Drawing::new(layout, View::Top)).of_ground(),
                    sources: Sources::of(layout),
                },
            ),
            &mut Clock::new(),
        );
        let (mut circles, mut placed, mut parts, mut vertices) = (0, 0, 0, 0);
        for piece in candidates(&sheet, margin) {
            let (east, north) = piece.corner();
            let grown = Window::new(
                Point::new(east, north - Piece::SIDE),
                Point::new(east + Piece::SIDE, north),
            )
            .grown(margin);
            let square = Window::new(
                Point::new(east, north - Piece::SIDE),
                Point::new(east + Piece::SIDE, north),
            );
            let text = pieces.svg(piece).unwrap_or("");
            // Each element has a line to itself.
            let lines: HashSet<&str> = text.lines().collect();
            // A border that is dashed is drawn once more under its own line, with the same points.
            let undashed: String = text
                .lines()
                .filter(|line| !line.contains("stroke-dasharray"))
                .collect();
            let in_the_piece = |written: &str| lines.contains(written.trim_end());
            for (group, flipped) in sheet
                .map
                .iter()
                .map(|group| (group.as_ref(), false))
                .chain(sheet.labels.iter().map(|group| (group, true)))
            {
                let window = if flipped { grown.flipped() } else { grown };
                let ground = if flipped { square.flipped() } else { square };
                for shape in &group.shapes {
                    match shape {
                        Shape::Circle(circle) => {
                            let (low, high) = reach_of(circle.centre, circle.radius);
                            assert_eq!(
                                in_the_piece(&circle.written()),
                                window.touches(low, high),
                                "{piece:?} {}",
                                circle.written()
                            );
                            circles += 1;
                        }
                        Shape::Placed(thing) => {
                            let (low, high) = reach_of(thing.at, thing.reach);
                            assert_eq!(
                                in_the_piece(&thing.text),
                                window.touches(low, high),
                                "{piece:?} {}",
                                thing.text
                            );
                            placed += 1;
                        }
                        Shape::Path(path) => {
                            for (number, part) in path.parts.iter().enumerate() {
                                // Every few parts, for the time a test takes.
                                if number % 29 != 0 {
                                    continue;
                                }
                                if !window.touches(part.low, part.high) {
                                    // A dashed line that crosses the piece is kept whole, and may
                                    // have a part of itself, a stretch, that is outside.
                                    if path.paint != Paint::Dashed {
                                        assert!(!undashed.contains(&part.data()), "{piece:?}");
                                        parts += 1;
                                    }
                                } else if window.holds(part.low, part.high) {
                                    assert!(
                                        text.contains(&part.data()),
                                        "{piece:?} {}",
                                        part.data()
                                    );
                                    parts += 1;
                                } else if part.style == crate::svg::sheet::DataStyle::Absolute
                                    && path.paint != Paint::Dashed
                                {
                                    // A part the box cuts keeps every point of it that is inside the piece.
                                    for point in part
                                        .points
                                        .iter()
                                        .filter(|point| ground.touches(**point, **point))
                                    {
                                        let written = format!(
                                            "{},{}",
                                            number_text(point.x),
                                            number_text(point.y)
                                        );
                                        assert!(
                                            text.contains(&written),
                                            "{piece:?} lost {written}"
                                        );
                                        vertices += 1;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(
            circles > 1000 && placed > 10 && parts > 1000 && vertices > 1000,
            "{circles} {placed} {parts} {vertices}"
        );
    }

    fn number_text(value: f64) -> String {
        number(value)
    }

    /// The numbers a piece writes are the crate's own: two decimals and never `-0.00`.
    #[test]
    fn the_numbers_of_a_piece_have_two_decimals_and_no_negative_zero() {
        let (_, layout) = start();
        let pieces = layout.pieces();
        let mut checked = 0;
        for (piece, _) in pieces.fingerprints() {
            let svg = pieces.svg(piece).unwrap();
            assert!(!svg.contains("-0.00"), "{piece:?}");
            for line in svg.lines().filter(|line| line.starts_with("<path d=\"M")) {
                let data = line.split('"').nth(1).unwrap();
                // Absolute data only: every number of it has two decimals.
                if data.contains(['h', 'v', 'l', 'z']) {
                    continue;
                }
                for number in data
                    .split(['M', 'L', 'Z', ' ', ','])
                    .filter(|text| !text.is_empty())
                {
                    let decimals = number.split('.').nth(1).map(str::len);
                    assert_eq!(decimals, Some(2), "{piece:?} {number}");
                    checked += 1;
                }
            }
        }
        assert!(checked > 10_000);
    }

    /// The same ground gives the same text, wherever the map's own frame is: a piece is
    /// of its ground and says nothing of the map it was cut from.
    #[test]
    fn a_piece_does_not_know_the_frame_of_the_map_it_was_cut_from() {
        let (map, layout) = start();
        let before = layout.pieces();
        // A tile painted far from the map moves the map's bounds, and so its frame, a long way.
        let after = pieces_of(&map.painted(Place::new(60, 60), TileKind::Pasture));
        let same = before
            .fingerprints()
            .filter(|(piece, print)| {
                after
                    .fingerprints()
                    .any(|(other, other_print)| other == *piece && other_print == *print)
            })
            .count();
        let total = before.fingerprints().count();
        eprintln!("{same} of {total} pieces are the same after a tile far away moved the frame");
        assert!(same * 100 >= total * 70, "{same} of {total}");
        let sizes: BTreeMap<Piece, usize> = before
            .fingerprints()
            .map(|(piece, _)| (piece, before.svg(piece).unwrap().len()))
            .collect();
        assert!(sizes.values().all(|size| *size > 100));
    }

    /// The length of a part along its points, in metres.
    fn length_of(part: &crate::svg::sheet::Part) -> f64 {
        part.points
            .windows(2)
            .map(|pair| pair[0].distance(pair[1]))
            .sum::<f64>()
            + if part.closed && part.points.len() > 1 {
                part.points[0].distance(part.points[part.points.len() - 1])
            } else {
                0.0
            }
    }

    /// A dashed line is kept whole in every piece it crosses, so that no dash moves, which is
    /// only cheap while no dashed line is long. The longest on the start map is measured here.
    #[test]
    fn the_longest_dashed_line_is_short_enough_to_keep_whole() {
        let (_, layout) = start();
        let (sheet, _) = sheet_of(layout);
        let mut longest: (f64, usize, String) = (0.0, 0, String::new());
        let mut dashed_parts = 0;
        for group in &sheet.map {
            for shape in &group.shapes {
                let Shape::Path(path) = shape else { continue };
                if path.paint != Paint::Dashed {
                    continue;
                }
                for part in &path.parts {
                    dashed_parts += 1;
                    let length = length_of(part);
                    if length > longest.0 {
                        longest = (length, part.points.len(), path.attributes.clone());
                    }
                }
            }
        }
        eprintln!(
            "{dashed_parts} dashed parts, the longest {:.0} m in {} points: {}",
            longest.0, longest.1, longest.2
        );
        assert!(dashed_parts > 100);
        assert!(longest.0 < 500.0, "{:.0} m", longest.0);
    }

    fn square_path(paint: Paint, parts: Vec<crate::svg::sheet::Part>) -> PathShape {
        let Shape::Path(path) = PathShape::shape("fill=\"none\"".to_owned(), paint, parts) else {
            unreachable!()
        };
        path
    }

    #[test]
    fn a_drawn_way_is_carried_with_its_width_by_the_pieces_it_reaches_and_by_no_other() {
        let row = "pa pa pa pa pa pa pa pa pa pa pa pa\n";
        let text = format!("{row} {row}{row}");
        let plain = TileMap::parse(&text).unwrap();
        let (west, north) = Place::new(1, 1).centre();
        let way = crate::Way::new(
            crate::WayKind::Track,
            &[(west, north), (west + 25.0, north + 4.0)],
        )
        .unwrap();
        let drawn = plain.with_way(way.clone()).unwrap();
        let (before, after) = (pieces_of(&plain), pieces_of(&drawn));
        let prints = |pieces: &Pieces| -> BTreeMap<Piece, u64> { pieces.fingerprints().collect() };
        let (before_prints, after_prints) = (prints(&before), prints(&after));
        assert_eq!(
            before_prints.keys().collect::<Vec<_>>(),
            after_prints.keys().collect::<Vec<_>>()
        );
        let carrying: Vec<Piece> = after_prints
            .keys()
            .filter(|piece| {
                after
                    .paths(**piece)
                    .iter()
                    .any(|stretch| stretch.kind == crate::WayKind::Track)
            })
            .copied()
            .collect();
        let changed: Vec<Piece> = after_prints
            .iter()
            .filter(|(piece, print)| before_prints[*piece] != **print)
            .map(|(piece, _)| *piece)
            .collect();
        // The pieces that carry the way are the pieces that changed, and they are not all of them.
        assert!(!carrying.is_empty());
        assert_eq!(carrying, changed);
        assert!(carrying.len() < after_prints.len());
        // What a piece carries of the way is its stretches, of its kind, after those of the
        // generated path, which is a footpath.
        for piece in &carrying {
            let stretches = after.paths(*piece);
            let ours: Vec<&Stretch> = stretches
                .iter()
                .filter(|stretch| stretch.kind == crate::WayKind::Track)
                .collect();
            assert_eq!(ours.len(), 1);
            assert_eq!(ours[0].from, way.points()[0]);
            assert_eq!(ours[0].to, way.points()[1]);
            assert!(stretches.iter().all(|stretch| [
                crate::WayKind::Footpath,
                crate::WayKind::Track
            ]
            .contains(&stretch.kind)));
            assert_eq!(stretches.last(), Some(ours[0]));
        }
        // A track is not a footpath: the same line as another kind is another print.
        let footpath = crate::Way::new(crate::WayKind::Footpath, &way.points()).unwrap();
        let narrow = prints(&pieces_of(&plain.with_way(footpath).unwrap()));
        assert!(carrying
            .iter()
            .all(|piece| narrow[piece] != after_prints[piece]));
    }

    #[test]
    fn a_path_is_cut_by_how_it_is_painted_and_its_parts_are_written_in_order() {
        use crate::svg::sheet::Part;
        let window = Window::new(Point::new(0.0, 0.0), Point::new(10.0, 10.0));
        let line = |from: (f64, f64), to: (f64, f64)| {
            Part::line(
                vec![Point::new(from.0, from.1), Point::new(to.0, to.1)],
                false,
            )
        };
        // A line that crosses the window is a stretch of it; one outside is nothing; the parts
        // inside are as they are, in the order of their data and not of how they were given.
        let lines = square_path(
            Paint::Line,
            vec![
                line((2.0, 2.0), (4.0, 2.0)),
                line((-5.0, 5.0), (15.0, 5.0)),
                line((20.0, 0.0), (30.0, 0.0)),
                line((1.0, 1.0), (3.0, 1.0)),
            ],
        );
        assert_eq!(
            path_in(&lines, lines.parts.iter(), &window).unwrap(),
            "<path d=\"M0.00,5.00 L10.00,5.00 M1.00,1.00 L3.00,1.00 M2.00,2.00 L4.00,2.00\" fill=\"none\"/>\n"
        );
        let outside = square_path(Paint::Line, vec![line((20.0, 0.0), (30.0, 0.0))]);
        assert!(path_in(&outside, outside.parts.iter(), &window).is_none());
        // A dashed line is whole, even where it leaves the window.
        let dashed = square_path(Paint::Dashed, vec![line((-5.0, 5.0), (15.0, 5.0))]);
        assert_eq!(
            path_in(&dashed, dashed.parts.iter(), &window).unwrap(),
            "<path d=\"M-5.00,5.00 L15.00,5.00\" fill=\"none\"/>\n"
        );
        // A filled part that crosses is a polygon cut to the window, closed.
        let filled = square_path(
            Paint::Filled,
            vec![Part::line(
                vec![
                    Point::new(5.0, 5.0),
                    Point::new(15.0, 5.0),
                    Point::new(15.0, 8.0),
                    Point::new(5.0, 8.0),
                ],
                true,
            )],
        );
        assert_eq!(
            path_in(&filled, filled.parts.iter(), &window).unwrap(),
            "<path d=\"M5.00,5.00 L10.00,5.00 L10.00,8.00 L5.00,8.00 Z\" fill=\"none\"/>\n"
        );
        // A part with a ring of relative data is cut to relative data.
        let shaded = square_path(
            Paint::Filled,
            vec![Part::relative(vec![
                Point::new(5.0, 5.0),
                Point::new(15.0, 5.0),
                Point::new(15.0, 8.0),
                Point::new(5.0, 8.0),
            ])],
        );
        assert_eq!(
            path_in(&shaded, shaded.parts.iter(), &window).unwrap(),
            "<path d=\"M5.00,5.00h5.00v3.00h-5.00z\" fill=\"none\"/>\n"
        );
        // A ring of line (an unfilled closed part) is cut like a polygon, its cut sides in the margin.
        let ring = square_path(
            Paint::Line,
            vec![Part::line(
                vec![
                    Point::new(5.0, 5.0),
                    Point::new(15.0, 5.0),
                    Point::new(15.0, 8.0),
                ],
                true,
            )],
        );
        assert!(path_in(&ring, ring.parts.iter(), &window)
            .unwrap()
            .contains(" Z\""));
    }
}
