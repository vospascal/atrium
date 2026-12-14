//! Height: one function of the world, in metres above the water (the water is 0).
//!
//! It is one function of the point and not a height blended per tile from the
//! tile centres, because a blend per tile shows the grid: the height would
//! change in a pattern that repeats every tile. Here the ground under a point
//! decides what it is made of, and what the height does near a border depends
//! on the border and not on the tile:
//!
//! - `land`: the ground field. A land ground has a level and a roughness. Near
//!   a border the height is drawn to the height of the border, which is the
//!   mean of the two levels (0 at open water), and the roughness dies away on
//!   it, so the height is the same from both sides of a border and the land
//!   has no step in it anywhere.
//! - `foredune`: what sand does by the sea (a beach, one ridge, lower ground
//!   behind it) and `swales`: the troughs of a river foreland, both made of
//!   `shore`, how the nearest shore lies from a point; they enter the ground field.
//! - `hills`: raised and lowered tiles, laid on the ground field as one more
//!   function of the world, which makes way for water (`water` is how far it is).
//! - `bed`: open water, whose bed falls away from the shore.
//! - `sections`: what is laid over the ground, in this order: the sea dike (a
//!   border), ponds, the water lines (tile lines and creeks) and the raised
//!   lines. Each is a cross-section across the line, taken from the rules of
//!   its kind.
//! - `contours` and `relief`: the height sampled on a 1 m grid, and what that
//!   shows: lines of equal height, the lowest and highest point, and how deep
//!   into its patch each ground goes.
//!
//! Two helpers make it fast: `locate` finds the ground under a point from the
//! rings of the regions, and `layout::index` finds the segments of the chains,
//! the lines and the ponds near a point.
//!
//! The same distance, to the nearest chain of a region's ground, is the bed's
//! depth and the depth of a patch (`Surface::depth`), which the trees read.
//! The rim of the map does not count: a patch cut off by the edge of the map
//! runs on beyond it.

mod arrivals;
mod beach;
mod bed;
mod circulation;
mod contours;
mod drainage;
mod foredune;
mod hills;
mod land;
mod locate;
mod prints;
mod relief;
mod scour;
mod sections;
mod shore;
mod swales;
mod water;

use crate::kinds::{rules, LineFamily, Role, Swales, TileKind, TIDE_RANGE_METRES};
use crate::layout::bars::Bar;
use crate::layout::chains::Chain;
use crate::layout::index::{segments_of, Segment, SegmentIndex};
use crate::layout::lines::Line;
use crate::layout::ponds::Pool;
use crate::layout::regions::Region;
use crate::meet::Embankment;
use crate::point::Point;

use locate::Locator;

pub(crate) use circulation::Circulation;
pub use circulation::UPSTREAM_AGES;
pub(crate) use contours::Contour;
pub(crate) use hills::{Hill, Hills};
pub(crate) use prints::Prints;
pub(crate) use relief::{Earlier, Relief, Samples};
pub(crate) use swales::Trough;

/// How deep a patch is, at the most, in metres: the search for the nearest
/// chain stops here, and any point deeper than this is "this or more".
pub(crate) const DEPTH_CAP: f64 = 40.0;

/// The chains: where grounds meet.
#[derive(Debug)]
struct ChainField {
    index: SegmentIndex,
    grounds: Vec<(TileKind, TileKind)>,
    embankments: Vec<Option<Embankment>>,
    /// How far from a chain the farthest of the embankments reaches, in metres.
    embankment_reach: f64,
    /// Whether each chain has open water on one side of it: a shore.
    borders_water: Vec<bool>,
    /// Whether each chain has the sea on one side of it: a shore with dunes.
    borders_the_sea: Vec<bool>,
    /// Whether each chain has open water on both sides of it: where a lake meets the sea, a mouth.
    /// It is no shore: no land is across it.
    between_open_water: Vec<bool>,
    /// The two beds a mouth joins, when the map has a mouth, with where the land's shores are
    /// and where the borders between the two waters are.
    mouth: Option<bed::Mouth>,
    /// The chains that border open water with the water that arrives taken out of them, when a
    /// line runs into open water: where the bed is as far from land as it is from the nearest of these.
    shore_index: Option<SegmentIndex>,
}

