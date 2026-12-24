//! What one kind of tile says about itself: its name and code, how it looks
//! and walks, and its role. The role is data, so the layout asks the rules
//! what a kind is and never matches on a kind's name.

/// What a ground is, for deciding what stands where two grounds meet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Class {
    Grass,
    Arable,
    Woody,
    Rough,
}

/// The ground of a land kind in height: where its flat stands and how rough it is.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Land {
    pub(crate) class: Class,
    /// How much the kind keeps to itself when a map is arranged from picks:
    /// the chance that a new tile of it goes where it has most of its own kind
    /// around it, and not where it has least.
    pub(crate) clump: f64,
    /// How high its flat stands above the water, in metres.
    pub(crate) level: f64,
    /// How far the ground wanders above and below its level, in metres.
    pub(crate) roughness: f64,
    /// How far apart the humps of that wandering are, in metres.
    pub(crate) wavelength: f64,
    /// How high a raised tile of the kind stands above its flat, in metres: the
    /// amplitude of a hill on it (see `layout/height/hills.rs`). Heath, wood
    /// and sand are the kinds that stand high.
    pub(crate) rise: f64,
    /// Whether a foredune stands where the kind meets the sea: a beach that rises
    /// gently, one ridge parallel to the shore, then lower ground behind it
    /// (`layout/height/foredune.rs`). Sand does.
    pub(crate) foredune: bool,
    /// The cliff that stands where the kind meets the sea, if one does (`Cliff`, read by
    /// `layout/height/cliff.rs`): chalk's and slate's.
    pub(crate) cliff: Option<Cliff>,
    /// Whether the kind stands as downs, and how (`Downs`): chalk and slate do.
    pub(crate) downs: Option<Downs>,
    /// Where its ground is too steep for turf, and what shows there (`Bare`), if it ever is: on chalk's and
    /// slate's cliffs.
    pub(crate) bare: Option<Bare>,
    /// The long shallow troughs the kind has parallel to open water, if it has
    /// them: a river foreland does.
    pub(crate) swales: Option<Swales>,
}

/// A ground that stands as downs (`layout/height/downs.rs`): its raised tiles are not one hill each but a
/// down that grows with how deep a tile lies in its raised area, and it comes down to other land on its own
/// ground instead of meeting it half way.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Downs {
    /// How much higher a raised tile stands for each ring of raised tiles of the kind between it and the
    /// nearest tile that is neither (nor the sea), in metres.
    pub(crate) rise_per_ring: f64,
    /// The most a raised tile stands over the kind's level, in metres.
    pub(crate) highest: f64,
    /// How steeply it comes down to other land, metres down for each metre across.
    pub(crate) scarp_slope: f64,
}

/// The steepest a cliff's face is drawn, metres up for each metre across: tan 75 degrees. The height is a field
/// sampled every metre (the relief, the app's ground mesh, the chunk's picture at a pixel a metre), so a face of
/// 75 degrees is 27 samples across for 100 m of height and 4 for a bluff of 16 m; at 85 degrees the bluff would
/// be a sample and a half and its picture a smear. Real chalk and slate walls are all but vertical.
pub(crate) const STEEPEST_FACE: f64 = 3.732;

