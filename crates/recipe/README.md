# atrium-recipe

What a piece is made of, as data, and the decisions it leaves to chance, made from a seed.
A recipe names its chords, how one follows another (or sections that each have chords and a
change of their own and take turns), how long each holds and how it swells, and the voice
that plays them. The engine's `recipe` voice (`src/synth/recipe/`) plays it;
this crate decides what plays when. The design, and the seven measured pieces it comes from,
are in `docs/recipe-design.md` and `docs/ambient-recipes.md`.

```rust
let recipe = serde_yaml::from_str::<RecipeDef>(yaml)?.resolve()?;   // checked, notes in Hz
let mut planner = Planner::new(&recipe, seed);                      // the same seed, the same piece
let turn = planner.next().unwrap();   // ChordEvent { chord, at, hold, swell_in, swell_out, section }
                                      // (one chord: one turn, its hold infinite, then None)
```

```yaml
chords:
  - { name: D, notes: [D2, A2, D3, A3, D4], colour: [E4, F4] }
  - { name: C, notes: [G2, C3, G3, C4], colour: [D4, F4] }
change: alternate          # or chances: { D: { C: 0.8, Am7: 0.2 }, ... }
                           # or, instead of `change`, sections (below)
hold: 12..16 s             # or per chord: { D: 12..14 s, C: 10..12 s }
swell: { in: 0.5..6 s, out: 5..24 s }
colour_level: -10          # dB under the chord; a chord may set its own
pings:                     # one or more kinds, each planned on its own
  - { range: [C4, A4], every: 5..12 s, ring: 1.5..3 s, level: -11..-7 }   # lower; a level may be a range, drawn per ping
  - { range: [C5, G5], every: 9..20 s, ring: 2..4 s, level: -14 }    # higher, cleaner
  - range: [C4, F5]        # or on a beat, in phrases (Calm 2)
    beat: 0.857 s          # every strike on a whole beat counted from 0
    run: 4
    gap: 2..5 beats        # in beats once there is a beat (seconds still allowed)
    every: 10..25 beats
    ring: 0.25..0.75 s     # the strike
    partials: [{ ratio: 2, level: -20 }]   # sines over the note, dB under it; none when left out
    tail: { level: -12, ring: 6..10 s, detune: 8 cents }   # none when left out
  - notes: [D#4, E4, B4, B4, E5]   # or exactly one of these, whatever the chord (B4 twice as likely)
    partials: [{ ratio: 5.40, level: -31 }]   # a struck bar's third mode
swoosh: { every: 15..40 s, rise: 1.5..5.5 s, fall: 1.5..5 s, band: 1500..4000 Hz, level: -32 }
                           # colour: brown falls 6 dB an octave across the band; white when left out
                           # pink falls 3 dB an octave: flat in third octaves
pedal:                     # notes held from the first sample to the end; none when left out
  notes: [E2]
  level: 5                 # dB against one chord note at full
  voice: { voices: 1, drift: 0..0.3 cents, wander: 0.6, brightness: 0, cutoff: 100 Hz }
noise:                     # steady noises, each a layer named by its key; none when left out
  - { name: hum, band: 150..213 Hz, colour: white, level: -15 }   # dB: its RMS against a chord note
  - { name: air, band: 1500..8000 Hz, colour: pink, level: -42 }  # white when left out; level 0
crackle:                   # record-player ticks, each entry a layer; none when left out
  - name: crackle-left
    rate: 18               # ticks a second, all at or above `level`
    level: -40             # dB: the faintest tick's PEAK against one chord note at full
    rarer: 5 dB            # every 5 dB louder, four times rarer (5 dB when left out)
    loudest: 25 dB         # no tick more than this over `level` (25 dB when left out)
    peak: 1500 Hz          # the click's spectrum peaks here, then falls (1500 Hz when left out)
tuning: A = 440 Hz
voice: { voices: 2, detune: 27 cents, drift: 2..11 cents, wander: 4, wander_over: 20..40 s, brightness: 0.3 }
```

A recipe of one chord (`sources/recipes/it-wasnt-always-empty.yaml`) holds it for good.

Sections, instead of one `change` (`sources/recipes/calm-3.yaml`): parts of the piece that
take turns, each a few of the recipe's chords and a change over them.

```yaml
chords:
  - { name: D, notes: [D2, A2, D3, A3, D4], colour: [E4, F4, D5, E5] }
  - { name: C, notes: [G2, C3, G3, C4], colour: [D4, F4, C5, G5] }
  - { name: Am7, notes: [A2, E3, G3, C4], colour: [C5, D5] }
  - { name: F, notes: [F2, C3, F3, C4, F4], colour: [D4], level: 2.5 }   # level: the whole chord, dB
sections:
  - name: D
    begins: Am7                    # its first chord
    change: { Am7: { D: 1 }, D: { C: 0.6, Am7: 0.4 }, C: { D: 1 } }   # its chords are those it has rows for
    lasts: 130..170 s              # drawn when the section begins
    ends_after: C                  # leaves only once C has had its turn (a chord or a list; any when left out)
  - name: F
    begins: F
    change: { F: { C: 1 }, C: { F: 1 } }
    lasts: 60..100 s
    ends_after: F
    voice: { brightness: 0.45, cutoff: 1200 Hz, level: -4 }   # only these three; the rest is the recipe's
    pings:                         # kinds of ping that sound only while this section plays (written as `pings` above)
      - { range: [C6, C7], every: 12..35 s, ring: 1.5..3 s, level: -28..-22 }
section_change: { D: { F: 1 }, F: { D: 1 } }   # as `change`: chances, or alternate (the order written)
start: D                           # a section's name here; the first written when left out
```

