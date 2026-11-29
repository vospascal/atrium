//! `atrium-cli mcp`'s command line.

pub(super) const USAGE: &str = "\
usage: atrium-cli mcp --automation-read-root <dir> --automation-write-root <dir> [--connect <port>]

The Model Context Protocol over standard input and output (JSON-RPC 2.0, one
message per line), so an agent can drive, render and measure Atrium. Standard
output carries protocol messages only; what a person should read goes to
standard error.

  --automation-read-root <dir>   every file a tool reads must lie inside this folder (required)
  --automation-write-root <dir>  every file a tool writes must lie inside this folder (required)
  --connect <port>               drive the running app or `atrium-cli play --control <port>` on
                                 127.0.0.1:<port> instead of a headless session; if nothing
                                 answers there, say so and serve a headless one

Without --connect the server is headless: `open_scene` builds a stepped session
of a scene, as `atrium-cli run` does, and `render` and `batch` move its time on.
The roots are required so that an agent is kept to the folders it is given;
`docs/mcp.md` says what they cover and what they do not.
";

/// What the command line asked for.
#[derive(Debug, PartialEq)]
pub(super) struct Arguments {
    pub(super) read_root: String,
    pub(super) write_root: String,
    pub(super) connect: Option<u16>,
}

pub(super) fn parse(arguments: &[String]) -> Result<Arguments, String> {
    let mut read_root = None;
    let mut write_root = None;
    let mut connect = None;
    let mut remaining = arguments.iter();
    while let Some(argument) = remaining.next() {
        let (flag, attached) = match argument.split_once('=') {
            Some((flag, value)) if argument.starts_with("--") => (flag, Some(value.to_owned())),
            _ => (argument.as_str(), None),
        };
        let slot = match flag {
            "--automation-read-root" => &mut read_root,
            "--automation-write-root" => &mut write_root,
            "--connect" => &mut connect,
            other => return Err(format!("`{other}` is not an option of mcp")),
        };
        let value = attached
            .or_else(|| remaining.next().cloned())
            .ok_or_else(|| format!("{flag} needs a value"))?;
        if slot.replace(value).is_some() {
            return Err(format!("{flag} is given once"));
        }
    }
    let read_root = read_root
        .ok_or("--automation-read-root is required: the folder this agent may read from")?;
    let write_root = write_root
        .ok_or("--automation-write-root is required: the folder this agent may write to")?;
    let connect = connect
        .map(|text| {
            text.parse::<u16>()
                .map_err(|_| format!("--connect takes a port, not `{text}`"))
        })
        .transpose()?;
    Ok(Arguments {
        read_root,
        write_root,
        connect,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(words: &[&str]) -> Result<Arguments, String> {
        parse(
            &words
                .iter()
                .map(|word| (*word).to_owned())
                .collect::<Vec<_>>(),
        )
    }

    /// Both roots are needed, each once; a port only is a port; a flag that is
    /// not one is refused rather than ignored, as a misspelt root would
    /// otherwise leave an agent unconfined.
    #[test]
    fn the_roots_are_required_and_nothing_else_is_guessed() {
        let parsed = read(&[
            "--automation-read-root",
            "/a",
            "--automation-write-root=/b",
            "--connect",
            "4001",
        ])
        .expect("reads");
        assert_eq!(
            parsed,
            Arguments {
                read_root: "/a".into(),
                write_root: "/b".into(),
                connect: Some(4001)
            }
        );
        assert!(read(&[]).is_err_and(|error| error.contains("--automation-read-root")));
        assert!(read(&["--automation-read-root", "/a"])
            .is_err_and(|error| error.contains("--automation-write-root")));
        let twice = [
            "--automation-read-root",
            "/a",
            "--automation-read-root",
            "/b",
        ];
        assert!(read(&twice).is_err_and(|error| error.contains("once")));
        assert!(read(&["--automation-read-roots", "/a"]).is_err());
        let bad_port = [
            "--automation-read-root",
            "/a",
            "--automation-write-root",
            "/b",
            "--connect",
            "http",
        ];
        assert!(read(&bad_port).is_err());
    }
}
