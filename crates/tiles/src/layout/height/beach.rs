//! The bar and the muis of a sandy beach. Between high and low water a beach of the Dutch coast has a
//! bar of sand along it, with a trough on its landward side, and the bar is cut every hundred or two
//! hundred metres by a mui: a deeper channel through it, across the beach, through which the water in
//! the trough runs back to the sea (Pascal, 2026-12-13, with a photograph: the trough keeps water like
//! a pool at low tide, and the mui is known for its dangerous current). At low tide the trough holds
//! its water up to the mui's sill, and a thin stream runs out through the mui down to the sea.
//!
//! The sizes, from Masselink, Kroon and Davidson-Arnott, *Morphodynamics of intertidal bars in wave-
//! dominated coastal settings* (Geomorphology 73, 2006): an intertidal bar rarely stands more than a
//! metre above its trough, the steep slip-face bars 0.5 to 0.75 m; and on the Holland coast the
//! intertidal rips cut the bars about every 200 m, irregularly (Argus video at Noordwijk: 243 m on
//! average; another Dutch study 131 m). Where on the beach the bar lies, how wide a mui is and how
//! high its sill stands are by eye, from the photograph.
//!
//! How many muis are open, how far out the bar lies and how high it stands are those of the days since a storm
//! (`bar_state.rs`): a map that says nothing gets the beach as it is described here, which is that of five to
//! fourteen days after one.

use std::sync::Arc;

use crate::kinds::{rules, Role, TileKind, TIDE_RANGE_METRES};
use crate::landmark::GROYNE_SECTION_METRES;
use crate::layout::index::{Segment, SegmentIndex};
use crate::point::{smoothstep, Point};
use crate::random::Random;

use super::bar_state::BarState;
use super::drainage::{STEEPEST_SIDE, WIDE_FOR_DEEP};
use super::scour::{SCOURING_SPEED, TIDE_PERIOD_SECONDS};

/// How much higher the bar's crest stands than the bottom of its trough, in metres: the upper end of
/// the slip-face bars' 0.5 to 0.75 m (Masselink, Kroon and Davidson-Arnott 2006). The usual: after a storm
/// and after weeks of calm it stands lower (`BarState::relief`).
pub(super) const BAR_RELIEF: f64 = 0.75;

/// Where the bar and its trough begin and end, as shares of the way from the high-water line to the
/// low-water line: the trough from a fifth of the way, the bar's seaward foot just short of low water.
/// By eye, from the photograph (the trough near the dry beach, the bar's foot in the surf). The usual: the
/// days since a storm move them together (`BarState::shift`).
const FROM: f64 = 0.2;
const TO: f64 = 0.93;

/// How deep the sill of a mui is below high water, in metres: the level the trough keeps its water at
/// when the tide is out. By eye: 0.5 m above low water, so the trough holds a pool of about 0.25 m at
/// its deepest (at 0.4 m above low water a pool of 0.15 m showed the sand through it, hardly water).
pub(super) const SILL: f64 = 0.9;

/// How deep the water that runs out of the trough through a mui is, in metres. By eye.
const MUI_WATER: f64 = 0.15;

/// Half the width of a mui's channel, and how far its sides run, in metres: 20 m across, by eye from
/// the photograph, with sides of 8 m (about 1 in 11 down from the crest), by eye. The usual width: just after a
/// storm a mui is wider (`BarState::width`).
const MUI_HALF_WIDTH: f64 = 10.0;
const MUI_SIDE: f64 = 8.0;

/// The least and the most metres from one place a mui may be to the next along a stretch with a bar, in the
/// usual state (`BarState::spacing`). Not every place has one (`BarState::chances`), and not every stretch has a bar, so an open mui comes about every
/// 600 m of beach, irregularly: 10 to 30 muis, each 15 to 30 m wide, on 10 km of Dutch beach at low tide
/// (Pascal, 2026-12-14, from a summary with no source given). The Argus studies found them closer, 131 and
/// 243 m apart on average, irregular (Quartel 2009, at Noordwijk over 15 months; Joosse 2021, LiDAR over
/// three months); at that a map's beach read as cut everywhere (Pascal: "too many muis").
const MUI_SPACING: (f64, f64) = (120.0, 300.0);

/// How much of its channel a filled mui keeps: a shallow dip across the bar, too high for the trough's
/// water to run out through it at low tide. By eye: at 0.35 it read as one more mui.
const FILLED: f64 = 0.2;

/// How long a closed shore of sand must be, in metres, for its beach to have a bar and muis: an island
/// smaller than about 600 m across has neither. A bar and its rips are a long beach's, where the waves come
/// in along a straight shore; round a small island they bend round it and meet behind it (Pascal, with a
/// picture of an islet ringed by a bar and a mui: "they don't have a mui in most cases if they're that
/// small"). By eye.
const ISLAND_SHORE: f64 = 2000.0;

/// How long a stretch of beach with a bar is, and a stretch of plain beach with none, in metres, the least
/// and the most, and the share of a shore's first stretch that has a bar. A beach is not barred all along:
/// bars come and go along the shore, weld onto the beach and are cut through (Masselink, Kroon and
/// Davidson-Arnott 2006), and a map's beach barred all along read as all muis (Pascal, 2026-12-14: "there
/// should be parts that are just beach"). By eye, so that about two thirds of a long beach has a bar.
const BAR_STRETCH: (f64, f64) = (300.0, 1200.0);
const PLAIN_STRETCH: (f64, f64) = (150.0, 500.0);
const BAR_SHARE: f64 = 0.7;

/// How far the bar fades in and out at the end of a stretch of plain beach, each way, in metres. By eye:
/// at 50 m a bar's end read as cut off square.
const PLAIN_FADE: f64 = 120.0;

/// How far apart the beach posts (strandpalen) stand along a sandy shore, in metres: 250 m, the posts
/// between the main ones a kilometre apart (Rijkswaterstaat, Kustlijnkaarten 2024; the main ones on its
/// maps of Texel and Ameland, from Pascal). All are drawn as the main post of Pascal's model: on a map of a
/// few kilometres a post a kilometre was one or two, and every 250 m is not wrong (Pascal, 2026-12-14).
const POST_SPACING: f64 = 250.0;

/// How far up the beach from the high-water line a post stands, in metres. By eye: on the dry beach, short
/// of the dune's foot.
const POST_INLAND: f64 = 12.0;

/// How long a groyne (strekdam) reaches out from the high-water line, in metres. The Holland coast's groynes are
/// broad-crested dams of stone about 200 m long and about 200 m apart (a TU Delft study of the Holland coast's
/// groynes); here they stand as far apart as the beach posts, halfway between two (`groyned`; Pascal, 2026-12-18:
/// "Generator, regular", about 250 m).
const GROYNE_LENGTH: f64 = 200.0;

/// How far under high water a groyne's crest stands, all along it, in metres: just under it. The map app draws the
/// sea as a sheet at high water's level and hides whatever is under it, so a groyne's heap of boulders
/// (`LandmarkKind::GroyneStones`) stands on the crest and shows above the water at every tide, as a dam of rubble
/// does in the surf (Pascal, with a photograph, wanted the stones in 3D). A real groyne's head is often under high
/// water; one drawn so would show nothing of its stones but at low water, painted flat. Just under it and not at
/// it, so the water's field has a depth over the crest (at high water's level the crest read as no bed at all and
/// the drawing's sea showed between the boulders).
const GROYNE_TOP: f64 = 0.05;

/// Half the width of a groyne's crest, and how far its sides run out for each metre down, in metres: a crest of
/// 4 m, two or three boulders across as in Pascal's photographs of groynes of rubble (a crest of 6 m read as a
/// broad road of stones), with sides of 1 in 2, about as steep as loose stones lie. By eye.
const GROYNE_CREST_HALF: f64 = 2.0;
const GROYNE_SIDE: f64 = 2.0;

/// How deep the deepest bed is that a groyne's side runs down to, in metres: the sea's even floor, 2.5 m.
const GROYNE_DEEPEST: f64 = 2.5;

/// How far from a groyne's middle its stones reach, in metres: where its side meets the deepest bed.
const GROYNE_REACH: f64 = GROYNE_CREST_HALF + GROYNE_DEEPEST * GROYNE_SIDE;

/// How far from a groyne's middle its stones are painted on the bed, in metres, fading out over the last two: its
/// side meets a bed 1.5 m deep there. To its full reach, over the beach's shallow bed near the high-water line, the
/// stones lay a broad dark apron beside the boulders at low tide. By eye.
const GROYNE_STONES_OUT: f64 = GROYNE_CREST_HALF + 1.5 * GROYNE_SIDE;

/// How far along the shore from a groyne's middle it holds the sand the waves drive along it, in metres: the
/// trough behind the bar is filled up to the beach's own slope within `GROYNE_HOLDS.0` of it, less and less of it
/// out to `GROYNE_HOLDS.1`, so the trough's water stands clear of a groyne at low tide (Pascal, 2026-12-18, of the
/// trough's water running up to the stones on both sides: "The water probably wouldn't go to that point"). By eye.
const GROYNE_HOLDS: (f64, f64) = (15.0, 40.0);

/// How far along the shore from a groyne's middle the mui beside it is, in metres: the water the groyne turns
/// runs out by it (a rip at a groyne; Pascal, 2026-12-14, from nl.wikipedia "Muistroom": "regular, often one by
/// each"). Its side where the sand the groyne holds all of the trough ends, so it is the trough's outlet next to
/// the groyne. Its middle at the end of the sand held, 50 m out, it drew little water: the rip ran out along the
/// groyne's side instead.
const MUI_BESIDE: f64 = GROYNE_HOLDS.0 + MUI_HALF_WIDTH;

/// How far up the beach from the high-water line a groyne's boulders or poles go on, in metres: a groyne starts on
/// the dry beach, as in Pascal's photographs, not at the water's edge. By eye.
const GROYNE_INLAND: f64 = 20.0;

/// How far along the shore each way the shore's way is measured where a groyne leaves it, in metres: the
/// high-water line wiggles over a few metres, and a groyne square to one of its short segments ran out aslant. By
/// eye.
const GROYNE_SHORE_SPAN: f64 = 40.0;

/// How far along the shore from a groyne a mui by chance keeps, in metres: none comes so near one that it reads as
/// a second mui of the groyne. By eye.
const GROYNE_CLEAR: f64 = 70.0;