impl ChainField {
    /// The index of the chains for the bed of open water: the one that has no shore where a
    /// line of water comes in.
    fn shore_index(&self) -> &SegmentIndex {
        self.shore_index.as_ref().unwrap_or(&self.index)
    }

    fn borders_open_water(&self, chain: usize) -> bool {
        self.borders_water[chain]
    }

    fn borders_sea(&self, chain: usize) -> bool {
        self.borders_the_sea[chain]
    }

    /// Whether `chain` is a shore of open water that land lies across: it borders open water on one
    /// side only.
    fn is_land_shore(&self, chain: usize) -> bool {
        self.borders_water[chain] && !self.between_open_water[chain]
    }

    fn separates(&self, chain: usize, ground: TileKind) -> bool {
        self.grounds[chain].0 == ground || self.grounds[chain].1 == ground
    }

    /// The ground on the other side of `chain` from `ground`.
    fn other(&self, chain: usize, ground: TileKind) -> TileKind {
        if self.grounds[chain].0 == ground {
            self.grounds[chain].1
        } else {
            self.grounds[chain].0
        }
    }
}

/// The water lines or the raised lines, one cross-section each.
#[derive(Debug)]
struct LineField<Section> {
    index: SegmentIndex,
    /// Half the width of each line and its cross-section.
    sections: Vec<(f64, Section)>,
    /// The largest of those half widths, in metres.
    widest_half: f64,
    /// Each half width and cross-section that some line has, once: a map has hundreds of lines
    /// of a few makes, and how far the lines reach from a point is asked for every point.
    distinct: Vec<(f64, Section)>,
}

impl<Section: Copy + std::fmt::Debug> LineField<Section> {
    fn new(index: SegmentIndex, sections: Vec<(f64, Section)>) -> LineField<Section> {
        let mut seen = std::collections::BTreeSet::new();
        let distinct = sections
            .iter()
            .filter(|section| seen.insert(format!("{section:?}")))
            .copied()
            .collect();
        LineField {
            index,
            widest_half: widest_half(&sections),
            distinct,
            sections,
        }
    }
}

/// A pond: the outline it has after the warp, and how deep its middle is.
#[derive(Debug)]
struct Pond {
    centre: Point,
    radius: f64,
    /// How far the outline gets from the centre, in metres.
    reach: f64,
    outline: Vec<Point>,
    depth: f64,
}

/// What rises out of the ground or the water of its own accord, and not from a border or a line:
/// the hills the lifted tiles make, and the sandbanks of a wide mouth.
pub(crate) struct Rises {
    pub(crate) hills: Hills,
    pub(crate) bars: Vec<Bar>,
}

/// The height of every point of a map, and how deep a point is inside its patch.
#[derive(Debug)]
pub(crate) struct Surface {
    locator: Locator,
    chains: ChainField,
    water_lines: LineField<crate::kinds::Channel>,
    raised_lines: LineField<crate::kinds::Ridge>,
    ponds: Vec<Pond>,
    /// Where a line of water runs into open water or a pond.
    arrivals: Vec<arrivals::Arrival>,
    hills: Hills,
    /// The sandbanks of a mouth: sand above the water, which have their own height.
    bars: Vec<Bar>,
    /// The bar along a sandy beach between high and low water, and the muis through it.
    beach: Option<beach::Beach>,
    seed: u64,
    /// What all of the above is near each part of the map, as one number a cell.
    prints: Prints,
}

