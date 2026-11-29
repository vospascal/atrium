//! The steps of a run, read from the command line and from script files into
//! the commands and queries the session takes.

use std::path::Path;

use atrium_session::{list_commands, list_queries, Command, Query};
use serde_json::{json, Map, Value};

use super::arguments::StepText;

/// One step of a run.
#[derive(Debug, PartialEq)]
pub(super) enum Step {
    Command(Command),
    Query(Query),
    /// Time moves on this many frames.
    Advance {
        frames: usize,
    },
}

/// A step that is not understood, by its place among the steps (from 1).
#[derive(Debug, PartialEq)]
pub(super) struct Misread {
    pub(super) step: usize,
    pub(super) reason: String,
}

/// Every step the command line names, scripts opened in place, with time
/// counted in frames at `sample_rate`. Nothing is run: a step that cannot be
/// read is found before the first one is taken.
pub(super) fn read_steps(texts: &[StepText], sample_rate: u32) -> Result<Vec<Step>, Misread> {
    let mut steps = Vec::new();
    for text in texts {
        let misread = |reason: String| Misread {
            step: steps.len() + 1,
            reason,
        };
        match text {
            StepText::Command(text) => {
                let command = read_command(text).map_err(misread)?;
                steps.push(Step::Command(command));
            }
            StepText::Query(text) => {
                let query = read_query(text).map_err(misread)?;
                steps.push(Step::Query(query));
            }
            StepText::Script(path) => {
                let first = steps.len();
                read_script(path, sample_rate, &mut steps).map_err(|reason| Misread {
                    // The step in the script that was misread is its own.
                    step: first + 1 + reason.0,
                    reason: reason.1,
                })?;
            }
        }
    }
    Ok(steps)
}

/// `id` or `id={json params}` as a command.
fn read_command(text: &str) -> Result<Command, String> {
    let (id, params) = split_step(text)?;
    typed("command", id, params)
}

/// `id` or `id={json params}` as a query.
fn read_query(text: &str) -> Result<Query, String> {
    let (id, params) = split_step(text)?;
    typed("query", id, params)
}

/// The id and the JSON parameters, if any, of `id={json}`.
fn split_step(text: &str) -> Result<(&str, Option<Value>), String> {
    let (id, params) = match text.split_once('=') {
        Some((id, params)) => (id.trim(), Some(params)),
        None => (text.trim(), None),
    };
    if id.is_empty() {
        return Err(format!("`{text}` names no id: write id or id={{json}}"));
    }
    let params = params
        .map(|params| {
            serde_json::from_str(params)
                .map_err(|error| format!("the parameters of `{id}` are not JSON: {error}"))
        })
        .transpose()?;
    Ok((id, params))
}

/// A `T` (a command or a query, tagged `tag`) of this id and these
/// parameters. A step with no parameters, or an empty object for them, is
/// read as it is written or without, whichever the variant takes.
fn typed<T: serde::de::DeserializeOwned>(
    tag: &str,
    id: &str,
    params: Option<Value>,
) -> Result<T, String> {
    let mut whole = Map::new();
    whole.insert(tag.to_owned(), json!(id));
    let empty = match &params {
        None => true,
        Some(Value::Null) => true,
        Some(Value::Object(fields)) => fields.is_empty(),
        Some(_) => false,
    };
    if let Some(params) = params.clone() {
        whole.insert("params".to_owned(), params);
    }
    let first = serde_json::from_value::<T>(Value::Object(whole));
    let error = match first {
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
        format!("the parameters of `{id}` are not right: {error}; `atrium-cli describe {id}` shows them")
    } else {
        let what = if tag == "command" { "command" } else { "query" };
        format!(
            "there is no {what} `{id}`; `atrium-cli commands {}` lists those like it",
            id.split('.').next().unwrap_or(id)
        )
    })
}

/// The steps of the JSON lines file `path`, appended to `steps`. An error
/// carries the line's place among the script's steps as well as its words.
fn read_script(
    path: &Path,
    sample_rate: u32,
    steps: &mut Vec<Step>,
) -> Result<(), (usize, String)> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| (0, format!("{}: {error}", path.display())))?;
    let mut read = 0;
    for (index, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let at = |reason: String| {
            (
                read,
                format!("{} line {}: {reason}", path.display(), index + 1),
            )
        };
        let object: Map<String, Value> = serde_json::from_str(line)
            .map_err(|error| at(format!("not a JSON object: {error}")))?;
        let step = read_script_step(object, sample_rate).map_err(at)?;
        steps.push(step);
        read += 1;
    }
    Ok(())
}

