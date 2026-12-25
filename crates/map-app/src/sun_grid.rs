//! What casts a shadow by the sun, listed in a grid that lies across the sun's way: seen from the sun a shadow has no
//! length, so a point asks the casters of one cell and no others, as many under a low sun as those that stand one
//! behind the other on its way to it. (A box as long as its shadow round every tree was asked by every pixel it stood
//! over on the screen: 12 a pixel at noon, 395 at 3.6 degrees.)
//!
//! On wet ground and in dew a pixel is told too whether it is under a crown. That is asked of a second grid, laid over
//! the ground and seen from above, whose cell lists the few crowns over it: the trees in line with the sun are others,
//! and as many as the wood is deep.
//!
//! A tree and a landmark are a crown and a trunk (`Caster`); what is straight and thin, as timber is, is a bar
//! (`shadow_bar.rs`), listed after them in the same cells.
//!
//! Pure: how far round its crown's middle a caster's shadow is looked for, the grid over all of them, and how long the
//! lists can become. The lists are made on the GPU (`sun_grid_gpu.rs`), which knows where the wind has each tree.

use bytemuck::{Pod, Zeroable};

use crate::passes;
use crate::shadow_bar::{sun_spread, Bar, Seen, Ways};
use crate::trees::TreeInstance;

/// The side of a cell in metres, and the most cells: over a wider ground they are larger. By count: at 4 m a pixel asks a
/// fifth more casters under a low sun and twice as many from above at noon, and under 2 m hardly fewer.
const CELL_METRES: f32 = 2.0;
const MOST_CELLS: f32 = 65_536.0;

/// The side of a cell of the grid seen from above: a crown's radius or so.
const COVER_CELL_METRES: f32 = 4.0;

/// How far out a crown covers the ground under it, in its radii: wholly to the first, and no more from the second. Its
/// leaves reach a little past its ball, and dew, which falls from the whole sky, wants more of it than rain does.
pub const WET_COVERS: [f32; 2] = [0.75, 1.15];
pub const DEW_COVERS: [f32; 2] = [1.1, 1.35];

/// `Caster` of `passes.wgsl`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Caster {
    foot: [f32; 3],
    radius: f32,
    crown_middle: f32,
    crown_half_height: f32,
    trunk_radius: f32,
    trunk_height: f32,
    /// The GPU's own: how far the wind has the crown's middle.
    lean: [f32; 2],
    growth: f32,
    /// How far its shadow is looked for round its crown's middle: aside of the sun's way, along it, and across it
    /// upwards.
    aside: f32,
    along: [f32; 2],
    upwards: [f32; 2],
}

/// `Plane` of `passes.wgsl`: a grid of cells, and which of all the cells is its first.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Plane {
    corner: [f32; 2],
    cell: f32,
    columns: u32,
    rows: u32,
    first: u32,
}

/// The least corner and the greatest of what a caster is listed for, in a grid's plane.
type Rectangle = [[f32; 2]; 2];

impl Plane {
    /// Over all the `rectangles`, of cells of `cell` metres or larger.
    fn over(rectangles: &[Rectangle], cell: f32, first: u32) -> Plane {
        let mut least = [f32::INFINITY; 2];
        let mut most = [f32::NEG_INFINITY; 2];
        for [low, high] in rectangles {
            for side in 0..2 {
                least[side] = least[side].min(low[side]);
                most[side] = most[side].max(high[side]);
            }
        }
        let [wide, high] = [most[0] - least[0], most[1] - least[1]];
        let mut cell = cell.max((wide * high / MOST_CELLS).sqrt());
        let cells = |cell: f32| [(wide / cell).ceil().max(1.0), (high / cell).ceil().max(1.0)];
        while cells(cell).iter().product::<f32>() > MOST_CELLS {
            cell *= 1.05;
        }
        let [columns, rows] = cells(cell);
        Plane {
            corner: least,
            cell,
            columns: columns as u32,
            rows: rows as u32,
            first,
        }
    }

    fn cells(&self) -> u32 {
        self.columns * self.rows
    }

    /// The most places the lists of its cells take.
    fn places(&self, rectangles: &[Rectangle]) -> u32 {
        // a length lies over one cell more than it holds, at most; one a gust carries out of the grid is kept in the
        // cells at its side, so the wind makes no list longer than this
        let over = |length: f32, most: u32| ((length / self.cell).floor() as u32 + 2).min(most);
        rectangles
            .iter()
            .map(|[low, high]| {
                over(high[0] - low[0], self.columns) * over(high[1] - low[1], self.rows)
            })
            .sum()
    }
}

/// The head of `Casters` of `passes.wgsl`, before its list: the grid seen from the sun, and the one seen from above,
/// which has no cells where nobody asks what is under a crown.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Grid {
    sun: Plane,
    above: Plane,
    casters: u32,
    bars: u32,
    padding: [u32; 2],
}

