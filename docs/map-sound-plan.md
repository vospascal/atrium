# Sound on the map: the plan (2026-12-25)

Pascal: "you can start integrating the audio, I think the path for that is pretty clear". The path, as the lead
read it and he confirmed: the map app plays through Atrium's engine in-process, by shared crates. The listener is
the walker, or the point the camera looks at. What is on the map is the source: the sea along the coast, the wind in
trees and reeds, the rain, each bird and animal at its place. The weather that is drawn is the weather that is
heard. This plan says how, in steps of one session each. What is built is recorded in the READMEs and the work
queue, not here.

## What is decided already, and holds here

- "Stand somewhere and listen is the goal", "Atrium's engine is the sound", and the two apps "share the engine and
  the generator, not their screens" (`docs/map-creation-plan.md`). There is no second way of making sound
  (`docs/scene-builder-plan.md`).
- The output devices belong to the app, not the scene. Speakers never use a listener's place; a walking listener is
  a headphone listener. So the map plays on headphones first, and speakers get the scene as it is at the listener
  with no head turning.
- An animal or a bird is the source, not a sound file (`docs/entity-idea.md`).
- How thunder and rain sound is parked as not right yet: they are wired, not tuned. Animal voices use what exists;
  what is missing is listed, not invented.
- A capability is a command first: key, command line and the map's MCP server, one implementation
  (`AGENTS.md`). The decision is pure and tested without a sound device.
- Real sizes, no exaggeration: a level is worked out from a published law, and a figure by eye, or by ear, is named
  as one.
- No test tones on the speakers and never a change of the receiver's volume from the app.

## What the code gives, and where it falls short for a map

Surveyed 2026-12-25 (the engine at `src/`, `crates/core`, `crates/session`; the map at `crates/map-app`):

- **The way in** is `atrium-session`'s `Engine`: a scene, commands (`sound.add`, `.position`, `.level`, `.arc`,
  `.ambient`, `listener.position`, `listener.facing`, `scene.weather`, `output.listen`), on a device or stepped
  without one; `atrium::offline::Rendering` renders to a file. Both sides use metres, east, north and up, so only the
  heading is converted.
- **Sixteen sources, and nothing chooses them.** The map has hundreds of animals and a coast of kilometres. The
  map must choose who is heard: this is the main piece of design.
- **A coast or a wood edge cannot be a line.** The nearest thing is an ambient source with an arc (a bearing and a
  width), whose level ignores distance. So the map works out bearing, width and level itself.
- **A point is clamped at 40 m in an empty scene**; a map needs hundreds of metres, set in the scene.
- **Weather goes in as four numbers from 0 to 1** (wind, rain, storm, daylight), not as m/s and mm an hour, and a
  generator's own setting cannot be moved live through the session. The map's weather is in real units.
- **No occlusion**: a dike or a wood does not shadow a sound.
- **Missing voices**: buzzard, crow, stork, and every animal on the map (cow, sheep, goose, swan, mallard, heron,
  hare, fox, roe deer, seal). There is a gull, four songbirds, a frog, crickets; wind, rain, waves, river, stream,
  thunder. No reed sound.
- **Files are found from the working directory** (presets, HRTF, recordings); the map app starts elsewhere.
- **The map cannot be asked** "where is the shore from here" or "which animals are within 150 m".

## The design, decided

1. **A pure crate says what is heard** (`crates/earshot`, no audio, no graphics): from what the map hands it (the
   listener's place and heading, the weather, the tide and sea state, the places of sea, shore, wood, reed and
   water round the listener, the birds and animals near) it gives a short list of **beds** (things heard from a
   stretch of bearing: the sea, the wind in a wood, the rain) and **voices** (things at a point: a cow, a gull),
   each with what it is, bearing, distance, width and level in dB SPL at the listener, and it picks the sixteen.
   Tested over many start maps without a device.
2. **Levels follow published laws**, stated in the crate's README: a line of surf falls 3 dB for each doubling of
   distance near it and more beyond its length; a point 6 dB; air absorption on top; the surf's level at the shore
   from the wave height the map already has; wind noise in leaves from wind speed. Each with its source, or named
   as by ear.
3. **Choosing the sixteen**: beds first (at most six: sea, surf near, wind all round, wind in the nearest wood or
   reed, rain, one water), then voices by loudness at the listener with a little hold so nothing flickers in and
   out, never two of one kind closer together in bearing than the ear can part. A distant flock is one voice.
4. **The engine learns what a map needs**, each as a command, used by both apps: real units for weather (m/s,
   mm an hour) beside the 0 to 1 form; a live setting of a generator through the session; a per-tick way of moving
   things that does not grow the undo history; an asset root. No fork of the engine for the map.
5. **The map app hosts the engine** behind one small module (`sound/`): it starts it on headphones, asks the pure
   crate ten times a second, and sends the differences. `--no-sound`, a key and the `world` tool turn it off; a
   bench picture and a headless run never open a device.
6. **Measured, not listened to, by an agent**: the map's MCP server gets a `sound` tool (what is heard now, as a
   list; render some seconds to a file; analyse it) on top of the capture and analysis the sound app already has.
7. **Thunder is an event of the weather** (the storm step gives a flash with its distance): the sound comes
   distance / 343 seconds later, from its bearing. Wired to the existing thunder, not tuned.

## The steps

| # | Step | What it gives | Proof without ears |
|---|---|---|---|
| 1 | Sea and wind where you stand | The pure crate with beds for sea and wind; the engine's weather in real units and the asset root; the map app plays them on headphones for the walker; `sound` tool with render and analyse | On start maps: the sea's bearing and width are right and no sea is heard far inland; a headphone render with the sea to the west is louder left, even when the walker faces west, and falls by the law when walking inland; wind level rises from 2 to 6 to 12 m/s |
| 2 | Rain, and the weather over time | Rain as a bed from the rain rate; wind's gusts from the weather's gustiness; a day passing is heard as it is seen | A render over a front's passage: levels follow the forecast table hour by hour |
| 3 | Woods, reeds and water | Wind in the nearest wood and reed bed from their bearing; a ditch, stream or weir near | Bearing and level against a map with one wood |
| 4 | Birds and animals | The public query "who is within earshot"; voices for those that have a recording (gull, songbirds, frog); the choosing of the sixteen; the list of missing voices handed to Pascal | The sixteen are the loudest, nothing flickers over a walk across a map, a gull's bearing follows its flight |
| 5 | Thunder and the storm | The flash's event delayed by distance; the storm sea | Delay against distance in a render |
| 6 | Speakers | The scene at the listener on the 5.1, with no head turning | Front against surround levels |

Step 1 is the slice Pascal asked for first. Steps 2 and 3 can run side by side after it; 4 needs the animals'
query; 5 needs the weather's storm step.

## Left to Pascal

- How thunder and rain sound (parked).
- The voices that are missing: recordings he chooses or makes, or generators later. Until then those animals are
  silent, and the list says so.
- Whether a dike or a wood should shadow sound (occlusion is not in the engine; it is a piece of engine work of its
  own).