/// How far from every shore a groyne's head keeps, and its middle, as a share of how far out each is: a groyne is
/// built out into open sea from a straight beach, and one placed where the shore turns into a bay ran across the
/// bay along its other shore (the bench's sea bay). By eye.
const GROYNE_OPEN: f64 = 0.75;

/// The share of the shores of sand whose groynes are rows of wooden poles (paalhoofden) rather than dams of stone.
/// The Dutch coast has both (Pascal, 2026-12-18, with photographs: "netherlands has 2 kinds wood poles and stone"):
/// stone along the Holland coast, poles along Zeeland's and in places on the islands. A shore's groynes are all of
/// one kind, as a stretch of real coast is; which, a hash of the seed and the shore's first point picks. Half, by eye.
const POLES_SHARE: f64 = 0.5;

/// What a groyne is built of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Built {
    /// A dam of stones: part of the sea's bed, so the waves break on it and the water goes round it, and a heap
    /// of boulders on its crest the map app draws from a model (`LandmarkKind::GroyneStones`).
    OfStone,
    /// Two rows of wooden poles set close: they stand on the bed and leave it as it is, the water going through
    /// between them, and the map app draws them from a model (`LandmarkKind::GroynePoles`).
    OfPoles,
}

/// A groyne: a dam of stones or a row of poles from the high-water line out into the sea, square to the shore.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Groyne {
    /// Where it leaves the high-water line.
    pub(super) root: Point,
    /// Where its head is, out in the sea.
    pub(super) head: Point,
    pub(super) built: Built,
}

impl Groyne {
    /// The box it shapes the bed over, west and south then east and north: its stones, and the sand it holds
    /// in the trough beside it.
    pub(super) fn bounds(&self) -> (Point, Point) {
        let reach = GROYNE_REACH.max(GROYNE_HOLDS.1);
        let reach = Point::new(reach, reach);
        (
            Point::new(self.root.x.min(self.head.x), self.root.y.min(self.head.y)) - reach,
            Point::new(self.root.x.max(self.head.x), self.root.y.max(self.head.y)) + reach,
        )
    }
}

/// A stretch of plain beach, with no bar, along a shore of sand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Plain {
    /// Its middle on the high-water line.
    pub(super) at: Point,
    /// Half its length along the shore, in metres.
    pub(super) half: f64,
}

/// A mui through a beach's bar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Mui {
    /// Where it meets the high-water line.
    pub(super) at: Point,
    /// How much of its channel it has: 1 open, `FILLED` filled in.
    pub(super) open: f64,
}

/// Where a marsh's creek comes out in the sea, as the creeks are laid (`layout::creeks`): the point
/// past the door it ends at, the point before it, the marsh's kind, which region it is (its place in the
/// regions) and the box round it, and the tide's prism of the marsh it drains, in cubic metres.
#[derive(Debug)]
pub(super) struct Outlet {
    pub(super) marsh: TileKind,
    pub(super) region: usize,
    pub(super) basin: (Point, Point),
    pub(super) at: Point,
    pub(super) before: Point,
    pub(super) prism: f64,
    /// The creeks of its marsh near where it comes out (`slufter::channels`).
    pub(super) channels: Arc<SegmentIndex>,
}

/// A zwin: a marsh's creek out through a gap in a sandy coast (De Slufter on Texel), and its channel on over
/// the sand to past the low-water line, the way the water runs.
#[derive(Debug)]
pub(super) struct Zwin {
    /// The kind of the marsh it drains, which the gap through the dunes is painted with.
    pub(super) marsh: TileKind,
    /// Which region the marsh is, its place in the regions: the slufter behind the gap (`slufter.rs`).
    pub(super) region: usize,
    /// The lowest and the highest corner of the box round that marsh.
    pub(super) basin: (Point, Point),
    /// Where the creek comes out, on the high-water line.
    pub(super) at: Point,
    /// Its channel's line, from over the creek's end out: each step up the distance from the shore, which on
    /// a straight beach is square to it and in an inlet down its middle and out through its mouth.
    pub(super) course: Vec<Point>,
    /// The creeks of its marsh near where it comes out, along which the sea's sand is washed in
    /// (`slufter::sand`).
    pub(super) channels: Arc<SegmentIndex>,
    /// Half the width of its channel's floor where it comes out, in metres.
    pub(super) half: f64,
    /// How deep its water runs on its floor at the ebb's strongest, in metres: how deep its floor lies below
    /// the beach.
    deep: f64,
}

/// How long a marsh's shore on open water is at most for its creek to come out through a gap, a zwin, in
/// metres: five hexes, by eye. A marsh with a longer shore on the sea or a river's mouth lies open to it, a
/// salt marsh on the coast (kwelder), not a basin behind the dunes.
pub(super) const ZWIN_MOUTH: f64 = 150.0;

/// How far from a creek's outlet a shore of sand is at most for it to be a zwin, in metres: three hexes. A
/// creek out of a marsh that has no sandy coast near it (a kwelder on a sea of mud) runs out on its own bed.
const ZWIN_SAND: f64 = 90.0;

/// How deep the tide floods a salt marsh, on average over its area, in metres: the prism the zwin carries out
/// each tide is the marsh's area times this. A salt marsh lies about at mean high water and the spring tides
/// cover it by a few decimetres; by eye.
pub(super) const ZWIN_FLOODED: f64 = 0.3;

/// How far from the border of a river's mouth the bar has faded in, in metres, and no mui is nearer:
/// the mouth has its own flats and channels (`scour.rs`, `drainage.rs`). By eye; at 200 m the start
/// map's beach, 550 m between the map's edge and the mouth, kept one mui of three.
const MOUTH_CLEAR: (f64, f64) = (40.0, 100.0);

/// What the heights' prints read a beach from (`Beach::parts`): its shores, its mouths, its zwins, muis, plain
/// stretches and groynes, how far from a mui its channel reaches, and how its bar and muis stand.
pub(super) type Parts<'a> = (
    &'a SegmentIndex,
    &'a SegmentIndex,
    &'a [Zwin],
    &'a [Mui],
    &'a [Plain],
    &'a [Groyne],
    f64,
    BarState,
);

/// A beach's bar and muis along the sea's shores of sand.
#[derive(Debug)]
pub(super) struct Beach {
    /// How the bar and the muis stand, as the days since a storm left them.
    state: BarState,
    /// The sea's shores of land, each segment owned by its chain.
    shores: SegmentIndex,
    /// For each chain, whether it is a shore of sand with a bar: a beach, not a small island's nor a
    /// pocket beach's (`pocket.rs`).
    sandy: Vec<bool>,
    /// The borders between the sea and a lake, a river's mouth, and where each zwin comes out.
    mouths: SegmentIndex,
    /// The zwins, each with its channel over the beach.
    pub(super) zwins: Vec<Zwin>,
    /// The muis through the bar.
    pub(super) muis: Vec<Mui>,
    /// The stretches of plain beach, with no bar.
    pub(super) plains: Vec<Plain>,
    /// Where the beach posts stand.
    pub(super) posts: Vec<Post>,
    /// The groynes along the shores of sand, and the line of each, owned by its number.
    pub(super) groynes: Vec<Groyne>,
    groyne_lines: SegmentIndex,
    /// How far out from the high-water line the low-water line is on the sea's bed, in metres.
    low_water_out: f64,
    /// The box round the shores of sand, west and south then east and north.
    sandy_box: Option<(Point, Point)>,
}