impl Grid {
    /// The cells of both.
    pub fn cells(&self) -> u32 {
        self.sun.cells() + self.above.cells()
    }

    /// The casters and the bars.
    pub fn listed(&self) -> u32 {
        self.casters + self.bars
    }
}

/// What a frame's shadows are looked for by.
#[derive(Debug, Clone, Copy)]
pub struct Sought {
    /// The direction towards the sun: east, north, up.
    pub towards: [f32; 3],
    /// How far out a crown covers the ground, in its radii, where what is under one is asked too.
    pub covers: Option<f32>,
    /// Where the camera is, the way it looks, and the metres a pixel shows at one metre along it.
    pub eye: [f32; 3],
    pub forward: [f32; 3],
    pub pixel: f32,
}

impl Sought {
    /// Half a pixel in metres where a shadow `reach` metres long from `foot` is furthest from the camera at most: an
    /// edge is never softer than that.
    fn half_a_pixel(&self, foot: [f32; 3], reach: f32) -> f32 {
        let depth: f32 = (0..3)
            .map(|side| (foot[side] - self.eye[side]) * self.forward[side])
            .sum();
        0.5 * self.pixel * (depth + reach).max(0.0)
    }
}

impl Caster {
    /// `tree` under the sun of `ways`: its shadow reaches from behind its crown to past where that of its top meets the
    /// height of `SHADOW_BELOW_THE_FOOT`; aside, as wide as the crown; and upwards, as deep as the crown seen from
    /// the sun, down to the foot so that the trunk is in it.
    fn of(tree: &TreeInstance, ways: &Ways, sought: &Sought) -> Caster {
        let (up, level) = (ways.towards[2], ways.level);
        let (radius, half_height) = (tree.radius, tree.crown_half_height);
        let middle = tree.foot[2] + tree.crown_middle;
        let lowest =
            tree.foot[2].min(0.0).min(middle - half_height) - passes::SHADOW_BELOW_THE_FOOT as f32;
        let slant = (middle + half_height - lowest) / up.max(1.0e-3);
        // as wide as its edge is soft (`crown_shadow`: more so upwards if the crown is taller than it is wide); but a
        // post thinner than a pixel is not given a pixel's width of shadow, which would show it several times too dark
        let half_a_pixel = sought.half_a_pixel(tree.foot, slant).min(radius);
        let soft = (slant * sun_spread()).max(half_a_pixel) + 0.1 * radius;
        let soft_upwards = soft * (half_height / radius.max(0.01)).clamp(1.0, 2.0);
        let deep = (radius * level).hypot(half_height * up);
        let tall = (radius * up).hypot(half_height * level);
        let below = tall.max(tree.crown_middle * level + tree.trunk_radius);
        Caster {
            foot: tree.foot,
            radius,
            crown_middle: tree.crown_middle,
            crown_half_height: half_height,
            trunk_radius: tree.trunk_radius,
            trunk_height: tree.trunk_height,
            lean: [0.0; 2],
            growth: tree.growth,
            aside: radius + soft,
            along: [-deep - soft, deep + slant + soft],
            upwards: [-below - soft_upwards, tall + soft_upwards],
        }
    }

    /// Where its shadow is in the grid's plane with no wind: the least corner and the greatest.
    fn across(&self, ways: &Ways) -> Rectangle {
        let [east, north, foot] = self.foot;
        let [aside, upwards] = ways.across([east, north, foot + self.crown_middle]);
        [
            [aside - self.aside, upwards + self.upwards[0]],
            [aside + self.aside, upwards + self.upwards[1]],
        ]
    }

    /// The ground its crown covers with no wind, `covers` of its radii out: the south west corner and the north east.
    fn covered(&self, covers: f32) -> Rectangle {
        let [east, north, _] = self.foot;
        let reach = covers * self.radius;
        [[east - reach, north - reach], [east + reach, north + reach]]
    }
}

/// The casters of a frame, the grids over them and the most places their lists can take.
#[derive(Debug, Clone, PartialEq)]
pub struct Listing {
    pub grid: Grid,
    pub casters: Vec<Caster>,
    pub bars: Vec<Seen>,
    pub places: u32,
}

