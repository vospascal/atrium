//! A slot that always holds the newest value its writer made: a triple buffer.
//!
//! The audio thread overwrites it as often as it likes and a reader on
//! another thread takes whatever is newest, whenever it asks, however long
//! since it last did. Nothing queues: a value the reader never saw is simply
//! replaced, and a reader that comes back after an hour reads the value of
//! now, not the first one that fitted in a ring. Neither end ever waits for
//! the other, and neither allocates once the slot exists.
//!
//! Three buffers: the writer's, the reader's and one between them. Each end
//! owns the index of its own buffer and the one atomic holds the index of the
//! middle one, with a flag saying whether the writer put a value there since
//! the reader last took one. Publishing swaps the writer's buffer with the
//! middle; reading, when the flag is set, swaps the reader's with the middle.
//! A buffer is only ever touched by the end that owns its index, so the
//! atomic's acquire/release swaps are all the ordering that is needed. This is
//! the one `unsafe` in the engine's transport; the only other way to share a
//! `Copy` frame this size without locking is a seqlock, whose torn reads are
//! undefined behaviour in Rust.

use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;

/// Set in the middle cell while it holds a value the reader has not taken.
const FRESH: u8 = 0b100;
/// The bits of the middle cell that are a buffer's index.
const INDEX: u8 = 0b011;

struct Shared<T> {
    buffers: [UnsafeCell<T>; 3],
    /// The middle buffer's index, with [`FRESH`] if it holds a new value.
    middle: AtomicU8,
}

// SAFETY: a buffer is only reached through the index its end owns, and the
// ends exchange indices with acquire/release swaps of `middle`, so no two
// threads touch one buffer at once. A value moves between threads, hence `Send`.
unsafe impl<T: Send> Sync for Shared<T> {}

/// The writing end: the audio thread's.
pub struct Publisher<T> {
    shared: Arc<Shared<T>>,
    /// The buffer this end owns and writes next.
    back: u8,
}

/// The reading end.
pub struct Reader<T> {
    shared: Arc<Shared<T>>,
    /// The buffer this end owns and reads.
    front: u8,
    /// Whether any value has reached the front buffer yet.
    has_value: bool,
}

/// A slot, with its writing end and its reading end. `initial` fills the
/// buffers until the first value is published; the reader reports nothing
/// until then.
pub fn newest_value<T: Copy>(initial: T) -> (Publisher<T>, Reader<T>) {
    let shared = Arc::new(Shared {
        buffers: [
            UnsafeCell::new(initial),
            UnsafeCell::new(initial),
            UnsafeCell::new(initial),
        ],
        middle: AtomicU8::new(1),
    });
    (
        Publisher {
            shared: shared.clone(),
            back: 0,
        },
        Reader {
            shared,
            front: 2,
            has_value: false,
        },
    )
}

impl<T: Copy> Publisher<T> {
    /// Make `value` the newest, replacing any the reader has not taken.
    /// Wait-free and allocation-free.
    pub fn publish(&mut self, value: T) {
        // SAFETY: `back` is this end's buffer; the reader cannot reach it.
        unsafe { *self.shared.buffers[self.back as usize].get() = value };
        let displaced = self.shared.middle.swap(self.back | FRESH, Ordering::AcqRel);
        self.back = displaced & INDEX;
    }
}

impl<T: Copy> Reader<T> {
    /// The newest value published, or nothing if none has been. The same value
    /// again if nothing newer was published since the last call.
    pub fn newest(&mut self) -> Option<T> {
        if self.shared.middle.load(Ordering::Acquire) & FRESH != 0 {
            let taken = self.shared.middle.swap(self.front, Ordering::AcqRel);
            self.front = taken & INDEX;
            self.has_value = true;
        }
        // SAFETY: `front` is this end's buffer; the writer cannot reach it.
        self.has_value
            .then(|| unsafe { *self.shared.buffers[self.front as usize].get() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_read_before_the_first_value() {
        let (_publisher, mut reader) = newest_value(0u64);
        assert_eq!(reader.newest(), None);
        assert_eq!(reader.newest(), None);
    }

    /// The point of the slot: a value is replaced, never queued behind others,
    /// and read again until a newer one comes.
    #[test]
    fn the_reader_gets_the_newest_value_however_many_came_before() {
        let (mut publisher, mut reader) = newest_value(0u64);
        for value in 1..=1_000 {
            publisher.publish(value);
        }
        assert_eq!(reader.newest(), Some(1_000));
        assert_eq!(reader.newest(), Some(1_000), "the same until a newer one");
        publisher.publish(1_001);
        assert_eq!(reader.newest(), Some(1_001));
    }

    /// Each value is a whole frame, never a mixture of two: the writer fills an
    /// array with its counter while the reader checks every element agrees.
    /// Values also never go backwards.
    #[test]
    fn a_reader_racing_the_writer_sees_whole_values_in_order() {
        let (mut publisher, mut reader) = newest_value([0u64; 64]);
        let writer = std::thread::spawn(move || {
            for count in 1..=200_000u64 {
                publisher.publish([count; 64]);
            }
        });
        let mut last = 0;
        let mut reads = 0;
        while last < 200_000 {
            if let Some(frame) = reader.newest() {
                assert!(frame.iter().all(|element| *element == frame[0]), "torn");
                assert!(frame[0] >= last, "went back from {last} to {}", frame[0]);
                last = frame[0];
                reads += 1;
            }
        }
        writer.join().expect("writer finished");
        assert!(reads > 0);
    }
}
