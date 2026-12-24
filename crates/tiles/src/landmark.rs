//! A thing that stands on the map and is drawn from a model of its own: a beach post, the lighthouse.
//! The generator says where each stands (`Pieces::landmarks`); a consumer says how it looks.

use crate::kinds::TIDE_RANGE_METRES;

/// What a landmark is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum LandmarkKind {
    /// A beach post (strandpaal): one about every 250 m along a sandy beach, up from the high-water line.
    BeachPost,
    /// The lighthouse: one on a map at most, on the highest ground behind a sandy beach.
    Lighthouse,
    /// The offshore lighthouse: one on a map at most, out at sea off a sandy beach, on a heap of stones
    /// that is part of the sea's bed (`Mound`).
    OffshoreLighthouse,
    /// A round bale of straw, lying on a harvested field, its flat ends across the windrow it was rolled from.
    RoundBale,
    /// `GROYNE_SECTION_METRES` of a groyne of wooden poles (paalhoofd), two rows of them along its way, standing
    /// on the beach and the sea's bed out from the high-water line (`Landmark::bed`).
    GroynePoles,
    /// `GROYNE_SECTION_METRES` of a groyne of stones: the heap of boulders on its crest, which stands just under
    /// high water all along it (`Landmark::bed`).
    GroyneStones,
    /// One fall's debris at the foot of a chalk cliff, some years old: 18 angular blocks of 0.5 to 3 m in a fan 12 m
    /// across and 8 m out, its model's `-x` side to the cliff (`Landmark::turn` points its `+x` out to sea). It
    /// stands on the foot or the sea's bed under it (`Landmark::bed`), where the generator puts one
    /// (`layout/height/blocks.rs`).
    ChalkBlocks,
    /// A few lone blocks of chalk, and a heap of boulders of slate, under a cliff behind a sand beach
    /// (`layout/height/wall_rocks.rs`), turned and put on the ground as `ChalkBlocks` are.
    ChalkSingles,
    SlateBoulders,
}

/// How long the stretch of a groyne of poles is that one landmark stands for, in metres: a groyne 200 m long is
/// twenty of them, so its foot follows the bed as it falls away out to sea.
pub const GROYNE_SECTION_METRES: f64 = 10.0;

impl LandmarkKind {
    pub const ALL: [LandmarkKind; 9] = [
        LandmarkKind::BeachPost,
        LandmarkKind::Lighthouse,
        LandmarkKind::OffshoreLighthouse,
        LandmarkKind::RoundBale,
        LandmarkKind::GroynePoles,
        LandmarkKind::GroyneStones,
        LandmarkKind::ChalkBlocks,
        LandmarkKind::ChalkSingles,
        LandmarkKind::SlateBoulders,
    ];

    /// Its name, as the tools say it.
    pub fn name(self) -> &'static str {
        match self {
            LandmarkKind::BeachPost => "beach_post",
            LandmarkKind::Lighthouse => "lighthouse",
            LandmarkKind::OffshoreLighthouse => "offshore_lighthouse",
            LandmarkKind::RoundBale => "round_bale",
            LandmarkKind::GroynePoles => "groyne_poles",
            LandmarkKind::GroyneStones => "groyne_stones",
            LandmarkKind::ChalkBlocks => "chalk_blocks",
            LandmarkKind::ChalkSingles => "chalk_singles",
            LandmarkKind::SlateBoulders => "slate_boulders",
        }
    }
}

/// A landmark, where its foot is, metres east and north, and how far it is turned.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Landmark {
    kind: LandmarkKind,
    east: f64,
    north: f64,
    turn: f64,
    bed: Option<Bed>,
}

/// The ground a landmark stands on where the generator says it (`Landmark::bed`): its height over high water
/// under the landmark's middle, and how much it rises for each metre on along the way the landmark is turned, so a
/// long landmark's foot follows it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bed {
    pub level: f64,
    pub rise: f64,
}

impl Bed {
    /// Its height `along` metres on from the landmark's middle the way the landmark is turned.
    pub fn at(&self, along: f64) -> f64 {
        self.level + self.rise * along
    }
}

impl Landmark {
    pub(crate) fn turned(kind: LandmarkKind, east: f64, north: f64, turn: f64) -> Landmark {
        Landmark {
            kind,
            east,
            north,
            turn,
            bed: None,
        }
    }

