//! A step of a session, read from JSON: a command, a query, or time moving on.
//!
//! The command line's `--cmd`, `--query` and `--script` and the control
//! channel's `engine.script` read steps the same way, so what one accepts the
//! other accepts. A step is one object:
//!
//! ```json
//! {"command": "sound.level", "params": {"sound": "frogs", "level_db": 50}}
//! {"query": "scene.describe"}
//! {"advance": 10}
//! ```

use serde_json::{json, Map, Value};

use crate::catalog::{list_commands, list_queries};
use crate::command::Command;
use crate::query::Query;

/// One step of a session.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    Command(Command),
    Query(Query),
    /// Time moves on this many seconds. Only a session stepped by hand can
    /// do it: a session on the sound device plays in real time by itself.
    Advance {
        seconds: f64,
    },
}

impl Step {
    /// A command by its id and parameters, as the command line writes one.
    pub fn command(id: &str, params: Option<Value>) -> Result<Self, String> {
        read_tagged("command", id, params).map(Self::Command)
    }

    /// A query by its id and parameters.
    pub fn query(id: &str, params: Option<Value>) -> Result<Self, String> {
        read_tagged("query", id, params).map(Self::Query)
    }

    /// One step written as an object: a `command` or a `query` with its
    /// `params`, or an `advance` of some seconds standing alone.
    pub fn from_json(step: Value) -> Result<Self, String> {
        let Value::Object(mut object) = step else {
            return Err("a step is a JSON object".into());
        };
        if let Some(seconds) = object.remove("advance") {
            if !object.is_empty() {
                return Err("an advance stands alone: {\"advance\": seconds}".into());
            }
            let seconds = seconds
                .as_f64()
                .filter(|seconds| seconds.is_finite() && *seconds >= 0.0)
                .ok_or("advance is a number of seconds, 0 or more")?;
            return Ok(Self::Advance { seconds });
        }
        let (tag, id) = ["command", "query"]
            .into_iter()
            .find_map(|tag| Some((tag, object.get(tag)?.as_str()?.to_owned())))
            .ok_or("a step has a \"command\", a \"query\" or an \"advance\"")?;
        let params = object.remove("params");
        if let Some(other) = object
            .keys()
            .find(|key| !matches!(key.as_str(), "command" | "query"))
        {
            return Err(format!("`{other}` is not part of a step"));
        }
        match tag {
            "command" => Self::command(&id, params),
            _ => Self::query(&id, params),
        }
    }
}

/// A `T` (a command or a query, tagged `tag`) of this id and these
/// parameters. A step with no parameters, or an empty object for them, is
/// read as it is written or without, whichever the variant takes.
fn read_tagged<T: serde::de::DeserializeOwned>(
    tag: &str,
    id: &str,
    params: Option<Value>,
) -> Result<T, String> {
    let mut whole = Map::new();
    whole.insert(tag.to_owned(), json!(id));
    let empty = match &params {
        None | Some(Value::Null) => true,
        Some(Value::Object(fields)) => fields.is_empty(),
        Some(_) => false,
    };
    if let Some(params) = params {
        whole.insert("params".to_owned(), params);
    }
    let error = match serde_json::from_value::<T>(Value::Object(whole)) {
        Ok(read) => return Ok(read),
        Err(error) => error,
    };
    if empty {
        let mut bare = Map::new();
        bare.insert(tag.to_owned(), json!(id));
        if let Ok(read) = serde_json::from_value::<T>(Value::Object(bare)) {
            return Ok(read);
        }
    }
    let known = match tag {
        "command" => list_commands().iter().any(|command| command.id == id),
        _ => list_queries().iter().any(|query| query.id == id),
    };
    Err(if known {
        format!(
            "the parameters of `{id}` are not right: {error}; `atrium-cli describe {id}` \
             and the control channel's `engine.commands` show them"
        )
    } else {
        let what = if tag == "command" { "command" } else { "query" };
        format!(
            "there is no {what} `{id}`; `atrium-cli commands {}` and the control channel's \
             `engine.commands` list those like it",
            id.split('.').next().unwrap_or(id)
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_is_its_id_and_its_json() {
        assert_eq!(
            Step::command(
                "sound.level",
                Some(json!({"sound": "frogs", "level_db": 50}))
            ),
            Ok(Step::Command(Command::SoundLevel {
                sound: "frogs".into(),
                level_db: 50.0
            }))
        );
        // A command with no parameters takes `params` absent, null or empty.
        for params in [None, Some(Value::Null), Some(json!({}))] {
            assert_eq!(
                Step::command("lab.replay", params),
                Ok(Step::Command(Command::LabReplay))
            );
        }
        // One that needs them still refuses their absence, naming where to look.
        let missing = Step::command("sound.level", Some(json!({"sound": "frogs"})))
            .expect_err("a missing field");
        assert!(missing.contains("describe sound.level"), "{missing}");
        let unknown = Step::command("no.such", None).expect_err("an unknown id");
        assert!(unknown.contains("no command `no.such`"), "{unknown}");
    }

    #[test]
    fn a_step_is_a_command_a_query_or_time() {
        assert_eq!(
            Step::from_json(json!({"advance": 0.5})),
            Ok(Step::Advance { seconds: 0.5 })
        );
        assert_eq!(
            Step::from_json(json!({"query": "scene.describe"})),
            Ok(Step::Query(Query::SceneDescribe))
        );
        assert_eq!(
            Step::from_json(json!({"command": "lab.replay"})),
            Ok(Step::Command(Command::LabReplay))
        );
        for wrong in [
            json!({"advance": -1}),
            json!({"advance": "soon"}),
            json!({"advance": 1, "query": "scene.describe"}),
            json!({"command": "lab.replay", "extra": 1}),
            json!({}),
            json!([1]),
        ] {
            assert!(Step::from_json(wrong.clone()).is_err(), "{wrong}");
        }
    }
}
