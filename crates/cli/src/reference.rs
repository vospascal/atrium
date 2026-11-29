//! `atrium-cli commands` and `atrium-cli describe`: what a session can be
//! told and asked, read from the session crate's own list, which is made from
//! the types the commands are read into.

use atrium_session::{list_commands, list_queries, CommandInfo, QueryInfo};
use serde_json::{json, Value};

const COMMANDS_USAGE: &str = "\
usage: atrium-cli commands [filter] [--json]

Every command and query a session takes. The filter keeps those whose id or
description contains it, in any case. With --json, the whole list: ids, kinds,
documentation, the JSON Schema of the parameters and an example of each.
";

const DESCRIBE_USAGE: &str = "\
usage: atrium-cli describe <id> [--json]

One command or query in full: what it does, the JSON Schema of its
parameters, an example, and how to send it. With --json, the same as one JSON
object. `atrium-cli commands` lists the ids.
";

/// `atrium-cli commands`. The exit code.
pub fn commands(arguments: &[String]) -> i32 {
    if wants_help(arguments) {
        print!("{COMMANDS_USAGE}");
        return 0;
    }
    let (json, rest) = split_json(arguments);
    if rest.len() > 1 {
        eprintln!("atrium-cli commands: one filter only\n\n{COMMANDS_USAGE}");
        return 2;
    }
    let filter = rest.first().map(|filter| filter.to_lowercase());
    let matches = |id: &str, summary: &str| {
        filter.as_ref().is_none_or(|filter| {
            id.to_lowercase().contains(filter) || summary.to_lowercase().contains(filter)
        })
    };
    let commands: Vec<CommandInfo> = list_commands()
        .into_iter()
        .filter(|command| matches(&command.id, &command.summary))
        .collect();
    let queries: Vec<QueryInfo> = list_queries()
        .into_iter()
        .filter(|query| matches(&query.id, &query.summary))
        .collect();
    if json {
        println!("{}", json!({ "commands": commands, "queries": queries }));
        return 0;
    }
    let width = commands
        .iter()
        .map(|command| command.id.len())
        .chain(queries.iter().map(|query| query.id.len()))
        .max()
        .unwrap_or(0);
    println!(
        "Commands ({}), sent with --cmd or a script's \"command\":",
        commands.len()
    );
    for command in &commands {
        println!(
            "  {:<width$}  {:<8} {}",
            command.id,
            kind_name(command),
            command.summary
        );
    }
    println!(
        "\nQueries ({}), asked with --query or a script's \"query\":",
        queries.len()
    );
    for query in &queries {
        println!("  {:<width$}  {:<8} {}", query.id, "", query.summary);
    }
    if commands.is_empty() && queries.is_empty() {
        eprintln!("atrium-cli commands: nothing matches");
    }
    0
}

/// `atrium-cli describe`. The exit code.
pub fn describe(arguments: &[String]) -> i32 {
    if wants_help(arguments) {
        print!("{DESCRIBE_USAGE}");
        return 0;
    }
    let (json, rest) = split_json(arguments);
    let [id] = rest.as_slice() else {
        eprintln!("atrium-cli describe: which id? give one\n\n{DESCRIBE_USAGE}");
        return 2;
    };
    if let Some(command) = list_commands()
        .into_iter()
        .find(|command| &command.id == id)
    {
        if json {
            println!("{}", json!(command));
        } else {
            print_command(&command);
        }
        return 0;
    }
    if let Some(query) = list_queries().into_iter().find(|query| &query.id == id) {
        if json {
            println!("{}", json!(query));
        } else {
            print_query(&query);
        }
        return 0;
    }
    eprintln!(
        "atrium-cli describe: there is no command or query `{id}`; \
         `atrium-cli commands {}` lists those like it",
        id.split('.').next().unwrap_or(id)
    );
    2
}

fn wants_help(arguments: &[String]) -> bool {
    arguments
        .iter()
        .any(|argument| argument == "--help" || argument == "-h")
}

/// Whether `--json` was given, and the other arguments.
fn split_json(arguments: &[String]) -> (bool, Vec<String>) {
    let json = arguments.iter().any(|argument| argument == "--json");
    let rest = arguments
        .iter()
        .filter(|argument| *argument != "--json")
        .cloned()
        .collect();
    (json, rest)
}

fn kind_name(command: &CommandInfo) -> String {
    json!(command.kind).as_str().unwrap_or("?").to_owned()
}

fn print_command(command: &CommandInfo) {
    println!("{}  (a command)\n", command.id);
    println!("{}\n", wrapped(&command.description));
    let kind = kind_name(command);
    println!("kind    {kind}: {}", kind_meaning(&kind));
    println!(
        "undo    \"{}\" in an undo list, before the sound it changed\n",
        command.label
    );
    print_parameters(&command.parameters, &command.example, "--cmd", &command.id);
}

fn print_query(query: &QueryInfo) {
    println!("{}  (a query)\n", query.id);
    println!("{}\n", wrapped(&query.description));
    print_parameters(&query.parameters, &query.example, "--query", &query.id);
}

fn print_parameters(parameters: &Option<Value>, example: &Value, flag: &str, id: &str) {
    match parameters {
        Some(parameters) => println!(
            "parameters (JSON Schema)\n{}\n",
            serde_json::to_string_pretty(parameters).unwrap_or_default()
        ),
        None => println!("parameters  none\n"),
    }
    println!("example\n{example}\n");
    match example.get("params") {
        Some(params) => println!("on the command line\n  {flag} '{id}={params}'"),
        None => println!("on the command line\n  {flag} '{id}'"),
    }
}

/// What a command's kind means, in a line.
fn kind_meaning(kind: &str) -> &'static str {
    match kind {
        "edit" => "changes the scene document; kept in its history when it changed something",
        "lab_edit" => "changes the lab session's mixer; kept in the lab's own history",
        "listener" => "what this listener hears or how it is driven; never in a history",
        "file" => "reads or writes a file; not in a history",
        "travel" => "an undo or a redo: moves a document along its history",
        _ => "",
    }
}

/// `text` broken into lines of about 78 characters.
fn wrapped(text: &str) -> String {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        if !line.is_empty() && line.len() + 1 + word.len() > 78 {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    lines.push(line);
    lines.join("\n")
}