    /// A landmark standing on the ground the generator has at its place, whether the beach or the sea's bed.
    pub(crate) fn on_the_bed(kind: LandmarkKind, at: (f64, f64), turn: f64, bed: Bed) -> Landmark {
        Landmark {
            bed: Some(bed),
            ..Landmark::turned(kind, at.0, at.1, turn)
        }
    }

    /// The ground it stands on, where it stands on the generator's ground or bed rather than on the drawn ground:
    /// the map app draws the sea as a sheet at high water's level with the bed painted on it, so in the sea the
    /// drawn ground is not where its foot is.
    pub fn bed(&self) -> Option<Bed> {
        self.bed
    }

    /// How far it is turned from how its model stands, counter-clockwise seen from above, in radians: a round
    /// bale's model lies with its axis east-west, so this is which way its axis is.
    pub fn turn(&self) -> f64 {
        self.turn
    }

    pub fn kind(&self) -> LandmarkKind {
        self.kind
    }

    pub fn east(&self) -> f64 {
        self.east
    }

    pub fn north(&self) -> f64 {
        self.north
    }
}

impl LandmarkKind {
    /// The mound of the sea's bed a kind stands on, if it stands in the water (`Mound`): the generator
    /// raises the bed to it under every landmark of the kind, so the water knows the landmark is there.
    pub fn mound(self) -> Option<Mound> {
        match self {
            LandmarkKind::BeachPost
            | LandmarkKind::Lighthouse
            | LandmarkKind::RoundBale
            | LandmarkKind::GroynePoles
            | LandmarkKind::GroyneStones
            | LandmarkKind::ChalkBlocks
            | LandmarkKind::ChalkSingles
            | LandmarkKind::SlateBoulders => None,
            LandmarkKind::OffshoreLighthouse => Some(OFFSHORE_LIGHTHOUSE_MOUND),
        }
    }
}

/// The mound of the sea's bed a landmark standing in the water stands on: a heap of stones laid round its
/// foot against the sea's scour, flat on top over its foot and an apron round it, its side sloping down
/// to below any bed of the map. Part of the bed, so the water is shallow over it, the waves break on it
/// and the current goes round it; the landmark's model has the stones on its top (`scripts/optimize-model.py`,
/// `stones`), with the same numbers. All in metres; heights over high water.
///
/// The top stands just under high water, so the stones on it stand out of the water at every tide: the map
/// app draws the sea as a sheet at high water's level with its bed painted on it, and hides whatever of a
/// model is under the sheet. A new kind that stands in the water is a `Mound` here, a place for it in the
/// generator (as `layout/height` finds the offshore lighthouse's), and its model made with `stones`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mound {
    /// Where the landmark's foot is, over high water: the model stands on it, whatever the bed.
    pub foot_level: f64,
    /// The radius of the landmark's foot.
    pub foot_radius: f64,
    /// How high the mound's top is over the foot.
    pub over: f64,
    /// How far the top reaches past the foot's rim.
    pub apron: f64,
    /// The side's slope, metres down for a metre out.
    pub slope: f64,
}

impl Mound {
    /// How high the mound's face stands `distance` metres from the landmark's middle, over high water.
    pub fn height(&self, distance: f64) -> f64 {
        self.foot_level + self.over
            - (distance - self.foot_radius - self.apron).max(0.0) * self.slope
    }

    /// How far from the middle the mound reaches down to a bed `depth` metres under high water.
    pub fn reach(&self, depth: f64) -> f64 {
        self.foot_radius + self.apron + (self.foot_level + self.over + depth).max(0.0) / self.slope
    }
}

/// The offshore lighthouse's mound. Its foot stands at low water: the Roter Sand's top is about 31 m over
/// low water (ingenieur.de, 2025), and the foot of its tower is where the sea is at low tide in
/// photographs. Pascal's model is 0.82 across for 1.9 high, so its foot is 13.4 m across at 31 m. The heap
/// by eye: its top 0.1 m under high water, an apron of 4 m (Pascal: "it is standing on top of stones",
/// with a photograph of the Roter Sand), its side one in one, about the steepest loose stones lie.
const OFFSHORE_LIGHTHOUSE_MOUND: Mound = Mound {
    foot_level: -TIDE_RANGE_METRES,
    foot_radius: 6.7,
    over: 1.3,
    apron: 4.0,
    slope: 1.0,
};