/// The cliff a ground stands in where it meets the sea, as figures (`layout/height/cliff.rs` reads them): from
/// the water a foot, then a face, and over the face either the ground's own height, the corner rounded at a
/// brow, or a slope grown over that climbs from the face's top to that height, the face then being a wall.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Cliff {
    /// How far the foot runs from the water before the face along a straight shore, in metres: 0 where the rock
    /// runs into the water. At a point it has none (`layout/height/foot.rs`).
    pub(crate) foot: f64,
    /// How far the foot runs from the water at the head of a bay, in metres.
    pub(crate) bay_foot: f64,
    /// How steeply the foot rises, metres up for each metre across.
    pub(crate) foot_slope: f64,
    /// How steeply the wave-cut platform off the cliff falls, metres down for each metre out to sea, if the sea's
    /// bed there is one (`layout/height/platform.rs`); without one the bed is the sea's own.
    pub(crate) platform: Option<f64>,
    /// How steeply the face rises, metres up for each metre across.
    pub(crate) face_slope: f64,
    /// The slope over a lower wall, if the face is only that wall.
    pub(crate) slope_over_wall: Option<SlopeOverWall>,
    /// Over how many metres of height the corner where the cliff meets the ground's own height is rounded: the
    /// brow of a face, the convex top of a slope over a wall. It rounds the crest where two cliffs meet too.
    pub(crate) brow: f64,
    /// The ribs, islets and boulders at its foot (`layout/height/reefs.rs`): a hard rock's.
    pub(crate) reefs: Option<&'static Reefs>,
    /// The blocks that have fallen from the face and lie at its foot, if the rock leaves them for years
    /// (`layout/height/blocks.rs`): chalk's.
    pub(crate) blocks: Option<&'static Blocks>,
    /// How the cliff stands where the ground is lowered at the sea and has slipped, if the kind's cliff can slip
    /// (`Slips`, `layout/height/ledges.rs`): chalk's can, slate's cannot.
    /// (A reference: the figures are many and few kinds have them, and a `Role` that held them whole was past what
    /// clippy takes for a small enum.)
    pub(crate) slips: Option<&'static Slips>,
}

/// The rock at the foot of a hard-rock cliff (`layout/height/reefs.rs`): ribs of the beds running out into
/// the sea with gullies between them, low islets, and boulders where the rock meets sand.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Reefs {
    /// The way the beds run, all along a coast: counter-clockwise from east, in radians.
    pub(crate) strike: f64,
    /// How far the shore is rocky or open water before it changes, in metres.
    pub(crate) stretch: f64,
    /// How far apart the lines of the ribs are on average, and how far a line bends either way, in metres.
    pub(crate) spacing: f64,
    pub(crate) bend: f64,
    /// The width at the wall of most ribs and of the few broad ones, in metres, the share of the lines with
    /// a broad one, and the share with none.
    pub(crate) narrow: (f64, f64),
    pub(crate) broad: (f64, f64),
    pub(crate) broad_share: f64,
    pub(crate) gap_share: f64,
    /// How high a rib stands over high water at the wall, how far out it goes, the least and the most, and
    /// how far its crest dips and stands up again, in metres.
    pub(crate) height: (f64, f64),
    pub(crate) reach: (f64, f64),
    pub(crate) broken: f64,
    /// How far out the broken rock close to the wall reaches, and how high it stands there, in metres.
    pub(crate) apron: (f64, f64),
    pub(crate) apron_height: f64,
    /// Loose rocks off the shore: a lattice this far apart, this share of it filled, this far out, this half
    /// length and this top over high water.
    pub(crate) islet_apart: f64,
    pub(crate) islet_share: f64,
    pub(crate) islet_out: (f64, f64),
    pub(crate) islet_radius: (f64, f64),
    pub(crate) islet_top: (f64, f64),
    /// How far from the sea and from the sand beside it the rock of a cove's shoulder lies bare, in metres.
    pub(crate) shoulder: f64,
    /// Boulders on sand within `boulder_reach` metres of the rock, the same figures for them; their top
    /// is over the sand.
    pub(crate) boulder_reach: f64,
    pub(crate) boulder_apart: f64,
    pub(crate) boulder_share: f64,
    pub(crate) boulder_radius: (f64, f64),
    pub(crate) boulder_top: (f64, f64),
}

/// The fallen blocks that lie at the foot of a cliff (`layout/height/blocks.rs`): how often a fall's debris lies
/// along the shore, and where.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Blocks {
    /// How far apart the heaps lie along the shore on average under a face `face` metres high, in metres.
    pub(crate) spacing: f64,
    /// The height of the face that `spacing` is for, in metres; a lower face sheds less, in proportion.
    pub(crate) face: f64,
    /// How high the ground must stand 10 m inland of the face's top for the shore to be a cliff and not a
    /// valley's mouth or a cliff's end, in metres.
    pub(crate) inland: f64,
    /// How far seaward of where the face begins the middle of a heap lies, the least and the most, in metres.
    pub(crate) seaward: (f64, f64),
    /// How far a heap may be turned either way from lying square to the face, in radians.
    pub(crate) turn: f64,
}

