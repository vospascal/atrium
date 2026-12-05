# A sound map of our scenes, and ecoacoustic indices

Written 2026-12-05, after reading SoundScapeExplorer. A plan to come back to; nothing is built
or installed.

## Source

- **SoundScapeExplorer** (github.com/sound-scape-explorer/sound-scape-explorer, docs at
  sound-scape-explorer.github.io): MIT, version 14.1 (May 2026), maintained. A research app for
  long recording campaigns (weeks at a reef or a forest): Python processing (`processing/`),
  an Electron/Vue front end (`front/`, `visualisation/`), an example campaign
  (`examples/campaigns/coral-reef-light`).
- **Its index maths** comes from **scikit-maad** 1.4.3 (BSD-3), the reference implementation
  of the ecoacoustic indices below.
- **Its maps** use **umap-learn** (UMAP) or PCA, and HDBSCAN for clusters.

## What it does

1. **Cuts every recording into windows** and measures each one.
2. **Measures, three kinds** (`processing/processing/extractors/`):
   - **Ecoacoustic indices** (`ExtractorType.ACOUSTICS`): ACI, ADI, BI, NDSI, Ht, Hf, MED, Leq,
     Leq percentiles, Leq difference. Defined below.
   - **Low-level** (`LOW_LEVEL`): spectrum, spectrogram (lin/log/mel scale, Hann/Hamming/
     Blackman-Harris window), MFCC, modulation power spectrum (MPS).
   - **Neural embeddings** (`NEURAL`): BirdNET, Perch, SurfPerch (reefs), YAMNet, VGGish, a
     music classifier. Each turns a window into a vector in which similar sounds lie close.
3. **Aggregates and reduces**: per window, the chosen measures joined; UMAP or PCA down to 2D
   or 3D (`reducers/`); HDBSCAN (EOM or leaf) finds clusters on its own (`AutoclusterImpl`).
4. **Shows** (`front/src/draggables/`, `front/src/components/`):
   - **3D scatter**: one dot per window, coloured by tag (site, hour, any label); click a dot
     to hear it and see its spectrogram.
   - **Temporal**: an index over time; **candles** (per-period spread of a value);
     **calendar**; **timeline** with an overview.
   - **Trajectories** (`trajectories/SingleTrajectory.py`): a group's mean path through the
     map over time (a place's daily cycle as a loop).
   - **Relative trajectories**: distance from a reference over time, with deciles.
   - **Heatmaps** of metrics between tag groups.
5. **Compares groups** (`metrics/`): mean and standard deviation, mean spreading, silhouette,
   contingency, and **overlap** (how much two groups' clouds overlap).

## The ecoacoustic indices (from scikit-maad and the papers it cites)

| Index | What it measures | Reading |
|---|---|---|
| **ACI**, acoustic complexity (Pieretti, Farina & Morri 2011) | Per frequency band, the summed absolute change of intensity between adjacent time frames, over the band's total; summed over bands | Bird song, which changes fast, scores high; steady noise (traffic, wind hum) low |
| **BI**, bioacoustic index (Boelman et al. 2007) | Area of the mean spectrum in dB above its minimum, in the bird band (about 2–8 kHz) | More bird energy, higher |
| **NDSI**, normalized difference soundscape index (Kasten et al. 2012) | (biophony − anthrophony) ÷ (biophony + anthrophony), power in 2–8 kHz against 1–2 kHz | +1 all nature, −1 all human-made |
| **ADI**, acoustic diversity (Villanueva-Rivera et al. 2011) | Shannon (or Simpson) diversity of the share of bands above a threshold | Sound spread over many bands, higher |
| **Ht**, temporal entropy (Sueur et al. 2008) | Entropy of the amplitude envelope | 1 flat, steady; low when energy comes in a few bursts |
| **Hf**, spectral entropy (Sueur et al. 2008) | Entropy of the mean spectrum | 1 flat spectrum (noise), low when tonal |
| **MED** | Median of the amplitude envelope | A robust level |
| **Leq, percentiles, difference** | Equivalent level, Lxx, and their differences | Background against events (our analyser has these already) |

Caveat: these indices are widely used and widely debated. They depend on the site, the
recorder and the band limits, and none is a verdict on its own. Use them to compare like with
like (our render against a real recording of the same kind of place), not as a score.

## What it would give Atrium

### 1. "Does ours sound like the real thing?", over a whole hour

Put an hour of our render and an hour of a real field recording of the same kind of place in
one map. Each becomes a cloud of dots. If the clouds overlap, ours sounds alike by these
measures; the **overlap** metric gives the number. Our `compare` (`docs/compare-plan.md`) checks
one file against one file in summary measures; this compares how a scene *varies* across an
hour, which is what aliveness is (`project_aliveness_priority`).

### 2. A scene's path over time

A trajectory through the map: a dawn scene should travel as the birds wake; a scene that
loops or repeats sits in one place or traces the same small circle. "Never repetitive" made
visible, and measurable as how far the path wanders and how often it returns.

### 3. Ecoacoustic indices in our analyser

ACI, BI, NDSI, ADI, Ht and Hf are well defined and cheap. Written in Rust in
`crates/analysis` from scikit-maad's published definitions (BSD-3, so its code may also be read
and ported with its licence kept), one file per index as the crate layout asks, each with the
paper it comes from. In the `analyse` report beside the existing measures, live in the
Analysis tab where cheap enough. They are natural inputs for the soundscape-circle predictor
(`docs/soundscape-circle-plan.md`): bird energy and quiet gaps lean calm.

### 4. Graphs

The 3D map, trajectories and candles join the graphs in `docs/soundscape-circle-plan.md` and
`docs/player-visualizers-plan.md`: a library map with every scene as a cloud, and a scene's
trail over an hour.

## Order

1. **Try the app itself, no code.** Install SoundScapeExplorer, run it on a folder with a few
   of our offline renders (an hour each, rendered with `atrium-cli`) and a few reference field
   recordings of the same places. See whether the clouds and paths tell us anything. Needs
   Pascal's OK to install, and reference recordings whose licences allow it.
2. **The indices in `crates/analysis`**, if step 1 shows they separate ours from the real
   thing in a useful way.
3. **Our own map**, in the analyser report and the app, only if the app proves the idea: the
   embedding (or our own measures) per window, reduced to 2D/3D, coloured by scene, with the
   overlap number.

## How we would know it is right

- Each index against scikit-maad's output on the same file, to a stated tolerance; and against
  its paper's definition on synthetic signals (white noise: Hf near 1, ACI low; a steady sine:
  Hf low; noise only in 1–2 kHz: NDSI −1; only in 2–8 kHz: +1).
- The map: two halves of one real recording overlap almost entirely; a real meadow and a city
  street barely overlap. Our render is then judged between those two.

## Licences

- SoundScapeExplorer: MIT. scikit-maad: BSD-3. umap-learn: BSD-3. HDBSCAN: BSD-3.
- The models carry their own: Perch, YAMNet and VGGish Apache 2.0; **BirdNET CC BY-NC-SA
  (non-commercial)**. Any download needs Pascal's OK with licence and size first.

## Open

- Which embedding speaks best for our nature scenes: BirdNET and Perch are bird-trained, YAMNet
  and VGGish general.
- Window length: their default against our 50 ms analysis columns; probably seconds for the
  map, as theirs.
- Which reference recordings, under which licence, for each of our places.