`hold` and `swell` stay the recipe's, by chord name. When a section's drawn `lasts` is over
and the chord whose turn just ended is one it may leave after, the next chord is the next
section's `begins`; until then its own `change` decides. A turn says which section it belongs
to (`ChordEvent::section`, none for a recipe without sections), so the voice knows which
section plays: the one of the latest chord turn whose `at` has come. A section's `pings` are
kinds that sound only while it plays (`Pings::section`, `Pings::plays_in`); the recipe's own
`pings` sound all piece long, as always. A section's kinds are appended to the recipe's list in
the order written, and their errors name them (`sections[2].pings[0].range`). A section's
`voice:` sets its `brightness`, its `cutoff` and a `level` (dB, added to its chords' own while
it plays); a setting left out is the recipe's, a section without `voice:` is the recipe's voice
at 0 dB, and the engine reads the resolved result by section index (`Recipe::section_voices`).
Its mistakes name the field (`sections[2].voice.cutoff`), ranges as the recipe voice's.

Notes are names in scientific pitch (`D3`, `Eb2`, `F#4`), with cents (`D3 +27c`), or
frequencies (`528 Hz`). A value is a number or a range drawn anew each time (`12..16 s`);
its unit may be written and must then be the field's.

Pure: no audio, no engine type, no file, serde its only dependency. The engine's `recipe`
synth (`src/config/synth/recipe.rs`) reads a preset's fields into a `RecipeDef`.

## Decisions that look wrong and are right

- **One chord holds for good: the planner says so, with one turn whose hold is infinite and
  nothing after it.** Before (until 2026-11-29), a recipe of one chord got a new turn of the
  same chord every `hold` (14 s by default): the new turn swelled in with fresh phases over
  the old one swelling out, and two copies of the same notes at unrelated phases interfere.
  A held A3 (one voice, swells 2 s in and 4 s out, `hold: 6 s`) moved 9.9–11.4 dB per half
  second over a minute, depending on the seed; "it wasn't always empty"'s pad, 3.3–3.8 dB
  held against 5.3–7.0 dB turned. The same holds for any chord that nothing but itself can
  follow (a table whose chances above 0 all lead back to it): once it arrives it holds. A
  held turn draws no hold and no swell out, which it would never use.
- **A section is left by a chord change, not a crossfade: D to F goes D, C, F, and F to D goes
  F, Am7, D.** The clip's joins are chord changes (measured every 5 s over three loops,
  `docs/living-recipes-plan.md`): the C both sections share is the door into F, and one Am7,
  the one the clip and Calm 2 begin on, stands between F and D. So a join costs one chord's
  swell (7-28 s measured) and the voice needs no new fading and no idea of a section. Sections
  are `ends_after` chords for that reason: a section's time being over is not enough, it may
  only leave once the door chord has had its turn, so a section is left a little after its
  `lasts`, never in the middle of a chord. By the same rule a section that must wait for its
  door (D's C is 60 % each time D's turn ends, 40 % Am7 first) runs over by as many turns as it
  takes; only with `ends_after` left out (any chord) is the overshoot less than one hold.
- **A recipe without sections draws exactly what it drew before sections existed.** The
  sectioned path is a branch ahead of the old one and shares only the draw itself
  (`draw_next`); nothing in a recipe without sections consumes a random number it did not.
  A test pins 50 turns of Calm 2's chords from seed 1 and 40 of a table with real chances
  from seed 7, recorded from the planner before sections were added. That is what keeps every
  recipe preset and its golden bit for bit the same: a recipe with sections is a new piece,
  not a change to the old ones. A chord's `level` is the same: 0 dB multiplies a note by 1.
- **A section's chords are the ones its `change` has a row for, and a row may lead only to
  them.** There is no `chords:` list per section to fall out of step with the table; a chord
  with no row would have nothing to follow it. `begins` and `ends_after` must be among them,
  and `ends_after` must be reachable from `begins` through chances above 0: otherwise the
  section would never end. A section's `change` is a table; `alternate` has no order to take
  here (the chords are a set), so it is refused. `section_change` may be `alternate`: the
  sections in the order written.
- **A lone chord in a section turns again; it does not hold for good.** "Holds for good" is
  for a recipe without sections: a section's chord is followed by something, the section's
  time running out.
- **A chord's `hold` is the time to the next chord's arrival, not how long it sounds.** The
  next chord swells in while this one swells out, so they overlap for as long as the fades
  last. Calm's turns, measured as "the chord loudest", are 10–14 s apart while its fades
  reach 24 s; with `hold` as the sounding time, every fade would have pushed the changes
  apart.
- **The first chord is already sounding** (no swell in). The engine calibrates a generator
  from a 20 s preview of it; a piece that began with a 6 s swell from silence would be
  measured too quiet and played too loud.
- **A swell in is never longer than its hold.** A turn that took longer to arrive than to
  give way would still be rising when the next began.
- **Chords are a list, not a map by name.** The order is `alternate`'s order, and a YAML map
  read through serde alone keeps none.
- **Mistakes are refused, not clamped.** Every other synth clamps what it is given; a recipe
  naming a note (`H3`) or a chord that is not there has no nearest valid value. Each error
  names its field (`chords[1].notes[2]`), and the engine checks a recipe when its preset is
  resolved, because presets are read through an untagged enum that would hide why one
  failed.
- **Randomness is a hand-written xorshift64\***, as the engine's plan has: no random crate in
  the workspace, and the same seed must give the same piece on every platform.
- **`MOST_NOTES` (12, colour notes included) is part of the contract.** The voice holds room
  for that many in each sounding chord, made before the audio thread runs; a recipe with
  more is refused here instead of cut there.
- **A ping is told a range by default, and its own notes only when the music says so.** With
  a range the voice takes a note of the chord sounding at the ping's time and moves it by
  octaves into the range, so pings always belong to the harmony and follow its changes
  without the recipe naming notes twice. Calm's tings are exactly that: E4 to D5, each a note
  of the chord under it. The bells of "it wasn't always empty" are not: B4 most often, then
  F#5, C#6 and E6, notes of the scale the held pad mostly does not sound (its chord is E3,
  F#3 and colour). So a kind may give `notes` instead: each ping takes one exactly, by the
  same draw (`choice`) a range uses, each place in the list an equal share, so a note written
  twice is twice as likely. Both at once is refused (which would win?); neither keeps E4 to
  D5. The list is held inline (at most `MOST_PING_NOTES`, 16), so the voice copies a kind
  without allocating. A kind with notes draws no octave: the stream of a kind with a range is
  untouched.