impl Surface {
    pub(crate) fn new(
        regions: &[Region],
        chains: &[Chain],
        lines: &[Line],
        ponds: &[Pool],
        bounds: (Point, Point),
        seed: u64,
        rises: Rises,
    ) -> Surface {
        let Rises { hills, bars } = rises;
        let ponds: Vec<Pond> = ponds
            .iter()
            .filter_map(|pool| match rules(pool.source).role {
                Role::Pool(basin) => Some(Pond {
                    centre: pool.centre,
                    radius: pool.radius,
                    reach: pool
                        .outline
                        .iter()
                        .map(|point| point.distance(pool.centre))
                        .fold(pool.radius, f64::max),
                    outline: pool.outline.clone(),
                    depth: basin.depth,
                }),
                Role::Ground(_) | Role::OpenWater(_) | Role::Line(_) => None,
            })
            .collect();

        let locator = Locator::new(regions, bounds);
        let arrivals = arrivals::find(lines, &locator, &ponds);
        let chain_segments = chains
            .iter()
            .enumerate()
            .flat_map(|(owner, chain)| segments_of(&chain.line, chain.closed, owner))
            .collect();
        let embankments: Vec<Option<Embankment>> = chains
            .iter()
            .map(|chain| chain.border.and_then(|border| border.embankment()))
            .collect();
        let embankment_reach = embankments
            .iter()
            .flatten()
            .map(|bank| bank.flat + bank.rise * bank.slope_run)
            .fold(0.0, f64::max);
        let between_open_water: Vec<bool> = chains
            .iter()
            .map(|chain| {
                let open = |ground: TileKind| matches!(rules(ground).role, Role::OpenWater(_));
                open(chain.grounds.0) && open(chain.grounds.1)
            })
            .collect();
        let borders_water: Vec<bool> = chains
            .iter()
            .map(|chain| {
                let open = |ground: TileKind| matches!(rules(ground).role, Role::OpenWater(_));
                open(chain.grounds.0) || open(chain.grounds.1)
            })
            .collect();
        // Where a line runs into open water the shore is not a shore: the bed is as far from land
        // as from the chains with the water that arrives taken out of them.
        let shore_index = arrivals
            .iter()
            .any(|arrival| arrival.in_open_water)
            .then(|| {
                let open_arrivals: Vec<arrivals::Arrival> = arrivals
                    .iter()
                    .filter(|arrival| arrival.in_open_water)
                    .cloned()
                    .collect();
                let segments = chains
                    .iter()
                    .enumerate()
                    .filter(|(owner, _)| borders_water[*owner])
                    .flat_map(|(owner, chain)| {
                        match arrivals::cut(&chain.line, chain.closed, &open_arrivals) {
                            Some(pieces) => pieces
                                .iter()
                                .flat_map(|piece| segments_of(piece, false, owner))
                                .collect(),
                            None => segments_of(&chain.line, chain.closed, owner),
                        }
                    })
                    .collect();
                SegmentIndex::new(bounds, segments)
            });
        let mouth = between_open_water.contains(&true).then(|| {
            let segments_where = |wanted: &dyn Fn(usize) -> bool| -> Vec<Segment> {
                chains
                    .iter()
                    .enumerate()
                    .filter(|(owner, _)| wanted(*owner))
                    .flat_map(|(owner, chain)| segments_of(&chain.line, chain.closed, owner))
                    .collect()
            };
            bed::Mouth::of_the_kinds(
                bounds,
                segments_where(&|chain| borders_water[chain] && !between_open_water[chain]),
                segments_where(&|chain| between_open_water[chain]),
            )
        });
        let chain_field = ChainField {
            index: SegmentIndex::new(bounds, chain_segments),
            grounds: chains.iter().map(|chain| chain.grounds).collect(),
            embankments,
            embankment_reach,
            borders_water,
            borders_the_sea: chains
                .iter()
                .map(|chain| {
                    let sea = |ground: TileKind| {
                        matches!(rules(ground).role, Role::OpenWater(bed) if bed.sea)
                    };
                    sea(chain.grounds.0) || sea(chain.grounds.1)
                })
                .collect(),
            mouth,
            between_open_water,
            shore_index,
        };

        let mut water_segments = Vec::new();
        let mut water_sections = Vec::new();
        let mut raised_segments = Vec::new();
        let mut raised_sections = Vec::new();
        for line in lines {
            match line.family {
                LineFamily::Water(channel) => {
                    water_segments.extend(segments_of(
                        &line.points,
                        line.closed,
                        water_sections.len(),
                    ));
                    water_sections.push((line.width / 2.0, channel));
                }
                LineFamily::Raised(ridge) => {
                    raised_segments.extend(segments_of(
                        &line.points,
                        line.closed,
                        raised_sections.len(),
                    ));
                    raised_sections.push((line.width / 2.0, ridge));
                }
                // A planted lane lies on the ground: it has no height of its own.
                LineFamily::Planted(_) => {}
            }
        }

        let mut surface = Surface {
            locator,
            chains: chain_field,
            water_lines: LineField::new(SegmentIndex::new(bounds, water_segments), water_sections),
            raised_lines: LineField::new(
                SegmentIndex::new(bounds, raised_segments),
                raised_sections,
            ),
            ponds,
            arrivals,
            hills,
            bars,
            beach: beach::Beach::new(
                bounds,
                &chains
                    .iter()
                    .map(|chain| (chain.line.as_slice(), chain.closed, chain.grounds))
                    .collect::<Vec<_>>(),
                seed,
            ),
            seed,
            prints: Prints::none(),
        };
        surface.prints = Prints::of(&surface, bounds);
        surface
    }

