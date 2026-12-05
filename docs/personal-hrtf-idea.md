# A personal HRTF from a few measured directions

Written 2026-12-05, after reading HRIR-Former (github.com/ShaoHenry/HRIR-Former). An idea kept
for later; nothing is built or downloaded.

## Why

An HRTF is how one person's head and ears filter sound from each direction. Atrium ships one
measured set (`assets/hrtf/default.sofa`, 710 directions), somebody else's ears. With another
person's HRTF, sounds can sit inside the head, front and back get confused, and height is
vague. That works against the thing that matters most (`project_3d_space_is_the_experience`).
A set measured on the listener fixes most of it.

Measuring one normally means hundreds of directions in an anechoic room. HRIR-Former makes a
handful enough.

## The source

- **HRIR-Former**: Xu, Sun, Zhang, Bastine, Samarasinghe, Abhayapala & Li, "HRIR-Former:
  Grid-Free Time-Domain Reconstruction of Head-Related Impulse Responses with a Spatially
  Encoded Transformer", Interspeech 2026, pp. 690–695, doi 10.21437/Interspeech.2026-702;
  arXiv 2603.27998. Project page: shaohenry.github.io/HRIR-Former.
- **Code**: MIT. Evaluation only so far; the training code is "coming soon". PyTorch. The
  checkpoints and the evaluation data are on a Google Drive folder linked from the README.
- **What it does**: a transformer that predicts a person's binaural HRIRs, magnitude and
  phase together in the time domain, for any direction on the sphere ("grid-free"), from 3, 5,
  19 or 100 measured directions (one checkpoint each).
- **Trained on**: the SONICOM HRTF dataset (hundreds of measured subjects), free-field
  compensated HRIRs, without minimum-phase preprocessing. Other datasets may need retraining.
  SONICOM's licence is its own, separate from the code's.
- **It reports**: NMSE (dB), cosine distance, ITD error (µs), ILD error (dB) against the
  measured set.

## What it does not add

Interpolating between directions of a dense set. Atrium already does that well:
`src/pipeline/renderers/binaural/aligned_hrirs.rs` splits each measured response into a
minimum-phase version and a delay, blends the three measured directions around the source,
and puts the blended delay back as the ITD (Wenzel and Foster 1993). A row of the shipped set
left out and predicted from its neighbours came within 2.2 dB RMS (2–16 kHz). HRIR-Former's
gain is at sparse grids; with 710 directions there is little left to win.

## What it would take: measure at our own speakers

Five directions is a number we can measure at home: the five speakers of the 5.1 setup are
five known directions.

1. **In-ear microphones** in the listener's ears (small binaural mics in the ear canal
   entrance; around €100–200).
2. **A sweep from each speaker** in turn (exponential sine sweep, Farina 2000), recorded at
   both ears; deconvolved into one impulse response per speaker and ear.
3. **Cut the room out.** The model was trained on anechoic measurements. In a living room the
   first reflection arrives a few milliseconds after the direct sound, so each response is
   windowed to the direct part (a few ms), which also limits how low it is valid; the low end
   then comes from the bass extension the renderer already has
   (`src/pipeline/renderers/binaural/bass_extension.rs`).
4. **Match the model's input**: the speakers' directions as the model expects them, the
   sample rate and length its checkpoints use, free-field compensation as in its training
   data.
5. **Run the model once, offline**, for the 5-direction checkpoint: every direction of a
   dense grid.
6. **Save as SOFA** and load it in Atrium as the listener's HRTF. Nothing in the engine
   changes; the HRTF is already a file per listener's setup.

## How we would know it is right

- **Against the model's own numbers**: leave one of our five out, predict it from the other
  four (if a 4-direction model exists, or with the 3-direction one), and compare with the
  measured one: NMSE, ITD and ILD error, as the paper reports.
- **Against the shipped set**: the ITD of the personal set should follow the listener's head
  size (Woodworth's formula with a measured head width), the shipped one need not.
- **By ear, with measured help**: localisation of a few placed sources with the personal set
  against the shipped one: front/back confusions and in-head sources counted, not judged on
  the spot.

## Cautions

- **Test tones on the speakers.** A sweep is exactly the harsh tone Pascal's cats dislike
  (`feedback_no_test_tones_on_speakers`). Measure once, quietly, with Pascal's OK, at a time he
  chooses.
- **Research code.** No training code yet, one dataset, checkpoints on a Drive folder.
  Downloading the checkpoints or SONICOM needs Pascal's OK with licence and size named first.
- **Headphone compensation.** A personal HRTF heard through headphones still needs the
  headphones made transparent (see `docs/speaker-trims-and-measured-rooms.md`, the related
  check). The same in-ear mics can measure the headphones too.
- **Head tracking stays as it is**: Sony XM6 and AirPods trackers feed the listener's facing;
  only the HRTF file changes.

## Open

- Several listeners (`project_distributed_listener_rendering`): one personal SOFA each, chosen
  in the app's per-user output settings (`project_output_belongs_to_the_app`).
- A cheaper first step: pick the SONICOM subject whose measured set best matches our five
  measured directions, instead of running a model at all.
- Whether five directions all on the horizon (5.1 has no height) are enough for good height
  cues, or whether one measurement from above is needed.
