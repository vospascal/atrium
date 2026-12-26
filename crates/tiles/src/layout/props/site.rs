//! What the ground is under and round a prop: water, paths, trunks, drops and what grazes there.

use std::cell::RefCell;
use std::collections::HashMap;

use crate::kinds::{LineFamily, TileKind};
use crate::landmark::LandmarkKind;
use crate::layout::index::{Segment, SegmentIndex};
use crate::layout::{Layout, Line, Origin, PoolIndex, Samples};
use crate::meet::Border;
use crate::point::Point;

/// Ground lower than this over the water, in metres, is wet: nothing stands on it.
pub(super) const DRY_METRES: f64 = 0.05;

/// How near a tree's middle a post or a rail may come, in metres: a trunk and its root flare.
pub(super) const TRUNK_CLEARANCE: f64 = 0.6;

/// How near a ditch or a canal makes ground a polder's, where the ditches are the fences, in metres: two
/// tiles.
const DITCHED_WITHIN: f64 = 60.0;

/// The grazed kinds: what a fence keeps stock in on.
pub(super) fn grazed(kind: Option<TileKind>) -> bool {
    matches!(kind, Some(TileKind::Pasture | TileKind::Damp))
}

/// The line, closed on itself when it is a ring.
pub(super) fn whole(line: &[Point], closed: bool) -> Vec<Point> {
    let mut whole = line.to_vec();
    if closed && line.len() > 2 {
        whole.push(line[0]);
    }
    whole
}

/// A dike the tiles laid or one a border makes against the sea.
pub(super) struct Dike {
    pub(super) line: Vec<Point>,
    /// How far from its middle the foot of its slope is, in metres.
    pub(super) foot: f64,
    /// For one against the sea the side its land is on: 1 for the left of its line, -1 for the right.
    pub(super) land_side: Option<f64>,
}

fn dikes(layout: &Layout) -> Vec<Dike> {
    let laid = layout.lines.iter().filter_map(|line| match line.family {
        LineFamily::Raised(ridge) if line.kind == TileKind::Dike => Some(Dike {
            line: whole(&line.points, line.closed),
            foot: line.width / 2.0 + ridge.slope_width(),
            land_side: None,
        }),
        _ => None,
    });
    let against_the_sea = layout.chains.iter().filter_map(|chain| {
        let bank = chain.border.and_then(Border::embankment)?;
        Some(Dike {
            line: whole(&chain.line, chain.closed),
            foot: bank.flat + bank.rise * bank.slope_run,
            // `grounds` is the left side of the line and the right one
            land_side: Some(if grazed(Some(chain.grounds.0)) {
                1.0
            } else {
                -1.0
            }),
        })
    });
    laid.chain(against_the_sea).collect()
}

pub(super) struct Site<'a> {
    pub(super) layout: &'a Layout,
    pub(super) samples: &'a Samples,
    /// The segments of the water lines the tiles laid; `owner` is the line's place.
    pub(super) water: SegmentIndex,
    /// The segments of every path; `owner` is the path's place.
    pub(super) paths: SegmentIndex,
    pub(super) dikes: Vec<Dike>,
    /// The segments of `dikes`; `owner` is the dike's place.
    dike_lines: SegmentIndex,
    /// The trees, each a segment of no length; `owner` is the tree's place.
    trees: SegmentIndex,
    ponds: PoolIndex,
    pools: PoolIndex,
    /// Where the lighthouse stands: no fence runs through it.
    buildings: Vec<Point>,
    /// What `drop_near` found, by square metre.
    drops: RefCell<HashMap<(i64, i64), Option<Point>>>,
}

/// Whether `line` is water that stands where the tiles laid it: a creek is a few wet metres a person wades.
pub(super) fn is_water(line: &Line) -> bool {
    line.origin == Origin::Tiles && line.family.is_water()
}

/// The segments of a line, each owned by `owner`.
fn segments(points: &[Point], closed: bool, owner: usize) -> impl Iterator<Item = Segment> + '_ {
    let closing = (closed && points.len() > 2).then(|| Segment {
        start: points[points.len() - 1],
        end: points[0],
        owner,
    });
    points
        .windows(2)
        .map(move |pair| Segment {
            start: pair[0],
            end: pair[1],
            owner,
        })
        .chain(closing)
}