/// One line of a script: a command, a query or an advance.
fn read_script_step(mut object: Map<String, Value>, sample_rate: u32) -> Result<Step, String> {
    if let Some(seconds) = object.remove("advance") {
        if !object.is_empty() {
            return Err("an advance stands alone: {\"advance\": seconds}".into());
        }
        let seconds = seconds
            .as_f64()
            .filter(|seconds| seconds.is_finite() && *seconds >= 0.0)
            .ok_or("advance is a number of seconds, 0 or more")?;
        return Ok(Step::Advance {
            frames: (seconds * sample_rate as f64).round() as usize,
        });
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
        "command" => typed("command", &id, params).map(Step::Command),
        _ => typed("query", &id, params).map(Step::Query),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn commands(texts: &[&str]) -> Result<Vec<Step>, Misread> {
        let texts: Vec<StepText> = texts
            .iter()
            .map(|text| StepText::Command((*text).to_owned()))
            .collect();
        read_steps(&texts, 48_000)
    }

    #[test]
    fn a_command_is_its_id_and_its_json() {
        let read = commands(&[
            r#"sound.level={"sound":"frogs","level_db":50}"#,
            "lab.replay",
            "lab.replay={}",
            r#"transport.pause={"paused":true}"#,
        ])
        .expect("reads");
        assert_eq!(
            read,
            [
                Step::Command(Command::SoundLevel {
                    sound: "frogs".into(),
                    level_db: 50.0
                }),
                Step::Command(Command::LabReplay),
                Step::Command(Command::LabReplay),
                Step::Command(Command::TransportPause { paused: true }),
            ]
        );
    }

    #[test]
    fn a_step_that_is_not_understood_says_which_and_why() {
        let wrong = commands(&["lab.replay", "no.such"]).expect_err("an unknown id");
        assert_eq!(wrong.step, 2);
        assert!(
            wrong.reason.contains("no command `no.such`"),
            "{}",
            wrong.reason
        );
        let wrong = commands(&[r#"sound.level={"sound":"frogs"}"#]).expect_err("a missing field");
        assert!(
            wrong.reason.contains("describe sound.level"),
            "{}",
            wrong.reason
        );
        let wrong = commands(&["sound.level={nope"]).expect_err("not JSON");
        assert!(wrong.reason.contains("not JSON"), "{}", wrong.reason);
        assert!(commands(&["=1"]).is_err());
    }

    #[test]
    fn a_script_is_commands_queries_and_time() {
        let path =
            std::env::temp_dir().join(format!("atrium-cli-script-{}.jsonl", std::process::id()));
        std::fs::write(
            &path,
            "{\"advance\": 0.5}\n\n{\"command\": \"sound.level\", \"params\": {\"sound\": \"a\", \"level_db\": 40}}\n{\"query\": \"scene.describe\"}\n{\"command\": \"lab.replay\"}\n",
        )
        .expect("written");
        let read = read_steps(
            &[
                StepText::Command("lab.replay".into()),
                StepText::Script(path.clone()),
            ],
            48_000,
        )
        .expect("reads");
        assert_eq!(read.len(), 5);
        assert_eq!(read[1], Step::Advance { frames: 24_000 });
        assert_eq!(read[3], Step::Query(Query::SceneDescribe));

        // The line that is wrong is named, by file and line and by its place
        // among all the steps.
        std::fs::write(&path, "{\"advance\": 1}\n{\"advance\": -1}\n").expect("written");
        let wrong = read_steps(
            &[
                StepText::Command("lab.replay".into()),
                StepText::Script(path.clone()),
            ],
            48_000,
        )
        .expect_err("a negative advance");
        assert_eq!(wrong.step, 3);
        assert!(wrong.reason.contains("line 2"), "{}", wrong.reason);
        let _ = std::fs::remove_file(&path);
        assert!(read_steps(&[StepText::Script(PathBuf::from("/no/such/file"))], 48_000).is_err());
    }
}
