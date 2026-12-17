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

use crate::kinds::{rules, Role, TileKind, TIDE_RANGE_METRES};
use crate::layout::index::{Segment, SegmentIndex};
use crate::point::{smoothstep, Point};
use crate::random::Random;

/// How much higher the bar's crest stands than the bottom of its trough, in metres: the upper end of
/// the slip-face bars' 0.5 to 0.75 m (Masselink, Kroon and Davidson-Arnott 2006).
pub(super) const BAR_RELIEF: f64 = 0.75;

/// Where the bar and its trough begin and end, as shares of the way from the high-water line to the
/// low-water line: the trough from a fifth of the way, the bar's seaward foot just short of low water.
/// By eye, from the photograph (the trough near the dry beach, the bar's foot in the surf).
const FROM: f64 = 0.2;
const TO: f64 = 0.93;

/// How deep the sill of a mui is below high water, in metres: the level the trough keeps its water at
/// when the tide is out. By eye: 0.5 m above low water, so the trough holds a pool of about 0.25 m at
/// its deepest (at 0.4 m above low water a pool of 0.15 m showed the sand through it, hardly water).
pub(super) const SILL: f64 = 0.9;

/// How deep the water that runs out of the trough through a mui is, in metres. By eye.
const MUI_WATER: f64 = 0.15;

/// Half the width of a mui's channel, and how far its sides run, in metres: 20 m across, by eye from
/// the photograph, with sides of 8 m (about 1 in 11 down from the crest), by eye.
const MUI_HALF_WIDTH: f64 = 10.0;
const MUI_SIDE: f64 = 8.0;

/// The least and the most metres from one place a mui may be to the next along a stretch with a bar. Not
/// every place has one (`MUI_CHANCES`), and not every stretch has a bar, so an open mui comes about every
/// 600 m of beach, irregularly: 10 to 30 muis, each 15 to 30 m wide, on 10 km of Dutch beach at low tide
/// (Pascal, 2026-12-14, from a summary with no source given). The Argus studies found them closer, 131 and
/// 243 m apart on average, irregular (Quartel 2009, at Noordwijk over 15 months; Joosse 2021, LiDAR over
/// three months); at that a map's beach read as cut everywhere (Pascal: "too many muis").
const MUI_SPACING: (f64, f64) = (120.0, 300.0);

/// Of the places a mui may be, the share with an open mui and the share with one filled in. The rest have
/// none, and the bar runs on whole. By eye: no study gives a share; at Noordwijk most rips stayed open and
/// some filled in as the tide fell, filled ones lying further up the beach (Quartel 2009), and how many are
/// open goes with the waves of the days before, which a map does not know.
const MUI_CHANCES: (f64, f64) = (0.7, 0.15);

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

/// How far from the border of a river's mouth the bar has faded in, in metres, and no mui is nearer:
/// the mouth has its own flats and channels (`scour.rs`, `drainage.rs`). By eye; at 200 m the start
/// map's beach, 550 m between the map's edge and the mouth, kept one mui of three.
const MOUTH_CLEAR: (f64, f64) = (40.0, 100.0);

/// A beach's bar and muis along the sea's shores of sand.
#[derive(Debug)]
pub(super) struct Beach {
    /// The sea's shores of land, each segment owned by its chain.
    shores: SegmentIndex,
    /// For each chain, whether it is a shore of sand with a bar: a beach, not a small island's.
    sandy: Vec<bool>,
    /// The borders between the sea and a lake: a river's mouth.
    mouths: SegmentIndex,
    /// The muis through the bar.
    pub(super) muis: Vec<Mui>,
    /// The stretches of plain beach, with no bar.
    pub(super) plains: Vec<Plain>,
    /// Where the beach posts stand.
    pub(super) posts: Vec<Post>,
    /// How far out from the high-water line the low-water line is on the sea's bed, in metres.
    low_water_out: f64,
    /// The box round the shores of sand, west and south then east and north.
    sandy_box: Option<(Point, Point)>,
}