impl Beach {
    /// The beach of the sea along `chains`: each with its line, whether it is closed, its two grounds
    /// and whether it lies between two open waters (a mouth), with its bar and muis standing as they do
    /// `days_since_storm` after a storm (`BarState::after`). A shore that is more a pocket beach than a coast
    /// (`pocket`, each chain's share, `None` on a map with none: `pocket::is_pocket`) has none of the long coast's bar, muis, groynes or
    /// posts. `None` on a map with no sea.
    pub(super) fn new(
        bounds: (Point, Point),
        chains: &[(&[Point], bool, (TileKind, TileKind))],
        pocket: Option<&[f64]>,
        outlets: &[Outlet],
        in_the_sea: &dyn Fn(Point) -> bool,
        seed: u64,
        days_since_storm: Option<u32>,
    ) -> Option<Beach> {
        let state = BarState::after(days_since_storm);
        let is_sea =
            |ground: TileKind| matches!(rules(ground).role, Role::OpenWater(bed) if bed.sea);
        let is_open = |ground: TileKind| matches!(rules(ground).role, Role::OpenWater(_));
        let sea = TileKind::ALL
            .into_iter()
            .find_map(|kind| match rules(kind).role {
                Role::OpenWater(bed) if bed.sea => Some(bed),
                _ => None,
            })?;
        let mut shores = Vec::new();
        let mut mouths = Vec::new();
        let mut sandy = vec![false; chains.len()];
        let mut muis = Vec::new();
        let mut plains = Vec::new();
        let mut posts = Vec::new();
        let mut groynes = Vec::new();
        let mut sandy_box: Option<(Point, Point)> = None;
        for (owner, (line, closed, (first, second))) in chains.iter().enumerate() {
            if !is_sea(*first) && !is_sea(*second) {
                continue;
            }
            let segments = crate::layout::index::segments_of(line, *closed, owner);
            if is_open(*first) && is_open(*second) {
                mouths.extend(segments);
                continue;
            }
            let length: f64 = segments
                .iter()
                .map(|segment| segment.start.distance(segment.end))
                .sum();
            sandy[owner] = (*first == TileKind::Sand || *second == TileKind::Sand)
                && !(*closed && length < ISLAND_SHORE)
                && !pocket.is_some_and(|shares| super::pocket::is_pocket(shares[owner]));
            if sandy[owner] {
                let (placed_muis, placed_plains) = placed(&segments, seed, &state);
                muis.extend(placed_muis);
                plains.extend(placed_plains);
                groynes.extend(groyned(&segments, *closed, is_sea(*first), seed));
                posts.extend(posted(&segments, *closed, is_sea(*first), seed));
                for point in segments
                    .iter()
                    .flat_map(|segment| [segment.start, segment.end])
                {
                    let (low, high) = sandy_box.get_or_insert((point, point));
                    *low = Point::new(low.x.min(point.x), low.y.min(point.y));
                    *high = Point::new(high.x.max(point.x), high.y.max(point.y));
                }
            }
            shores.extend(segments);
        }
        if shores.is_empty() {
            return None;
        }
        let shores = SegmentIndex::new(bounds, shores);
        let low_water_out = TIDE_RANGE_METRES / sea.slope;
        let zwins: Vec<Zwin> = outlets
            .iter()
            .filter_map(|outlet| zwin(outlet, &shores, &sandy, low_water_out, in_the_sea, seed))
            .collect();
        // a zwin is a mouth to the bar, the groynes, the muis and the posts: they keep clear of it
        mouths.extend(zwins.iter().enumerate().flat_map(|(owner, zwin)| {
            zwin.course.windows(2).map(move |pair| Segment {
                start: pair[0],
                end: pair[1],
                owner,
            })
        }));
        let mouths = SegmentIndex::new(bounds, mouths);
        // a groyne out into open sea, clear of a mouth
        groynes.retain(|(groyne, _): &(Groyne, Point)| {
            let clear =
                |point: Point, out: f64| shores.nearest(point, out, |_| true) >= GROYNE_OPEN * out;
            mouths.nearest(groyne.root, MOUTH_CLEAR.1, |_| true) >= MOUTH_CLEAR.1
                && clear(groyne.head, GROYNE_LENGTH)
                && clear((groyne.root + groyne.head) * 0.5, GROYNE_LENGTH / 2.0)
        });
        // a mui by each groyne, and those by chance only between them
        muis.retain(|mui: &Mui| {
            groynes
                .iter()
                .all(|(groyne, _)| mui.at.distance(groyne.root) >= GROYNE_CLEAR)
        });
        // each groyne's own, open or filled in as `BarState::held_open` says, by a hash of the groyne's place so
        // that the same ones fill first as the days go on
        muis.extend(groynes.iter().map(|(groyne, beside)| Mui {
            at: groyne.root + *beside * MUI_BESIDE,
            open: if crate::random::cell_unit(
                seed,
                groyne.root.x.round() as i64,
                groyne.root.y.round() as i64,
                0x0068_6f6c,
            ) < state.held_open
            {
                1.0
            } else {
                FILLED
            },
        }));
        let groynes: Vec<Groyne> = groynes.into_iter().map(|(groyne, _)| groyne).collect();
        muis.retain(|mui: &Mui| mouths.nearest(mui.at, MOUTH_CLEAR.1, |_| true) >= MOUTH_CLEAR.1);
        let groyne_lines = SegmentIndex::new(
            bounds,
            groynes
                .iter()
                .enumerate()
                .map(|(owner, groyne)| Segment {
                    start: groyne.root,
                    end: groyne.head,
                    owner,
                })
                .collect(),
        );
        posts.retain(|post: &Post| {
            mouths.nearest(post.at, MOUTH_CLEAR.1, |_| true) >= MOUTH_CLEAR.1
        });
        Some(Beach {
            state,
            shores,
            sandy,
            mouths,
            zwins,
            muis,
            plains,
            posts,
            groynes,
            groyne_lines,
            low_water_out,
            sandy_box,
        })
    }

    /// Where the bar and its trough begin and end, as shares of the way from the high-water line to the
    /// low-water line (`BarState::span`).
    fn span(&self) -> (f64, f64) {
        self.state.span()
    }

    /// How deep below high water the bar's crest stands where the bar is whole (`BarState::crest_fall`).
    pub(super) fn crest_fall(&self) -> f64 {
        self.state.crest_fall()
    }

    /// Half the width of a mui's channel, in metres.
    fn mui_half_width(&self) -> f64 {
        MUI_HALF_WIDTH * self.state.width
    }

    /// The box round the shores of sand, west and south then east and north: `None` with none.
    pub(super) fn sandy_box(&self) -> Option<(Point, Point)> {
        self.sandy_box
    }

    /// How far out from the high-water line the low-water line is, in metres.
    pub(super) fn low_water_out(&self) -> f64 {
        self.low_water_out
    }

    /// How far `point` is from the sea's nearest shore of land, in metres, up to `cap`.
    pub(super) fn distance_to_land(&self, point: Point, cap: f64) -> f64 {
        self.shores.nearest(point, cap, |_| true)
    }

    /// Where `point` lies on the beach: how far from the high-water line, and how much of the bar
    /// is there (1 on a beach of sand away from a mouth, nothing where the nearest shore is not sand).
    fn place(&self, point: Point) -> (f64, f64) {
        // nothing is asked beyond the band the bar and the muis lie in, which most of the sea is not
        let cap = self.low_water_out * 1.1;
        let from_land = self.shores.nearest(point, cap, |_| true);
        if from_land >= cap || from_land < self.span().0 * self.low_water_out {
            return (from_land, 0.0);
        }
        (from_land, self.bar_at(point, from_land, cap))
    }

    /// How much of the bar there is at `point`, `from_land` metres from the sea's nearest shore:
    /// none where the nearest shore is not sand or near a river's mouth.
    pub(super) fn bar_at(&self, point: Point, from_land: f64, cap: f64) -> f64 {
        let from_sand = self
            .shores
            .nearest(point, cap + 10.0, |owner| self.sandy[owner]);
        let on_sand = 1.0 - smoothstep(2.0, 10.0, from_sand - from_land);
        if on_sand == 0.0 {
            return 0.0;
        }
        let from_mouth = self.mouths.nearest(point, MOUTH_CLEAR.1, |_| true);
        let away_from_mouth = on_sand * smoothstep(MOUTH_CLEAR.0, MOUTH_CLEAR.1, from_mouth);
        if away_from_mouth == 0.0 {
            return 0.0;
        }
        // and none along a stretch of plain beach; how far along the shore from its middle is found as a
        // mui's is, from the distances alone
        let plain = self
            .plains
            .iter()
            .map(|plain| {
                let away = point.distance(plain.at);
                if away > from_land + plain.half + PLAIN_FADE + 1.0 {
                    return 0.0;
                }
                let along = (away * away - from_land * from_land).max(0.0).sqrt();
                1.0 - smoothstep(plain.half - PLAIN_FADE, plain.half + PLAIN_FADE, along)
            })
            .fold(0.0, f64::max);
        away_from_mouth * (1.0 - plain)
    }

    /// How much of a mui there is at `point`, `from_land` metres from the high-water line: 1 in an open
    /// one's channel, `FILLED` in a filled one's, nothing away from them. How far along the shore the point is from a mui is found from
    /// the distances alone: on a straight shore the distance to the mui's foot is the hypotenuse.
    fn in_a_mui(&self, point: Point, from_land: f64) -> f64 {
        let half_width = self.mui_half_width();
        let reach = half_width + MUI_SIDE;
        self.muis
            .iter()
            .map(|mui| {
                let away = point.distance(mui.at);
                if away > from_land + reach + 1.0 {
                    return 0.0;
                }
                let along = (away * away - from_land * from_land).max(0.0).sqrt();
                mui.open * (1.0 - smoothstep(half_width - MUI_SIDE, reach, along))
            })
            .fold(0.0, f64::max)
    }

    /// The share `0..1` of the way from the high-water line to the low-water line.
    fn share(&self, from_land: f64) -> f64 {
        from_land / self.low_water_out
    }

    /// How deep the bed is at `point` below high water, where the sea's bed alone is `base` deep:
    /// with the trough and the bar, and where a mui cuts the bar, its channel. `from_shore` is how
    /// far the bed is from a shore of any open water, no farther than from the sea's own: a point
    /// outside the band the bar lies in is answered without a search.
    pub(super) fn depth(&self, point: Point, base: f64, from_shore: f64) -> f64 {
        let depth = self.over_the_groynes(point, self.barred(point, base, from_shore));
        self.through_the_zwins(point, base, depth)
    }

    /// How deep the bed is at `point` where it is `depth` deep without the zwins and `base` deep with nothing of
    /// the beach's: a zwin's channel is a groove its water's depth into the beach's own bed, with its sides at
    /// `STEEPEST_SIDE`, out to the low-water line and shoaling into the bed past it.
    fn through_the_zwins(&self, point: Point, base: f64, depth: f64) -> f64 {
        self.zwins
            .iter()
            .filter_map(|zwin| self.groove(zwin, point))
            .fold(depth, |depth, groove| depth.max(base + groove))
    }

    /// How deep a zwin's groove is into the beach's bed at `point`, or `None` where it is not.
    fn groove(&self, zwin: &Zwin, point: Point) -> Option<f64> {
        let reach = zwin.half * ZWIN_FAN + zwin.deep / STEEPEST_SIDE;
        let across = zwin
            .course
            .windows(2)
            .map(|pair| point.distance_to_segment(pair[0], pair[1]))
            .fold(f64::INFINITY, f64::min);
        if across >= reach {
            return None;
        }
        // flaring out over the beach to `ZWIN_FAN` times as wide at the low-water line, as shallow as it is wider
        // (the same water through it), and shoaling into the sea's bed past it
        let end = self.low_water_out * 1.2;
        let from_land = self.shores.nearest(point, end, |_| true);
        let wider = 1.0 + (ZWIN_FAN - 1.0) * smoothstep(0.0, self.low_water_out, from_land);
        let (half, deep) = (zwin.half * wider, zwin.deep / wider);
        let deep = deep * (1.0 - smoothstep(self.low_water_out, end, from_land));
        let groove = deep - (across - half).max(0.0) * STEEPEST_SIDE;
        (groove > 0.0).then_some(groove)
    }

    /// How deep the bed is at `point` where it is `depth` deep without the groynes: a groyne's crest stands
    /// `GROYNE_TOP` under high water and its sides slope down to the bed, round its head too.
    fn over_the_groynes(&self, point: Point, depth: f64) -> f64 {
        let mut shallowest = depth;
        self.groyne_lines.within(point, GROYNE_REACH, |line| {
            if self.groynes[line.owner].built == Built::OfStone {
                let out = (line.distance(point) - GROYNE_CREST_HALF).max(0.0);
                shallowest = shallowest.min(GROYNE_TOP + out / GROYNE_SIDE);
            }
        });
        shallowest
    }