- **A ping is a pure tone unless it lists `partials`, and `partials` replaced `octave`.** It
  began as a small bell (a partial at 2.76 times, dying twice as fast); measured against
  Calm's clip, that partial stood 21 dB out of the 1.5–4 kHz band where Calm's tings add
  nothing above 700 Hz. Removed. Calm's tings were later measured to carry their octave 15–25
  dB under (after round 6): an `octave` field. Then the bells of "it wasn't always empty"
  carried a partial at 5.35–5.42 times their note, 31 dB under, and no 2.76 at all. A struck
  bar's bending modes stand at 1, 2.756, 5.404 and 8.933 times; this is its third, alone. A
  field per partial would not end, so one list says each partial's ratio and level, and the
  octave is `{ ratio: 2, level: -24 }` in it (Calm 2 migrated, and renders bit for bit as
  before: the same gain, and the same phase, see below). Each follows the strike's envelope
  only, as the octave did; at most `MOST_PARTIALS`, 4 (a bar's three upper modes and an
  octave; each costs every ringing ping a sine per sample); a level is at most 0 (under the
  fundamental). A partial at or over the rate's Nyquist is silent, never folded down: C8's
  5.40 is 22.6 kHz, heard at 48 kHz, gone at 44.1 kHz (where it would sound at 21.5 kHz).
- **A partial's phase is the note's times its ratio, plus where the note's cycle began.** Read
  as `ratio · phase` alone, wrapped, a 5.40 partial jumps 0.4 of a cycle every time the note's
  phase wraps: a buzz, not a line. Each partial keeps `ratio` times the note's whole cycles so
  far, less whole ones, as an offset, moved on when the note's phase wraps. For a whole ratio
  that offset stays exactly 0, so the octave is computed as `2 · phase` exactly as before.
- **A part's field that is not there is refused by name** (`pings[0].octave`): every part of
  a recipe (a chord, the swell, a voice, a kind of ping, its partials and tail, the swoosh,
  the pedal) collects the fields it does not have and refuses the first when the recipe is
  resolved. Without it, `octave` left in a recipe after `partials` replaced it would have
  been quietly ignored and the octave lost. Collected (a flattened map), not refused by serde's
  `deny_unknown_fields`: the engine reads a preset through an untagged enum, which would turn
  the error into "did not match any variant". The recipe's own top level cannot refuse
  anything: it shares its map with the preset's fields (`name`, `about`, `reference_spl`).
- **A pedal is a layer with a voice of its own, not a chord that never turns.** Notes held from
  the first sample to the end (under the piece's common 4 s fade-in, which every layer shares:
  it keeps the start click-free and the calibration preview honest), never turning, with its
  own `voice` (the same settings as the chords': "it wasn't always empty"'s E2 is one still
  voice, its pad three wandering ones), its own layer (`pedal`, after the colour, before the
  pings) so a scene can place it apart, and its own random stream, so a recipe given a pedal
  keeps its chords sample for sample. Its notes have their own room in the voice, made before
  the audio thread runs: at most `MOST_PEDAL_NOTES`, 4 (the references' pedals are one note;
  a root with its fifth and octaves fits), each up to `MOST_VOICES` voices, 24 oscillators
  beside the chords' 3 × 12 × 6 = 216. More is refused at `pedal.notes`. A pedal's voice left
  out is the default voice, as the chords' is: one rule for every `voice:`.
- **A pedal's `level` is against one chord note at full, as a ping's and the swoosh's are.** A
  chord note at full is one at the top of its swell, its level wander at its middle, its
  voices sharing one amplitude evenly (each 1/voices of it), before the chords' cutoff and its
  colour level; the pedal's voices share that amplitude times 10^(level/20) the same way. So a
  pedal and a chord note of the same brightness stand `level` dB apart at their fundamentals,
  whatever their numbers of voices; in power they do not: three voices at unrelated phases
  hold a third of the power of one carrying their whole amplitude, 4.8 dB less. That is why
  "it wasn't always empty"'s pedal, 8.8 dB over E3 in power, is written `level: 5`.
- **Events plan from their own seeds** (the recipe's seed mixed with a constant per event and
  per kind of ping), so adding pings to a recipe leaves its chords, and its other pings,
  exactly as they were.
- **A section's ping kinds keep drawing while their section is silent; a ping of another
  section is skipped, not delayed.** Every kind's `PingPlanner` runs from the seed exactly as
  it does for the recipe's own kinds, whichever section plays: which sections the piece visits
  (itself a draw) must not move one draw of the pings, or the same seed would be a different
  piece for each route, and a kind's strikes would depend on the chords' stream. The voice asks
  `Pings::plays_in` of the section of the latest chord turn and skips what does not belong;
  moving it to the section's start, or re-planning on entry, would make every join open with a
  ping at once, which no one wrote. A ping already ringing when its section ends rings out
  (it is a struck note: it does not know the section changed). Each section's kind is its own
  kind with its own seed, so two places written alike (`*star` through a YAML anchor) do not
  strike at the same times. A recipe without section pings is bit for bit what it was; the
  chord's `section` field takes no draw.
