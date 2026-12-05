# Living recipes: a plan

2026-11-30. Pascal: aliveness matters most, never repetitive (`docs/recipe-design.md`). A plan,
not built. It starts with a measurement, because the one thing we do not know yet is how much
the reference pieces themselves change over tens of minutes.

## What a recipe does over time now

Measured 2026-11-30: ten minutes of `recipe-calm-2` and `recipe-it-wasnt-always-empty` on
headphones, cut into 30 s windows. For each window: its note profile (the power on each
semitone, 55 Hz–2 kHz), level and brightness. Then how alike two windows are, by how far apart
they are (1 = the same notes in the same proportions). Script:
`atrium-cli run … --seconds 600 --render`, then a sketch over the WAV (to be made a part of
`analyse` if the plan goes ahead, see step 1).

| | 30 s apart | 2 min apart | 8 min apart | Level range across windows | Brightness range |
|---|---|---|---|---|---|
| Calm 2 (ours) | 0.77 | 0.78 | 0.78 | 3.7 dB | 157–202 Hz |
| it wasn't always empty (ours) | 0.99 | 0.98 | 0.99 | 1.4 dB | 101–119 Hz |
| Calm, clip 31–33 min | 0.93 | — | — | 1.4 dB | 172–177 Hz |
| it wasn't always empty, clip 20–23 min | 1.00 | 1.00 | — | 0.2 dB | 97–100 Hz |
| Stellar Nurseries, clip 29–33 min | 0.83 | 0.80 | — | 7.9 dB | 210–358 Hz |

What it says:

- **Ours never goes anywhere.** Likeness does not fall with distance: minute 9 is as like
  minute 1 as minute 2 is. Calm 2 wobbles inside one fixed set (the two chords, the pings), and
  "it wasn't always empty" holds still. Both are a moment repeated, varied but not developing.
- **Over three minutes the references don't go anywhere either.** "It wasn't always empty"
  holds even stiller than ours. So the 2–4 minute clips we have cannot show long-span change;
  the question needs long stretches.
- **The one evidence we have that they do change:** the same Stellar Nurseries piece ten minutes
  apart (19–21 against 29–33 min, `docs/ambient-recipes.md`) is a different place. One stretch
  rests on a D#1 tone at concert pitch with two notes coming and going; the other is tuned about
  40 cents off, has an 8 s throb and a chord returning every 42 s, and moves twice as much in
  level.

## Step 1: measure long stretches (needs Pascal's OK to download)

Clip 30–60 minutes of three references with `scripts/clip.sh` (only the stretch is fetched;
about 11 MB of WAV per minute; `assets/clips/` is gitignored):

- Calm (`caAVbyTCptw`), 0–60 min;
- "it wasn't always empty" (`gP3BBaoU0_E`), the whole piece;
- Stellar Nurseries (`Yk2bpo5paPw`), 0–60 min.

Measure over them, per 30 s window and as likeness by distance (out to 30 min):
the note profile, the tonal centre and tuning, which layers sound (pedal, pad, events, air),
event density, register (the loudest octave), level and brightness. Plus where the changes
fall: gradual drift, or sections with joins (a change point where likeness before and after
drops), and how long a join takes.

Make it part of the analyser (`analyse --long`, or a section of the report when a file is
longer than a few minutes), so the same numbers come out for a render and a reference and
`--compare` can set them side by side. A sketch is not enough: Pascal asked for tools that show
the gap, not hand scans ([[feedback-no-guessing-loops]]).

Done when: a table like the one above, out to 30 minutes, for the three references and our two
recipes, written into this file.

### Measured 2026-11-30: the first hour of three references

`atrium-cli analyse <file> --long-span --picture` (built for this; `crates/analysis/README.md`),
on the first 60 minutes of each, against ten minutes of ours. Likeness of note profiles by
distance (mean over all pairs that far apart):

