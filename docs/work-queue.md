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

## Left over from 2026-12-25, to pick up later

Pascal, 2026-12-25: "we should not start new things, try finish off what we have made now, record any left over
task so we can pick it up later". Everything of that day is on the branch `look-all` (pushed). Local `main` was fast-forwarded to it the same day, on
Pascal's word after he had watched the three coasts in the window, and is not pushed.
This list is the hand-over: each line names the section or the document that holds the rest.

**First, for Pascal (nobody has done these):**

- Watch the weather, the animals, the dew and the fog in the live window. All of it was judged from bench pictures
  and clips only.
- Run `atrium-map --sound` once, on headphones: the window's sound thread has never played on a sound device. Then
  `atrium-map --sound --sound-on 5.1` on a device with six channels, or play a six-channel `--sound-render`: does the sea
  lie on its side, is there a hole behind between the surrounds, and is what the walker faces the right front?
- Decide: whether the map app takes the room set up in the sound app (its speakers' places and calibration; now a default
  room), and whether it plays on a receiver, which the 5.1 needs where the Mac has two channels.
- Hear: the map's sound is 6 dB softer at the same volume than it was, on headphones too, so that a gale's surf does not clip
  (map-app README, "On the speakers"). Turn it up, or say it should be less.
- Decide: the voices that are missing (buzzard, crow, stork and every animal; only gull, four songbirds, frog and
  crickets have recordings), how thunder and rain sound (parked), and whether a dike or a wood should shadow sound.

**Merged after this was written:** the hitches (`claude/smooth-frames`): nothing slower than half a millisecond
runs on the frame's thread because the clock or the weather moved; what it left is under "Left over on smooth frames".
And showers and wet ground, weather step 4 (`claude/weather-showers`), with its list "Left over on showers and wet
ground".
And the stormy sea's old faults and the tree colour before sunrise (`claude/weather-old-faults`), with its list
"Left over on the stormy sea".

**Not started:**

1. What the thunderstorm (built, map-app README) left out on purpose: the sea's swell that stays after the wind, hail, and
   its sound (sound step 5 reads `Flash::thunder_at`).
2. Sound step 5 (`docs/map-sound-plan.md`): thunder. Steps 1 to 4 and 6 are built; 6 is the 5.1, `--sound-on 5.1`, front
   is what the walker faces (map-app README, "On the speakers").
3. GPU savings: the water and the near tufts are done (in `look-all` and local `main`, not pushed; a mixed-land frame at
   2560x1720 13.2 to 10.3 ms, a sea bay 17.0 to 8.8). The far ground mesh is built too:
   100x100 from map height, the frame's pass 10.4 to 8.0 ms, the ground's meshes 357 to 36 MB (map-app README,
   "Far ground, far grass and far trees drawn as far as they are").
   The wide heath's plants are done as well (2026-12-25): 5.3 to 2.4 ms at high quality, no approved picture changed (README,
   "Grass and flowers", "A tuft's colours are worked out once"). Open there: at high every tuft keeps its nine points
   however small it is; how many are wholly hidden is not counted. The profile measures at high, a window starts at low:
   `--quality low` measures that.
4. The rest of weather step 6 is built: the drizzle sky is one even layer, and the shadow drawn under a tree sways with
   its crown.
