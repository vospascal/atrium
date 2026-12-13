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

/// The least and the most metres from one mui to the next along the beach: the Dutch studies' 131 and
/// 243 m on average, irregular.
const MUI_SPACING: (f64, f64) = (130.0, 250.0);

/// How far from the border of a river's mouth the bar has faded in, in metres, and no mui is nearer:
/// the mouth has its own flats and channels (`scour.rs`, `drainage.rs`). By eye; at 200 m the start
/// map's beach, 550 m between the map's edge and the mouth, kept one mui of three.
const MOUTH_CLEAR: (f64, f64) = (40.0, 100.0);

/// A beach's bar and muis along the sea's shores of sand.
#[derive(Debug)]
pub(super) struct Beach {
    /// The sea's shores of land, each segment owned by its chain.
    shores: SegmentIndex,
    /// For each chain, whether it is a shore of sand: a beach.
    sandy: Vec<bool>,
    /// The borders between the sea and a lake: a river's mouth.
    mouths: SegmentIndex,
    /// Where each mui meets the high-water line.
    pub(super) muis: Vec<Point>,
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
            sandy[owner] = *first == TileKind::Sand || *second == TileKind::Sand;
            if sandy[owner] {
                muis.extend(placed(&segments, seed));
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
        muis.retain(|mui| mouths.nearest(*mui, MOUTH_CLEAR.1, |_| true) >= MOUTH_CLEAR.1);
        Some(Beach {
            shores: SegmentIndex::new(bounds, shores),
            sandy,
            mouths,
            muis,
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
        on_sand * smoothstep(MOUTH_CLEAR.0, MOUTH_CLEAR.1, from_mouth)
    }

    /// How much of a mui there is at `point`, `from_land` metres from the high-water line: 1 in its
    /// channel, nothing away from it. How far along the shore the point is from a mui is found from
    /// the distances alone: on a straight shore the distance to the mui's foot is the hypotenuse.
    fn in_a_mui(&self, point: Point, from_land: f64) -> f64 {
        let reach = MUI_HALF_WIDTH + MUI_SIDE;
        self.muis
            .iter()
            .map(|mui| {
                let away = point.distance(*mui);
                if away > from_land + reach + 1.0 {
                    return 0.0;
                }
                let along = (away * away - from_land * from_land).max(0.0).sqrt();
                1.0 - smoothstep(MUI_HALF_WIDTH - MUI_SIDE, reach, along)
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

    /// How far below high water the water at `point` falls at most when the tide is out, where the
    /// beach keeps it: in the trough up to the mui's sill, and in a mui as its water runs out. `None`
    /// where it falls with the tide.
    pub(super) fn stand_at(&self, point: Point) -> Option<f64> {
        let (from_land, bar) = self.place(point);
        if bar < 0.5 {
            return None;
        }
        let share = self.share(from_land);
        if !(FROM..=1.1).contains(&share) {
            return None;
        }
        if share <= self.crest() {
            return Some(SILL);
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
    pub(super) fn parts(&self) -> (&SegmentIndex, &SegmentIndex, &[Point], f64) {
        (
            &self.shores,
            &self.mouths,
            &self.muis,
            1.2 * self.low_water_out + MUI_HALF_WIDTH + MUI_SIDE,
        )
    }
}

/// Where the trough is deepest and the crest highest, along the shape of `Beach::relief`: where
/// `sin(2 pi x) sin(pi x)`, which is `2 sin(pi x)^2 cos(pi x)`, is most and least, at `cos(pi x)` of
/// plus and minus one over the root of three.
const TROUGH: f64 = 0.3041;
const CREST: f64 = 1.0 - TROUGH;

/// The muis along one shore of sand: from a place a hash of the seed and the shore's first point picks,
/// one every `MUI_SPACING` metres, each gap its own.
fn placed(segments: &[Segment], seed: u64) -> Vec<Point> {
    let Some(first) = segments.first() else {
        return Vec::new();
    };
    let mut random = Random::new(crate::random::cell_hash(
        seed,
        first.start.x.round() as i64,
        first.start.y.round() as i64,
        0x006d_7569,
    ));
    let mut gap = || MUI_SPACING.0 + (MUI_SPACING.1 - MUI_SPACING.0) * random.unit();
    let mut next = gap() * 0.5;
    let mut walked = 0.0;
    let mut muis = Vec::new();
    for segment in segments {
        let length = segment.start.distance(segment.end);
        while walked + length >= next {
            let along = (next - walked) / length.max(1e-9);
            muis.push(segment.start + (segment.end - segment.start) * along);
            next += gap();
        }
        walked += length;
    }
    muis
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
        beach.muis = vec![Point::new(0.0, 0.0)];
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
    fn the_muis_are_130_to_250_m_apart_along_a_shore() {
        let line: Vec<Point> = (0..=40)
            .map(|step| Point::new(step as f64 * 50.0, 0.0))
            .collect();
        let segments = crate::layout::index::segments_of(&line, false, 0);
        let muis = placed(&segments, 7);
        assert!(muis.len() >= 8, "{}", muis.len());
        for pair in muis.windows(2) {
            let gap = pair[0].distance(pair[1]);
            assert!((MUI_SPACING.0..=MUI_SPACING.1).contains(&gap), "{gap}");
        }
    }
}
