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

The crackle on its own, from a sketch (`scratchpad/crackle.py`, two minutes from 10:00: the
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

## Not in this plan

New voices (the wash, the harmonic tone), the app's recipe controls, the timeline mode.