    /// The surface with the bed the water shapes through a river's mouth, and the flow through it: the
    /// river's bed shaped in `scour::ROUNDS` rounds, each with the flow `solve` finds on the bed as it
    /// is (`scour.rs`), then the channels out over the sea's sand from what crosses the border and
    /// from `lines` that end there (`drainage.rs`). `velocity` reads a flow at a point, east and north
    /// in metres a second. A map inside `bounds` with no mouth is as it was, with the flow on it.
    pub(crate) fn shaped<Flow>(
        mut self,
        bounds: (Point, Point),
        lines: &[Line],
        solve: impl Fn(&Surface, Option<&dyn Fn(Point) -> f64>) -> Flow,
        velocity: impl Fn(&Flow, Point) -> [f64; 2],
    ) -> (Surface, Flow) {
        let Some(made) = scour::made(&self) else {
            let flow = solve(&self, None);
            return (self, flow);
        };
        if let Some(mouth) = &mut self.chains.mouth {
            mouth.scour = Some(made);
        }
        // the river at low water, through the bed as it is, shapes it a round further, and then
        // carves the channels out over the sea's sand from where it crosses the border
        let mut at_low_water = None;
        for round in 0..=scour::ROUNDS {
            let scour = self
                .chains
                .mouth
                .as_ref()
                .and_then(|mouth| mouth.scour.as_ref())
                .expect("the mouth's bed");
            let flow = solve(&self, Some(&|point| scour.low_water_at(point)));
            if round == scour::ROUNDS {
                at_low_water = Some(flow);
                break;
            }
            let Some(next) = scour::next(&self, scour, &|point| velocity(&flow, point)) else {
                at_low_water = Some(flow);
                break;
            };
            if let Some(mouth) = &mut self.chains.mouth {
                mouth.scour = Some(next);
            }
        }
        let at_low_water = at_low_water.expect("a round is solved");
        let carved = self
            .chains
            .mouth
            .as_ref()
            .and_then(|mouth| mouth.scour.as_ref())
            .and_then(|scour| {
                drainage::carved(
                    &self,
                    lines,
                    &|point| velocity(&at_low_water, point),
                    &|point| scour.low_water_at(point),
                    scour.prism(),
                )
            });
        if let Some(mouth) = &mut self.chains.mouth {
            mouth.carved = carved;
        }
        // and the flow at high water on the bed so shaped, which the map's water shows
        let flow = solve(&self, None);
        self.prints = Prints::of(&self, bounds);
        (self, flow)
    }

    /// What the surface is near each part of the map: what says where a later surface is the same.
    pub(crate) fn prints(&self) -> &Prints {
        &self.prints
    }

    /// The ground at `point`, or `None` outside the map.
    pub(crate) fn ground(&self, point: Point) -> Option<TileKind> {
        self.locator.ground(point)
    }

    /// How much of the tide's fall reaches `point`, from 0 to 1, in open water of the sea's bed (`sea`)
    /// or a lake's: all of it in the sea, and in a lake only up a river from a mouth (`bed.rs`).
    pub(crate) fn tide_share(&self, point: Point, sea: bool) -> f64 {
        match &self.chains.mouth {
            _ if sea => 1.0,
            Some(mouth) => mouth.tide_share(point, false),
            None => 0.0,
        }
    }

