//! Running medians and quantiles along time and along frequency, on a power
//! spectrogram stored frame after frame.

use std::ops::Range;

/// The values in a sliding window, kept in order.
struct SortedWindow {
    values: Vec<f32>,
}

impl SortedWindow {
    fn new() -> Self {
        Self { values: Vec::new() }
    }

    fn insert(&mut self, value: f32) {
        let position = self
            .values
            .partition_point(|held| held.total_cmp(&value).is_lt());
        self.values.insert(position, value);
    }

    fn remove(&mut self, value: f32) {
        let position = self
            .values
            .partition_point(|held| held.total_cmp(&value).is_lt());
        self.values.remove(position);
    }

    /// The value of rank `fraction · (count − 1)`, rounded to the nearest rank.
    fn quantile(&self, fraction: f64) -> f32 {
        nearest_rank(&self.values, fraction)
    }
}

/// The value of rank `fraction · (count − 1)` of sorted `values`.
fn nearest_rank(values: &[f32], fraction: f64) -> f32 {
    let rank = (fraction * (values.len() - 1) as f64).round() as usize;
    values[rank]
}

/// Every bin of `power` (`bins` per frame) as its median over the frames
/// within `half` of it, counting only the frames in `inside`: a frame outside
/// takes the median of the nearest frame inside. The frames are shared among
/// `super::worker_count()` threads, each writing its own rows.
pub(super) fn time_medians(
    power: &[f32],
    bins: usize,
    inside: Range<usize>,
    half: usize,
) -> Vec<f32> {
    let frames = power.len() / bins;
    let mut medians = vec![0.0f32; power.len()];
    let chunk_frames = frames.div_ceil(super::worker_count()).max(1);
    std::thread::scope(|scope| {
        for (index, rows) in medians.chunks_mut(chunk_frames * bins).enumerate() {
            let first = index * chunk_frames;
            let frames = first..first + rows.len() / bins;
            let inside = inside.clone();
            scope.spawn(move || time_medians_of_frames(power, bins, inside, half, frames, rows));
        }
    });
    medians
}

/// [`time_medians`] for the frames `frames`, into their rows `rows`. Bin by
/// bin, so the rows a bin's window reads stay in cache for the next bin.
fn time_medians_of_frames(
    power: &[f32],
    bins: usize,
    inside: Range<usize>,
    half: usize,
    frames: Range<usize>,
    rows: &mut [f32],
) {
    let nearest = |frame: usize| frame.clamp(inside.start, inside.end - 1);
    let (first_centre, last_centre) = (nearest(frames.start), nearest(frames.end - 1));
    let read_from = first_centre.saturating_sub(half).max(inside.start);
    let read_to = (last_centre + half + 1).min(inside.end);
    let mut column = vec![0.0f32; read_to - read_from];
    let mut centres = vec![0.0f32; last_centre - first_centre + 1];
    let mut window = SortedWindow::new();
    for bin in 0..bins {
        for (slot, frame) in column.iter_mut().zip(read_from..read_to) {
            *slot = power[frame * bins + bin];
        }
        window.values.clear();
        let (mut low, mut high) = (read_from, read_from);
        for (median, centre) in centres.iter_mut().zip(first_centre..=last_centre) {
            let wanted_high = (centre + half + 1).min(read_to);
            while high < wanted_high {
                window.insert(column[high - read_from]);
                high += 1;
            }
            let wanted_low = centre.saturating_sub(half).max(read_from);
            while low < wanted_low {
                window.remove(column[low - read_from]);
                low += 1;
            }
            *median = window.quantile(0.5);
        }
        for (offset, frame) in frames.clone().enumerate() {
            rows[offset * bins + bin] = centres[nearest(frame) - first_centre];
        }
    }
}

/// What a frequency window does where it reaches DC or Nyquist.
#[derive(Clone, Copy)]
pub(super) enum Ends {
    /// It shrinks to stay centred, so a spectrum falling steadily with
    /// frequency (brown noise) keeps its own level as the window's quantile.
    Shrink,
    /// It reads the bins mirrored about the end.
    Mirror,
}

/// The `fraction` quantile of `row` over the bins within `half` of each bin,
/// into `out`.
pub(super) fn frequency_quantiles(
    row: &[f32],
    half: usize,
    fraction: f64,
    ends: Ends,
    out: &mut [f32],
) {
    let bins = row.len();
    let half = half.min(bins - 1);
    let mirrored = |index: isize| -> f32 {
        let last = bins as isize - 1;
        let index = if index < 0 {
            -index
        } else if index > last {
            2 * last - index
        } else {
            index
        };
        row[index as usize]
    };
    let mut window = SortedWindow::new();
    let half_signed = half as isize;
    for offset in -half_signed..=half_signed {
        window.insert(mirrored(offset));
    }
    let mut scratch = Vec::with_capacity(2 * half + 1);
    for (bin, slot) in out.iter_mut().enumerate() {
        if bin > 0 {
            let centre = bin as isize;
            window.remove(mirrored(centre - half_signed - 1));
            window.insert(mirrored(centre + half_signed));
        }
        let reach = bin.min(bins - 1 - bin);
        *slot = match ends {
            Ends::Shrink if reach < half => {
                scratch.clear();
                scratch.extend_from_slice(&row[bin - reach..=bin + reach]);
                scratch.sort_unstable_by(f32::total_cmp);
                nearest_rank(&scratch, fraction)
            }
            _ => window.quantile(fraction),
        };
    }
}