| | 30 s | 2 min | 4 min | 8 min | 15 min | 30 min | Turns | Level range | Tuning range |
|---|---|---|---|---|---|---|---|---|---|
| it wasn't always empty | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 0 | 1.2 dB | 0–1 cents |
| Calm | 0.80 | 0.41 | **0.97** | 0.92 | 0.42 | 0.48 | 27 | 3.6 dB | −8 to +5 |
| Stellar Nurseries | 0.83 | 0.56 | 0.33 | 0.24 | 0.18 | 0.18 | 15 | 17 dB | −46 to +22 |
| Calm 2 (ours, 10 min) | 0.77 | 0.78 | 0.75 | 0.77 | — | — | 0 | 3.0 dB | −9 to +3 |
| it wasn't always empty (ours, 10 min) | 0.99 | 0.98 | 0.98 | 0.98 | — | — | 0 | 2.9 dB | 0–1 |

Three different answers, so three shapes of time:

- **"It wasn't always empty" does not change in an hour.** Not once: every 30 s is like every
  other (1.00 at 30 minutes apart), the level within 1.2 dB, E all the way. Ours already holds as
  still. Its life is all inside the minute (the wandering notes, the bells, the air), so for this
  piece there is nothing to add over time; the work is the gap in level and colour.
- **Calm is a four-minute loop, played for an hour.** Likeness falls to 0.41 at 2 minutes and is
  back to 0.97 at 4 and 0.92 at 8: the same four minutes come round again. Inside them two
  sections: about 1.5 minutes centred on F, 1.5–2 dB louder, then about 2.5 minutes on D (the
  D and C chords taking turns that the 31–33 minute clip showed), turning in 7–28 s. Calm 2 has
  only the D section. So: ours misses Calm's second section, and then, unlike the original,
  should not come round exactly.
- **Stellar Nurseries travels.** Likeness keeps falling, to 0.18 by 15 minutes, never coming
  back. A new place every 3–6 minutes (15 turns in the hour), each turn taking 20–60 s (one
  186 s): a new tonal centre (D, E, F#, A#, C, G#, F, D, F#…), the leading octave moving from
  the first to the fifth and back, the tuning moving with it (to 45 cents flat at 24–26 min,
  24 flat at 27–29), the level over 17 dB and the brightness from 98 to 559 Hz.

## Step 2: decide the model from what step 1 shows

From the hour measurements: both shapes below are real, and a recipe needs the second. Calm is
two sections taking turns, Stellar a chain of places; both are states joined over tens of
seconds. Slow drift alone would make neither. The first recipe to give states is Calm's own
(its F section, then D and C), the second a travelling one after Stellar.

Two shapes are likely; the measurement decides which, or both:

- **Slow drift of any value.** `recipe-design.md` already says any value can wander; today the
  wanders run over seconds (`wander_over: 10..40 s`). Wanders over minutes on the things the
  long measurement shows moving: which colour notes sound, the register, event density, the
  air's level, brightness. Cheap: the recipe gains a slower clock, nothing new in the voice.
- **States that take turns.** A recipe as a few states (sections), each a variation of the
  recipe (another chord set or key, layers in or out, another density), joined over the
  measured join time, chosen by chance like `change:` chooses chords. This is the Stellar
  shape. It is what the planner already does for chords, one level up.

Pure, as the crate is: "which state, from when, joined how" is decided in `crates/recipe` from
the seed, testable without a device; the voice only follows. The same seed still gives the
same piece, now over an hour.

### Calm's two sections, measured 2026-11-30

Every 5 s through three of the clip's loops (4:20–5:50, 7:50–10:00, 46:00–48:00; the loudest
notes of each 5 s, from a throwaway sketch):

```text
… C  D  C | F  C  F  C  F | Am  D  C  D  C  D  C … D  C | F  C  F  C  F | Am  D  Am  D  Am  D …
            the F section   bridge       the D section            the F section  (later loop)
```

- **The F section: F and C taking turns**, each 10–15 s, for 70–90 s. F is F2 C3 F3 C4 F4
  (F3 holds most of it), C the same C as in the D section (G2 C3 G3 C4, D4 on top). F sounds
  about 2–3 dB over D and C, which is what makes the section 1.5–2 dB louder.
- **The D section: D taking turns with C or with A minor 7**, about 150 s. In the first loops
  D with C, as Calm 2 plays; at 46–48 minutes D with Am7 (A2 E2 E3 C4 G4), 3–4 dB quieter.
  The original varies inside a section too.