- **A section's voice is brightness, cutoff and level, not the whole voice, and it belongs to
  its chords, not to the moment.** Measured over 30 minutes, Travelling's places differed in
  key and register but not in loudness or colour (LAeq 38.0-42.6 dB, centroid 101-165 Hz,
  against Stellar Nurseries' 17 dB and 97-558 Hz), so a place got the three settings that
  make a place sound lighter or darker, louder or softer. The number of voices, the detune
  and the drift are the instrument (Calm 2's warm, wide voice, which ended the organ), and a
  section that changed them would be a different instrument. A chord keeps its section's
  voice for as long as it rings: during a join (10-40 s) the two sections' chords overlap,
  and a global cutoff or timbre following "the section now" would retune or swap a sounding
  chord (a click, and the old chord's colour gone before it has faded). So the voice never
  asks which section plays for these; each chord took its section's when it began, and the
  engine filters chords by cutoff, not by chord (`LowPass`): chords of one cutoff are summed
  into one filter, so a recipe whose sections set no cutoff is one filter before and after,
  bit for bit (the goldens say so), and one with several has one more per distinct cutoff,
  never one per chord. `level` is added in dB to the chord's own before it becomes a gain;
  at 0 dB it is the chord's gain exactly. `level` is capped at +12 dB as a chord's is and has
  no floor: a section may be as quiet as it likes.
- **Pings are a list of kinds, not one setting with wider ranges.** Pascal hears Calm's tings
  as "higher cleaner ones and lower ones": two registers with their own pace, ring and level.
  One kind with a range of C4 to G5 would mix them evenly; two kinds keep the lower ones
  frequent and the higher ones rare and soft.
- **A ping comes alone by default and rings for seconds** (every 5–12 s, 20 dB down in 1–3 s).
  The first version, measured as runs of one to six 0.1–0.7 s apart ringing 0.2–0.6 s, was
  heard as too close together and too short: "pingggg, 5 s later, if it fits the flow, it
  can ping again or not". The scan behind it counted onsets 6 dB over a 4 s median, which
  splits one ringing ting into several and finds the pad's shimmer too; ears decide here.
- **A beat's grid counts from 0, not from a kind's first ping.** Two kinds on the same beat
  then stay in step with each other; counted from each one's first ping they would sit a
  fraction of a beat apart. A strike drawn closer than a beat to the last moves to one beat
  after it, so a beat is also the shortest time between strikes.
- **`2..5 beats` gives 2 and 5 half as often as 3 and 4.** Beats are turned into seconds and
  the drawn time rounded to the grid: the ends own half a beat of the range each, the middle
  numbers a whole one. Rounding to the grid is then one rule for seconds and beats alike; an
  even draw of whole numbers would need a span that knows whole numbers, for one field.
- **The octave of a ping is the planner's draw, not the voice's.** A draw in the voice
  would come from the chords' stream and move their drift and wander whenever a ping struck
  (`events_leave_the_chords_as_they_were`). It is drawn only when the range spans an octave,
  the only case a note can fit twice, so a kind whose range holds every note once (both of
  Calm's) keeps the stream, and the times, it always had; the tail's ring likewise only with
  a tail.
- **A tail's `level` is against the strike's peak, and is two voices together.** It is what
  the analyser measures: the lingering note's power over its beat against the strike at its
  top. Each voice is then 3 dB under the level. The tail begins with the strike (the same
  3 ms attack, no gap as the strike dies), its detuned voice half a cycle off, so the two
  cancel at the strike and its peak is the strike's own; a ping is gone when the strike is
  80 dB down (four rings, as before) and the tail 60 dB (three tail rings).
- **A brown swoosh's tilt has its corner an octave under the band.** A one-pole low-pass
  falls 6 dB an octave only well above its corner; at the band's edge the first octave would
  fall 1.7 dB in power instead of 3, an octave under it 2.6. The noise is scaled by the
  filter's own band share (the digital response, not the analogue formula), so a swoosh's
  `level` is its RMS within the band for white and brown alike.
- **A noise layer's skirts are fourth order, 24 dB an octave; the swoosh's stay second
  order.** The hum of "it wasn't always empty", measured as the floor between its lines,
  falls 7 dB in the third octave over its 200 Hz peak: 21 dB an octave, where a second-order
  edge gives 12. So each edge is a fourth-order Butterworth (two sections, Q 0.5412 and
  1.3066): 3 dB down at the corner, 24.1 dB an octave beyond it (an analogue one's
  1 / (1 + 2⁸); the bilinear map adds 0.6 dB an octave over a 2 kHz corner at 48 kHz). The
  swoosh keeps its 12 dB: Calm 2 was heard and must render as it was. The clip's slope above
  the hum is gentler again (about 15 dB an octave to 1 kHz), which one band cannot give
  beside a steep peak: the recipe writes it as a second, broader noise (`body`). A band is at
  least half an octave wide (`noise[0].band`): narrower, the two skirts overlap and the
  layer's RMS no longer means its level (+0.9 dB at a third of an octave, +2.8 at a tenth).
- **A noise's `level` is its RMS within its band against one chord note at full, as the
  swoosh's.** The colour's power between the band's edges (before the skirts) is a chord
  note's peak amplitude squared times 10^(level/10), so a hum and an air of the same level
  hold the same power whatever their bands and colours (measured: white, pink and brown in
  500–2000 Hz within 0.04 dB). The scale is worked out by hand per colour: white and brown as
  the swoosh's always were, pink from Kellet's filter being P/ω within 0.04 dB (P read at the
  band's middle; within 0.03 dB of the filter's exact integral). The skirts take 0.4–1.6 dB
  from inside the edges and give about as much back outside, so the layer's whole RMS is the
  level within −0.1 to +0.3 dB (white over two octaves +0.11, measured +0.06).
- **A noise's `name` is its layer's key.** A scene sets its level, solo and mute or places
  it apart (`sound.layers.hum`) like any layer, so the name is a plain key (lowercase
  letters, digits, hyphens), unique, and none of the built-in keys (`chords`, `colour`,
  `pedal`, `pings`, `swoosh`). The crate owns the list (`Recipe::layers`, the order the voice
  hands its stems over in) and refuses a recipe whose layers in all exceed `MOST_LAYERS` (8,
  the engine's, which the voice checks it against at compile time), at `noise`: with every
  built-in layer, three noises fit. Before, the voice listed the keys as `&'static str`; a
  name from a preset made them borrow from the recipe instead.
- **One colour type for the swoosh and the noises (`NoiseColour`)**, so a swoosh may be pink
  too. `SwooshColour` was renamed, not kept beside it. Pink is Paul Kellet's refined filter,
  the same one `PinkNoiseFull` uses, now a filter of its own (`KelletPinkFilter`) both share.
- **The bed of "it wasn't always empty" is in its recipe; Calm's stays in its scenes.** A
  choice, not a rule. Calm's air and rumble were added to its scenes in round 2, before a
  recipe could hold a noise, and they were heard and matched there. This piece's hum is part
  of the music (Pascal missed it as "a layer"), and a noise in the recipe goes wherever the
  recipe goes, levelled against its notes. Learnt the long way: the scene's pink air was
  calibrated as a sound of its own, flat to 20 kHz, and the recipe's swells could not be
  read over it (0.3 a minute found, against the clip's 4.3); with the air in the recipe,
  falling above 8 kHz, the analyser finds 2.8 a minute again. The brown sub stays in the
  scene: below 80 Hz it already matched.
- **A crackle is Poisson ticks at a steady rate, from its own stream; a hiss is not part of
  it.** "everything you know will fade"'s crackle (`docs/living-recipes-plan.md`): gaps with a
  coefficient of variation 1.02-1.04 (an exponential's is 1), a rate that does not drift, so
  the planner draws exponential gaps at `rate` and nothing else moves. The hiss 50 dB under
  the whole is a `noise:` layer, which already does it, so a crackle that carried its own
  would be two ways to make one thing. Each entry is its own layer with its own stream (the
  seed mixed with a constant and the entry's place), so a scene that places two of them left
  and right has a different set of ticks in each ear, as the clip does (correlation
  0.15-0.34 around a strong click): placing the *same* entry in both would be a mono record.
  Adding an entry draws nothing from, and so changes nothing in, any other layer.
- **A tick's levels are an exponential over `level`, cut at `loudest` by inverting the cut
  distribution, not by redrawing or dropping.** "Every 5 dB louder, four times rarer" is an
  exponential in dB with mean `rarer` / ln 4 (the share above x dB over `level` is
  4^(−x / rarer)). A cut by redrawing would loop (unbounded for a small `loudest`) and one by
  dropping would thin the rate below `rate`. Inverting the distribution on the part below the
  cut is one draw, keeps every tick, and keeps `rate` exactly: with the measured 25 dB the
  cut takes one tick in 1024 beyond it and changes the shares by under 0.1 %.
- **`level` is a tick's peak, not its RMS.** A noise's `level` is an RMS because noise has
  one; a click of a few milliseconds has an RMS far under what the ear hears it at, and the
  measured crackle was read in peaks (a click a peak of the envelope over its running median).
  The voice divides every impulse by the largest sample a unit impulse makes through the
  click's filters at the rate it runs at, so a tick at `level: -40` peaks 40 dB under one
  chord note's peak at full, at every sample rate and for every `peak` frequency. The scene
  author places a crackle against the whole by that.
- **A click's slope is 12 dB an octave, which is the measured 9 an octave in octave bands.**
  "Falls about 9 dB an octave" was read from octave bands' levels (−9 at 2-4 kHz, −18 at 4-8,
  −27 at 8-16 against 1-2 kHz). Energy in an octave of a density falling as f⁻ᵃ falls as
  f^(1−a), so a click's octave bands fall 9 dB an octave when its spectrum falls 12 (a = 4):
  a second-order band-pass at `peak` (quality 2.5) and a one-pole low-pass at 4/3 of it. The
  two numbers were found by a grid against the three targets, not derived: at 48 kHz the
  octaves read −7.4, −18.2 and −29.6 dB (the targets −9, −18, −27; the first octave cannot be
  on the slope while it holds the peak). A reader who takes "9 dB an octave" as the *density's*
  slope (9 dB an octave in the spectrum, 6 in octave bands) will think this too steep, and
  would be reading the measurement differently from how it was made.
- **A crackle's `peak` is above 100 Hz and under 8 kHz, its rate at most 200 a second.** Lower,
  a click is a thump; higher, its octave above stops fitting under 44.1 kHz's Nyquist
  frequency. At 200 a second ticks are 220 samples apart on average at 44.1 kHz and still
  separate clicks. `level` has no lower bound; `level + loudest` may not pass +12 dB.
- **Layout opt-out.** One crate of eight small files (`api.rs` the types and checking,
  `events.rs` the pings and swooshes, `noise.rs` the steady noises and the colour,
  `crackle.rs` the crackles' ticks,
  `note.rs`, `span.rs`, `planner.rs`, `random.rs`); no `gpu.rs` or adapters, which nothing
  would fill (AGENTS.md: no placeholder files).

## Known gaps

- Built: the chord layer of `docs/recipe-design.md` (chords, change, hold, swell, colour,
  tuning, the voice's settings; one chord held for good; a chord's own level; sections that
  take turns, `docs/living-recipes-plan.md`), a pedal with a voice of its own,
  two events, pings (from the chord in a range or from a list of notes, on a beat if
  given, in either octave where a note fits twice, with partials and a tail) and swooshes
  (white, pink or brown), and steady noises in bands (a hum, an air, a sub could be one).
  Crackles (`crackle:`: Poisson ticks, each entry a layer).
  Not built: other layers (arpeggios, a register cloud, a harmonic tone, a returning chord),
  a noise that moves (the clip's bed is steady; Calm's swells), per-note placement and ear detunes (the clip's G#3 is
  0.58 Hz apart between the ears), follows of conditions, a script.
- A crackle's click is one fixed shape at one `peak`: no per-tick variation in colour (a real
  record's loud clicks are also sharper), no rate that drifts, no clicks that come in groups
  (pops and scratches). The measured crackle did not drift over two minutes and its gaps were
  Poisson, so none of that is wanted yet. The click's high octaves are sample-rate dependent
  by the bilinear map: 8-16 kHz reads −27.4 dB (96 kHz), −29.6 (48 kHz), −30.2 (44.1 kHz)
  against 1-2 kHz, and the 6-10 kHz density 1.2 dB higher at 96 than at 48 kHz (the
  conformance registry's 1.5 dB limit); matching it would need a different filter design.
- A crackle's colour and rate are checked against the measurement by the synth's own tests (a
  tick's octaves, its peak, its rate), not yet by a long listen: the placement of two entries
  as two ears, and the `noise:` hiss under them, are to be set when the piece is written
  (`docs/living-recipes-plan.md`). The allocation test (`tests/audio_thread_allocations.rs`)
  runs scenes, and none has a crackle yet: the layer's audio-thread code allocates nothing
  (no `Vec`, `Box` or `String`; the click's peak is found by running a filter on the stack),
  but a scene with one should join the list when it exists.
- A section sets its chords, its own kinds of ping and its voice's brightness, cutoff and
  level, and nothing else: one `hold`, `swell` and `colour_level` for the recipe or the chord,
  and the same tuning, swoosh, pedal, noises and voices-detune-drift through every section.
  A section's own tuning, swoosh, pedal or noise layers in or out are not built; a layer a
  section would bring in or out is one the voice would have to fade in and out with the
  section, which the pings (struck, and left to ring out) did not need. The pedal's and the
  noises' timbre and cutoff are the recipe's too: a section's `voice:` colours the chords and
  their colour notes only. Travelling's places now differ in how loud and bright they are
  (LAeq 9.6 dB, centroid 90-198 Hz over 30 minutes; the centroid stops near 200 Hz with
  brightness held to 0.5, `sources/recipes/travelling.yaml`). Calm 3's F section sounds only one colour note (D4); the
  clip's higher ones are not measured.
- No level per colour note: one colour level per chord. "it wasn't always empty" wants G#3
  and A3 about 10 dB under E3 and C#5 22 dB under; its 200 Hz cutoff happens to tilt one
  colour level of −8 dB to within 2 dB of each, which will not hold for another piece.
- No pure sine voice: brightness 0 is the softest timbre (harmonics at 1/k², the octave 12 dB
  under the note). A pedal on E2 puts that octave on E3, the pad's strongest note; the pedal's
  own 100 Hz cutoff takes it to 20 dB under. A cutoff also costs the note itself 1.7 dB, which
  its level makes up.
- The pedal's ripple is a wander (moves of 8–12 s), not the clip's regular 10.5 s cycle:
  the format has no cycle yet.
- The voice's drift and wander are decided in the engine's voice, not here: they are
  continuous modulation, read every 32 samples, not turns to plan. If they ever need to be
  planned ahead (seeking within a turn), they move here.
- Seeking within a performance replays the planner from its start (`restart`); cheap for a
  turn every 10 s (an hour of Calm 3 is about 300 turns), not for many hours.
- Listening rounds against Calm (`analyse --compare` of the clip with a render, the render's
  first 6 s left out for its fade-in; Pascal's ears judge):
  - Round 0: "not the same as the original at all … just striking a chord and holding it".
    Each note was two clean lines (1.9 Hz wide, pitch wander 2.9 against 6.8 cents), the
    level wander shallow (17.8 against 24.5 dB), the change sudden (skew +0.96 against
    +0.17).
  - Round 1, life inside the chord: up to six voices per note spread across the detune,
    `drift_over` for a faster shimmer, `swell.stagger` so a chord blooms note by note, a
    4 s fade-in instead of a strike. Now pitch wander 6.6 cents, notes 4.4 Hz wide, level
    wander 25.1 dB, skew +0.11.
  - Round 2, the bed: the Calm scenes gained the original's two quiet layers, air (blue
    noise) and rumble (brown noise), set to its levels: rumble −28.2 dB under the whole
    (the clip −28.2), air −45.6 dB in 4–12 kHz (the clip −45.4). Steady where the clip's
    swell (3.5 and 8.4 dB spread): the noise colours have no slow variation yet. The width
    hardly moved (0.78 from 0.74): the pad itself is the narrow part.
  - Round 3, tone and space, compared fairly: the original rendered through Atrium (its
    reference scene, two speakers) against ours, both on headphones, instead of our render
    against the raw stereo clip, which goes straight into the ears.
    - Space needed nothing: through Atrium the original measures width 0.44 and our pad
      0.78; "too narrow" was the unfair comparison. What differs is the presentation (two
      speakers in front against heard all round), a scene's choice.
    - Tone: a `cutoff` (a 12 dB per octave low-pass in hertz), 400 Hz for Calm. 630 Hz–2.5 kHz
      went from 9–21 dB too loud to within −7 to +3 dB; centroid 188 against 183 Hz; the RMS
      of the third-octave differences from 9.3 to 4.8 dB. The air became pink noise (blue was
      9–24 dB too bright above 8 kHz; pink is still 7–20 dB over, flat where the original
      falls away).
  - Round 4, the high tones (Pascal: "in the original there are some higher tones"): each
    chord carries its note an octave up, C5 over C and D5 over D, 12–28 dB under the whole.
    Added as colour notes (Am7 C5 D5, D +D5 E5, C +C5 G5). The 500 Hz–2.5 kHz band, both
    through Atrium: median −22.2 against −22.0 dB (from −25.8); the original's swings more
    (10 dB from p10 to p90 against 5) and C5 leads more often (38 of 56 steps against 27).
  - Round 5, events and the top notes' swing (Pascal: "these pings once a while make it way
    more dynamic", "the swoosh is top middle band"). Both measured through Atrium, ours from
    6 s on:
    - Pings: 44 struck notes in 23 runs in two minutes, 7.7 dB over the 600 Hz–1.5 kHz band
      (median; the clip 49 in 24 runs, 6.8 dB). The bell partial removed (see above).
    - Swooshes: three in two minutes, 11–13 dB over 1.5–4 kHz, flatness 0.53–0.57 (the clip
      four, 6–12 dB, 0.37–0.43).
    - Per-chord colour levels (Am7 −10, D −20, C −6 dB): C5 the loudest high note in 41 of
      57 frames (the clip 40 of 59). The 500 Hz–2.5 kHz band still swings less, 7 dB from p10
      to p90 against 10: the pings now fill its quiet frames.
  - Round 6, pings that ring out (Pascal: pings "too close together", should "echo out",
    "higher cleaner ones and lower ones" that "follow the flow"). Pings became a list of kinds:
    lower (C4–A4, every 5–12 s, 20 dB down in 1.5–3 s, −9 dB) and higher (C5–G5, every
    9–20 s, 2–4 s, −14 dB), each alone. Measured: the clip's strongest tings are C4, D4, F4
    and A4, the clearest falling 20 dB in about 2 s; no steady beat in their times (the best
    period's phase coherence 0.34 against 0.15 by chance). Both kinds stand 6–9 dB over their
    band, as the clip's do. Pascal: "not the same, but very good".
  - After round 6, measured properly (`analyse`'s foreground group, built from these scans:
    `crates/analysis/README.md`). Three things above are wrong and not yet put right in the
    recipe. The clip's tings do keep a beat: 22 in two minutes, every one on a grid of 0.857 s
    (70 a minute). They are not pure: most carry an octave 15–25 dB under. And they are short
    and loud, falling 20 dB in 0.23–0.77 s at 4–6 dB under the whole file for a moment (ours
    13–20 dB under, ringing 1.5–4 s); the "echo out" is a tail under that, not the ring. The
    clip's swooshes reach 17.8 kHz (ours 8.9 kHz). The top notes do match: octave 5 led by C5
    68 % and D5 27 % at −22.3 dB, ours 73 % and 27 % at −22.7 dB.
  - Round 7, Calm 2 (`sources/recipes/calm-2.yaml`; Calm itself left as it was heard). Pings
    gained a `beat`, gaps in beats, a choice of octave, an `octave` partial and a `tail`; the
    swoosh a `colour`. The beat positions of the clip's tings (1 6 8 11, 27 29 33 37,
    47 49 54 56, 79 81 86 88, 113 118 122 126) are phrases of four, 2 to 5 beats apart, 10 to
    25 beats of rest between. A ting's level at its pitch, looked at by hand every 0.2 s,
    falls about 9 dB at once and then lingers 10 to 20 dB under the peak for over 4 s, wavering:
    the "echo out". Tuned with `analyse --compare`, the clip against Calm 2, both through
    Atrium: beat 0.857 s in both (coherence 0.92 and 1.00); a strike's peak 3.5–8.6 against
    3.5–6.7 dB under the whole file; the level after a strike, every 0.2 s, −9 −8 −12 −13 −11
    … −19 against −6 −10 −11 −11 −12 … −17 dB; swooshes 2.0 a minute in both, rising 2.0 s
    and falling 4.1 s in both, 14.2 against 14.6 dB over the bed, to 17.8 kHz in both. Not
    matched: 7 strikes a minute found against 11 (ours on notes the pad holds are not seen),
    and the analyser's one ring time reads 0.55 against 0.27 s, a number that says little
    for a decay in two stages. Pascal, 2026-11-29: "sounded good!"
  - "it wasn't always empty", first version (`sources/recipes/it-wasnt-always-empty.yaml`,
    2026-11-29; not yet heard): levels worked out from the clip's measurements, then one
    render compared, not tuned. Both through Atrium on headphones, the render from 6 s on: the
    whole holds as still (broadband level sd 0.5 against 0.6 dB); the octaves' median levels
    C2 −1.0 / −1.3, C3 −6.3 / −6.5, C4 −20.1 / −18.1, C5 −36.1 / −32.4 dB (ours / the clip);
    the leading notes E2 100 % / 100 %, E3 74 / 55 %, C#4 66 / 71 %, C#5 100 / 91 %; noise
    swells 2.8 / 4.1 a minute, 8.6 / 8.1 dB over the bed. Off: the pedal 3 dB louder in the
    right ear than the left (a steady pure tone heard all round; the clip's is identical in
    both ears), the top too bright (pink air, +7 to +32 dB from 8 kHz up), the swooshes' low
    edge read at 1.8 kHz against 2.8 and their rise and fall shorter than written.
  - "it wasn't always empty", tuned (same day; not yet heard). The pedal placed apart as a
    point straight ahead (`layers: { pedal: { place: [0, 0, 0] } }` in the scene): heard all
    round, a steady pure tone came out 3 dB louder in one ear; as a point it is the same in
    both, as the clip's, and `level: 8` puts E2 at 1.4 dB under the whole in both (a point
    2 m away is 6 dB under the field it was). Bells: 14.8 a minute found against the clip's
    10.7 fundamentals (its 26 count each bar partial apart: they arrive some 70 ms off their
    note, ours with it); a tail 12 dB under the strike instead of 9. Swooshes widened and
    lengthened to read as the clip's over the bed: 3.1 a minute, edges 2.8 / 14.1 kHz against
    2.8 / 17.8, rise 4.4 / 5.2 s, fall 4.2 / 4.9 s. Pitch sd 3.0 / 3.6 cents with drift 3..9.
    Still off: the air too bright from 8 kHz up (pink: a noise with a band would fix it), the
    100–125 Hz band 8–13 dB low (the clip has soft notes in octave 2 the format cannot give a
    level of their own), the bar partial struck with its note rather than 70 ms off.
  - "it wasn't always empty", round 2 (Pascal: "the pings are brighter and change loudness a
    bit more, and the harmonics are warmer", of the original). Measured, the clip's bells of
    one note vary ±1.6 to ±4.4 dB strike to strike where ours varied ±0.2 to ±0.9, and its
    higher ones sit higher (C#6 −28, E5 −29 dB under the whole; ours all about −36); its pad
    holds 6 to 7 dB more at 630 Hz–1 kHz. A ping's `level` may now be a range, drawn per ping
    (a fixed level draws nothing, so other recipes keep their streams): the bells now vary
    ±1.7 to ±4.7 dB. The pad's cutoff from 200 to 300 Hz, its colour 1.5 dB lower, the pedal
    and bells raised to keep the balance: every octave's level now within 1 dB of the clip's
    (C2 −1.4 / −1.3, C3 −5.7 / −6.5, C4 −17.2 / −18.1, C5 −31.7 / −32.4), 630 Hz–1 kHz within
    2 to 5 dB.
  - "it wasn't always empty", round 3 (Pascal, beside the original: "it's the hummmmm in the
    background, ours feels like it misses a layer"; not yet heard after). Measured as the
    noise floor between the tonal lines (each third octave's median bin, 2 s frames, dB under
    the whole file; `target/analysis-sketches/floor.py`): the original has a hum, a hump of
    noise peaking in the 200 Hz third octave, steady (sd 1.1–1.4 dB a frame, as stationary
    noise reads), not following the pad, decorrelated between the ears in the raw clip; ours
    was 16–18 dB under it in 140–300 Hz. And an air flat in third octaves from 1.5 to 8 kHz
    falling away above 9 kHz, where ours (pink noise in the scene) ran flat to 20 kHz. Built
    the recipe's `noise:` and gave the piece three: `hum` (white, 150–213 Hz, −15 dB),
    `body` (brown, 150–800 Hz, −30 dB, the gentler slope above the hump) and `air` (pink,
    1.5–8 kHz, −42 dB), the scene's pink air removed. Floor, ours before / after / the clip
    through Atrium (dB): 126 Hz −39.4 / −29.0 / −30.1, 158 −39.4 / −23.3 / −23.8, 200 −38.6 /
    −21.1 / −20.1, 251 −43.3 / −26.0 / −27.1, 316 −44.8 / −31.8 / −31.8, 398 −48.6 / −38.0 /
    −35.3, 501 −51.7 / −43.0 / −41.1, 631 −56.7 / −47.6 / −46.0, 794 −58.2 / −51.8 / −52.0,
    1 kHz −57.7 / −56.7 / −56.1: 126 Hz–1.25 kHz within −2.7 to +1.1 dB. The air 1.6–8 kHz
    −59.1 to −56.2, within 1 dB of the raw clip (through Atrium the clip reads 5–10 dB lower
    at 1.25–2 and 6.3–8 kHz: its reference scene's two speakers). 10, 12.5, 16 kHz: −57.9,
    −58.0, −58.4 before, −61.9, −63.7, −65.3 after, the clip −67.3, −81.0, −92.9: between
    swells ours now falls as the clip's (the frames' tenth percentile −68.5, −80.1, −96.2);
    what is left is the swoosh. The tonal balance held: each octave's median level C2 −1.4,
    C3 −5.6, C4 −16.9, C5 −31.5 dB (before −1.4, −5.7, −17.2, −31.7; the clip −1.3, −6.5,
    −18.1, −32.4); the tilt 100 Hz–10 kHz −6.77 against −7.75 dB an octave (before −6.20);
    the RMS of the third-octave differences 7.0 dB (before 9.0). Swells found again: 2.8 a
    minute rising 5.1 s and falling 4.8 s (the clip 4.3, 5.2, 4.9; before 0.3).
  - Round 3, the air rebalanced (same day): the clip's 1.5–8 kHz is mostly its swells, its bed
    between them falling away. Measured against the raw clip as the tenth and ninetieth
    percentile of 2 s frames per third octave (`target/analysis-sketches/airswell.py`), bed /
    swells: the steady `air` layer brown in 1.5–7 kHz at −49 dB (from pink 1.5–8 kHz at −42),
    the swoosh pink in 1.6–8 kHz at −38 dB (from brown 3.6–17.8 kHz at −41). Now the bed reads
    within 1–4 dB of the clip's from 1.6 to 10 kHz (8 kHz −72 / −76, 12.5 kHz −93 / −94) and
    the swells within 1 dB in 2–6 kHz (−52 to −53 in both); colour RMS of band differences
    4.6 dB (9.1 before the hum, 7.0 after it), tilt −7.3 / −7.75 dB an octave. Still off: the
    swells at 12.5 and 16 kHz 8 and 17 dB over the clip's (a second-order skirt), the low edge
    the analyser reads for them (1.4 / 2.8 kHz), each octave's level 1 dB loud (C3 −5.6 /
    −6.5).
  - Round 4, "still off", then "there is warmth missing" (2026-11-29): measured with the new
    heard measures and parts (`analyse --compare … --parts --ab --match-colour`), the gap was
    mostly **level**: ours plays at LAeq 35.0 against the original's 41.8 dB SPL, half as loud
    (ISO 532-1: 1.42 against 2.68 sone). Every earlier round compared colour relative to each
    file's whole, which cannot see that. At the lower level the noise layers fall towards
    threshold first (noise part 500 Hz–1 kHz 74–91 % less loud, 3–4.4 kHz 92–94 %, against
    about half for the whole), while the tones' colour is close (centroid 111 / 115 Hz,
    sharpness 0.30 / 0.28 acum). With the level and the colour matched to the original (the
    analyser's colour-matched copy, gains +5 to +10 dB from 63 Hz to 8 kHz, −11 dB at 25 Hz,
    −2 dB at 16–20 kHz), Pascal: "good enough for now". So the next change, when this piece is
    picked up again, is in level and colour, not in how it is made: about +7 dB, less sub below
    40 Hz, less air above 12 kHz.
  - Still off before round 3: the tone (a buzzy 800 Hz–2.5 kHz, 13–19 dB too much, tilt −13 against −8.8 dB
    per octave), the space (width 0.74 against 0.96: one source, nearly mono in the bass),
    no air above 3 kHz or rumble below 60 Hz, no 1 Hz beating, and the other chord's notes
    fall silent where the original keeps them 20–30 dB under (so its notes still move
    together more, 0.44 against 0.18).
