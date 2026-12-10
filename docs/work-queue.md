# Work queue: map app

What is running, what is next and what is done, in order. Updated after every round.

**Standing instruction, Pascal 2026-12-10:** "i would want you to be able to finish and commit
after 1~12 steps alone i can check it later", and "i want to focus on developer speed and
debugging and developer tools so we can easier change and pivot". So steps 1 to 12 are worked
through without waiting for him, each committed when it is finished and checked; he judges the
result afterwards. Nothing is pushed. The rule for how the work is done is in `AGENTS.md`
("Development loop: MCP first, fast iteration").

**Agreed defaults, Pascal 2026-12-10 ("Yes, use defaults"):**

1. One commit per finished step, on `main`, never pushed; his own untracked files stay out
   (Blender files, sketches, music sources, `assets/song`).
2. Step 9: the generator's beach is changed to a real Dutch profile from published figures if
   the bench shows the surf is better on it; before and after pictures go in this file.
3. Step 10: the generator places sandbanks by itself where a mouth is wide.
4. Looks only his eye can judge (surf, depth of field, HBAO): at most two rounds each, the knobs
   left in the live settings file with the best values found, then on to the next step.
5. The app window may be opened on his Mac briefly to take pictures of it in motion, and is
   closed again each time.
6. The map app's MCP server is added to this project's Claude configuration.

A step that needs a decision only he can make is noted below, skipped, and the work goes on.

**Also his, same day:** "also important clean up after every task". Each step ends with a clean
up (see `AGENTS.md`, "Clean up after every task") before it is committed.

## Queue

| # | Step | State |
|---|---|---|
| 1 | MCP server for the map app (commands, control channel, snapshot key `P`) | done, 8952a98 |
| 2 | Generator: no bank where water meets water (canal into river, and every other join) | done, see `git log` ("where water meets water there is no bank") |
| 3 | Debug views of what a shader is given (depth, flow, kind of water) | done, e71d7ca (key `D`, `--debug`, `world {"debug":…}`) |
| 4 | Look settings in a live file, so a look is tuned in the bench without a build | running |
| 5 | Fast tests apart from slow picture checks | done, e71d7ca (`cargo test -p atrium-map` 2 s; `-- --include-ignored` before a commit) |
| 6 | Commit the work so far | done: 2dc8d9b (tiles), 8952a98 (map-app), 0533c45 (rule, queue, skill) |
| 7 | Shader: no colour step where a canal meets the river | running |
| 8 | The surf look: wavy lines and lace instead of straight bars | |
| 9 | A real beach in the generator (gentler and deeper than 1:13 to 2.5 m) | running (the bench showed several rows of surf on a faked 1:50 beach against one or two on 1:13) |
| 10 | Sandbanks in a wide river mouth | |
| 11 | Depth of field: modes to switch, depending on zoom, a soft fade | |
| 12 | HBAO, mild, with its own key | |

After 12, not started without a word from Pascal: the next shaders (ground, trees).

## Parked

- Raising land more than once (a cap of three levels was proposed).
- A share code for a map started from one tile.
- The remaining 0.45 s wait after placing a tile (whole-map `Layout::new` and `pieces()`).
- Modelled assets for trees, reeds, bridges and fences.
- Sounds on the map: stand somewhere and listen.

## Done (2026-12-10)

- Living water with a look per kind; all inland water flows to the sea, the river has a flow
  field; a wind (speed and direction) that sets waves and ripples; the bed runs on through a
  river mouth; the shader bench (scenarios, live reload, approved pictures, a sheet); the WebGPU
  and WGSL specification skill; the surf zone from the physics (several rows, nothing breaking in
  deep water). Committed.

## For Pascal to judge when he is back

Filled in as steps finish: what to look at, where, and what I was unsure about.

- **The MCP server (step 1).** `atrium-map --control 0` starts the window with the channel on;
  `atrium-map call probe '{"east":552,"north":-287}'` asks what is at a point; `P` in the window
  saves a snapshot with its exact camera. Registered for this project as `atrium-map` (loads in
  a new session). Not tried by hand: the `P` key, the pointer after a real click, painting
  through the channel. A skill `.claude/skills/map-shaders/` appeared in the repository during
  the day and is not mine; it is left untracked for you to decide.
- **Where the canal meets the river (step 2).** `--view 334,-345,60 --tilt 50`: the mouth is open,
  no bank line across it. The canal is deeper (2.0 m) than the river (1.5 m), so a darker tongue
  reaches into the river; `STRETCH_IN_WIDTHS` in the generator shortens it if it bothers.
- **Debug views (step 3).** `D` in the window or the bench steps through depth, flow, kind, sea
  share, wetness, fill. `kind` and `fill` are approximate (the water's texture has four channels
  and no kind); `probe` gives them exactly per point. The `D` and `P` keys were never pressed by
  hand.
- **The surf (bench, `sea-faked-1-50-beach-*`).** Rows come from the physics now, but they are
  straight bars with blocky foam, far from the sketch. Step 8 continues it.
