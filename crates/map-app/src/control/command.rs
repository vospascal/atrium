//! `atrium-map mcp` and `atrium-map call`: the tools from outside the window, read from the command line and
//! run. Nothing in `parse` opens a file, a window or a socket, so every way of getting it wrong is tested.
//!
//! Both take a world the same way. With `--connect <port>` (or `--connect` alone, which finds the port in
//! the file a window with `--control` wrote under the write root) the tools drive that window. With a
//! map given (`--start`, `--blank`, `--file`) they are headless on it. With neither, a window that
//! answers on the port in the file is driven, and if there is none the tools are headless on the default
//! start map.

use std::path::PathBuf;

use atrium_tiles::{Coast, Start, TileKind};
use serde_json::Value;

use super::channel::port_file;
use super::commands::Tool;
use super::context::Context;
use super::mcp::Server;
use super::roots::Roots;
use crate::headless::Headless;
use crate::palette::Choice;
use crate::parallel;
use crate::requests::{coast_named, pair, MapSource};

const DEFAULT_START: (usize, usize) = (30, 26);

/// How the tools reach a window.
#[derive(Debug, Clone, PartialEq)]
pub enum Connect {
    Port(u16),
    /// The port is in the file under the write root.
    Found,
}

#[derive(Debug, PartialEq)]
pub struct Serve {
    pub source: MapSource,
    /// Whether a map was asked for, which makes the tools headless on it.
    pub source_given: bool,
    pub connect: Option<Connect>,
    pub read_root: Option<PathBuf>,
    pub write_root: Option<PathBuf>,
    pub threads: usize,
}

#[derive(Debug, PartialEq)]
pub enum Remote {
    Mcp(Serve),
    Call {
        tool: String,
        arguments: String,
        serve: Serve,
    },
}

pub fn is_remote(first: Option<&str>) -> bool {
    matches!(first, Some("mcp" | "call"))
}

const USAGE: &str = "\
usage: atrium-map mcp [options]
       atrium-map call <tool> '<json arguments>' [options]
  --connect [<port>]   drive the window with --control (the port, or found in <write root>/control-port)
  --start <columns>x<rows> | --blank [<kind>], --coast dutch|chalk|cornish, --seed <n>, --file <path>
                       the map of a headless world (default: the 30x26 start map, seed 1)
  --read-root <dir>    the only folder the tools read from (default: the repository)
  --write-root <dir>   the only folder the tools write to (default: target/map-app/mcp)
  --threads <n>        threads that draw chunks";

