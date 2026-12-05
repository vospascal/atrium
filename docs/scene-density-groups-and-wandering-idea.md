# Scene density, group limits and wandering sounds

Written 2026-12-05, after reading spatial_audio_server. Ideas kept for later. Nothing is built.

## Source

- **spatial_audio_server** (github.com/museumsvictoria/spatial_audio_server): Rust using the
  nannou framework. MindBuffer built it for Museums Victoria's "Beyond Perception: Seeing the
  Unseen" exhibition (Scienceworks, Melbourne, 2018). Last commit 2020-03-05 (nannou 0.13),
  no longer maintained.
- **Licence: MPL-2.0.** We may read the code and reuse the ideas. A file copied from it stays
  under MPL, so we write our own instead.
- What it does: an n-channel server on one machine. It plays WAV and live-input sources over
  many speakers with DBAP and makes the soundscape up as it goes, within limits set per
  installation (an area of the exhibition), per group of sources and per source. It also has a
  floorplan GUI, projects as JSON, OSC control in, and per-speaker levels and FFT sent out by
  OSC.
- Files worth reading again: `src/lib/soundscape/mod.rs` (target count, available groups and
  sources, the suitability ordering), `src/lib/soundscape/movement/agent.rs` and `ngon.rs`,
  `src/lib/audio/dbap.rs`, `src/lib/audio/output.rs` (channel layout, gain ramps).

## 1. A slow drift in how busy the scene is

**What it does.** Each installation has `simultaneous_sounds: [min, max]`. The target number of
sounds playing right now is

```
phase  = random_offset(seed, installation) + playback_seconds / 3600
amount = clamp(noise_walk(phase) * 1.5, -1, 1) * 0.5 + 0.5      // 0..1
target = min + amount * (max - min)
```

`noise_walk` is a smooth 1D random curve. The ×1.5 makes it sometimes hold at the minimum or the
maximum instead of always sitting in the middle. Each tick it starts new sounds until the target
is reached. Sounds that end are not replaced while the count is above the target.

**Why it is good.** The target is a pure function of time and seed: the same seed gives the same
evening, and a test can ask "how many sounds at 21:30?" without playing anything (the
"keep the decision pure" rule in AGENTS.md).

**What Atrium has.** Timing is per entity (`When { gap, chance, bout }` in
`crates/world/src/api.rs`), and `Follow` ties a setting to a place condition (rain, daylight).
Nothing works at the level of the whole scene: there is no "between 2 and 6 birds now, busier
towards dusk".

**How it could fit.** A scene-level (or group-level) `density: [min, max]` with a drift period,
working as a gate on top of each entity's own gaps: an entity whose gap has ended starts only if
the scene is below its target. Or, gentler, the drift scales `activity` (which `Follow` can
already move), so no sound is ever cut. It could combine with `Follow`: daylight moves the range
itself, the drift moves within it.

**How we would know it is right.** Unit tests on the pure target function (same seed, same
curve; reaches min and max over a long run; a drift period of an hour shows no change faster
than the stated rate). Then an offline render of a few hours with `analyse`: onsets per minute
should follow the curve.

## 2. Limits per group

**What it does.** A soundscape group (e.g. "Mid drones") has:

- `occurrence_rate: [min, max]`: at least one sound from this group per `max` interval, at most
  one per `min` interval;
- `simultaneous_sounds: [min, max]` for its own sounds.

Each source also has its own occurrence rate and simultaneous range. When a sound is needed, the
candidates are groups (then sources) that still have room. They are sorted by
`num_sounds_needed` (furthest below its minimum first), then by `duration_until_sound_needed`
(the closest deadline first). Its README example: drones, never more than two at once, at least
a minute between new ones.

**What Atrium has.** `Entity.group` is only a family label for lists ("Weather", "Creatures").
The layer folders plan (`docs/layer-places-and-folders-plan.md`, `project_layer_groups_and_sound_colours`)
gives groups a place in the UI but no rules.

**How it could fit.** Optional rules on a group/folder: `at_once: [min, max]` and
`every: [shortest, longest]` seconds. Groups make "never two woodpeckers at once" or "a distant
dog at least every ten minutes" one line instead of hand-tuned gaps on each entity. The ordering
(most needed first, then closest deadline) is the decision, and it can be a pure function with
tests.

## 3. Sounds that wander

**What it does.** Two kinds of generative movement besides "fixed":

- **Agent** (Reynolds-style steering): the sound picks a random spot inside its installation's
  area (choosing the area by how many sounds it still needs), steers towards it with a
  `max_speed` (m/s, chosen from a range for each sound), `max_force` (how hard it may turn) and
  `max_rotation` (rad/s). Within 1 m of the spot it picks a new one. Optionally the sound's
  facing follows its heading.
- **Ngon**: it walks the corners of an invisible polygon inside the area, with `vertices`,
  `step` (go to every n-th corner, so a star with step 2), `speed`, and `width`/`height` as a
  fraction of the area.

**What Atrium has.** `Moves` has `Still` and `Orbit { radius, speed }` only. `MovesInFile` is
already one optional key per way of moving, so a new one is one more key.

**How it could fit.** `moves: { wander: { area, speed: [lo, hi], turn } }` for a bird hopping
about in a tree or a frog shifting around a pond, and later a "fly-over" (enter at one side, leave
at the other) for crows and geese. Speeds at real sizes from published values
(`feedback_world_real_no_exaggeration`): a walking person about 1.4 m/s, a crow in flight about
10–15 m/s. Doppler and near-field already follow a moving source.

**How we would know it is right.** Pure steering tests (never leaves its area, never exceeds its
speed or turn rate, reaches each target). Then a render: the heard direction (`ild_db`, width)
moves smoothly, with no jumps.

## Smaller things noted

- **Retrigger against Continuous playback**: a recording either starts from its beginning each
  time, or its playhead follows one shared clock so music stays in time. Belongs with the future
  timeline mode (`project_two_modes_dynamic_and_timeline`).
- **Channel layout of a source**: a source's channels sit around its position, with a `spread`
  (metres) and `rotate` (radians), so a stereo recording becomes two points. A spread like this
  may suit wide sources (rain, wind, a stream).
- **Speakers assigned to areas**: a sound plays only from speakers of its installation
  (DBAP weight 1 or 0). Only useful for a large space split into zones.
- **Not to take: their DBAP.** It passes the squared distance where the distance belongs, which
  roughly doubles the set roll-off, and its gain formula departs from Lossius 2009. Ours
  (`atrium_core::dbap`, after arXiv:2109.08704) is better and tested.

## Open

- Gate or scale: should density stop entities from starting, or turn their `activity` down? A
  gate makes the count exact. Scaling never cuts a call off.
- Where density lives: on the scene, on a group, or both, as in the original (installation plus
  group plus source).
- How this meets recipes and sections (`crates/recipe`): a section could set the density range.
- The `noise_walk` curve: write our own smooth 1D noise, seeded, with a stated period.
