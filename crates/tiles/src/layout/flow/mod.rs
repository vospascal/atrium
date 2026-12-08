//! Flow: which way the water of each water line runs, recorded on the line.
//! Nothing moves; only the direction (and, from the line's cross-section, a
//! speed) is recorded where a shader and later the sound can read it.
//!
//! One rule for the whole network, not a list of cases (`direction`): the water
//! lines are a graph (`graph`), and every line flows towards its end that is
//! nearer to an outlet along the network, in metres. The outlets are where the
//! network meets standing water (open water, a pond): every node at it. A network
//! that touches none has exactly one outlet: a rim end of its widest kind of line
//! (the next widest if no line of the widest kind ends on the rim), picked from
//! the seed when there are several, and failing any rim end, one of its free ends
//! picked from the seed. Standing water is where water really ends; the rim is only
//! where the map stops, so only one rim end, the main channel's, may stand in for
//! it. So a stream runs into the lake it reaches, a ditch into the canal that
//! leads to the lake, the creeks of a marsh to the sea, a narrow line into the
//! wide one it joins, and a channel across the whole map runs one way. A line's
//! points are never reordered: the direction is a field of the line (`Flow`).

mod direction;
mod graph;
#[cfg(test)]
mod tests;

use crate::hex::Hex;
use crate::layout::{Chain, Line, Pool, Region};

/// Decides the flow of every water line of `lines` and records it on them.
pub(super) fn decide(
    lines: &mut [Line],
    regions: &[Region],
    chains: &[Chain],
    ponds: &[Pool],
    hexes: &[Hex],
    seed: u64,
) {
    let around = graph::Around {
        regions,
        chains,
        ponds,
        hexes,
    };
    let network = graph::build(lines, &around);
    let flows = direction::decide(&network, seed);
    for (line, flow) in lines.iter_mut().zip(flows) {
        // A ring of water has no ends and so no outlet: it runs the way its points do.
        line.flow = flow.or_else(|| {
            line.family
                .is_water()
                .then_some(crate::layout::Flow::Forward)
        });
    }
}