pub fn parse(arguments: impl IntoIterator<Item = String>) -> Result<Remote, String> {
    let mut arguments = arguments.into_iter().peekable();
    let word = arguments.next().ok_or("no command")?;
    let (tool, call_arguments) = if word == "call" {
        let tool = arguments
            .next()
            .ok_or_else(|| format!("`call` needs a tool\n\n{USAGE}"))?;
        // the JSON is optional: a word that is an option is not it
        let json = arguments.next_if(|next| !next.starts_with("--"));
        (Some(tool), Some(json.unwrap_or_else(|| "{}".into())))
    } else {
        (None, None)
    };
    let mut size = DEFAULT_START;
    let mut coast = Coast::default();
    let (mut seed, mut file, mut blank, mut source_given) = (1, None, None, false);
    let (mut connect, mut read_root, mut write_root) = (None, None, None);
    let mut threads = parallel::default_threads();
    while let Some(argument) = arguments.next() {
        let mut value = |name: &str| {
            arguments
                .next()
                .ok_or_else(|| format!("{name} needs a value\n\n{USAGE}"))
        };
        match argument.as_str() {
            "--connect" => {
                connect = Some(match arguments.next_if(|next| !next.starts_with("--")) {
                    Some(text) => Connect::Port(
                        text.parse()
                            .map_err(|_| format!("--connect wants a port, not `{text}`"))?,
                    ),
                    None => Connect::Found,
                });
            }
            "--start" => {
                source_given = true;
                size = pair(&value("--start")?, 'x', "--start", "<columns>x<rows>")?;
            }
            "--coast" => {
                source_given = true;
                coast = coast_named(&value("--coast")?)?;
            }
            "--blank" => {
                source_given = true;
                blank = Some(match arguments.next_if(|next| !next.starts_with("--")) {
                    None => TileKind::Pasture,
                    Some(name) => match Choice::from_label(&name) {
                        Some(Choice::Kind(kind)) => kind,
                        _ => return Err(format!("--blank: `{name}` is not a kind of tile")),
                    },
                });
            }
            "--seed" => {
                let text = value("--seed")?;
                seed = text
                    .parse()
                    .map_err(|_| format!("--seed wants a whole number, not `{text}`"))?;
            }
            "--file" => {
                source_given = true;
                file = Some(PathBuf::from(value("--file")?));
            }
            "--read-root" => read_root = Some(PathBuf::from(value("--read-root")?)),
            "--write-root" => write_root = Some(PathBuf::from(value("--write-root")?)),
            "--threads" => {
                let text = value("--threads")?;
                threads = text
                    .parse::<usize>()
                    .ok()
                    .filter(|threads| *threads >= 1)
                    .ok_or_else(|| {
                        format!("--threads wants a whole number from 1, not `{text}`")
                    })?;
            }
            "--help" | "-h" => return Err(USAGE.into()),
            other => return Err(format!("unknown argument `{other}`\n\n{USAGE}")),
        }
    }
    if blank.is_some() && size != DEFAULT_START {
        return Err(format!("--blank and --start exclude each other\n\n{USAGE}"));
    }
    if connect.is_some() && source_given {
        return Err(format!(
            "--connect drives a window, which has its map: --start, --blank and --file are for a headless world\n\n{USAGE}"
        ));
    }
    let serve = Serve {
        source: MapSource {
            start: Start::new(size.0, size.1)
                .map_err(|why| why.to_string())?
                .with_coast(coast),
            start_size: size,
            seed,
            file,
            blank,
        },
        source_given,
        connect,
        read_root,
        write_root,
        threads,
    };
    Ok(match (tool, call_arguments) {
        (Some(tool), Some(arguments)) => Remote::Call {
            tool,
            arguments,
            serve,
        },
        _ => Remote::Mcp(serve),
    })
}

/// The context the tools run against, as `serve` asks for it; what it chose goes to standard error.
fn context(serve: Serve, headless_on_failure: bool) -> Result<Context, String> {
    let roots = Roots::new(serve.read_root.as_deref(), serve.write_root.as_deref())?;
    let port = match &serve.connect {
        Some(Connect::Port(port)) => Some(*port),
        Some(Connect::Found) => Some(port_file::read(roots.write_root()).ok_or_else(|| {
            format!(
                "--connect found no window: {} does not say a port (start the window with --control 0)",
                roots.write_root().join(port_file::NAME).display()
            )
        })?),
        None if !serve.source_given => port_file::read(roots.write_root()),
        None => None,
    };
    if let Some(port) = port {
        match Context::bridged(roots.clone(), port) {
            Ok(context) => return Ok(context),
            Err(why) if serve.connect.is_none() => {
                eprintln!("atrium-map: {why}; the tools are headless instead");
            }
            Err(why) if headless_on_failure => {
                eprintln!("atrium-map: {why}; the tools are headless instead");
            }
            Err(why) => return Err(why),
        }
    }
    // a map file is read like anything else a tool reads: only from inside the read root
    if let Some(file) = &serve.source.file {
        roots.read_path(&file.to_string_lossy())?;
    }
    let world = Headless::new(
        &serve.source,
        (1440, 900),
        1.0,
        Choice::Kind(TileKind::Pasture),
        false,
        serve.threads,
    )?;
    Ok(Context::headless(roots, Box::new(world)))
}