/// A cliff that has slipped, as a landslip coast (Folkestone Warren, Cow Gap): from the sea cliff at the shore, steps of
/// a gentle tread and a steep riser, then the high cliff the slips came from. The figures of the steps were not found
/// in any source (`docs/chalk-coast-figures.md` section 10); they are by eye from the ledges sketch
/// (`docs/sketches/chalk-ledges-wide.png`) unless said. `layout/height/ledges.rs` reads them.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Slips {
    /// How high the sea cliff at the seaward edge of the slips stands over its foot, in metres: "up to 15 m"
    /// at the Warren (GCR33); 8 m by eye from the sketch.
    pub(crate) sea_cliff: f64,
    /// How steeply a tread rises inland, metres up for each metre across: 1 in 20, by eye.
    pub(crate) tread_slope: f64,
    /// How steeply a riser and the high cliff rise, metres up for each metre across, at the steepest of a riser:
    /// the most any ground of the ledges, the high cliff and the joins to the ground beside them is steep. The
    /// rear scarp of a slip in rock: about 72 degrees, by eye from the sketch, whose risers are small faces of pale
    /// chalk. The Warren's High Cliff stands at about 55 degrees (GCR33), but as a grassed slope with scars; a
    /// riser of 5 to 8 m at that slope is three or four samples of the heights' metre across and was drawn all
    /// soil.
    pub(crate) riser_slope: f64,
    /// How steeply slipped ground rises to the ground beside it that has not slipped, metres up for each metre
    /// across: the scarp of the slip's flank, which rises from the sea cliff's height at the slipped ground's edge
    /// (`layout/height/ledges.rs`). A little under `riser_slope`, by eye.
    pub(crate) join_slope: f64,
    /// How high a riser stands, at the lowest and the highest, in metres: 5 to 8 m, by eye.
    pub(crate) riser_height: (f64, f64),
    /// How far a riser starts from the one before it, in metres, or from the top of the sea cliff for the first: with the
    /// riser's own run 18 to 30 m of tread is left, by eye.
    pub(crate) step_spacing: f64,
    /// How far a riser's start lies from its place in the steps either way, in metres, by the seed: it makes the
    /// treads 18 to 30 m and the line of a riser an arc and not a ruler's line. By eye.
    pub(crate) wobble: f64,
    /// How many steps stand before the high cliff, which rises on to the down: two or three in the sketch.
    pub(crate) steps: u32,
    /// How far apart the humps of the wobble and of the risers' heights lie, in metres, by eye.
    pub(crate) wavelength: f64,
}

/// A face that is a lower wall of bare rock with a slope of head grown over on it, up to the top: the
/// slope-over-wall cliff of a hard-rock coast.
#[derive(Debug, Clone, Copy)]
pub(crate) struct SlopeOverWall {
    /// How high the wall's top stands over the water, in metres.
    pub(crate) wall: f64,
    /// How steeply the slope rises from the wall's top, metres up for each metre across: its steepest, as it
    /// rounds over into the top at the cliff's brow.
    pub(crate) slope: f64,
}

/// Where a ground is bare and what shows there: from what slope, metres up for each metre across (steeper
/// than turf holds on it), and the colour of the bare ground.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Bare {
    pub(crate) slope: f64,
    pub(crate) tone: &'static str,
}

/// The swales of a ground by open water: long shallow troughs and low ridges
/// that run parallel to the shore, the scars of the river's old courses
/// (`layout/height/swales.rs`).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Swales {
    /// How far from the shore they reach, in metres; they fade out towards it.
    pub(crate) reach: f64,
    /// How far apart the troughs are, on average, in metres.
    pub(crate) spacing: f64,
    /// How far a trough lies under, and a ridge over, the ground's level, in metres.
    pub(crate) relief: f64,
}

/// The bed of open water: it falls away from the shore until it is as deep as it gets, at one
/// slope down to `knee` and at a gentler one from there (a bed with one slope has its knee at
/// its deepest).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Bed {
    /// How much it keeps to itself when a map is arranged, as for land.
    pub(crate) clump: f64,
    /// Metres of depth for each metre from the shore, down to `knee`.
    pub(crate) slope: f64,
    /// The depth at which the slope changes, in metres.
    pub(crate) knee: f64,
    /// Metres of depth for each metre from the shore, from `knee` down to `deepest`.
    pub(crate) outer_slope: f64,
    /// The deepest it gets, in metres.
    pub(crate) deepest: f64,
    /// Whether it is the sea, which has dunes along it, and not a lake.
    pub(crate) sea: bool,
    /// How fast a river comes onto the map where this open water reaches the rim,
    /// in metres per second, in ordinary flow; 0 for water that no river feeds.
    /// It is the speed of the water at the rim (`layout/lakes`), and from it the
    /// discharge the lake carries.
    pub(crate) inflow_speed: f64,
}

