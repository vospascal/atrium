//! What several tests read, made once. Laying a map out takes seconds in a debug
//! build, so a test that needs a layout asks here, and the first to ask makes it
//! for all of them: `laid_out` and `modelled` for a map written in the text form
//! and a seed, and `started_layouts` for the start maps the properties of a
//! layout are checked on. Only the tests build this module.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use crate::model::Model;
use crate::{Layout, Start, TileMap};

/// Things made once for a key, each made by the first thread to ask and waited for by the others.
struct Memo<T: 'static> {
    cells: Mutex<BTreeMap<(&'static str, u64), &'static OnceLock<T>>>,
}

impl<T> Memo<T> {
    const fn new() -> Memo<T> {
        Memo {
            cells: Mutex::new(BTreeMap::new()),
        }
    }

    fn get(&self, text: &'static str, seed: u64, make: impl FnOnce() -> T) -> &'static T {
        // The lock is held only to find the cell, so that different maps are made at the same time.
        let cell = *self
            .cells
            .lock()
            .expect("a test panicked while it held the lock")
            .entry((text, seed))
            .or_insert_with(|| Box::leak(Box::new(OnceLock::new())));
        cell.get_or_init(make)
    }
}

static LAYOUTS: Memo<Layout> = Memo::new();
static MODELS: Memo<Model> = Memo::new();

/// The layout of the map `text` writes, at `seed`.
pub(crate) fn laid_out(text: &'static str, seed: u64) -> &'static Layout {
    laid_out_by(text, seed, || {
        Layout::new(&TileMap::parse(text).expect("a map that reads"), seed)
    })
}

/// The 3D model of `laid_out(text, seed)`.
pub(crate) fn modelled(text: &'static str, seed: u64) -> &'static Model {
    MODELS.get(text, seed, || Model::new(laid_out(text, seed)))
}

/// The layout `make` makes, made once for the name `key` (a map that is not written as text, such as
/// an arranged one, is named for what it is) and the seed.
pub(crate) fn laid_out_by(
    key: &'static str,
    seed: u64,
    make: impl FnOnce() -> Layout,
) -> &'static Layout {
    LAYOUTS.get(key, seed, make)
}

/// The model of `laid_out_by(key, seed, make)`.
pub(crate) fn modelled_by(
    key: &'static str,
    seed: u64,
    make: impl FnOnce() -> Layout,
) -> &'static Model {
    MODELS.get(key, seed, || Model::new(laid_out_by(key, seed, make)))
}

/// The layouts of the map `text` writes at every seed of `seeds`, each made once and the ones not made
/// yet at the same time, in the order of the seeds.
pub(crate) fn laid_out_seeds(
    text: &'static str,
    seeds: std::ops::RangeInclusive<u64>,
) -> Vec<&'static Layout> {
    laid_out_by_seeds(text, seeds, |seed| {
        Layout::new(&TileMap::parse(text).expect("a map that reads"), seed)
    })
}

/// The layouts `make` makes at every seed of `seeds`, made once for the name `key` and the seed,
/// the ones not made yet at the same time, in the order of the seeds.
pub(crate) fn laid_out_by_seeds(
    key: &'static str,
    seeds: std::ops::RangeInclusive<u64>,
    make: impl Fn(u64) -> Layout + Sync,
) -> Vec<&'static Layout> {
    let seeds: Vec<u64> = seeds.collect();
    in_parallel(&seeds, |seed| laid_out_by(key, *seed, || make(*seed)))
}

/// The sizes of the start maps the layout is checked on, and how many seeds of each.
pub(crate) const START_SIZES: [(usize, usize); 3] = [(20, 16), (30, 26), (44, 36)];
pub(crate) const START_SEEDS: u64 = 12;

/// A start map and its layout.
pub(crate) struct StartedLayout {
    pub(crate) columns: usize,
    pub(crate) rows: usize,
    pub(crate) seed: u64,
    pub(crate) map: TileMap,
    pub(crate) layout: Layout,
}

/// Runs `work` on every job, on as many threads as there are cores, and gives the results in the
/// order of the jobs. The jobs that cost most should come first, so that the last one taken is small.
pub(crate) fn in_parallel<J: Sync, R: Send>(jobs: &[J], work: impl Fn(&J) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let results: Mutex<BTreeMap<usize, R>> = Mutex::new(BTreeMap::new());
    let threads = std::thread::available_parallelism().map_or(2, |threads| threads.get());
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| loop {
                let index = next.fetch_add(1, Ordering::Relaxed);
                let Some(job) = jobs.get(index) else { break };
                let result = work(job);
                results
                    .lock()
                    .expect("no thread panicked")
                    .insert(index, result);
            });
        }
    });
    results
        .into_inner()
        .expect("no thread panicked")
        .into_values()
        .collect()
}

/// The seeds 1 to `START_SEEDS` of every size in `START_SIZES`, laid out once, at the same time:
/// the layout of a 44 by 36 map takes several seconds in a debug build. Sizes in the order of
/// `START_SIZES`, seeds in order.
pub(crate) fn started_layouts() -> &'static [StartedLayout] {
    static LAID: OnceLock<Vec<StartedLayout>> = OnceLock::new();
    LAID.get_or_init(|| {
        // The largest first.
        let jobs: Vec<(usize, usize, u64)> = START_SIZES
            .iter()
            .rev()
            .flat_map(|(columns, rows)| (1..=START_SEEDS).map(|seed| (*columns, *rows, seed)))
            .collect();
        let mut laid = in_parallel(&jobs, |(columns, rows, seed)| {
            let start = Start::new(*columns, *rows).expect("a size a start map can be");
            let map = TileMap::started(&start, *seed);
            let layout = Layout::new(&map, *seed);
            StartedLayout {
                columns: *columns,
                rows: *rows,
                seed: *seed,
                map,
                layout,
            }
        });
        laid.sort_by_key(|started| (started.columns * started.rows, started.seed));
        laid
    })
}