    /// How much of the ground at `point` is a groyne's stones, 0 to 1: all of its crest and sides, fading out to
    /// none by `GROYNE_STONES_OUT`. A share rather than a yes or no, so a consumer that samples it coarsely (the map
    /// app's far meshes) has its edge where it is, not stepped by its samples.
    pub(super) fn groyne_stones(&self, point: Point) -> f64 {
        let mut nearest = GROYNE_REACH;
        self.groyne_lines.within(point, GROYNE_REACH, |line| {
            if self.groynes[line.owner].built == Built::OfStone {
                nearest = nearest.min(line.distance(point));
            }
        });
        smoothstep(GROYNE_STONES_OUT, GROYNE_STONES_OUT - 2.0, nearest)
    }

    /// How much of the trough a groyne's sand fills at `point`, 0 to 1: all of it within `GROYNE_HOLDS.0` of a
    /// groyne of either kind, none beyond `GROYNE_HOLDS.1`.
    fn held(&self, point: Point) -> f64 {
        let mut nearest = GROYNE_HOLDS.1;
        self.groyne_lines.within(point, GROYNE_HOLDS.1, |line| {
            nearest = nearest.min(line.distance(point));
        });
        smoothstep(GROYNE_HOLDS.1, GROYNE_HOLDS.0, nearest)
    }

    /// Whether a groyne's stones come within the box from `low` (west and south) to `high`.
    pub(super) fn groynes_reach(&self, low: Point, high: Point) -> bool {
        self.groynes
            .iter()
            .filter(|groyne| groyne.built == Built::OfStone)
            .any(|groyne| {
                let (from, to) = groyne.bounds();
                from.x <= high.x && to.x >= low.x && from.y <= high.y && to.y >= low.y
            })
    }

    /// Where the stretches of the groynes `built` so stand, each `GROYNE_SECTION_METRES` long, from `GROYNE_INLAND`
    /// up the beach out to the head: the middle of each, and which way it is turned, counter-clockwise from east in
    /// radians. Every other one is turned round, so its poles or boulders are not the one before's over again.
    pub(super) fn stretches(&self, built: Built) -> Vec<(Point, f64)> {
        self.groynes
            .iter()
            .filter(|groyne| groyne.built == built)
            .flat_map(|groyne| {
                let way = groyne.head - groyne.root;
                let length = way.length();
                let turn = way.y.atan2(way.x);
                let stretches = ((length + GROYNE_INLAND) / GROYNE_SECTION_METRES).floor() as usize;
                (0..stretches).map(move |index| {
                    let along =
                        ((index as f64 + 0.5) * GROYNE_SECTION_METRES - GROYNE_INLAND) / length;
                    let round = if index % 2 == 0 {
                        0.0
                    } else {
                        std::f64::consts::PI
                    };
                    (groyne.root + way * along, turn + round)
                })
            })
            .collect()
    }

    /// The depth of the bed with the bar, its trough and the muis, without the groynes (`depth`).
    fn barred(&self, point: Point, base: f64, from_shore: f64) -> f64 {
        if from_shore >= self.low_water_out * 1.1 {
            return base;
        }
        let (from_land, bar) = self.place(point);
        if bar == 0.0 {
            return base;
        }
        let share = self.share(from_land);
        let mut relief = bar * self.relief(share);
        // the trough (deeper, so more than nothing), not the bar, is filled by a groyne's sand
        if relief > 0.0 {
            relief *= 1.0 - self.held(point);
        }
        let with_bar = base + relief;
        let mui = self.in_a_mui(point, from_land);
        if mui == 0.0 {
            return with_bar;
        }
        // the mui keeps the trough and cuts the bar down to its channel
        let channel = self
            .channel_floor(share)
            .map_or(base + relief.max(0.0), |floor| {
                (base + relief.max(0.0)).max(base + bar * (floor - base).max(0.0))
            });
        with_bar + mui * (channel - with_bar)
    }

    /// How much deeper the trough and how much shallower the bar make the bed, `share` of the way out
    /// (`BarState::relief`).
    fn relief(&self, share: f64) -> f64 {
        self.state.relief_at(share)
    }

    /// The share of the way out where the bar's crest is.
    fn crest(&self) -> f64 {
        self.state.crest()
    }

    /// The floor of a mui's channel below high water, `share` of the way out: from the trough's bottom
    /// on, its water's depth below the level it stands at, which is the sill's as far as the crest and
    /// falls from there to low water at the low-water line. `None` landward of the trough's bottom.
    fn channel_floor(&self, share: f64) -> Option<f64> {
        let (from, to) = self.span();
        let trough = from + TROUGH * (to - from);
        if share < trough || share > 1.1 {
            return None;
        }
        Some(self.stand(share) + MUI_WATER * (1.0 - smoothstep(to, 1.1, share)))
    }

    /// The level a mui's water stands at below high water when the tide is out, `share` of the way.
    fn stand(&self, share: f64) -> f64 {
        let crest = self.crest();
        if share <= crest {
            return SILL;
        }
        SILL + (TIDE_RANGE_METRES - SILL) * ((share - crest) / (1.0 - crest)).min(1.0)
    }

    /// A print of all `stand_at` reads: the shores with, for each segment, whether its chain is a
    /// shore of sand, the mouths, the muis, the plain stretches, how the bar and muis stand and how far
    /// out low water is. Not
    /// `sandy` as it is: it is as long as the map has chains, so it differs after any edit that
    /// makes a border anywhere, and only the shores' own chains are asked of it.
    pub(super) fn print(&self) -> u64 {
        let sandy: Vec<bool> = self
            .shores
            .segments()
            .iter()
            .map(|segment| self.sandy[segment.owner])
            .collect();
        super::prints::text(&(
            &self.shores,
            sandy,
            &self.mouths,
            &self.zwins,
            &self.muis,
            &self.plains,
            &self.groynes,
            self.state,
            self.low_water_out,
        ))
    }

    /// How far below high water the water at `point` falls at most when the tide is out, where the
    /// beach keeps it: in the trough up to the mui's sill, and in a mui as its water runs out. `None`
    /// where it falls with the tide.
    pub(super) fn stand_at(&self, point: Point) -> Option<f64> {
        // in a zwin's groove its water runs at the beach's own level, which reaches low water at the
        // low-water line
        if self
            .zwins
            .iter()
            .any(|zwin| self.groove(zwin, point).is_some())
        {
            let from_land = self.shores.nearest(point, self.low_water_out, |_| true);
            let level = TIDE_RANGE_METRES * (from_land / self.low_water_out).min(1.0);
            return (level < TIDE_RANGE_METRES).then_some(level);
        }
        let (from_land, bar) = self.place(point);
        if bar == 0.0 {
            return None;
        }
        let share = self.share(from_land);
        if !(self.span().0..=1.1).contains(&share) {
            return None;
        }
        if share <= self.crest() {
            // the trough holds its water up to the mui's sill, or where the bar fades out at the end of a
            // stretch, up to its crest, which sinks with it, so the pool shrinks and ends of itself (held
            // to the sill alone, it stopped at a line across the trough). The sea's bed under the crest is
            // taken as the beach's even slope, which reaches low water at the low-water line.
            // Where there is hardly a bar it holds nothing, so the level goes on down to low water: the
            // level a sample's water falls to must not jump, or the shader draws the jump.
            let crest = self.crest() * TIDE_RANGE_METRES + bar * self.relief(self.crest());
            let held = crest.max(SILL);
            let held = TIDE_RANGE_METRES + smoothstep(0.0, 0.5, bar) * (held - TIDE_RANGE_METRES);
            return (held < TIDE_RANGE_METRES).then_some(held);
        }
        (self.in_a_mui(point, from_land) > 0.5).then(|| self.stand(share))
    }

    /// Whether the bar, its trough or a mui shapes the bed at `point`.
    #[cfg(test)]
    pub(super) fn shapes(&self, point: Point) -> bool {
        let (from_land, bar) = self.place(point);
        let share = self.share(from_land);
        bar > 0.0 && (self.span().0..=1.1).contains(&share)
    }

    /// What it is read from, for the heights' prints: the sea's shores, the mouths, the muis, and
    /// how far from a mui its channel reaches, in metres.
    pub(super) fn parts(&self) -> Parts<'_> {
        (
            &self.shores,
            &self.mouths,
            &self.zwins,
            &self.muis,
            &self.plains,
            &self.groynes,
            1.2 * self.low_water_out + self.mui_half_width() + MUI_SIDE,
            self.state,
        )
    }
}

/// The bar's shape across the beach, which is the state the days since a storm leave it in.
impl BarState {
    /// Where the bar and its trough begin and end, as shares of the way from the high-water line to the
    /// low-water line: `FROM` and `TO`, moved by the days since a storm.
    fn span(&self) -> (f64, f64) {
        (FROM + self.shift, TO + self.shift)
    }

    /// How much deeper the trough and how much shallower the bar make the bed, `share` of the way out:
    /// one wave of a sine, faded in and out at its ends with no slope there, deeper landward and
    /// shallower seaward, scaled so the crest stands `BAR_RELIEF` (as much of it as the days since a storm
    /// leave) above the trough's bottom.
    fn relief_at(&self, share: f64) -> f64 {
        let (from, to) = self.span();
        let along = (share - from) / (to - from);
        if !(0.0..=1.0).contains(&along) {
            return 0.0;
        }
        let shape = |along: f64| {
            (2.0 * std::f64::consts::PI * along).sin() * (std::f64::consts::PI * along).sin()
        };
        // the shape's deepest and shallowest, and the base's own fall between them
        let (deepest, shallowest) = (shape(TROUGH), shape(CREST));
        let base_fall = (CREST - TROUGH) * (to - from) * TIDE_RANGE_METRES;
        let amplitude = (BAR_RELIEF * self.relief + base_fall) / (deepest - shallowest);
        amplitude * shape(along)
    }

    /// The share of the way out where the bar's crest is.
    fn crest(&self) -> f64 {
        let (from, to) = self.span();
        from + CREST * (to - from)
    }

    /// How deep below high water the bar's crest stands where the bar is whole, in metres: the tide it dries
    /// at. 0.42 m on the usual beach, 0.65 just after a storm (the bar further out and lower) and 0.55 welded.
    pub(super) fn crest_fall(&self) -> f64 {
        let crest = self.crest();
        crest * TIDE_RANGE_METRES + self.relief_at(crest)
    }
}