impl Bed {
    /// How deep the bed is `from_shore` metres from the shore.
    pub(crate) fn depth_at(&self, from_shore: f64) -> f64 {
        let knee_distance = self.knee / self.slope;
        let depth = if from_shore <= knee_distance {
            from_shore * self.slope
        } else {
            self.knee + (from_shore - knee_distance) * self.outer_slope
        };
        depth.min(self.deepest)
    }

    /// How far from the shore the bed is as deep as it gets, in metres.
    pub(crate) fn reach(&self) -> f64 {
        self.knee / self.slope + (self.deepest - self.knee) / self.outer_slope
    }
}

/// The bed of a pond: a parabola, deepest in the middle.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Basin {
    /// How much it keeps to itself when a map is arranged, as for land.
    pub(crate) clump: f64,
    /// How deep the middle is, in metres.
    pub(crate) depth: f64,
}

/// The cross-section of a water line: a trough with banks that rise to the ground.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Channel {
    /// How deep the middle is, in metres.
    pub(crate) depth: f64,
    /// Metres the bank runs for each metre of ground it rises to.
    pub(crate) bank_run: f64,
    /// How fast the water moves in the middle of the channel, in metres per
    /// second, at the values of lowland water: a stream 0.4, a canal 0.05, a
    /// ditch 0.02, a marsh's creeks 0.3. Only the direction it flows
    /// (`layout/flow`) and this are recorded; the water does not move.
    pub(crate) speed: f64,
}

/// The cross-section of a raised line: a flat crest with slopes down to the ground.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Ridge {
    /// How far the crest stands above the ground, in metres.
    pub(crate) rise: f64,
    /// Metres the slope runs for each metre of rise.
    pub(crate) slope_run: f64,
}

impl Ridge {
    /// How far its slope runs out from the crest's edge to its foot, in metres.
    pub(crate) fn slope_width(self) -> f64 {
        self.rise * self.slope_run
    }
}

/// The row of trees that stands along a planted line.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Row {
    /// Metres between the trees of one side.
    pub(crate) spacing: f64,
    /// How far from the middle of the line a tree stands, in metres, on both
    /// sides, the two sides staggered by half the spacing.
    pub(crate) from_middle: f64,
    /// The crown radius, in metres.
    pub(crate) crown: f64,
    /// How tall a tree of the row stands, in metres.
    pub(crate) height: f64,
}

/// What a line of tiles is made of.
#[derive(Debug, Clone, Copy)]
pub(crate) enum LineFamily {
    /// Water: a stream, a ditch, a canal. It links to other water lines, to
    /// ponds and to open water.
    Water(Channel),
    /// Raised ground: a dike. It links only to other raised lines.
    Raised(Ridge),
    /// A lane with a row of trees along it. It links only to other planted
    /// lines and has no effect on height.
    Planted(Row),
}

impl LineFamily {
    pub(crate) fn is_water(self) -> bool {
        match self {
            LineFamily::Water(_) => true,
            LineFamily::Raised(_) | LineFamily::Planted(_) => false,
        }
    }

    pub(crate) fn is_raised(self) -> bool {
        matches!(self, LineFamily::Raised(_))
    }

    /// Whether the path may walk along the line as well as across it, at the
    /// kind's walk cost: a dike, a lane. A water line it may only cross, by a bridge.
    pub(crate) fn is_walkable(self) -> bool {
        match self {
            LineFamily::Water(_) => false,
            LineFamily::Raised(_) | LineFamily::Planted(_) => true,
        }
    }

    /// The row of trees along the line, if it has one.
    pub(crate) fn row(self) -> Option<Row> {
        match self {
            LineFamily::Planted(row) => Some(row),
            LineFamily::Water(_) | LineFamily::Raised(_) => None,
        }
    }