5. The look, after Manor Lords (Pascal, 2026-12-26, with six stills and https://youtu.be/4g3V6nL51fs at 356 s and
   1218 s: "our game/ views are starting to get closer", "im not saying we need to go this route 1:1 at all", "light
   and depth and that look is worth to see if it can improve our game"). Agreed: painted, with real light. Take the
   light, the depth and ground that looks used; not the realism of surfaces, which would fight his painted models and
   our own renderer. To try, smallest first in the bench and beside a still: land and haze that go on past the map's
   edge (what a walk lacks most), haze by distance on the land itself, long soft shadows under a low sun, water that
   mirrors sky and trees, mown and worn ground. Not costed.
   Changing to the drawn map when zoomed out far: first not wanted, then wanted for big maps (same day); it is item 7.
   Its first round is merged (2026-12-26, on Pascal's word after the pictures and the bench window): land that goes on
   past the map's edge to the horizon (`surroundings/`), and a walk's haze by the weather's own visibility, bluer before it
   is paler (`haze.rs`). 0.1 ms a frame at 2560x1720; views from above are unchanged. README, "Land past
   the map's edge, and the haze of a walk". Left: the nearest land past the edge is flat patches with straight edges, the
   ground just past the edge is bare of plants, far things throw no shadow, and the far sea is one flat tone.
6. A map of the Posbank (Pascal, 2026-12-26: "I would like when al is done to do a 2x2 km heath and big part of the forst of the
   Postbank", then "Might be oke to do 5x5 km", then "We could do 150 now might be just fine to at least start with"; the first
   box was too far north: "i was hoping more for the area around 52.02660786056496, 6.017119551193971"). Built, both centred on
   that point (tiles README, "An inland box from the same two commands"). Pascal, the same day, from the pictures: "Heath map
   only": the heath at real size is the Posbank's map, the 5 km map stays as it is.
   - `art/map/tiles/posbank.map`, 5 by 5 km at 150 m a tile, 1 359 tiles (wood 777, heath 311, pasture 202, crop 36, lake 22, sand 10,
     orchard 1), heights in proportion: true slopes, but the relief is as high as one tree and the hills hardly show. It lays out in
     0.6 s and takes 0.9 GB.
   - `art/map/tiles/posbank-heath.map`, the 2 by 2 km in its middle at real size, 5 412 tiles (heath 2 852, wood 2 134, pasture 408,
     sand 16, lake 2), real heights: hills and trees both right. 2.5 s and 2.9 GB.
   Not chosen for the 5 km: the real metres (the same command without `--in-proportion`: the hills and the view over the river
   plain show, up to 39 degrees steep where the world has 9). 5 by 5 km at real size is about 34 000 tiles, by that some 16 s and
   15 to 18 GB (not tried); it waits for item 7.
   Its look lacks: pine and beech woods (one wood kind, though the generator knows the species), the sandy paths and roads (TOP10NL
   has them as `wegdeel`, not read), villages and the pavilion, drift sand that is not dune, heather that is a low shrub and blooms only
   in August, single pines and birches on the heath, ponds above the one water level, a drawn hedge (now a flat dark stripe round
   the pastures), a map's edge that does not fall off in a saw on high land, and the red deer, the sheep flock and the
   Highland cattle.
7. A big map held by what is seen, and the clean drawing for what is far (Pascal, 2026-12-26: "I wonder why we
   always need to keep all of it in memory when far away we could just show the manor lords idea of maps more like
   svg"; then: "queue first then yes memory part good idea but our should not be paper but svg"). After the rest of
   this list, in this order:
   - **The clean drawing as a layer again: built** (the same day, out of order, because it was a fault: the
     `drawing` layer had become the look's ground with its textures, without contour lines, and woods were black).
     `drawing` is the generator's SVG on the relief with its contour lines and heights, `ground` the look's painted
     ground (map-app README, "Three layers of the same map"). A frame of it is 1.3 ms where the look's is 9.8; a
     chunk shown only so needs its picture and mesh. Everything is still held for every chunk.
   - **Far chunks hold only that drawing.** Step 2 of "What the numbers favoured first" below: by the figures of
     2026-12-20 a chunk holds 3.1 to 3.7 MB and its picture is 0.1 MB of it; the meshes, the water's fields, the
     trees and the plants' fields (2.7 of 75 m Texel's 6.2 GB) need not be held for a chunk that is far. The
     generator's own pieces (3.1 GB there) are step 3, streaming, and not this.
   - **Zoomed out is the drawing, and a click jumps in** (his words: "you zoom out and you see the map and then
     you click in a region you want to view and jump to that part zoomed in skipping the part that forces you to
     render whole map form above"): above a height the whole map is shown as the clean drawing, a click on a part
     of it goes straight to that part close up, and the whole map is never drawn in the full look from above.
     Not paper, as that game's is: our own SVG.
   - **The full look has a most height, and under it one goes anywhere** (Pascal, same day: "If your zomed in to x
     mount where you see the map in detail you can still go all places but this is less hex so we can optimize for
     it more easily"): from above the full look is shown only up to a set height; under it one pans over the whole
     map without borders, and over it the view is the drawing. So the most chunks ever in the full look is a fixed
     number, whatever the map's size, and the budget of memory and of the frame is set for that number. The height
     is not chosen yet: measure what it holds at a few heights first.
   - **The parts one clicks are regions, and only from above** (Pascal, same day: "I would like to see if we can do
     regions this just for top down if where first person we can still travel openly"): the zoomed-out drawing is
     divided into regions with drawn borders and a click goes to one; a walk knows no regions and crosses the
     whole map freely, so what is held follows the walker and not a region. How to divide is not decided (he:
     "Just don't know how to divide it nicely like that with the lines"). To try first, as a drawing over a few
     maps: grow regions from villages and landmarks over the tiles with rivers, roads, dikes and wood edges dear
     to cross, and smooth the borders as the footpaths are.

**Open on what is built (each section has the whole list):**

- The animals' colours are their scans' again (2026-12-26; map-app README, "Animals": the bake's reach, the light's gain,
  `compare-to-scan.py --check`). Open: the birds of the air and the landmarks still have white mixed in
  (`landmarks::lit`): a crow is twice as light as its picture, the buzzard loses a third of its colour, a pale lighthouse
  hardly changes. To do: the animals' gain for the birds first, then the stork's `white` (0.96) measured again; the
  landmarks after that, by eye. The far models carry a picture the app never reads (it uses the near one's): leaving it out
  saves half the animals' 26 MB. Cows have two coats, black and his scan's brown; that brown is dark and greyish, and a
  redder one, as red Holsteins are, is a new `cow-brown.png` if he wants it.
- Animals ("Animals on the map"): only the stork takes wing: heron, goose, mallard (drake and duck) and swan need a flying model from Pascal
  (what each needs: README, "A stork takes wing"); no animal flees out of its chunk on the ground; several
  flight distances and every fleeing speed are by eye; no seal swims; a grazing cow's muzzle and the trailing foot of a walking water bird go into the ground; the grazing drift and several speeds are by eye; the cost with shadows
  (0.2 ms a frame for 590 animals) was taken on a loaded machine.
- Timber props ("Timber props"): a fence reads as bare posts from afar; nobody walks on a bridge's
  deck; the reed screen.
- Birds ("Birds over the map"): no landing, the gull's roll-out.
- The weather over time, dew and fog ("A more realistic weather"): dew costs 0.2 ms against a budget of 0.1
  (what is left is its look);
  no source for how wide a sea fog's front is; how fast a ground fog deepens is by eye, though there is a figure now.
- Sound ("Sound on the map"): the surf's absolute level is unconfirmed (3 dB either way); a table of measured
  offsets stands between a bed's level and a preset's; front against back is measured (a head takes 1 to 3 dB from behind,
  the speakers nothing) but not heard; the sounds are found from
  the build's repository path; masking is not worked out; whether the map app wants a Cargo feature `sound`; rain on
  anything but leaves is heard as rain on gravel, the only open ground that was measured.
- The engine's test `head_tracking::opentrack::tests::a_moved_listener_turns_from_where_it_was_moved` failed once
  with "Address already in use" and passes alone: its "free port" is not safe when test runs overlap.

## Animals on the map (2026-12-25, built)

Pascal asked for all his animals to be in the game, moving naturally, with everything still smooth. Built: sheep,
cows, mallards, mute swans, geese, heron, standing stork, hare, fox, roe deer and grey seal (map-app README,
"Animals"; `crates/map-app/src/animals/`, models in `art/map/animals/`), bench scenarios `animals-*`, in
`look-all`. A second round (2026-12-25, in `look-all`, its seven changed pictures approved; its cost with shadows,
0.2 ms a frame for 590 animals, was taken on a loaded machine and wants measuring again):
black cow patches, shadows by the trees' rule, heads lead a turn, the fox trots its edge and sits, water birds
paddle each its own course, flocks drift, neck joins, planted feet. Not done: no herd leaves its chunk,
no animal walks through a gate, no seal swims, and only the hare's gaits were taken from slow-motion film.

A third round (2026-12-25, in `look-all`): an animal notices a person who walks near, lifts its head,
moves off or flees and comes back; in a gale or heavy rain with wind the grazers bunch with their tails to it, the birds
sit it out and hare and fox are gone (README, "What an animal does when somebody comes", with the distances and their
sources; checks over 160 maps in `animals/reaction_tests.rs`; scenarios `animals-flee-*` and `animals-storm-sheep-tiles`).
Not done: none leaves its chunk, nothing hears thunder.

A fourth round (2026-12-25): the animals seen close. The hare, fox and roe deer have legs of four bones that fold as
theirs do, the heron's neck is closed, the bellies of sheep and cow no longer hang on their legs, the cow's front knees
bend the right way in its run, and every far form is one closed skin (README, "The skin and the legs seen close"; checks
over every pose of all species in `animals/skin_tests.rs`). The hare's hop and run were then made again from film: the
back humps and flattens and the rump goes over the shoulders. Open: what is listed at the end of that section, with what a
remodelled hare would need.

A fifth round (2026-12-25): the stork takes wing from a walker, comes back and lands into the wind, the standing and the
flying stork being one bird; mallards and swans walk ashore where a bank lets them (README, "A stork takes wing" and
"Animals"; checks over 160 maps in `animals/wing_tests.rs` and `shore_tests.rs`; scenarios
`animals-storks-take-wing-tiles`, `animals-swans-walk-ashore-tiles`). Open: the five flying models listed there.

Mallards, swans and swimming geese keep 50 m from the sea's water and the tide's reach up a river (2026-12-26, README,
"Animals"; check over 160 maps in `animals/fresh_tests.rs`). Open: a tile of sea painted just over a chunk's side does not
move the birds of the chunk beside it until that is drawn again.

Every animal's feet are on the ground or on the water's bed, and a heron wades in at most 0.3 m (2026-12-26, README; check over
160 maps in `animals/feet_tests.rs`). Open: on the start maps geese go onto the water only from a walker, never by themselves.

Four small faults (2026-12-25), each with a check that finds every animal with it: nothing that lies or sits is in the ground
(`animals/ground_tests.rs`), no pose jumps from one frame to the next in any animal's life (`animals/smooth_tests.rs`), a stork
points into a crosswind (`birds/tests.rs`). Open: a grazing cow's muzzle and a walking water bird's trailing foot go into the
ground, and a lying cow's tail is one straight bone (README, "Lying and sitting").

## The rocky foot of the Cornish coast (2026-12-24, built)

Broken rock in stretches (apron, uneven ribs, islets), bare rock shoulders and boulders at the foot of slate
(`Cliff::reefs`; tiles README and map-app README "The rock at the foot"). Start rules and share codes unchanged, chalk
and Dutch untouched. The three slate bench pictures are approved (2026-12-24). 1.0 to 1.3 ms a frame over
the smooth wall (aim 0.5). From a walker's height no see-through gap and no black sliver is left (2026-12-25; it was paint,
not open mesh, and is checked over forty maps of four sizes). The stone is chosen (Pascal
2026-12-24, the one closest to the sketches). Still to go: slate's unused bands (`slate_bed`, `slate_bed_strength`,
`rock::slate_bands`). Missing against the sketches: slabs running diagonally down to the sea (needs the wall's shape), wider white water, high stacks, a weed band, boulders under
2 m, a rock platform at low water (the bay dries to sand), the engine house.

## A stormy sea (2026-12-24, built, in `look-all`)

In a strong wind: short crossing waves, white horses by the measured share, foam of many sizes read from pictures baked
at the start, short broken streaks, a wide surf with run-up, seething water and spray at steep shores, a gale's haze (map-app
README, "The storm"). Pascal approved the beach and headland storm scenes and the five changed sea pictures
(2026-12-25). The thin dark arcs of `storm-estuary-tiles` (the crest of the bar had no surf) are fixed, and its
picture approved (2026-12-25). **Cost at 2560x1720: nothing at
4 m/s, 1.5 to 1.7 ms at 20 m/s (aim 1.5); the fix adds 0.1 ms at most.** Open: surf rows weak on a flat beach, waves a tone and not a height.

## Queue

**Irish and English beaches (2026-12-24; Pascal chose Irish first: Portrush, then Ballybunion).** Figures, feature lists and an order
for Portrush, Ballybunion, Northumberland, Norfolk, red Devon and Chesil: `docs/irish-and-english-beach-figures.md`.
Built (2026-12-24, first step of Whiterocks, in `look-all`):
raised rock behind a sand beach at the sea ends in a cliff wall, with no foredune before it (tiles README, "Raised
rock behind a sand beach"). Bench `chalk-` and `slate-behind-a-beach-tiles`, approved 2026-12-25. Still to do for the
coast: the coast itself, arch and stack models, basalt. Second round done: one ragged wall round the beach's end,
a foot of rock models (chalk falls and lone blocks, slate boulder heaps) and a shingle band, the chalk blocks toned to
the wall (changes the sea cliffs' falls too; approved 2026-12-25). Third round (2026-12-25, in `look-all`,
its picture approved): the slate's foot has no slivers of sand and the boulders the wall's tones (README, "Raised
rock behind a sand beach"). The see-through gaps and black slivers
between the slate's blocks at walker's height are gone (2026-12-25; map-app README, "The rock at the foot").
The other coasts are not built; their shared new pieces would be arches and stacks, and a tide per coast.

**The sixteen looks together (2026-12-24, branch `look-all`, not on `main`).** Every kind of land has a look of its own
after the sketches, each made on its own branch (`claude/look-*`) and merged here. Sixteen bench scenes compared with
their own branch: the same, but where a neighbour's new look shows. A bridge over sand keeps its deck. Pascal
approved the 90 changed and new bench pictures the same day.

- **Cost, 2560x1720, old against new on a quiet computer:** +0.2 to +1.6 ms a frame in most scenes, slate +2.2 (9.2 to
  11.4), sea bay +1.6 (14.5 to 16.1). About half a millisecond is paid by every kind, also where nothing of its own
  changed: one ground shader and one tuft shader held all looks (making the tufts went from 0.6 to 1.0 ms).
- **Faster since:** a chunk is drawn with a version of the two shaders that has little more than its looks, the picture
  unchanged: 0.3 to 1.4 ms a frame less on 9 of 11 scenes (pasture round a pond 5.8 to 4.8, slate headland 11.3 to
  9.9), nothing on a reed marsh and on the swatches of every kind. Map-app README, "A chunk pays for its own looks".
- **Fixed after:** a reed marsh's creeks have its pools' water, slate and hay have no contour lines or heights, and the
  dunes' grass is tussocks from afar (0.1 ms at most).
- **Fixed after the before-and-after sheets:** no height labels on chalk, hay rows that run on into the distance, a
  meadow's flowers from afar, no cream rim along a beach. No measurable cost.
- **Then:** no height labels or contours on raised pasture. **Still off:** a height on raised heath leaves a thin cream ring.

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

## Lessons from Catlike Coding's Hex Map (2026-12-10, night)

On his word, eight readers went through all 47 pages (the 27 tutorial parts and releases 2.0 to 5.8) and
wrote `docs/hex-map-lessons/`: one file per group of pages, and a `README.md` with one line per page, what
is worth doing now, what matters when maps grow, what does not fit, and what the reading found in our own
project. Nothing in the code was changed. Three stale passages in the two READMEs were corrected (the
river mouth as a bar, two bullets run together, the order of the layout's steps). Not committed.

Found in our own app and left open, his to decide (the list and the checks are in that README): a `.map`
file does not hold the layout seed; a Shift-drag keeps painting under the palette; `paint` over MCP is one
tile per call, there is no stroke; the save is not atomic.

## The order from here: performance first, then features in groups (Pascal, 2026-12-10, night)

His word: "best to focus on performance first the group features so support for bigger maps for example".
So the next work is making the app hold up on bigger maps, and the features of the lessons come after it,
a group at a time. Nothing is built yet; this is the first measurement.

One wood tile painted in the middle of a start map, seed 1, release, this Mac, 13 draw threads
(`--picture p.png --size 800x600 --start <size> --seed 1 --paint <row>,<column>=wood --patched --timings`):

| start map | tiles | chunks | layout | pieces | chunks drawn again | read and draw | the edit, in all | frame | held (meshes, water, trees) |
|---|---|---|---|---|---|---|---|---|---|
| 20x16 | 320 | 30 | 50 ms | 138 ms | 8 | 100 ms | 0.29 s | 3.2 ms | 31 MB |
| 30x26 | 780 | 56 | 131 ms | 345 ms | 12 | 137 ms | 0.62 s | 4.2 ms | 63 MB |
| 44x36 | 1584 | 108 | 246 ms | 744 ms | 51 | 453 ms | 1.48 s | 4.7 ms | 112 MB |
| 60x50 | 3000 | 165 | 704 ms | 1479 ms | 23 | 231 ms | 2.43 s | 7.2 ms | 209 MB |
| 70x70 | 4900 | 270 | 1056 ms | 2719 ms | 114 | 973 ms | 4.83 s | 10.0 ms | 321 MB |

70x70 was the largest start map then (the arranger's 5000 hexes; ten thousand since 2026-12-20); its first load is 6.3 s. What the table
shows:

- **Layout and pieces are the wait, and they grow with the whole map**: 0.59 ms a tile at 320 tiles, 0.77 ms a
  tile at 4900. Cutting the pieces is twice the layout. A map of 5 by 5 km (33 thousand tiles) would wait 25 s
  or more for one tile, if it grows no faster than this (not measured, and not possible to start today).
- **One tile can change half the map's chunks**: 51 of 108 and 114 of 270 here, 12 of 56 and 23 of 165 on the
  other sizes. Which step carries a change that far is not known yet.
- **The frame grows with the map** when the whole of it is in view (3 to 10 ms). At 70x70 there are 26 thousand
  trees of 892 triangles each, 23 million triangles; measured on 2026-12-11: they are a tenth of the frame
  (below, "Drawn by size on the screen").
- **Everything is held for every chunk**: about 1.2 MB a chunk in meshes, water and trees, next to its picture.

**Round 1, done: every step has a clock, and the generator was tried at 50 and 100 thousand
tiles** (his word: "try to see how far we can push that cap ... 50.000? Or 100.000"). `Layout::timed` and
`Layout::pieces_timed` say how long each step took, `--timings` prints them, and an ignored test measures start
maps past the cap. The tables are in `crates/tiles/README.md`, "How long it takes as the map grows". In short:
the generator makes 100 thousand tiles and nothing breaks, in 4.9 minutes and 8.0 GB (50 thousand: 1.5 minutes,
4.0 GB; 10 thousand: 10 s, 0.9 GB). Choosing the kinds is 48 ms of that. Five steps take nearly all of it and
grow far faster than the map: `notes`, `scatter`, `shading`, `path` and the writing of the pieces; `relief`
nearly keeps pace (why each grew so: round 2, below). The cap stayed 5000 until an edit on a bigger map
was bearable. Not measured then: the app at these sizes (it holds every chunk).

**The app at 100x100, measured on 2026-12-20, and the cap raised to ten thousand hexes** (a picture, not
the window; Dutch coast, seed 1, one wood tile painted, `--patched --timings`, one run):

| start map | chunks | first load (layout, pieces, read and draw, upload) | a painted tile | frame, whole map | the app's own count | the system has | most footprint |
|---|---|---|---|---|---|---|---|
| 70x70 | 270 | 1.98 s | 0.49 s (4 chunks) | 6.9 ms | 0.93 GB | 2.4 GB | 3.0 GB |
| 100x100 | 524 | 3.44 s | 0.93 s (14 chunks) | 8.2 ms | 1.64 GB | 4.2 GB | 5.7 GB |

Nothing breaks, and the page is exactly the same as every chunk drawn afresh. Twice the tiles is 1.7 times the
load, 1.9 times the edit (layout and pieces are 0.87 s of it, whatever the tile) and 1.8 times the memory.
On Pascal's word ("Raise to 10,000") a start map is now at most ten thousand hexes, its own number in
`start/entry.rs` (the arranging of `--pick` keeps 5000), and the start tests run at 100x100 on the three coasts.
Pascal, in the window at 100x100 the same day: "oh thats nice, very fast". Not measured: the window, the rock
coasts in the app, a walk, a path.

His word after it: "We should also optimize for memory bit soon as well". Memory has a number now (about
90 KB a tile in the generator; about 1.2 MB a chunk in the app, for every chunk) and is in the order below.

**Round 2, done: the generator is 3 to 7 times as fast, with exactly the same output** (his
words: "thats not acceptable 4.9 min", "try to see if we can speed up cpu first ... parralel and using better
algorithms"). A hundred thousand tiles: 295 s to 42 s. Fifty thousand: 90 s to 17 s. Ten thousand: 9.9 s to
3.3 s. The largest start map there is (70x70): 4.2 s to 1.8 s. One number made from every piece's fingerprint
(`made`, in the measurement) is the same before and after at every size measured.

Each slow step asked a question about one place of everything on the map; each now asks what is near (the
causes, one by one, are in `crates/tiles/README.md`, "What was slow, and what was done"). The ideas are the
ones the Hex Map lessons name: a grid of buckets for "what is near" (part 9), flat arrays with a place per
cell instead of maps for a search (parts 16 and 17, release 3.2), and a step that is pure per thing run on
every core (releases 5.5 and 5.7). Not used, because they change the result or need the next round: the
bucketed queue for the path search (ours is not the slow part any more), and laying out again only what an
edit touches (part 5, release 3.4), which is round 4.

The app, one wood tile painted mid-map, after it (same command as the table above):

| start map | the edit, in all | before | layout | pieces | read and draw | first load | before |
|---|---|---|---|---|---|---|---|
| 20x16 | 0.24 s | 0.29 s | 40 ms | 98 ms | 100 ms | 0.44 s | |
| 30x26 | 0.44 s | 0.62 s | 86 ms | 213 ms | 136 ms | 0.85 s | |
| 44x36 | 1.05 s | 1.48 s | 143 ms | 435 ms | 469 ms | 1.4 s | |
| 60x50 | 1.20 s | 2.43 s | 252 ms | 727 ms | 222 ms | 2.4 s | |
| 70x70 | 2.56 s | 4.83 s | 375 ms | 1236 ms | 949 ms | 3.6 s | 6.3 s |

The same chunks are drawn again as before (8, 12, 51, 23 and 114), and every picture is exactly the same.
At 70x70 the wait is now a third reading and drawing the 114 chunks, which the generator's speed does not touch.

Still to do in this round's kind, measured and not looked into: `notes` still grows faster than the map (a
number against every label so far; the innermost ring of ticks against every ring), `pools` is 4 s at a hundred
thousand tiles, and `sheet` (9 s) and the sampling of `relief` (10 s) are plain work per square metre. Memory
went from 8.0 to 8.9 GB at a hundred thousand tiles (the indexes, and the levels traced at once).

**Round 3, done: what one tile changes is measured, and an edit's whole-map work is a
quarter less.** The question was which step carries one tile's change over half the map. The answer changed
the plan: it does not, usually. A new measurement (`what_one_painted_tile_changes`, in
`crates/tiles/README.md`, "What one painted tile changes") paints seventeen tiles spread over a map: the
middle one of them changes 7 pieces of 270 at 70x70 and 9 of 108 at 44x36. The tile in the middle of the
map, which the tables above use, is the worst there is (114 and 51).

Four things carry a change far, each found by measuring how far the layout's parts differ: the path gets
other ends (one tile in seventeen, the whole path moves); a border is cut into even steps over its whole
length, so a coast or a shore shifts by under a step along all of it (the common one, to 830 m); the reeds
are walked from the start of their line; and a lake's flow is one solve, which changes in the last bit all
over the lake. None is bounded: bounding the borders and the reeds moves every border and clump of every map
a little (all goldens), and the wait was not there. Layout and cutting of the whole map were 1.6 s of every
edit at 70x70, and the changed chunks 0.06 s (the usual tile) to 0.9 s (the worst).

So the whole-map work was made faster instead, with the same output (`made` is the same at all six sizes):
the sheet's shading and height lines are written on every core (round 5 took that out again: the text is
no longer made on the sheet at all), and the hills are asked through a table per
tile. The generator: 70x70 1.8 s to 1.2 s, a hundred thousand tiles 42 s to 32 s; the sheet alone 470 to
120 ms at 70x70 and 9.3 to 3.4 s at a hundred thousand. Memory is 5 % up at the largest (9.4 GB). The app,
the same middle tile and command as above:

| start map | the edit, in all | round 2 | layout | pieces | read and draw | first load | round 2 |
|---|---|---|---|---|---|---|---|
| 20x16 | 0.21 s | 0.24 s | 44 ms | 64 ms | 101 ms | 0.42 s | 0.44 s |
| 30x26 | 0.34 s | 0.44 s | 81 ms | 133 ms | 128 ms | 0.72 s | 0.85 s |
| 44x36 | 0.88 s | 1.05 s | 137 ms | 263 ms | 476 ms | 1.25 s | 1.4 s |
| 60x50 | 0.92 s | 1.20 s | 249 ms | 456 ms | 213 ms | 2.05 s | 2.4 s |
| 70x70 | 2.12 s | 2.56 s | 376 ms | 822 ms | 925 ms | 3.06 s | 3.6 s |

A usual tile at 70x70 (row 26, column 26, 4 chunks) is 1.23 s: layout 396 ms, pieces 772 ms, read and draw
62 ms. Every picture is exactly the same as drawn afresh.

What an edit at 70x70 is made of now, the largest first: the heights sampled every metre (370 ms, on every
core, per-point work), borders (`chains`, 135 ms), pools (125 ms), the sheet (115 ms), notes (105 ms),
shading (80 ms), each piece's heights (65 ms).

**Round 4, first step, done: after an edit the heights are sampled only where the surface
differs.** The generator keeps the samples of a layout and one number per 64 m cell for what the surface
held near it (`Layout::kept`, `Layout::pieces_timed_after`, `layout/height/prints.rs`); the next layout
samples a cell again only when its number or one within 192 m differs. The app's pipeline keeps it between
edits. The output is the same to the bit: `made` at four sizes, 178 edits of every kind each held against a
whole relief (`layout::tests::kept`), and `--patched` differs in 0 pixels. In `crates/tiles/README.md`,
"After an edit the heights are sampled only where the surface differs". The app, the same command:

| start map, tile | the edit, in all | round 3 | relief | round 3 | pieces | read and draw |
|---|---|---|---|---|---|---|
| 20x16, middle | 0.21 s | 0.21 s | 34 ms | 37 ms | 69 ms | 100 ms |
| 30x26, middle | 0.34 s | 0.34 s | 56 ms | 66 ms | 126 ms | 128 ms |
| 44x36, middle | 0.81 s | 0.88 s | 66 ms | 123 ms | 209 ms | 455 ms |
| 60x50, middle | 0.77 s | 0.92 s | 55 ms | 220 ms | 295 ms | 228 ms |
| 70x70, middle | 1.78 s | 2.12 s | 109 ms | 350 ms | 516 ms | 899 ms |
| 70x70, a usual tile (26,26) | 0.92 s | 1.23 s | 74 ms | 370 ms | 460 ms | 59 ms |

What a usual edit at 70x70 is made of now (0.92 s): the layout 400 ms (borders 135, pools 125), then the
sheet 110, notes 115, shading 80, the heights 74 (of which the height lines traced whole 48), each piece's
heights 62, the pieces written 31, and the changed chunks 59. It keeps about 30 MB more at 70x70.

**Round 5, the generator's memory, done: 0.55 to 0.34 GB at 70x70 and 9.4 to 5.6 GB at a
hundred thousand tiles, the same pieces.** A measurement first (`ATRIUM_TILES_MEMORY=1` before the steps'
test: what every step leaves held, the most while it runs, and what the system has after it), then the six
things it showed, each the drawing or the heights held more than once: the shading's strips kept until the
pieces were cut, the text of every part of the sheet beside its points, the heights as sampled and again
grown past the rim, a table per crossing while the height lines are joined, a strip as points with a height
and again as the sheet's part, and the water's tints on two sheets. In `crates/tiles/README.md`, "Where the
memory goes". The time is a little less (30.9 s at a hundred thousand tiles, 1.15 s at 70x70).

**The app's memory, measured.** `--timings` now says what the app holds,
by holder, beside what the system has for the program (`crates/map-app/README.md`, "What the app holds in
memory", with the table). At 70x70 a picture has 2.5 GB and the window 3.5 GB before its sharper pictures.
The renderer counts 0.77 GB of it (the chunks' pictures 426 MB, the water 115, the meshes 114, the trees 92);
the system's graphics are 1.29 GB, 0.41 GB is owned and not mapped (1.36 GB in the window), and 0.77 GB is
the program's own. A chunk costs 6 MB in all, a third of a megabyte a tile, so the app and not the generator is
what a bigger map runs out of: a hundred thousand tiles would want 28 GB. What the renderer does not count
was found (2026-12-11): 258 MB is the driver's own whatever the map; a texture whose side is not a power of
two costs more than its pixels (a chunk's picture of 544 costs 2.0 MB where one of 512 costs 1.36, the
pictures 550 MB at 70x70 where 426 are counted, the water 192 where 115 are); and what is "owned, not
mapped" is the copies a load passes through, which the system takes back within a minute (the window's
footprint goes from 3.5 to 2.4 GB). A chunk's picture of 512 with its gutter (480 of chunk, 3.75 pixels a
metre where it is 4) was tried and taken out again: at 70x70 the graphics go from 1287 to 1047 MB and the
whole from 2.5 to 2.2 GB, the drawing takes as long, and side by side at the zoom where the picture is
stretched most the two are hard to tell apart; the sharper pictures would have to change with it (960, 1920
and 3840 of chunk), which the trial did not do. Open: the window at 100 % of a core when it may not have
been shown, not checked.

Pascal, 2026-12-11, on what to hold and draw: by distance. Zoomed out, less detail is drawn; an asset
starts to be drawn where it can be seen, which depends on its size (a building or a lighthouse far sooner
than a small thing); the same for what a shader works out. So the pictures' size is settled inside that
round (every level a power of two with its gutter), not before it.

**A chunk's picture by distance, done (2026-12-11).** Every chunk holds a picture of 128 px
(1 px/m) and the ones the camera needs more of get 256 to 4096, the levels up to 512 at once and the
sharper ones when the camera has rested (`chunks.rs`, `detail.rs`). At 70x70 with the whole map in view the
program has 1.77 GB where it had 2.85, the chunks' pictures 26 MB where they were 426, and drawing them
takes 1.4 s of thread time where it took 8.4; the frames are the same (to the bit close up, 49 dB and more
from afar). The bench draws its scenes at 512, as it did. Not seen in the window yet: a chunk is at 1 px/m
for the few milliseconds until its picture arrives.

The scale in the bottom right corner, done (2026-12-11), asked for by Pascal the same day:
a line with the metres it stands for (since 2026-12-17 the line is always as long and the number is what
that length is, 114 m or 4.7 m, so that the number says the zoom; it was a round number on a line of
changing length) and a + and a - that step the zoom by two; the same step is `view`'s `zoom`, and `view` answers
with the scale (`scale_bar.rs`; the map app's README, under the controls). Seen in pictures and in the
window through the control channel; the click itself is tested, not tried by hand.

**Drawn by size on the screen, done for the trees (2026-12-11).** Pascal: what is too far to
see is not drawn, a building or a lighthouse is seen from further than a fox, the same for detail; and "we
should create a mechanism to do this, not change the current assets". The mechanism is `by_size.rs`: a
thing's size in metres times the pixels to the metre where it stands, and three steps in pixels for every
kind (drawn from 1 pixel, a thin part from a quarter, a simpler form while it is within a quarter of the
full outline). The trees are the first kind and look as they did: the widest first in their buffer, so each
form is a range. At 70x70 with the whole map in view a frame has 5.6 million triangles of trees where it had
24.7, is 11.3 ms where it was 12.6, and is 45.9 dB from the full picture (README, "Drawn by size on the
screen", with the table and what is left). `L` in the window, `--by-size`, `world {"sizes"}`; `view` counts
what is drawn. Pascal in the window, the same day: "looks the same". Not built: holding (not only drawing)
a chunk's trees by distance.

**A shader's detail by the same rule, done for the water (2026-12-11).** Pascal: "generic
mechanism for shader details". Two more steps in `by_size::Steps` (a detail is drawn in full from 3.33
pixels across, its average under 1.25) and one function in the shared shader text, `detail_seen(metres,
footprint)`, that every shader asks with the real size of each detail; at none the detail is not made. The
water had the fade three times with numbers of its own (marks, the foam's lace, the wash on the beach);
they are now sizes. The look is as it was: six views 72 to 88 dB from before (two runs are 85 to 87
apart), the bench's approved pictures unchanged. A frame is not shorter (the water faded before). `L`,
`--by-size` with five numbers, `world {"sizes"}`, `view`'s `drawn.detail`, and the debug view `detail`
(the smallest detail drawn in full, in false colour). README, "A shader's detail goes by the same rule".
Pascal in the window, the same day: "i didnt see any difference" between the rule and everything in full
(`L`), and measured that is so: about 1000 of 1.3 million pixels differ on the 30x26 map, a thin line of
wash along the beach, and the water flickers as much with the rule as without. For the water it is a
tidy-up, not a visible change; the ground has no shader yet to be the second one that asks.

**To come back to (Pascal, 2026-12-11: "these look like arbitrary numbers", "we come back to this bit
later"): the steps themselves.** Of the five, only "a thing from 1 pixel" has a reason. The two quarter
pixels (a thin part, a simpler form) are by eye. The shaders' two (1.25 and 3.33 pixels) are where the
water's marks happened to fade before there was a rule, and 1.25 is under the limit a pattern can be shown
at (2 pixels to the repeat, the sampling theorem), so a part of a pattern that the screen cannot show is
still drawn. Proposed and not decided: 1 pixel for a thing, 2 pixels to the repeat for a pattern to be
drawn at all, 4 for it to be sharp, with a detail's size always its repeat (which replaces the two by-eye
sizes of the foam's lace and the wash); the quarter pixels stay by eye and are named so. Measure the look
and the bench's pictures before and after.

**Grass and flowers on the grasslands, and the light of the sun at an hour of the day (2026-12-11,
not committed; the day and night "looks oke to me at lease for now", Pascal the same day; the grass he
has not given a word on).** Pascal, after showing a standalone preview he made in another
session (`foliage-preview`): "yes take the grass but also the night day light cycle", "also the part on
how we add flowers is interesting as well", "so the grass is good study on how we can do the other biomes
later i think like the heath". Built as the mechanism for what grows on a kind of ground (`plants.rs`:
a kind is a row with a height and a share of flowers; pasture, meadow, hay, damp grassland and dike have
one), with its own shader, the second of the list (`plants.wgsl`): tufts made in the vertex shader from
their number and a field a chunk (nothing held for a tuft), drawn by their size on the screen by the rule
of `by_size.rs`, in blocks of 16 m so what is out of sight or too far costs nothing. The generator says the
kind of ground at every metre (`atrium_tiles::Grounds`). A meadow close up is 2.5 to 2.9 ms more a frame,
the whole map nothing. `G`, `--no-plants`, `world {"plants"}`, `view`'s `drawn.plants`. The light
(`sun.rs`): the sun's place from the hour by the almanac's formulas at 53.1 north on the first of June, the
colour of its direct light from the air between (on the lit patch of a crown and the tip of a tuft), and
the whole picture of the world multiplied by the light on the ground, whose brightness on the screen is by
eye and named so. Off until an hour is asked for, so every picture from before is as it was. `H` and
shift-`H`, `--hour`, `world {"hour"}`, a scenario's `hour:`. Two new scenarios; three approved pictures
changed (their pasture has grass) and were approved again. The bench now reloads every shader of the list
on a save. README, "Grass and flowers" and "Day and night", each with its gaps. **Open, in the order I
would take them:** a path across a field is overgrown (the paths are not in `Grounds`); a tree's shadow was
still the drawing's at every hour: done on 2026-12-12, with an hour the shadows are the sun's (README, "The trees'
shadows by the sun"), cast over the frame from each tree's crown and trunk onto whatever the depth shows, as long
as the sun is low, as dark as the sky's share of the light (half of it shown, by eye), soft by the sun's size, a
low sun 2 to 3 ms more on the whole map and under 0.6 ms close; the evening scenario approved again, not yet
judged by Pascal; the drawing's disc shadows are still held (10.8 MB at 30x26) though unused with an hour, and
the first frame or two of a headless world differ in a few pixels deep in a wood (cause not found, older than
the shadows); the ambient occlusion darkened a whole field of grass (Pascal: "brakes it a lot", so both passes are off from the start since 2026-12-11): put right on 2026-12-12, the plants are no longer in the depth a pass reads, and what is left is that the mild depth of field blurs the near and far grass to a smooth green, which is a look for him to judge; on his word the occlusion starts on again and the depth of field stays off from the start; the numbers of taste of
both are constants and not keys of a look file; then the next row, the heath.

The order from here, each a small round with its number before and after: (5, the app) what the first load
waits for now that it is not the pictures; the pictures' sizes as powers of two with their gutters; then
the next kinds of things through `by_size.rs` as they come (each says its size and its forms), the trees'
shadows and the held trees by distance, the far view from one texel per tile. (4, the rest) the same numbers per cell can say which
pieces' shading, heights, notes and sheet text are unchanged, and the layout's own steps (borders, pools) are
whole still; the four carriers are bounded when they are what is left. (6) lift the ten thousand hexes (5000 until 2026-12-20) and make the
shelter map in tiles.

## Sand: the tide and ripples (2026-12-13, built, not committed)

Pascal chose sand, then "Beach and ripples", tides, "Ripples next" and "Dry ripples first". Built: the tide
(`tide.rs`, `--tide`, key `V`, `world {"tide"}`), the uncovered bed as wet sand, wave ripples on it and
wind ripples on dry sand (`sand.rs`), drawn only near the eye and in patches (his notes: "rendered in
detail and there not always everywhere", "if you see much of them you get artifact look"). Scenarios
`beach-at-low-tide-faked`, `sand-ripples-wet-and-dry-close-faked`. See the README, "The tide and ripples in
sand".

Next, his asks, in this order unless he says otherwise:
1. Water left behind as the tide goes out, draining slowly: a mui (Pascal, 2026-12-13: a deeper channel through
   the surf, across the beach, through which the water runs back to the sea; water sometimes stays in it at low
   tide, but it is known for its dangerous current), a geul (channel), a zwin (inlet through the dunes). The river's
   mouth has its channels and pools, and since 2026-12-13 a sandy beach its bar, trough and muis (tiles README, "A
   sandy beach has a bar, a trough and muis"; committed). Since then (committed): the current is solved from
   the waves (tiles README, "The current is solved, not drawn"), the waves feel it and break on it, and it carries
   the surf's foam (map-app README, "Waves feel the current"); Pascal approved the look. Then (committed) not every place gets an
   open mui: the bar comes in stretches with plain beach between, an open mui
   about every 600 m, some filled, by the seed, and a small island no bar. Note: the trough along the beach is the
   zwin (Pascal); the zwin below meant an inlet through the dunes. Since 2026-12-18 every shore of sand has
   groynes about every 250 m, of stone or of wooden poles by the shore, each holding the sand that fills the
   trough beside it, with an open mui just past that sand (tiles
   README, "Groynes, of stone or of poles"; map-app README, "The groynes"). Since then a zwin: a gap of marsh painted through the
   dunes to the sea drains through a channel over the beach to past low water, the dunes rounded into the gap,
   and the marsh behind it is a slufter the tide comes in over and leaves: a sand plain by the mouth, salt
   meadow with drifts of sea lavender beyond (tiles README, "A zwin and its slufter"; scenarios
   `zwin-at-low-tide-tiles`, `slufter-at-high-tide-tiles`; approved by Pascal, committed 2026-12-18). Then, working off the open items: the slufter's
   sand has ragged edges; the landmarks cast the sun's shadow (posts, lighthouses, bales; map-app README,
   "Landmarks"); the posts stand square to the shore, with no number on them (Pascal: "They dont need numbers"),
   and the offshore lighthouse faces out to sea (approved, committed 2026-12-18). Since then (approved by Pascal,
   committed 2026-12-18): the zwin's channel winds over the beach and flares out to the low-water
   line; the current goes with the wind and the tide (tiles README, "Solved in parts"; map-app README, "The sea's
   current goes with the wind and the tide"); how many muis are open follows a setting saved with the map, the
   days since a storm (`storm 5`; the `S` key, the `storm` tool, `--storm`), the bar further out and lower with
   few wide muis just after a storm, the usual beach from five to fourteen days, welded with most muis filled
   after six weeks (tiles README, "The days since a storm"; the share code carries it since format 4, 2026-12-18). Then (2026-12-18): the current along the shore of waves at an angle is solved at four tides down to low water, not
   the middle one's at all, as the jet along the bar moves out as the tide falls, and the beach has that
   current once the bar has dried, where it had none. Then (2026-12-18; Pascal chose all four coast items):
   the tides the current is solved at follow the bar's crest the days since a storm leave; a sea too small to
   break over the bar runs little rip until the tide has fallen (the share of a Rayleigh sea that breaks over the
   crest); a storm leaves a swell that settles over the days after; the share code carries the days (format 4);
   the lighthouses' light falls on what faces it by their real brightness, which on the start map is nowhere:
   their beams reach the ground about a kilometre out, past its edge (map-app README, "The lighthouses shine by
   night"). Seen then, not from this: in a strong wind the
   breaking crests over the river mouth's banks on the start map are jagged (`--view 120,-330,260 --tilt 55
   --turn 90 --wind 11,225`).
   Pascal 2026-12-14: the beach posts stand: one every 250 m, all as the main post (hoofdstrandpaal), drawn from a
   light copy of `docs/sketches/strandpaal.glb` made in Blender (`scripts/optimize-model.py`, 460 KB from 14 MB;
   map-app README, "Landmarks"). The Eierland lighthouse stands too (committed 2026-12-15), on the highest dune behind
   the beach, grass grown round its foot and the ground under it greened, a concrete footing round it, the scan painted and baked onto Pascal's light version of it (1.4 MB, 24 000 triangles). The offshore lighthouse
   stands too (committed 2026-12-15), out at sea on a mound of stones the generator raises the sea's bed to (`Mound`), so
   the waves break round it; the scan's photograph baked onto Pascal's light version of it, with stones added in Blender
   (4.6 MB, 48 600 triangles and 8000 of stones, a picture of 2048; the black specks on its gallery and railings
   painted over 2026-12-18, `scripts/repaint-model-top.py`). The two sea-bay bench pictures have it in them, approved by Pascal 2026-12-15. Since 2026-12-18 the
   posts have no number, face square to the shore and cast shadows, as the lighthouses and bales do. Then (2026-12-18, approved by
   Pascal 2026-12-19) a groyne's poles cast their shadows, each pole its own, and the Eierland lighthouse has
   its door to the land. The
   lighthouses' lights by night (2026-12-18, map-app README, "Landmarks"): Eierland's two turning beams, the
   offshore one's fixed white, red and green sectors. A far and a near model of each (Pascal: "one far away one close by model ... if
   that helps in general"): not needed yet (the posts are 1800 vertices each, the lighthouse 45 000, built each
   frame), worth it once there are many landmarks or a model of many triangles; the script makes both.
2. One clock for the sun and the tide, with a panel (slider, play, speed), command first: built
   2026-12-13, see the README, "The day's clock".
3. The river stopped at a wall of sand at low tide (Pascal's screenshot of the start map's mouth): built
   2026-12-13 and looked at by Pascal, the water shaping its own bed in rounds (his "build the loop"): the
   river's flow at low water scours its channel and the sand settles to flats, and its water and the tide's
   ebb carve channels over the sea's sand as big as what they carry (tiles README, "A river keeps a channel
   through its mouth to the sea"). On seed 1 one channel round the north of the big bank, the rest dry flats,
   two pools that keep water (his word: they make sense; both these and muis across the beach are valid, see item 1). 246 ms a layout that changes the water.
   Committed and pushed, 0753126. A soft sea edge followed (map-app README, "The sea's edge fades into the sand"): built
   2026-12-13, committed and pushed (149ee84). Then a stream's groove over the sand keeps its water at low tide, its
   floor sloping instead of in level steps (tiles README, "A channel's water stays in it"): built 2026-12-13,
   committed.

## Texel and the Wadden islands (from 2026-12-20)

His words: "could you try rebuilding texel to scale", then "Whole island, finer". The first two maps were read off a
topographic picture; both were replaced on 2026-12-21 by maps made from TOP10NL and LGN2025 (below; the old ones are in
git, `79f32897`). A map is **in proportion, not at real size**. What the size costs, measured on the picture's maps:

| a tile is | lengths | tiles | chunks | load | a painted tile | frame, whole island | the system has |
|---|---|---|---|---|---|---|---|
| 150 m (`texel.map`) | 1 to 5.1 | 9,557 | 512 | 5.8 s | not measured whole; its steps are below | 10.5 ms | 5.0 GB |
| 100 m (not kept) | 1 to 3.4 | 21,256 | 1074 | 11.8 s | 5.5 s | 19 ms | 7.7 GB |
| 75 m (`texel-75m.map`) | 1 to 2.5 | 38,365 | 1894 | 22 s | 11.7 s | 33 ms | 14 to 16 GB |

A map from a file has no most hexes; only a start map has. At real size (a tile is 29.4 m) Texel is about 215
thousand land tiles: 70 to 130 GB by the 6 to 10 MB a chunk measured (not tried).

**The heights are the real ground now (2026-12-20, built; not looked at by Pascal yet).** Both maps carry `height <row>
<column> <metres>` lines (7,884 of 8,005 land tiles of `texel.map`, 31,291 of 31,833 of `texel-75m.map`) from AHN4's 5 m
ground model, 14 sheets (the plan's 13 and `04DZ2` for the north end), written by `atrium-cli tiles heights --ahn <folder>
--map <file> [--tile-metres 150]` (the sheets are not in the repository; the plan `docs/texel-real-heights-plan.md` names
them and where to fetch them). The fit to RD is by agreement, which the command reports and stops below 90 % on:
`texel.map` land 99.3 % of the tiles the sheets reach, sea 97.9 %; the Hoge Berg's tile is 14.5 m. Known gaps (tiles README,
"Surveyed heights"): 121 land tiles keep the generator's heights (64 in the north-west corner, where AHN has no sheet, and
57 with no data); land below the sea is cut at 0; a tile's mean loses the peaks; and the map is in proportion (a tile 150 m,
drawn 29.44 m), so its hills are about five times steeper than the real ones. A map with heights has no share code.
Next: the sea dike's foot from the data. (Texel's kind map was made again by the command below, and is told of in the paragraph after the Wadden islands.)

**The four Wadden islands, from TOP10NL and AHN4 (2026-12-21, built; not looked at by Pascal yet).** `art/map/tiles/vlieland.map`
(3 739 tiles), `terschelling.map` (6 616), `ameland.map` (4 685) and `schiermonnikoog.map` (3 792), 150 m a tile, each with `height`
lines (1 907, 4 162, 2 686, 2 089). The kinds are made by `atrium-cli tiles landuse --box <RD box> --data <folder> --out <file>
[--fetch]` from TOP10NL's `terrein_vlak` and `waterdeel_vlak` (PDOK, CC-BY; one kind a tile by the largest share; the map's second line
says where it lies on the Dutch grid), the heights by `tiles heights` as for Texel, which now reads that line. Agreement with AHN
(land with data / sea agreeing): Vlieland 98.9 / 99.6 %, Terschelling 99.1 / 99.8 %, Ameland 100.0 / 95.6 %, Schiermonnikoog 99.5 /
97.5 %; a picture of each seen (the whole island, tilt 50; Vlieland's takes 10 s in all). Sources, boxes, sheets and the two
commands to remake a map: `docs/wadden-islands-plan.md`. Built after: a sea tile whose data lies under 1 m is a drying flat and
agrees (the Wadden flats were measured at low tide), and `tiles heights --at`. **Then the sand and green were made right with LGN2025** (the same day; `tiles landuse --lgn <LGN2025.tif>`, CC BY 4.0, a
5 m class grid asked only where TOP10NL says grass or sand: kwelder is marsh, grassy dune is pasture, dune scrub and heath are heath;
Vlieland's sand tiles 1 543 to 1 042, marsh 0 to 152; the four maps rebuilt, the agreement with AHN unchanged; tiles README,
"The Wadden islands", decision 6; Pascal saw Terschelling in the window, the others only as counts). Known gaps (tiles README, "The Wadden islands"):
no dikes, ditches, roads or villages (LGN has the buildings and roads; there is no village kind), the tidal flats are sea, the dunes'
heights are tile means (Terschelling's highest 25.4 m), sandbanks are not drawn. Not tried: the app's window on these maps (pictures
only), a bench scenario, a number for an edit's cost (Terschelling is 6 616 tiles against Texel's 9 557, 6 s load).

**Texel and three small islands by the same command (2026-12-21; Pascal: "you can do those as well"; Pascal has not seen them in the window).**
`texel.map` and `texel-75m.map` are made again from TOP10NL and LGN2025 (box `98000,546000,132000,582000`, 7 842 land tiles at 150 m and
30 917 at 75 m, agreement with AHN 99.6 / 99.1 % and 99.5 / 97.1 %, every land tile has a number but 28 and 154; the real-sheet test passes,
the Hoge Berg tile is 12 to 16 m): the old ones were read off a picture and are in git (`79f32897`). What the old Texel had that the new one
has not: its 213 dike tiles and 98 canals (the layout makes the sea dike where grass meets the sea; a canal narrower than a tile is not in
the data), 132 damp tiles and the raised `+` marks (the heights are real now), and 1 443 sand tiles (now 313: the dunes are LGN's low
dune vegetation, pasture, as on Google's map). New: salt marsh (175 tiles), and every land tile is in an AHN sheet (the old map's north-west corner was not). `griend.map` (122 tiles), `rottumeroog.map` (237) and `rottumerplaat.map` (1 019), all 75 m a tile, are kinds only: AHN has no sheet of
them (the store answers 403 for AHN3 to 6), so their heights are the generator's and the map has no `height` lines. Not done: the
Zuiderduintjes (86 tiles at 75 m, under 100, so sea), Texel's villages and roads.

**An edit on Texel costs six times a start map's, tile for tile, and the sea carries it** (measured 2026-12-20 on
`texel.map` as it was then, read off a picture (`79f32897`), one `wood` painted at row 89 column 48, release build, `--patched --timings`; the edit's `pieces
steps`, the three dearest, in ms; the variants were text edits of the file, taken away after):

| variant | tiles | dearest three steps of the edit |
|---|---|---|
| `texel.map` as it is | 9,557 | written 1208, currents 253, notes 141 |
| lakes and canals to `pa` | 9,557 | written 1194, currents 252, notes 122 |
| `sa+` to `sa` | 9,557 | written 1190, currents 252, notes 103 |
| all sand to `pa` | 9,557 | written 1236, relief 46, shading 26 (no currents step: no beach) |
| marsh to `pa` | 9,557 | written 1211, currents 253, notes 152 |
| sea ring one tile wide (outer `se` to `..`) | 8,664 | written 567, currents 247, notes 139 |
| no-tile corners filled with `se` | 17,184 | written 5454, currents 256, notes 166 |
| all `se` to `pa` (no sea) | 9,557 | written 176, notes 97, relief 47 |
| no-tile corners filled with `pa` | 17,184 | written 496, currents 262, notes 158 |

"written" is "pieces written, with their water and grounds". The lakes, the canals, the dunes, the sand and the marsh
carry nothing of it. The sea does: with no sea the step is 176 ms for the same 9,557 tiles (a start map's 224 at the
same tile count); a sea tile costs about 0.7 ms and a land tile 0.02 to 0.04 ms (the ring cut to one tile saves 640 ms for 893
tiles; 7,627 tiles of sea added cost 4,250 ms more). The sand costs the currents step (253 ms, gone with the sand)
and most of the notes, and that is all of it.

Cause (a sampling profile of a whole run, the load and the edit alike, so it is the load's too): three quarters of the thread
time of that step is in `Grounds::over` (`crates/tiles/src/grounds.rs:258`), in the last block of it, which for each
of the 129 x 129 samples of a piece that comes within reach of a sheltered shore (`Surface::sheltered_shores_reach`)
asks `Surface::strand` and, over sea, `Surface::sea_mud` (`layout/height/mod.rs:736, 762`); the frames of both are
inlined into one `SegmentIndex::nearest` (`layout/index.rs:175`), the only caller of it in `Grounds::over` that is
not the crop's or the dikes' (those show as `Area::tramline` and `Point::distance_to_line`, 2 % and 10 %). `nearest`
looks ring by ring through 8 m buckets out to its cap, and `sea_mud` gives it `MUD_REACH` 300 m, so a sample of sea
with no sheltered shore within 300 m visits about 6,000 empty buckets before it answers: per sample, 16,641
samples a piece, for every piece of sea in reach. It is not per edit by necessity but recomputed for the whole map
for each edit: `pieces::cut` (`svg/pieces.rs:429`) takes a piece's earlier grounds only when `same_ground`, the
whole map's `ground_id`, is unchanged, and any painted tile changes it, so all 512 pieces ask `Grounds::over` again
to change 2 of them (the edit's written step is 1208 ms against the load's 1583: it saves only the writing). Not
explained: why the sea ring enclosed by land (corners filled with `pa`) costs a sixth per tile of the open one; the
guess is that enclosed sea is all within 300 m of a sheltered shore, so `nearest` answers at once, and the
exposed sea beside it is not. The profile's frames are inlined, so the split between `strand` and `sea_mud` is by
elimination and by the sea's thirty times land cost per tile, not by a counter.

Proposed fix: take `entry.grounds` for a piece when no tile the edit changed lies within its box widened by 300 m
(the largest reach any block of `Grounds::over` looks), a test per piece from what `Kept` already knows of the changed
ground, in place of `same_ground` for the whole map. An edit then asks `Grounds::over` of the few pieces round the
tile, and the step should fall from about 1.2 s towards the 0.2 s of the map without sea; the load stays as it is, and
the sea's `nearest` calls (an early out when no sheltered shore is within 300 m of the piece's box, not only of its
middle) are a second change for the load's 1.6 s.

## What grows with map size (2026-12-20, measured, nothing changed)

Release build, headless `atrium-map --picture ... --timings` at 1440x900 on a 14-core Mac, each view once (a load takes
5 to 30 s, so the frame figures are the median of 15 and the load figures are one run). Maps: `texel.map` (512 chunks held),
`texel-75m.map` (1894), `--start 100x100` (524). Views: the whole map from above (the default); `--view
1420,-2256,300 --tilt 0`, 300 m across, which sees about 4 to 6 chunks; the same point at 1500 m across tilted 60 degrees
(`--start`: not run); `--walk` there. A frame is `the frame, not read back`, in ms; GPU is the `frame` pass of the GPU's
own time in the same run.

| map (chunks held) | whole map | 300 m, from above | 1500 m, tilt 60 | walking | GPU: whole / 300 m |
|---|---|---|---|---|---|
| Texel 150 m (512) | 10.5 | 5.5 | 11.1 | 11.5 | 6.6 / 1.7 |
| start 100x100 (524) | 10.2 | 5.9 | 7.6 | 9.9 | 6.5 / 2.2 |
| Texel 75 m (1894) | 33.2 | 24.7 | 26.9 | 30.8 | 10.4 / 4.1 |

(The views of the 75 m and start maps are at their own middles, 2819,-4538 and 1465,-1262; a first run of them at
Texel 150 m's point had no chunk of the 75 m map in view and cost 27.1, 25.9 and 28.1 ms, which says the same.)

**The frame follows the chunks held, not the chunks seen.** At 300 m 4 to 12 chunks are in view on all three maps
and the frame is 5.5, 5.9 and 24.7 ms: about 14 microseconds a held chunk (whole map 16.4, 10.5 to 33.2 ms), with the
GPU's own time 1.7 against 4.1 ms, so nine tenths of the extra is the CPU issuing draws. Cause, read in the code,
not measured by a switch: `scene::draw_list` pushes a `Draw::Mesh` for every chunk the page holds
(`for chunk in frame.chunks`, `scene.rs`; the sight only picks its stride, "one out of sight is drawn as coarse as can
be"), and the renderer sets pipeline, three bind groups and the vertex buffer and draws each, water chunks with a second
pipeline. Trees and plants are culled to the view (`standing_in_sight`); the ground and the water are not, and they are
8.9 of 10.5 ms (Texel) and 31.1 of 33.2 ms (75 m) of the whole-map frame (water alone 7.2 and 22.7). At 120 fps
(8.3 ms) that allows about 350 chunks held today, whatever is seen.

Memory held (the `memory held, MB` line; MB, then MB a chunk in brackets; the generator's pieces, kept for the next layout and
the compared pictures are the process's, the rest the renderer's, GPU memory on this machine's shared memory):

| holder | Texel 150 m (512) | start 100x100 (524) | Texel 75 m (1894) |
|---|---|---|---|
| the generator's pieces | 721 (1.41) | 585 (1.12) | 2259 (1.19) |
| the water's fields and pictures | 374 (0.73) | 223 (0.43) | 1114 (0.59) |
| the meshes | 318 (0.62) | 322 (0.61) | 1160 (0.61) |
| kept for the next layout | 208 (0.41) | 127 (0.24) | 849 (0.45) |
| the trees | 61 (0.12) | 185 (0.35) | 245 (0.13) |
| the plants' fields | 57 (0.11) | 60 (0.11) | 213 (0.11) |
| the chunks' pictures | 50 (0.10) | 51 (0.10) | 184 (0.10) |
| the pictures kept to compare (headless only) | 38 | 39 | 140 |
| the landmarks and the birds | 63 | 75 | 179 |
| counted in all | 1875 | 1641 | 6212 |
| the program's peak resident set | 4.5 GB | 3.7 GB | 13.7 GB |

A chunk holds 3.1 to 3.7 MB counted and 7 to 9 MB resident (the system's list names graphics memory, 1.7 of 4.9 GB on
Texel, 4.6 of 13 GB on 75 m, and malloc beyond what is counted), all of it linear in chunks; a start map's trees weigh
three times a Texel chunk's because it has more. What a chunk far from the camera does not need, from the code that
holds each (`Pieces::held_bytes`, `Kept::held_bytes`, `Renderer::held`):

- **The meshes, 0.62 MB**: the full 129x129 vertex grid (`Heights::ACROSS`, a sample a metre) is kept for every chunk,
  and only the index buffer changes with distance (`STRIDES` is 1, 2, 4, 8). A far chunk drawn at stride 8 needs 17x17
  vertices, 2 % of it. Coarsening needs no new look.
- **The plants' fields, 0.11 MB**, and **the trees' instances, 0.12 MB**: tufts are none from above whole map and the
  far crown is two triangles; both can go for a chunk beyond tuft range and be made again on approach (`Land::of`).
- **The water's fields and pictures, 0.43 to 0.73 MB**: depth, flow and kind at a metre; far water needs the picture
  and a coarse field.
- **The generator's pieces, 1.1 to 1.4 MB**: the drawing's text, `Heights`, `Grounds` (up to 11 bytes a sample) and
  `Water`'s eight sample arrays are kept per piece so that a chunk can be drawn again (detail levels, edits, probes).
  The counter does not split them (a split per field is one line each in the `held_bytes` sums, not made here). For a
  far chunk the text and the samples could go and the piece be written again when it is wanted; that is streaming.
- **Kept for the next layout, 0.24 to 0.45 MB**: the lakes' solves and the whole map's relief, for a quick edit; it is a map
  total, not a chunk's, and goes if edits are not expected.
- The chunk picture, 0.10 MB (128 px with mips), is what a far chunk is drawn from and stays.

Per chunk by stage (thread times of `--timings`; Texel 150 m, 512 chunks; 75 m in brackets; start 100x100 after):

| stage | thread time, ms (a chunk) | share of the chunk stage |
|---|---|---|
| reading: usvg parse of the piece's text | 498 (0.97) [1565] | 4 % [3 %] |
| drawing: resvg of the chunk picture and its mips | 2254 (4.4) [7686] | 17 % [17 %] |
| the water's pictures (two drawings read and drawn) | 338 (0.66) [1094] | 3 % [2 %] |
| the land (`Land::of`: ground, plants', water's fields) | 9844 (19.2) [34930] | 76 % [77 %] |
| the chunk stage altogether | 12934 (25.3) [45275] | |

Start 100x100: reading 640, drawing 3200 (water 379), land 7260: the SVG path (parse, resvg, water pictures) is 35 % there,
24 % on Texel, 23 % on 75 m. The land is made from the pieces' samples, not from the SVG: it is three quarters of a
chunk's thread time and a chunk far from the camera would still need, from kind and height alone, a coarse height grid
(the mesh at stride 8) and a coarse water field; it would not need the plants' fields, the full water field, the
text, the parse or the raster. So a far level that only skips SVG saves a quarter of the chunk stage; the land's
plants and fields are where the rest is. In the pieces stage (wall, Texel: relief 927, the sea's currents 580, "pieces
written, with their water and grounds" 1725 of 3579 ms; 75 m: 3669, 3138, 7183 of 15640) the text is a part of
"written" (it holds the water's and grounds' sample fields too, which the land needs); relief and the currents are
map-wide and not SVG at all.

Load, from the run to the picture (wall, s; the sums are of the three printed steps):

| map | layout | pieces | chunks read and drawn | all three | whole process |
|---|---|---|---|---|---|
| Texel 150 m | 0.72 | 3.58 | 1.01 | 5.3 | 8.0 |
| start 100x100 | 0.59 | 1.65 | 0.87 | 3.1 | 6.1 |
| Texel 75 m | 3.78 | 15.64 | 3.50 | 22.9 | 31.1 |

(the whole process adds the fonts, the profile's thirty frames and the picture). A window starts on the whole map for a
file, so every chunk is seen from it and none is wasted. From a 300 m start (4 to 6 chunks seen) 99 % of the chunk stage
(19 %, 28 % and 15 % of the load) is for chunks never seen, and the per-piece part of the pieces stage ("written")
as well: together 51 % of Texel's load and 47 % of 75 m's, if chunks were made on demand. The other half is map-wide
(layout, relief, the currents, notes, shading) and no streaming of chunks takes it away. The window's first-frame time
from a 300 m start was derived from these steps, not run (the window draws the visible pieces first).

**Step (1) done, same day: a chunk out of sight has no mesh drawn** (`scene::draw_list`, `Camera::ground_sight`;
map-app README, "A chunk out of sight has no mesh drawn"). The same views, before and after, the pictures
byte-identical in all 13 tried (Texel 150, 75 m and the start maps, from above, tilted, walking, turned):

| view | before | after | chunks drawn after |
|---|---|---|---|
| Texel 150 m, 300 m from above | 5.5 | 2.4 | 12 of 512 |
| Texel 150 m, 1500 m tilt 60 | 11.1 | 9.3 | 278 |
| Texel 150 m, walking | 11.5 | 7.1 | 153 |
| Texel 75 m, 300 m from above | 24.7 | 3.0 | 12 of 1894 |
| Texel 75 m, 1500 m tilt 60 | 26.9 | 7.0 | 421 |
| Texel 75 m, walking | 30.8 | 10.9 | 534 |
| start 100x100, 300 m from above | 5.9 | 3.7 | 9 of 524 |
| start 100x100, 1500 m tilt 60 | 7.6 | 5.6 | 251 |
| start 100x100, walking | 9.9 | 8.0 | 110 |
| any whole-map view | 10.5, 10.2, 33.2 | 10.8, 10.9, 30.3 | all |

A 75 m Texel frame is now a view's cost and not the map's, except where the view holds much of the map: the whole map
(30 ms) and walking to the horizon (534 chunks, 10.9 ms, over the 8.3 ms of 120 fps) still draw a chunk each. That is
what is left for the tree of merged far chunks below.

**Pascal's rule for far detail (2026-12-20, said in chat, not built):** from the eye's height above the ground, under
250 m the full detail as now; from 250 to 500 m the grass and the like as a texture on the ground; past 500 m the
generator's SVG patch (the chunk picture) alone. Today tufts are drawn as triangles already at 1500 m across and
tilted 60 degrees (37,689 on Texel 150 m, about 1 km up) and the plants' fields (0.11 MB a chunk) and the trees'
instances are made for every chunk. A radius of 500 m holds about 50 chunks (pi x 500^2 / 128^2), so the plants' fields,
the detail pictures and the full trees would be made for those and for no others: a far level without them is the
first half of the far level of (2) below, and it needs no tree of merged chunks.

What a window costs at those heights (Texel 75 m, the south of the island, tilt 50, `--picture --timings`; Pascal's window
log the same day showed 40 to 50 frames a second with the list 0.5 to 1.5 ms and recording 0.6 to 2 ms, so the rest was
the GPU or the display): 400 m across (the eye about 300 m up) 7.8 ms, of which plants 1.5, water 2.4, ground 3.7; 700 m
across 7.9 ms; 1400 m across (about 1 km up, 193 chunks) 14.6 ms, of which **the living water 11.2 ms** and the plants
0.3. Past 500 m it is the water's shader, not the grass, that costs: the rule's "the patch alone" would have to
include the water without its living shader past 500 m to take it away, a change of look for Pascal to say yes to.

Tried the same day and taken out again (2026-12-24, not decided): the drawing's own water, without the shader, from an eye
that is high enough over the ground. A picture of the 1.05 km view with the switch at 500 m loses the waves and the
shallows' rings and keeps the colours. Pascal: "500 might be low"; the number is his to find by eye. To build it for
good: a key in `water.look` read by the CPU, and a fade in place of a switch, as the plants' share has.

The band Pascal saw (a hard edge across the view from 2 to 3.4 km up, a blurred grass-like texture on the near side and a
flat tone beyond, a V in his window): done 2026-12-20, and it was not the plants. Headless at Texel 150 m, 3850 m across,
tilt 35 it is a straight line, the picture is the same byte for byte with `--no-plants` (0 tufts are asked there) and gone
with `--ao off`: the ambient occlusion switched off where its 4 m radius is under 2 pixels, and the noise just above that
was the texture. It now comes in over 2 to 4 pixels (README, "Occlusion method"). The plants also stop by height now: none
from an eye 500 m over the ground (`plants::NONE_FROM_METRES`, to tune by eye), thinning from 250, and none asked for
by the frame past it. What is open: Pascal's own window has not been looked at since (a headless picture differs from it
in the plants only if its heights differ), and 500 m is a first number.

The blue band at a dike's foot (Pascal 2026-12-20, Texel's east coast, low tide: a band 3 to 5 m wide with a stair edge at
the foot of the sea dike at every tide): the generator's drawing paints the sea there where the field has no water; the shader
now shows the foreshore's wet sand instead (README, "The strip of drawn sea at a dike's foot"). Open: a soft step in tone with a stair edge between the strip's sand and the
wet sand beyond it, and the generator should stop painting the sea there (tiles). Two other things he sent, a groyne's stones with
the sea's current streaks across them and a zigzag between sand and water in a creek, are not found: not Texel's south, north-west
or west, nor the bench's groyne.

**What the numbers favoured first: culling the held chunks to the view, then a coarse far level, then streaming.**
(1) The frame was 14 to 16 microseconds a held chunk whatever is seen: done, above. (2) A far level from kind and height skips about a quarter
of a chunk's thread time with the SVG and three quarters with the land's fields, and frees the mesh (98 % of 0.62 MB), the plants' fields
and most of the water field and pieces: roughly 2.5 of a chunk's 3.1 to 3.7 MB, so about 1.5 GB of 75 m Texel's 6.2 GB would go
for chunks far away. (3) Streaming chunks in and out by distance is what takes the load and the pieces away
(half the load from a close start, and real size at 215 thousand land tiles, 70 to 130 GB, cannot be held at all), but it
needs (1) and (2) first and map-wide layout, relief and currents made in parts, which they are not (relief and
currents are 40 % of Texel's pieces stage).

How others make an open world, read 2026-12-20 from the pages Pascal sent and a search (what the pages say, not a
survey; the two videos themselves were not watched, their pages give only a title and a line of description):

- **Every method makes the frame cost follow the view, not the world.** Geometry clipmaps (Losasso and Hoppe,
  SIGGRAPH 2004, read in full): m nested n x n grids round the viewer, each twice as coarse as the one inside it,
  held as vertex buffers on the GPU and refilled only where the viewer moved; a 216,000 x 93,600 terrain at 60
  frames/second, n = 255 (about 3 pixels a triangle at 640 px), a level is left out when the viewer is too high for
  it to show. Chunked LOD (Ulrich, 2002; his page, not the notes, which came out as noise): a quadtree whose nodes
  are each drawn alone, picked by a screen error of about 2 px, geomorphs against cracks, nodes paged off disk.
- **lisyarus's Village Builder** (the blog's project page, February 2026; devlog #11 is "Map 1000x Bigger", 50 to 100 km
  maps): terrain and water share one chunk-based LOD system with asynchronous generation and drawing; octahedral
  impostors for the trees ("the main rendering bottleneck now"); coordinates in 20.12 fixed point against float
  precision; and the same fault as ours: its entity query "only supports iterating over all entities, which is clearly
  too slow". No numbers are given anywhere. His posts on a growing flat array of terrain chunks (a hash map's traversal
  1 ms became 50 microseconds) and a quadtree in one flat array are the storage for finding what the view touches.
- **Call of Duty's terrain** (Activision, Advances in Real-Time Rendering 2023, slides read as text): a height map and
  a quadtree, a patch at every node; the leaves are regular grids, the branches go through a mesh simplifier that
  outputs only x and y (the height is read from the height map), and vertices morph towards the coarser mesh as the
  camera goes away, until it is swapped. The top 6 levels of the virtual texture's mip chain are **baked offline and
  kept resident, the root page always**: "too low-rez for anything close, but at a distance that is what the GPU would
  want anyway", and they save memory and streaming because layers and decals are not streamed for ground that far.
- **Battlefield 3's terrain** (DICE, GDC 2012, slides read as text): a quadtree whose nodes each carry a payload, and
  the non-leaf nodes' payloads **are the LODs** (nearer the root, lower detail); only a fraction of the nodes have
  their payload resident; the coarse levels are made by the pipeline from the leaf data, not by hand; a cross-fade
  between a tile's LOD and the previous one; the streaming unit is the tile, with a second LOD kept in the parent
  node so that a far view needs fewer disk seeks (13 to 10 on its example).
- **Far Cry 5** (Ubisoft, GDC 2019): the GDC Vault listing says LOD, culling, stitching and drawing of its height-field
  terrain run in a GPU compute pipeline; the slides are over the fetch limit (10 MB) and were not read.
- **GPU-driven culling is a poor fit on Metal** (forum threads and bug reports, not tested here): Metal has no
  indirect draw with a GPU-written count, the way round is an indirect command buffer from a compute pass (which one
  developer measured about three times slower than a loop of indirect draws, and which cannot use fragment shaders
  there), and Dawn emulates multi-draw that way. This app is built and run on a Mac, so the culling is on the CPU,
  and what pays is fewer draws: a parent node of 2x2 chunks is one draw in place of four.
- **A far field by ray-marching a height texture** (Quilez's terrain-marching article, 2008 demo level): steps grow
  with distance (dt in proportion to t) and a distance cap ends the ray; no cost numbers, no comparison with a mesh,
  and no far-field trick beyond those two. Pascal's idea of a far chunk "drawn straight from hex data in a shader" is
  this or a baked coarse picture; the production systems above chose the baked picture and the coarse mesh.
- **Godot's forums** (opinions, one user each): partition, LOD, batch or instance; a radius that loads the sharp
  version by speed and size; an impostor per tile past a distance; the engine's own mesh LOD keeps every level in
  GPU memory, so a map made of its own levels needs its own. Nothing tested.

What that says of the app: the chunks are already Ulrich's independent nodes, and what is missing is the **tree above
them**. At 1894 chunks the whole-map view draws 1894 nodes of 128 m; a chunked LOD draws a few dozen nodes, each
a coarser mesh and picture for 2x2, 4x4, ... chunks (Battlefield's non-leaf payloads, Call of Duty's baked top
levels of the virtual texture, always resident), picked by the pixels a metre at its nearest point (the rule the
mesh stride and the picture levels already use). A parent is made from tile kind and height alone (the far level of
(2)), its children are resident only when the view is near, and a child is made on demand: that is (1), (2) and (3) as
one structure, where the order above is the order of building it. A step on the way that was quite small, (1), is done as a test of each chunk against the ground sight; a
rectangle of chunk coordinates and a flat array of chunks in place of the loop over all the page holds is for when the
lookup shows in a profile (it is not in the 3.0 ms frame). Not decided: whether a clipmap (a fixed ring of grids, no quadtree) would suit a
hex map better than the tree, since a clipmap's cost is fixed by n and the number of levels and it needs no merging
of pieces; its cost is that every level is regular, while our chunks carry pictures drawn by the generator.

## Start maps of the rock coasts (2026-12-20, built)

Pascal started a 70 by 70 start map and asked how to get the other cliffs ("does standaard stuff how can we get other
clifs or what ever"), then "Yes, add it" and "finish it off". Built: a start map is of a coast, `--coast
dutch|chalk|cornish` on the app (window, `--picture`, `mcp`, `call`) and on `atrium-cli tiles` (`Start::with_coast`,
`Coast`). The Dutch start is what it was, to the tile (its three snapshots did not change, its version is still 5).
The chalk coast: a haven with a tidal creek, a long cliff whose height keeps level and slopes, a bay, hanging dry
valleys, a slipped stretch, hills on the plateau, farmland behind. The Cornish coast: slate cliffs and heath, a
headland, one to four coves each with a pocket beach and a stream, a wooded tidal creek with a marsh at its head,
small fields. Each coast has its own start version, so tuning one refuses no other coast's share codes; the share
code is format 6 (it holds the coast; older codes are refused). Tests over 320 maps (four sizes, forty seeds, both
coasts) found three faults pictures had not shown: a stream in two pieces, a cove with no sand, a pond of sea in
the headland's fork. Tiles README, "The chalk coast", "The Cornish coast", "The share code".

Open, for Pascal: the look of both (two pictures sent, 44x36 seed 1 from the sea); the haven's mouth has no shingle
bar; the lighthouse and the engine house are not placed.

Then (2026-12-20): another start map in a running window or headless world: the `start` tool (size, coast, seed, each
left as it is when left out; `discard` to lose changes) and the keys `M` (next seed, shift previous) and `C` (next
coast); a map with changes of its own is refused. Map-app README, "Another start map".
Tried in the window through the control channel: Dutch 30x26 to Cornish 44x36, flat tiles at once, the whole map
after its layout. For the second or two between, lines of the map before show over the flat tiles.

Tooling for the next landscape, not built (from the cost measurement of 2026-12-20, `AGENTS.md`, "What a round
costs"): a coast's numbers in a data file the app reads again, so tuning one needs no build; one picture of many
seeds as flat tiles (`atrium-cli tiles`), for judging twelve maps at a look; the shore line, the band behind it and
fields by noise shared between coasts when a third one needs them.

## A chalk coast (2026-12-19, round 1 built)

Pascal: "experimenting with other coast lines", a new tile kind, "Real Dover, up to 100 m", "make it like these 4"
(`docs/sketches/chalk-ledges-wide.png`, `chalk-cove-wide.png`, `dover-south-foreland-wide.png`,
`dover-langdon-bay-wide.png`). Round 1 built: the kind `ch` chalk (palette, share code format 5, older codes refused);
plain chalk a down of 16 m, raised chalk 12 m a ring of raised tiles to about 100 m; it comes down to other land and
to inland water no steeper than 1 in 2.5 and never lifts the land beside it; at the sea a foot of 4 m and a face of
75 degrees, bare white where steeper than 45 degrees, with no turf on it. Contours every 5 m over 40 m. Scenarios
`chalk-bluff-tiles` and `chalk-cliff-tiles`. See the tiles README, "Chalk stands as downs", and the
map-app README, "Chalk: downs and a cliff".

Round 2, the face's look, built 2026-12-19: the ground's shader paints a rock's bare ground from the
world's position and height and reads nothing of the picture there (`rock.rs`, `rock_ground` in `water.wgsl`): the
soil cap at the brow, the warm off-white face greying low down (its flint bands were taken out on
2026-12-20, Pascal: "remove the bands"), rounded buttresses whose flanks take the light in three steps, the algal band over the lowest 5 m and a
flint shingle foot; the chalk turf the photographs' khaki olive; a class check that the face is the same with the
pictures magenta; a `rock` debug view. See the map-app README, "The face".

Round 3, built 2026-12-19: **the ground casts the sun's shadow** (a cliff on the beach and the sea, a
dune on its lee, onto water, plants, trees and posts alike), from a field of the shadow's top made on the CPU by a
sweep away from the sun and looked up once a pixel in the trees' shadow pass (map-app README, "The ground's shadow by
the sun"); and, after Pascal circled three dark slabs on the bluff ("the chalk cliffs don't have these wood poles or
any poles or any of that"), **no dark verticals on a chalk face**: the face's way is summed over seven samples, its
folds change its tone softly by their turn and by no more than a quarter of the light's range, their relief grows
with the face's height (none on a 16 m bluff), nothing of them runs through the splash band, and a check finds a post
or a plank on both chalk scenarios at 9, 14 and 19 (README, "The face"). Point B of the round (facets meeting in sharp
edges, spacing by the face's height, bedding as many thin level lines) and point C (the foot's undercut line, algal
band and white water; debris fans on shingle; green over the brow) are **not done**.

Round 4, built 2026-12-19: **a slope takes as much of its own shadow as it turns from the sun** (the
downs' round dark dots at 17:00 are soft shading now; a dune's lee, a dike's back and a cliff's shadow on its beach
are whole), checked on a sheet of slopes at 8, 17 and 19; a texel's shadow top comes from the sun's side only (the far
mesh's check failed at the foot of slate's wall); the posts check judges each side by its own tone and the faces in
one colour, and runs on the slate scenarios too (map-app README, "The ground's shadow by the sun" and "The face").

Round 2 of the shape, built 2026-12-19: the foot follows the shore's plan (15 m in a bay, 4 m along a
straight shore, none at a point, `height/foot.rs`); the sea's bed off chalk is the wave-cut platform at 1 in 60
(`height/platform.rs`), dry 84 m out at low water; where a cliff ends beside other land the chalk is lifted to that
land's height by the shore (it stood up to 11 steep by sand) and a sea dike ends against the chalk instead of standing on
it; a strip of plain downs between raised is a dry valley, hanging at the plain's 16 m where the cliff cuts it, its floor
falling to the sea at 1 in 25 where it heads in the down (`layout/valleys.rs`). Round 3 of the valleys, after the owner
rejected the seven equal humps of `chalk-hanging-valleys-tiles` as a saw: the down's rings run through a valley, which is
cut into it with a rounded floor and sides of 19 to 23 degrees, each valley its own from the seed (`height/cuts.rs`);
the scenario is repainted as a coast is (a long level stretch, a slow climb, a slow descent, dips that differ), with a
second camera low along the coast (`chalk-hanging-valleys-from-the-sea-tiles`), and `tests/brow.rs` checks the brow's
profile along it: level runs, slopes no steeper than the down's own, dips not alike. New scenarios `chalk-bay-tiles`,
`chalk-bay-at-low-tide-tiles`, `chalk-bay-from-above-tiles`, `chalk-cliff-end-tiles`, `chalk-cove-tiles`,
`chalk-hanging-valleys-tiles`, `chalk-hanging-valleys-from-the-sea-tiles`. See the tiles README, "A chalk cliff's foot follows the shore's plan" and
the two after it.

Ledges built 2026-12-19: chalk lowered (`ch-`) at the sea is a landslip, a sea cliff, steps and the high
cliff (tiles README, "Chalk lowered at the sea has slipped"; scenario `chalk-ledges-tiles`). The risers
are small faces of about 72 degrees and the app's soil cap goes with the face's height (`rock_soil_whole_face`), so
they show as white chalk under a line of soil. The slipped ground ends against one rounded scarp (2026-12-20), with
no rib between two tiles. Open: tread and riser figures from a source.

Next rounds, each with its figure named in `height/cliff.rs` and the README's known gaps: points B and C above; the platform's channels and weed zones; stacks below the size of a
hex; the lower face's plants at Dover; the ground's shadow made off the frame's thread (an hour's change makes it
whole in 20 ms at 30x26 and 100 ms at 70x70).

Round 4, built 2026-12-19: **fallen blocks** at the foot of a chalk cliff (`LandmarkKind::ChalkBlocks`,
`height/blocks.rs`, `scripts/chalk-blocks.py`): a heap about every 50 m under a face of 70 m, rarer as it is lower, none
where the ground inland is under 10 m, uneven from the seed; scenario `chalk-blocks-close-tiles`. The model was
made again on 2026-12-20: broken slabs, white over a foot of weed and algae, for boxes in the algae's cream. Open:
old rounded blocks and a fresh fan, blocks out on the platform.

## A Cornish slate coast (2026-12-19, round 1 built)

Pascal: the four `docs/sketches/cornwall-*-wide.png` next, figures in `docs/cornwall-coast-figures.md`, looks in
`docs/coast-look-references.md`. Round 1 built, the second kind with a cliff: the kind `sl` slate (palette, share
code format 5 with chalk, kind number 23); plain slate 24 m, raised slate 10 m a ring to 100 m, a scarp of 1 in 2;
at the sea a wall of 75 degrees to 12 m and a slope of 45 degrees over it rounding into the top, the crest of a
narrow headland rounded; bare in one rock tone where steeper than 1.25, the same low turf as chalk's elsewhere. The
cliff's figures moved into the kinds (`kinds::Cliff`), chalk unchanged to the bit. Scenarios `slate-bluff-tiles`
and `slate-headland-tiles`. See the tiles README, "Slate stands as downs", and the map-app README,
"Slate: the Cornish hard-rock coast".

Round 2, built 2026-12-19: **the wall is painted by the app** as chalk's face is (`rock::SLATE`, the
`slate_*` keys, a case of `rock_palette`): black at the water, orange lichen in patches over it to 9 m, the rock's
brown-grey going to pale grey-buff higher, paler beds dipping 55 degrees west, no shingle foot (map-app README, "The
wall"). The wall's toe is the wall (2026-12-20): the sea's samples beside it are its rock, so the sea no longer
runs up it in teeth.

Next rounds: the outcrops and crags through the slope's turf; the cleavage; the lichen on ledge tops; thrift, heather
and gorse; reefs, stacks and the boulder beach at the wall's foot; a sheltered
coast's lower wall; the wall against the photographs (a quarter to a half of the height there, 12 m published);
the tin coast's engine house; the tidal creek.

## The sea at a steep shore (2026-12-19, built)

What the sea does where it meets ground steeper than 1 in 4: the breaker type (Battjes), the run-up (EurOtop
2018), a wall's impact or standing wave (EurOtop's `h²/(H L)`), the reflection off rock (Seelig and Ahrens), in
`crates/map-app/src/steep_shore.rs` with tests, and drawn as a band of white water along the face's foot whose
bursts come with each crest and fade (map-app README, "The sea at a steep shore"; debug view `shore`; bench shape
`rock`; scenario `steep-shore-rocks-and-a-wall-faked`). On the start map it shows at the offshore
lighthouse's mound and the stone groynes; the sea dike's foot is unchanged, as its toe is in 0.19 m on the
foreshore. A map of where a steep shore is near, made with each chunk's field, keeps the search off the open sea: the bay's
water 4.7 ms a frame before and 4.85 after at 1440 by 900, a beach with no steep shore the same. The run-up stops
at the top of the face (a groyne's crest). `sea-bay-tiles-8ms@0` differs at the mound and was
approved again on 2026-12-20. Open: overtopping and diffraction are not drawn (see the README's known
gaps).

## A Cornish tidal creek (2026-12-19, built, approved 2026-12-20)

From Pascal's sketch `docs/sketches/cornwall-tidal-creek-wide.png` (a Helford creek), on the coordinator's briefs:
rules where the tide and the sea's salt water reach, each holding everywhere (tiles README, "Where the tide and the
salt reach"; map-app README, "The bed a river or a creek uncovers is mud" and "A strand under a wood"). The salt
decides, not the tide: a marsh on a shore of the sea is salt meadow with no reed; no reed within a metre of the sea's
shore or up a line as far as its water is mostly the sea's, no alders on the sea's shore; up a tidal river, whose
water is fresh, reed, alders and a reed marsh stay, with mud uncovered below them at low tide. A shore of the sea is
sheltered when the open water to the rim is a window of under 45 degrees (`height/shelter.rs`, after the MNCR's
exposure by fetch); there a wood comes to the high-water line with its crowns over the water and is a low oak wood,
a strand of shale, shingle and weed lies under its edge, and the sea's bed is mud; on an exposed shore a wood keeps
back and the bed is sand. The tide runs up a stream or a marsh's creek from where it ends in tidal water and its
water falls to a 0.1 m trickle. The mud the tide uncovers is drawn pale silver grey with the water's tint, a darker
rim and patches of algae, after the photographs (`docs/coast-look-references.md`, section 10). The scenarios
`tidal-creek-at-low-tide-tiles` and `tidal-creek-at-high-tide-tiles` are a ria, the sea in a drowned valley, with a
narrow mouth to the south-east.

For Pascal to decide, nothing approved or blessed:
- Bench pictures that differ from the approved ones (`--bench-check`): `zwin-at-low-tide-tiles`, 5.1 % of its pixels
  (the slufter's creeks drain to a trickle between banks of the new pale mud at low tide). Every other approved
  picture is as it was, the sea's wet sand with it.
- Two tiles snapshot tests fail and are not re-blessed: the big pick's top-view drawing (547,772 bytes to 551,288:
  65 of its 128 reed clumps gone, its marsh by the mouth drawn as salt meadow, 233 of its 319 trees lower by its
  sheltered sea, 6 gone and 12 at new places), and the start map's pieces' text (seed 1, 30 by 26: 63 of its 1,366
  reed clumps gone, its trees as they were).
- Over the 36 start maps and the big pick 2,190 of 53,992 reed clumps are gone (2,144 on salt marshes, 44 up
  streams, 2 on the sea's shore) and 534 of 137,785 trees are lower and oak-led by a sheltered sea, 6 gone, 12 new.
  The first version, keyed to the tide's reach, took 5,170 clumps and changed 12,973 trees along fresh tidal rivers.
- The low-water channel (2026-12-19, built, approved 2026-12-20; tiles README, "A sheltered creek's channel
  down its mud to low water"): a stream or a marsh's creek that ends in a sheltered creek's mud runs on down a
  winding channel 2 to 3 m wide to where the sea keeps water at low tide or to the map's rim, sized from the ebb of
  the mud and the line's discharge as the river mouth's channels are, and holds the line's 0.1 m trickle at low
  tide; a blind arm fed by its mud alone stays dry. On the bench's creek the channel changes 0.8 % of the picture at
  low tide and 1.0 % at high (the deeper bed shows through), 4 % of a close view; the zwin and the slufter scenarios
  are as they were to the pixel. Of the start maps only 44 by 36 at seed 8 changes (a 35 m channel from its marsh's
  creek to the river mouth's channel). Open: no runnels (neither carved nor drawn); with the Texel range of 1.4 m
  the bends are 24 to 37 m long and swing 3 to 5 m in the middle of the creek, not from side to side of it as in
  the Helford's photographs (range 4.7 m); a faint staircase of shading along the channel's banks, where its side
  meets the sea's bed on the carved bed's 1 m cells.
- Cost: the surface step 2.7 to 4.0 ms on the 30 by 26 start map (4.6 to 6.5 ms on 44 by 36), the trees as they
  were; the ground's vertex is 4 bytes longer (a sixth attribute after the rock's, the strand and the sea's mud: 36 bytes
  in all).
- Joined with the cliffs (merged into the main tree): a chalk or slate cliff's shore inside a ria is a sheltered salt
  shore, so its bed is mud, but a wood behind it keeps back as from any water and comes down only to a stretch it is
  on, and the strand lies on the wood's ground and in the water only, never on the rock or at a cliff's foot
  (`a_wood_behind_a_cliff_on_a_sheltered_shore_...`). The pocket beach's shore is exposed: no mud, no strand.

## Weather and clouds (2026-12-24, in `look-all`)

A weather state (cloud cover, rain), clouds that drift with the wind and cast shadows, seen in a walk's sky and
thinly from above (`crates/map-app/README.md`, "Weather and clouds"). The five cloud pictures are approved
(2026-12-24). Read from a baked picture since, they cost 0.06 to 0.2 ms over a clear sky (0.5 aimed at).

## Rain (2026-12-24, on top of the clouds)

Rain from drizzle to a downpour: streaks in the walk and a veil from above, rings on water, wet and darker land
that dries afterwards, and the distance fading in a walk (README, "Rain"). The clouds' noise is now read from a
picture, which made the clouds cheaper and changed how they are arranged. Light and wetness follow the rain.
In `look-all`; Pascal approved the three rain scenarios and, for now, the four cloud pictures redrawn since
(2026-12-25). Measured 2026-12-25: the baked noise casts the computed one's shadows (share, darkness and edge; README,
"Weather and clouds"), so the fainter look of those four pictures is where the clouds happen to be. Open:
snow is not drawn; the streaks of a rain with no haze in the air are still covered by a walk's sky.

## A more realistic weather (2026-12-25, steps 1 to 5 of 6 built)

One weather worked out over time from a seed, with wind, cloud and rain agreeing, and fog, dew, showers with
puddles and a thunderstorm as its consequences: `docs/realistic-weather-plan.md` (six steps, one session each),
the figures and their sources in `docs/realistic-weather-research.md`.

Step 1 is built (map-app README, "The weather over time"): the weather goes on by itself with the day's clock, a
hand can hold any value, and a forecast is printed. Step 3, morning dew, is built (map-app README, "Morning dew"),
its four scenarios approved. Step 2, fog and mist, is built (map-app README, "Fog and mist"), its seven scenarios
approved (one with fog and dew together); it costs 0.2 ms a frame where there is fog. For Pascal to judge: whether the
days feel right and how the dew, the fog and the showers look, all partly by eye.

Step 4, showers and wet ground, is built (map-app README, "Showers and wet ground"): rain
from the clouds that are seen, veils from afar, water remembered per 16 m, puddles, splashes, dry ground under crowns.
Its seven scenarios are approved (2026-12-25, by the lead).

Step 5, the thunderstorm, is built (map-app README, "The thunderstorm"): a cell with its gust front, burst and lighter rain
that some cold fronts and most hot, humid days bring and `Z` holds; lightning that lights the land; thunder as an event with
its delay and bearing, not heard yet. Its three scenarios are approved by the session that built them, for Pascal to judge: how
dark it gets, how bright a flash is, how often a storm comes. Open: the flash rate has no source; the edge of its rain hardly
shows from above; swell after the wind, hail and sound are not made.

Found while measuring it, older than it, and done on 2026-12-25: the trees' shadows took 47 ms of a frame in a walk beside a wood under a
low sun (19:48, 2560x1720). A pixel now asks only the trees in line with the sun (map-app README, "The trees' shadows by the
sun"): 1.5 ms there, on wet ground and dry, and no more than before at noon and from above; a test bounds the count.

Left over on showers and wet ground:

- From a walk a shower's shaft ends in a fairly straight, upright edge, so it reads a little like a wall.
- Cost, over the same scene in even rain (0.5 ms a frame asked): 0.45 for a shower over the land, 0.3 on a track with
  puddles, 0.55 close to a wet path, where the bare wet ground fills the view: over by a little still, and what is left is the
  look (README, known gaps). The frames themselves are 0.3 ms cheaper since 2026-12-26, wet and even alike.
- Under a bridge's deck the ground is not kept dry.
- Shade does not slow the drying: a wood's edge dries as fast as its field.
- The low corners of a field do not gather water: puddles lie where a noise has its hollows, not where the land is low.
- No shaft is seen under a shower more than 4.5 km off, and it fades from 1.5 km.
- The scenarios of dry ground under a crown show a clump of a wood, not one oak; no source was found for what an oak's crown
  holds (1 mm is taken).
- The puddles' scenario is partly under a cloud, not in full sun.
- A map of more than 512 cells of 16 m (8 km) along has no water on the ground past them.
- Seen in the bench's pictures and clips only; nobody has watched a shower in the window.

Open on the dew: it costs 0.2 ms a frame where there is dew at 2560x1720 (budget 0.1; a dry day pays nothing), spread over
its parts: only without its sheen and its glints would it be 0.1 (map-app README, "Morning dew"), though a dewy frame is
0.4 ms cheaper than it was;
the shade of a cliff or a dike is not counted; some glints run together into short dashes; the walker's glow
has no shadow of the head in its middle.

The sky and the fog, put right (2026-12-25): a sky that rains is one even grey layer; ground fog lies along the ditches and in
the low, wet ground and not where a noise says; a sea fog has a top and a front; falling rain fades with its own
distance (README, "Weather and clouds", "Fog and mist", "Rain").

Open on the fog: it hardly shows from straight above; banks do not rise or tear; the paper round the map is not fogged; no
source was found for how wide a sea bank's front is; how fast ground fog deepens is by eye (Izett and others 2019
make it a doubling in about an hour, `DOUBLES_HOURS` has 1.5).

Old faults of the gale and the dawn, fixed (2026-12-25, in `look-all`, the four storm pictures approved by the lead): the
foam streaks were straight hair lines, the sea looked no higher at 24 m/s than at 14, and the crowns were orange
before sunrise. The straight white strokes in the estuary's sea were the edge where the surf's carried foam, taken
along the bed's slope, turned over at a bar's crest; it goes down the wind now.

Left over on the stormy sea:

- 24 m/s is hardly plainer than 20 m/s, above all over a whole map: the sea's mean tone does not follow the white share
  (to try: wash the open sea towards the foam's tone by the whitecap and streak cover, in place of the haze).
- From mid height the foam streaks are hard to tell from the surf's lace (thin solid ones, tried, read as hair lines).
- Waves read higher by tone, foam and haze only, not by shape.
- Surf rows are weak on a flat beach.
- Some short straight edges of white are still in the estuary's sea (the front of a breaking crest, a thin line off the
  south shore of the island).
- A gale still costs what it did, about 1.5 ms over a calm sea; the streaks are the dearest of its new parts.
- Measured in `look-all` with the showers also in (2560x1720, quiet machine): the storm on the beach 10.3 ms a frame,
  the estuary 15.7, the slate headland 14.5 (10.5, 15.3 and 13.9 before both); the rain of a storm pays the showers' cost.

## Left over on smooth frames (2026-12-25)

Done: the maps that follow the clock and the weather are made on a worker (map-app README, "What never runs on the
frame's thread"; measure with `--bench-hitch`). On a 100x100 map the clock at an hour a second went from a median
frame of 300 ms to 8 ms. Still on the frame's thread:

- The draw list, every frame: 3 ms, up to 9 ms. Recording and submitting it: 5 ms, up to 15 ms. Together they are
  the 0 to 11 frames over 16.7 ms left in a day of 1440.
- Animals posed, every frame they are seen: 0.2 ms, up to 0.6 ms (2 ms once).
- After an edit, each chunk that arrives is given to the GPU: about 2 ms a chunk, of which the 1.3 of its meshes
  are a worker's since the far ground mesh (what is left is not measured again); landmarks, walls and surroundings are
  placed again. Not measured by `--bench-hitch`, which paints nothing.
- Timber props are built for the whole map on every layout (`layout/props`, tiles): 65 to 190 ms at 100x100
  on the layout's thread, not the frame's. Per piece it needs fence runs that do not cross pieces.
- A window's `screenshot` makes the derived maps on the window's thread, to be exact: a few hundred ms, once.
- Once, the first time: the day panel's texture 1 ms.
- The ground's shadow steps 2 to 3 degrees of sun at an hour a second; the dew's shade swaps without a blend.

What would buy most on the GPU, guessed from leaving parts out at 2560x1720 (noisy, the GPU was shared; measure
again on an idle machine):

- The living water's pixel shader: done, 5 to 11 ms a frame less where water fills the view (map-app README, "What a pixel
  of water costs"). It is still 4.5 to 6 ms there; no single part left in it is worth more than 0.6 ms.
- The grass tufts seen near: done, only those that are seen are drawn (30 to 70 % of those asked; map-app README, "Grass and
  flowers"), 0.6 to 0.8 ms less. A wide heath's plants, 5.3 ms at high quality after
  this, are 2.4 since a tuft's colours are worked out once (next to it in the README; 0.7 at the low quality a window
  starts at).
- The ground from map height on 100x100: done, 2.4 ms of the frame's pass less and 36 MB of meshes for 357 (map-app
  README, "Far ground, far grass and far trees drawn as far as they are"). The about 9 ms left are pixels: the ground's
  shader, not its triangles.

## Sound on the map (2026-12-25, steps 1 to 4 of 6 built)

The map app plays through Atrium's engine in-process: the listener is the walker, what is on the map is the source,
the weather drawn is the weather heard. `docs/map-sound-plan.md` (six steps; the first is the sea and the wind from
where one stands, on headphones, proved by a measured render).

Built: step 1. `crates/earshot` says what is heard (surf and wind, with bearing, width, distance and level); the map
app plays it on headphones (`--sound`, `Y`, the `sound` tool, `--sound-render`; crate README "Sound").

Built: step 2. The rain is a bed with its level from the rate by a published law; the wind gusts where and when the
drawn gusts pass, as deep as the weather's gustiness says, and rises ahead of a shower; a day that goes by is heard as
it is forecast (`--hours`, the tables in the crate README). Open: how the rain sounds is parked; the drawn gusts do not
follow the gustiness yet, the heard ones do; a bed's fade of a second takes the start of a shower when the clock runs
fast. Next: the plan's later steps.

Built: step 3. The wind in one wood or reed bed and one stream at a time, from where they are, with the level at a
distance from published measurements and the gusts of step 2; the `sound` tool also says where the nearest of each is.
For Pascal: a reed sound is missing (`even-soft-wind` plays for it), and whether a sandy lowland stream should be as loud
as the stony one its level was measured at. No start map lets one hear its reeds, as louder woods stand beside them.

Built: step 4. Gulls, four songbirds, frogs and crickets are heard from where they are, by the sun's height and the
weather; ten voices beside the six beds, the loudest, none coming or going within two seconds (map-app README, "Who
calls"). For Pascal: the voices that are missing (buzzard, crow, stork, every water bird and mammal; the list is there), and
the levels without a source (gull, frog, crickets). Open: a walker hears no gull, as the sky's birds come only to the view
from afar; the engine's air takes too much near 5 kHz (some 3 dB in 80 m); how far apart singers live is by choice.

Not yet judged by ear, and the window's sound thread has never run on a sound device: the
first time is Pascal's. Open: the surf's absolute level (the published curve's measuring distance is a guess, 3 dB
either way); a table of measured offsets stands between a bed's dB(A) and a preset's level and must be measured
again when a preset's sound changes; front against back is not tested; the sounds are found from the build's
repository path; a bed far under the loudest one is still played (masking is not worked out); the map app's
binary and clean build grew (156 to 167 MB, about 70 % more build time).

## Parked

- Raising land more than once (a cap of three levels was proposed).
- A share code for a map started from one tile.
- The remaining 0.45 s wait after placing a tile (whole-map `Layout::new` and `pieces()`).
- Modelled assets for trees, reeds, bridges and fences.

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
  occlusion on and off. For a day the app started with mild and the occlusion on, for a day with
  neither (with grass on the fields they were not nice, Pascal's word), and since 2026-12-12 with the
  occlusion and no depth of field (the bench with neither, and a debug view of the water has neither). Close and tilted is where they show:
  `--view 334,-345,130 --tilt 55 --dof tilt --ao on`. Known: a tall tree's crown stays sharp while
  the ground behind it blurs; the occlusion is plain at the feet of trees and faint at dikes and
  banks (the relief is low); it costs about 2.2 ms a frame at 1440x900, the depth of field 0.4 ms.
  The numbers are in `crates/map-app/src/frame.look`. The keys were never pressed by hand.

All twelve steps are done. From here the standing rule holds again: nothing is committed unless
Pascal says so in that message.

## The pond scene of the sketches (from 2026-12-24)

The target is `docs/sketches/eendenkooi-swans-tile.png` and, since the second round, nine more that Pascal named
(`dutch-landscape-tiles`, both `campsite-sheep-tile`s, `dijk-en-wiel-map`, `uiterwaard-map`, `pond-map`, `field-kinds-v2`, both
`dutch-3d-layouts`). Built: the pasture, the sketches' measured colours on all grass and fresh water, a trodden path,
sheaves of reed, a muddy bank, the map's edge of earth (map-app README, "Grass and flowers", "One water across a join").
Pascal approved the look and its bench pictures on 2026-12-24. Still in the sketches and not on
the map: reed screens and the bird hide, pollard willows (ask first: he
chose weeping ones for the lanes).

## Timber props (2026-12-25, in `look-all`, pictures approved)

Fences, gates, stiles, junction posts and bridges from models after Pascal's scans (tiles README, "Timber props";
map-app README, "Timber"). By the sun each part throws the shadow of its
own shape. No fence crosses, doubles or folds back on another on any start map,
none stands on a dike, a field's fence is smoothed as a path is, and the rails of a gate at a bridge reach the water
(2026-12-26; the check is in `layout/props/tests/meetings.rs`, bench `timber-dike-fork-tiles`,
`timber-dike-with-a-path-tiles` and `timber-gate-on-a-dam-tiles`). Every gate and stile has fence or water on both
sides (2026-12-26). Open: an open gate's leaf is not checked against the
fence beside it; a post at a chunk's edge is turned by the bays of its own chunk only; a bay is straight, so over a hump
its rails sink in; a fence reads as bare posts from a little way off (wire is gone beyond some 40 m across a 1600-pixel view, rails beyond 100 m);
walking on a bridge's deck; the woven reed screen; props built for the whole map on each layout (see "Left over on
smooth frames").

## Birds over the map (the herring gull 2026-12-17; buzzard, carrion crow, white stork 2026-12-25)

Pascal: rig the birds (`zeemeeuw`, `crow`, `stork-fly`, `buizerd` in `docs/sketches/`), "starting with zeemeeuw",
seen only from above, "First you need top optimize the poly count more"; then "Seagull first". Done for the
gull: `art/map/birds/zeemeeuw-overhead.glb` is 600 triangles (was 8,243, the scan 466,404) with five bones and
two loops, `Glide` and `Flap`, made by `scripts/optimize-model.py` and the new `scripts/rig-bird.py`; the map app
reads its skeleton and clips, poses it every frame and flies it as a gull flies (`crates/map-app/src/birds/`,
README "Birds"). The gulls belong to the view (Pascal: "Like fly for 15 sec or so only
from a far if moving out of screen it's gone and if zooming it flys out of screen"; before that "It can go
either way", "the bird it self can fade in and out and pop up"): seen from afar one comes into the window
every twenty-four seconds or so, fading in as it circles to the left or the right on still wings, holding
its place whatever the wind, flies straight on flapping and fades out, 20 to 45 seconds (Pascal: "they are
gone to fast leave them like 20~45 sec"), at the slow end of a gull's speeds (8 m/s
soaring, 10 flapping; Pascal: "it goes to fast i think"); out of the window it is gone; nearer than
afar those in sight fly off and none come. In the map's window, the headless world and a `--picture` (key `B`,
`world {"birds": ...}`, `--no-birds`), and in the bench (`birds: on`, `gulls-from-afar-tiles`; by hand with
`bird:`, `gull-soaring-close-tiles`, `gull-flying-on-tiles`, `gull-coming-into-sight-tiles`; approved by
Pascal). They fly as high under the eye as leaves the window room for
their circle, and no lower than 25 m over the ground (Pascal: "i think it needs to fly higher"; a ceiling of 300 m made them one to three pixels over a 70x70 map and went), and a gull is drawn 1.5 to
3.5 times life size, each its own (Pascal, in the game: life size "to small"; "1.5x and 3.5x or something
is fine as well just change sizes up bit once a while"): 30 to 75 pixels wide from wherever the map is
looked at. From an eye over 183 m up they fly at half its height ("i think they should fly halve the
height") and are flown and drawn as many times larger as keeps them the same in the window. The `spawn` tool and the `N` key bring one
on demand, by name, at a place and a size (made for any thing that lives in the world later, not only a
bird).

The buzzard, the carrion crow and the white stork (2026-12-25) fly each its own way (soaring circles and a
glide; straight beating passes in ones to threes; a wider, slower circle and a glide with deep beats), and which
of the four comes is by what is under the window; figures and sources in the README. Scenarios
`buzzard-soaring-close-tiles`, `crow-passing-close-tiles`, `stork-soaring-close-tiles` and `birds-from-afar-tiles`
are approved (2026-12-25), and `gulls-from-afar-tiles` now says `birds: herring-gull`. A bird
throws a soft shadow by the sun, as large as it is drawn. Not done: where the birds fly to, sitting and walking (but for the
stork of the meadows), the gull's last second of its circle (bank eases
before the turn stops), Pennycuick's tables.

The palette (2026-12-17): a click on the chosen row chooses none, and then the map is looked at and not
changed (`choose {"choice": "none"}` from a tool). The scale's panel also says how far over the ground the
eye is ("above ground 225 m", Pascal: "can we in the zoom meter thing also show distance to ground?"), and
`view` answers it.

## Shaders for what grows (2026-12-12, in progress)

Pascal asked for shaders only, built in the bench, one type at a time with a picture after each, led by
`docs/sketches/` and five references (the Airborn trees, a bush shader, bevy-grass, bevy_meadow, an anime
grass tutorial). The list of terrains and types and the order is `docs/plant-and-tree-shaders.md`. Done:
the trees' shader is its own file in the bench's list (`trees.wgsl`, reloaded on a save); two scenarios,
`swatches-every-kind-of-land-tiles` and `crowns-wood-and-orchard-close-tiles`; a faked scene can stand trees on a plain grey floor (`tree:` lines, `crowns-alone-on-a-grey-floor`, with the sketch's tree beside it), to see a shader alone. Rebuilt on Pascal's word after comparing with the sketches (2026-12-12): a tree seen near is now made as the sketches' are, a crooked trunk forking under the crown, a branch to each of six clumps (one on top, five in a ring with gaps between), a dark inside to each clump, and 30 five-petalled leaf rosettes a clump, each one of three hard tones (warm yellow-green lit, the crown's colour, a darker shade) with a darker rim; every part a camera-facing quad made in the vertex shader, all numbers by eye in `trees_shader.rs`, about 2 ms a frame close up. The branches hardly show between the clumps yet. Pascal approved the look and the seven pictures (2026-12-12).

Then the willows: a standing tree now says how it grows (`atrium_tiles::Growth`, crown or willow; a row tree,
the only kind being a lane's willows, is a willow), and the instance carries it to the shader. A willow seen
near is drawn as Pascal's reference picture of a weeping willow and the sketch's ("Dijk & wiel"): the crown's
crooked, forking trunk with a branch to each of five clumps, a dark inside to each, and 60 strands a clump,
each in two pieces, one over the clump's dome and one hanging down from it, lit on top and darker to its end
(numbers by eye in `trees_shader.rs`). Tried and dropped on his word, in this order: a pollard of narrow leaves
on a dome, long streaks along shoots ("grass on a stick"), rosette clumps on a pollard trunk; what he wanted
was the droop ("it's the droopyness"). The lane's willows are pollards in life; they are drawn weeping by his
choice. Two scenarios: `willows-alone-on-a-grey-floor` (beside the sketch's weeping willow) and `willows-lane-close-tiles`. Pascal approved them with the sketch's colour (2026-12-12): the drawing's row trees are now the sketches' willow yellow-green (`ROW_TREE_FILL` 9b965c, edge 5d5a37), which also changed the willows of the swatch picture, approved again. Then the pines (Pascal: "pines first", 2026-12-12), with apple trees and birches added to the list after them:
a tree now knows the kind of land it grows in (`Tree::kind` in the layout), and a heath's trees are pines
(`Growth::Pine`). A pine seen near is a tall bare leaning trunk forking at about half its height into a
branch to each of five flat pads (one on top, four round it, spread wide), each pad a crown's clump flattened
(a dark inside and rosettes in three tones); numbers by eye in `trees_shader.rs`. Two scenarios:
`pines-alone-on-a-grey-floor` (beside the "Stuifzand" sketch; the right one in the sketch's pine colour,
556244) and `pines-on-a-heath-close-tiles`. Pascal approved them ("looks good"); the heath's trees stay in the
plain tree green, the sketch's darker pine green not chosen. When every kind of tree is done, one more round
on the trunks, all kinds together (Pascal, 2026-12-12). Then the apple trees: an orchard's trees are `Growth::Apple`, the crown on a trunk 1.7 times as thick with
sixteen apples (`APPLE_*` in `trees_shader.rs`, by eye: far bigger than real ones, as the sketch draws them)
on the ring's clumps, turned to the camera's side and more low than high. The generator's orchard trees were
3 to 4.5 m tall under a crown 4.4 to 5.2 m wide, a dwarf tree's height with a standard tree's crown, so the
crown sat on the ground; they are now standard trees (hoogstam) as in the sketch, 5.5 to 6.5 m, a clear trunk
of about 2 m. Pascal approved them ("orchard looks good", 2026-12-12), with the two pictures
that have an orchard in them. Then the birches: a bog's trees are `Growth::Birch`, as the
sketch's "Hoogveen" has them: a slim white trunk with short dark marks (the bark from each piece's length
in metres) leaning a little and bowed, going up nearly to the top, and twelve small clumps of rosettes on
short branches along its upper part, widest a third of the way up and narrowing to the top, with no dark
inside so the trunk shows through; numbers by eye (`BIRCH_*`, `BARK_*`). The generator's bog trees were 3
to 5 m under a crown 3 to 4.4 m wide; they are now downy birches at the bog's edge as in the sketch, 6 to 9 m
under a crown 2.6 to 3.6 m wide (they grow 5 to 10 m there), which made the big pick's one bog tree smaller
in the drawing. The sketch's leaves sample to 928449, which comes out brown under the shade tones, so the
right birch of `birches-alone-on-a-grey-floor` shows a3aa5c, by eye. Pascal approved them ("looks good",
2026-12-12); the bog's trees stay in the plain tree green, the lighter one not chosen. Then the carr: its trees are `Growth::Alder`, as the sketch's
"Elzenbroekbos" has them: a straight trunk standing on six roots spread over the wet ground, forking at
under a third of its height into three limbs going up and out, and five clumps round each limb, more on its
own side of the tree, so that together they make one upright oval crown with the limbs showing below it;
numbers by eye (`ALDER_*`). The generator's carr trees (8 to 12 m, crowns 4 to 7 m wide) already fit black
alder, so they did not change. Pascal approved them (2026-12-12). Every kind of tree now has its own shape.

Then, by Pascal's word, one round on the trunks of all of them together (2026-12-12). Beside the sketches'
trunk ours were two straight pieces with a kink where they met, too dark (4a3b2a, darker than the sketches'
shaded side) and split hard into two tones. Now a trunk is one curve through its knee drawn in five short
pieces (`trunk_piece`, `TRUNK_PIECES`), shorter near the foot, flaring out to it (`TRUNK_FLARE`); a piece's
corners lie on the curve's own sideways at its ends, so neighbours share them, and its across-coordinate is
carried times its width and divided back (`PartFragment::wide`), so lines run straight across a piece and
not bent where its two triangles meet; its light turns along the piece (the normal is no longer flat). The
wood has three tones, lit, its own colour and shade (`WOOD_LIT`, `WOOD_LIT_FROM`, `WOOD_SHADE`), and three
long dark bark lines that follow it and fade where thinner than a pixel (`BARK_*`); a birch keeps its white
bark and marks. The trunk colour is the sketches' middle tone, 7b6244 (`svg::palette::TRUNK`, so also the
tilted drawing's and the 3D model's trunks). All numbers by eye. Approved by Pascal 2026-12-12. Not done: the kinds' own bark colours (the sketch's alders are greyer,
real pines orange-red high up), and branches dividing under the crown as the sketch's crown tree's do.

The trees of Pascal's reference sheets (2026-12-12, his word: "make them use the examples I gave ... the shapes
are what is needed"): the sheets are in `docs/sketches/` (`tree-species-sheet.png`, a generated sheet, and
`tree-silhouettes-summer.png`, a Tringa card learned from, not copied). One general tree draws all 25 from a
row each (`crates/map-app/src/tree_species.rs`, written in front of the shader as `SPECIES`; `species_part` in
`trees.wgsl`): a trunk that forks into limbs or goes to the top as a leader, clumps of rosettes on the crown's
outline (where it is widest, how full its bottom and round its top), clump size, how ragged, how dark inside,
hanging branches, tiers round a straight leader for the conifers, leaf tint and bark (furrowed, smooth or
marked, a tint or its own colour). The species are in the tiles crate (`atrium_tiles::Species`), and a wood's
plain and core trees are now a mix of the trees of a Dutch wood, oak 35 %, beech 25 %, ash, sycamore maple,
hornbeam and small-leaved lime 10 % each (`Species::of_a_wood`, by place, so the same on every load); a tree's
species is in its piece's fingerprint. Four galleries on a grey floor at their real grown sizes, beside the
sheets (`trees-of-a-wood-`, `lane-and-park-trees-`, `open-trees-`, `poplars-willow-and-conifers-alone-on-a-grey-floor`).
Leaves may have their own colour, not a tint of the drawing's green
(a tint of green only darkens to brown): the copper beech's is a dark purple-red, 6e3238 by eye from the real
tree (the generated sheet paints it brown), lit in its own hue (`OWN_LEAF_LIT`), not towards the warm
yellow-green, which turned it tan. The wood scene costs 14 ms a frame in the bench as before, and the same with every species cut to 6 clumps, so the
clumps are not what it costs. All rows by eye. Approved by Pascal 2026-12-12. Not done:
lanes, parks and single trees do not yet choose a species (only the wood does); the white willow and the poplars are still close to a broadleaf (shown to Pascal: the
general tree has one way to lay leaves, round clumps of rosettes over an outline; the willow needs masses with
gaps, the poplars finer leaves; not chosen yet).

Two more trees from pictures Pascal gave on 2026-12-13, at the end of `Species::ALL` so the others keep their
numbers. A weeping willow (`docs/sketches/weeping-willow.md`): the general tree with its leaves hanging in
strands (`hangs`), the row willows' strands moved into `strand_part` for both (the row willows' pictures are
unchanged); its clumps' dark insides narrower and lower, so they are the dark between the strands and not balls.
A Lombardy poplar, the Italiaanse populier of roads and dikes, from a pencil drawing and two stock pictures he
showed in the conversation (not kept: one is watermarked): a narrow column from low on a straight grey trunk;
its top is blunter than the drawings', set by the size of its top clump. Scenarios
`weeping-willow-alone-on-a-grey-floor`, `lombardy-poplars-in-a-row-on-a-grey-floor`, approved by Pascal
2026-12-13. Every kind of tree, the 6 shapes of their own and the 27 species, stands in one line at its real
grown size in `every-tree-in-a-line-on-a-grey-floor`, to compare them (approved 2026-12-13). Not placed on the map yet: nothing chooses either (a row along a road or a dike would be the Lombardy
poplar's place, a weeping willow's by a pond or a farm).

The tuft, better (2026-12-13), from an anime grass scene Pascal pointed to in `~/Downloads/grass` (read
headless, its ideas taken and its textures not: no licence stated). A tuft is lit as the soft round mound it
grows in faces, mounds the slope of a smooth noise about 2 m across, in three hard tones as a crown's leaves
(warm lit, its own, a cool shade), thresholds measured to give a third of a field each under the drawing's
high light; and bands of taller and shorter grass, a slow noise cut into four flat levels, set its height and
tone. Tried and taken back: the foot in the shade tone (every tuft a dark dash). The eight pictures with grass
approved by Pascal 2026-12-13. Then: the mounds lean with the ground's slope, the grass is drier in patches
about 3 m across, a third of the way to straw, and the mounds became a smooth noise: one dome in each cell of a
lattice drew seams Pascal saw as hexagons. Pascal: "gras oke for now". The strips' curve is left as it is:
they bend by their lean.

The reed (2026-12-13): a marsh is a row of its own form, stiff stems that go with the wind, the year's green
shoots 1.5 m and one in eight last year's taller buff stems with an old plume nodding over, each plume its own
shade, lit, darker at its foot (`reed-marsh-by-a-pond-tiles`), approved by Pascal 2026-12-13 with the swatch
sheet.

Reed along the water (2026-12-13): the generator's clumps of reeds (both sides of every water line, round
every pond, along a shore of reeds) are now said per piece (`Pieces::reeds`), and every sample within 1.2 m of
one grows the marsh's reed, so ditches, canals and ponds have reed in clumps with gaps, as the pond sketch has.
It costs nothing measured. The 15 pictures with water beside land approved by Pascal 2026-12-13.

The bench's window has the map window's camera controls (2026-12-13): it had its own and could not move
along the ground, and a trackpad's two fingers zoomed there (Pascal). Now one implementation for both,
`camera_input.rs`, tested; not yet tried by hand.

Soft rush in the damp ground (2026-12-13): tussocks up to 1.1 m wide in a lattice 3.5 m across, 45 % of
its places, stems a deeper green than the grass, about 0.8 m, fanning out from the middle, a rush tuft 2.5 times a grass one's
width so a tussock reads as one mass (`damp-ground-with-rushes-tiles`). Costs nothing measured. Approved by
Pascal 2026-12-13. Not done: the banks' tall grass; then heather, cotton grass, marram, the crops and the bulbs.

Tulips on the bulb fields (2026-12-17, approved by Pascal, committed): clumps of tulips 54 cm tall with broad
leaves, in beds of pink, yellow, purple and red that bend a little, dark leaf green under them, a path of bare brown soil
a metre wide between two beds and the bed's shadow on it (`tulips-in-a-bulb-field-close-tiles`,
`tulip-fields-wide-tiles`; the record is in `crates/map-app/README.md`). The tiles say where the beds lie and their
colours (`TileKind::beds`), and the bulbs' pattern in the drawing is four deeper stripes for three pale ones, with
Pascal's word ("deeper color"): the pinned drawing of `svg/water_tests.rs` is the new one. The two scenarios' pictures and the swatches
sheet, whose bulb tile changed, are approved. After it, approved and committed: the field's edge is a clean line with a
narrow verge of grass (`tulip-field-edge-by-pasture-tiles`), where the beds' colours smeared out
in a zigzag; and the paths are bare brown soil with a grain, not grass (Pascal's photographs of Dutch fields; "perfect"), which
changed the three approved pictures. Since 2026-12-18 a bed shades itself as a block of leaves does and a tulip's
cup is drawn as seen from the eye, so it is round from above (map-app README, "A bed shades itself").

Bulb fields as farmed fields (2026-12-18, approved by Pascal, committed): on a start map a parcel is the whole strip
between two ditches and bulbs are laid by the parcel (`START_VERSION` 5: share codes made before are refused); the
tiles find each field of bulbs and say where its bank, its headland and its whole beds are and which way the beds lie,
along the ditch, dike or path the field lies along most (`layout/beds.rs`, `Grounds::beds`); the map app draws grass on
the bank, bare soil on the headland and straight beds with tulips, and no tulip stands in the reed, on a dike's slope or
in part of a bed (`tulips-by-a-ditch-and-a-dike-tiles`). The beds no longer bend. The records are in the two READMEs.
The "strange edge"
Pascal saw by a bulb field (2026-12-18) was the bank: a meadow's lighter ground and taller grass, against the pasture
beside it in a line; the bank is now pasture, and the soil reaches under its last metre (approved by Pascal, committed).

A lane's willows are grown weeping willows (2026-12-18, approved by Pascal, committed; Pascal: "way to small", "10–25+ m
is more normal", "current tree model is more the distance version", "space them out bit more so there not in to each
other"): 12 m tall and 10 m across where they were 4 m pollards, 14 m apart along each side with the sides 8 m apart, and
drawn as the weeping willow of his sketch (`Species::WeepingWillow`), not the plain willow of five clumps.

Loose ends of the bulb round (2026-12-18, Pascal: "Loose ends first"; approved by Pascal, committed): the drawing draws
each bulb field as the tiles lay it, its own beds along its own way on a headland of soil, the rest of the region a
pasture's grass (`BulbFields::drawn`; the pattern of stripes one way over every field is gone); a dike is grass from the
foot of one slope to the other, and the wheat, its margin and its wheel tracks stop at its foot (`Grounds::on_a_dike`,
new scenario `wheat-by-a-dike-tiles`); the plain willow is gone (`Growth::Willow`, its shader part and the scenario
`willows-alone-on-a-grey-floor`), the kinds after it one number down. Changed pictures: the swatches, the three tulip
scenarios and `ao-trees-on-a-dike-tiles`. The drawing's woods show black in the drawing layer on the start map's east
side, seen in passing and not looked into.

Heather on the heath (2026-12-15, approved, committed). Pascal chose the heath next and gave
`docs/sketches/open-heide-tile.png`, photographs, and pictures of single plants.
- **First round:** round cushions of wide tufts. Pascal: "not it": shape, colour and approach.
- **Now:** bushes of plumes, shoots fanning out from one foot, each a leafy stem and a mauve spike with a
  green tip. They grow in drifts, and some bushes are mostly green. Pascal: "keep fuller" (map-app README,
  "A heath grows ling as bushes of plumes"; scenarios `heather-on-a-heath-close-tiles` and
  `heather-bushes-very-close-tiles`). The approved `pines-on-a-heath-close-tiles` now has heather in it.
  All three approved by Pascal 2026-12-15.
- **The drifts are the generator's** (2026-12-15, Pascal: "place the drifts like the reeds"): the layout lays
  them, the drawing paints them as soft mauve patches in place of the heath's dot grid, and the bushes grow
  only in them (tiles README, "A heath's heather is laid by the generator"). A drift is up to three
  lobes, so its outline is irregular (Pascal: "keep the lobes"). The drawing writes all drifts as two shapes in relative
  data: the start map's drawing is 16 % longer for its heaths (tiles README). On the way: the tiles tests
  panicked in a debug build on overflows that were on the last commit too (`height/drainage.rs`, an eager
  `then_some` working out the index of a neighbour off the grid; `height/hills.rs`, the box of a map with no
  hills); fixed, all 826 pass. Open: they cover less than the photographs,
  (the three heath pictures and the swatch sheet approved again with the lobed drifts, Pascal 2026-12-15).
- **Open, density:** a bush has only as many shoots as grass; more shoots a square metre for heather, with
  its cost measured (marram's tussocks now draw in the tufts round them, `TUFT_GATHER`: the same could serve).

Marram on the dunes (2026-12-15, approved, committed; the foredune round committed too). Pascal chose it next ("marram on the sand").
- **Now:** dense tussocks of fine arching blades, some dead, a pale seed spike now and then, in drifts the
  generator lays on sand at least 2 m over high water; bare sand between, none on the beach (map-app README,
  "Dunes grow marram in tussocks"; tiles README, "Heather and marram are one list of drifts"; scenario
  `marram-on-a-dune-close-tiles`, approved). Rounds: first wide sparse blades; Pascal: "bit finer", "pluimen
  on top sometimes", then "bit greener", "fuller tussocks", "bit more dense".
- **Cost:** 9 % more drawing on the start map; the drifts are laid on all cores, marram 28 ms and heather
  3 ms of the 70 by 70 layout (they were 274 and 16 on one core).
- The swatch sheet, `river-mouth-headland-tiles-8ms` and the two sea-bay pictures approved again with the
  marram on their sand (the sea-bay ones also with the offshore lighthouse), Pascal 2026-12-15.
- **Thickest on the foredune** (2026-12-15, Pascal: "this first", then "good, keep going"): every marram drift
  out to 70 m from the sea, then fewer, one in eight from 160 m; grey dune grass, a third drift (`Plant::DuneGrass`),
  from the crest inland, short grey-green grass with bare patches (tiles README, "Marram is thickest on the
  foredune"). New scenario `dunes-from-the-sea-inland-wide-tiles`; both dune pictures approved by Pascal.
  The swatch sheet, whose sand has no sea and so has few marram drifts and much dune grass, approved again.
- **Wheat on the crop** (2026-12-15, approved, committed; Pascal chose crop fields next): ripe wheat, a
  veldzoom of wild flowers along each field's edge and plain grass on the bank (Pascal: "not to the water's edge",
  "bigger margin" by water, "not directly on the reeds", "last image is good"); tramlines found per field by the
  generator, round the headland and in U-turns across it (Pascal's drawing; "as natural as possible"; tiles README,
  "A crop's fields and their tramlines"); the wheel tracks bare soil in the footpath's colour (Pascal: "looks good"); tramlines only in a field a farm
  track reaches, entering from it (Pascal: "good, keep going"). One field in three is harvested: stubble, the same
  tramlines, round bales of Pascal's model lying across the windrows, about 20 a hectare, each on a patch of
  shade (Pascal: "looks good, I checked it"; approved, committed). Open: the margin's plants still stand on the way in. New scenarios `wheat-by-a-ditch-close-tiles` and `wheat-fields-wide-tiles`;
  the swatch sheet and `dof-close-and-tilted-tiles` approved again with plain wheat in their crop (no track). Not done: potatoes, beets, stubble.
- **The bog** (2026-12-15, Pascal: "lets do bog next", "moss is good enough for now"; approved, committed:
  "Approve them", "Commit it"): sphagnum as ground paint lit as relief, with real 3D cushions (1 to 3 m across,
  most low, few to 45 cm, gently lobed), moor grass tussocks and cotton grass in groups, thin scattered reed round
  the pools, pools lobed by the generator and frayed by the shader, peat water; the camera may come to 160 px/m
  (map-app README, "A raised bog"; tiles README, "A bog's pools are lobed"). Groote Peel is the model. Open:
  shadows for everything by default (Pascal: "things should have shadow default"; sun shadows or a disc each, not
  chosen; a tree's disc is lost in the moss); small long thin pools scattered ("more wetland as well", not asked to
  build); the cotton heads are diamonds.
- **Bog palette follow-up** (2026-12-15). The Hoogveen sketch guided lighter olive hollows, softer creases
  and warm moss tops in `water.look`. Moss brightness went from 1.30 to 1.43. Compared the two palettes
  through the map app's headless controls on `art/map/tiles/sketches/hoogveen.map`, close up and from above.
- **Hoogveen look in the start map** (2026-12-16). Rust and olive now vary over broad patches, with quieter
  moss relief and warm brown peat water. Bog pool edges have a softer transition into the damp moss.
  Checked in `birches-on-a-bog-close-tiles` and on the 70×70 seed 1 map next to the surrounding heath.
- **Continuous moss mat** (2026-12-16). Lower and softer dome meshes still read as stones in Pascal's low-angle
  screenshots. Shallow folds now belong to the bog's ground mesh, which also supplies plant and shadow heights.
  The separate dome draw and height lookup are gone. Fine moss tips fade with distance.
- **Close-up moss tufts** (2026-12-16). Short, broad sphagnum tufts group in the same green patches the ground shader
  paints between the larger plants. They reuse the existing bog plant draw and fade in between 25 and 60 pixels per metre.
- **Bog relief** (2026-12-16, Pascal: "very flat"). The continuous moss mesh now rises by up to 55 cm on moss
  samples. The shader lights those slopes using the ground triangles, with fine moss relief over them.
- **Bog fixes, a wood's floor, an orchard's grass** (2026-12-16, committed with the other session's moss mat). The bog's relief fades out over the
  last 4 m before its edge, a pool or a path (Pascal: "blocky edge"; `MossAround` in `land.rs`); its folds are lit from
  their own formula, not the mesh's facets, and the fine lobes are bells ("bit smoother bumps"; the arcs gone); the
  drawing's red sphagnum dots no longer show at the moss's soft edge. A wood's floor has the bog's moss texture in its own
  colours, `floor_*` in `water.look`, copies of the bog's for now ("what you made is good for forest floor", "duplicate
  them for now"); an orchard grows a pasture's low grass ("orchard mostly have just low grass as base"). Open: a carr's
  floor, "not sure what to do yet, might be closer to the bog" (it is wet alder wood on peat, sedges and ferns); the bog's
  moss still does not read as moss ("velvet texture", "more patchy grass like" tried as tufts, not kept). Fixed on the
  way: far tufts at low quality drew a heath with a meadow's flowers, the bog in rectangles, and flickered while
  moving (Pascal: "rendering glitches", "far away objects are like noise"): a copy of the row table read wrong on
  Metal once it had eleven rows; a test now refuses such a copy in any shader. Then walking: on raised ground the plants
  near the feet were out of the camera's sight (the highest ground was taken over the eyes), and now and then a frame
  drew no plants or trees at all (a corner the far clip wrote twice turned an edge backwards, `sight::clip_convex`);
  tests walk every turn and tilt (Pascal: "first person if you move around it's still buggy", "the issue is
  flickering", "it's good").
- **The stats panel** (2026-12-16, Pascal: "i feel we should try to optimize the game more", then "i would like to
  see a more detailed debug stat"). `I` in the window, the `stats` tool from the command line and MCP: frames, the
  processor's time (list, record), the GPU's frame and pass times read live without waiting, what is drawn and held;
  shift-`I` measures each part's cost (the profile now also leaves out the ground and the landmarks). A walk in a
  pasture at 2560x1720 read 14.3 ms: plants 6.4, trees 2.4, the ground 1.0, the rest 4.0.
- **Far ground coarse, trees judged each where it stands** (2026-12-16, Pascal: "lets do that" for the first person
  list, then on the 70 by 70 map "22 ms", "from above far away we should use textures", "far ground first"). A far
  chunk's mesh has a cell every 2, 4 or 8 m with its sides at full detail (from above: the ground 13.2 to 6.0 ms, 52
  to 81 fps); each tree's form by its own size and out of view left out. Eleven bench pictures changed, approved by
  Pascal ("approve them"). Far grass at low quality is at least 3 pixels a tuft (walking: plants 9.3 to about 5 ms, 3.9 M tufts to 1.5 M);
  the low-quality bench meadow changed, approved by Pascal ("approve it"). Then (Pascal: "just go through all the optimization tricks
  there are and apply them to everything we have"): a far crown is one quad with its ball worked out in its
  pixels; the landmarks, walls and surroundings are made once per chunk change, not per frame; the grass blocks'
  sight checks have no clipping; trees are judged with the camera's trig once a frame. 70 by 70 map, 2880x1800,
  frame: from above 13.1 to 9.9 ms, the walk 13.8 to 12.4; the window 120 fps from above and walking. Six bench
  pictures changed at crown edges (approved). Open, by what each costs now: the carried foam's
  trace (1.5 ms from above, 2.3 on the sea, changes the plume's look); the passes over the frame (1 to 1.6 ms,
  could run at half size); the walk's grass (4.6 ms); culling behind hills (behind crowns is done, below); far woods as one
  shape. The bog's moss looked at 16 lobe cells a layer that never reach the pixel: 3 by 3, the same picture,
  the bog's ground tilted 9.0 to 5.6 ms (pasture 1.7); one hash a lobe cell, 5.1 (the lobes lie elsewhere; approved). The world drawn and judged at fewer pixels (`R`, starts at
  0.75 on retina): Pascal's walk 19.3 to 13.6 ms. A middle leaf form does not help (the cost is hidden trees);
  open: a far crown with lumps so the near step can rise to 60 px (trees 4.8 to 1.9 ms at every pixel).
  What is not seen is not drawn: trees before the ground (the wood's floor behind crowns 3.5 to 1.3 ms) and
  trees hidden behind nearer crowns left out or drawn as a trunk (`hidden.rs`; over the wood 4,815 near trees
  to 2,640, the picture the same). The stats panel's pass times are what each adds. The moss, crown and
  alders-in-a-carr pictures approved by Pascal 2026-12-16. The hidden test only of trees drawn near
  (2026-12-17: the walk's list 2.65 to 2.16 ms, the same trees hidden). `U` turns vsync off: the window then draws continuously and shows its real fps.
- **A painted tile waits for the whole map's layout** (Pascal 2026-12-17: "i would love if we could make tile
  creation also faster", "if i start it 20x20 then make a change its faster then 70x70"). First round, the same
  pieces to the bit (`made` unchanged): a tile on 70x70 2.9 s to 1.6 to 1.9 s, on 20x20 0.38 s, the first load
  of 70x70 2.8 to 1.9 s for the generator (tiles README, "What an edit waited for"). A drawn way is fast because
  it keeps the ground (`Layout::timed_after`); a painted tile still lays out and cuts the whole map. The plan, from
  six agents through the creation and one online (`docs/map-creation-speed-plan.md`, nothing of it built): A the
  app built each chunk's land on one thread (DONE 2026-12-17: 270 chunks 2434 to 386 ms, a 32-chunk edit 360 to
  57 ms; the first load in the window 4.5 to 2.45 s), B the
  currents and the lake solves kept when their input is equal (DONE 2026-12-17: a usual tile on screen 1.65 to
  1.12 s after the edit, the lakes 325 to 52 ms and the currents 280 to 25 ms; a tile by the beach solves the
  currents again, 1.45 s), C the serial and wasteful steps (DONE 2026-12-17, six agents, a step each: chains
  148 to 20 ms, pools 126 to 11, notes 106 to 27, sheet 38 to 10, the relief after an edit to 37, both solvers
  2 to 3 times faster; a usual tile on screen 0.67 s after the edit, by the beach 0.84 s, the first load in the
  window 2.4 to 1.5 s), D pieces taken
  after any edit (DONE 2026-12-17: a piece takes its text when the drawing gives it the same and its water's
  samples when all they are read from is the same, 266 to 268 of 270 after a usual tile; a usual tile on screen
  0.67 to 0.44 to 0.49 s, by the beach 0.84 to 0.66 s, the first path after a tile 0.42 to 0.22 s; the 178-edit
  test now holds every piece against a whole cut; a bug found and fixed on the way, a way by a field of crop left
  far pieces their old tramlines), after D the exact leftovers (DONE 2026-12-17: a drawn way lays no drifts
  again, its layout 54 to 13 ms and a path on screen 0.15 to 0.10 s, the first path after a tile 0.22 to 0.135 s;
  the shading taken by runs of rows, 55 to 34 ms after a tile, which stays 0.44 to 0.46 s), E what changes the
  output and needs Pascal's OK (PLANNED 2026-12-17 with measurements, nothing built: of its four ideas only the
  better preconditioner is still worth anything, and only to the first load and to edits of water; a usual tile
  waits for the whole-map steps, which is exact work, "F" in the plan; F begun 2026-12-17: the drifts after a
  tile taken cell by cell, 43 to 3 ms, a usual tile 0.41 to 0.44 s, and the rule for a new step in the tiles
  README, "A step is kept by what it reads"; next the prints' reach by what changed: of the cells sampled again 2 of 72 truly differ. A sand tile painted
  in the sea measured: 0.65 to 0.89 s; the sea's current is solved again and the offshore lighthouse jumps 1.2 km,
  both in the plan, both Pascal's to decide. A press while the last edit is still being made waits for it, 0.85 s
  where one alone is 0.4 s; DONE 2026-12-17: the flat hexagon shown at once is cleared of the old kind's trees,
  so a tile painted over a wood is seen at once too; the layout of the next edit is made while the pieces of the
  last are cut and drawn, a second quick press 0.85 to 0.65 s and in a drag a result about every 0.17 s where it
  was every 0.41 s, the same pieces to the bit; the tile under the pointer lights up while a kind is
  chosen: a line, a veil and rays of light round it, seen through a wood too).
  Left of a usual tile's 0.44 s without E: the lakes and the bed (54 ms), the
  relief (42), the drifts after a tile (40), the shading (34), the notes (31).
- **Later, small bushes and trees on the open heath** (Pascal 2026-12-15: "add it to the todo list for
  later"): `docs/sketches/open-heide-tile.png` has three small dark-green junipers (jeneverbes) out on the
  heath, and the aerial photograph has young birches and pines scattered across it. Now a heath grows only
  pines, and only within 10 m of its edge (`kinds/heath.rs`, `TreeRules.fringe`), and there is no juniper
  in `species.rs`. To do: a juniper, a column or cone 1 to 3 m, dark green, sparse through the inner heath
  (about one per 400 m², by eye from the tile); and now and then a young birch or pine away from the edge.

What a frame costs (2026-12-13, Pascal: "fps is going down a lot"): `--bench-profile` and the MCP `bench`
tool's `profile` draw a scenario many times, whole and without each part, at any size. It found the trees
seen near were nearly the whole frame (16 of 17 ms in a wood): the species' table was a `var<private>`, copied
by every vertex. Now a `const`: the trees cost a tenth (16.4 to 1.6 ms, 26 to 0.6), pictures the same to the
pixel, and a test refuses a private table in any shader. Then a tuft drawn as a strip of 9
points instead of 21 (plants 12 to 7.5 ms), and the occlusion texture keeping each texel's depth so its blur
reads 49 texels a pixel instead of 245 (passes 8.9 to 3.1 ms); the profiles list each pass's GPU time
(`pass_timer.rs`). On the whole start map at 2880x1800 (`--picture --timings` profiles it too): the opening
view 8 ms, close tilted views 12 to 14 ms where they were 58 to 95. Every approved picture the same to the
pixel. The window's title now says its frame rate (`frame_rate.rs`, also
`frames` in the `world` tool): 120 fps on the opening view (the display's rate), 84 to 100 in close views,
the worst frame 17 to 26 ms just after a move. Then a far tuft is one triangle (the idea from Bittner's grass
series, part 4): under 24 pixels tall (`Steps::plant`, `world` `sizes.plant`), drawn as one non-instanced list,
since as instances of three points they were slower than the strips. The plants cost half (close views 8 to 10
ms a frame); the whole map's pictures the same to the eye. Then the trees' far form: fewer, larger leaves under 128 pixels across
(`Steps::leaves`), 2.5 to 2.2 ms in a wood, since half of the trees' cost is pixels the overlapping
rosettes paint. Both far forms are now a setting, `by_size::Quality` (Pascal, 2026-12-13: low, medium and high,
low as the app starts): `Q`, `--quality`, `world {"quality"}`; the bench draws at high, so its approved pictures are
unchanged, and one new scenario at low, approved by Pascal. Then the occlusion's blur at half resolution,
across and then down, instead of 49 texels for every pixel: the passes over the frame 3.3 to 3.7 ms down to 1.5
to 1.8, the frames 7 to 8.4 ms in the close views, the pictures the same to the eye. The frame just after a move,
measured again on 2026-12-13 with smooth pans and walks driven over the control channel (`--timings` now prints the
frame rate, each frame over 12 ms and each event that holds the window's thread over 4 ms): pans at 250 m run at the
display's 120 fps with the worst frame 9 to 12 ms, so the stutter after a move is gone with the faster plants, trees
and occlusion. Walking misses about one frame in ten at 120 Hz (16.7 ms where it should be 8.3), whose list and
recording take 1 to 3 ms: the rest is the GPU, at the edge of the 120 Hz budget. Tried and undone: the upload of
a chunk's 4096-pixel picture (12 ms on the window's thread) moved to a thread of its own; the frames after it were
16 to 17 ms before and after, so it was not the cause. Not done: the walk's GPU frame under 8 ms.

The map's controls (Pascal 2026-12-13, from Google Maps' corner): a **Layers** button in the bottom left of the map
opens a panel of the look, the drawing and every debug view (`layers.rs`, `layers_svg.rs`; `world {"layer"}`,
`--layer`). The zoom's buttons are a stack with one over them that shows the whole map again (`Step::Whole`, the
`0` key, `view {"zoom": "whole"}`). The walk view, asked: round 1 done, a camera that is a person standing on
the map with the eyes 1.9 m up, looking level and seeing 3 km (`view {"walk": true}`, `--walk`). Round 2 done: walking in the
window (the person button places them with a circle on the ground like a map app's pin, `pin.rs`, or `E` drops them
under the pointer; the arrows walk at 6 m/s, Pascal's pace, and turn; a drag looks round; a 60 degree lens and eyes at
1.9 m, Pascal's; `walk.rs`). Round 3 done: a drawn sky over the horizon while walking (`sky.rs`), which follows the hour
(day, low sun, dusk, night, by the sun's elevation; the light's tint taken off it), and the far land fading into its
haze by Koschmieder's law. Round 4: past the map's edge the land and the sea go on, since 2026-12-26 to the horizon
(`surroundings/`; README, "Land past the map's edge, and the haze of a walk"); the spare hexagons are not
drawn while walking. To be judged by Pascal. And the walking path is bare earth (Pascal: the grass covered it): the
pieces carry the paths' lines (`Pieces::paths`), and nothing grows within half its drawn width and its edge
(`plants::on_the_path`), so the drawing's dry-earth colour shows. Drawing your own paths, as in a city builder (the
plan is `docs/drawn-paths-plan.md`, with questions for Pascal): steps 1 to 5 are built, a way is part of the map, a
command first (`way`, `erase_way`, `--way`, `--no-generated-path`; the generated path can be erased) and now drawn in
the window (palette rows `footpath`, `track`, `erase path`; `choose` and `drag` drive it over MCP); a drag is smoothed over a
bell curve 3 m wide, and so is the generated path (Pascal pointed at its kinks), held at its bridges and gates and along
dikes (`atrium_tiles::smoothed_line`). A track is drawn as its two ruts, 0.5 m wide
and 1.6 m apart, with the field's ground between them, in the drawing and in the preview (`WayKind::ruts`); the 3D
model's ribbon is still one 3 m band. Two drawn ways of a kind that meet end to end become one, smoothed through the
joint. Step 6 is measured: a drawn way was on screen 184 to 202 ms after
release (a tile's paint 321 to 431 ms); the layout of a map that differs only in its ways is now made from the last
one's ground (88 ms to 10), then only the pieces a way reaches are written, with the shading and the notes of the heights taken again; a way is
on screen in 55 to 71 ms (the layout 10, the pieces 20, a chunk redrawn 17). The drawn paths plan is done. The share code holds the
paths since format 3 (whether the generated one is erased, and every way exactly, about a character a metre of way);
codes of format 2 are refused as older.

## Coves: the pocket beach (2026-12-19, built)

For the Cornish and chalk coves (`docs/sketches/cornwall-cove-wide.png`, `chalk-cove-wide.png`): a short shore of sand held
between two shoulders of higher ground is a pocket beach, a rule of the generator (`crates/tiles/src/layout/height/pocket.rs`;
tiles README, "A short shore of sand held between two shoulders of higher ground is a pocket beach"). Found from the shore
alone, no kind named: a run of the sea's shores of sand, held at both ends by land at least as high as the berm, up to 400 m
wholly a pocket and from 800 m not at all. It has the beach of 1 in 10 up to a berm 1.5 m over high water and no foredune, and
no bar, muis, groynes, posts or current; where sand fronts a coast and a cove the profile goes over from one to the other
with no step. Tests: `layout::height::pocket::tests` (the decision and the profile, no map), `layout::tests::pocket` (the
cove's sand no higher than its berm unless the land beside it is, no bar off it, no step where sand fronts both, which start
maps have one). Bench: `pocket-beach-tiles`, `pocket-beach-at-low-tide-tiles`.

For Pascal to decide: the 44 by 36 start map of seed 11 has a pocket beach of 72 m between raised heath (sand up to 1.5 m
lower, the bar gone off it) and the 70 by 70 of seed 1 one of 17 m (a dune of up to 7.8 m behind it now a berm at 1.5 m); no
other start map the tests lay out and no approved bench picture changed. Nothing was approved: the two new scenarios wait for
`--bench-approve`, and `every_scenario_is_drawn_as_its_approved_picture` fails on them until then.

Next, not built: the cove's plan as an arc rather than the U the shore's smoothing gives (measured: 131 m of shore on a
103 m chord, 30 m deep); a rip against a shoulder in a large sea; a steeper bed for a rocky coast's sea; a sand colour per
beach (the run is already found) or per map.

## The path walks the ground (2026-12-19, for the high ground that is coming)

Before the chalk cliffs and the Cornish coves (`docs/sketches/`), the generated path learned the ground: it is found after
the heights, takes no stretch steeper than 0.45 measured every 2 m (Minetti et al. 2002, the steepest walking was measured
on), and costs each half step by its grade the time Tobler gives past 1 in 10 (IMBA's ten percent guideline), so the
dunes' hills and gentle slopes cost what their ground does and a steep flank a lot; along a dike it walks the dike's
crest; its ends are those the map's kinds give it wherever it can still join them; the line it lays is measured too and
the doors nearest its too steep stretches closed. The first cost (Tobler from the flat up, every 2 m) sent the 70x70 start
map of seed 1 across 900 m of polder over eight bridges: the dunes rose and fell 80 to 100 m a kilometre and the dike,
walked off its crest, 110 m. Proved on made-up heights for what is coming (a 100 m cliff with a dry valley, a valley and a
ridge that bend back) and on every start map of the fixtures. What walking each hex costs is kept across an edit by its
warped points and `Changed`. Measured (minimum of 5, the machine under load): the path step 1.2 to 7.9 ms on 30x26 (7.4
after a painted tile), 11.7 to 37 ms on 70x70 laid out whole, 25 ms after a painted tile; a drawn way costs nothing more.
A drawn way is never moved; the summary counts those steeper than a person walks. Tiles README, "The generated path walks
the ground".

**For Pascal to decide, nothing approved:** against `7743c1d8` the path moved on all 38 start maps compared, 10 by less
than a hex; 39 stretches (7.0 km) are more than 30 m off their old line, 28 of them (6.0 km) where the old line was
steeper than 0.45, the rest round a dune hill climbed at 0.36 to 0.45; the farthest 205 m (70x70 seed 1, by the river's
mouth). 9 bench pictures and two fingerprint tests of the tiles
(`the_top_view_of_the_three_demo_maps_is_what_the_shaded_drawing_was_byte_for_byte`,
`the_drawing_of_a_piece_is_the_text_it_was_before_the_water_was_given`) fail until they are approved or the rule changed.
Not built: switchbacks, a path cut level into a slope and steps (the app drapes the path over the ground), a cost for
walking across a side slope.

## Wind over the land (2026-12-24, built, approved)

The crops, grass, small plants and trees move in the map's wind: one gust field (`wind.wgsl`: fronts carried by the
distance the air has gone), waves over wheat with a paler side that shows from far, crowns swaying with their limbs
after each other, and the sun's shadows with the crowns (map-app README, "The wind over the land").
Not done: the shade drawn
under a tree stands still. Cost at 2560x1720 (release, best of five) against `look-all` without the wind: at most
+0.3 ms a frame (wheat close by); the other views are within the measuring noise.
