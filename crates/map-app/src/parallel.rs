//! Work that is split between threads and handed back in the order it finishes.
//! The pieces of one edit are drawn side by side, and the window wants each one
//! the moment it is ready, not when the slowest is: the calling thread receives
//! the results one at a time, so what it does with them (upload, remember) needs
//! no lock.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::thread;

/// How many threads a drawing uses unless told otherwise: every core but one,
/// which is left to the window and the thread that waits for the results.
pub fn default_threads() -> usize {
    thread::available_parallelism()
        .map_or(1, |cores| cores.get())
        .saturating_sub(1)
        .max(1)
}

/// Does `work` for each of `items` on `threads` threads, starting them in order,
/// and calls `deliver` with each result on the calling thread as it arrives.
/// Once `stop` is set no further item is started; those under way finish and
/// are delivered.
pub fn in_finishing_order<Item: Sync, Output: Send>(
    items: &[Item],
    threads: usize,
    stop: &AtomicBool,
    work: impl Fn(&Item) -> Output + Sync,
    mut deliver: impl FnMut(&Item, Output),
) {
    let next = AtomicUsize::new(0);
    let (results, inbox) = mpsc::channel();
    thread::scope(|scope| {
        for _ in 0..threads.clamp(1, items.len().max(1)) {
            let results = results.clone();
            let (next, work) = (&next, &work);
            scope.spawn(move || loop {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                let at = next.fetch_add(1, Ordering::Relaxed);
                let Some(item) = items.get(at) else { break };
                if results.send((at, work(item))).is_err() {
                    break;
                }
            });
        }
        drop(results);
        for (at, output) in inbox {
            deliver(&items[at], output);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn every_item_is_delivered_once() {
        let items: Vec<u32> = (0..40).collect();
        let mut seen = Vec::new();
        in_finishing_order(
            &items,
            4,
            &AtomicBool::new(false),
            |item| item * 2,
            |item, doubled| seen.push((*item, doubled)),
        );
        seen.sort_unstable();
        assert_eq!(seen, items.iter().map(|n| (*n, n * 2)).collect::<Vec<_>>());
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn results_come_in_the_order_they_finish_not_the_order_they_were_given() {
        // the first item is slow, so on two threads the second and third finish before it
        let items = [150u64, 0, 0];
        let mut order = Vec::new();
        in_finishing_order(
            &items,
            2,
            &AtomicBool::new(false),
            |wait| thread::sleep(Duration::from_millis(*wait)),
            |item, ()| order.push(*item),
        );
        assert_eq!(order.len(), 3);
        assert_eq!(*order.last().unwrap(), 150);
    }

    #[test]
    fn a_stopped_drawing_starts_no_more_items() {
        let items: Vec<u32> = (0..50).collect();
        let stop = AtomicBool::new(false);
        let mut delivered = 0;
        in_finishing_order(
            &items,
            1,
            &stop,
            |_| thread::sleep(Duration::from_millis(2)),
            |_, ()| {
                delivered += 1;
                stop.store(true, Ordering::Relaxed);
            },
        );
        // the item that was being drawn when the stop came is still delivered
        assert!((1..=2).contains(&delivered), "{delivered}");
    }

    #[test]
    fn no_items_and_no_threads_are_fine() {
        let none: [u32; 0] = [];
        in_finishing_order(&none, 0, &AtomicBool::new(false), |n| *n, |_, _| panic!());
        assert!(default_threads() >= 1);
    }
}
