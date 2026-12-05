# Visualizers in the player: a plan

Written 2026-12-05. Pascal saw the visualizers in Soumya-Kushwaha/SoundScape and wants to try
some of them in our player to see how they look. Parked to come back to; nothing is built.

## Source

- **github.com/Soumya-Kushwaha/SoundScape** (cloned 2026-12-05, last change January 2025):
  about 20 small Python scripts, one visualizer each, drawn from the microphone with
  matplotlib, PySimpleGUI or Kivy. **No licence file**, so no code is taken: these are
  standard pictures, written our own way from the data we already have.
- The scripts looked at, and what each really draws (some names promise more than the code
  does):

| Script | What it draws |
|---|---|
| `barplot.py` | Spectrum as bars, colour map switchable |
| `Amplitude-Frequency-Visualizer.py`, `Energy-Frequency-Visualizer.py`, `Frequency-Energy-plot.py` | One FFT frame as a line: amplitude or energy against frequency |
| `Power-spectral-density.py` | Welch-averaged power spectral density (`scipy.signal.welch`): a smooth averaged spectrum line. A real measure |
| `Spectrogram.py`, `Intensity-vs-Frequency-and-time.py` | Scrolling spectrogram / heatmap |
| `Real-Time VU Meter.py` | Level meter |
| `Energyenvelope-over-time.py` | Energy envelope as a line over time |
| `Waveform.py` | The raw waveform |
| `Lissajous-Curves-Visualizer.py` | **Not** a real stereo scope: mono input, draws a fixed 5:4 Lissajous figure scaled by the input's peak. The real one plots left against right |
| `Phase-spectrum.py` | FFT phase (`np.angle`) against frequency |
| `Zero-crossing-rate.py` | Zero-crossing rate over time |
| `chromagram.py`, `Chroma-Feature-Visualizer.py` | 12 pitch classes over time (librosa chroma) |
| `Voxel-Grid-Visualizer.py` | Decoration: a grid of cubes that brightens with loudness, one random cube grows |
| `Depth-Perspective-Visualizer.py` | Decoration: particles flying towards the viewer, speed from loudness |
| `Spectral_gating.ipynb`, `PCEN-noise_reduction.ipynb` | Not visualizers (noise reduction notebooks); PCEN was looked at for the cutter and skipped |

## What the player already has

`RunSession` records the engine's live analysis every frame into `session.analysis`
(`AnalysisHistory`, 10 minutes), whichever screen shows (`docs/live-analysis-plan.md`). Each
column (`AnalysisColumn` in `crates/session/src/api.rs`), every 50 ms:

- `spectrum`: 96 bands, log-spaced 20 Hz–20 kHz, 0–255 over a fixed dB SPL range
  (`AnalysisScale`)
- `leq_db`, `laf_db` per channel and overall: A-weighted, calibrated dB SPL
- `onset`: whether something started
- `width`: 1 − IACC, 500 Hz–2 kHz; `ild_db`: right minus left

The editor's Analysis tab draws the spectrogram from it (`editor/Spectrum.kt`, the inferno
colour map shared with the offline picture). The player (`player/NowPlaying.kt`) uses only
telemetry today.

## Batch 1: from what the player already has (app only)

No engine change. Each its own small file under `player/` (or a shared `visualizer/` package
if the editor wants them too).

| Ours | From | Notes |
|---|---|---|
| Spectrum bars | `barplot.py`, Amplitude/Energy-Frequency | The 96 bands as live bars, dB SPL, the shared colour map |
| Averaged spectrum line | `Power-spectral-density.py` | Columns averaged in power over the last few seconds, log axis; noise colours read as slopes (pink −3 dB/oct, brown −6). Later: a reference recording's line beside it, the picture `colour_match` gives as numbers |
| Scrolling spectrogram | `Spectrogram.py`, Intensity-vs-Frequency-and-time | Reuse the editor's `Spectrum.kt` drawing |
| Level meters | `Real-Time VU Meter.py` | Per channel from LAF; the editor has `ChannelMeters.kt` |
| Level over time | `Energyenvelope-over-time.py` | `laf_overall_db` / `leq_overall_db` as a line, onsets as ticks |
| 3D spectrum waterfall | Voxel-Grid, Depth-Perspective (as inspiration) | Instead of their loudness-driven decoration: spectrum rows stepping back into depth, the newest in front. The pretty one |
| Width over time | (ours) | `width` and `ild_db` as lines; the analyser's measure, live |

**In the player:** a "Visualizer" area in Now Playing with a switch between them, so Pascal
can try each and keep the ones he likes. The choice is remembered (`SettingsStore`).

## Batch 2: needs the raw sound (a small engine call first)

| Ours | From | Needs |
|---|---|---|
| Waveform | `Waveform.py` | The last ~50 ms of samples |
| Stereo scope (goniometer) + correlation meter | `Lissajous-Curves-Visualizer.py` (the idea, done properly) | Left and right samples; plotted L against R turned 45° (mono vertical, diffuse a round cloud, a phase problem sideways). Pairs with the analyser's IACC/width |
| Phase spectrum | `Phase-spectrum.py` | Samples, an FFT with phase |
| Zero-crossing rate | `Zero-crossing-rate.py` | Samples (a crude noisiness measure; low priority) |
| Chromagram | `chromagram.py`, Chroma-Feature | Finer frequency detail than 96 bands (under one band per semitone); an FFT on samples, folded to 12 pitch classes. Ties to the key-finding in `docs/stretched-drones-idea.md` |

**Engine side:** something like `Engine::scope(&self) -> Scope { sample_rate, channels,
samples: Vec<f32> }` in `crates/session`: the last few thousand frames per channel, read
from the output tap the live analysis already uses (`AudioScene::render`'s lock-free ring),
so nothing new runs on the audio thread. Then regenerate the Kotlin bindings.

## Open, for when this is picked up

- Which ones Pascal keeps after trying them; the rest can be deleted again.
- Where they live: only the player, or the editor's Analysis tab too.
- Headphones vs speakers: width, ILD and the stereo scope are for two channels; on 5.1 they
  read the L/R pair, as the analysis does today.
- The engine's analysis is polled every frame; check the drawing stays smooth on a phone.