    /// How far below high water the water at `point` falls at most at low tide, in metres, where its
    /// bed is `depth` deep: the tide's range, or less in a channel carved over the sea's sand that keeps
    /// the water running down it (`drainage.rs`), where the channel is the bed.
    pub(crate) fn fall_at_most(&self, point: Point, depth: f64) -> f64 {
        let carved = self
            .chains
            .mouth
            .as_ref()
            .and_then(|mouth| mouth.carved.as_ref())
            .filter(|carved| carved.depth_at(point) >= depth - 0.02)
            .and_then(|carved| carved.stand_at(point));
        // and a beach's trough keeps its water up to the sill of its muis, and a mui its stream
        let beach = self.beach.as_ref().and_then(|beach| beach.stand_at(point));
        [carved, beach]
            .into_iter()
            .flatten()
            .fold(TIDE_RANGE_METRES, f64::min)
    }

    /// The current the waves drive along the sandy beaches, on the bed of `samples` (`circulation.rs`).
    pub(crate) fn circulation(&self, samples: &Samples) -> Option<Circulation> {
        Circulation::solve(self.beach.as_ref()?, samples)
    }

    /// Where the beach posts stand along the sandy beaches (`beach.rs`), those on the ground of `samples`
    /// above high water: a post that would stand in the water of a narrow beach is left out.
    pub(crate) fn beach_posts(&self, samples: &relief::Samples) -> Vec<Point> {
        self.beach.as_ref().map_or(Vec::new(), |beach| {
            beach
                .posts
                .iter()
                .copied()
                .filter(|post| samples.height_at(*post).is_some_and(|height| height > 0.2))
                .collect()
        })
    }

    /// The beach's open muis, where each meets the high-water line (`beach.rs`).
    #[cfg(test)]
    pub(crate) fn beach_muis(&self) -> Vec<Point> {
        self.beach.as_ref().map_or(Vec::new(), |beach| {
            beach
                .muis
                .iter()
                .filter(|mui| mui.open == 1.0)
                .map(|mui| mui.at)
                .collect()
        })
    }

    /// Whether a sandy beach's bar, trough or mui shapes the sea's bed at `point` (`beach.rs`).
    #[cfg(test)]
    pub(crate) fn on_a_beach_bar(&self, point: Point) -> bool {
        self.beach.as_ref().is_some_and(|beach| beach.shapes(point))
    }

    /// How much deeper the water scoured the river's bed at `point` through its mouth, in metres
    /// (`scour.rs`); 0 where it filled it or left it.
    #[cfg(test)]
    pub(crate) fn scoured(&self, point: Point) -> f64 {
        self.chains
            .mouth
            .as_ref()
            .and_then(|mouth| mouth.scour.as_ref())
            .map_or(0.0, |scour| scour.change_at(point).max(0.0))
    }

    /// Whether the water shaped the bed at `point` through a river's mouth: scoured or filled the
    /// river's (`scour.rs`), or carved a channel over the sea's sand (`drainage.rs`).
    #[cfg(test)]
    pub(crate) fn in_a_channel(&self, point: Point) -> bool {
        self.chains.mouth.as_ref().is_some_and(|mouth| {
            mouth
                .scour
                .as_ref()
                .is_some_and(|scour| scour.change_at(point) != 0.0)
                || mouth
                    .carved
                    .as_ref()
                    .is_some_and(|carved| carved.depth_at(point) > 0.0)
        })
    }

    /// The height at `point` in metres above the water, or `None` outside the map.
    pub(crate) fn height(&self, point: Point) -> Option<f64> {
        let ground = self.ground(point)?;
        if let Some(sand) = self.bars.iter().find_map(|bar| bar.height(point)) {
            return Some(sand);
        }
        let bare = match rules(ground).role {
            Role::Ground(land) => land::height(self, point, ground, land),
            Role::OpenWater(bed) => bed::height(self, point, ground, bed),
            // A region's ground is land or open water; a pond and a line
            // have the ground of their banks.
            Role::Pool(_) | Role::Line(_) => return None,
        };
        let raised = bare + sections::embankment(self, point);
        let pooled = sections::ponds(self, point, raised);
        let in_open_water = matches!(rules(ground).role, Role::OpenWater(_));
        let channelled = sections::water_lines(self, point, pooled, in_open_water);
        Some(sections::raised_lines(self, point, channelled))
    }

