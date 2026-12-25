//! A bird or an animal of the map as who asks for those near a place gets it: what it is and where, and nothing of how
//! it is drawn.

/// Where one is at a moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Creature {
    /// The species as the birds' and the animals' own lists name it.
    pub species: &'static str,
    /// Its own among its species, the same for as long as it is there.
    pub name: u64,
    /// Metres east and north.
    pub east: f64,
    pub north: f64,
    /// Over the ground of who asks, in metres; an animal stands on it.
    pub height: f64,
}
