//! A list of every command and query, with the JSON Schema of its
//! parameters, for a person or an agent to read before sending one.
//!
//! Nothing here is a table kept by hand. The ids, the documentation and the
//! parameters come from the JSON Schema of [`Command`] and [`Query`], which
//! `schemars` derives from the same enums serde reads and the engine matches
//! on; a variant added to either is in the list the moment it compiles. The
//! label and the kind of a command come from the one `match` in
//! `commands/dispatch.rs`, asked about an example of the command built from
//! its own schema and not run. So a command cannot be added and left out of
//! the list, or listed with a description that drifted from its code.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{json, Map, Value};

use crate::command::Command;
use crate::commands::{label_and_kind, CommandKind};
use crate::query::Query;

/// One command, as `describe` shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CommandInfo {
    /// What it is sent as: `sound.level`.
    pub id: String,
    /// What an undo list calls it, before the name of the sound it changed.
    pub label: &'static str,
    /// What it does to the session, which decides where it is kept.
    pub kind: CommandKind,
    /// The first sentence of its documentation.
    pub summary: String,
    /// All of its documentation.
    pub description: String,
    /// The JSON Schema of its `params`, with the definitions it refers to;
    /// nothing for a command that takes none.
    pub parameters: Option<Value>,
    /// A whole command, with a placeholder for every parameter: names in
    /// angle brackets, numbers 0, switches off, the first of a choice.
    pub example: Value,
}

/// One query, as `describe` shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct QueryInfo {
    /// What it is sent as: `scene.describe`.
    pub id: String,
    /// The first sentence of its documentation.
    pub summary: String,
    /// All of its documentation.
    pub description: String,
    /// The JSON Schema of its `params`, with the definitions it refers to;
    /// nothing for a query that takes none.
    pub parameters: Option<Value>,
    /// A whole query, with a placeholder for every parameter.
    pub example: Value,
}

/// Every command, in the order [`Command`] declares them.
pub fn list_commands() -> Vec<CommandInfo> {
    variants::<Command>("command")
        .into_iter()
        .map(|variant| {
            let command: Command =
                serde_json::from_value(variant.example.clone()).unwrap_or_else(|error| {
                    panic!("the example of `{}` is not a command: {error}", variant.id)
                });
            let (label, kind) = label_and_kind(command);
            CommandInfo {
                id: variant.id,
                label,
                kind,
                summary: variant.summary,
                description: variant.description,
                parameters: variant.parameters,
                example: variant.example,
            }
        })
        .collect()
}

/// Every query, in the order [`Query`] declares them.
pub fn list_queries() -> Vec<QueryInfo> {
    variants::<Query>("query")
        .into_iter()
        .map(|variant| QueryInfo {
            id: variant.id,
            summary: variant.summary,
            description: variant.description,
            parameters: variant.parameters,
            example: variant.example,
        })
        .collect()
}

/// One variant of an enum tagged by `tag`, as its schema says it.
struct Variant {
    id: String,
    summary: String,
    description: String,
    parameters: Option<Value>,
    example: Value,
}

/// The variants of the enum `T`, tagged `tag` with their parameters in
/// `params`, read from its JSON Schema.
fn variants<T: JsonSchema>(tag: &str) -> Vec<Variant> {
    let root = serde_json::to_value(schemars::schema_for!(T)).expect("a schema is JSON");
    let definitions = root.get("$defs").cloned().unwrap_or_else(|| json!({}));
    let dialect = root.get("$schema").cloned();
    let alternatives = root
        .get("oneOf")
        .and_then(Value::as_array)
        .unwrap_or_else(|| panic!("the schema of an enum tagged `{tag}` is a oneOf"));
    alternatives
        .iter()
        .map(|alternative| {
            let properties = &alternative["properties"];
            let id = properties[tag]["const"]
                .as_str()
                .unwrap_or_else(|| panic!("every variant has its `{tag}` id"))
                .to_owned();
            let description = collapse(alternative["description"].as_str().unwrap_or_default());
            let params = properties.get("params");
            let mut example = Map::new();
            example.insert(tag.to_owned(), json!(id));
            if let Some(params) = params {
                example.insert(
                    "params".to_owned(),
                    example_of(params, &definitions, "params"),
                );
            }
            Variant {
                summary: first_sentence(&description),
                parameters: params.map(|params| standalone(params, &definitions, &dialect)),
                id,
                description,
                example: Value::Object(example),
            }
        })
        .collect()
}