impl Beach {
    /// The beach of the sea along `chains`: each with its line, whether it is closed, its two grounds
    /// and whether it lies between two open waters (a mouth). `None` on a map with no sea.
    pub(super) fn new(
        bounds: (Point, Point),
        chains: &[(&[Point], bool, (TileKind, TileKind))],
        seed: u64,
    ) -> Option<Beach> {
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
                && !(*closed && length < ISLAND_SHORE);
            if sandy[owner] {
                let (placed_muis, placed_plains) = placed(&segments, seed);
                muis.extend(placed_muis);
                plains.extend(placed_plains);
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
        let mouths = SegmentIndex::new(bounds, mouths);
        muis.retain(|mui: &Mui| mouths.nearest(mui.at, MOUTH_CLEAR.1, |_| true) >= MOUTH_CLEAR.1);
        posts.retain(|post: &Post| {
            mouths.nearest(post.at, MOUTH_CLEAR.1, |_| true) >= MOUTH_CLEAR.1
        });
        Some(Beach {
            shores: SegmentIndex::new(bounds, shores),
            sandy,
            mouths,
            muis,
            plains,
            posts,
            low_water_out: TIDE_RANGE_METRES / sea.slope,
            sandy_box,
        })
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
        if from_land >= cap || from_land < FROM * self.low_water_out {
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
        let reach = MUI_HALF_WIDTH + MUI_SIDE;
        self.muis
            .iter()
            .map(|mui| {
                let away = point.distance(mui.at);
                if away > from_land + reach + 1.0 {
                    return 0.0;
                }
                let along = (away * away - from_land * from_land).max(0.0).sqrt();
                mui.open * (1.0 - smoothstep(MUI_HALF_WIDTH - MUI_SIDE, reach, along))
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
        if from_shore >= self.low_water_out * 1.1 {
            return base;
        }
        let (from_land, bar) = self.place(point);
        if bar == 0.0 {
            return base;
        }
        let share = self.share(from_land);
        let relief = bar * self.relief(share);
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

    /// How much deeper the trough and how much shallower the bar make the bed, `share` of the way out:
    /// one wave of a sine, faded in and out at its ends with no slope there, deeper landward and
    /// shallower seaward, scaled so the crest stands `BAR_RELIEF` above the trough's bottom.
    fn relief(&self, share: f64) -> f64 {
        let along = (share - FROM) / (TO - FROM);
        if !(0.0..=1.0).contains(&along) {
            return 0.0;
        }
        let shape = |along: f64| {
            (2.0 * std::f64::consts::PI * along).sin() * (std::f64::consts::PI * along).sin()
        };
        // the shape's deepest and shallowest, and the base's own fall between them
        let (deepest, shallowest) = (shape(TROUGH), shape(CREST));
        let base_fall = (CREST - TROUGH) * (TO - FROM) * TIDE_RANGE_METRES;
        let amplitude = (BAR_RELIEF + base_fall) / (deepest - shallowest);
        amplitude * shape(along)
    }

    /// The share of the way out where the bar's crest is.
    fn crest(&self) -> f64 {
        FROM + CREST * (TO - FROM)
    }

    /// The floor of a mui's channel below high water, `share` of the way out: from the trough's bottom
    /// on, its water's depth below the level it stands at, which is the sill's as far as the crest and
    /// falls from there to low water at the low-water line. `None` landward of the trough's bottom.
    fn channel_floor(&self, share: f64) -> Option<f64> {
        let trough = FROM + TROUGH * (TO - FROM);
        if share < trough || share > 1.1 {
            return None;
        }
        Some(self.stand(share) + MUI_WATER * (1.0 - smoothstep(TO, 1.1, share)))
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
    /// shore of sand, the mouths, the muis, the plain stretches and how far out low water is. Not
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
            &self.muis,
            &self.plains,
            self.low_water_out,
        ))
    }

    /// How far below high water the water at `point` falls at most when the tide is out, where the
    /// beach keeps it: in the trough up to the mui's sill, and in a mui as its water runs out. `None`
    /// where it falls with the tide.
    pub(super) fn stand_at(&self, point: Point) -> Option<f64> {
        let (from_land, bar) = self.place(point);
        if bar == 0.0 {
            return None;
        }
        let share = self.share(from_land);
        if !(FROM..=1.1).contains(&share) {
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
        bar > 0.0 && (FROM..=1.1).contains(&share)
    }

    /// What it is read from, for the heights' prints: the sea's shores, the mouths, the muis, and
    /// how far from a mui its channel reaches, in metres.
    pub(super) fn parts(&self) -> (&SegmentIndex, &SegmentIndex, &[Mui], &[Plain], f64) {
        (
            &self.shores,
            &self.mouths,
            &self.muis,
            &self.plains,
            1.2 * self.low_water_out + MUI_HALF_WIDTH + MUI_SIDE,
        )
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

/// The beach posts along one shore of sand, `POST_INLAND` metres up the beach from the high-water line: as
/// many as its length is `POST_SPACING`s, rounded, evenly along it, centred on an open shore and from a
/// place a hash of the seed and the shore's first point picks round a closed one (an island). A map's
/// beach is cut into shores by a river's mouth and the map's edge, so a post a kilometre from a place the
/// seed picks left a shore of 584 m with none, and the 70 by 70 start map one post on 1.6 km of beach.
/// `sea_on_left`: whether the sea is on the left of the shore walked along its line.
fn posted(segments: &[Segment], closed: bool, sea_on_left: bool, seed: u64) -> Vec<Post> {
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
    let mut next = spacing * if closed { random.unit() } else { 0.5 };
    let mut walked = 0.0;
    let mut posts = Vec::new();
    for segment in segments {
        let along = segment.end - segment.start;
        let length = along.length();
        if length < 1e-9 {
            continue;
        }
        // the way up the beach: to the right of the line where the sea is on its left
        let side = if sea_on_left { 1.0 } else { -1.0 };
        let landward = Point::new(along.y, -along.x) * (side / length);
        while walked + length >= next {
            let at = segment.start + along * ((next - walked) / length);
            posts.push(Post {
                at: at + landward * POST_INLAND,
                landward,
            });
            next += spacing;
        }
        walked += length;
    }
    posts
}

/// The bar and its muis along one shore of sand. From a place a hash of the seed and the shore's first point
/// picks, the shore is walked in stretches with a bar and stretches of plain beach (`BAR_STRETCH`,
/// `PLAIN_STRETCH`); along a stretch with a bar is a place every `MUI_SPACING` metres, each gap its own,
/// and at each an open mui, a filled one or none (`MUI_CHANCES`).
fn placed(segments: &[Segment], seed: u64) -> (Vec<Mui>, Vec<Plain>) {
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
            // the muis keep clear of the stretch's ends, where the bar fades out
            let mut next = from.max(0.0) + PLAIN_FADE + between(&mut random, MUI_SPACING) * 0.5;
            while next < to.min(total) - PLAIN_FADE {
                let at = point_at(next);
                let chance = random.unit();
                if chance < MUI_CHANCES.0 {
                    muis.push(Mui { at, open: 1.0 });
                } else if chance < MUI_CHANCES.0 + MUI_CHANCES.1 {
                    muis.push(Mui { at, open: FILLED });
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
        let line = [Point::new(-500.0, 0.0), Point::new(500.0, 0.0)];
        let bounds = (Point::new(-600.0, -300.0), Point::new(600.0, 100.0));
        let mut beach = Beach::new(
            bounds,
            &[(&line[..], false, (TileKind::Sand, TileKind::Sea))],
            1,
        )
        .expect("a sea");
        beach.muis = vec![Mui {
            at: Point::new(0.0, 0.0),
            open: 1.0,
        }];
        beach.plains = Vec::new();
        beach.posts = Vec::new();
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
            let (muis, plains) = placed(&segments, seed);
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
            1,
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
