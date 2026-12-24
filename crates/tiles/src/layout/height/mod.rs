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
//! - `downs` and `cliff`: what chalk and slate do inland (a down that rises
//!   with its raised tiles and comes down to other land under a scarp) and
//!   where they meet the sea (a cliff, each by its kind's figures); they enter
//!   the ground field.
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
mod back_wall;
mod bar_state;
mod beach;
mod bed;
mod blocks;
mod circulation;
mod cliff;
mod contours;
mod cuts;
mod downs;
mod drainage;
mod foot;
mod foredune;
mod hills;
mod land;
mod ledges;
mod locate;
mod low_water;
mod platform;
mod pocket;
mod prints;
mod reefs;
mod relief;
mod scour;
mod sections;
mod shelter;
mod shore;
mod slufter;
mod swales;
mod tidal;
mod wall_rocks;
mod water;

use std::sync::Arc;

use crate::kinds::{rules, LineFamily, Reefs, Role, Swales, TileKind, TIDE_RANGE_METRES};
use crate::landmark::{Bed, Landmark, LandmarkKind, GROYNE_SECTION_METRES};
use crate::layout::bars::Bar;
use crate::layout::chains::Chain;
use crate::layout::index::{segments_of, Segment, SegmentIndex};
use crate::layout::lines::{Flow, Line, Origin};
use crate::layout::ponds::Pool;
use crate::layout::regions::Region;
use crate::meet::Embankment;
use crate::parallel::in_parallel;
use crate::point::{smoothstep, Point};

use locate::Locator;

pub(crate) use back_wall::BackWalls;
pub(crate) use circulation::Circulation;
pub use circulation::{
    CurrentTides, SeaCurrent, ANGLED_TIDES, CURRENT_LEAST_STIRRING, CURRENT_WAVE_HEIGHT,
    UPSTREAM_AGES,
};
#[cfg(test)]
pub(crate) use cliff::{distance_to as cliff_distance_to, profile as cliff_profile};
pub(crate) use contours::Contour;
pub(crate) use hills::{Hill, Hills};
#[cfg(test)]
pub(crate) use pocket::BERM;
pub(crate) use prints::{Changed, Prints, REACH};
pub(crate) use relief::{Earlier, Relief, Samples};
pub(crate) use swales::Trough;
use tidal::{MUD_BLEND, MUD_REACH, STRAND_DOWN, STRAND_EDGE, STRAND_UP};
pub(crate) use tidal::{SALT_FROM, TRICKLE};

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
    /// How much each chain is the shore of a pocket beach, 0 to 1 (`pocket.rs`): 0 for all but a short
    /// shore of sand held between two of higher ground, and `None` on a map with no such shore.
    pocket: Option<Vec<f64>>,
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

    /// Whether `chain` has on one side of it a ground that `wanted` accepts.
    fn separates_any(&self, chain: usize, wanted: fn(TileKind) -> bool) -> bool {
        wanted(self.grounds[chain].0) || wanted(self.grounds[chain].1)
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
    /// The walls behind the sand beaches, cut into the chains before the regions were made of them.
    pub(crate) walls: Option<BackWalls>,
    /// The dry valleys cut into the downs (`layout/valleys.rs`).
    pub(crate) valleys: Vec<crate::layout::valleys::Valley>,
}