/// Where the trough is deepest and the crest highest, along the shape of `Beach::relief`: where
/// `sin(2 pi x) sin(pi x)`, which is `2 sin(pi x)^2 cos(pi x)`, is most and least, at `cos(pi x)` of
/// plus and minus one over the root of three.
const TROUGH: f64 = 0.3041;
const CREST: f64 = 1.0 - TROUGH;

/// A beach post: where it stands, and the way up the beach from it, square to the shore (a unit length).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Post {
    pub(super) at: Point,
    pub(super) landward: Point,
}

/// Places along one shore of sand `POST_SPACING` apart, each with the way up the beach from it, square to the
/// shore (a unit length): as many as its length is spacings, rounded, evenly along it, centred on an open shore
/// and from a place a hash of the seed and the shore's first point picks round a closed one (an island), and
/// `shift` of a spacing on from those. The beach posts stand at them, up the beach (`shift` 0), and the groynes
/// halfway between (`groyned`). A map's beach is cut into shores by a river's mouth and the map's edge, so a
/// post a kilometre from a place the seed picks left a shore of 584 m with none, and the 70 by 70 start map one
/// post on 1.6 km of beach. `sea_on_left`: whether the sea is on the left of the shore walked along its line.
fn along_the_shore(
    segments: &[Segment],
    closed: bool,
    sea_on_left: bool,
    seed: u64,
    shift: f64,
) -> Vec<(Point, Point, f64)> {
    let Some(first) = segments.first() else {
        return Vec::new();
    };
    let mut random = Random::new(crate::random::cell_hash(
        seed,
        first.start.x.round() as i64,
        first.start.y.round() as i64,
        0x0070_6f73,
    ));
    let total: f64 = segments
        .iter()
        .map(|segment| segment.start.distance(segment.end))
        .sum();
    let count = (total / POST_SPACING).round();
    if count < 1.0 {
        return Vec::new();
    }
    let spacing = total / count;
    let mut next = spacing * (if closed { random.unit() } else { 0.5 } + shift);
    if next > total {
        next -= total;
    }
    // an open shore's last place is half a spacing from its end, as its first is from its start
    let last = if closed {
        f64::INFINITY
    } else {
        total - 0.5 * spacing + 1e-6
    };
    let mut walked = 0.0;
    let mut places = Vec::new();
    for segment in segments {
        let along = segment.end - segment.start;
        let length = along.length();
        if length < 1e-9 {
            continue;
        }
        // the way up the beach: to the right of the line where the sea is on its left
        let side = if sea_on_left { 1.0 } else { -1.0 };
        let landward = Point::new(along.y, -along.x) * (side / length);
        while walked + length >= next && next <= last {
            places.push((
                segment.start + along * ((next - walked) / length),
                landward,
                next,
            ));
            next += spacing;
        }
        walked += length;
    }
    places
}

/// The beach posts along one shore of sand, `POST_INLAND` metres up the beach from the high-water line, at the
/// places `along_the_shore` gives.
fn posted(segments: &[Segment], closed: bool, sea_on_left: bool, seed: u64) -> Vec<Post> {
    along_the_shore(segments, closed, sea_on_left, seed, 0.0)
        .into_iter()
        .map(|(at, landward, _)| Post {
            at: at + landward * POST_INLAND,
            landward,
        })
        .collect()
}

/// The groynes along one shore of sand, halfway between its beach posts, each `GROYNE_LENGTH` out into the sea
/// square to the shore, with the way along the shore to the mui beside it: the same side for all of a shore, which
/// a hash of the seed and the shore's first point picks (the side a rip runs out along a groyne goes with the way
/// the waves come in, which a map does not know). An open shore's ends have none past its last post.
fn groyned(
    segments: &[Segment],
    closed: bool,
    sea_on_left: bool,
    seed: u64,
) -> Vec<(Groyne, Point)> {
    let Some(first) = segments.first() else {
        return Vec::new();
    };
    let built = if crate::random::cell_unit(
        seed,
        first.start.x.round() as i64,
        first.start.y.round() as i64,
        0x0070_6c65,
    ) < POLES_SHARE
    {
        Built::OfPoles
    } else {
        Built::OfStone
    };
    let side = if crate::random::cell_hash(
        seed,
        first.start.x.round() as i64,
        first.start.y.round() as i64,
        0x0067_726f,
    )
    .is_multiple_of(2)
    {
        1.0
    } else {
        -1.0
    };
    let total: f64 = segments
        .iter()
        .map(|segment| segment.start.distance(segment.end))
        .sum();
    // the point `walked` metres along the shore, round a closed one
    let point_at = |walked: f64| {
        let walked = if closed {
            walked.rem_euclid(total)
        } else {
            walked.clamp(0.0, total)
        };
        let mut before = 0.0;
        for segment in segments {
            let length = segment.start.distance(segment.end);
            if before + length >= walked {
                let along = ((walked - before) / length.max(1e-9)).clamp(0.0, 1.0);
                return segment.start + (segment.end - segment.start) * along;
            }
            before += length;
        }
        segments.last().map_or(first.start, |segment| segment.end)
    };
    let places = along_the_shore(segments, closed, sea_on_left, seed, 0.5);
    places
        .into_iter()
        .map(|(root, landward, walked)| {
            // square to the shore's way over a span, up the beach on the side the segment's own is
            let way = point_at(walked + GROYNE_SHORE_SPAN) - point_at(walked - GROYNE_SHORE_SPAN);
            let mut square = Point::new(way.y, -way.x) * (1.0 / way.length().max(1e-9));
            if square.x * landward.x + square.y * landward.y < 0.0 {
                square = square * -1.0;
            }
            let landward = square;
            (
                Groyne {
                    root,
                    head: root - landward * GROYNE_LENGTH,
                    built,
                },
                Point::new(-landward.y, landward.x) * side,
            )
        })
        .collect()
}

/// The bar and its muis along one shore of sand. From a place a hash of the seed and the shore's first point
/// picks, the shore is walked in stretches with a bar and stretches of plain beach (`BAR_STRETCH`,
/// `PLAIN_STRETCH`); along a stretch with a bar is a place every `MUI_SPACING` metres, each gap its own,
/// and at each an open mui, a filled one or none (`BarState::chances`); the places are as many times as far
/// apart as `BarState::spacing` says, which is at least one.
fn placed(segments: &[Segment], seed: u64, state: &BarState) -> (Vec<Mui>, Vec<Plain>) {
    let Some(first) = segments.first() else {
        return (Vec::new(), Vec::new());
    };
    let mut random = Random::new(crate::random::cell_hash(
        seed,
        first.start.x.round() as i64,
        first.start.y.round() as i64,
        0x006d_7569,
    ));
    let between =
        |random: &mut Random, (least, most): (f64, f64)| least + (most - least) * random.unit();
    // the point `walked` metres along the shore
    let point_at = |walked: f64| {
        let mut before = 0.0;
        for segment in segments {
            let length = segment.start.distance(segment.end);
            if before + length >= walked {
                let along = ((walked - before) / length.max(1e-9)).clamp(0.0, 1.0);
                return segment.start + (segment.end - segment.start) * along;
            }
            before += length;
        }
        segments.last().map_or(first.start, |segment| segment.end)
    };
    let total: f64 = segments
        .iter()
        .map(|segment| segment.start.distance(segment.end))
        .sum();
    let (mut muis, mut plains) = (Vec::new(), Vec::new());
    // a stretch begins part way through, so a shore does not always begin with a whole one
    let mut barred = random.unit() < BAR_SHARE;
    let mut from = -between(&mut random, BAR_STRETCH) * random.unit();
    while from < total {
        let length = between(
            &mut random,
            if barred { BAR_STRETCH } else { PLAIN_STRETCH },
        );
        let to = from + length;
        if barred {
            // the muis keep clear of the stretch's ends, where the bar fades out. The places are drawn at the
            // usual gaps, whatever the days since a storm, so the draws are the same and so are the stretches
            // and the chances after them; a place is then as many times as far from the stretch's first as
            // `BarState::spacing` says, and one that falls past the stretch's end is not there.
            let origin = from.max(0.0) + PLAIN_FADE;
            let end = to.min(total) - PLAIN_FADE;
            let mut next = origin + between(&mut random, MUI_SPACING) * 0.5;
            while next < end {
                let chance = random.unit();
                let stretched = if state.spacing == 1.0 {
                    next
                } else {
                    origin + (next - origin) * state.spacing
                };
                let at = point_at(stretched);
                if stretched < end {
                    if chance < state.chances.0 {
                        muis.push(Mui { at, open: 1.0 });
                    } else if chance < state.chances.0 + state.chances.1 {
                        muis.push(Mui { at, open: FILLED });
                    }
                }
                next += between(&mut random, MUI_SPACING);
            }
        } else {
            // as much of it as is on this shore
            let (start, end) = (from.max(0.0), to.min(total));
            plains.push(Plain {
                at: point_at((start + end) / 2.0),
                half: (end - start) / 2.0,
            });
        }
        barred = !barred;
        from = to;
    }
    (muis, plains)
}

/// How long a step of a zwin's course is, in metres, and how many it takes at most.
const ZWIN_STEP: f64 = 4.0;
const ZWIN_STEPS: usize = 200;

/// How many metres nearer the shore a step of a zwin's course is let end for each twelfth of a half turn it
/// turns less: enough that it goes on straight where the shore is as far either way, by eye.
const ZWIN_TURNING: f64 = 0.1;

/// How far behind the high-water line a zwin's groove begins, in metres, so it reaches over the end of its
/// creek, which ends at the door it leaves its marsh by.
const ZWIN_BACK: f64 = 6.0;

/// How many times as wide a zwin's channel is at the low-water line as where it comes out: it flares out over the
/// beach to the lobe of sand its ebb drops past it (Pascal's aerial photograph of De Slufter's mouth), as shallow as
/// it is wider. By eye.
const ZWIN_FAN: f64 = 3.0;

/// How a zwin's channel winds over the beach: from side to side in bends this many of its widths long, a channel's
/// usual 10 to 14 (Leopold and Wolman's meander wavelength), and this many widths either way, less than a river's
/// 2 to 3, as the beach's slope keeps it heading out (by eye). The bends begin over the first half bend.
const ZWIN_BEND_LONG: f64 = 12.0;
const ZWIN_BEND_ASIDE: f64 = 1.2;