impl<'a> Site<'a> {
    pub(super) fn new(layout: &'a Layout) -> Site<'a> {
        let water = layout
            .lines
            .iter()
            .enumerate()
            .filter(|(_, line)| is_water(line))
            .flat_map(|(owner, line)| segments(&line.points, line.closed, owner))
            .collect();
        let paths = layout
            .paths
            .iter()
            .enumerate()
            .flat_map(|(owner, path)| segments(&path.line, false, owner))
            .collect();
        let trees = layout
            .trees
            .iter()
            .enumerate()
            .map(|(owner, tree)| Segment {
                start: tree.point,
                end: tree.point,
                owner,
            })
            .collect();
        let dikes = dikes(layout);
        let dike_lines = dikes
            .iter()
            .enumerate()
            .flat_map(|(owner, dike)| segments(&dike.line, false, owner))
            .collect();
        Site {
            dikes,
            dike_lines: SegmentIndex::new(layout.bounds, dike_lines),
            layout,
            samples: &layout.relief().samples,
            water: SegmentIndex::new(layout.bounds, water),
            paths: SegmentIndex::new(layout.bounds, paths),
            trees: SegmentIndex::new(layout.bounds, trees),
            ponds: PoolIndex::new(layout.bounds, &layout.ponds),
            pools: PoolIndex::new(layout.bounds, &layout.pools),
            drops: RefCell::default(),
            buildings: layout
                .surface
                .landmarks(&layout.relief().samples)
                .iter()
                .filter(|landmark| landmark.kind() == LandmarkKind::Lighthouse)
                .map(|landmark| Point::new(landmark.east(), landmark.north()))
                .collect(),
        }
    }

    /// Whether a building stands within `reach` of `point`.
    pub(super) fn built_on(&self, point: Point, reach: f64) -> bool {
        self.buildings
            .iter()
            .any(|building| point.distance(*building) < reach)
    }

    /// `point` seen through the nearest point of a path within `reach` of it: the place as far off on the
    /// path's other side.
    pub(super) fn across_path(&self, point: Point, reach: f64) -> Option<Point> {
        let mut nearest: Option<(Point, f64)> = None;
        self.paths.within(point, reach, |segment| {
            let along = segment.end - segment.start;
            let length = along.x * along.x + along.y * along.y;
            let share = if length == 0.0 {
                0.0
            } else {
                let from = point - segment.start;
                ((from.x * along.x + from.y * along.y) / length).clamp(0.0, 1.0)
            };
            let on = segment.start + along * share;
            let distance = point.distance(on);
            if nearest.is_none_or(|(_, least)| distance < least) {
                nearest = Some((on, distance));
            }
        });
        nearest.map(|(on, _)| on + (on - point))
    }

    pub(super) fn height(&self, point: Point) -> Option<f64> {
        self.samples.height_at(point)
    }

    /// The kind of ground under `point`.
    pub(super) fn ground(&self, point: Point) -> Option<TileKind> {
        self.layout.surface.ground(point)
    }

    /// The nearest water line within `reach` of `point`, and how far its edge is: less than 0 inside it.
    pub(super) fn water_within(&self, point: Point, reach: f64) -> Option<(&Line, f64)> {
        let widest = 8.0;
        let mut found: Option<(usize, f64)> = None;
        self.water.within(point, reach + widest / 2.0, |segment| {
            let edge = segment.distance(point) - self.layout.lines[segment.owner].width / 2.0;
            if edge <= reach && found.is_none_or(|(_, nearest)| edge < nearest) {
                found = Some((segment.owner, edge));
            }
        });
        found.map(|(owner, edge)| (&self.layout.lines[owner], edge))
    }

    /// Whether `point` is off the map, in the water or in a pool.
    pub(super) fn wet(&self, point: Point) -> bool {
        match self.height(point) {
            // the ground's kind is the dearest to look up, and open water lies at height 0
            Some(height) => {
                height < DRY_METRES
                    || (height < 1.0 && self.ground(point).is_none_or(TileKind::is_water))
                    || self.water_within(point, 0.15).is_some()
                    || self.ponds.holding(&self.layout.ponds, point).is_some()
                    || self.pools.holding(&self.layout.pools, point).is_some()
            }
            None => true,
        }
    }

    /// Whether there is water, or the map's rim, `reach` off `point` on any side.
    pub(super) fn water_round(&self, point: Point, reach: f64) -> bool {
        (0..16).any(|turn| {
            let (sine, cosine) = (f64::from(turn) * std::f64::consts::PI / 8.0).sin_cos();
            self.wet(point + Point::new(cosine, sine) * reach)
        })
    }

    /// Whether `point` is where ditches or canals drain the land, so that they are its fences.
    pub(super) fn ditched(&self, point: Point) -> bool {
        let mut found = false;
        self.water.within(point, DITCHED_WITHIN, |segment| {
            let line = &self.layout.lines[segment.owner];
            found |= matches!(line.kind, TileKind::Ditch | TileKind::Canal)
                && matches!(line.family, LineFamily::Water(_))
                && segment.distance(point) <= DITCHED_WITHIN;
        });
        found
    }

    /// How far the nearest path's edge is from `point`, at most `reach`.
    pub(super) fn path_edge(&self, point: Point, reach: f64) -> f64 {
        let widest = 3.0;
        let mut nearest = reach;
        self.paths.within(point, reach + widest / 2.0, |segment| {
            let edge = segment.distance(point) - self.layout.paths[segment.owner].width() / 2.0;
            nearest = nearest.min(edge);
        });
        nearest
    }

    /// Whether `point` is no nearer than `reach` to the line of the path `owner`.
    pub(super) fn off_path(&self, owner: usize, point: Point, reach: f64) -> bool {
        let mut off = true;
        self.paths.within(point, reach, |segment| {
            off &= segment.owner != owner || segment.distance(point) >= reach;
        });
        off
    }

    /// Whether `point` is past the foot of every dike by `past` metres.
    pub(super) fn off_dikes(&self, point: Point, past: f64) -> bool {
        let widest = self.dikes.iter().map(|dike| dike.foot).fold(0.0, f64::max);
        let mut off = true;
        self.dike_lines.within(point, widest + past, |segment| {
            off &= segment.distance(point) >= self.dikes[segment.owner].foot + past;
        });
        off
    }

    /// The nearest tree's foot within `reach` of `point`.
    pub(super) fn trunk(&self, point: Point, reach: f64) -> Option<Point> {
        let mut found: Option<(Point, f64)> = None;
        self.trees.within(point, reach, |segment| {
            let distance = point.distance(segment.start);
            if distance <= reach && found.is_none_or(|(_, nearest)| distance < nearest) {
                found = Some((segment.start, distance));
            }
        });
        found.map(|(at, _)| at)
    }

    /// The way towards the deepest drop of more than `FALL_METRES` within `CLIFF_BACK` of `point`: a cliff's
    /// edge.
    pub(super) fn drop_near(&self, point: Point) -> Option<Point> {
        // looked for once in each square metre: the steps back from an edge ask again and again
        let cell = (point.x.round() as i64, point.y.round() as i64);
        if let Some(found) = self.drops.borrow().get(&cell) {
            return *found;
        }
        let found = self.drop_at(Point::new(cell.0 as f64, cell.1 as f64));
        self.drops.borrow_mut().insert(cell, found);
        found
    }

    fn drop_at(&self, point: Point) -> Option<Point> {
        const CLIFF_BACK: f64 = 8.0;
        const FALL_METRES: f64 = 2.5;
        let height = self.height(point)?;
        let mut deepest: Option<(Point, f64)> = None;
        for step in 0..8 {
            let angle = f64::from(step) * std::f64::consts::FRAC_PI_4;
            let way = Point::new(angle.cos(), angle.sin());
            for out in [CLIFF_BACK / 2.0, CLIFF_BACK] {
                let beyond = self.height(point + way * out).unwrap_or(0.0);
                let fall = height - beyond;
                if fall > FALL_METRES && deepest.is_none_or(|(_, deep)| fall > deep) {
                    deepest = Some((way, fall));
                }
            }
        }
        deepest.map(|(way, _)| way)
    }
}
