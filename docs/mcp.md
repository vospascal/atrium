# MCP server

Atrium speaks the [Model Context Protocol](https://modelcontextprotocol.io) over standard input
and output, so Claude and other agents can change a scene, record what it plays and measure it.
The server is the `mcp` subcommand of `atrium-cli` (`crates/cli/src/mcp/`). It follows the
design of storytold/soundcraft's and tangency-labs/fieldcraft's servers (both Apache-2.0/MIT):
every tool is a thin translation onto what the app, the command line and the control channel
already do (commands, queries, `capture`, the analyser), an agent never opens a dialog, and it is
kept to two folders. The plan and the reasons are in `docs/command-layer-plan.md` ("Phase 6, as
built"); the design record is `crates/cli/README.md`.

```sh
cargo build --release -p atrium-cli

# Headless: a stepped session of a scene the agent opens, with no sound device.
target/release/atrium-cli mcp --automation-read-root . --automation-write-root target

# Bridged: the running app or player, driven over its control channel while you listen.
target/release/atrium-cli play scenes/frog.yaml --headphones --control 0     # prints the port
target/release/atrium-cli mcp --connect <port> --automation-read-root . --automation-write-root target
ATRIUM_CONTROL_PORT=0 ./gradlew run      # the Compose app, in examples/compose-scene: same, plus the screen
```

Standard output carries protocol messages only; everything meant for a person (the roots, the
mode, the engine's own notes) goes to standard error. With `--connect`, a port nothing answers on
is said on standard error and the server serves a headless session instead.

## Add it to Claude Code

Use an absolute path and start Claude Code in the repository: a scene's recordings and
environments (`assets/`, `environments/`) are found from the server's working directory, which is
the folder Claude Code runs in.

```sh
claude mcp add atrium -- /absolute/path/to/atrium/target/release/atrium-cli mcp \
  --automation-read-root /absolute/path/to/atrium --automation-write-root /absolute/path/to/atrium/target
# bridged to a running app or player:
claude mcp add atrium -- /absolute/path/to/atrium/target/release/atrium-cli mcp --connect 50123 \
  --automation-read-root /absolute/path/to/atrium --automation-write-root /absolute/path/to/atrium/target
```

The same as a project `.mcp.json` (or Claude Desktop's `claude_desktop_config.json`):

```json
{
  "mcpServers": {
    "atrium": {
      "command": "/absolute/path/to/atrium/target/release/atrium-cli",
      "args": [
        "mcp",
        "--automation-read-root", "/absolute/path/to/atrium",
        "--automation-write-root", "/absolute/path/to/atrium/target"
      ]
    }
  }
}
```

Nothing in this repository adds it for you: no `.mcp.json` is checked in, and no setting is
changed.

## Confining file access

Both flags are required. The server refuses to start without them (exit 2, and it says which is
missing), and a misspelt flag is an error rather than an unconfined server. Each is one folder
that exists, given once.

- Every file a tool **reads** must lie inside the **read root**: `open_scene`'s scene, the
  `scene.place`, `sound.add`, `audition.preset`, `lab.open_recording` and `lab.reopen` commands'
  files, and what `analyse` and `compare` open (these may also be in the write root, so that
  what an agent rendered can be analysed).
- Every file a tool **writes** must lie inside the **write root**: `scene.save` and `lab.save`,
  `render` and `capture` (a `path` of the agent's own, or a name the server makes under
  `renders/` or `captures/`), `screenshot` (under `screenshots/`), and what the analyser writes
  (under `analysis/` and `parts/`).
- A path is made absolute against the working directory, then its links are followed: a link
  that leads out of a root is outside it. For a file that does not exist yet, its nearest
  existing folder's links are followed and the rest must be plain names, so `..` below a folder
  that does not exist is refused. The result is compared with the root by whole folder names:
  `/work2/x` is not inside `/work`. It is the check the control channel makes
  (`atrium_session::Roots`), run here before a request is made and again by the session that
  takes it.
- A refused path is a tool result with `isError: true` and the reason, for the agent to read:
  `the path `/etc/hosts` is outside the read root /…/atrium: this session lets a request read files only inside it`.
- **Bridged**, the roots are held by the server first and then by the app or player's own
  (`--control-read-root` and `--control-write-root` of `play`, by default the repository and its
  `target/`; the app's the same). A file must lie inside both, so give the player a write root
  that holds the server's. Files the server names itself (a capture's, a screenshot's) go in the
  server's write root; the app writes the screenshot there and the server reads it back, so both
  must run on one computer.

What the roots do not cover: the commands that name no file still change the open scene and
`inspect_scene` returns it; a scene or preset's own `assets/` and `environments/` are the
repository's and are read when the scene is built (`open_scene`), not checked; the Sony and AirPods
bridge scripts `listener.head_tracker` starts are the repository's own; and a path is checked, then
opened, so another program that swaps a link in between can still win that race. The roots keep an
agent to the files it was given, not other software off the computer. A bridged app is not
confined by this server's flags beyond what its channel checks.

## Tools

In both modes unless said. Every tool's `inputSchema` in `tools/list` is the JSON Schema `schemars`
derives from the type its arguments are read into, so it cannot differ from what `tools/call`
accepts; no argument is accepted that the schema does not list.

| Tool | Arguments | What it does |
|---|---|---|
| `list_commands` | `filter?` | Every command and query: id, kind, documentation, the JSON Schema of its parameters and an example. The session crate's catalog (the app's, when bridged). `filter` matches id and summary. Needs no scene. |
| `open_scene` | `path`, `headphones?`, `seed?` | Headless only. Opens a scene as a stepped session, as `atrium-cli run` builds it (48 kHz, 512-frame blocks), in place of any open, and answers with `scene.describe`. |
| `execute` | `command`, `params?`, `gesture?` | `engine.execute`, or `engine.execute_merged` with a `gesture`: one command, answered with its `Outcome` (`changed`, `step`, `created`). A refused command changes nothing and says what to fix. |
| `batch` | `steps` (1 to 10 000) | `engine.script`: steps written as in a script file, `{"command", "params"}`, `{"query", "params"}` and, headless only, `{"advance": seconds}`. All are read first; it stops at the first failure and says its `step` and the `results` before it, whose effects stay. |
| `query` | `query`, `params?` | `engine.query`: a read-only query's answer as JSON. `command.check` with `params: {"command": {"command": id, "params": …}}` asks whether a command can run now, and if not why (`{"enabled": false, "reason": …}`), without running it; the channel's own `engine.check` is the same and also refuses a file outside the roots. |
| `inspect_scene` | none | `scene.describe`, `edit.history` and `scene.unsaved`, in one script. |
| `undo`, `redo` | none | `edit.undo` and `edit.redo` of the scene document. With no step to go to the command is refused (`there is nothing to undo`). |
| `render` | `seconds`, `path?` | Headless only. Advances the session and writes what it played as a WAV and a sidecar inside the write root; answers with the path, each channel's peak and RMS and the analyser's summary in dB SPL. The channel's `capture` on a stepped session. At most 600 s. |
| `capture` | `seconds`, `path?` | `capture`: the next seconds of what the session plays, as the output played them (after the master volume), written and measured like a render. Bridged it takes that long in real time; headless it advances the session, and is `render` by another name. |
| `analyse` | `file`, `from?`, `to?` | `atrium-cli analyse`: the one-screen summary of a WAV or MP3 (level, colour, texture, events, movement, space and, calibrated, loudness, sharpness, roughness) and the written report's path. |
| `compare` | `reference`, `others`, `parts?`, `ab?`, `match_colour?` | `atrium-cli analyse --compare`: where the others differ from the reference, in the same terms; `parts`, `ab` and `match_colour` also write files to listen to under `parts/`. |
| `screenshot` | `width?`, `height?`, `theme?` | Bridged only. `ui.screenshot`: an **image content block** (PNG, base64) and a text block with what the app says it shows. Sides are clamped to 16 to 4096 dp. |
| `ui_inspect` | `panel?` | Bridged only. `ui.inspect`: the app's controls as data (ids, roles, names, state, rectangles). |
| `ui_click` | `target`, or `x` and `y`; `role?`, `button?` | Bridged only. `ui.click`. |
| `ui_drag` | `from`, `to`, `role?` | Bridged only. `ui.drag`: each end a control or `{x, y}`. |
| `ui_key` | `key`, `modifiers?` | Bridged only. `ui.key`. |
| `ui_type` | `text` | Bridged only. `ui.type`. |
| `ui_scroll` | `target`, or `x` and `y`; `dx`, `dy` | Bridged only. `ui.scroll`; the app's scene list needs it. |

Headless, the `ui_*` tools and `screenshot` answer `isError` and say they need a running app and
`--connect`; bridged, `open_scene` and `render` say the app or player owns the scene, and
`batch` refuses an `advance` before any step. A headless server has no scene until
`open_scene`; the other scene tools say so.

`render` and `capture` answer with two text blocks: the JSON (path, sidecar, frames, rate,
channels, `levels` with peak and RMS in dBFS, `full_scale_db_spl`) and the analyser's summary.
Levels are the engine's calibrated dB SPL: `full_scale_db_spl` is the SPL of an RMS of 1.0, and
a capture is corrected for the master volume.

## Prompt and resource

`prompts/list` offers `atrium-listening`, and `prompts/get` returns it: the text of
`skills/atrium-listening/SKILL.md`, embedded when the binary is built (`include_str!`), so
there is no second copy. It tells an agent how to work with Atrium (open a scene, change it with
commands, record and measure instead of guessing, compare with `parts`, `ab` and `match_colour`,
report differences as loudness, sharpness and roughness, never claim how something sounds
without measuring, levels are calibrated dB SPL) and the safety rules. The same text is the
resource `atrium://skills/atrium-listening/SKILL.md` (`resources/list`, `resources/read`).
Names and the address are a fixed list; an unknown prompt or a prompt given arguments is
`-32602`, an unknown resource `-32002`. The prompt and the resource are the same in both modes.

## Protocol

JSON-RPC 2.0, one message per line. Revisions `2025-06-18`, `2025-03-26` and `2024-11-05` are
spoken; `initialize` answers with the one the client asked for, or `2025-06-18` if it asked for
another. Methods: `initialize`, `notifications/initialized` (and every other notification, which
is read and needs no answer), `ping`, `tools/list`, `tools/call`, `prompts/list`, `prompts/get`,
`resources/list`, `resources/templates/list` (none), `resources/read`. `serverInfo` is
`atrium`; capabilities are tools, prompts and resources, none of them `listChanged`. Lists come
in one page; a non-null `cursor` is `-32602`. The server answers one request at a time.

## Errors

- An unknown tool, or arguments that do not match the tool's schema (a missing or unknown field,
  a wrong type, `seconds` out of range, more than 10 000 steps, a click with both a target and
  a point): JSON-RPC `-32602`, with serde's or the check's words.
- An unknown method: `-32601`. Not JSON, or nested too deeply: `-32700`. A message that is not a
  request, a bad batch, or a line that is too long: `-32600`.
- Anything the session or the analyser refuses or fails at (a command's own checks, a path outside
  the roots, a missing file, no scene open, an app that cannot be reached): a tool result with
  `isError: true` and the message, so the agent can read it and correct. A failed `batch` is a
  JSON object `{"error", "step", "results"}`. A tool that panics is a failed tool too, and the
  server goes on.
- Bridged, a lost connection is said, the connection is dropped and the next call makes a new
  one. The app closes its connections when it moves its channel to a new engine (every scene it
  opens), and the server looks before it sends, so that is made again without a failed call.

## Limits

The input is treated as hostile.

| | |
|---|---|
| A line | at most 16 MiB; a longer one is read and dropped, answered `request too large` (`-32600`) and the server keeps serving |
| A JSON-RPC batch | at most 100 messages; more is `-32600`, none answered individually |
| A `batch` tool call | at most 10 000 steps; more is `-32602` and none is run |
| Nesting | deeper than 128 levels is a parse error (`-32700`) |
| A picture's sides | clamped to 16 to 4096 dp; a PNG over 8 MiB is refused and says to ask for fewer pixels |
| `render` and `capture` | `seconds` more than 0 and at most 600; a request is answered within 60 s plus the recording's length, or `timeout` |
| Files | only inside the two roots |

## A typical session

Headless, trimmed (`→` is what the agent sent):

```text
→ {"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"me","version":"1"}}}
→ {"jsonrpc":"2.0","method":"notifications/initialized"}
→ {"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"open_scene","arguments":{"path":"scenes/frog.yaml","headphones":true}}}
← … {"id":"frogs","name":"Frogs","spl":65.0, …} …
→ {"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"render","arguments":{"seconds":30,"path":"target/mcp/before.wav"}}}
→ {"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"execute","arguments":{"command":"sound.level","params":{"sound":"frogs","level_db":55}}}}
← … {"changed":true,"created":null,"step":"Sound level · Frogs"} …
→ {"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"render","arguments":{"seconds":30,"path":"target/mcp/after.wav"}}}
→ {"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"compare","arguments":{"reference":"target/mcp/before.wav","others":["target/mcp/after.wav"]}}}
← … the two files' level, colour, what is heard (loudness, sharpness, roughness), texture, … side by side …
```

The program is tested through the real binary in `crates/cli/tests/it/mcp.rs`: the protocol,
every refusal above, the roots, and the bridged mode against a stepped session behind a real
control channel with a stand-in for the app's `ui.*`.