- **The joins are chord changes, not crossfades.** D → F always goes D, C, F: the C both
  sections share is the door. F → D always goes F, Am7, D: one Am7 between them, the same
  Am7 the clip and Calm 2 begin on. So a join takes one chord's swell (the turn times
  measured, 7–28 s), and no new fading is needed in the voice.
- **Not exactly the same each time**: the F section 70 s in one loop, 90 s in another; the D
  section's second chord C or Am7. Calm's loop comes round at 0.97 likeness because its
  sections are near alike each time; ours should come round less exactly (0.8–0.9 is a guess
  to check by ear, not a target).

### The plan: sections

A recipe may name **sections**. Each section is a few of the recipe's chords and how they
take turns there; one section plays for a while, then the next begins. Without sections a
recipe plays as now, every draw from the seed unchanged, so every recipe preset and golden
stays bit for bit the same.

```yaml
chords:
  - { name: Am7, notes: [A2, E3, G3, C4], colour: [C5, D5] }
  - { name: D,   notes: [D2, A2, D3, A3, D4], colour: [E4, F4, D5, E5] }
  - { name: C,   notes: [G2, C3, G3, C4], colour: [D4, F4, C5, G5] }
  - { name: F,   notes: [F2, C3, F3, C4, F4], colour: [D4], level: 2.5 }   # D4 shows in the F windows; its high notes to measure
sections:
  - name: D
    begins: Am7                     # its first chord: the bridge in
    change: { Am7: { D: 1 }, D: { C: 0.6, Am7: 0.4 }, C: { D: 1 } }
    lasts: 130..170 s
    ends_after: C                   # it leaves only once C has sounded: C is the door to F
  - name: F
    begins: F
    change: { F: { C: 1 }, C: { F: 1 } }
    lasts: 60..100 s
    ends_after: F                   # F, then the D section's Am7
section_change: { D: { F: 1 }, F: { D: 1 } }   # as `change`: a chance table, or alternate
start: D
```

- **Where it is decided:** `crates/recipe`, inside the `Planner`: it keeps which section
  plays and since when; when the section's drawn `lasts` is over, the next turn after one of
  its `ends_after` chords is the next section's `begins`. `ChordEvent` was unchanged at first
  (the voice needs no section to play a chord); a `section` field joined it when a section
  gained pings of its own (Travelling round 4, below). Allocation-free as now.
- **Checked when resolved**, each error naming its field: a section's chords exist; its
  `change` rows lead only to chords in that section; `begins` and `ends_after` are its own;
  `ends_after` can be reached from `begins` (otherwise the section would never end);
  `section_change` names sections that exist. `change` and `sections` are not both at the top
  level.
- **A chord's own `level`** (dB, 0 when left out), for F's 2–3 dB, in the voice where the
  chord's notes are summed. Only if the F section measures quieter than the clip's
  without it.
- **`hold` and `swell` stay the recipe's**, by chord name as now (F 10..15 s); a section
  does not set its own until a recipe needs it.
- **Seeking** still replays from the start: an hour is about 300 turns, still cheap.

What a travelling recipe (Stellar) will add, not built now (no speculative surface): a
section's own tuning, layers in or out, pings and a pedal of its own, and then `section` on
`ChordEvent` for the voice to follow. Calm's sections are the simplest case and come first.

### Calm 3, and how it is checked

`sources/recipes/calm-3.yaml`: Calm 2 with the F chord and the two sections above, its
pings, swoosh and voice unchanged. Scene `scenes/recipe-calm-3.yaml` as Calm 2's.

