//! `atrium-cli`: one command line to a headless Atrium session. See
//! `README.md` beside this crate.

mod analyse;
mod reference;
mod run;

const USAGE: &str = "\
usage: atrium-cli <command> [options]

  commands [filter] [--json]  every command and query a session takes, by id, with a line of
                              what it does; those matching the filter, if one is given
  describe <id> [--json]      one command or query in full: its documentation, the JSON Schema
                              of its parameters, an example
  run <scene.yaml> [options]  a headless session of the scene: send commands, ask queries,
                              move time on, render to a file, analyse it
  analyse <file>... [options] analyse recordings and renders, or compare them

`atrium-cli <command> --help` says the rest.
";

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let rest = arguments.get(1..).unwrap_or_default();
    let code = match arguments.first().map(String::as_str) {
        Some("commands") => reference::commands(rest),
        Some("describe") => reference::describe(rest),
        Some("run") => run::main(rest),
        Some("analyse") => analyse::main(rest),
        Some("--help" | "-h" | "help") => {
            print!("{USAGE}");
            0
        }
        Some(other) => {
            eprintln!("atrium-cli: `{other}` is not a command\n\n{USAGE}");
            2
        }
        None => {
            eprint!("{USAGE}");
            2
        }
    };
    std::process::exit(code);
}
