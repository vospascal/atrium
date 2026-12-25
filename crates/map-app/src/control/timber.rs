//! The fences, gates, stiles and bridges as the tools say them: `map` lists them, a fence's bays joined into
//! its runs, and `probe` names the one at a point. Pure over the generator's pieces.

use std::collections::HashMap;

use atrium_tiles::{Piece, Pieces, Prop, PropKind};
use serde::Serialize;
use serde_json::{json, Value};

/// How near a point must be to a prop, in metres, to be at it.
const AT: f64 = 1.0;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PropProbe {
    /// `PropKind::name`.
    pub kind: &'static str,
    pub from: [f64; 2],
    pub to: [f64; 2],
    /// From the point to the prop, in metres; 0 on a bridge's deck.
    pub metres_away: f64,
}

/// How far `at` is from the prop: from its post, or from the line it runs along, less half a bridge's width.
fn away(prop: &Prop, at: (f64, f64)) -> f64 {
    let (from, to) = (prop.from(), prop.to());
    let way = (to.0 - from.0, to.1 - from.1);
    let length = way.0 * way.0 + way.1 * way.1;
    let along = if length > 0.0 {
        (((at.0 - from.0) * way.0 + (at.1 - from.1) * way.1) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let off = (at.0 - from.0 - way.0 * along).hypot(at.1 - from.1 - way.1 * along);
    (off - prop.width() / 2.0).max(0.0)
}

/// The prop nearest `at` and within `AT` of it, of `props`; a post gives way to what ends on it.
pub fn nearest<'a>(props: impl Iterator<Item = &'a Prop>, at: (f64, f64)) -> Option<PropProbe> {
    props
        .map(|prop| (away(prop, at), prop.kind() == PropKind::Post, prop))
        .filter(|(distance, ..)| *distance <= AT)
        .min_by(|one, other| {
            // a post counts as there when it is nearer than what ends on it by more than its own size
            let weighed =
                |(distance, post, _): &(f64, bool, &Prop)| distance + if *post { 0.1 } else { 0.0 };
            weighed(one).total_cmp(&weighed(other))
        })
        .map(|(distance, _, prop)| PropProbe {
            kind: prop.kind().name(),
            from: prop.from().into(),
            to: prop.to().into(),
            metres_away: distance,
        })
}

/// The prop at `east`, `north`: a chunk holds what begins on it, so its neighbours are asked too.
pub fn prop_at(pieces: &Pieces, east: f64, north: f64) -> Option<PropProbe> {
    let middle = Piece::at(east, north);
    let around = (-1..=1).flat_map(|row| {
        (-1..=1).map(move |column| Piece::new(middle.column() + column, middle.row() + row))
    });
    nearest(around.flat_map(|piece| pieces.props(piece)), (east, north))
}

/// A run of a fence: bays of one kind joined end to end.
#[derive(Debug, PartialEq, Serialize)]
struct Run {
    kind: &'static str,
    from: [f64; 2],
    /// The middle of its middle bay: where to look at it.
    at: [f64; 2],
    to: [f64; 2],
    bays: usize,
    metres: f64,
}

type End = (u64, u64);

fn end((east, north): (f64, f64)) -> End {
    (east.to_bits(), north.to_bits())
}

/// The bays of `props` joined into runs; a run ends where no bay, or more than one, goes on.
fn runs(props: &[&Prop]) -> Vec<Run> {
    let bays: Vec<&Prop> = props
        .iter()
        .copied()
        .filter(|prop| matches!(prop.kind(), PropKind::RailBay | PropKind::WireBay))
        .collect();
    let mut at_end: HashMap<(PropKind, End), Vec<usize>> = HashMap::new();
    for (place, bay) in bays.iter().enumerate() {
        for point in [bay.from(), bay.to()] {
            at_end
                .entry((bay.kind(), end(point)))
                .or_default()
                .push(place);
        }
    }
    let mut walked = vec![false; bays.len()];
    let mut found = Vec::new();
    // first from the ends of runs, then what is left goes round and round
    for from_an_end in [true, false] {
        for first in 0..bays.len() {
            let kind = bays[first].kind();
            let open = |point| at_end[&(kind, end(point))].len() != 2;
            let start = if open(bays[first].from()) {
                bays[first].from()
            } else if open(bays[first].to()) {
                bays[first].to()
            } else if from_an_end {
                continue;
            } else {
                bays[first].from()
            };
            if walked[first] {
                continue;
            }
            let (mut here, mut bay, mut along) = (start, first, Vec::new());
            loop {
                walked[bay] = true;
                let (one, other) = (bays[bay].from(), bays[bay].to());
                let next = if end(one) == end(here) { other } else { one };
                along.push((here, next));
                here = next;
                let met = &at_end[&(kind, end(here))];
                match met.iter().copied().find(|&place| !walked[place]) {
                    Some(place) if met.len() == 2 => bay = place,
                    _ => break,
                }
            }
            let (middle_from, middle_to) = along[along.len() / 2];
            found.push(Run {
                kind: kind.name(),
                from: start.into(),
                at: [
                    (middle_from.0 + middle_to.0) / 2.0,
                    (middle_from.1 + middle_to.1) / 2.0,
                ],
                to: here.into(),
                bays: along.len(),
                metres: along
                    .iter()
                    .map(|(one, other)| (other.0 - one.0).hypot(other.1 - one.1))
                    .sum(),
            });
        }
    }
    found
}

/// What `map` says of the timber.
pub fn listed<'a>(props: impl Iterator<Item = &'a Prop>) -> Value {
    let props: Vec<&Prop> = props.collect();
    let ends: std::collections::HashSet<End> = props
        .iter()
        .filter(|prop| prop.kind() != PropKind::Post)
        .flat_map(|prop| [end(prop.from()), end(prop.to())])
        .collect();
    let of = |kinds: &'static [PropKind]| {
        props
            .iter()
            .filter(move |prop| kinds.contains(&prop.kind()))
    };
    let middle = |prop: &Prop| json!({"east": prop.middle().0, "north": prop.middle().1});
    json!({
        "fences": runs(&props),
        "gates": of(&[PropKind::Gate])
            .map(|gate| {
                let mut said = middle(gate);
                said["open"] = json!(gate.open());
                said["metres"] = json!((gate.to().0 - gate.from().0).hypot(gate.to().1 - gate.from().1));
                said
            })
            .collect::<Vec<_>>(),
        "stiles": of(&[PropKind::Stile]).map(|stile| middle(stile)).collect::<Vec<_>>(),
        "bridges": of(&[PropKind::Bridge, PropKind::PlankBridge])
            .map(|bridge| json!({
                "kind": bridge.kind().name(),
                "from": <[f64; 2]>::from(bridge.from()),
                "to": <[f64; 2]>::from(bridge.to()),
                "metres": (bridge.to().0 - bridge.from().0).hypot(bridge.to().1 - bridge.from().1),
                "width": bridge.width(),
            }))
            .collect::<Vec<_>>(),
        // the posts that stand alone, where paths meet
        "posts": of(&[PropKind::Post])
            .filter(|post| !ends.contains(&end(post.from())))
            .map(|post| middle(post))
            .collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod tests {
    use atrium_tiles::{Coast, Layout, Start, TileMap};

    use super::*;

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn a_fences_bays_are_joined_into_runs_and_each_of_them_is_named_at_its_middle() {
        let start = Start::new(30, 26)
            .expect("a size the start allows")
            .with_coast(Coast::Cornish);
        let pieces = Layout::new(&TileMap::started(&start, 1), 1).pieces();
        let props: Vec<Prop> = pieces
            .fingerprints()
            .flat_map(|(piece, _)| pieces.props(piece).to_vec())
            .collect();
        let refs: Vec<&Prop> = props.iter().collect();
        let found = runs(&refs);
        let bays = props
            .iter()
            .filter(|prop| matches!(prop.kind(), PropKind::RailBay | PropKind::WireBay));
        assert_eq!(
            found.iter().map(|run| run.bays).sum::<usize>(),
            bays.count()
        );
        assert!(found.len() * 2 < found.iter().map(|run| run.bays).sum::<usize>());
        for run in &found {
            let said = prop_at(&pieces, run.at[0], run.at[1]).expect("a fence where it was listed");
            assert!(said.metres_away < 0.01, "{said:?}");
        }
        assert!(prop_at(&pieces, -500.0, 500.0).is_none());
    }
}