    /// Whether two lines of these families join where their hexes touch: the
    /// families are the same.
    pub(crate) fn joins(self, other: LineFamily) -> bool {
        std::mem::discriminant(&self) == std::mem::discriminant(&other)
    }
}

/// How a line kind is drawn through its tiles.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LineRules {
    pub(crate) family: LineFamily,
    /// A straight line is the polyline of its control points, never warped; a
    /// winding one is a spline through them and every sample is warped.
    pub(crate) straight: bool,
    /// How wide it is, in metres.
    pub(crate) width: f64,
}

/// What a kind is to the layout.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Role {
    /// Land: a region of its own, of one class, with a height of its own.
    Ground(Land),
    /// Open water: a region like land, but nothing walks or grows on it. Its
    /// bed is below the water.
    OpenWater(Bed),
    /// A pool in the middle of its hex, with the bank's ground round it.
    Pool(Basin),
    /// A line through its hex, with the bank's ground round it.
    Line(LineRules),
}

impl Role {
    /// What sort of water a hex of this role is, in words: open water, a pond
    /// or a water line; `None` for land and for the raised and planted lines.
    /// Water stands at one level, so it cannot be raised or lowered.
    pub(crate) fn water(self) -> Option<&'static str> {
        match self {
            Role::OpenWater(_) => Some("open water"),
            Role::Pool(_) => Some("a pond"),
            Role::Line(line) if line.family.is_water() => Some("a water line"),
            Role::Line(_) | Role::Ground(_) => None,
        }
    }

    /// Whether a hex of this role is water that nothing crosses on foot: open water or a pond.
    /// A water line is crossed on a bridge.
    pub(crate) fn is_still_water(self) -> bool {
        matches!(self, Role::OpenWater(_) | Role::Pool(_))
    }

    /// Whether a hex of this role has a ground of its own: land or open water.
    pub(crate) fn is_ground(self) -> bool {
        match self {
            Role::Ground(_) | Role::OpenWater(_) => true,
            Role::Pool(_) | Role::Line(_) => false,
        }
    }
}

/// An SVG pattern drawn over a kind's regions, on top of its fill.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Pattern {
    /// The size of one tile of the pattern, in metres.
    pub(crate) width: f64,
    pub(crate) height: f64,
    /// How far the pattern is turned, in degrees.
    pub(crate) rotation: f64,
    /// What is drawn in one tile: SVG elements.
    pub(crate) content: &'static str,
}

/// Trees scattered over a kind's regions, on a world-fixed grid of cells that
/// each hold one candidate tree.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TreeRules {
    /// The side of a cell, in metres.
    pub(crate) cell: f64,
    /// How far from the middle of its cell a tree may stand, as a fraction of
    /// the cell: 1.0 anywhere in the cell, near 0 in rows that run on across tiles.
    pub(crate) jitter: f64,
    /// The smallest and largest crown radius, in metres.
    pub(crate) radius: (f64, f64),
    /// The smallest and largest height of a tree, in metres. A tree's height is
    /// where its crown is between them, so a big crown is a tall tree.
    pub(crate) height: (f64, f64),
    /// The chance that a cell has a tree at all.
    pub(crate) chance: f64,
    /// Within this many metres of the edge of its patch a tree is scrub: half
    /// its crown. 0 for none.
    pub(crate) scrub: f64,
    /// Deep in a patch the crowns grow, if the kind says so.
    pub(crate) core: Option<Core>,
    /// Trees grow only within this many metres of the edge of the patch, if the kind says so.
    pub(crate) fringe: Option<f64>,
}

/// The deep middle of a patch: from this depth on, crowns are scaled.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Core {
    /// How deep inside its patch a tree is in the core, in metres.
    pub(crate) from: f64,
    /// What its crown is multiplied by.
    pub(crate) scale: f64,
}

