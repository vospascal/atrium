//! A piece of timber that stands on the map: a fence bay between two posts, a gate, a stile, a bridge.
//! The generator says where each stands (`Pieces::props`); a consumer says how it looks.

/// What a prop is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PropKind {
    /// A square post: the ends and corners of a fence, the posts of a stile, a path junction's marker.
    Post,
    /// Two rails from the post at `from` to the post at `to`, at most `RAIL_BAY_METRES` long.
    RailBay,
    /// Stock wire from the post at `from` to the post at `to`, at most `WIRE_BAY_METRES` long.
    WireBay,
    /// A field gate across a track or a footpath, hung at `from` and shutting at `to`, with its own two
    /// posts. `Prop::open` says whether it stands open.
    Gate,
    /// A stile between the posts at `from` and `to`, its steps either side of the line between them.
    Stile,
    /// A bridge with a handrail each side, from one bank's end at `from` to the other's at `to`,
    /// `Prop::width` wide.
    Bridge,
    /// The same without handrails: a plank over a ditch.
    PlankBridge,
}

impl PropKind {
    pub const ALL: [PropKind; 7] = [
        PropKind::Post,
        PropKind::RailBay,
        PropKind::WireBay,
        PropKind::Gate,
        PropKind::Stile,
        PropKind::Bridge,
        PropKind::PlankBridge,
    ];

    /// Its name, as the tools say it.
    pub fn name(self) -> &'static str {
        match self {
            PropKind::Post => "post",
            PropKind::RailBay => "fence",
            PropKind::WireBay => "wire_fence",
            PropKind::Gate => "gate",
            PropKind::Stile => "stile",
            PropKind::Bridge => "bridge",
            PropKind::PlankBridge => "plank_bridge",
        }
    }
}

/// The longest bay of post and rail, post middle to post middle, in metres: Pascal's module
/// (`docs/sketches/timber-module-sheet.md`); timber post-and-rail stock fencing is set at 1.8 to 3 m.
pub const RAIL_BAY_METRES: f64 = 2.4;

/// The longest bay of wire fence, in metres: intermediate stakes of a stock fence stand 3 to 5 m apart
/// (Forestry Commission, Practice Guide "Forest fencing", <https://cdn.forestresearch.gov.uk/2022/02/fctg002.pdf>).
pub const WIRE_BAY_METRES: f64 = 3.0;

/// The width of a narrow gate on a footpath and of a wide one on a track, post middle to post middle, in
/// metres: a pedestrian gate is 1.0 to 1.2 m and a field gate 3.0 to 3.6 m (Peak District National Park,
/// "Field gates", <https://www.peakdistrict.gov.uk/__data/assets/pdf_file/0023/64643/fieldgates.pdf>).
pub const NARROW_GATE_METRES: f64 = 1.2;
pub const WIDE_GATE_METRES: f64 = 3.2;

/// The opening of a stile, post middle to post middle, in metres: Pascal's stile, a little over the 0.6 to
/// 0.7 m of a narrow stile (North Tyneside Council, "Narrow stile" specification).
pub const STILE_METRES: f64 = 1.0;

/// A prop: what it is and the two places it stands between, metres east and north (the same place for a
/// post).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Prop {
    kind: PropKind,
    from: (f64, f64),
    to: (f64, f64),
    width: f64,
    open: bool,
}

impl Prop {
    pub(crate) fn between(kind: PropKind, from: (f64, f64), to: (f64, f64)) -> Self {
        Self {
            kind,
            from,
            to,
            width: 0.0,
            open: false,
        }
    }

    pub(crate) fn post(at: (f64, f64)) -> Self {
        Self::between(PropKind::Post, at, at)
    }

    pub(crate) fn wide(mut self, width: f64) -> Self {
        self.width = width;
        self
    }

    pub(crate) fn standing_open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    pub fn kind(&self) -> PropKind {
        self.kind
    }

    /// Where it begins, metres east and north.
    pub fn from(&self) -> (f64, f64) {
        self.from
    }

    /// Where it ends, metres east and north.
    pub fn to(&self) -> (f64, f64) {
        self.to
    }

    /// Halfway between its ends: the piece that holds it is the one this is on.
    pub fn middle(&self) -> (f64, f64) {
        (
            (self.from.0 + self.to.0) / 2.0,
            (self.from.1 + self.to.1) / 2.0,
        )
    }

    /// How wide a bridge's deck is, in metres: 0 for anything else.
    pub fn width(&self) -> f64 {
        self.width
    }

    /// Whether a gate stands open.
    pub fn open(&self) -> bool {
        self.open
    }
}
