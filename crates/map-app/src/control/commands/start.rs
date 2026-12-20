//! `start`: another start map in place of the map, or only what the present one is made from. What is left
//! out stays as the map's start has it, so `{"seed": 2}` is the next map of the same size and coast.

use atrium_tiles::{Coast, Start, TileMap};
use serde::Deserialize;
use serde_json::{json, Value};

use super::{read, ToolError};
use crate::command_line::DEFAULT_START;
use crate::control::world::World;
use crate::requests::{coast_named, MapSource};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Arguments {
    columns: Option<usize>,
    rows: Option<usize>,
    /// The name of a coast (`Coast::name`).
    coast: Option<String>,
    seed: Option<u64>,
    /// Start another map although this one has changes of its own.
    discard: Option<bool>,
}

/// What the map is made from now: its start's size, coast and seed. A map that has no start of its own
/// (opened from one tile) is taken for the default size, the Dutch coast, and the seed it is laid out with.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Present {
    size: (usize, usize),
    coast: Coast,
    seed: u64,
}

impl Present {
    fn of(source: &MapSource) -> Present {
        match source.blank {
            Some(_) => Present {
                size: DEFAULT_START,
                coast: Coast::Dutch,
                seed: source.seed,
            },
            None => Present {
                size: source.start_size,
                coast: source.start.coast(),
                seed: source.seed,
            },
        }
    }

    fn start(&self) -> Result<Start, ToolError> {
        Start::new(self.size.0, self.size.1)
            .map(|start| start.with_coast(self.coast))
            .map_err(|why| ToolError::InvalidParams(why.to_string()))
    }
}

/// The start map to make: what it is made from, as `World::start_again` takes it.
#[derive(Debug, PartialEq)]
struct Made {
    start: Start,
    size: (usize, usize),
    seed: u64,
}

/// What to do: `None` to only read what the map is made from; else the start map to make, its size, and its
/// seed. Refused where the map has changes that another start map would take away and `discard` does not say
/// to. `has_changes` is asked only then, as it lays a start map out.
fn decided(
    arguments: &Arguments,
    present: Present,
    has_changes: impl FnOnce() -> bool,
) -> Result<Option<Made>, ToolError> {
    if arguments.columns.is_none()
        && arguments.rows.is_none()
        && arguments.coast.is_none()
        && arguments.seed.is_none()
    {
        return Ok(None);
    }
    let coast = match &arguments.coast {
        Some(name) => coast_named(name).map_err(ToolError::InvalidParams)?,
        None => present.coast,
    };
    let wanted = Present {
        size: (
            arguments.columns.unwrap_or(present.size.0),
            arguments.rows.unwrap_or(present.size.1),
        ),
        coast,
        seed: arguments.seed.unwrap_or(present.seed),
    };
    let start = wanted.start()?;
    if arguments.discard != Some(true) && has_changes() {
        return Err(ToolError::failed(
            "the map has changes of its own that another start map would take away: give `discard` true to start another anyway",
        ));
    }
    Ok(Some(Made {
        start,
        size: wanted.size,
        seed: wanted.seed,
    }))
}

pub(super) fn run(world: &mut dyn World, arguments: Value) -> Result<Value, ToolError> {
    let arguments: Arguments = read(arguments)?;
    let present = Present::of(world.source());
    let decided = decided(&arguments, present, || {
        present
            .start()
            .is_ok_and(|start| *world.map() != TileMap::started(&start, present.seed))
    })?;
    let outcome = match decided {
        Some(made) => Some(world.start_again(made.start, made.size, made.seed)?),
        None => None,
    };
    let now = Present::of(world.source());
    Ok(json!({
        "columns": now.size.0,
        "rows": now.size.1,
        "coast": now.coast.name(),
        "seed": now.seed,
        "changed": outcome.as_ref().is_some_and(|outcome| outcome.changed),
        "revision": world.revision(),
        "world": world.kind(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PRESENT: Present = Present {
        size: (20, 16),
        coast: Coast::Dutch,
        seed: 1,
    };

    fn decide(value: Value, has_changes: bool) -> Result<Option<Made>, ToolError> {
        decided(&read::<Arguments>(value)?, PRESENT, || has_changes)
    }

    fn cornish(columns: usize, rows: usize) -> Start {
        Start::new(columns, rows)
            .unwrap()
            .with_coast(Coast::Cornish)
    }

    #[test]
    fn with_nothing_asked_it_only_reads_even_where_the_map_has_changes() {
        assert_eq!(decide(json!({}), true).unwrap(), None);
        assert_eq!(decide(json!({"discard": true}), true).unwrap(), None);
    }

    #[test]
    fn what_is_left_out_stays_as_the_present_start_has_it() {
        let made = decide(json!({"seed": 2}), false).unwrap().unwrap();
        assert_eq!(
            made,
            Made {
                start: Start::new(20, 16).unwrap(),
                size: (20, 16),
                seed: 2
            }
        );
        let made = decide(json!({"coast": "cornish", "rows": 30}), false)
            .unwrap()
            .unwrap();
        assert_eq!(
            made,
            Made {
                start: cornish(20, 30),
                size: (20, 30),
                seed: 1
            }
        );
    }

    #[test]
    fn a_map_with_changes_is_refused_unless_the_changes_may_go() {
        let refused = decide(json!({"seed": 2}), true).unwrap_err();
        assert!(
            refused.message().contains("has changes")
                && refused.message().contains("`discard` true"),
            "{}",
            refused.message()
        );
        let made = decide(json!({"seed": 2, "discard": true}), true)
            .unwrap()
            .unwrap();
        assert_eq!(made.seed, 2);
        assert!(decide(json!({"seed": 2, "discard": false}), true).is_err());
    }

    #[test]
    fn the_changes_are_looked_for_only_when_a_start_is_asked_for() {
        let looked = |value: Value| {
            let mut looked = false;
            let _ = decided(&read::<Arguments>(value).unwrap(), PRESENT, || {
                looked = true;
                false
            });
            looked
        };
        assert!(looked(json!({"seed": 2})));
        assert!(!looked(json!({})));
        assert!(!looked(json!({"seed": 2, "discard": true})));
    }

    #[test]
    fn a_start_that_cannot_be_is_an_invalid_argument() {
        for wrong in [
            json!({"columns": 10}),
            json!({"rows": 3}),
            json!({"columns": 1000, "rows": 1000}),
            json!({"coast": "atlantis"}),
            json!({"columns": -1}),
            json!({"seed": "two"}),
            json!({"width": 30}),
        ] {
            assert!(
                matches!(
                    decide(wrong.clone(), false),
                    Err(ToolError::InvalidParams(_))
                ),
                "{wrong}"
            );
        }
    }

    #[test]
    fn a_map_with_no_start_is_taken_for_the_default_dutch_one() {
        let source = MapSource {
            start: Start::new(44, 36).unwrap().with_coast(Coast::Chalk),
            start_size: (44, 36),
            seed: 5,
            file: None,
            blank: Some(atrium_tiles::TileKind::Wood),
        };
        let present = Present::of(&source);
        assert_eq!(
            (present.size, present.coast, present.seed),
            (DEFAULT_START, Coast::Dutch, 5)
        );
        let made = MapSource {
            blank: None,
            ..source
        };
        let present = Present::of(&made);
        assert_eq!(
            (present.size, present.coast, present.seed),
            ((44, 36), Coast::Chalk, 5)
        );
    }
}