/// Small pools scattered over a kind's regions, on a world-fixed grid of cells.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PoolRules {
    /// The side of a cell, in metres.
    pub(crate) cell: f64,
    /// The chance that a cell has a pool, where pools have their full chance.
    pub(crate) chance: f64,
    /// How deep into its patch (`Surface::depth`) the pools have their full
    /// chance, in metres: they are as likely as `chance` from this depth on,
    /// never at the edge of the patch, and between the chance is scaled by a
    /// smoothstep of the depth. A pool of such a kind also lies wholly inside
    /// its patch, with a metre of ground round it. `None` for pools that lie
    /// anywhere in a region, as puddles do.
    pub(crate) middle: Option<f64>,
    /// The smallest and largest radius, in metres.
    pub(crate) radius: (f64, f64),
    /// The colour of the pools in the SVG.
    pub(crate) fill: &'static str,
    /// Where the ground has swales, the pools lie in their troughs and are long.
    pub(crate) troughs: Option<Troughs>,
    /// How deep a round pool's outline is lobed (`ponds::lobed`), or `None` for a plain circle: 0.4 brings it in
    /// to three sevenths of its radius in its deepest bay.
    pub(crate) lobes: Option<f64>,
}

/// The pools of a ground with swales: long, thin, lying in a trough along its length.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Troughs {
    /// How much clear ground a long pool keeps from every other pool of its kind, beyond
    /// the two half lengths, in metres. It is what says how many there are: every cell in
    /// reach is a candidate, and a pool is laid wherever it keeps this clear.
    pub(crate) gap: f64,
    /// The smallest and largest length, in metres.
    pub(crate) length: (f64, f64),
    /// The smallest and largest width, in metres.
    pub(crate) width: (f64, f64),
}

/// The tidal creeks a kind's regions grow: a few branching water lines, each
/// tree running out to open water or off the map by a mouth, with ground
/// between them that has no creek.
#[derive(Debug, Clone, Copy)]
pub(crate) struct CreekRules {
    /// How wide the trunk is, from the mouth to the first fork, in metres.
    pub(crate) trunk_width: f64,
    /// How wide the stretches between two forks are, in metres.
    pub(crate) reach_width: f64,
    /// How wide the tips are, the stretches that end in no fork, in metres.
    pub(crate) tip_width: f64,
    /// How many tiles of shore there are to a mouth, about.
    pub(crate) tiles_per_mouth: f64,
    /// The share of a region's hexes that carry a creek, as a range: each
    /// region takes a value in it from the seed.
    pub(crate) carrying: (f64, f64),
    /// How far from the centre of its hex a fork or a tip lies, nearest and
    /// furthest, in metres: each takes a distance in it and a direction all
    /// round, from the seed.
    pub(crate) joint: (f64, f64),
    /// How far a creek keeps from the ends of a door, beyond half its own
    /// width, in metres. Where it crosses a door is somewhere along the rest.
    pub(crate) door_margin: f64,
    /// How far a creek swings aside from the centre of a hex it runs straight
    /// through, for a creek of no width, in metres.
    pub(crate) swing: f64,
    /// How much further it swings for every metre of its width, in metres.
    pub(crate) swing_per_width: f64,
    /// How many times its own width a creek's meander is long. Rivers of every
    /// size have about 11 (Leopold and Wolman 1960, wavelength = 10.9 times
    /// width to the power 1.01), and tidal channels were found to keep the same
    /// kind of fixed ratio (Marani and others 2002).
    pub(crate) meander_per_width: f64,
    /// The cross-section of every creek.
    pub(crate) channel: Channel,
}

/// What one kind of tile says about itself. Every field has a reader.
#[derive(Debug)]
pub(crate) struct KindRules {
    /// What the kind is called.
    pub(crate) name: &'static str,
    /// Its two-character code in the text form of a map.
    pub(crate) code: &'static str,
    /// What it costs the path to enter a hex of this kind. For a ground, `None`
    /// means the path never enters it. For a line the path may walk along
    /// (a dike, a lane) it is the cost of walking along or across it. For a water line it is `None` because the
    /// path pays the bank's cost and a bridge on top, and for a pool or open
    /// water it is `None` because the path never enters.
    pub(crate) walk_cost: Option<f64>,
    /// The colour of its regions, lines and pools in the SVG.
    pub(crate) fill: &'static str,
    /// What the kind is to the layout.
    pub(crate) role: Role,
    /// What is drawn over its regions.
    pub(crate) pattern: Option<Pattern>,
    /// The trees that grow in its regions.
    pub(crate) trees: Option<TreeRules>,
    /// The pools that lie in its regions.
    pub(crate) pools: Option<PoolRules>,
    /// The creeks that grow in its regions.
    pub(crate) creeks: Option<CreekRules>,
}
