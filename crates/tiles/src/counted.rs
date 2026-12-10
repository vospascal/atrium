//! How many bytes the generator holds, for the measurement that asks where the memory goes
//! (`steps::tests::the_steps_of_a_start_map_as_it_grows` with `ATRIUM_TILES_MEMORY=1`). It is
//! in the tests' program alone: the library a program links has the allocator that program chose.
//!
//! Every allocation of the tests goes through `Counted`, which hands it to the system and, while
//! the counting is on, adds its size to what is held and notes the most that was held. The count
//! is off until a test turns it on, so the other tests and the times of the steps pay one read of
//! a flag an allocation and no more.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed};
use std::sync::Mutex;

/// The system's allocator, counted while the counting is on.
pub(crate) struct Counted;

static ON: AtomicBool = AtomicBool::new(false);
/// The bytes held now, of what was taken since the counting was turned on.
static HELD: AtomicIsize = AtomicIsize::new(0);
/// The most that was held since the last `noted`.
static MOST: AtomicIsize = AtomicIsize::new(0);
/// What was held after each step and the most during it, in the order the steps ran.
static STEPS: Mutex<Vec<Step>> = Mutex::new(Vec::new());

/// A step of a making, with the bytes held when it was done and the most held while it ran.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Step {
    pub(crate) name: &'static str,
    pub(crate) held: isize,
    pub(crate) most: isize,
    /// What the system says the program has in memory when the step is done, in bytes: more
    /// than is held, by what was given back to the allocator and not by it to the system.
    pub(crate) resident: isize,
}

/// What the system says this program has in memory now, in bytes (`ps`), or 0 if it does not say.
pub(crate) fn resident() -> isize {
    std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .ok()
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .and_then(|kilobytes| kilobytes.trim().parse::<isize>().ok())
        .map_or(0, |kilobytes| kilobytes * 1024)
}

fn taken(size: usize) {
    if ON.load(Relaxed) {
        let held = HELD.fetch_add(size as isize, Relaxed) + size as isize;
        MOST.fetch_max(held, Relaxed);
    }
}

fn given_back(size: usize) {
    if ON.load(Relaxed) {
        HELD.fetch_sub(size as isize, Relaxed);
    }
}

// SAFETY: every call is handed to the system's allocator unchanged; the counting touches
// atomics alone and allocates nothing.
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        taken(layout.size());
        System.alloc(layout)
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        taken(layout.size());
        System.alloc_zeroed(layout)
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        given_back(layout.size());
        System.dealloc(pointer, layout);
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        taken(new_size);
        given_back(layout.size());
        System.realloc(pointer, layout, new_size)
    }
}

/// Turns the counting on, from nothing held.
pub(crate) fn counting() {
    HELD.store(0, Relaxed);
    MOST.store(0, Relaxed);
    STEPS.lock().expect("no step panicked").clear();
    ON.store(true, Relaxed);
}

/// The bytes held now.
pub(crate) fn held() -> isize {
    HELD.load(Relaxed)
}

/// A making starts: the most held is counted from here.
pub(crate) fn started() {
    if ON.load(Relaxed) {
        MOST.store(HELD.load(Relaxed), Relaxed);
    }
}

/// The step `name` is done: what is held now and the most since the step before are kept.
pub(crate) fn noted(name: &'static str) {
    if ON.load(Relaxed) {
        let held = HELD.load(Relaxed);
        let most = MOST.swap(held, Relaxed);
        let resident = resident();
        // Asking the system held a little for a moment: the next step's most starts after it.
        MOST.store(HELD.load(Relaxed), Relaxed);
        STEPS.lock().expect("no step panicked").push(Step {
            name,
            held,
            most,
            resident,
        });
    }
}

/// The steps noted since the last asking, in the order they ran.
pub(crate) fn steps() -> Vec<Step> {
    std::mem::take(&mut *STEPS.lock().expect("no step panicked"))
}