/// `text` with its lines joined and its paragraphs kept apart by a space.
fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Up to the first full stop that ends a sentence.
fn first_sentence(text: &str) -> String {
    match text.find(". ") {
        Some(end) => text[..=end].to_owned(),
        None => text.to_owned(),
    }
}

/// `schema` with the definitions it refers to, directly or through each
/// other, so it can be read without the schema of the whole enum.
fn standalone(schema: &Value, definitions: &Value, dialect: &Option<Value>) -> Value {
    let mut needed = BTreeSet::new();
    collect_references(schema, definitions, &mut needed);
    let mut alone = schema.as_object().cloned().unwrap_or_default();
    if let Some(dialect) = dialect {
        alone.insert("$schema".to_owned(), dialect.clone());
    }
    if !needed.is_empty() {
        let kept: Map<String, Value> = needed
            .into_iter()
            .filter_map(|name| Some((name.clone(), definitions.get(&name)?.clone())))
            .collect();
        alone.insert("$defs".to_owned(), Value::Object(kept));
    }
    Value::Object(alone)
}

/// The names of the definitions `schema` refers to, and those they do.
fn collect_references(schema: &Value, definitions: &Value, found: &mut BTreeSet<String>) {
    match schema {
        Value::Object(fields) => {
            if let Some(name) = fields
                .get("$ref")
                .and_then(Value::as_str)
                .and_then(|reference| reference.strip_prefix("#/$defs/"))
            {
                if found.insert(name.to_owned()) {
                    if let Some(definition) = definitions.get(name) {
                        collect_references(definition, definitions, found);
                    }
                }
            }
            for value in fields.values() {
                collect_references(value, definitions, found);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_references(item, definitions, found);
            }
        }
        _ => {}
    }
}

