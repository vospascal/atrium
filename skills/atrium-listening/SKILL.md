---
name: atrium-listening
description: How an agent works with Atrium through its MCP server: open a scene, change it with commands, render or capture what it plays, and measure it instead of guessing, comparing against a reference and reporting differences in heard terms
---

# Working with Atrium

Atrium renders an environment of sounds around a listener: a scene is sounds (recordings or
generators, each with a place, a level in dB SPL, a facing and layers), a place (the room or open
field), weather and a listener. You change it with **commands**, and you find out what it plays by
**measuring** it. You cannot hear it, so never say how something sounds without a measurement.

## The loop

1. **Open a scene** (headless: `open_scene scenes/frog.yaml`, with `headphones` for the binaural
   render). Bridged to the app or player there is nothing to open: it is already playing.
2. **Look before you change.** `inspect_scene` gives the scene, its undo history and whether it
   has unsaved changes. `list_commands` (with a `filter`) gives each command's id, documentation
   and the JSON Schema of its parameters; sounds are named by their id (`frogs`), never by number.
3. **Change it with commands.** `execute {command, params}`, or `batch {steps}` for several; a
   `batch` stops at the first failure and says which step. A refused command changes nothing and
   its error says what to fix: read it and correct, do not repeat the same call. `undo` takes a
   step back. In a headless session time stands still until you advance it
   (`{"advance": seconds}` in a batch, or `render`), and an edit is heard from the next block.
4. **Record what it plays.** `render {seconds}` (headless) or `capture {seconds}` (bridged: real
   time, what the output actually played, after the master volume). Both write a WAV and a JSON
   sidecar inside the write root and answer with each channel's peak and RMS and the analyser's
   summary.
5. **Measure.** `analyse {file}` gives level, colour, texture, events, movement and space, and for
   a calibrated file the heard measures: loudness (ISO 532-1, sone), sharpness (DIN 45692, acum)
   and roughness (asper). `compare {reference, others}` says where files differ, in the same
   terms. `parts` compares tones, transients and noise apart, `ab` writes the reference and each
   file alternating every 10 s, `match_colour` writes each file filtered to the reference's colour.
6. **Report in heard terms**: "the frogs are 6 dB SPL quieter and the sharpness fell from 1.8 to
   1.4 acum", with the numbers you measured and the file they come from. Say what you did not
   measure. A measurement says what changed, not whether it is right: the person listens and judges.

## Facts to hold onto

- **Levels are calibrated dB SPL**, as the engine models them: a render's sidecar gives the SPL of
  an RMS of 1.0, so the analyser reads the file in dB SPL (a recording without a sidecar is in
  dBFS). A capture is corrected for the master volume. Compare files made the same way: same
  scene, seed, output and length, and no `--normalise`d file against an unnormalised one.
- The same seed plays the same piece; `seed` in `open_scene` pins it. A change you measure is the
  change you made, not chance.
- The scene's own time matters: weather and the sounds' plans move with it, so render the same
  stretch (`transport.seek`) when you compare.
- Nothing you do in a headless session touches the scene file until you `execute scene.save`
  with a path inside the write root. The undo history is the session's.
- Speakers are the room's, physical; the listener's head turn, mutes, volume and probe belong to
  the listener and are not in the saved scene. `output.probe` lets one part of the render through
  (direct, reflections, reverb, ambient) to hear what each contributes.

## Safety

This server was started with a **read root** and a **write root** (`--automation-read-root`,
`--automation-write-root`). Every file a tool reads or writes must lie inside them, links
followed; the analyser may also read the write root, so you can analyse what you rendered. A path
outside is refused with the roots named: use a path inside, do not look for a way round. A scene
or preset may name its own recordings and environments; those are the repository's and are not
checked. Do not write MCP or settings files, and do not ask for the roots to be widened without
the person saying so. Bridged to an app, the app's own roots apply as well.

Pictures (`screenshot`, bridged only) and the app's controls (`ui_inspect`, `ui_click`,
`ui_drag`, `ui_key`, `ui_type`, `ui_scroll`) are for checking what a person would see: use
`ui_inspect` to find a control's id rather than guessing at pixels.