    /// The height at `point`, or at the nearest point inside the map when it
    /// is on the rim or past it: where the drawing stands the end of a line or
    /// the corner of a region, which is a point the ground under it is not
    /// defined at, and wants the height there all the same. The nearest is
    /// looked for in eight directions at growing distances, so the answer is
    /// always the same one. 0 when there is no map within 5 m.
    pub(crate) fn height_near(&self, point: Point) -> f64 {
        if let Some(height) = self.height(point) {
            return height;
        }
        for radius in [1e-4, 1e-2, 0.5, 2.0, 5.0] {
            for step in 0..8 {
                let angle = std::f64::consts::TAU * f64::from(step) / 8.0;
                let moved = point + Point::new(angle.cos(), angle.sin()) * radius;
                if let Some(height) = self.height(moved) {
                    return height;
                }
            }
        }
        0.0
    }

    /// Whether an open-water shore is within the reach of `swales` of `point`.
    pub(crate) fn has_swales_near(&self, point: Point, swales: Swales) -> bool {
        swales::reaches(self, point, swales)
    }

    /// The nearest trough of `swales` to `point`, which is on the ground of a
    /// kind that has them: where its pools lie.
    pub(crate) fn trough_near(&self, point: Point, swales: Swales) -> Option<Trough> {
        swales::trough_near(self, point, swales)
    }

    /// How far `point` is inside its patch: the distance to the nearest chain
    /// that has `ground` on one side, at most `DEPTH_CAP`. The rim does not count.
    /// For open water on a map with a mouth it is the distance to land, as the bed is:
    /// the border between a lake and the sea is no edge of either.
    pub(crate) fn depth(&self, point: Point, ground: TileKind) -> f64 {
        let open_water = matches!(rules(ground).role, Role::OpenWater(_));
        if open_water && self.chains.mouth.is_some() {
            return self
                .chains
                .shore_index()
                .nearest(point, DEPTH_CAP, |chain| self.chains.is_land_shore(chain));
        }
        if open_water {
            return self.distance_to_shore_of(point, ground, DEPTH_CAP);
        }
        self.distance_to_chain_of(point, ground, DEPTH_CAP)
    }

    /// The depth of the deepest bed at `point`: its kind's `deepest`, or across a mouth the mix of the two.
    /// `None` where the point is not open water.
    pub(crate) fn deepest_at(&self, point: Point) -> Option<f64> {
        let ground = self.ground(point)?;
        match rules(ground).role {
            Role::OpenWater(bed) => Some(bed::deepest(self, point, bed)),
            _ => None,
        }
    }

    /// The distance from `point` to the nearest chain that has `ground` on one
    /// side, or `cap` if none is nearer.
    /// The distance from `point` to the nearest shore of the open water `ground`, or `cap` if none
    /// is nearer: where a line of water comes in there is no shore.
    fn distance_to_shore_of(&self, point: Point, ground: TileKind, cap: f64) -> f64 {
        self.chains
            .shore_index()
            .nearest(point, cap, |chain| self.chains.separates(chain, ground))
    }

    /// The parts of the line `points`, a chain or the outline of a pond, that are left when the
    /// water of every line that runs into the open water or the pond is taken out of it, so that
    /// nothing is drawn along a bank across the water that arrives; `None` when nothing is.
    pub(crate) fn without_arriving_water(
        &self,
        points: &[Point],
        closed: bool,
    ) -> Option<Vec<Vec<Point>>> {
        arrivals::cut(points, closed, &self.arrivals)
    }

    /// Whether `point` is in the water of a line near where it runs into open water or a pond: the
    /// last stretch of it, as wide as the line.
    pub(crate) fn in_arriving_water(&self, point: Point) -> bool {
        self.arrivals.iter().any(|arrival| arrival.holds(point))
    }

    /// The water lines that run into open water or a pond, for the tests.
    #[cfg(test)]
    pub(crate) fn arrivals(&self) -> &[arrivals::Arrival] {
        &self.arrivals
    }

    fn distance_to_chain_of(&self, point: Point, ground: TileKind, cap: f64) -> f64 {
        self.chains
            .index
            .nearest(point, cap, |chain| self.chains.separates(chain, ground))
    }
}

/// The largest half width of `sections`, 0 for none.
fn widest_half<Section>(sections: &[(f64, Section)]) -> f64 {
    sections.iter().map(|(half, _)| *half).fold(0.0, f64::max)
}