1. **Unit tests (crate):** sections come in turn and each lasts within its range plus at most
   one chord; D → F always passes C then F, F → D always F, Am7, D; the same seed gives the
   same hour; a 0.6/0.4 row gives about 60 % over 1000 turns; a recipe without sections draws
   exactly what it drew before (the same `ChordEvent`s as today's planner for a fixed seed);
   each resolve error names its field.
2. **Goldens:** all 26 identical (no preset changes); Calm 3 added as a new golden.
3. **An hour against the hour:** render 60 minutes of Calm 3 on headphones, `analyse
   --long-span`, and `--compare --long-span` against the clip's hour. Expected: likeness
   dips at about 2 minutes and comes back at about 4, but less than the clip's 0.97;
   turns every 1–3 minutes; the F windows 1.5–2 dB over the D windows; the tonal centre
   taking turns F, D.
4. **Pascal listens** to ten minutes from a random point.

### Built 2026-11-30, and what the hour showed

Sections are in `crates/recipe` (`sections.rs`, the `Planner`; `crates/recipe/README.md`);
a chord's own `level` in the voice. 55 crate tests; the no-sections draws pinned against the
planner from before (90 turns, compared exactly); all 26 old goldens identical, Calm 3 two new
ones. Unlike the plan: a section can run over by more than one chord when `ends_after` waits
for a chord its table reaches only by chance; a section's `change` cannot be `alternate` (its
chords have no order); `section_change: alternate` takes the sections in the order written.

**Round 1, one D section mixing C and Am7 at random (0.6/0.4).** Over the hour the shape was
right, but its D section's windows read as A, C or D where the clip's read D every time.
Every 5 s through two more clip loops (5:30–8:30, 21:30–25:40) showed why: the clip's D
section is two halves in order, D with Am7 (three Am7s, about 80 s) and then D with C (three
or four Cs, 90–95 s), and D holds longest (about 15 s). The loop is three parts, 80 + 90 +
70 s = 240 s.

**Round 2, three sections in order** (D with Am7, D with C, F with C; D 13–16 s, Am7 and C
10–13 s). Likeness of note profiles by distance, the hour of each:

| | 30 s | 1 min | 2 min | 4 min | 8 min | 15 min | 30 min | Turns |
|---|---|---|---|---|---|---|---|---|
| Calm (clip) | 0.80 | 0.58 | 0.41 | 0.97 | 0.92 | 0.42 | 0.48 | 27 |
| Calm 3 | 0.67 | 0.53 | 0.42 | 0.70 | 0.69 | 0.42 | 0.52 | 25 |
| Calm 2 (10 min) | 0.77 | — | 0.78 | 0.75 | 0.77 | — | — | 0 |

What it says: Calm 3 now travels the clip's way. It moves away by 2 minutes, comes round at 4
and 8, less exactly than the clip (0.70 against 0.97, as wanted), and it turns as often. F
sounds 3.1 dB over D (the clip 3.3), and C 0.9 (the clip 0.1).

**The gap left is inside the chord, not in the sections.** In 5 s windows over 20 minutes, one
chord leads clearly (its root line over 30 % of the note power) in 221 of the clip's 240
windows and in 63 of ours. The clip's D is mostly D3 (53 % of the power in a D window, ours 38 %),
its Am7 sits 2.2 dB under D (ours level with it), and its changes are clean where ours smear:
Calm 2's swell out of 5–24 s and its five equal notes per chord. So the tonal centre of our
30 s windows still wanders (D 41 of 120, C 29, A 23; the clip D 74, F 38, C 8). This is
Calm 2's voice, shared by Calm 3, and the next thing to close. First the measure: a "chord
clarity" in the analyser (which chord leads each few seconds, by how much, how long a change
takes), so it is set against the clip by numbers, not by trying swells
([[feedback-no-guessing-loops]]).

**Heard by Pascal, 2026-11-30: "close enough".** The point is learning how the dynamics work,
not a perfect clone: "can we remake the similar sounds, the feeling it gives, that's
important". So the chord-clarity gap stays recorded here, not chased. The next recipes are
written from the vocabulary below (new pieces with the same feeling), not copied from
another reference minute by minute.

Then crackle (a click measure in the analyser, then a crackle event kind), then a travelling
recipe after Stellar.

## What generalises: a small vocabulary, not four pieces

Pascal, 2026-11-30: "most important is to learn from it, since these combinations are known in
one way or another to be used a lot; most of the concepts are similar." So the four hours read
as instances of a few moves that ambient music uses all the time, each with a textbook name.
A recipe should be written in these moves, and a new piece recognised as a mix of them, rather
than each reference copied on its own.

