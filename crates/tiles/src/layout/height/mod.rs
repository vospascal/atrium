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

mod bed;
mod contours;
mod foredune;
mod hills;
mod land;
mod locate;
mod relief;
mod sections;
mod shore;
mod swales;
mod water;

use crate::kinds::{rules, LineFamily, Role, Swales, TileKind};
use crate::layout::chains::Chain;
use crate::layout::index::{segments_of, SegmentIndex};
use crate::layout::lines::Line;
use crate::layout::ponds::Pool;
use crate::layout::regions::Region;
use crate::meet::Embankment;
use crate::point::Point;

use locate::Locator;

pub(crate) use contours::Contour;
pub(crate) use hills::{Hill, Hills};
pub(crate) use relief::{Relief, Samples};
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
    /// The two beds a mouth joins, when the map has a mouth.
    mouth: Option<bed::Mouth>,
}

impl ChainField {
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

/// The height of every point of a map, and how deep a point is inside its patch.
#[derive(Debug)]
pub(crate) struct Surface {
    locator: Locator,
    chains: ChainField,
    water_lines: LineField<crate::kinds::Channel>,
    raised_lines: LineField<crate::kinds::Ridge>,
    ponds: Vec<Pond>,
    hills: Hills,
    seed: u64,
}

impl Surface {
    pub(crate) fn new(
        regions: &[Region],
        chains: &[Chain],
        lines: &[Line],
        ponds: &[Pool],
        bounds: (Point, Point),
        seed: u64,
        hills: Hills,
    ) -> Surface {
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
        let chain_field = ChainField {
            index: SegmentIndex::new(bounds, chain_segments),
            grounds: chains.iter().map(|chain| chain.grounds).collect(),
            embankments,
            embankment_reach,
            borders_water: chains
                .iter()
                .map(|chain| {
                    let open = |ground: TileKind| matches!(rules(ground).role, Role::OpenWater(_));
                    open(chain.grounds.0) || open(chain.grounds.1)
                })
                .collect(),
            borders_the_sea: chains
                .iter()
                .map(|chain| {
                    let sea = |ground: TileKind| {
                        matches!(rules(ground).role, Role::OpenWater(bed) if bed.sea)
                    };
                    sea(chain.grounds.0) || sea(chain.grounds.1)
                })
                .collect(),
            mouth: between_open_water
                .contains(&true)
                .then(bed::Mouth::of_the_kinds),
            between_open_water,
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

        let ponds = ponds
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

        Surface {
            locator: Locator::new(regions, bounds),
            chains: chain_field,
            water_lines: LineField {
                index: SegmentIndex::new(bounds, water_segments),
                widest_half: widest_half(&water_sections),
                sections: water_sections,
            },
            raised_lines: LineField {
                index: SegmentIndex::new(bounds, raised_segments),
                widest_half: widest_half(&raised_sections),
                sections: raised_sections,
            },
            ponds,
            hills,
            seed,
        }
    }

    /// The ground at `point`, or `None` outside the map.
    pub(crate) fn ground(&self, point: Point) -> Option<TileKind> {
        self.locator.ground(point)
    }

    /// The height at `point` in metres above the water, or `None` outside the map.
    pub(crate) fn height(&self, point: Point) -> Option<f64> {
        let ground = self.ground(point)?;
        let bare = match rules(ground).role {
            Role::Ground(land) => land::height(self, point, ground, land),
            Role::OpenWater(bed) => bed::height(self, point, ground, bed),
            // A region's ground is land or open water; a pond and a line
            // have the ground of their banks.
            Role::Pool(_) | Role::Line(_) => return None,
        };
        let raised = bare + sections::embankment(self, point);
        let pooled = sections::ponds(self, point, raised);
        let channelled = sections::water_lines(self, point, pooled);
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
        if self.chains.mouth.is_some() && matches!(rules(ground).role, Role::OpenWater(_)) {
            return self
                .chains
                .index
                .nearest(point, DEPTH_CAP, |chain| self.chains.is_land_shore(chain));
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