pub fn run(remote: Remote) -> Result<(), String> {
    match remote {
        Remote::Mcp(serve) => {
            let context = context(serve, true)?;
            eprintln!(
                "atrium-map mcp: {}; reads under {}, writes under {}",
                context.mode(),
                context.roots().read_root().display(),
                context.roots().write_root().display()
            );
            let stdin = std::io::stdin();
            Server::new(context)
                .serve(stdin.lock(), std::io::stdout().lock())
                .map_err(|why| format!("standard input or output failed: {why}"))
        }
        Remote::Call {
            tool,
            arguments,
            serve,
        } => {
            let mut context = context(serve, false)?;
            let Some(found) = Tool::from_name(&tool) else {
                let names: Vec<&str> = Tool::ALL.into_iter().map(Tool::name).collect();
                return Err(format!(
                    "unknown tool `{tool}`; the tools are {}",
                    names.join(", ")
                ));
            };
            let arguments: Value = serde_json::from_str(&arguments)
                .map_err(|why| format!("the arguments are not JSON: {why}"))?;
            match context.call(found, arguments) {
                Ok(answer) => {
                    println!("{answer}");
                    Ok(())
                }
                Err(why) => Err(why.message().to_owned()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_words(words: &[&str]) -> Result<Remote, String> {
        parse(words.iter().map(|word| word.to_string()))
    }

    #[test]
    fn mcp_with_nothing_is_headless_on_the_default_start_unless_a_window_is_found() {
        let Ok(Remote::Mcp(serve)) = parse_words(&["mcp"]) else {
            panic!("mcp");
        };
        assert!(!serve.source_given && serve.connect.is_none());
        assert_eq!((serve.source.start_size, serve.source.seed), ((30, 26), 1));
    }

    #[test]
    fn connect_takes_a_port_or_finds_it_and_excludes_a_map() {
        let Ok(Remote::Mcp(serve)) = parse_words(&["mcp", "--connect", "4000"]) else {
            panic!("mcp");
        };
        assert_eq!(serve.connect, Some(Connect::Port(4000)));
        let Ok(Remote::Mcp(serve)) = parse_words(&["mcp", "--connect", "--read-root", "."]) else {
            panic!("mcp");
        };
        assert_eq!(serve.connect, Some(Connect::Found));
        assert!(parse_words(&["mcp", "--connect", "4000", "--blank"]).is_err());
        assert!(parse_words(&["mcp", "--connect", "port"]).is_err());
    }

    #[test]
    fn call_takes_a_tool_and_json_and_the_json_is_optional() {
        let Ok(Remote::Call {
            tool,
            arguments,
            serve,
        }) = parse_words(&[
            "call",
            "probe",
            "{\"east\":1,\"north\":2}",
            "--start",
            "20x16",
            "--coast",
            "chalk",
            "--seed",
            "3",
        ])
        else {
            panic!("call");
        };
        assert_eq!(
            (tool.as_str(), arguments.as_str()),
            ("probe", "{\"east\":1,\"north\":2}")
        );
        assert!(serve.source_given);
        assert_eq!((serve.source.start_size, serve.source.seed), ((20, 16), 3));
        assert_eq!(serve.source.start.coast(), atrium_tiles::Coast::Chalk);
        let Ok(Remote::Call { arguments, .. }) = parse_words(&["call", "pointer"]) else {
            panic!("call");
        };
        assert_eq!(arguments, "{}");
        assert!(parse_words(&["call"]).is_err());
    }

    #[test]
    fn roots_and_what_is_wrong_are_named() {
        let Ok(Remote::Mcp(serve)) = parse_words(&["mcp", "--read-root", "a", "--write-root", "b"])
        else {
            panic!("mcp");
        };
        assert_eq!(
            (serve.read_root, serve.write_root),
            (Some("a".into()), Some("b".into()))
        );
        for (words, expected) in [
            (&["mcp", "--bogus"][..], "unknown argument"),
            (&["mcp", "--seed", "x"][..], "--seed wants"),
            (&["mcp", "--start", "10x10"][..], "at least 20 columns"),
            (&["mcp", "--blank", "raise"][..], "not a kind"),
            (&["mcp", "--write-root"][..], "needs a value"),
        ] {
            let error = parse_words(words).unwrap_err();
            assert!(error.contains(expected), "{words:?}: {error}");
        }
    }
}