1. **One scale holds a stretch together.** Calm's four chords (D, C, Am7, F) are all white-key
   chords: one scale (C major, centred on D); in no 30 s window of the hour do the five
   notes outside it carry more than 0.07 % of the note power. Whatever
   chord sounds, the colour notes and pings fit, which is why chance can choose them.
2. **Open fifths, no thirds.** Calm's D is D A D A D, its C is G C G C: no F♯ or E to say
   major or minor. The colour notes (E4 F4 over D) colour it lightly. Ambiguity keeps a
   chord from pulling anywhere, so it can hold for minutes.
3. **Two chords rocking.** The basic unit of time is a pair taking turns every 10–15 s: D–C
   (a whole step apart: I–♭VII), F–C (a fourth apart: IV–I in C), D–Am7 (I–v). Calm 2's whole
   piece is one pair.
4. **Sections are other pairs from the same scale, joined through a chord they share.** D–C
   becomes F–C through the C both pairs have; F–C returns to D through Am7 (v of D). This is the
   pivot chord of common-chord modulation. Here it is a move to another pair within one scale,
   not to another key, and it is why the joins take one swell and nothing is heard to break.
5. **Travelling: the centre moves by whole steps and major thirds.** Stellar's long-held
   centres over the hour are D, E, C, A♯, F, D, F♯, D, C. 99 of its 120 windows are centred
   on a note of one whole-tone scale (C D E F♯ G♯ A♯), and the three it rests on most, D
   (31 windows), A♯ (26) and F♯ (12), are a major third apart each: an augmented triad. The
   moves between them are whole steps (D→E, C→A♯, D→C) and major thirds (E→C, D→F♯, F♯→D),
   the chromatic-mediant moves of film and space music. The one place outside it, F at
   29–35 min, follows a stretch where the tuning slid 45 cents flat. Each move takes 20–60 s.
6. **Still pieces: one chord for an hour, all life inside the minute.** "It wasn't always
   empty" (E) and "everything you know will fade" (F♯) never move. What lives is the texture:
   colour notes wandering in and out, bells in one, a scatter of crackle in the other.

What it means for the format (built step by step as recipes need it, never ahead of one):
sections (4) are the move Calm needs now; a recipe's own `scale` (1), to check that chords,
colours and pings fit it and later to choose them, comes when a second recipe is written in
the same scale; travelling (5) is sections whose `begins` moves the centre by an interval
drawn from a set (whole step, major third), for the Stellar recipe; texture events (6, crackle)
are a kind of event. A reference measured next (`--long-span`) should be read in these terms
first: its scale, its pairs, its joins, its centre moves, its texture.

Where it leads (Pascal, 2026-11-30, the reason for learning over cloning): **tags that
people combine into their own piece**, rendered as dynamic output. A tag would be one of
these moves (a time shape: still, loop of sections, travelling; a harmony: one scale, open
fifths, pairs a step or a fourth apart, whole-step and major-third travel; a texture:
crackle, stars, air), and a combination of tags a recipe. Not built; what it asks of the work
now is that each move is written so it combines with the others, and named by its concept.
`sources/recipes/travelling.yaml` is the first recipe written that way: a time shape
(travelling) and a harmony (whole-tone ring, I–♭VII pairs) put together, copied from no piece.

### Travelling, measured 2026-11-30 (30 minutes, headphones, seed 1)

| | 30 s | 1 min | 2 min | 4 min | 8 min | 15 min | Turns | Level range | Brightness |
|---|---|---|---|---|---|---|---|---|---|
| Stellar Nurseries (hour) | 0.83 | 0.73 | 0.56 | 0.33 | 0.24 | 0.18 | 15 an hour | 17 dB | 97–558 Hz |
| Travelling (30 min) | 0.69 | 0.60 | 0.52 | 0.28 | 0.21 | 0.13 | 7 in 30 min | 4.9 dB | 141–238 Hz |

