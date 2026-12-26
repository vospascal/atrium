//! What lies past the map's edge, seen from eye height: the land and the sea go on. From above the map is a slab on
//! its paper; walking, the edge of the slab against the sky's haze was a line round the world (Pascal, 2026-12-13),
//! and one flat tone past it a green sea under every horizon.
//!
//! What stands past a side goes on from what stands along it (`land.rs`): its kinds as fields and woods, the coast in
//! its own line (`shore.rs`, `coast.rs`), the hills of the country its kinds are of (`country.rs`: a polder gets
//! none), and trees and villages, which are all there is over a flat horizon (`stands.rs`). All of it is a function of
//! the map's seed, its rim and the heights there, and is at its real size and distance: how pale a ridge is is the
//! air's doing (`passes.wgsl`), and nothing here knows of haze.
//!
//! It is one mesh that stays on the graphics card, so a frame costs its drawing only.

mod coast;
mod country;
mod ground;
mod land;
mod mesh;
mod noise;
mod outline;
mod shore;
mod stands;
#[cfg(test)]
mod tests;

use crate::rim::Side;
use country::Country;
use land::Land;
use mesh::Mesh;
use outline::Outline;

pub use mesh::FarVertex;

/// The colours that are the look's (`frame.look`): the sea past the map (`surroundings_sea`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tones {
    pub sea: [f64; 3],
}

/// How high the map's own surface stands at a point, east and north; none off the map.
pub type Surface<'a> = &'a dyn Fn(f64, f64) -> Option<f64>;

/// The triangles past the map's edge, for the outline `sides` over the `surface` of the map of `seed`.
pub fn triangles(sides: &[Side], surface: Surface, seed: u64, tones: Tones) -> Vec<FarVertex> {
    let Some(outline) = Outline::of(sides, surface) else {
        return Vec::new();
    };
    let land = Land::new(outline, Country::of(sides), seed);
    let grid = ground::Grid::of(&land);
    let mut mesh = Mesh::default();
    ground::strip(
        &mut mesh,
        sides,
        |side| outer(side, sides),
        surface,
        &land,
        &grid,
        tones,
    );
    ground::cells(&mut mesh, &land, &grid, tones);
    coast::strips(&mut mesh, &land);
    stands::woods(&mut mesh, &land, &grid);
    stands::rows(&mut mesh, &land, &grid);
    stands::villages(&mut mesh, &land);
    mesh.vertices
}

/// Whether a side is on the outside of the map: the way from its middle straight out of its tile crosses no
/// other side. A side runs from one corner of its tile to the next counter-clockwise (`rim::of`), so out of
/// the tile is to its right. A side of a hole fails, as every way out from inside the map crosses its outline.
fn outer(side: &Side, sides: &[Side]) -> bool {
    let start = (
        (side.from.0 + side.to.0) / 2.0,
        (side.from.1 + side.to.1) / 2.0,
    );
    let along = (side.to.0 - side.from.0, side.to.1 - side.from.1);
    let length = along.0.hypot(along.1).max(1e-9);
    let end = (
        start.0 + along.1 / length * 1e6,
        start.1 - along.0 / length * 1e6,
    );
    !sides
        .iter()
        .filter(|other| !std::ptr::eq(*other, side))
        .any(|other| crosses(start, end, other.from, other.to))
}

/// Whether the segments `a`–`b` and `c`–`d` cross, touching at an end not counted.
fn crosses(a: (f64, f64), b: (f64, f64), c: (f64, f64), d: (f64, f64)) -> bool {
    let turn = |p: (f64, f64), q: (f64, f64), r: (f64, f64)| {
        (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0)
    };
    let (one, two) = (turn(a, b, c), turn(a, b, d));
    let (three, four) = (turn(c, d, a), turn(c, d, b));
    one * two < 0.0 && three * four < 0.0
}