/// A value the schema accepts, with a placeholder for what is free: `name`
/// in angle brackets for a text, 0 for a number, off for a switch, the first
/// of a choice, the first of the ways a value can be given.
fn example_of(schema: &Value, definitions: &Value, name: &str) -> Value {
    if let Some(name) = schema
        .get("$ref")
        .and_then(Value::as_str)
        .and_then(|reference| reference.strip_prefix("#/$defs/"))
    {
        return example_of(&definitions[name], definitions, name);
    }
    if let Some(constant) = schema.get("const") {
        return constant.clone();
    }
    if let Some(first) = schema
        .get("enum")
        .and_then(Value::as_array)
        .and_then(|choices| choices.first())
    {
        return first.clone();
    }
    for choice in ["oneOf", "anyOf"] {
        if let Some(first) = schema
            .get(choice)
            .and_then(Value::as_array)
            .and_then(|ways| ways.iter().find(|way| way["type"] != "null"))
        {
            return example_of(first, definitions, name);
        }
    }
    let kind = match &schema["type"] {
        Value::Array(kinds) => kinds.iter().find(|kind| *kind != "null"),
        kind => Some(kind),
    }
    .and_then(Value::as_str);
    match kind {
        Some("object") => Value::Object(
            schema["properties"]
                .as_object()
                .map(|fields| {
                    fields
                        .iter()
                        .map(|(field, schema)| {
                            (field.clone(), example_of(schema, definitions, field))
                        })
                        .collect()
                })
                .unwrap_or_default(),
        ),
        Some("array") => json!([example_of(&schema["items"], definitions, name)]),
        Some("string") => json!(format!("<{name}>")),
        Some("integer") => json!(schema["minimum"].as_i64().unwrap_or(0)),
        Some("number") => json!(0.0),
        Some("boolean") => json!(false),
        _ => Value::Null,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::test_support::{quiet, stepped};

    /// Every id once, across commands and queries: an id names one thing.
    #[test]
    fn ids_are_unique_and_every_entry_is_documented() {
        let commands = list_commands();
        let queries = list_queries();
        let mut ids: Vec<&str> = commands
            .iter()
            .map(|command| command.id.as_str())
            .chain(queries.iter().map(|query| query.id.as_str()))
            .collect();
        let count = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), count, "an id is a command's or a query's, once");
        for command in &commands {
            assert!(
                command.summary.ends_with('.') && command.summary.len() > 10,
                "`{}` needs a doc comment of a sentence: {:?}",
                command.id,
                command.summary
            );
            assert!(!command.label.is_empty());
        }
        for query in &queries {
            assert!(
                query.summary.ends_with('.') && query.summary.len() > 10,
                "`{}` needs a doc comment of a sentence: {:?}",
                query.id,
                query.summary
            );
        }
    }

    /// A command's example is a command of its own id, whatever its
    /// parameters are: it reads back as the command it was made for.
    #[test]
    fn every_example_reads_back_as_its_own_command() {
        for command in list_commands() {
            let read: Command = serde_json::from_value(command.example.clone())
                .unwrap_or_else(|error| panic!("{}: {error}", command.id));
            let again = serde_json::to_value(&read).expect("a command is JSON");
            assert_eq!(again["command"], json!(command.id));
        }
        for query in list_queries() {
            let read: Query = serde_json::from_value(query.example.clone())
                .unwrap_or_else(|error| panic!("{}: {error}", query.id));
            let again = serde_json::to_value(&read).expect("a query is JSON");
            assert_eq!(again["query"], json!(query.id));
        }
    }

    /// The schema a command's parameters are described by names the
    /// parameters it takes, and is complete: every definition it refers to
    /// is in it.
    #[test]
    fn parameters_are_described_and_self_contained() {
        let by_id = |id: &str| {
            list_commands()
                .into_iter()
                .find(|command| command.id == id)
                .unwrap_or_else(|| panic!("no command {id}"))
        };
        let level = by_id("sound.level");
        let parameters = level.parameters.expect("it takes parameters");
        assert!(parameters["properties"]["sound"].is_object());
        assert!(parameters["properties"]["level_db"].is_object());
        assert_eq!(parameters["required"], json!(["sound", "level_db"]));
        assert_eq!(level.kind, CommandKind::Edit);
        assert_eq!(level.label, "Sound level");

        assert_eq!(by_id("lab.replay").parameters, None);
        assert_eq!(
            by_id("lab.replay").example,
            json!({"command": "lab.replay"})
        );

        let weather = by_id("scene.weather").parameters.expect("parameters");
        assert!(weather["$defs"]["Weather"].is_object());
        assert!(weather["$defs"]["Band"].is_object());
        assert!(weather["$defs"]["Story"].is_object());
        assert_eq!(
            by_id("scene.weather").example["params"]["weather"]["story"],
            json!("held")
        );
        assert_eq!(by_id("listener.head").kind, CommandKind::Listener);
        assert_eq!(by_id("edit.undo").kind, CommandKind::Travel);
    }

    /// Every query is listed, and every one is answered by an engine: the
    /// examples are asked of a playing scene. This list is the match of
    /// `Engine::query` written out again, so a query added there and not
    /// here fails to compile.
    #[test]
    fn every_query_is_listed_and_answered() {
        fn position(query: &Query) -> usize {
            match query {
                Query::SceneDescribe => 0,
                Query::SceneUnsaved => 1,
                Query::EditHistory { .. } => 2,
                Query::OutputList => 3,
                Query::OutputHeard => 4,
                Query::OutputDevice => 5,
                Query::TelemetryLatest => 6,
                Query::TransportPaused => 7,
                Query::TransportTime => 8,
                Query::TransportPlanned { .. } => 9,
                Query::WeatherDescribe => 10,
                Query::WeatherConditions { .. } => 11,
                Query::WeatherSpeed => 12,
                Query::LoudnessMap { .. } => 13,
                Query::AnalysisColumns => 14,
                Query::AnalysisScale => 15,
                Query::CommandCheck { .. } => 16,
                Query::LabState => 17,
                Query::LabRecording => 18,
                Query::LabRun => 19,
            }
        }
        let engine = stepped("scenes/frog.yaml");
        quiet(&engine);
        engine.advance(0.2);
        let mut seen = Vec::new();
        for info in list_queries() {
            let query: Query = serde_json::from_value(info.example.clone()).expect("a query");
            seen.push(position(&query));
            let answer = engine.query(query);
            // The example asks about a sound called `<sound>`, which the
            // scene does not have: that, and only that, is refused.
            match answer {
                Ok(_) => {}
                Err(crate::EngineError::Refused(reason)) => {
                    assert_eq!(info.id, "loudness.map");
                    assert!(reason.contains("no sound `<only>`"), "{reason}");
                }
                Err(error) => panic!("{}: {error}", info.id),
            }
        }
        seen.sort_unstable();
        assert_eq!(seen, (0..20).collect::<Vec<_>>(), "every query, once");
    }
}
