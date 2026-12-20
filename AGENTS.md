# Project instructions

## Crate architecture: narrow seams, enforced by visibility

A crate boundary exists for one reason: to bound the blast radius of a change. Everything
below serves that, and nothing below is worth doing for its own sake.

**A boundary is only as real as what consumers route through it.** That is measurable, so
measure it — do not argue it. After any extraction, grep for the crate's implementation
types outside the crate:

```sh
rg -n "ImplType|OtherImplType" --glob '!crates/<crate>/**' --glob '!target/**' .
```

Any hit means the boundary is decorative and the work is not done. Two lessons from the
voxel crates (removed from this repo; last present at commit `de1754f`):

- A facade that is present but routed around is worse than none. A renderer crate named
  three of a sibling crate's implementation types across four files while a four-method
  facade sat unused. The grep above is what found it.
- A trait layer with five implementations and zero consumers outside its crate, three of
  them 18-line presets delegating to a fourth, is speculative surface. The crate was good;
  that layer of it was not.

This is an Atrium project convention layered on top of—not a replacement for—the
[Rust API Guidelines](https://rust-lang.github.io/api-guidelines/). Every crate must still
follow those guidelines for visibility, private fields and invariants, common trait
implementations, standard conversion traits, object-safe traits where trait objects are
intended, input validation, documentation, and future-proof public APIs.

The default layout:

```text
crates/<crate>/
  src/
    lib.rs          # stable public facade and reexports only
    api.rs          # stable contracts, requests, outcomes — no backend types
    state.rs        # runtime state and configuration
    gpu.rs          # GPU/backend binding and resource conversion
    <domain>/       # one implementation file per mapping/provider/algorithm — PRIVATE
    adapters/       # only once a SECOND implementation exists; see below
```

Rules:

- **Visibility does the enforcing; traits only describe.** Making a module private is what
  makes reaching into it impossible. A trait with one implementation describes a contract
  nobody can violate anyway. Prefer `mod foo;` with one `pub` type over
  `pub mod foo;` plus a single-impl trait — and reach for the trait when a second
  implementation or a `&dyn` consumer actually arrives.
- **`adapters/` is pulled into existence by a second implementation, never prescribed.**
  Prescribing it up front is what produced a 5-line `gpu.rs` doc-comment placeholder and a
  fabricated `AnalyticProvider` whose `shader_source` returned a module reading four
  textures it would never populate — selecting it would have bound nothing, and nothing
  caught that because nothing constructed it. One honest implementation in a private
  `<domain>/` module beats two where one is invented to fill a directory.
- **No speculative surface.** A `pub fn` with no caller is the same failure as a placeholder
  file. If keeping one alive requires inventing a consumer, delete it instead.
- **Keep the decision pure.** Separate *what should happen* from *doing it*, so the policy
  is testable without a device. `EnvironmentRequest::invalidation_since` is the model: it
  turned "what does a head turn cost" from a frame capture into five unit tests.
- `lib.rs` exposes stable contracts and selected implementations; details stay behind module
  boundaries. Compatibility reexports are allowed during migration, but they do not replace
  the facade — and per the project's standing rule, they are removed in the same change,
  not left as a forwarding layer.
- Public consumers depend on resolved contracts, not on backend, platform, output-depth, or
  algorithm `match` statements scattered through the renderer.
- Each independently selectable mapping, provider, curve, node, or conversion gets its own
  source file. A large `mod.rs` may declare and reexport modules, but must not become a
  catch-all implementation file. Where Rust needs one exhaustive `match`, put it in a thin
  `dispatch.rs` that delegates to the per-implementation files — the compiler still refuses
  an unhandled variant, so completeness stays machine-checked while bodies stay separated.
- **The crate README is a design record, not a summary.** State what is deliberate and
  counter-intuitive so a future reader does not "fix" it — a "decisions that look wrong and are
  right" section is the model, and each entry should say what it cost to learn.
  Record known gaps honestly, including what blocks them.
- A plan is not completion evidence. Before reporting completion, verify the promised tree
  with `find`/`rg --files`, run the relevant crate tests, and run dependent crate checks. If
  a promised module is still a placeholder or missing, report the work as partial and
  continue or say exactly what remains.
- Small/trivial crates may opt out of the layout with a short justification in the crate
  README; the exception must not be used to keep a growing implementation monolithic.

### Module cycles

Rust forbids crate cycles, so a dependency cycle inside a crate is a boundary you cannot
draw later. `scripts/dep-cycles.py` reports them. Two things it taught us worth
remembering: strip comments and `#[cfg(test)]` before believing a dependency graph — doc
links and test-only imports inflated one crate from a single cycle to an apparent 32-module
tangle — and a cycle is usually one type living in the wrong module, not a design problem.

## Development loop: MCP first, fast iteration

Decided by Pascal on 2026-12-10, after a day in which every change to the map app's water went
through a build round of 17 to 45 minutes and each problem was found one at a time by eye. The
rule: the loop from an idea to seeing it must be short, and an agent must be able to see and
drive what the person sees. This holds for every app in this repository, by default.

- **MCP first.** A new capability of an app is a command first, reachable three ways that share
  one implementation: a key or control in the app, the command line, and the app's MCP server
  (bridged to the running app over its control channel, and headless). The sound side is the
  model (`docs/mcp.md`, `crates/session` control channel, `crates/cli/src/mcp`). If an agent
  cannot take a picture of what the person is looking at, ask what is under a point, or set the
  state it wants to test, build that before the feature that needs it.
- **Show the problem, do not guess at it.** Before a round of tweak and look, build or use the
  view that shows the cause: what a shader is given (depth, flow, kind), a probe, a measured
  number. Two generator bugs looked like shader bugs for hours because nothing showed that the
  depth was zero across a river mouth.
- **Smallest scene first.** A look is built and judged in the bench on a scenario of a few tiles
  or of faked surroundings, with live reload, and only then on a whole map
  (`crates/map-app/README.md`, "Shaders and the bench"). A change that is only data or shader
  text must not need a rebuild.
- **Rebuild only what was touched.** In the program: a change redraws and recomputes what it
  affects and nothing else (the pieces and their fingerprints are the model), and a new feature
  says what it costs per change. In the build: `cargo build -p <crate>` and `cargo test -p
  <crate>` of what changed, from the repository root, never the whole workspace as a habit.
- **A check finds the class, not the case.** When a person finds one wrong place, add the test
  or scenario that finds every place of that kind (every join of water with water, not the one
  canal).
- **Small rounds.** A fix of a few lines is made directly, not briefed to an agent. A brief has
  one goal and asks for measurements only where they matter. Show the person something after
  each round.
- **Clean up after every task.** Before a task is called done: no stray or empty files, no
  scratch builds, copies or baseline binaries left behind (in the repository, under `target`,
  or in a scratch folder), no `.new`/`.diff` pictures, no dead code, stale comments or README
  lines about what was removed, and the work queue (`docs/work-queue.md`) says what is now
  true. An agent that made a scratch thing removes it or names it in its report.

### Sound goldens

Before committing a change that can alter a sound (engine, preset, recipe, scene, analyser),
run `cargo run --release -p atrium-cli -- goldens`. A golden proves a sound unchanged, not
right: bless an intended change with `--bless <name> --reason "…"` in the same commit, never
to silence a failure you have not understood. See `goldens/README.md`.

## What a round costs: sessions, helpers, checks, records

Measured on 2026-12-20 from the transcript of the session that built the chalk and Cornish coasts
(Pascal: "it takes lot of tokens ... what is holding us back"). Of 282 million effective tokens,
115 went to 39 helper agents (97 of them to the 31 on Opus), 100 to reading the conversation again
at every one of 4,750 steps (250,000 tokens of history a step, 39 compactions), 40 to rebuilding
the context and to the instructions, and 27 to the work itself: code, commands, thinking, command
output, 743 pictures. So the cost of a round is decided by where it runs, far more than by how the
code is written.

- **One task, one session.** A task begins in a fresh session and ends with its commit. The
  handover is what the repository already says: `docs/work-queue.md`, the crate README, the code.
  If a task cannot be started from those, the record is what is missing; fix that, do not carry the
  conversation. A lead session that plans a task hands it to a fresh session with a brief, and does
  not build it in a context of 200,000 tokens.
- **Helpers on the cheapest model that can do it.** Sonnet for building, Haiku for mechanical
  work (renames, moving files, drawing pictures). Opus only when Pascal asks for it, for that round.
- **A brief is the design, decided.** One goal, the files and functions to build on, the points
  that are easy to get wrong with the reason, and the command that says it is done. A helper that
  has to find the design out reads the whole crate to do it.
- **Checks before pictures.** For anything a seed or a hand can vary, write the check over many
  maps first (four sizes, forty seeds: `crates/tiles/src/start/tests.rs` is the model) and look at
  pictures after it passes. Three faults of the new coasts showed on 1 map in 160 and in no picture
  anyone had looked at.
- **Text before pictures, one picture before many.** A map as text and a count of its kinds answer
  most questions about a generator and cost a hundredth of a render. When a picture is needed, one
  of the smallest map that shows the thing.
- **The quick test while working, the whole suite once.** `cargo test -p <crate> <module>::` in
  the loop (the start tests take under a second), the crate's whole suite before the report.
- **A record says the decision, not the round.** A README entry is what was decided, what it cost
  to learn and what is still missing; the work queue gets a few lines. The story of how it was found
  belongs nowhere. A commit message says what changed and why in a few lines; the README holds the
  rest.
