//! `atrium-cli send`: a client for the control channel of a running session.

use std::io::Read;

use serde_json::{json, Value};

use crate::client::Connection;

const USAGE: &str = "\
usage: atrium-cli send [--port <port>] [--file <requests.jsonl>] ['<json request>']...

Send requests to the control channel of a running session (`atrium-cli play <scene>
--control <port>`, or the app) and print each reply as one JSON line. A request is
one JSON object: {\"method\": \"engine.query\", \"params\": {\"query\": {\"query\": \"scene.describe\"}}}.
A request with no `id` is given its number among the requests. The methods are in
crates/session/README.md (\"Control channel\"); {\"method\": \"engine.commands\"} lists
every command and query.

  --port <port>      the session's port (default: the ATRIUM_CONTROL_PORT environment variable)
  --file <path>      requests from a file, one per line (`-` for the standard input), after any
                     given on the command line

Stops at the first reply that is an error: exit 1, after printing it. Exit 2 for a usage error.
";

pub fn main(arguments: &[String]) -> i32 {
    if arguments
        .iter()
        .any(|argument| argument == "--help" || argument == "-h")
    {
        print!("{USAGE}");
        return 0;
    }
    let (port, requests) = match read_arguments(arguments) {
        Ok(read) => read,
        Err(message) => {
            eprintln!("atrium-cli send: {message}\n\n{USAGE}");
            return 2;
        }
    };
    match send(port, requests) {
        Ok(true) => 0,
        Ok(false) => 1,
        Err(message) => {
            eprintln!("atrium-cli send: {message}");
            1
        }
    }
}

/// The port and the requests, each already read as JSON.
fn read_arguments(arguments: &[String]) -> Result<(u16, Vec<Value>), String> {
    let mut port = None;
    let mut texts = Vec::new();
    let mut files = Vec::new();
    let mut remaining = arguments.iter();
    while let Some(argument) = remaining.next() {
        match argument.as_str() {
            "--port" => {
                let text = remaining.next().ok_or("--port needs a value")?;
                port = Some(
                    text.parse::<u16>()
                        .map_err(|_| format!("--port takes a port, not `{text}`"))?,
                );
            }
            "--file" => files.push(remaining.next().ok_or("--file needs a path")?.clone()),
            other if other.starts_with("--") => return Err(format!("`{other}` is not an option")),
            request => texts.push(request.to_owned()),
        }
    }
    for path in files {
        let text = if path == "-" {
            let mut text = String::new();
            std::io::stdin()
                .read_to_string(&mut text)
                .map_err(|error| format!("the standard input: {error}"))?;
            text
        } else {
            std::fs::read_to_string(&path).map_err(|error| format!("{path}: {error}"))?
        };
        texts.extend(
            text.lines()
                .filter(|line| !line.trim().is_empty())
                .map(str::to_owned),
        );
    }
    if texts.is_empty() {
        return Err("no request: give one as JSON, or --file".into());
    }
    let port = match port {
        Some(port) => port,
        None => std::env::var("ATRIUM_CONTROL_PORT")
            .map_err(|_| "no port: give --port, or set ATRIUM_CONTROL_PORT".to_owned())?
            .parse::<u16>()
            .map_err(|_| "ATRIUM_CONTROL_PORT is not a port".to_owned())?,
    };
    let mut requests = Vec::with_capacity(texts.len());
    for (index, text) in texts.iter().enumerate() {
        let mut request: Value = serde_json::from_str(text)
            .map_err(|error| format!("request {} is not JSON: {error}", index + 1))?;
        match request.as_object_mut() {
            Some(fields) => {
                fields.entry("id").or_insert(json!(index + 1));
            }
            None => return Err(format!("request {} is not a JSON object", index + 1)),
        }
        requests.push(request);
    }
    Ok((port, requests))
}

/// Send each request and print its reply. Whether every reply was a success.
fn send(port: u16, requests: Vec<Value>) -> Result<bool, String> {
    let mut connection = Connection::open(port)?;
    for request in requests {
        let line = connection.ask_line(&request)?;
        print!("{line}");
        let reply: Value = serde_json::from_str(&line)
            .map_err(|error| format!("the reply is not JSON: {error}"))?;
        if reply["ok"] != json!(true) {
            return Ok(false);
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(words: &[&str]) -> Result<(u16, Vec<Value>), String> {
        read_arguments(
            &words
                .iter()
                .map(|word| (*word).to_owned())
                .collect::<Vec<_>>(),
        )
    }

    #[test]
    fn requests_are_read_and_numbered() {
        let (port, requests) = read(&[
            "--port",
            "4001",
            r#"{"method": "engine.commands"}"#,
            r#"{"id": "mine", "method": "engine.query"}"#,
        ])
        .expect("reads");
        assert_eq!(port, 4001);
        assert_eq!(requests[0]["id"], json!(1));
        assert_eq!(requests[1]["id"], json!("mine"));
        assert!(read(&["--port", "4001"]).is_err(), "no request");
        assert!(read(&["--port", "4001", "[1]"]).is_err());
        assert!(read(&["--port", "4001", "nope"]).is_err());
        assert!(read(&["--port", "x", "{}"]).is_err());
    }
}