It travels as Stellar does, from moves alone: likeness falls with distance and never comes
back, a turn every 2.5–5.5 minutes, each 11–77 s (Stellar's 20–60). The route of seed 1:
D, C, A♯, D/E, G♯, E/D, C/D. What it does not have: Stellar's places differ far more in
level (17 dB against 4.9) and colour (its brightness spans 97–558 Hz, ours 141–238), and its
leading octave moves from the first to the fifth (ours the second to the fourth). The places
of ours differ in key and register, but not in how loud or bright they are. That would need
a section of its own voice (cutoff, brightness), the first per-section setting, if the
places sound too alike when heard.

Round 4, pings per place (Pascal: "not both at the same time; if you use one, then one of
these"): a section may carry its own `pings`, sounding only while it plays, and
`ChordEvent` now carries the `section` it belongs to for the voice to follow. In
`sources/recipes/travelling.yaml` the lighter places D, E, F# ring faint high stars, the darker
G#, A#, C low deep bells (C3-C4, ring 3-6 s, a struck bar's 2.756 mode), none at top level.
Seed 1, first 30 minutes: D, E, G#, F#, E, D, C; the stars played 18 in D, 22 in E, 11 in F#,
the bells 15 in G# and 11 in C, each place only its own register.

Heard by Pascal, 2026-11-30: "the pipe organ sound is pretty strong there; yes it works, but
not sure I can say I love it personally, but I get it." So the travelling works and the timbre
does not. Why it is an organ, from how it is built, not guessed:

- **Octaves and fifths stacked on one root are an organ's registration.** Each chord is
  root, fifth, octave, twelfth, double octave (D2 A2 D3 A3 D4): an organ's 8′, 5⅓′, 4′, 2⅔′
  and 2′ stops all drawn, a mixture, at equal levels.
- **A steady, bright, narrow tone.** Brightness 0.4 and a 700 Hz cutoff keep the harmonics
  up, and 15 cents of chorus is close to a single pipe. Calm's same chords sound like a pad
  because its voice is warmer (400 Hz, brightness 0.3) and wider (27 cents across five voices).
- Calm hides the stacking too: its colour notes and pings sit inside, and its notes wander
  more against each other. Travelling was written for clarity ("more open") and lost that.

For the vocabulary: open fifths need a soft, wide, wandering voice. On a clear, steady one,
the same chord is an organ. A fix follows from that: Calm's voice (warm, wide), and fewer
stacked octaves per chord (root, fifth, octave, with the top in the colour notes).

Caveat: four pieces by two or three artists. The vocabulary is common practice, which is why
it is likely to hold, but each new reference is a test of it, not an instance assumed.

Built 2026-12-05, the places' own voices: a section may carry `voice: { brightness, cutoff,
level }` over the recipe's (a setting left out is the recipe's; `level` is dB added to its
chords'), and a chord keeps its section's voice while it rings, through the join. In
`sources/recipes/travelling.yaml` the lighter places D, E, F# are brighter (0.45-0.5), open
(1200-2000 Hz) and a little softer (-4 to -6 dB); the darker G#, A#, C warmer (0.1-0.15),
closed (220-280 Hz) and fuller (+4 to +5 dB), on Calm 2's wide voice (never past 0.5: not the
organ). Same 30 minutes, headphones, seed 1, 60 windows of 30 s:

| | LAeq | Range | Centroid |
|---|---|---|---|
| Before | 38.0-42.6 dB | 4.5 dB | 101-165 Hz |
| Built | 39.6-49.2 dB | 9.6 dB | 90-198 Hz |
| Stellar Nurseries (hour) | | 17 dB | 97-558 Hz |

The level is where we wanted it (8-12 dB). The centroid is not: it stops near 200 Hz, the
chords' fundamentals (92-165 Hz) carry the energy, and opening the light places' cutoffs from
900-1400 Hz to 1500-3000 Hz moved the highest window only from 195 to 201 Hz. The rest would
be brightness over 0.5 (the organ) or louder colour notes (a recipe setting). Not yet heard.

## Step 3: build, then compare an hour of ours against an hour of theirs

The long measurement from step 1, run on ours: likeness should fall with distance as the
references' does, at their rate, and the joins should take their time. Then Pascal listens to
ten minutes, ideally starting at a random point.

## Folded in: "it wasn't always empty", the measured gap

Colour-matched it was "good enough for now"; the gap measured then: about 7 dB too quiet,
too much below 40 Hz, too much above 12 kHz. Close it in the same round, against the
goldens, before the new long measurement is taken on it.

## A fourth reference: crackle instead of high tones

Pascal, 2026-11-30: spiritual brother Sci-Fi, "everything you know will fade"
(`JuW5WoYrOfk`, 60 min), the same artist as "it wasn't always empty": a similar sound, but
no high tones; instead a crackling in the background, like a record player, which also makes
it move. "These should be put together with care." So: measure it with the others (step 1),
and measure the crackle on its own (the parts split's transients): how many clicks a second,
how loud against the whole and how widely their levels spread, their colour (band), whether
there is a hiss under them, whether the rate drifts over minutes, and whether it is the same
in both ears. A crackle layer is then a kind of event in the recipe (many tiny clicks at a
drifting rate, not notes), set from those numbers, never louder or busier than the original's.

Measured 2026-11-30 (first hour, `--long-span`): like "it wasn't always empty" it does not
change in an hour: F#, likeness 1.00 at every distance, level within 1.7 dB, no turns. A pad
on F#3, G#3, A3 and C#4 over an F#2/F#1 low end (the 46 Hz line holds most of the power). Its
movement is the crackle: the report counts 52–74 onsets a minute, against 2–4 in the others.

The crackle on its own, from a throwaway sketch (two minutes from 10:00: the
signal high-passed at 3 and at 6 kHz, where the music is 45 dB and more under the whole; a click
a peak of the 0.5 ms envelope over its 50 ms running median, merged within 2 ms; to become an
analyser measure before anything is tuned against it):

- **Random, like rain on a roof, not a rhythm**: gaps vary as a Poisson process's do
  (coefficient of variation 1.02–1.04).
- **Many tiny ticks, few clicks**: about 16–21 a second rise 6 dB over the hiss, 3–4 a second
  10 dB, one a second 15 dB, one every 4–5 s 20 dB, almost none 25 dB. Every 5 dB louder,
  about four times rarer.
- **Steady**: the rate of 10 dB clicks per 10 s between 2.1 and 4.7, no trend in two minutes;
  onsets per 30 s window steady across the hour.
- **Dull, not sharp**: a strong click's spectrum is highest at 1–2 kHz and falls about 9 dB an
  octave above (−9 at 2–4 kHz, −18 at 4–8, −27 at 8–16).
- **Each ear its own clicks**: the two ears' signals around a strong click correlate 0.15–0.34
  (1 would be the same click in both), each click to one side by up to 7–10 dB. Not a mono
  record's crackle: a spread of separate ticks.
- **A hiss under it about 50 dB under the whole** (above 3 kHz).

Not sure yet: the report also finds about ten short high notes a minute (E5 to B6, ringing
0.18 s), which may be faint pings or resonant clicks; Pascal hears no high tones. To listen to
in the parts split (`--parts`) before reading anything into it. The clip is YouTube's lossy
audio, which may soften the clicks' tops.

### Built, 2026-12-05: the crackle as a measure and a layer

The sketch is now the analyser's `foreground.clicks` (crates/analysis/src/foreground/clicks.rs,
per ear), and a recipe can have `crackle:` layers, each a stream of Poisson ticks whose levels
fall four times rarer every `rarer` dB, clicked through a filter that peaks at `peak`
(crates/recipe/src/crackle.rs, src/synth/recipe/crackle.rs). The still piece is
`sources/recipes/everything-you-know-will-fade.yaml` (scene
`scenes/recipe-everything-you-know-will-fade.yaml`, a golden): the hour's notes, a pedal on
F#1, two crackle streams placed left and right, a hiss. Measured against the sketch's numbers
(not against the clip, which is not on disk): rates 10.3, 3.3, 0.9, 0.2, 0.0 a second over
6/10/15/20/25 dB, gaps vary 0.96, colour −8.6/−20.1/−26.9 dB, hiss 50.0 dB under. Open: the
ears' clicks are fully independent (0.00 against 0.15–0.34), and a click leans 6 dB to one side
where the original's up to 7–10; the next step is the clip itself through `analyse --compare`.

## Not in this plan

New voices (the wash, the harmonic tone), the app's recipe controls, the timeline mode.
