//! What goes in and what comes out.

/// Where the listener is: metres east and north on the map's grid (`Place::at`), and the height
/// of the ears above the ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Listener {
    pub east: f64,
    pub north: f64,
    pub height: f64,
}

/// The wind: its speed at 10 m, and the compass bearing it comes from (clockwise from north).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Air {
    pub wind_speed: f64,
    pub wind_from_degrees: f64,
}

/// The sea: the significant wave height at the shore, in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sea {
    pub significant_wave_height: f64,
}

/// What a bed is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BedKind {
    Surf,
    /// The wind in the grass, the crops and the heath round about.
    Wind,
    /// The wind in the trees of one wood.
    Wood,
    /// The wind in one reed bed.
    Reeds,
    /// Running water.
    Stream,
}

/// A sound that arrives from a stretch of bearing, as the listener gets it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bed {
    pub kind: BedKind,
    /// The compass bearing the sound comes from, at its loudest middle. 0 to 360.
    pub bearing_degrees: f64,
    /// The stretch of bearing it arrives from, 10 to 360 (360 is all round).
    pub width_degrees: f64,
    /// To its nearest part, in metres; 0 for all round.
    pub distance_metres: f64,
    /// A-weighted equivalent level at the listener, in dB SPL.
    pub level_db_spl: f64,
}

/// The nearest place of one kind that a bed can come from, heard or not.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Nearest {
    pub kind: BedKind,
    /// The compass bearing to it, 0 to 360.
    pub bearing_degrees: f64,
    /// To its nearest part, in metres; 0 inside it.
    pub distance_metres: f64,
}
