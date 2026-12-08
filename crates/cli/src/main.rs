//! `atrium-cli`: one command line to a headless Atrium session. See
//! `README.md` beside this crate.

mod analyse;
mod client;
mod goldens;
mod mcp;
mod pair;
mod play;
mod receivers;
mod reference;
mod run;
mod send;
mod tiles;

#[cfg(feature = "memprof")]
#[global_allocator]
static ALLOC: atrium::engine::memprof::TrackingAllocator =
    atrium::engine::memprof::TrackingAllocator;

const USAGE: &str = "\
usage: atrium-cli <command> [options]

  commands [filter] [--json]  every command and query a session takes, by id, with a line of
                              what it does; those matching the filter, if one is given
  describe <id> [--json]      one command or query in full: its documentation, the JSON Schema
                              of its parameters, an example
  play [scene.yaml] [options] a scene on the sound device, until Ctrl+C: headphones, a head
                              tracker, a terminal dashboard, and `--control <port>`, which lets a
                              program drive the playing session
  send [--port <p>] '<json>'  requests to a playing session's control channel, replies as JSON lines
  mcp [options]               the Model Context Protocol on standard input and output, for an
                              agent: headless, or bridged to a running app with `--connect`
  run <scene.yaml> [options]  a headless session of the scene: send commands, ask queries,
                              move time on, render to a file, analyse it
  analyse <file>... [options] analyse recordings and renders, or compare them
  goldens [name...] [options] render the protected scenes again and say in heard terms
                              what moved from the recorded goldens; `--add`, `--bless` and
                              `--remove` change the list
  receivers [--json]          the AirPlay and Google Cast receivers on the network, and the
                              channel layouts each can be sent
  pair <name>                 pair once, by its PIN, with a receiver that asks for one (an
                              Apple TV, some speakers), so `play --receiver` can play on it
  tiles (--map <file> [--share <columns>x<rows>] | --pick <kind>=<n>,... | --start <columns>x<rows>
        | --code <code>) --out <file.svg|file.glb|file.map>
                              a hex map of landscape tiles (pasture, wood, heath, lake, ditch,
                              dike and more, raised or lowered into hills and hollows) laid out
                              with borders, water, height, a path and trees, drawn as SVG from
                              above or tilted, or written as a 3D model (glTF binary); the
                              water of streams, ditches and canals has a direction, drawn as
                              chevrons and written to the model; a map is shared as a short
                              code, the start map it began from and the tiles changed
                              (`--share` makes the code, `--code` reads it)

`atrium-cli <command> --help` says the rest.
";

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let rest = arguments.get(1..).unwrap_or_default();
    let code = match arguments.first().map(String::as_str) {
        Some("commands") => reference::commands(rest),
        Some("describe") => reference::describe(rest),
        Some("play") => play::main(rest),
        Some("send") => send::main(rest),
        Some("mcp") => mcp::main(rest),
        Some("run") => run::main(rest),
        Some("analyse") => analyse::main(rest),
        Some("goldens") => goldens::main(rest),
        Some("receivers") => receivers::main(rest),
        Some("pair") => pair::main(rest),
        Some("tiles") => tiles::main(rest),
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
