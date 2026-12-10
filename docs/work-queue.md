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
| 4 | Look settings in a live file, so a look is tuned in the bench without a build | done, d15ef17 (`crates/map-app/src/water.look`, 39 numbers; `world {"look": {…}}`) |
| 5 | Fast tests apart from slow picture checks | done, e71d7ca (`cargo test -p atrium-map` 2 s; `-- --include-ignored` before a commit) |
| 6 | Commit the work so far | done: 2dc8d9b (tiles), 8952a98 (map-app), 0533c45 (rule, queue, skill) |
| 7 | Shader: no colour step where a canal meets the river | done, d15ef17 (a test walks every join on the start map) |
| 8 | The surf look: wavy lines and lace instead of straight bars | done, 7637e5e (two rounds of taste in `water.look`): thin lines with gaps and a lace edge; see "The surf on the real beach" below |
| 9 | A real beach in the generator (gentler and deeper than 1:13 to 2.5 m) | done, 37dbb88 (generator: 1 in 50 to 1.5 m, then 1 in 100 to 2.5 m) and 7637e5e (app: the surf's phase from the depth alone) |
| 10 | Sandbanks in a wide river mouth | done, 4cc80bc (generator: bars by the Crosato and Mosselman 2009 predictor, two on the 30x26 start maps) and ee91686 (bench scenario `sandbanks-tiles`) |
| 11 | Depth of field: modes to switch, depending on zoom, a soft fade | done, to judge by eye: `F`, `--dof off\|mild\|tilt`, `world {"dof"}`; strength = tilt share (8 to 45 degrees) times zoom share (180 to 700 m across); numbers in `crates/map-app/src/frame.look`; scenario `dof-close-and-tilted-tiles`; see "Passes over the frame" in the README |
| 12 | HBAO, mild, with its own key | done, to judge by eye: `O`, `--ao on\|off`, `world {"ao"}`; numbers in `frame.look` (strength 0.6, radius 4 m, gain 3); scenario `ao-trees-on-a-dike-tiles`; debug views `circle` and `occlusion` |

After 12, not started without a word from Pascal: the next shaders (ground, trees).

## After the twelve (2026-12-10, evening): the surf at the river mouth

Pascal ran the app and showed four screenshots: at more wind part of the surf was missing at the
river mouth (blocks, rows that stopped dead in mid-channel, foam along the map's edge), and the
slope view had lines every 128 m. Fixed and committed on his word the same evening (see `git log`, "the surf at a river mouth"), not pushed. Three causes, each with its check:

- The water's field ended at the chunk's side, so the bed's slope was cut there. It now holds 16 m
  of its neighbours (`water_field::MARGIN_METRES`); a test compares every sample two chunks both hold.
- The surf's height came from the direction to the nearest shore, which is none on a bank facing
  away from the wind and jumps on a mouth's centre line. It now comes from a shelter map of the
  whole map (`shelter.rs`, debug view `shelter`, which replaces `shoreward`).
- The map's rim was a shore (foam along it). Water that reaches the rim is now carried past it.

Tools from his remark that the round took too long: `probe` takes a line in one call (`to_east`,
`to_north`, `step`), and the bench has the case on a few tiles (`river-mouth-headland-tiles-8ms`).
Ten bench pictures approved again (the sea ones) and the new one (reasons in `bench/approved/LOG.md`).

For him to judge: the mouth at 4 and 8 m/s (`--view 150,-430,420 --tilt 50 --turn 90 --wind 8,225`).
Where two coasts' rows meet on the mouth's centre line they make chevrons; `surf_smooth` in
`water.look` may now go up to 16 to round them (the rim no longer foams when it does). His word on the
passes: "depth of field mild is nice occlusion also nice". To show me his own window, start it with
`--control 0`.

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
- **The surf on the real beach (steps 8 and 9).** `sea-bay-tiles-4ms` and `-8ms` (real tiles, a curved
  shore and a corner between two coasts) and `--picture p.png --size 1440x900 --view 60,-180,260 --tilt 50
  --turn 90 --wind 8,225` for the start map's west coast. Several thin foam lines follow the shore round the
  corner and are continuous across chunk edges; at 12 m/s the whole 2.5 m shelf breaks and still reads as rows.
  Not like the sketch: its lines are slantwise with more lace, ours are parallel to the shore; the rows have a
  sharp corner where two coasts meet. Only stills were judged.
  The debug views `shelter`, `slope`, `phase` and `near` (key `D`) show what the surf is made from.
- **The sandbanks (step 10).** Bench `sandbanks-tiles`, and the start map's mouth:
  `--view 300,-400,330 --tilt 50`. Two bars, the water runs round them (`D` to the flow view).
  Chosen, not measured: the sand's grain (0.25 mm), the river's roughness and a bed slope of 1 in
  10,000 in the predictor; a bar 7 times as long as wide (from a modelling paper). The fastest
  water between the bars is 1.8 m/s on some seeds, which is high. In a small scenario the bars
  run the whole length of the river.
- **Depth of field and occlusion (steps 11 and 12).** `F` steps off, mild, tilt; `O` turns the
  occlusion on and off; both are off by default. Close and tilted is where they show:
  `--view 334,-345,130 --tilt 55 --dof tilt --ao on`. Known: a tall tree's crown stays sharp while
  the ground behind it blurs; the occlusion is plain at the feet of trees and faint at dikes and
  banks (the relief is low); it costs about 2.2 ms a frame at 1440x900, the depth of field 0.4 ms.
  The numbers are in `crates/map-app/src/frame.look`. The keys were never pressed by hand.

All twelve steps are done. From here the standing rule holds again: nothing is committed unless
Pascal says so in that message.