/// What a surface is laid out with besides the map's tiles: the seed, and how many days it is since a storm
/// when the map says (`TileMap::days_since_storm`), which the bar and the muis of a sandy beach follow.
#[derive(Clone, Copy)]
pub(crate) struct Setting {
    pub(crate) seed: u64,
    pub(crate) days_since_storm: Option<u32>,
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
    /// Where a down comes down to other land and to inland water, when the map has ground that stands as downs.
    scarps: Option<downs::Scarps>,
    /// The borders where raised rock stands behind a sand beach at the sea (`back_wall.rs`), `None` when there
    /// is none.
    walls: Option<back_wall::BackWalls>,
    /// The dry valleys cut into the downs, when the map has one (`cuts.rs`).
    cuts: Option<cuts::Cuts>,
    /// How wide the foot of a cliff is along each shore of a kind with a cliff, when one has a foot (`foot.rs`).
    feet: Option<foot::Feet>,
    /// The shores of the sea with a wave-cut platform off them and the others, when one has (`platform.rs`).
    platforms: Option<platform::Platforms>,
    /// The kinds of the map's shores of the sea with rock at their foot, and their figures (`reefs.rs`).
    reefs: Vec<(TileKind, &'static Reefs)>,
    /// The sandbanks of a mouth: sand above the water, which have their own height.
    bars: Vec<Bar>,
    /// The bar along a sandy beach between high and low water, and the muis through it.
    beach: Option<beach::Beach>,
    /// The landmarks that stand in the water, on a mound of the sea's bed (`LandmarkKind::mound`): the
    /// offshore lighthouse (`offshore_site`).
    in_the_water: Vec<Landmark>,
    seed: u64,
    /// The tides the sea's current is solved at, which follow the bar the days since a storm leave.
    current_tides: CurrentTides,
    /// The days since a storm the map says (`TileMap::days_since_storm`).
    days_since_storm: Option<u32>,
    /// The shores the tide rises and falls on, those of the sea's salt water, and the marshes on them (`tidal.rs`).
    tidal: tidal::Tidal,
    /// The channels down the mud of the creeks of the sea sheltered from the open sea, which keep water at low tide
    /// (`low_water.rs`).
    low_water: Option<drainage::Carved>,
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
        setting: Setting,
        rises: Rises,
    ) -> Surface {
        let Setting {
            seed,
            days_since_storm,
        } = setting;
        let Rises {
            hills,
            bars,
            valleys,
            walls,
        } = rises;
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
        // how much each shore of sand is a pocket beach, from what stands at its ends: the ground's level, a
        // raised tile's hill and a sea dike's crest
        let shores: Vec<(&[Point], bool, (TileKind, TileKind))> = chains
            .iter()
            .map(|chain| (chain.line.as_slice(), chain.closed, chain.grounds))
            .collect();
        let pocket = pocket::shares(&shores, |chain, end| {
            let (first, second) = chains[chain].grounds;
            let level = [first, second]
                .into_iter()
                .filter_map(|ground| match rules(ground).role {
                    Role::Ground(land) => Some(land.level),
                    Role::OpenWater(_) | Role::Pool(_) | Role::Line(_) => None,
                })
                .fold(0.0, f64::max);
            level + hills.rise(end) + embankments[chain].map_or(0.0, |bank| bank.rise)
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
            pocket,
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

        let tidal = tidal::Tidal::new(
            regions,
            chains,
            &chain_field,
            &locator,
            &arrivals,
            lines,
            bounds,
        );
        let outlets = outlets(regions, lines, &|point| locator.ground(point));
        let beach = beach::Beach::new(
            bounds,
            &shores,
            chain_field.pocket.as_deref(),
            &outlets,
            &|point| {
                locator
                    .ground(point)
                    .is_some_and(|kind| matches!(rules(kind).role, Role::OpenWater(bed) if bed.sea))
            },
            seed,
            days_since_storm,
        );
        let scarps = downs::Scarps::new(regions, chains, lines, &ponds, walls.as_ref(), bounds);
        let mut highest_down = 0.0_f64;
        hills.each_down(|_, amplitude| highest_down = highest_down.max(amplitude));
        let cuts = cuts::Cuts::new(valleys, highest_down);
        let feet = foot::Feet::new(chains, &locator, bounds);
        let platforms = platform::Platforms::new(chains, bounds);
        let reefs = reef_shores(chains);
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
            scarps,
            walls,
            cuts,
            feet,
            platforms,
            reefs,
            bars,
            beach,
            in_the_water: Vec::new(),
            seed,
            current_tides: CurrentTides::after(days_since_storm),
            days_since_storm,
            tidal,
            low_water: None,
            prints: Prints::none(),
        };
        // turned to face out to sea, the way from the beach it stands off: its light's white sector shines out
        // along the way in, and it is dark towards the land (`lamp::SECTORS` in the map app)
        surface.in_the_water = offshore_site(&surface, bounds)
            .map(|(at, out)| {
                Landmark::turned(
                    LandmarkKind::OffshoreLighthouse,
                    at.x,
                    at.y,
                    out.y.atan2(out.x),
                )
            })
            .into_iter()
            .collect();
        // carved into the bed as made, which it reads
        surface.low_water = low_water::carved(&surface, lines, bounds);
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
        solve: impl Fn(&Surface, Option<&(dyn Fn(Point) -> f64 + Sync)>) -> Flow,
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

    /// How far `point` is from the sea's shore, in metres, as the foredune measures it (the shore of a sea
    /// that sand meets, not cut off from it by another ground), or `None` when it is `reach` or more off.
    pub(crate) fn distance_to_the_sea(&self, point: Point, reach: f64) -> Option<f64> {
        let sea = |chain: usize| {
            self.chains.borders_sea(chain) && self.chains.separates(chain, TileKind::Sand)
        };
        let distance = self.chains.index.nearest(point, reach, sea);
        (distance < reach).then_some(distance)
    }

    /// The ground at `point`, or `None` outside the map.
    pub(crate) fn ground(&self, point: Point) -> Option<TileKind> {
        self.locator.ground(point)
    }

    /// Whether the box from `low` to `high` reaches into the box round a slufter (`in_a_slufter`).
    pub(crate) fn slufters_reach(&self, low: Point, high: Point) -> bool {
        self.beach.as_ref().is_some_and(|beach| {
            beach.zwins.iter().any(|zwin| {
                zwin.basin.0.x <= high.x
                    && low.x <= zwin.basin.1.x
                    && zwin.basin.0.y <= high.y
                    && low.y <= zwin.basin.1.y
            })
        })
    }

    /// Whether the region `region` (its place in the regions) is a slufter's: a marsh a zwin drains.
    fn is_a_slufter(&self, region: usize) -> bool {
        self.beach
            .as_ref()
            .is_some_and(|beach| beach.zwins.iter().any(|zwin| zwin.region == region))
    }

    /// Whether `point` is on the floor of a slufter, the marsh behind a zwin (`slufter.rs`): where it lies
    /// under high water, the water there is the sea's.
    pub(crate) fn in_a_slufter(&self, point: Point) -> bool {
        self.slufter_at(point).is_some()
    }

    /// What a slufter's floor is at `point` (`slufter.rs`), or `None` where there is no slufter: how much of
    /// it is the sea's bare sand, and how far it is in a drift of sea lavender, each from 0 to 1.
    pub(crate) fn slufter_floor(&self, point: Point) -> Option<(f64, f64)> {
        let zwin = self.slufter_at(point)?;
        Some((
            slufter::sand(self, point, zwin),
            slufter::sea_lavender(self, point),
        ))
    }

    /// Whether the region `region` (its place in the regions) is a salt marsh: a slufter, or a marsh on a salt
    /// shore, a shore of the sea (`tidal.rs`).
    pub(crate) fn is_a_salt_marsh(&self, region: usize) -> bool {
        self.is_a_slufter(region) || self.tidal.salt.get(region).copied().unwrap_or(false)
    }

    /// Whether `point` is on a salt marsh (`is_a_salt_marsh`).
    pub(crate) fn in_a_salt_marsh(&self, point: Point) -> bool {
        self.salt_marsh_floor(point).is_some()
    }

    /// What a salt marsh's floor is at `point`, or `None` off one: how much of it is the sea's bare sand (a
    /// slufter's, by its mouth; none on a marsh on a salt shore) and how far it is in a drift of sea lavender,
    /// each from 0 to 1.
    pub(crate) fn salt_marsh_floor(&self, point: Point) -> Option<(f64, f64)> {
        if let Some(floor) = self.slufter_floor(point) {
            return Some(floor);
        }
        let in_a_box = self.tidal.salt_boxes.iter().any(|(low, high)| {
            (low.x..=high.x).contains(&point.x) && (low.y..=high.y).contains(&point.y)
        });
        if !in_a_box {
            return None;
        }
        let region = self.locator.region(point)?;
        self.tidal
            .salt
            .get(region)
            .copied()
            .unwrap_or(false)
            .then(|| (0.0, slufter::sea_lavender(self, point)))
    }

    /// Whether the box from `low` to `high` reaches into the box round a salt marsh (`in_a_salt_marsh`).
    pub(crate) fn salt_marshes_reach(&self, low: Point, high: Point) -> bool {
        self.slufters_reach(low, high)
            || self.tidal.salt_boxes.iter().any(|(box_low, box_high)| {
                box_low.x <= high.x
                    && low.x <= box_high.x
                    && box_low.y <= high.y
                    && low.y <= box_high.y
            })
    }

    /// Whether the chain `chain` (its place in the chains) is a salt shore: a shore of the sea that land lies
    /// across (`tidal.rs`).
    pub(crate) fn is_a_salt_shore(&self, chain: usize) -> bool {
        self.chains.is_land_shore(chain) && self.chains.borders_sea(chain)
    }

    /// How much of the tide's fall reaches `point` on the water line `line`, from 0 to 1: up a stream or a
    /// marsh's creek from where it ends in tidal water (`tidal.rs`), none on a line that ends in none, and none
    /// up a ditch or a canal, which meets the tide through a sluice or a lock.
    pub(crate) fn line_tide_share(&self, line: &Line, point: Point) -> f64 {
        if tidal::takes_the_tide(line) {
            self.tidal.line_share(&line.points, point)
        } else {
            0.0
        }
    }

    /// How much of the water at `point` on the water line `line` is the sea's, from 0 to 1: up a stream or a
    /// marsh's creek from where it ends in the sea's water, as the tide (`line_tide_share`); it is salt as far as
    /// this is `SALT_FROM` or more.
    pub(crate) fn line_salt_share(&self, line: &Line, point: Point) -> f64 {
        if tidal::takes_the_tide(line) {
            self.tidal.line_salt(&line.points, point)
        } else {
            0.0
        }
    }

    /// How far `point` is from the nearest salt shore, in metres, or `cap` if none is nearer.
    pub(crate) fn distance_to_salt_shore(&self, point: Point, cap: f64) -> f64 {
        self.tidal.salt_shores.nearest(point, cap, |_| true)
    }

    /// How far `point` is from the nearest stretch of a salt shore sheltered from the open sea (`shelter.rs`), in
    /// metres, or `cap` if none is nearer: a ria's creek.
    #[cfg(test)]
    pub(crate) fn distance_to_sheltered_shore(&self, point: Point, cap: f64) -> f64 {
        self.tidal.sheltered_shores.nearest(point, cap, |_| true)
    }

    /// How far `point` is from the nearest stretch of a sheltered salt shore with a wood on its land side, in metres,
    /// or `cap` if none is nearer: where a wood comes down to the water (`scatter/trees.rs`). A wood behind a cliff,
    /// a beach or a marsh on a sheltered shore is not on it, and keeps back as from any water.
    pub(crate) fn distance_to_a_wood_s_sheltered_shore(&self, point: Point, cap: f64) -> f64 {
        self.tidal.wooded_shores.nearest(point, cap, |_| true)
    }

    /// How much of the ground at `point` is a strand of shale, shingle and weed, from 0 to 1: along a sheltered
    /// salt shore with a wood on it, the upper shore between the wood's first trunks and the bed the tide
    /// uncovers, `STRAND_UP` metres up from the high-water line and `STRAND_DOWN` down it, its edges soft over
    /// `STRAND_EDGE`. The trees stand at its top (`scatter/trees.rs`), and above it is the wood's floor.
    pub(crate) fn strand(&self, point: Point) -> f64 {
        // under a wall behind a beach, its shingle
        if let Some(walls) = self.walls.as_ref() {
            let shingle = walls.shingle(self.seed, point);
            if shingle > 0.0
                && self.ground(point).is_some_and(
                    |kind| matches!(rules(kind).role, Role::Ground(land) if land.foredune),
                )
            {
                return shingle;
            }
        }
        let reach = STRAND_UP.max(STRAND_DOWN) + STRAND_EDGE;
        let from = self.tidal.wooded_shores.nearest(point, reach, |_| true);
        if from >= reach {
            return 0.0;
        }
        // on the wood's ground and in the water: not on the rock of a cliff or the ground of another shore where the
        // wood's shore ends against it
        let ground = self.ground(point);
        let in_water = matches!(
            ground.map(|ground| rules(ground).role),
            Some(Role::OpenWater(_))
        );
        if !in_water && ground != Some(TileKind::Wood) {
            return 0.0;
        }
        let width = if in_water { STRAND_DOWN } else { STRAND_UP };
        1.0 - crate::point::smoothstep(width, width + STRAND_EDGE, from)
    }

    /// How much of the sea's bed at `point` is mud and not sand, from 0 to 1: mud where the waves do not work it,
    /// nearer a stretch of the sea's shore sheltered from the open sea (`shelter.rs`) than an exposed one, out to
    /// `MUD_REACH` from it and fading over its last half, as a ria's creeks dry to mud at low water and an open
    /// coast's bed is sand; between the two over `MUD_BLEND` metres either side of where they are as near. A river's
    /// bed is mud too, but that is the map app's, from the share of each water across a mouth it has already; this
    /// is asked only of the sea's bed.
    pub(crate) fn sea_mud(&self, point: Point) -> f64 {
        let sheltered = self
            .tidal
            .sheltered_shores
            .nearest(point, MUD_REACH, |_| true);
        if sheltered >= MUD_REACH {
            return 0.0;
        }
        let exposed = self
            .tidal
            .exposed_shores
            .nearest(point, sheltered + MUD_BLEND, |_| true);
        let smoothstep = crate::point::smoothstep;
        smoothstep(-MUD_BLEND, MUD_BLEND, exposed - sheltered)
            * (1.0 - smoothstep(0.5 * MUD_REACH, MUD_REACH, sheltered))
    }

    /// Whether the box from `low` to `high` may have a strand or shingle (`strand`).
    pub(crate) fn strand_reaches(&self, low: Point, high: Point) -> bool {
        self.sheltered_shores_reach(low, high)
            || self
                .walls
                .as_ref()
                .is_some_and(|walls| walls.reaches(low, high))
    }

    /// Whether the box from `low` to `high` comes within reach of a sheltered shore of the sea: where it may have a
    /// strand (`strand`) or a bed of mud (`sea_mud`).
    pub(crate) fn sheltered_shores_reach(&self, low: Point, high: Point) -> bool {
        let middle = (low + high) * 0.5;
        let half = (high - low).length() * 0.5;
        self.tidal
            .sheltered_shores
            .nearest(middle, half + MUD_REACH, |_| true)
            < half + MUD_REACH
    }

    /// The zwin that drains the slufter `point` is on, if it is on one.
    fn slufter_at(&self, point: Point) -> Option<&beach::Zwin> {
        let in_a_basin = self.beach.as_ref().is_some_and(|beach| {
            beach.zwins.iter().any(|zwin| {
                (zwin.basin.0.x..=zwin.basin.1.x).contains(&point.x)
                    && (zwin.basin.0.y..=zwin.basin.1.y).contains(&point.y)
            })
        });
        if !in_a_basin {
            return None;
        }
        slufter::draining(self, point, self.ground(point)?)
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
    /// the water running down it (`drainage.rs`) or down a sheltered creek's mud (`low_water.rs`), where the
    /// channel is the bed.
    pub(crate) fn fall_at_most(&self, point: Point, depth: f64) -> f64 {
        // a slufter's floor is left dry
        if self.in_a_slufter(point) {
            return TIDE_RANGE_METRES;
        }
        // a channel carved over the sea's sand keeps its water up to the stand
        let carved = self
            .chains
            .mouth
            .as_ref()
            .and_then(|mouth| mouth.carved.as_ref())
            .filter(|carved| carved.depth_at(point) >= depth - 0.02)
            .and_then(|carved| carved.stand_at(point));
        // and a sheltered creek's channel down its mud as deep as its cut holds it, also where its floor is held
        // up as it comes to the shore (`bed.rs`): the line's trickle runs on over it as a film
        let creek = self
            .low_water
            .as_ref()
            .filter(|carved| carved.depth_at(point) >= depth - 0.02)
            .and_then(|carved| {
                let stand = carved.stand_at(point)?;
                let water = (carved.depth_at(point) - stand).min(depth);
                Some(if water > 0.0 {
                    stand.min(depth - water)
                } else {
                    stand
                })
            });
        // and a beach's trough keeps its water up to the sill of its muis, and a mui its stream
        let beach = self.beach.as_ref().and_then(|beach| beach.stand_at(point));
        [carved, creek, beach]
            .into_iter()
            .flatten()
            .fold(TIDE_RANGE_METRES, f64::min)
    }

    /// Prints of all `fall_at_most` and `tide_share` answer from, for the whole map: the first of the
    /// beach, the carved channels and the sheltered creeks' channels, which say how far a sample of sea
    /// falls, the second of the mouth's borders, which say the tide's share at a sample of a lake, of where
    /// the water lines end in tidal water, which says it at a sample of a line, and of which stretches of
    /// the sea's shores are sheltered, which say the bed's mud at a sample of sea (`tidal.rs`, `sea_mud`).
    /// A surface with the same prints gives the same answers at every point.
    pub(crate) fn tide_prints(&self) -> (u64, u64) {
        let mouth = self.chains.mouth.as_ref();
        // each is a few milliseconds of a 70x70 map, so each on a core of its own
        let prints = in_parallel(&[0, 1, 2], |part| match part {
            0 => prints::text(&self.beach.as_ref().map(beach::Beach::print)),
            // a sheltered creek's channel added to it where there is one, so a map with none keeps its print
            1 => {
                let river = prints::text(
                    &mouth
                        .and_then(|mouth| mouth.carved.as_ref())
                        .map(drainage::Carved::print),
                );
                self.low_water
                    .as_ref()
                    .map_or(river, |carved| prints::text(&(river, carved.print())))
            }
            // the tide's share up a lake is read from the borders, and up a line from where it ends in tidal water;
            // the bed's mud up a lake from the borders, and in the sea from the sheltered and the exposed shores
            _ => prints::text(&(
                mouth.map(|mouth| &mouth.borders),
                &self.tidal.line_ends,
                self.tidal.sheltered_shores.segments(),
                self.tidal.exposed_shores.segments(),
            )),
        });
        (prints::text(&(prints[0], prints[1])), prints[2])
    }

    /// The tides the sea's current is solved at (`CurrentTides`), whether the map has a beach of sand or not.
    pub(crate) fn current_tides(&self) -> CurrentTides {
        self.current_tides
    }

    /// The days since a storm the map says (`TileMap::days_since_storm`).
    pub(crate) fn days_since_storm(&self) -> Option<u32> {
        self.days_since_storm
    }

    /// The current the waves drive along the sandy beaches, on the bed of `samples` (`circulation.rs`);
    /// `earlier` is the current of the map before an edit, taken when it is this map's too.
    pub(crate) fn circulation(
        &self,
        samples: &Samples,
        earlier: Option<&Arc<Circulation>>,
    ) -> Option<Arc<Circulation>> {
        Circulation::solve(self.beach.as_ref()?, samples, earlier)
    }

    /// What stands on the map drawn from a model of its own, on the ground of `samples`: the beach posts
    /// along the sandy beaches (`beach.rs`), those above high water (a post that would stand in the water
    /// of a narrow beach is left out), and the lighthouse.
    pub(crate) fn landmarks(&self, samples: &relief::Samples) -> Vec<Landmark> {
        let Some(beach) = self.beach.as_ref() else {
            return self.fallen_blocks(samples);
        };
        let mut landmarks: Vec<Landmark> = beach
            .posts
            .iter()
            .filter(|post| {
                samples
                    .height_at(post.at)
                    .is_some_and(|height| height > 0.2)
            })
            // square to the shore, as a post is set, so its faces look up and down the beach and out to sea
            .map(|post| {
                Landmark::turned(
                    LandmarkKind::BeachPost,
                    post.at.x,
                    post.at.y,
                    post.landward.y.atan2(post.landward.x),
                )
            })
            .collect();
        // back from the edge of a wall behind a beach, or its grass would hang over it
        let clear = |at: Point| !self.is_at_a_back_wall(at, LIGHTHOUSE_BACK);
        landmarks.extend(lighthouse(&beach.posts, samples, &clear));
        let stretches = [
            (beach::Built::OfPoles, LandmarkKind::GroynePoles),
            (beach::Built::OfStone, LandmarkKind::GroyneStones),
        ]
        .into_iter()
        .flat_map(|(built, kind)| {
            beach
                .stretches(built)
                .into_iter()
                .map(move |stretch| (kind, stretch))
        });
        landmarks.extend(stretches.filter_map(|(kind, (at, turn))| {
            // the bed under its two ends, so its poles or boulders go down with it and not in steps of a stretch
            let half = Point::new(turn.cos(), turn.sin()) * (GROYNE_SECTION_METRES / 2.0);
            let (back, front) = (samples.height_at(at - half)?, samples.height_at(at + half)?);
            let bed = Bed {
                level: (back + front) / 2.0,
                rise: (front - back) / GROYNE_SECTION_METRES,
            };
            Some(Landmark::on_the_bed(kind, (at.x, at.y), turn, bed))
        }));
        landmarks.extend(self.fallen_blocks(samples));
        landmarks.extend(self.fallen_off_walls(samples));
        landmarks.extend(self.in_the_water.iter().copied());
        landmarks
    }

    /// What has come off the walls behind the sand beaches and lies on the sand under them (`wall_rocks.rs`), where
    /// there is sand for it: not out in the water, and not up against the next buttress.
    fn fallen_off_walls(&self, samples: &relief::Samples) -> Vec<Landmark> {
        let Some(walls) = self.walls.as_ref() else {
            return Vec::new();
        };
        let on_sand = |point: Point| {
            self.ground(point)
                .is_some_and(|kind| matches!(rules(kind).role, Role::Ground(land) if land.foredune))
        };
        walls
            .runs()
            .iter()
            .flat_map(|run| wall_rocks::under(self.seed, run))
            .filter(|fallen| {
                let along = Point::new(-fallen.out.y, fallen.out.x);
                [(0.0, 0.0), (0.0, 3.5), (0.0, -3.5), (2.5, 0.0)]
                    .iter()
                    .all(|&(out, side)| on_sand(fallen.at + fallen.out * out + along * side))
            })
            .filter_map(|fallen| {
                // the sand under its middle and on out, clear of the face, which would tilt it
                let (middle, far) = (
                    samples.height_at(fallen.at)?,
                    samples.height_at(fallen.at + fallen.out * 3.0)?,
                );
                let bed = Bed {
                    level: middle,
                    rise: (far - middle) / 3.0,
                };
                Some(Landmark::on_the_bed(
                    fallen.kind,
                    (fallen.at.x, fallen.at.y),
                    fallen.out.y.atan2(fallen.out.x),
                    bed,
                ))
            })
            .collect()
    }

    /// The heaps of fallen blocks at the foot of the cliffs of a ground that has them (`blocks.rs`), each on the
    /// bed under its middle and out to the end of its model, so it follows the foot's and the sea's bed's slope;
    /// none on a map with no such ground.
    fn fallen_blocks(&self, samples: &relief::Samples) -> Vec<Landmark> {
        let ground = |point: Point| samples.height_at(point);
        let Some(feet) = self.feet.as_ref() else {
            return Vec::new();
        };
        feet.block_shores()
            .iter()
            .flat_map(|shore| shore.heaps(self.seed, &ground))
            .filter_map(|heap| {
                // the bed from the middle out to the model's far end, so the cliff's side of the heap, which the
                // face stands over, does not tilt it
                let out = Point::new(heap.turn.cos(), heap.turn.sin());
                let (middle, far) = (
                    samples.height_at(heap.at)?,
                    samples.height_at(heap.at + out * blocks::HEAP_LENGTH)?,
                );
                let bed = Bed {
                    level: middle,
                    rise: (far - middle) / blocks::HEAP_LENGTH,
                };
                Some(Landmark::on_the_bed(
                    LandmarkKind::ChalkBlocks,
                    (heap.at.x, heap.at.y),
                    heap.turn,
                    bed,
                ))
            })
            .collect()
    }

    /// How much of the ground at `point` is the stones of a groyne along a sandy beach, 0 to 1 (`beach.rs`).
    pub(crate) fn groyne_stones(&self, point: Point) -> f64 {
        self.beach
            .as_ref()
            .map_or(0.0, |beach| beach.groyne_stones(point))
    }

    /// Whether the stones of a groyne come within the box from `low` (west and south) to `high`.
    pub(crate) fn groynes_reach(&self, low: Point, high: Point) -> bool {
        self.beach
            .as_ref()
            .is_some_and(|beach| beach.groynes_reach(low, high))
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

    /// Where the beach's groynes leave the high-water line (`beach.rs`).
    #[cfg(test)]
    pub(crate) fn beach_groynes(&self) -> Vec<Point> {
        self.beach.as_ref().map_or(Vec::new(), |beach| {
            beach.groynes.iter().map(|groyne| groyne.root).collect()
        })
    }

    /// Every segment of a sea's shore of a kind with a cliff and the width of the foot at its two ends
    /// (`foot.rs`), none on a map whose cliffs have no foot.
    #[cfg(test)]
    pub(crate) fn cliff_feet(&self) -> Vec<(Point, Point, [f64; 2])> {
        let mut feet = Vec::new();
        if let Some(found) = &self.feet {
            found.each(|segment, widths, _| feet.push((segment.start, segment.end, widths)));
        }
        feet
    }

    /// The foot of the cliff `cliff` at `point`, `distance` from the nearest shore of a cliff, as the shore's plan
    /// makes it there (`foot.rs`): how far from that shore the face begins.
    #[cfg(test)]
    pub(crate) fn cliff_foot_at(
        &self,
        point: Point,
        cliff: crate::kinds::Cliff,
        distance: f64,
    ) -> f64 {
        cliff::with_the_foot_here(self, point, cliff, distance).foot
    }

    /// How much each chain is the shore of a pocket beach (`pocket.rs`), `None` on a map with none.
    #[cfg(test)]
    pub(crate) fn pocket_shares(&self) -> Option<&[f64]> {
        self.chains.pocket.as_deref()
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
        }) || self.in_a_low_water_channel(point)
    }

    /// The stretches of the sheltered creeks' channels down their mud (`low_water.rs`), channel by channel, each from
    /// its head down: where each runs from and to, how deep its floor is below high water at either end, half its
    /// floor's width and how deep its water stands on its floor at low tide.
    #[cfg(test)]
    pub(crate) fn low_water_stretches(&self) -> Vec<(Point, Point, [f64; 2], f64, f64)> {
        self.low_water
            .iter()
            .flat_map(|carved| &carved.stretches)
            .map(|stretch| {
                (
                    stretch.from,
                    stretch.to,
                    stretch.floor,
                    stretch.half,
                    stretch.deep,
                )
            })
            .collect()
    }

    /// Whether a sheltered creek's channel down its mud shapes the bed at `point` (`low_water.rs`).
    #[cfg(test)]
    pub(crate) fn in_a_low_water_channel(&self, point: Point) -> bool {
        self.low_water
            .as_ref()
            .is_some_and(|carved| carved.depth_at(point) > 0.0)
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
        let bare = self.with_rocks(point, ground, bare);
        let raised = sections::embankment(self, point, ground, bare);
        let pooled = sections::ponds(self, point, raised);
        let in_open_water = matches!(rules(ground).role, Role::OpenWater(_));
        let channelled = sections::water_lines(self, point, pooled, in_open_water);
        Some(sections::raised_lines(self, point, channelled))
    }

    /// The kind of rock that lies bare at `point` at a hard-rock cliff's foot (`reefs.rs`): a rib or an islet
    /// that stands over the sea's bed, a cove's shoulder, a boulder on the sand. `None` elsewhere.
    pub(crate) fn foot_rock(&self, point: Point) -> Option<TileKind> {
        if self.reefs.is_empty() {
            return None;
        }
        let ground = self.ground(point)?;
        let kind = match rules(ground).role {
            Role::OpenWater(bed) if bed.sea => {
                let bed = bed::height(self, point, ground, bed);
                (self.with_rocks(point, ground, bed) > bed + ROCK_FROM).then(|| self.reefs[0].0)
            }
            Role::Ground(land) if land.foredune => {
                (self.with_rocks(point, ground, 0.0) > BOULDER_FROM).then(|| self.reefs[0].0)
            }
            Role::Ground(_) => self
                .reefs
                .iter()
                .find(|(kind, figures)| {
                    *kind == ground && self.is_a_shoulder(point, ground, figures)
                })
                .map(|(kind, _)| *kind),
            Role::OpenWater(_) | Role::Pool(_) | Role::Line(_) => None,
        };
        kind
    }

    /// Whether `point`, on the hard rock `ground`, is a cove's shoulder, bare rock that holds the sand: near the
    /// sea and near the sand beside it, its edge ragged.
    fn is_a_shoulder(&self, point: Point, ground: TileKind, figures: &Reefs) -> bool {
        let reach = figures.shoulder * reefs::ragged(self.seed, point);
        let sand_beside = |chain: usize| {
            self.chains.separates(chain, ground)
                && self.chains.separates_any(
                    chain,
                    |kind| matches!(rules(kind).role, Role::Ground(land) if land.foredune),
                )
        };
        self.chains.index.nearest(point, reach, sand_beside) < reach
            && self.chains.index.nearest(point, figures.shoulder, |chain| {
                self.chains.borders_sea(chain)
            }) < figures.shoulder
    }

    /// Whether the map has a wall behind a beach anywhere.
    #[cfg(test)]
    pub(crate) fn has_back_walls(&self) -> bool {
        self.walls.is_some()
    }

    /// Whether a wall behind a beach is within `reach` of `point`: the rock there has no foot in the sea.
    fn is_at_a_back_wall(&self, point: Point, reach: f64) -> bool {
        self.walls
            .as_ref()
            .is_some_and(|walls| walls.nearest(point, reach).is_some())
    }

    /// How far the shore near `point`, `out` metres from it, runs across the beds' strike: 1 where the
    /// ribs run straight out of it, 0 where it runs along them. The mean over the shore's parts that are
    /// about as near, so that it has no step where the nearest changes.
    fn across_the_beds(
        &self,
        point: Point,
        out: f64,
        figures: &Reefs,
        keep: impl Fn(usize) -> bool,
    ) -> f64 {
        const NEARLY: f64 = 10.0;
        let (sine, cosine) = figures.strike.sin_cos();
        let (mut sum, mut weights) = (0.0, 0.0);
        self.chains.index.within(point, out + NEARLY, |segment| {
            if !keep(segment.owner) {
                return;
            }
            let from = segment.distance(point);
            let weight = smoothstep(out + NEARLY, out, from);
            if weight <= 0.0 || from <= 0.0 {
                return;
            }
            let away = point - land::nearest_on(segment.start, segment.end, point);
            sum += weight * ((away.x * cosine + away.y * sine) / from).abs();
            weights += weight;
        });
        if weights > 0.0 {
            sum / weights
        } else {
            1.0
        }
    }

    /// The surface with no rock at any cliff's foot, for the tests of the cliff's own profile.
    #[cfg(test)]
    pub(crate) fn clear_reefs(&mut self) {
        self.reefs.clear();
    }

    /// `height`, the ground's or the bed's at `point`, with the rock at the foot of a hard-rock cliff
    /// (`reefs.rs`): ribs and islets over the sea's bed and boulders on the sand
    /// beside the rock.
    fn with_rocks(&self, point: Point, ground: TileKind, height: f64) -> f64 {
        let mut with = height;
        for (kind, figures) in &self.reefs {
            let off_the_rock = |chain: usize| {
                self.chains.borders_sea(chain) && self.chains.separates(chain, *kind)
            };
            if matches!(rules(ground).role, Role::OpenWater(bed) if bed.sea) {
                let reach = figures.reach.1.max(figures.islet_out.1);
                let out = self.chains.index.nearest(point, reach, off_the_rock);
                if out >= reach {
                    continue;
                }
                // nearer a shore of other land, the sand of a cove, the rock is not: it goes down toward it
                let other = self
                    .chains
                    .index
                    .nearest(point, out, |chain| self.chains.is_land_shore(chain));
                let fade = smoothstep(2.0, 12.0, out - other);
                let across = self.across_the_beds(point, out, figures, off_the_rock);
                let rock = reefs::rock_off_the_shore(figures, self.seed, point, out, across);
                with = with.max(rock - fade * (rock - height).max(0.0));
            } else if matches!(rules(ground).role, Role::Ground(land) if land.foredune)
                && !self.is_at_a_back_wall(point, figures.boulder_reach)
            {
                // the sand against the rock: the shoulders of a cove
                let from_rock = self
                    .chains
                    .index
                    .nearest(point, figures.boulder_reach, |chain| {
                        self.chains.separates(chain, *kind) && self.chains.separates(chain, ground)
                    });
                with += reefs::boulder(figures, self.seed, point, from_rock);
            }
        }
        with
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

/// Where each marsh's creeks come out in the sea through a gap no wider than `ZWIN_MOUTH`, with the tide's
/// prism of the marsh each drains: the marsh's area flooded `ZWIN_FLOODED` deep, shared by the creeks it has
/// out to the sea. `ground` says what ground a point is on.
/// How far over what lies under it rock must stand to lie bare there, in metres.
const ROCK_FROM: f64 = 0.1;
/// How high a boulder stands over the sand where it lies bare and not under it, in metres.
const BOULDER_FROM: f64 = 0.35;

/// The kinds with rock at their foot that the sea's shores of `chains` border, each once.
fn reef_shores(chains: &[Chain]) -> Vec<(TileKind, &'static Reefs)> {
    let sea = |kind: TileKind| matches!(rules(kind).role, Role::OpenWater(bed) if bed.sea);
    let mut found: Vec<(TileKind, &'static Reefs)> = Vec::new();
    for chain in chains {
        let (first, second) = chain.grounds;
        let land = match (sea(first), sea(second)) {
            (true, false) => second,
            (false, true) => first,
            _ => continue,
        };
        let Role::Ground(ground) = rules(land).role else {
            continue;
        };
        if let Some(figures) = ground.cliff.and_then(|cliff| cliff.reefs) {
            if found.iter().all(|(kind, _)| *kind != land) {
                found.push((land, figures));
            }
        }
    }
    found
}

fn outlets(
    regions: &[Region],
    lines: &[Line],
    ground: &dyn Fn(Point) -> Option<TileKind>,
) -> Vec<beach::Outlet> {
    let is_sea = |point: Point| {
        ground(point)
            .is_some_and(|kind| matches!(rules(kind).role, Role::OpenWater(bed) if bed.sea))
    };
    // each creek's end where it comes out in the sea, and the point before it
    let ends: Vec<(TileKind, Point, Point)> = lines
        .iter()
        .filter(|line| line.origin == Origin::Creek && !line.closed)
        .filter_map(|line| {
            let points = &line.points;
            let (at, before) = match line.flow? {
                Flow::Forward => (*points.last()?, points[points.len().checked_sub(2)?]),
                Flow::Backward => (*points.first()?, *points.get(1)?),
            };
            // it ends at the door it leaves its marsh by, so the sea is a few metres on
            let heading = at - before;
            let ahead = at + heading * (8.0 / heading.length().max(1e-9));
            is_sea(ahead).then_some((line.kind, at, before))
        })
        .collect();
    // the marsh each comes out of: the region of its kind whose rim it ends nearest, and how many of them
    // come out of each
    let rim_distance = |region: &Region, point: Point| {
        region
            .rings
            .iter()
            .flat_map(|ring| {
                ring.iter()
                    .zip(ring.iter().cycle().skip(1))
                    .map(move |(start, end)| point.distance_to_segment(*start, *end))
            })
            .fold(f64::INFINITY, f64::min)
    };
    let drained: Vec<Option<usize>> = ends
        .iter()
        .map(|(kind, at, _)| {
            regions
                .iter()
                .enumerate()
                .filter(|(_, region)| region.ground == *kind)
                .map(|(index, region)| (rim_distance(region, *at), index))
                .filter(|(distance, _)| *distance < 10.0)
                .min_by(|one, other| one.0.total_cmp(&other.0))
                .map(|(_, index)| index)
        })
        .collect();
    let is_open_water = |point: Point| {
        ground(point).is_some_and(|kind| matches!(rules(kind).role, Role::OpenWater(_)))
    };
    // how long each marsh's shore on open water is, the sea's or a river's: its rings' stretches that have it
    // on their outer side, the right of a ring that runs counter-clockwise round its region
    let on_open_water = |region: &Region| -> f64 {
        region
            .rings
            .iter()
            .flat_map(|ring| ring.iter().zip(ring.iter().cycle().skip(1)))
            .filter(|(start, end)| {
                let (start, end) = (**start, **end);
                let length = start.distance(end);
                length > 0.0 && {
                    let outward = Point::new(end.y - start.y, start.x - end.x) * (1.0 / length);
                    is_open_water((start + end) * 0.5 + outward)
                }
            })
            .map(|(start, end)| start.distance(*end))
            .sum()
    };
    ends.iter()
        .zip(&drained)
        .filter_map(|((marsh, at, before), region)| {
            let region = (*region)?;
            // a zwin comes out through a gap: a marsh open to the sea or a river's mouth along a long shore is a
            // salt marsh its creeks run out of over its own flats
            if on_open_water(&regions[region]) > beach::ZWIN_MOUTH {
                return None;
            }
            let sharing = drained
                .iter()
                .filter(|other| **other == Some(region))
                .count();
            let area: f64 = regions[region]
                .rings
                .iter()
                .map(|ring| signed_area(ring))
                .sum();
            let corners = regions[region].rings.iter().flatten();
            let basin = corners.fold(
                (
                    Point::new(f64::INFINITY, f64::INFINITY),
                    Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
                ),
                |(low, high), corner| {
                    (
                        Point::new(low.x.min(corner.x), low.y.min(corner.y)),
                        Point::new(high.x.max(corner.x), high.y.max(corner.y)),
                    )
                },
            );
            Some(beach::Outlet {
                marsh: *marsh,
                region,
                basin,
                at: *at,
                before: *before,
                prism: area.abs() * beach::ZWIN_FLOODED / sharing as f64,
                channels: Arc::new(slufter::channels(lines, *marsh, *at, basin)),
            })
        })
        .collect()
}

/// The area a ring encloses, by the shoelace formula: positive counter-clockwise, negative clockwise.
fn signed_area(ring: &[Point]) -> f64 {
    ring.iter()
        .zip(ring.iter().cycle().skip(1))
        .map(|(one, next)| one.x * next.y - next.x * one.y)
        .sum::<f64>()
        / 2.0
}

/// The largest half width of `sections`, 0 for none.
fn widest_half<Section>(sections: &[(f64, Section)]) -> f64 {
    sections.iter().map(|(half, _)| *half).fold(0.0, f64::max)
}

/// How far behind the beach posts the lighthouse is looked for, in metres, and how far apart the places
/// looked at are. The Eierland lighthouse stands on a dune of 20 m behind the North Sea's beach at the
/// north of Texel (Wikipedia, "Eierland Lighthouse"); the distances by eye: the dunes behind a beach, not
/// the land beyond them.
const LIGHTHOUSE_BEHIND: (f64, f64) = (40.0, 500.0);
const LIGHTHOUSE_STEP: f64 = 5.0;

/// How far the lighthouse stands at least from a wall behind a beach, in metres: by eye.
const LIGHTHOUSE_BACK: f64 = 30.0;

/// The ground the lighthouse needs under it at least, in metres over high water: a dune, not the beach.
/// By eye.
const LIGHTHOUSE_LEAST: f64 = 4.0;

/// Where the lighthouse stands, if a map has one: on the highest ground behind its sandy beaches, looked
/// for square to the shore behind every beach post (`LIGHTHOUSE_BEHIND`), if that is a dune
/// (`LIGHTHOUSE_LEAST`). The first of equal heights, so the same map has it in the same place. It is turned
/// with its door to the land, the way from the post it was found behind (Pascal's model has its door to the
/// south, its foot's porch and steps; a quarter turn more than the landward way's angle).
fn lighthouse(
    posts: &[beach::Post],
    samples: &relief::Samples,
    clear: &dyn Fn(Point) -> bool,
) -> Option<Landmark> {
    let steps = ((LIGHTHOUSE_BEHIND.1 - LIGHTHOUSE_BEHIND.0) / LIGHTHOUSE_STEP) as usize;
    let mut best: Option<(f64, Point, Point)> = None;
    for post in posts {
        for step in 0..=steps {
            let behind = LIGHTHOUSE_BEHIND.0 + step as f64 * LIGHTHOUSE_STEP;
            let at = post.at + post.landward * behind;
            if let Some(height) = samples.height_at(at).filter(|_| clear(at)) {
                if best.is_none_or(|(highest, _, _)| height > highest) {
                    best = Some((height, at, post.landward));
                }
            }
        }
    }
    best.filter(|(height, _, _)| *height >= LIGHTHOUSE_LEAST)
        .map(|(_, at, landward)| {
            Landmark::turned(
                LandmarkKind::Lighthouse,
                at.x,
                at.y,
                landward.y.atan2(landward.x) + std::f64::consts::FRAC_PI_2,
            )
        })
}

/// How far out from a beach post the offshore lighthouse is looked for, square to the shore, in metres,
/// and how far apart the places looked at are.
const OFFSHORE_OUT: (f64, f64) = (60.0, 1500.0);
const OFFSHORE_STEP: f64 = 10.0;

/// How far the offshore lighthouse stands at least from any shore and from the map's rim, in metres: out
/// where the sea's bed is nearly as deep as the map's sea gets (175 m, `kinds/sea.rs`), not in the surf,
/// and with sea round it on the map, not the blank paper past the rim (by eye; a start map's sea is 165
/// to 187 m across).
const OFFSHORE_LEAST: f64 = 80.0;

/// Where the offshore lighthouse stands, if a map has one: out at sea off its sandy beaches, looked for
/// square to the shore in front of every beach post (`OFFSHORE_OUT`), in the middle of the open water:
/// at the place whose nearer side, a shore or the map's rim, is farthest (the sea runs on past the rim,
/// so the place farthest from a shore alone is on it), if that is `OFFSHORE_LEAST` away. The Roter Sand
/// stands on a sandbank in open water off the Weser's mouth (Pascal: "this can only be placed offshore").
/// The first of equal distances, so the same map has it in the same place. With it, the way out to sea from that
/// post's beach (a unit length).
fn offshore_site(surface: &Surface, bounds: (Point, Point)) -> Option<(Point, Point)> {
    let beach = surface.beach.as_ref()?;
    let Role::OpenWater(bed) = rules(TileKind::Sea).role else {
        return None;
    };
    let cap = bed.reach() * 4.0;
    let (low, high) = bounds;
    let on_the_map = |point: Point| {
        (low.x..=high.x).contains(&point.x)
            && (low.y..=high.y).contains(&point.y)
            && surface.ground(point).is_some()
    };
    // how far the map's rim is, looked for along eight ways out in steps of the search's
    let from_rim = |point: Point| {
        (0..8)
            .map(|around| {
                let angle = f64::from(around) * std::f64::consts::FRAC_PI_4;
                let way = Point::new(angle.cos(), angle.sin());
                (1..)
                    .map(|step| f64::from(step) * OFFSHORE_STEP)
                    .take_while(|out| *out <= cap)
                    .find(|out| !on_the_map(point + way * *out))
                    .unwrap_or(cap)
            })
            .fold(cap, f64::min)
    };
    let steps = ((OFFSHORE_OUT.1 - OFFSHORE_OUT.0) / OFFSHORE_STEP) as usize;
    let mut best: Option<(f64, Point, Point)> = None;
    for post in &beach.posts {
        for step in 0..=steps {
            let at = post.at - post.landward * (OFFSHORE_OUT.0 + step as f64 * OFFSHORE_STEP);
            if surface.ground(at) != Some(TileKind::Sea) {
                continue;
            }
            let open = surface
                .distance_to_shore_of(at, TileKind::Sea, cap)
                .min(from_rim(at));
            if best.is_none_or(|(widest, ..)| open > widest) {
                best = Some((open, at, post.landward * -1.0));
            }
        }
    }
    best.filter(|(open, ..)| *open >= OFFSHORE_LEAST)
        .map(|(_, at, out)| (at, out))
}

impl Surface {
    /// The sea's bed at `point`, `depth` metres under high water, with the mounds of the landmarks that
    /// stand in the water on it (`LandmarkKind::mound`).
    fn with_the_mounds(&self, point: Point, depth: f64) -> f64 {
        self.in_the_water
            .iter()
            .filter_map(|landmark| {
                let mound = landmark.kind().mound()?;
                let at = Point::new(landmark.east(), landmark.north());
                Some(-mound.height(point.distance(at)))
            })
            .fold(depth, f64::min)
    }
}

#[cfg(test)]
mod tests {
    use super::land::ZWIN_DUNE_SLOPE;
    use super::*;

    /// A straight beach facing west with a wide sea, and the landmarks that stand in its water.
    fn wide_sea() -> crate::layout::Layout {
        let row: Vec<&str> = (0..24)
            .map(|column| if column < 14 { "se" } else { "sa" })
            .collect();
        let map =
            crate::TileMap::parse(&vec![row.join(" "); 30].join("\n")).expect("a map that reads");
        crate::layout::Layout::new(&map, 1)
    }

    /// What is painted in a gap through the dunes of `coast`.
    #[derive(Clone, Copy, Debug)]
    enum Gap {
        /// None: the dunes are closed.
        Closed,
        /// The marsh, from behind them to the sea.
        Marsh,
        /// The sea in its seaward half and the marsh in the rest.
        SeaThenMarsh,
    }

    /// A coast of sea, dunes four hexes deep and a marsh behind them, with a gap through the dunes two rows
    /// wide painted as `gap` says.
    fn coast(gap: Gap) -> crate::TileMap {
        let rows: Vec<String> = (0..24)
            .map(|row| {
                let cells: Vec<&str> = (0..20)
                    .map(|column| match column {
                        0..4 => "se",
                        4..8 if (11..=12).contains(&row) => match gap {
                            Gap::Closed => "sa",
                            Gap::SeaThenMarsh if column < 6 => "se",
                            Gap::Marsh | Gap::SeaThenMarsh => "ma",
                        },
                        4..8 => "sa",
                        8..17 => "ma",
                        _ => "pa",
                    })
                    .collect();
                format!("{}{}", if row % 2 == 1 { " " } else { "" }, cells.join(" "))
            })
            .collect();
        crate::TileMap::parse(&rows.join("\n")).expect("a map that reads")
    }

    #[test]
    fn a_marsh_painted_through_the_dunes_to_the_sea_drains_through_a_zwin_that_keeps_water_at_low_tide_out_past_low_water(
    ) {
        for gap in [Gap::Marsh, Gap::SeaThenMarsh] {
            let layout = crate::layout::Layout::new(&coast(gap), 1);
            let surface = &layout.surface;
            let samples = &layout.relief().samples;
            let beach = surface.beach.as_ref().expect("a beach");
            assert_eq!(beach.zwins.len(), 1, "{gap:?}");
            let zwin = &beach.zwins[0];
            // the gap is rows 11 and 12, so it comes out about 290 m south
            assert!((-310.0..-270.0).contains(&zwin.at.y), "{:?}", zwin.at);
            // from where it comes out, every step of its course is in the sea and keeps water when the tide
            // is out: its bed lies deeper than the water there falls
            for point in &zwin.course[2..] {
                let depth = -samples.height_at(*point).expect("on the map");
                let fall = surface.fall_at_most(*point, depth);
                assert!(depth > fall + 0.05, "{gap:?} {point:?} {depth} {fall}");
            }
            // and it ends past the low-water line, where the sea keeps its water itself
            let end = *zwin.course.last().expect("a course");
            let depth = -samples.height_at(end).expect("on the map");
            assert!(depth > TIDE_RANGE_METRES, "{depth}");
        }
    }

    #[test]
    fn a_zwin_s_channel_winds_over_the_beach_and_flares_out_to_low_water() {
        let layout = crate::layout::Layout::new(&coast(Gap::Marsh), 1);
        let surface = &layout.surface;
        let samples = &layout.relief().samples;
        let zwin = &surface.beach.as_ref().expect("a beach").zwins[0];
        let course = &zwin.course;
        // how wide its water is at low tide across its course at a point of it, in metres
        let wide_at = |place: usize| {
            let way = course[place + 1] - course[place - 1];
            let aside = Point::new(-way.y, way.x) * (1.0 / way.length());
            (-60..=60)
                .filter(|step| {
                    let point = course[place] + aside * f64::from(*step) * 0.5;
                    samples
                        .height_at(point)
                        .is_some_and(|height| -height > surface.fall_at_most(point, -height) + 0.02)
                })
                .count() as f64
                * 0.5
        };
        let near = wide_at(3);
        let far = wide_at(course.len() * 3 / 4);
        assert!(far > 2.0 * near, "{near} m where it comes out, {far} m out");
        // it winds: some of it lies more than its floor's width off the straight way from where it comes out to
        // its end
        let (from, to) = (course[1], *course.last().expect("a course"));
        let off = course
            .iter()
            .map(|point| point.distance_to_segment(from, to))
            .fold(0.0, f64::max);
        assert!(off > 2.0 * zwin.half, "{off} off, {} wide", 2.0 * zwin.half);
    }

    #[test]
    fn the_marsh_behind_a_zwin_is_a_slufter_the_sea_comes_into_and_leaves_still_sand_by_its_mouth_and_salt_meadow_with_no_reed(
    ) {
        let layout = crate::layout::Layout::new(&coast(Gap::SeaThenMarsh), 1);
        let pieces = layout.pieces();
        let (mut flooded, mut dry, mut sand, mut sea_lavender) = (0, 0, 0, 0);
        for (piece, _) in pieces.fingerprints() {
            let (Some(water), Some(grounds)) = (pieces.water(piece), pieces.grounds(piece)) else {
                continue;
            };
            for row in 0..crate::Heights::ACROSS {
                for column in 0..crate::Heights::ACROSS {
                    match water.kind(column, row) {
                        // the sea's water over its floor: all of it goes with the tide, and it lies still
                        Some(crate::WaterKind::Slufter) => {
                            assert!(grounds.in_a_salt_marsh(column, row));
                            assert_eq!(water.tide(column, row), 1.0);
                            assert_eq!(water.fall_at_most(column, row), TIDE_RANGE_METRES as f32);
                            assert_eq!(water.flow(column, row), (0.0, 0.0));
                            flooded += 1;
                        }
                        None if grounds.in_a_salt_marsh(column, row) => {
                            dry += 1;
                            let floor = grounds.salt_marsh(column, row).expect("a slufter's floor");
                            sand += usize::from(floor.sand() > 0.99);
                            sea_lavender +=
                                usize::from(floor.sand() == 0.0 && floor.sea_lavender() > 0.99);
                        }
                        _ => {}
                    }
                }
            }
        }
        // its floor lies about high water: the tide comes in over its lowest, by the mouth and in its hollows, and
        // most of it stays dry
        assert!(
            flooded * 50 > dry && flooded < dry,
            "{flooded} flooded, {dry} dry"
        );
        // by its mouth it is the sea's sand, and beyond it salt meadow with drifts of sea lavender
        assert!(
            sand > 1_000 && sea_lavender > 1_000,
            "{sand} sand, {sea_lavender} in sea lavender"
        );
        // the sand is washed in along its main channel, past the plain round the mouth: a tongue of it
        let zwin = &layout.surface.beach.as_ref().expect("a beach").zwins[0];
        let (low, high) = zwin.basin;
        let mut tongue = 0;
        for x in (low.x as i64..high.x as i64).step_by(5) {
            for y in (low.y as i64..high.y as i64).step_by(5) {
                let point = Point::new(x as f64, y as f64);
                let far = point.distance(zwin.at) > 200.0;
                let sand = layout
                    .surface
                    .slufter_floor(point)
                    .map_or(0.0, |(sand, _)| sand);
                tongue += usize::from(far && sand > 0.99);
            }
        }
        assert!(tongue > 50, "{tongue}");
        // reed does not grow on its salt sand: there is none, where the same marsh behind closed dunes has
        // reed along its creeks
        assert!(layout
            .reeds
            .iter()
            .all(|reed| !layout.surface.in_a_slufter(*reed)));
        assert!(layout.reeds.is_empty(), "{}", layout.reeds.len());
        let closed = crate::layout::Layout::new(&coast(Gap::Closed), 1);
        assert!(closed.reeds.len() > 100, "{}", closed.reeds.len());
    }

    #[test]
    fn a_marsh_open_to_the_water_along_a_long_shore_is_no_slufter() {
        // the start map's marsh lies along the river's mouth by the sea, and its creeks come out on it
        let layout = &crate::fixtures::started_layouts()
            .iter()
            .find(|started| (started.columns, started.rows, started.seed) == (30, 26, 1))
            .expect("the start map of 30 by 26 at seed 1")
            .layout;
        let marsh_by_the_sea = layout
            .regions
            .iter()
            .any(|region| region.ground == TileKind::Marsh);
        assert!(marsh_by_the_sea);
        assert!(layout
            .surface
            .beach
            .as_ref()
            .expect("a beach")
            .zwins
            .is_empty());
    }

    #[test]
    fn the_dunes_by_a_zwin_rise_from_its_marsh_no_steeper_than_a_dunes_grown_over_slope() {
        let layout = crate::layout::Layout::new(&coast(Gap::Marsh), 1);
        let surface = &layout.surface;
        let samples = &layout.relief().samples;
        let zwin = &surface.beach.as_ref().expect("a beach").zwins[0];
        let level = |kind: TileKind| match rules(kind).role {
            Role::Ground(land) => land.level,
            _ => unreachable!("a land"),
        };
        let edge = (level(TileKind::Sand) + level(TileKind::Marsh)) / 2.0;
        let grid = |step: f64, reach: f64| {
            let count = (2.0 * reach / step) as i32;
            (0..=count).flat_map(move |east| {
                (0..=count).map(move |north| {
                    zwin.at
                        + Point::new(
                            f64::from(east) * step - reach,
                            f64::from(north) * step - reach,
                        )
                })
            })
        };
        let marsh: Vec<Point> = grid(2.0, 160.0)
            .filter(|point| surface.ground(*point) == Some(TileKind::Marsh))
            .collect();
        let mut steepest: f64 = 0.0;
        for point in grid(5.0, 100.0)
            .filter(|point| point.distance(zwin.at) < 100.0)
            .filter(|point| surface.ground(*point) == Some(TileKind::Sand))
        {
            let from_marsh = marsh
                .iter()
                .map(|other| other.distance(point))
                .fold(f64::INFINITY, f64::min);
            let height = samples.height_at(point).expect("on the map");
            // a sample of the marsh's border is up to 1.4 m off it, hence the allowance
            steepest = steepest.max((height - edge) / (from_marsh + 1.5));
        }
        assert!(steepest <= ZWIN_DUNE_SLOPE + 0.02, "{steepest}");
    }

    #[test]
    fn a_slufter_meets_the_land_round_it_with_no_step_all_along_its_edge_raised_dunes_too() {
        // the dunes beside a slufter raised, whose hills reach over their border: the slufter's floor stood
        // under them as a wall along every edge away from the gap (Pascal 2026-12-19, on a slufter painted
        // into the 70 by 70 start map)
        let rows: Vec<String> = (0..24)
            .map(|row| {
                let cells: Vec<&str> = (0..20)
                    .map(|column| match column {
                        0..4 => "se",
                        4..8 if (11..=12).contains(&row) => "ma",
                        4..6 => "sa",
                        6..8 => "he+",
                        8..17 if (3..=20).contains(&row) => "ma",
                        8..17 => "sa+",
                        _ => "pa",
                    })
                    .collect();
                format!("{}{}", if row % 2 == 1 { " " } else { "" }, cells.join(" "))
            })
            .collect();
        let map = crate::TileMap::parse(&rows.join("\n")).expect("a map that reads");
        let layout = crate::layout::Layout::new(&map, 1);
        let surface = &layout.surface;
        let samples = &layout.relief().samples;
        let zwin = &surface.beach.as_ref().expect("a beach").zwins[0];
        let (low, high) = zwin.basin;
        // across the slufter's whole box and a hex round it, east and north, a metre at a time: where one
        // side of a step is the slufter's, the height must not jump
        let mut steepest: (f64, Point) = (0.0, low);
        let step = 1.0;
        let mut y = low.y - 40.0;
        while y <= high.y + 40.0 {
            let mut x = low.x - 40.0;
            while x <= high.x + 40.0 {
                let here = Point::new(x, y);
                for next in [Point::new(x + step, y), Point::new(x, y + step)] {
                    let in_it = |point: Point| surface.in_a_slufter(point);
                    if in_it(here) == in_it(next) {
                        continue;
                    }
                    let (Some(one), Some(other)) =
                        (samples.height_at(here), samples.height_at(next))
                    else {
                        continue;
                    };
                    let rise = (one - other).abs() / step;
                    if rise > steepest.0 {
                        steepest = (rise, here);
                    }
                }
                x += step;
            }
            y += step;
        }
        // a wall was 7 m in a metre; where the slufter, the dunes and the land behind meet at a corner the
        // borders' blends add to a bump of 0.9 m in a metre (measured 0.71), so the bound is under that wall by
        // far and over the corner
        assert!(steepest.0 < 1.0, "{steepest:?}");
    }

    #[test]
    fn a_groyne_of_poles_stands_on_the_bed_falling_along_each_stretch_from_up_the_beach_out() {
        let row: Vec<&str> = (0..24)
            .map(|column| if column < 14 { "se" } else { "sa" })
            .collect();
        let map =
            crate::TileMap::parse(&vec![row.join(" "); 30].join("\n")).expect("a map that reads");
        let (layout, poles) = (1..40)
            .find_map(|seed| {
                let layout = crate::layout::Layout::new(&map, seed);
                let poles: Vec<Landmark> = layout
                    .surface
                    .landmarks(&layout.relief().samples)
                    .into_iter()
                    .filter(|landmark| landmark.kind() == LandmarkKind::GroynePoles)
                    .collect();
                (!poles.is_empty()).then_some((layout, poles))
            })
            .expect("a seed whose groynes are of poles");
        let samples = &layout.relief().samples;
        // a whole groyne's twenty stretches at least
        assert!(poles.len() >= 20, "{}", poles.len());
        for landmark in &poles {
            let bed = landmark
                .bed()
                .expect("a stretch of poles stands on the bed");
            let at = Point::new(landmark.east(), landmark.north());
            let way = Point::new(landmark.turn().cos(), landmark.turn().sin());
            for along in [-GROYNE_SECTION_METRES / 2.0, GROYNE_SECTION_METRES / 2.0] {
                let height = samples.height_at(at + way * along).expect("on the map");
                assert!(
                    (bed.at(along) - height).abs() < 1e-9,
                    "{} {height}",
                    bed.at(along)
                );
            }
            // its middle near the bed there, though the bar and its trough bend it, and the beach where it steepens
            // up from the high-water line (0.31 m there): near enough for poles that go 0.4 m into it
            let middle = samples.height_at(at).expect("on the map");
            assert!((bed.level - middle).abs() < 0.4, "{} {middle}", bed.level);
        }
        // from up the beach down into the sea
        let (highest, lowest) = poles
            .iter()
            .filter_map(|landmark| landmark.bed())
            .fold((f64::MIN, f64::MAX), |(high, low), bed| {
                (high.max(bed.level), low.min(bed.level))
            });
        assert!(highest > -0.3 && lowest < -1.5, "{highest} {lowest}");
    }

    #[test]
    fn the_lighthouse_on_the_dunes_has_its_door_to_the_land() {
        // the model's door is to its south: turned, it is the way from the sea, so the ground is higher out
        // from the door than out from the side away from it, which is the sea's
        let layout = wide_sea();
        let samples = &layout.relief().samples;
        let landmarks = layout.surface.landmarks(samples);
        let lighthouse = landmarks
            .iter()
            .find(|landmark| landmark.kind() == LandmarkKind::Lighthouse)
            .expect("a wide sea's dunes have a lighthouse");
        let turn = lighthouse.turn();
        let door = Point::new(turn.sin(), -turn.cos());
        let at = Point::new(lighthouse.east(), lighthouse.north());
        let (to_the_door, away) = (at + door * 200.0, at - door * 200.0);
        assert_ne!(layout.surface.ground(to_the_door), Some(TileKind::Sea));
        assert_eq!(layout.surface.ground(away), Some(TileKind::Sea), "{door:?}");
    }

    #[test]
    fn the_offshore_lighthouse_stands_in_open_sea_on_its_mound_of_the_bed() {
        let layout = wide_sea();
        let samples = &layout.relief().samples;
        let landmarks = layout.surface.landmarks(samples);
        let lighthouse = landmarks
            .iter()
            .find(|landmark| landmark.kind() == LandmarkKind::OffshoreLighthouse)
            .expect("a wide sea has an offshore lighthouse");
        let at = Point::new(lighthouse.east(), lighthouse.north());
        let mound = LandmarkKind::OffshoreLighthouse
            .mound()
            .expect("it stands on a mound");
        assert_eq!(layout.surface.ground(at), Some(TileKind::Sea));
        assert!(
            layout
                .surface
                .distance_to_shore_of(at, TileKind::Sea, 1000.0)
                >= OFFSHORE_LEAST,
            "{at:?}"
        );
        // the bed is the mound's top over its foot and apron, and the sea's own beyond its reach
        for out in [
            0.0,
            mound.foot_radius,
            mound.foot_radius + mound.apron - 1.0,
        ] {
            let height = samples
                .height_at(at + Point::new(out, 0.0))
                .expect("on the map");
            assert!(
                (height - (mound.foot_level + mound.over)).abs() < 0.1,
                "{out} m out: {height}"
            );
        }
        let beyond = samples
            .height_at(at + Point::new(mound.reach(3.0) + 5.0, 0.0))
            .expect("on the map");
        assert!(beyond < -2.0, "{beyond}");
    }
}
