//! Work spread over the cores of the machine, with the results in the order of the jobs, so that
//! what is made does not depend on how many cores there are or on which thread finished first.

use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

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

/// `count` things in order, cut into runs of at most `run` of them: the jobs for work that is
/// small per thing, such as one row of a grid, where a thread should take many at a time.
pub(crate) fn runs(count: usize, run: usize) -> Vec<Range<usize>> {
    (0..count)
        .step_by(run.max(1))
        .map(|first| first..(first + run.max(1)).min(count))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_results_are_in_the_order_of_the_jobs() {
        let jobs: Vec<u64> = (0..500).collect();
        let squares = in_parallel(&jobs, |job| job * job);
        assert_eq!(
            squares,
            jobs.iter().map(|job| job * job).collect::<Vec<_>>()
        );
        assert!(in_parallel(&[] as &[u64], |job| *job).is_empty());
    }

    #[test]
    fn runs_cover_every_thing_once_and_in_order() {
        assert_eq!(runs(10, 4), vec![0..4, 4..8, 8..10]);
        assert_eq!(runs(8, 4), vec![0..4, 4..8]);
        assert!(runs(0, 4).is_empty());
        assert_eq!(runs(3, 0), vec![0..1, 1..2, 2..3]);
    }
}