/// The zwin of a creek's `outlet`: where it comes out on the sea's `shores` near one of sand, its channel
/// sized to carry the ebb's peak at `SCOURING_SPEED` (the speed a tidal inlet keeps itself at), `WIDE_FOR_DEEP`
/// times as wide as deep. `None` where it does not come out in the sea or no sand is near.
fn zwin(
    outlet: &Outlet,
    shores: &SegmentIndex,
    sandy: &[bool],
    low_water_out: f64,
    in_the_sea: &dyn Fn(Point) -> bool,
    seed: u64,
) -> Option<Zwin> {
    if shores.nearest(outlet.at, ZWIN_SAND, |owner| sandy[owner]) >= ZWIN_SAND {
        return None;
    }
    let heading = outlet.at - outlet.before;
    if heading.length() == 0.0 {
        return None;
    }
    let heading = heading * (1.0 / heading.length());
    // up the distance from the shore, a step at a time and in the sea, until past the low-water line: the
    // way the water drains when the tide is out. Each step takes, of the ways within a quarter turn of the
    // one before, the one that ends farthest from the shore, a little less for each turn it makes
    let end = 1.2 * low_water_out;
    let from_land = |point: Point| shores.nearest(point, 1.5 * end, |_| true);
    let mut course = vec![outlet.at - heading * ZWIN_BACK, outlet.at];
    let (mut at, mut way) = (outlet.at, heading);
    for _ in 0..ZWIN_STEPS {
        if from_land(at) >= end {
            break;
        }
        let best = (-6..=6)
            .filter_map(|turns: i32| {
                let angle = f64::from(turns) * std::f64::consts::PI / 12.0;
                let (sin, cos) = angle.sin_cos();
                let next = Point::new(way.x * cos - way.y * sin, way.x * sin + way.y * cos);
                let to = at + next * ZWIN_STEP;
                in_the_sea(to)
                    .then(|| (from_land(to) - ZWIN_TURNING * f64::from(turns.abs()), next))
            })
            .max_by(|one, other| one.0.total_cmp(&other.0));
        let Some((_, next)) = best else { break };
        way = next;
        at = at + way * ZWIN_STEP;
        course.push(at);
    }
    let peak = std::f64::consts::PI * outlet.prism / TIDE_PERIOD_SECONDS;
    let deep = (peak / SCOURING_SPEED / WIDE_FOR_DEEP).sqrt();
    let half = WIDE_FOR_DEEP * deep / 2.0;
    let course = wound(&course, 2.0 * half, outlet.at, seed, in_the_sea);
    Some(Zwin {
        marsh: outlet.marsh,
        region: outlet.region,
        basin: outlet.basin,
        at: outlet.at,
        course,
        channels: Arc::clone(&outlet.channels),
        half,
        deep,
    })
}

