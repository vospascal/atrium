//! `map`: what the map is, what it holds, where its waters meet and where its landmarks and timber stand.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::{json, Value};

use super::{read, ToolError};
use crate::control::features::{water_features, NOT_FOUND};
use crate::control::world::World;
use crate::extent;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Arguments {
    #[serde(default = "yes")]
    water_features: bool,
}

fn yes() -> bool {
    true
}

pub(super) fn run(world: &mut dyn World, arguments: Value) -> Result<Value, ToolError> {
    let arguments: Arguments = read(arguments)?;
    let (tiles, counts, rows, columns) = {
        let map = world.map();
        let places = extent::tiles(map);
        let mut counts: BTreeMap<&'static str, usize> = BTreeMap::new();
        for place in &places {
            if let Some(kind) = map.kind(*place) {
                *counts.entry(kind.name()).or_default() += 1;
            }
        }
        let rows = places.iter().map(|place| place.row()).collect::<Vec<_>>();
        let columns = places
            .iter()
            .map(|place| place.column())
            .collect::<Vec<_>>();
        let span = |numbers: &[i32]| {
            numbers.iter().min().zip(numbers.iter().max()).map_or(
                json!(null),
                |(first, last)| json!({"first": first, "last": last}),
            )
        };
        (places.len(), counts, span(&rows), span(&columns))
    };
    let page = extent::page_of(world.map());
    let source = world.source();
    let mut answer = json!({
        "world": world.kind(),
        "size": {"tiles": tiles, "rows": rows, "columns": columns},
        "extent_metres": {"west": page.west, "south": page.south, "east": page.east, "north": page.north},
        "seed": source.seed,
        "file": source.file,
        "blank": source.blank.map(|kind| kind.name()),
        "revision": world.revision(),
        "counts": counts,
        "generated_path": world.map().has_generated_path(),
        "days_since_storm": world.map().days_since_storm(),
        "ways": world.map().ways().iter().map(|way| json!({
            "kind": way.kind().name(),
            "points": way.points(),
        })).collect::<Vec<_>>(),
    });
    answer["animals"] = json!(crate::animals::census(world.pieces()?.pieces()));
    if arguments.water_features {
        let pieces = world.pieces()?;
        let features = water_features(pieces.pieces());
        let mut by_kind: BTreeMap<String, usize> = BTreeMap::new();
        for feature in &features {
            let name = serde_json::to_value(feature.feature).unwrap_or(Value::Null);
            *by_kind
                .entry(name.as_str().unwrap_or("?").to_owned())
                .or_default() += 1;
        }
        answer["water_features"] = json!(features);
        answer["water_feature_counts"] = json!(by_kind);
        answer["not_found"] = json!(NOT_FOUND);
        // what stands drawn from a model, where each stands: what a picture of one is pointed at
        let landmarks: Vec<_> = pieces
            .pieces()
            .fingerprints()
            .flat_map(|(piece, _)| pieces.pieces().landmarks(piece).to_vec())
            .map(|landmark| {
                json!({"kind": landmark.kind().name(), "east": landmark.east(), "north": landmark.north()})
            })
            .collect();
        answer["landmarks"] = json!(landmarks);
        let pieces = pieces.pieces();
        answer["timber"] = crate::control::timber::listed(
            pieces
                .fingerprints()
                .flat_map(|(piece, _)| pieces.props(piece)),
        );
    }
    Ok(answer)
}
