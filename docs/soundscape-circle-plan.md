# The soundscape circle: a plot beside the analyser, its names as tags

Written 2026-12-05. Pascal saw the ISO/TS 12913-3 circumplex in Yuanbo Hou's repos and wants it
as a plot next to the analyser, with the eight quality names used as tags. A plan to come back
to; nothing is built.

## Sources

- **The standard**: ISO/TS 12913-3:2019, *Acoustics: Soundscape, Part 3: Data analysis*. The
  eight perceived affective qualities (PAQs), the circle, and the two projections below come
  from it (and from Axelsson, Nilsson & Berglund 2010, the model it rests on).
- **SoundSCaper** (github.com/Yuanbo2020/SoundSCaper): Hou, Ren, Mitchell, Wang, Kang,
  Belpaeme & Botteldooren, "Soundscape Captioning Using Sound Affective Quality Network and
  Large Language Model", IEEE Transactions on Multimedia 28 (2026) 2186–2200,
  doi 10.1109/TMM.2026.3651023. SoundAQnet predicts the acoustic scene, sound events, the
  eight PAQs and ISOPleasant/ISOEventful from log-mel and ISO 532-1 loudness features; an LLM
  then writes a caption. Reported 8D PAQ error: MSE ≈ 1.14 on the 1–5 scale (about one scale
  step). Its figure 1 (the circle) and figure 9 (radar plots of predictions per scene) are
  what Pascal liked.
- **AI-Soundscape** (github.com/Yuanbo2020/AI-Soundscape): Hou et al., "AI-based soundscape
  analysis: Jointly identifying sound sources and predicting annoyance", JASA 154(5) (2023)
  3145–3157, doi 10.1121/10.0022408.
- **Training data of both**: ARAUS (github.com/ntudsp/araus-dataset-baseline-models), about
  25 000 augmented urban soundscape clips from Singapore rated by listeners; about 53 GB.
- **Licence**: neither Yuanbo2020 repo has a licence file, so no code or model is taken from
  them. The standard's model, names and formulas are what we use.

## The model

Eight qualities at 45° steps, each rated 1 (strongly disagree) to 5 (strongly agree):

| Angle | Quality | Opposite |
|---|---|---|
| 0° | pleasant | annoying (180°) |
| 45° | vibrant | monotonous (225°) |
| 90° | eventful | uneventful (270°) |
| 135° | chaotic | calm (315°) |

Two numbers, each −1 to +1 (ISO/TS 12913-3):

- **ISOPleasant** = [(pleasant − annoying) + cos 45°·(calm − chaotic) + cos 45°·(vibrant −
  monotonous)] ÷ (4 + √32)
- **ISOEventful** = [(eventful − uneventful) + cos 45°·(chaotic − calm) + cos 45°·(vibrant −
  monotonous)] ÷ (4 + √32)

So a soundscape is one point on the circle, and its eight values are a radar shape. A pure
function from eight ratings to the point, unit-tested against the standard's worked numbers.

## Pascal's direction

### 1. The plot beside the analyser

In the editor's Analysis tab (`editor/Analysis.kt`, the lanes under the timeline), a square
panel at the right of the lanes:

- **The circle**: the two axes, the eight names round the edge, the scene's point.
- **Its radar**: the eight values as a shape inside the circle (SoundSCaper's figure 9), so
  two scenes can be told apart at a glance by their outline.
- **Target and measured together**: the scene's target point (from its tags, below) as a
  ring, the current point as a dot; the gap between them is the measure.
- **Over time**: the point moves as the scene plays; a short trail shows where it has been
  (a scene that goes from calm to vibrant at dawn draws that path).

The same picture in the offline `analyse` report, so a render and the live panel agree. The
player can show the radar too, as one of the views in `docs/player-visualizers-plan.md`.

### 2. The names as tags

The eight names are the tag words: `pleasant`, `vibrant`, `eventful`, `chaotic`, `annoying`,
`monotonous`, `uneventful`, `calm`.

- **On a scene (target)**: `mood: [calm, pleasant]` in the scene file, set by the author: what
  the scene is meant to be. The circle turns it into a target region (the octants named).
- **From the measurement (heard)**: the octant the point lands in, and its neighbour if near
  the edge, shown as tags beside the targets: "meant: calm · heard: calm, uneventful".
- **In the library**: scenes filtered and sorted by their tags; "find me something calm".
- **Later, combining**: these are the first standard, shared tag words for the tag vision in
  `project_tags_combine_recipes`: a listener picks "calm + vibrant" and gets a scene or a
  recipe aimed at that point. Not now.

Eight-word rule: only the standard's eight words as mood tags, so a tag always means a place on
the circle. Other descriptive tags (birds, water, night) are a separate kind.

## Where the point comes from

In order; each step usable on its own.

1. **Pascal's ratings (exact, no model).** After listening, a small form: the eight scales,
   1–5, the standard's own method. The app computes the point, draws it, and stores the rating
   with the scene, the date and the output (headphones or speakers). This is the ground truth
   everything else is checked against.
2. **A predictor from the analyser (ours).** From measures we already compute, calibrated in dB
   SPL: loudness and its spread (L10−L90), onsets per minute, the foreground group (struck
   notes, swells), width, the spectrum's tilt. Fitted to Pascal's ratings from step 1, and its
   error reported against them, never shown without that error. Until there are enough
   ratings, it is not shown at all (`feedback_no_guessing_loops`).
3. **A research model as a second opinion (maybe).** SoundAQnet run as an outside tool on our
   offline renders. Only with Pascal's OK: no licence in its repo, a 53 GB dataset or Drive
   checkpoints, and it was trained on city scenes, so its judgement of pure nature scenes is
   itself something to measure.

## Also from the repos (added 2026-12-05)

Pascal found these specification parts worth keeping. All are facts and methods from the
papers and their published material, cited, not code.

### What sounds do to the ratings, measured on listeners

SoundSCaper's `Figure/vertical_layout.PNG`, part (b): Spearman's r between whether a sound
type is present in a clip (the authors' annotated labels) and the listeners' ratings, over the
ARAUS test set. The values that matter for nature scenes:

| Sound present | Pleasant | Eventful | Chaotic | Vibrant | Uneventful | Calm | Annoying | Monotonous |
|---|---|---|---|---|---|---|---|---|
| Bird | +0.12 | 0.00 | −0.06 | +0.08 | −0.01 | +0.11 | −0.09 | −0.06 |
| Animal | +0.05 | +0.03 | −0.03 | +0.06 | −0.03 | +0.03 | −0.03 | −0.05 |
| Wind | −0.09 | +0.06 | +0.07 | +0.03 | −0.06 | −0.11 | +0.06 | −0.04 |
| Water | −0.05 | +0.02 | +0.03 | 0.00 | −0.02 | −0.05 | 0.00 | 0.00 |
| Natural sounds | −0.05 | +0.04 | +0.03 | +0.01 | −0.04 | −0.06 | −0.01 | −0.01 |
| Outside (rural/natural) | +0.10 | +0.04 | −0.05 | +0.10 | −0.04 | +0.08 | −0.08 | −0.07 |
| Background | −0.03 | −0.04 | 0.00 | −0.04 | +0.04 | 0.00 | −0.03 | +0.07 |
| Noise | −0.08 | −0.07 | +0.02 | −0.10 | +0.06 | −0.04 | +0.01 | +0.10 |
| Silence | +0.14 | −0.14 | −0.15 | −0.08 | +0.13 | +0.17 | −0.15 | +0.04 |
| Speech / human sounds | +0.06 | +0.20 | +0.02 | +0.20 | −0.19 | −0.03 | −0.07 | −0.17 |
| Music | −0.04 | +0.20 | +0.12 | +0.16 | −0.18 | −0.12 | +0.09 | −0.16 |
| Vehicle | −0.18 | +0.10 | +0.17 | +0.02 | −0.07 | −0.21 | +0.16 | −0.04 |
| Traffic | −0.04 | +0.08 | +0.06 | +0.08 | −0.09 | −0.07 | 0.00 | −0.07 |

(Read from the figure; most are significant at p < 0.001 given the test set's size.)

What it says, with care:

- **Small effects.** No |r| above 0.21. A sound's presence shifts the ratings a little; the
  rest is how loud, how often, and in what company.
- **Birds and silence move a scene towards pleasant and calm**; silence most of all (calm
  +0.17). Rests between phrases are not empty: they are part of what makes a place calm
  (`project_aliveness_priority`, the gaps in the repertoires).
- **Wind leans slightly unpleasant and chaotic**, water is neutral, "natural sounds" as a
  label slightly negative. In ARAUS these are often added maskers in city scenes, so this is a
  city listener's judgement, not a meadow's. Our own ratings decide for our scenes.
- **Voices and music make a place eventful** (+0.20), not pleasant.
- **Part (a) is the model's own predictions** and shows effects two to three times larger
  (vehicle pleasant −0.40 against −0.18, speech eventful +0.66 against +0.20): the model
  exaggerates. Use part (b).

Use: starting expectations for a scene's target and for the predictor's inputs (does a scene
have birds, silences, wind), checked against Pascal's ratings, never used as a rating.

### The listening test, as they ran it

`Human_assessment/` in SoundSCaper: the call for participants, the instructions for
participants, the questionnaire in a local (Excel) and an online (Google) version, the 60
assessment clips, and the analysis of 16 experts' answers. It is a worked example of the
standard's method; the rating form (step 1 above) follows its wording and order instead of
inventing one: the eight qualities as statements ("The soundscape is calm"), each with the
five answers strongly disagree to strongly agree.

### Words from the measurements

SoundSCaper's caption recipe (`LLM_GPT_soundscape_caption.py`):

1. Keep the sound types likely present: a threshold of 0.4 on their probability, lowered to
   0.3 or 0.2 if nothing reaches it; most likely first.
2. Turn each of the eight values into an answer: ≤ 1.5 strongly disagree, ≤ 2.5 disagree,
   ≤ 3.5 neutral, ≤ 4.5 agree, above that strongly agree.
3. Drop the neutral ones (keep the first if all are neutral).
4. Ask an LLM for a short plain description of the place and how it feels, naming only the
   sounds given, no numbers.

Result, for a park clip: "In this park, you are surrounded by the soothing sounds of birds
chirping, gentle human activities, and distant speech… a peaceful atmosphere, making you feel
calm and content." Their figure (`task_differences_2025_ok.png`) shows what it adds over a
plain list of sounds: how the place feels.

For us the inputs need no model: the scene knows its entities (what sounds are in it) and the
circle knows its point. A one-line description per scene for the library and the report,
written from those. Whether an LLM writes it or a template does is open.

### The graphs: scatter, density, margins, radar

SoundSCaper's figures 9–11 (`Figure/1_distribution_3_scenes.png`, `2_density_*.png`,
`3_density_margin_plot.PNG`, `4_radar_*.png`, `5_radar_3_scenes.png`). Pascal wants the
scatter kind as well as the circle. What each shows, and what it would show for us:

**The scatter plot** (figure 10). A square from −1 to +1 on both axes: ISOPleasant across,
ISOEventful up. Dashed axes through the centre and the two diagonals, so the eight octants
read as in the circle, with the eight names placed in them (the four diagonal ones in small
italics at ±0.5). One dot per clip, coloured by scene type (park blue, street traffic orange,
public square green), slightly transparent so dense places look dense.

In their data the three scenes overlap a lot but each has its own centre: parks reach down
into calm (to about −0.75 eventful), streets sit left of centre towards annoying and chaotic,
public squares reach up into vibrant. That spread is the point of the picture: one scene type
is a cloud, not a dot.

For us, one dot per window of a scene (for example every 30 s of an hour's render, or every
column window live), coloured by the scene's own colour. Several scenes on one plot compare
them: the meadow, the stream and the storm as three clouds.

**Density contours** (figures 10 and 11). A filled outline round where most of a scene's dots
fall, in the scene's colour and semi-transparent, so overlapping scenes stay readable. Their
plot draws one per scene over the dots. For us: the outline of where a scene lives on the
circle; a calm scene's outline should sit inside calm, an alive one should be wider. The
target from the scene's mood tags drawn as a ring on top.

**Marginal distributions** (figure 11). Along the top edge, one smooth density curve per scene
of its ISOPleasant values; along the right edge, the same for ISOEventful. They show at a
glance which scene is more pleasant (curve further right) or more eventful (higher), and how
spread it is, without reading the cloud. For us they go on the same plot's edges.

**Radar** (figure 9). Per scene, the mean of its eight values as a shape on eight spokes, one
plot per scene type and one with all three overlaid. For us: per scene, and overlaid to
compare two versions of one scene (before and after a change).

**Where they go.**

| Graph | Analyser panel (live) | `analyse` report | Library |
|---|---|---|---|
| Circle + current dot + target ring | yes | — | — |
| Scatter of the last minutes' windows | yes, with a trail | — | — |
| Scatter + density + margins over the whole render | — | yes | — |
| All scenes on one scatter, one cloud each | — | — | yes: where each scene lives |
| Radar | yes | yes | per scene card |

**Where the dots come from**: the same three steps as the point (above). With only Pascal's
ratings there is one dot per rating, so the scatter shows his ratings over time (a scene rated
several times, on headphones and on speakers, as separate colours or shapes). Windowed dots
over a render need the predictor (step 2) and carry its error.

Drawn with Compose in the app and with the analyser's own picture code for the report
(`crates/analysis`, which already draws the spectrogram picture), so both read alike.

## How we would know it is right

- The projection: the standard's formulas give ISOPleasant = +1, ISOEventful = 0 for pleasant,
  calm and vibrant 5, annoying, chaotic and monotonous 1, eventful and uneventful 3 (and
  ISOPleasant = 4 ÷ (4 + √32) ≈ 0.41 for pleasant 5, annoying 1, all others 3); all 3s give
  the centre; and each quality alone at 5 with its opposite at 1 lands on its own angle.
- The picture: a scene tagged `calm` that Pascal rates calm draws its dot inside the calm
  octant, ring and dot together.
- The predictor: its error against held-out ratings, in scale steps, beside the plot.

## Open

- Where exactly in the Analysis tab: a fixed square at the right, or a third tab.
- One target per scene, or one per section of a timeline scene (dawn calm, then vibrant).
- Speakers and headphones may be rated differently; keep ratings per output.
- Whether several listeners' ratings are averaged (the standard averages a group).