impl Listing {
    /// Of `trees` and `bars`, or none if nothing casts.
    pub fn of(trees: &[TreeInstance], bars: &[Bar], sought: &Sought) -> Option<Listing> {
        if trees.is_empty() && bars.is_empty() {
            return None;
        }
        let ways = Ways::of(sought.towards);
        let casters: Vec<Caster> = trees
            .iter()
            .map(|tree| Caster::of(tree, &ways, sought))
            .collect();
        let bars: Vec<Seen> = bars
            .iter()
            .map(|bar| {
                let lowest = bar.middle[2].min(0.0) - passes::SHADOW_BELOW_THE_FOOT as f32;
                bar.seen(&ways, lowest, |reach| {
                    sought.half_a_pixel(bar.middle, reach)
                })
            })
            .collect();
        let shadows: Vec<Rectangle> = casters
            .iter()
            .map(|caster| caster.across(&ways))
            .chain(bars.iter().map(Seen::rectangle))
            .collect();
        let sun = Plane::over(&shadows, CELL_METRES, 0);
        let mut places = sun.places(&shadows);
        let mut above = Plane::zeroed();
        if let Some(covers) = sought.covers.filter(|_| !casters.is_empty()) {
            let covered: Vec<Rectangle> = casters
                .iter()
                .map(|caster| caster.covered(covers))
                .collect();
            above = Plane::over(&covered, COVER_CELL_METRES, sun.cells());
            places += above.places(&covered);
        }
        Some(Listing {
            grid: Grid {
                sun,
                above,
                casters: casters.len() as u32,
                bars: bars.len() as u32,
                padding: [0; 2],
            },
            casters,
            bars,
            places,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(east: f32, north: f32, radius: f32, tall: f32) -> TreeInstance {
        TreeInstance {
            foot: [east, north, 1.5],
            radius,
            crown_middle: 0.65 * tall,
            crown_half_height: 0.35 * tall,
            trunk_radius: 0.3,
            trunk_height: 0.4 * tall,
            ..TreeInstance::zeroed()
        }
    }

    /// Under a sun in the west at `degrees` over the horizon, from a walk.
    fn sun_at(degrees: f32) -> Sought {
        let (up, level) = degrees.to_radians().sin_cos();
        Sought {
            towards: [-0.8 * level, 0.6 * level, up],
            covers: Some(WET_COVERS[1]),
            eye: [0.0, -200.0, 1.7],
            forward: [0.0, 1.0, 0.0],
            pixel: 0.0005,
        }
    }

    fn wood() -> Vec<TreeInstance> {
        (0..900)
            .map(|place| {
                let (column, row) = ((place % 30) as f32, (place / 30) as f32);
                tree(
                    column * 7.0 + row,
                    row * 7.0 - 100.0,
                    3.0 + place as f32 % 3.0,
                    18.0,
                )
            })
            .collect()
    }

    /// The class of the fault the grid was made for: a caster's part of what the pixels are asked does not grow with the
    /// length of its shadow, which from the zenith to the horizon goes from nothing to hundreds of metres.
    #[test]
    fn a_shadow_has_no_length_in_the_grid_however_low_the_sun() {
        let area = |degrees: f32| {
            let sought = sun_at(degrees);
            let ways = Ways::of(sought.towards);
            let caster = Caster::of(&tree(0.0, 0.0, 4.0, 18.0), &ways, &sought);
            2.0 * caster.aside * (caster.upwards[1] - caster.upwards[0])
        };
        // the silhouette of the tree from its side, with the room round it that the soft edge takes: 1.6 m at 3 degrees
        let from_the_side = (8.0 + 2.0 * 2.0) * (18.0 + 3.0 + 2.0 * 3.5);
        for degrees in 3..=90 {
            let seen = area(degrees as f32);
            assert!(
                seen <= from_the_side,
                "{degrees} degrees: {seen} square metres"
            );
        }
    }

    #[test]
    fn every_caster_is_in_the_grid_and_the_lists_have_room_for_it() {
        let trees = wood();
        for degrees in [3.5, 6.0, 20.0, 59.0, 90.0] {
            let sought = sun_at(degrees);
            let ways = Ways::of(sought.towards);
            let listing = Listing::of(&trees, &[], &sought).unwrap();
            let Grid { sun, above, .. } = listing.grid;
            assert_eq!(listing.grid.casters as usize, trees.len());
            assert_eq!([sun.first, above.first], [0, sun.cells()]);
            let mut listed = 0;
            for caster in &listing.casters {
                for (plane, rectangle) in [
                    (sun, caster.across(&ways)),
                    (above, caster.covered(WET_COVERS[1])),
                ] {
                    assert!(plane.cells() as f32 <= MOST_CELLS);
                    // (as `cells_of` in `passes.wgsl` has it)
                    let [low, high] = rectangle;
                    let last = [plane.columns as f32 - 1.0, plane.rows as f32 - 1.0];
                    let cells = [0, 1].map(|side| {
                        let at = |metres: f32| ((metres - plane.corner[side]) / plane.cell).floor();
                        assert!(at(low[side]) >= -1.0 && at(high[side]) <= last[side] + 1.0);
                        let cell = |metres: f32| at(metres).clamp(0.0, last[side]);
                        (cell(high[side]) - cell(low[side])) as u32 + 1
                    });
                    listed += cells[0] * cells[1];
                }
            }
            assert!(listed <= listing.places, "{listed} in {}", listing.places);
        }
        assert_eq!(Listing::of(&[], &[], &sun_at(30.0)), None);
    }

    #[test]
    fn ground_wide_enough_for_more_cells_than_the_most_has_larger_ones() {
        let far = [tree(0.0, 0.0, 4.0, 18.0), tree(9_000.0, 7_000.0, 4.0, 18.0)];
        let grid = Listing::of(&far, &[], &sun_at(59.0)).unwrap().grid;
        for (plane, least) in [(grid.sun, CELL_METRES), (grid.above, COVER_CELL_METRES)] {
            assert!(plane.cell > least);
            assert!(plane.cells() as f32 <= MOST_CELLS);
        }
    }

    /// Dry ground without dew pays nothing for what is under a crown.
    #[test]
    fn there_is_no_grid_seen_from_above_where_nobody_asks_what_is_under_a_crown() {
        let sought = Sought {
            covers: None,
            ..sun_at(30.0)
        };
        let wet = Listing::of(&wood(), &[], &sun_at(30.0)).unwrap();
        let dry = Listing::of(&wood(), &[], &sought).unwrap();
        assert_eq!(dry.grid.above.cells(), 0);
        assert_eq!(dry.grid.cells(), dry.grid.sun.cells());
        assert_eq!(dry.casters, wet.casters);
        assert!(dry.places < wet.places);
    }

    #[test]
    fn every_word_of_a_caster_is_where_the_shader_reads_it() {
        use crate::shaders::{check, laid_out, laid_out_in_rust, Part};
        let module = check(&[Part {
            name: "passes.wgsl".into(),
            text: passes::shader_text(),
        }])
        .unwrap();
        // (a vector of the shader's is two fields here: the foot and the radius, the sizes)
        let mut written =
            laid_out_in_rust!(Caster: foot, crown_middle, lean, growth, aside, along, upwards);
        written[1].0 = "sizes".into();
        assert_eq!(laid_out(&module, "Caster"), written);
        let mut written = laid_out_in_rust!(Grid: sun, above, casters, bars, padding);
        written[2].0 = "count".into();
        let read = laid_out(&module, "Casters");
        assert_eq!(read[..written.len() - 1], written[..written.len() - 1]);
        assert_eq!(
            read[written.len() - 1],
            ("list".into(), std::mem::size_of::<Grid>())
        );
        assert_eq!(laid_out(&module, "Bar"), crate::shadow_bar::laid_out());
        assert_eq!(
            laid_out(&module, "Plane"),
            laid_out_in_rust!(Plane: corner, cell, columns, rows, first)
        );
    }

    /// The sun from noon to the horizon beside a wood, in a walk and from above: what a pixel asks for its shadow stays
    /// within a bound. The boxes the grid took the place of shaded a pixel of the walk 12 times at noon and 395 times at
    /// 19:48, 47 ms of a frame.
    mod gpu {
        use crate::bench::{headless_or_loud_skip, profile, scenario, scenarios_directory};

        const MOST_ASKED: f64 = 20.0;

        #[test]
        #[ignore = "needs a GPU adapter: cargo test -p atrium-map -- --ignored gpu::"]
        fn a_low_sun_asks_no_pixel_for_many_trees() {
            let size = (320, 216);
            let Some(mut show) = headless_or_loud_skip(size) else {
                return;
            };
            let scenarios = scenario::load_all(&scenarios_directory()).unwrap();
            // (and the fences ask for few at any hour, their shadows running along them or across)
            for (name, at_least) in [
                ("thunderstorm-at-dusk-walk-tiles", 5.0),
                ("evening-sun-on-a-wood-and-a-meadow-tiles", 5.0),
                ("timber-field-gate-tiles", 0.0),
            ] {
                let scenario = scenarios
                    .iter()
                    .find(|scenario| scenario.name == name)
                    .unwrap_or_else(|| panic!("no scenario {name}"));
                let mut most: f64 = 0.0;
                // the last of them is the sun just over where its shadows can no longer be seen (`SHADE_SEEN_FROM`)
                for hour in [12.0, 16.0, 18.0, 19.0, 19.4, 19.6, 19.8] {
                    let mut scenario = scenario.clone();
                    scenario.hour = Some(hour);
                    show.load(&scenario).unwrap();
                    show.set_clock(scenario.times[0], scenario.wind);
                    let draws = show.draws();
                    let counted = profile::counts(&mut show.renderer, size, &draws).unwrap();
                    println!("{name} at {hour}: {:.1}", counted.casters_asked);
                    assert!(
                        counted.casters_asked < MOST_ASKED,
                        "{name} at {hour}: {:.0} a pixel",
                        counted.casters_asked
                    );
                    most = most.max(counted.casters_asked);
                }
                assert!(most > at_least, "{name} has shadows to ask for: {most}");
            }
        }
    }
}