/// `course` wound from side to side in bends (`ZWIN_BEND_LONG`, `ZWIN_BEND_ASIDE`) for a channel `wide` across,
/// from where it comes out at `at` on, which side first a hash of the seed and `at` picks. A point moved out of
/// the sea stays where it was.
fn wound(
    course: &[Point],
    wide: f64,
    at: Point,
    seed: u64,
    in_the_sea: &dyn Fn(Point) -> bool,
) -> Vec<Point> {
    let long = ZWIN_BEND_LONG * wide;
    let aside = ZWIN_BEND_ASIDE * wide;
    let side =
        if crate::random::cell_unit(seed, at.x.round() as i64, at.y.round() as i64, 0x7a77_696e)
            < 0.5
        {
            -1.0
        } else {
            1.0
        };
    let mut along = 0.0;
    let mut wound = Vec::with_capacity(course.len());
    for (place, point) in course.iter().enumerate() {
        if place > 0 {
            along += point.distance(course[place - 1]);
        }
        // only from where it comes out (the first point is behind it)
        let (Some(before), Some(after)) =
            (course.get(place.wrapping_sub(1)), course.get(place + 1))
        else {
            wound.push(*point);
            continue;
        };
        let out = along - course[0].distance(course[1]);
        if out <= 0.0 {
            wound.push(*point);
            continue;
        }
        let way = *after - *before;
        let length = way.length();
        if length == 0.0 {
            wound.push(*point);
            continue;
        }
        let sideways = Point::new(-way.y, way.x) * (1.0 / length);
        let bend = side
            * aside
            * (std::f64::consts::TAU * out / long).sin()
            * smoothstep(0.0, 0.5 * long, out);
        let moved = *point + sideways * bend;
        wound.push(if in_the_sea(moved) { moved } else { *point });
    }
    wound
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kinds::Bed;

    fn sea_bed() -> Bed {
        TileKind::ALL
            .into_iter()
            .find_map(|kind| match rules(kind).role {
                Role::OpenWater(bed) if bed.sea => Some(bed),
                _ => None,
            })
            .expect("a sea")
    }

    /// A straight beach along the line y = 0, the sea to the south, with a mui at x = 0.
    fn straight() -> Beach {
        straight_after(None)
    }

    /// The same, `days` after a storm.
    fn straight_after(days: Option<u32>) -> Beach {
        let line = [Point::new(-500.0, 0.0), Point::new(500.0, 0.0)];
        let bounds = (Point::new(-600.0, -300.0), Point::new(600.0, 100.0));
        let mut beach = Beach::new(
            bounds,
            &[(&line[..], false, (TileKind::Sand, TileKind::Sea))],
            None,
            &[],
            &|_| true,
            1,
            days,
        )
        .expect("a sea");
        beach.muis = vec![Mui {
            at: Point::new(0.0, 0.0),
            open: 1.0,
        }];
        beach.plains = Vec::new();
        beach.posts = Vec::new();
        beach.groynes = Vec::new();
        beach.zwins = Vec::new();
        beach.groyne_lines = SegmentIndex::new(bounds, Vec::new());
        beach
    }

    #[test]
    fn the_bar_stands_its_relief_above_its_trough_between_high_and_low_water() {
        let beach = straight();
        let sea = sea_bed();
        let out = |share: f64| share * beach.low_water_out;
        let depth = |share: f64| {
            beach.depth(
                Point::new(200.0, -out(share)),
                sea.depth_at(out(share)),
                out(share),
            )
        };
        let trough = depth(FROM + TROUGH * (TO - FROM));
        let crest = depth(beach.crest());
        assert!(
            (trough - crest - BAR_RELIEF).abs() < 1e-6,
            "{trough} {crest}"
        );
        // the crest dries at low water and the trough's bottom is below the sill, so it keeps a pool
        assert!(
            crest < TIDE_RANGE_METRES && trough > SILL,
            "{trough} {crest}"
        );
        // the dry beach and the sea beyond the bar are the sea's bed as it was
        for share in [0.1, 1.0, 1.5] {
            assert_eq!(depth(share), sea.depth_at(out(share)), "{share}");
        }
    }

    #[test]
    fn a_mui_cuts_the_bar_and_its_water_runs_down_to_low_water() {
        let beach = straight();
        let sea = sea_bed();
        let out = beach.crest() * beach.low_water_out;
        let in_the_mui = beach.depth(Point::new(0.0, -out), sea.depth_at(out), out);
        let on_the_bar = beach.depth(Point::new(60.0, -out), sea.depth_at(out), out);
        assert!(
            in_the_mui > SILL && on_the_bar < SILL,
            "{in_the_mui} {on_the_bar}"
        );
        // the trough keeps its water at the sill; in the mui it falls to low water; on the bar's
        // seaward face it falls with the tide
        let trough_at = (FROM + TROUGH * (TO - FROM)) * beach.low_water_out;
        assert_eq!(beach.stand_at(Point::new(60.0, -trough_at)), Some(SILL));
        let near_low_water = 0.99 * beach.low_water_out;
        let stand = beach
            .stand_at(Point::new(0.0, -near_low_water))
            .expect("a mui");
        assert!(stand > SILL && stand <= TIDE_RANGE_METRES, "{stand}");
        assert_eq!(beach.stand_at(Point::new(60.0, -near_low_water)), None);
        // and its water stands on its floor, down the whole channel
        for step in 0..=20 {
            let share = FROM + TROUGH * (TO - FROM) + step as f64 * 0.03;
            let point = Point::new(0.0, -share * beach.low_water_out);
            let floor = beach.depth(
                point,
                sea.depth_at(share * beach.low_water_out),
                share * beach.low_water_out,
            );
            let stand = beach.stand_at(point).unwrap_or(TIDE_RANGE_METRES);
            assert!(floor > stand, "at {share}: floor {floor}, water at {stand}");
        }
    }

    #[test]
    fn a_long_beach_is_barred_in_stretches_with_plain_beach_between_and_the_muis_are_few() {
        // 100 km of straight beach, over several seeds
        let line: Vec<Point> = (0..=2000)
            .map(|step| Point::new(step as f64 * 50.0, 0.0))
            .collect();
        let segments = crate::layout::index::segments_of(&line, false, 0);
        let (mut open, mut filled, mut plain, mut gaps) = (0usize, 0usize, 0.0, Vec::new());
        for seed in 1..=5 {
            let (muis, plains) = placed(&segments, seed, &BarState::USUAL);
            plain += plains.iter().map(|plain| 2.0 * plain.half).sum::<f64>();
            let opens: Vec<f64> = muis
                .iter()
                .filter(|mui| mui.open == 1.0)
                .map(|mui| mui.at.x)
                .collect();
            open += opens.len();
            filled += muis.iter().filter(|mui| mui.open == FILLED).count();
            gaps.extend(opens.windows(2).map(|pair| pair[1] - pair[0]));
            // no mui on a stretch of plain beach
            for mui in &muis {
                assert!(plains
                    .iter()
                    .all(|plain| (mui.at.x - plain.at.x).abs() > plain.half));
            }
        }
        // about two thirds of the beach has a bar; measured 0.70
        let barred = 1.0 - plain / (5.0 * 100_000.0);
        assert!((0.55..=0.8).contains(&barred), "{barred}");
        // an open mui every 600 m or so of beach (measured 605): 10 to 30 on 10 km of Dutch beach (Pascal,
        // 2026-12-14), fewer than the Argus studies' 131 and 243 m, and irregular
        let each = 5.0 * 100_000.0 / open as f64;
        assert!((500.0..=750.0).contains(&each), "{each}");
        let nearest = gaps.iter().fold(f64::MAX, |low, gap| low.min(*gap));
        assert!(nearest < 200.0, "{nearest}");
        // about a fifth as many filled as open; measured 0.20
        let share = filled as f64 / open as f64;
        assert!((0.12..=0.3).contains(&share), "{share}");
    }

    /// The open muis a metre of a 100 km straight beach has, the share of its places for a mui that are filled
    /// in, and the share of the beach that has a bar, `days` after a storm, over several seeds.
    fn muis_on_a_long_beach(days: Option<u32>) -> (f64, f64, f64) {
        let line: Vec<Point> = (0..=2000)
            .map(|step| Point::new(step as f64 * 50.0, 0.0))
            .collect();
        let segments = crate::layout::index::segments_of(&line, false, 0);
        let state = BarState::after(days);
        let (mut open, mut filled, mut plain) = (0usize, 0usize, 0.0);
        for seed in 1..=5 {
            let (muis, plains) = placed(&segments, seed, &state);
            plain += plains.iter().map(|plain| 2.0 * plain.half).sum::<f64>();
            open += muis.iter().filter(|mui| mui.open == 1.0).count();
            filled += muis.iter().filter(|mui| mui.open == FILLED).count();
        }
        let kilometres = 5.0 * 100.0;
        (
            open as f64 / kilometres,
            filled as f64 / (open + filled) as f64,
            1.0 - plain / (5.0 * 100_000.0),
        )
    }

    #[test]
    fn just_after_a_storm_few_muis_are_open_some_days_later_many_and_after_weeks_most_are_filled() {
        let (storm, _, _) = muis_on_a_long_beach(Some(0));
        let (usual, usual_filled, _) = muis_on_a_long_beach(Some(8));
        let (welded, welded_filled, _) = muis_on_a_long_beach(Some(60));
        eprintln!("open a km: {storm:.2} {usual:.2} {welded:.2}; filled of the muis: {usual_filled:.2} {welded_filled:.2}");
        // about half as many open ones a kilometre just after a storm as some days later
        assert!(storm < 0.65 * usual, "{storm} {usual}");
        // and after weeks of calm hardly a fifth as many as some days later, and most of the muis there are filled
        assert!(welded < 0.2 * usual, "{welded} {usual}");
        assert!(
            welded_filled > 0.7 && usual_filled < 0.3,
            "{welded_filled} {usual_filled}"
        );
        // the bar's stretches are the same along the shore whatever the days: a storm moves the muis and not
        // where the beach is plain
        let barred: Vec<f64> = [Some(0), Some(8), Some(60), None]
            .into_iter()
            .map(|days| muis_on_a_long_beach(days).2)
            .collect();
        assert!(barred.iter().all(|share| *share == barred[0]), "{barred:?}");
    }

    #[test]
    fn a_map_that_says_nothing_has_the_beach_of_the_usual_days_to_the_last_bit() {
        for seed in 1..4 {
            let (said, silent) = (
                {
                    let line: Vec<Point> = (0..=20)
                        .map(|step| Point::new(step as f64 * 100.0, 0.0))
                        .collect();
                    let bounds = (Point::new(-100.0, -400.0), Point::new(2100.0, 100.0));
                    Beach::new(
                        bounds,
                        &[(&line[..], false, (TileKind::Sand, TileKind::Sea))],
                        None,
                        &[],
                        &|_| true,
                        seed,
                        Some(9),
                    )
                    .expect("a beach")
                },
                straight_beach(seed),
            );
            assert_eq!(said.muis, silent.muis);
            assert_eq!(said.print(), silent.print());
            let sea = sea_bed();
            for step in 0..400 {
                let (east, out) = (f64::from(step % 20) * 97.0, f64::from(step / 20) * 9.0);
                let at = Point::new(east, -out);
                assert_eq!(
                    said.depth(at, sea.depth_at(out), out).to_bits(),
                    silent.depth(at, sea.depth_at(out), out).to_bits()
                );
                assert_eq!(said.stand_at(at), silent.stand_at(at));
            }
        }
    }

    #[test]
    fn the_bar_lies_further_out_and_lower_just_after_a_storm_and_joined_to_the_beach_after_weeks() {
        let sea = sea_bed();
        // where the trough's bottom and the crest are, how far they stand apart in height, and whether the
        // trough holds a pool at low water: its bottom deeper than the sill
        let read = |days: Option<u32>| {
            let beach = straight_after(days);
            let (from, to) = beach.span();
            let trough = from + TROUGH * (to - from);
            let depth = |share: f64| {
                let out = share * beach.low_water_out;
                beach.depth(Point::new(200.0, -out), sea.depth_at(out), out)
            };
            (
                trough,
                beach.crest(),
                depth(trough) - depth(beach.crest()),
                depth(trough) > SILL,
            )
        };
        let (storm, usual, welded) = (read(Some(0)), read(None), read(Some(60)));
        eprintln!("{storm:?} {usual:?} {welded:?}");
        // further out, then in again
        assert!(storm.1 > usual.1 && usual.1 > welded.1);
        assert!(storm.0 > usual.0 && usual.0 > welded.0);
        // lower: the crest over the trough by the share of the relief the state says
        let relief = |days: u32| BAR_RELIEF * BarState::after(Some(days)).relief;
        assert!((usual.2 - BAR_RELIEF).abs() < 1e-6, "{}", usual.2);
        assert!((storm.2 - relief(0)).abs() < 1e-6, "{}", storm.2);
        assert!((welded.2 - relief(60)).abs() < 1e-6, "{}", welded.2);
        // and the usual trough keeps a pool of water at low water, where the welded one's is too shallow to
        assert!(usual.3 && !welded.3, "{} {}", usual.3, welded.3);
        // the bar still ends short of the sea past low water, shifted out
        let beach = straight_after(Some(0));
        assert!(beach.span().1 < 1.1);
    }

    #[test]
    fn a_wide_mui_after_a_storm_is_as_wide_as_the_state_says_and_a_groyne_s_mui_keeps_its_place() {
        let (storm, usual) = (straight_after(Some(0)), straight_after(None));
        let sea = sea_bed();
        let wide = |beach: &Beach, along: f64| {
            let out = beach.crest() * beach.low_water_out;
            beach.depth(Point::new(along, -out), sea.depth_at(out), out)
        };
        // 14 m from the middle is in the wide mui's channel and on the bar by the usual one
        assert!(wide(&storm, 14.0) > SILL, "{}", wide(&storm, 14.0));
        assert!(wide(&usual, 14.0) < SILL, "{}", wide(&usual, 14.0));
    }

    #[test]
    fn the_mui_beside_a_groyne_is_in_its_place_open_until_weeks_of_calm_and_then_filled_in_part() {
        let line: Vec<Point> = (0..=20)
            .map(|step| Point::new(step as f64 * 100.0, 0.0))
            .collect();
        let bounds = (Point::new(-100.0, -400.0), Point::new(2100.0, 100.0));
        let (mut open, mut filled) = ([0usize; 3], [0usize; 3]);
        for seed in 1..=8 {
            for (stage, days) in [Some(0), Some(8), Some(60)].into_iter().enumerate() {
                let beach = Beach::new(
                    bounds,
                    &[(&line[..], false, (TileKind::Sand, TileKind::Sea))],
                    None,
                    &[],
                    &|_| true,
                    seed,
                    days,
                )
                .expect("a beach");
                assert_eq!(beach.groynes.len(), 7);
                for groyne in &beach.groynes {
                    let beside: Vec<&Mui> = beach
                        .muis
                        .iter()
                        .filter(|mui| mui.at.distance(groyne.root) < GROYNE_CLEAR)
                        .collect();
                    assert_eq!(beside.len(), 1, "{days:?}");
                    assert!((beside[0].at.distance(groyne.root) - MUI_BESIDE).abs() < 1e-6);
                    if beside[0].open == 1.0 {
                        open[stage] += 1;
                    } else {
                        assert_eq!(beside[0].open, FILLED);
                        filled[stage] += 1;
                    }
                }
            }
        }
        // all open just after a storm and in the usual days, and after weeks about three in five filled
        assert_eq!((filled[0], filled[1]), (0, 0));
        let share = filled[2] as f64 / (open[2] + filled[2]) as f64;
        assert!((0.4..=0.8).contains(&share), "{share}");
    }

    #[test]
    fn the_posts_stand_about_250_m_apart_up_the_beach_from_the_high_water_line() {
        // a straight beach along y = 0 walked east, the sea to the south: on its right
        let line: Vec<Point> = (0..=80)
            .map(|step| Point::new(step as f64 * 100.0, 0.0))
            .collect();
        let segments = crate::layout::index::segments_of(&line, false, 0);
        let posts: Vec<Point> = posted(&segments, false, false, 3)
            .iter()
            .map(|post| post.at)
            .collect();
        assert_eq!(posts.len(), 32, "{posts:?}");
        for pair in posts.windows(2) {
            assert!((pair[1].x - pair[0].x - POST_SPACING).abs() < 1e-6);
        }
        // up the beach is north, away from the sea
        assert!(posts.iter().all(|post| (post.y - POST_INLAND).abs() < 1e-9));
        // walked the other way, the sea on its left, still north
        let back: Vec<Point> = line.iter().rev().copied().collect();
        let segments = crate::layout::index::segments_of(&back, false, 0);
        assert!(posted(&segments, false, true, 3)
            .iter()
            .all(|post| (post.at.y - POST_INLAND).abs() < 1e-9
                && post.landward == Point::new(0.0, 1.0)));
        // round an island 2.2 km about, nine posts 244 m apart along it
        let ring: Vec<Point> = (0..220)
            .map(|step| {
                let angle = step as f64 / 220.0 * std::f64::consts::TAU;
                let radius = 2200.0 / std::f64::consts::TAU;
                Point::new(radius * angle.cos(), radius * angle.sin())
            })
            .collect();
        let segments = crate::layout::index::segments_of(&ring, true, 0);
        let posts: Vec<Point> = posted(&segments, true, false, 3)
            .iter()
            .map(|post| post.at)
            .collect();
        assert_eq!(posts.len(), 9, "{posts:?}");
        // the posts stand POST_INLAND inside the ring, so the chord between them is of their own circle
        let inside = posts[0].x.hypot(posts[0].y);
        let chord = 2.0 * inside * (std::f64::consts::PI / 9.0).sin();
        for pair in posts.windows(2) {
            assert!((pair[0].distance(pair[1]) - chord).abs() < 2.0, "{posts:?}");
        }
        // a shore of 200 m has one in its middle, one of 100 m none
        for (length, wanted) in [(200.0, vec![100.0]), (100.0, Vec::new())] {
            let line = [Point::new(0.0, 0.0), Point::new(length, 0.0)];
            let segments = crate::layout::index::segments_of(&line, false, 0);
            let at: Vec<f64> = posted(&segments, false, false, 3)
                .iter()
                .map(|post| post.at.x)
                .collect();
            assert_eq!(at, wanted);
        }
    }

    /// A straight shore of sand 2 km long along y = 0, the sea to the south, laid out with `seed`.
    fn straight_beach(seed: u64) -> Beach {
        let line: Vec<Point> = (0..=20)
            .map(|step| Point::new(step as f64 * 100.0, 0.0))
            .collect();
        let bounds = (Point::new(-100.0, -400.0), Point::new(2100.0, 100.0));
        Beach::new(
            bounds,
            &[(&line[..], false, (TileKind::Sand, TileKind::Sea))],
            None,
            &[],
            &|_| true,
            seed,
            None,
        )
        .expect("a beach of sand")
    }

    #[test]
    fn the_groynes_stand_square_to_the_shore_halfway_between_the_posts_200_m_out_each_with_a_mui_beside_it(
    ) {
        for seed in 1..6 {
            let beach = straight_beach(seed);
            assert_eq!(beach.groynes.len(), 7, "{:?}", beach.groynes);
            for groyne in &beach.groynes {
                // on the high-water line, out to sea square to it
                assert!(groyne.root.y.abs() < 1e-9);
                assert!(
                    (groyne.head - (groyne.root + Point::new(0.0, -GROYNE_LENGTH))).length() < 1e-6
                );
                // halfway between two posts
                let nearest_post = beach
                    .posts
                    .iter()
                    .map(|post| (post.at.x - groyne.root.x).abs())
                    .fold(f64::INFINITY, f64::min);
                assert!(
                    (nearest_post - POST_SPACING / 2.0).abs() < 1e-6,
                    "{nearest_post}"
                );
                // an open mui beside it, and no other near it
                let near: Vec<&Mui> = beach
                    .muis
                    .iter()
                    .filter(|mui| mui.at.distance(groyne.root) < GROYNE_CLEAR)
                    .collect();
                assert_eq!(near.len(), 1, "{near:?}");
                assert!((near[0].at.distance(groyne.root) - MUI_BESIDE).abs() < 1e-6);
                assert_eq!(near[0].open, 1.0);
            }
            for pair in beach.groynes.windows(2) {
                assert!((pair[1].root.x - pair[0].root.x - POST_SPACING).abs() < 1e-6);
            }
            // all of a shore's groynes are of one kind
            assert!(beach
                .groynes
                .iter()
                .all(|groyne| groyne.built == beach.groynes[0].built));
        }
    }

    #[test]
    fn no_groyne_is_built_across_a_narrow_sea_to_the_shore_on_its_other_side() {
        // two straight shores of sand 2 km long facing each other over 160 m of sea, and the same with 400 m
        let groynes = |apart: f64| {
            let south: Vec<Point> = (0..=20)
                .map(|step| Point::new(step as f64 * 100.0, 0.0))
                .collect();
            let north: Vec<Point> = (0..=20)
                .map(|step| Point::new(2000.0 - step as f64 * 100.0, apart))
                .collect();
            let bounds = (
                Point::new(-100.0, -100.0),
                Point::new(2100.0, apart + 100.0),
            );
            let shores = [
                (&south[..], false, (TileKind::Sea, TileKind::Sand)),
                (&north[..], false, (TileKind::Sea, TileKind::Sand)),
            ];
            let beach = Beach::new(bounds, &shores, None, &[], &|_| true, 1, None)
                .expect("a beach of sand");
            // and each groyne's mui with it
            let beside = beach
                .muis
                .iter()
                .filter(|mui| {
                    beach
                        .groynes
                        .iter()
                        .any(|groyne| mui.at.distance(groyne.root) < GROYNE_CLEAR)
                })
                .count();
            assert_eq!(beside, beach.groynes.len());
            beach.groynes.len()
        };
        assert_eq!(groynes(160.0), 0);
        assert_eq!(groynes(400.0), 14);
    }

    #[test]
    fn a_groyne_of_either_kind_fills_the_trough_beside_it_with_sand_and_its_mui_drains_the_trough_next_to_that(
    ) {
        for seed in 1..6 {
            let beach = straight_beach(seed);
            let out = beach.low_water_out * (FROM + TROUGH * (TO - FROM));
            let base = 0.5;
            for groyne in &beach.groynes {
                let mui = beach
                    .muis
                    .iter()
                    .find(|mui| mui.at.distance(groyne.root) < MUI_BESIDE + 1.0)
                    .expect("a mui beside the groyne");
                assert!((mui.at.distance(groyne.root) - MUI_BESIDE).abs() < 1e-6);
                let away = -(mui.at.x - groyne.root.x).signum();
                let at = |along: f64| groyne.root + Point::new(away * along, -out);
                // the bed beside it on the other side lies at the beach's own slope, with no trough in it
                for along in [0.0, 5.0, GROYNE_HOLDS.0] {
                    assert!(
                        (beach.barred(at(along), base, out) - base).abs() < 1e-9,
                        "{along}"
                    );
                }
                // and the whole trough is back beyond the sand it holds, where no mui is
                let (from_land, bar) = beach.place(at(GROYNE_HOLDS.1));
                let trough = bar * beach.relief(beach.share(from_land));
                assert!(beach.relief(beach.share(from_land)) > 0.5);
                assert!(
                    (beach.barred(at(GROYNE_HOLDS.1), base, out) - (base + trough)).abs() < 1e-9
                );
            }
        }
    }

    #[test]
    fn a_groyne_of_stones_stands_just_under_high_water_and_one_of_poles_leaves_the_bed_as_it_is() {
        let of = |built: Built| {
            (1..40)
                .map(straight_beach)
                .find(|beach| beach.groynes[0].built == built)
                .expect("a seed with groynes of the kind")
        };
        let (stone, poles) = (of(Built::OfStone), of(Built::OfPoles));
        for (beach, built) in [(&stone, Built::OfStone), (&poles, Built::OfPoles)] {
            let root = beach.groynes[2].root;
            for (out, base) in [(20.0, 0.6), (100.0, 1.8), (180.0, 2.5)] {
                let on = root + Point::new(0.0, -out);
                let without = beach.barred(on, base, out);
                let depth = beach.depth(on, base, out);
                let stones = beach.groyne_stones(on);
                match built {
                    // its crest just under high water all along, and all of it stones
                    Built::OfStone => {
                        assert!((depth - without.min(GROYNE_TOP)).abs() < 1e-9);
                        assert!(depth >= GROYNE_TOP && stones == 1.0);
                        // its side falls to the bed by its reach, where the stones end
                        let beyond = on + Point::new(GROYNE_REACH + 0.1, 0.0);
                        assert_eq!(
                            beach.depth(beyond, base, out),
                            beach.barred(beyond, base, out)
                        );
                        assert_eq!(beach.groyne_stones(beyond), 0.0);
                    }
                    Built::OfPoles => {
                        assert_eq!(depth, without);
                        assert_eq!(stones, 0.0);
                    }
                }
            }
        }
        // a groyne of poles stands as stretches of ten metres from 20 m up the beach out, every other one
        // turned round
        let stretches = poles.stretches(Built::OfPoles);
        assert_eq!(stretches.len(), 7 * 22);
        for (index, (at, turn)) in stretches.iter().take(22).enumerate() {
            let root = poles.groynes[0].root;
            assert!(
                (*at - (root
                    + Point::new(
                        0.0,
                        GROYNE_INLAND - (index as f64 + 0.5) * GROYNE_SECTION_METRES,
                    )))
                .length()
                    < 1e-6
            );
            let way = if index % 2 == 0 {
                -std::f64::consts::FRAC_PI_2
            } else {
                std::f64::consts::FRAC_PI_2
            };
            assert!((turn.sin() - way.sin()).abs() < 1e-9, "{turn}");
        }
        assert_eq!(stone.stretches(Built::OfStone).len(), 7 * 22);
        assert!(stone.stretches(Built::OfPoles).is_empty());
    }

    #[test]
    fn a_small_island_has_no_bar_and_no_mui() {
        // an islet of sand 300 m across, and a beach 2 km long that is no island
        let islet: Vec<Point> = (0..48)
            .map(|step| {
                let angle = step as f64 / 48.0 * std::f64::consts::TAU;
                Point::new(150.0 * angle.cos(), 150.0 * angle.sin())
            })
            .collect();
        let bounds = (Point::new(-600.0, -600.0), Point::new(600.0, 600.0));
        let beach = Beach::new(
            bounds,
            &[(&islet[..], true, (TileKind::Sand, TileKind::Sea))],
            None,
            &[],
            &|_| true,
            1,
            None,
        )
        .expect("a sea");
        assert!(beach.muis.is_empty());
        let out = beach.crest() * beach.low_water_out;
        assert!(!beach.shapes(Point::new(150.0 + out, 0.0)));
    }

    #[test]
    fn a_filled_mui_keeps_the_trough_s_water_in() {
        let mut beach = straight();
        beach.muis[0].open = FILLED;
        let sea = sea_bed();
        let out = beach.crest() * beach.low_water_out;
        let in_the_mui = beach.depth(Point::new(0.0, -out), sea.depth_at(out), out);
        let on_the_bar = beach.depth(Point::new(60.0, -out), sea.depth_at(out), out);
        // a dip across the bar, but its floor stands above the sill, so the trough's pool stays
        assert!(
            in_the_mui > on_the_bar && in_the_mui < SILL,
            "{in_the_mui} {on_the_bar}"
        );
        let near_low_water = 0.99 * beach.low_water_out;
        assert_eq!(beach.stand_at(Point::new(0.0, -near_low_water)), None);
    }
}
