//! Flow: which way the water of each water line runs, recorded on the line.
//! Nothing moves; only the direction (and, from the line's cross-section, a
//! speed) is recorded where a shader and later the sound can read it.
//!
//! One rule for the whole network, not a list of cases (`direction`): the water
//! lines are a graph (`graph`), and every line flows towards its end that is
//! nearer to an outlet along the network, in metres. The graph holds the bodies of
//! standing water as well as the lines: a lake joined to the sea at a mouth is part of
//! the sea's network, and the lakes and ponds a line runs into are passed through,
//! crossing one costs the straight distance. Where the network reaches the sea the sea
//! is the only outlet: inland water runs to it. Where it does not, the outlets are what they
//! were: the network's standing water, else one rim end of its widest kind of line, else one
//! free end, picked from the seed, except that on a map with a sea the candidate nearest it as
//! the crow flies is taken. A map with no sea has the rule it always had. So a stream runs
//! into the lake it reaches, and the lake's river on to the sea, a ditch into the canal that
//! leads there, the creeks of a marsh to the sea, a narrow line into the wide one it joins, and
//! a channel across the whole map runs one way. A line's points are never reordered: the
//! direction is a field of the line (`Flow`).

mod direction;
mod graph;
#[cfg(test)]
mod sea_tests;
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
