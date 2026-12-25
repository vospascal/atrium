//! Maps made from what the chunks hold that the clock or the weather moves: the shelter of the wind, the ground's
//! shadow, the fog's ground, the dew's shade, the day's panel. None of them is made on the window's frame thread:
//! one worker thread makes them from a snapshot of their inputs, the one made before stays in use until the new one
//! is ready, and a new one is asked for only when its inputs have changed by a step that shows. With no worker
//! (pictures, the bench, the tools' headless world) the same code makes them on the spot, exactly for the inputs.

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;

/// Work for the worker: it makes something and sends it where it is waited for.
type Job = Box<dyn FnOnce() + Send>;

/// The one thread that makes derived maps, in the order they are asked for.
#[derive(Clone)]
pub struct Worker {
    jobs: Sender<Job>,
    /// Said after each job, so that a window that waits draws what has come.
    wake: Arc<dyn Fn() + Send + Sync>,
    /// The graphics device, where a job fills a buffer for the renderer to copy from.
    device: Option<wgpu::Device>,
}

impl std::fmt::Debug for Worker {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Worker")
    }
}

impl Worker {
    pub fn spawn(wake: impl Fn() + Send + Sync + 'static) -> Worker {
        let (jobs, inbox) = mpsc::channel::<Job>();
        thread::Builder::new()
            .name("derived maps".into())
            .spawn(move || {
                for job in inbox {
                    job();
                }
            })
            .expect("a thread starts");
        Worker {
            jobs,
            wake: Arc::new(wake),
            device: None,
        }
    }

    /// The same worker, its jobs filling buffers of `device`.
    pub fn uploading_to(mut self, device: wgpu::Device) -> Worker {
        self.device = Some(device);
        self
    }

    /// The device a job fills a buffer of, if there is one.
    pub fn device(&self) -> Option<&wgpu::Device> {
        self.device.as_ref()
    }

    /// Does `job` after those asked for before it.
    pub fn run<Made: Send + 'static>(
        &self,
        job: impl FnOnce() -> Made + Send + 'static,
    ) -> Receiver<Made> {
        let (made, waited) = mpsc::channel();
        let wake = Arc::clone(&self.wake);
        let _ = self.jobs.send(Box::new(move || {
            // nobody waits any more if the map moved on
            if made.send(job()).is_ok() {
                wake();
            }
        }));
        waited
    }
}

/// What to do about a map whose inputs are now `now`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    /// What is held, or what is being made, will do.
    Nothing,
    /// Ask for one of `now`.
    Make,
}

/// The decision, with no doing in it: one is made at a time, and none while what is held differs from `now` by
/// nothing that shows.
pub fn ask<Key>(
    held: Option<&Key>,
    being_made: bool,
    now: &Key,
    shows: impl Fn(&Key, &Key) -> bool,
) -> Ask {
    let stale = held.is_none_or(|held| shows(held, now));
    if stale && !being_made {
        Ask::Make
    } else {
        Ask::Nothing
    }
}

/// One derived map: the one in use with the inputs it was made of, and the one being made.
#[derive(Debug)]
pub struct Derived<Key, Made> {
    held: Option<(Key, Made)>,
    being_made: Option<(Key, Receiver<Made>)>,
}

impl<Key, Made> Default for Derived<Key, Made> {
    fn default() -> Derived<Key, Made> {
        Derived {
            held: None,
            being_made: None,
        }
    }
}

impl<Key: Clone + PartialEq, Made: Send + 'static> Derived<Key, Made> {
    /// The map to use now, with its inputs, for the inputs `now`. `job` gives the work that makes it of `now` from
    /// a snapshot, told the one in use; it is called only when one is to be made. With a `worker` it is made
    /// there and what is in use stays until it is ready, `shows` saying whether the inputs have moved enough for a
    /// new one; with none it is made here, whenever the inputs are not exactly those of the one in use.
    pub fn current<Work>(
        &mut self,
        now: Key,
        worker: Option<&Worker>,
        shows: impl Fn(&Key, &Key) -> bool,
        job: impl FnOnce(Option<&Made>) -> Work,
    ) -> Option<(&Key, &Made)>
    where
        Work: FnOnce() -> Made + Send + 'static,
    {
        if let Some((key, waited)) = &self.being_made {
            if let Ok(made) = waited.try_recv() {
                self.held = Some((key.clone(), made));
                self.being_made = None;
            }
        }
        match worker {
            None => {
                self.being_made = None;
                if self.held.as_ref().is_none_or(|(held, _)| *held != now) {
                    let made = job(self.held.as_ref().map(|(_, made)| made))();
                    self.held = Some((now, made));
                }
            }
            Some(worker) => {
                let held = self.held.as_ref().map(|(key, _)| key);
                if ask(held, self.being_made.is_some(), &now, shows) == Ask::Make {
                    let work = job(self.held.as_ref().map(|(_, made)| made));
                    self.being_made = Some((now, worker.run(work)));
                }
            }
        }
        self.held.as_ref().map(|(key, made)| (key, made))
    }

    /// Whether one is being made.
    pub fn being_made(&self) -> bool {
        self.being_made.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;
    use std::time::Duration;

    fn by_ten(held: &i32, now: &i32) -> bool {
        (held - now).abs() >= 10
    }

    #[test]
    fn a_new_one_is_asked_for_only_when_the_inputs_move_enough_and_none_is_being_made() {
        assert_eq!(ask(None, false, &0, by_ten), Ask::Make);
        assert_eq!(ask(None, true, &0, by_ten), Ask::Nothing);
        assert_eq!(ask(Some(&0), false, &9, by_ten), Ask::Nothing);
        assert_eq!(ask(Some(&0), false, &10, by_ten), Ask::Make);
        assert_eq!(ask(Some(&0), true, &30, by_ten), Ask::Nothing);
    }

    #[test]
    fn with_no_worker_it_is_made_here_of_exactly_these_inputs_and_only_when_they_change() {
        let mut derived = Derived::<i32, i32>::default();
        let mut made = 0;
        for now in [1, 1, 2] {
            let held = derived.current(now, None, by_ten, |_| {
                made += 1;
                move || now * 100
            });
            assert_eq!(held, Some((&now, &(now * 100))));
        }
        assert_eq!(made, 2);
    }

    #[test]
    fn with_a_worker_the_old_one_stays_until_the_new_one_is_ready() {
        let (woken, wakes) = channel();
        let woken = std::sync::Mutex::new(woken);
        let worker = Worker::spawn(move || {
            let _ = woken.lock().map(|woken| woken.send(()));
        });
        let mut derived = Derived::<i32, i32>::default();
        let mut ask_for = |now: i32| {
            derived
                .current(now, Some(&worker), by_ten, |_| move || now * 100)
                .map(|(key, made)| (*key, *made))
        };
        assert_eq!(ask_for(1), None);
        wakes.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(ask_for(1), Some((1, 100)));
        // moved enough: the old one is in use until the worker is done
        assert_eq!(ask_for(20), Some((1, 100)));
        wakes.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(ask_for(20), Some((20, 2000)));
    }
}
