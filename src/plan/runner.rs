//! Running a plan beside the audio: on its own thread, or stepped by the
//! caller.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::Duration;

use super::due::LEAD_SECONDS;
use super::{Clock, Conditions, Follow, Plan, Planned, Rhythm, Scheduled, Weather};

/// How often the planner looks at the clock.
const WAKE_EVERY: Duration = Duration::from_millis(50);

/// The plan of a playing scene, kept beside the audio. Changes go through
/// here; dropping it stops the thread, if it has one.
///
/// The plan is handed to the audio thread in one of two ways, and everything
/// else (seeking, weather, voices, what is planned) is the same for both.
/// [`Planner::start`] runs it on a thread of its own, waking every 50 ms
/// against the wall clock, as a scene playing on the sound device needs.
/// [`Planner::stepped`] has no thread: whoever renders the audio calls
/// [`Planner::hand_over`] before each block, so a scene rendered faster than
/// real time, or one a program advances by hand, gets the same takes on every
/// run instead of whatever a thread kept up with.
pub struct Planner {
    plan: Arc<Mutex<Plan>>,
    clock: Arc<Clock>,
    /// Scene time minus the audio clock (s, as `f64` bits): 0 until the scene
    /// is moved.
    offset: Arc<AtomicU64>,
    driver: Driver,
}

/// What hands the plan to the audio thread.
enum Driver {
    /// A thread of its own, which stops when `stop` is dropped.
    Thread {
        stop: Option<mpsc::Sender<()>>,
        thread: Option<JoinHandle<()>>,
    },
    /// The caller, through [`Planner::hand_over`], into this ring.
    Stepped {
        audio: Mutex<rtrb::Producer<Scheduled>>,
    },
}

impl Planner {
    /// Run `plan` against `clock` on a thread of its own, handing what is due
    /// to `audio`.
    pub fn start(plan: Plan, clock: Arc<Clock>, mut audio: rtrb::Producer<Scheduled>) -> Self {
        let plan = Arc::new(Mutex::new(plan));
        let offset = Arc::new(AtomicU64::new(0f64.to_bits()));
        let (stop, stopped) = mpsc::channel::<()>();
        let thread = {
            let plan = plan.clone();
            let clock = clock.clone();
            let offset = offset.clone();
            std::thread::Builder::new()
                .name("atrium-planner".into())
                .spawn(move || {
                    while let Err(mpsc::RecvTimeoutError::Timeout) =
                        stopped.recv_timeout(WAKE_EVERY)
                    {
                        let Some(rate) = clock.sample_rate() else {
                            continue;
                        };
                        for scheduled in take_due(&plan, &offset, rate, clock.seconds()) {
                            // A full ring only happens when the audio thread has
                            // stopped; that change is then not heard.
                            let _ = audio.push(scheduled);
                        }
                    }
                })
                .ok()
        };
        Self {
            plan,
            clock,
            offset,
            driver: Driver::Thread {
                stop: Some(stop),
                thread,
            },
        }
    }

    /// Hold `plan` against `clock` with no thread: what is due goes to
    /// `audio` only when [`Planner::hand_over`] says the audio has got that
    /// far.
    pub fn stepped(plan: Plan, clock: Arc<Clock>, audio: rtrb::Producer<Scheduled>) -> Self {
        Self {
            plan: Arc::new(Mutex::new(plan)),
            clock,
            offset: Arc::new(AtomicU64::new(0f64.to_bits())),
            driver: Driver::Stepped {
                audio: Mutex::new(audio),
            },
        }
    }

    /// Hand over everything due before `audio_seconds` on the audio clock,
    /// plus the lead: what the planner's thread does at every wake, for the
    /// moment the caller names. Called before each block with the block's
    /// end. Does nothing until the clock knows the output's rate
    /// ([`Clock::open`]).
    ///
    /// What a voice utters, and when, depends only on the seed and the
    /// voices, never on when the plan is looked at, so the utterances are
    /// exactly those a threaded planner hands over. What does depend on when
    /// it looks are the air and the settings of generators that follow the
    /// weather: those are sent as they stand at that moment plus the lead,
    /// here at every block instead of at every wake.
    ///
    /// # Panics
    ///
    /// On a planner started with [`Planner::start`], which hands over by
    /// itself: calling this on one is a mistake, and would otherwise hand
    /// the same plan over twice. Also if the ring to the audio thread is
    /// full, which the audio thread's draining every block prevents; a
    /// render that lost a take silently would not repeat.
    pub fn hand_over(&self, audio_seconds: f64) {
        let Driver::Stepped { audio } = &self.driver else {
            panic!("a planner on its own thread hands over by itself");
        };
        let Some(rate) = self.clock.sample_rate() else {
            return;
        };
        let mut audio = audio
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        for scheduled in take_due(&self.plan, &self.offset, rate, audio_seconds) {
            audio
                .push(scheduled)
                .expect("the plan ring is drained every block");
        }
    }

    /// Seconds into the scene: the audio clock, moved by any seek. It stands
    /// still while the scene is paused.
    pub fn now(&self) -> f64 {
        self.scene_seconds_at(self.clock.samples())
    }

    /// The scene time of the audio clock's sample `clock_samples`, as the
    /// scene is moved now: what is measured of a block is placed where it
    /// sounded on the timeline.
    pub fn scene_seconds_at(&self, clock_samples: u64) -> f64 {
        self.clock.seconds_at(clock_samples) + f64::from_bits(self.offset.load(Ordering::Acquire))
    }

    /// The seed every choice follows from.
    pub fn seed(&self) -> u64 {
        lock(&self.plan).seed()
    }

    /// Plan the voice in `slot` for entity `id` from now, following
    /// `follows`; nothing for a sound without rests that follows nothing.
    pub fn add_voice(&self, slot: usize, id: &str, rhythm: Option<Rhythm>, follows: Vec<Follow>) {
        let now = self.now();
        lock(&self.plan).add_voice(slot, id, rhythm, follows, now);
    }

    /// The weather story moving the conditions; `None` for a session
    /// without weather.
    pub fn weather(&self) -> Option<Weather> {
        lock(&self.plan).weather().cloned()
    }

    /// Let `weather` move the conditions from now on; `None` holds them at
    /// their defaults and stills the air.
    pub fn set_weather(&self, weather: Option<Weather>) {
        lock(&self.plan).set_weather(weather);
    }

    /// Let the weather run `speed` times as fast as the session from now.
    pub fn set_weather_speed(&self, speed: f64) {
        let now = self.now();
        lock(&self.plan).set_weather_speed(now, speed);
    }

    pub fn weather_speed(&self) -> f64 {
        lock(&self.plan).weather_speed()
    }

    /// Move the scene to `seconds`, as a playhead is dragged along its
    /// timeline: every voice and the weather are as they would be there, and
    /// it plays on from that moment.
    pub fn seek(&self, seconds: f64) {
        if !seconds.is_finite() {
            return;
        }
        let to = seconds.max(0.0);
        let mut plan = lock(&self.plan);
        self.offset
            .store((to - self.clock.seconds()).to_bits(), Ordering::Release);
        plan.seek(to);
    }

    /// Carry on where `earlier` stands, as a scene built again in another
    /// place does: at the same moment of the scene, the weather at the same
    /// point of its story and running as fast. With the same seed, every
    /// voice and every condition is then what it would have been.
    pub fn carry_on_from(&self, earlier: &Planner) {
        let now = earlier.now();
        lock(&self.plan).keep_weather_clock_of(&lock(&earlier.plan));
        self.seek(now);
    }

    /// The conditions `ahead` seconds from now (0 for now).
    pub fn conditions(&self, ahead: f64) -> Conditions {
        let now = self.now();
        lock(&self.plan).conditions_at(now + ahead)
    }

    /// Plan the voice in `slot` to be heard on its own: it follows no
    /// condition, so the weather cannot silence it, and it starts at once.
    pub fn preview_voice(&self, slot: usize, rhythm: Option<Rhythm>) {
        let now = self.now();
        let mut plan = lock(&self.plan);
        plan.add_voice(slot, "preview", rhythm, Vec::new(), now);
        plan.start_now(slot, now);
    }

    pub fn remove_voice(&self, slot: usize) {
        lock(&self.plan).remove_voice(slot);
    }

    pub fn set_gap(&self, slot: usize, shortest: f32, longest: f32) {
        let now = self.now();
        lock(&self.plan).set_gap(slot, now, shortest, longest);
    }

    pub fn set_bout(&self, slot: usize, fewest: u32, most: u32) {
        lock(&self.plan).set_bout(slot, fewest, most);
    }

    pub fn set_chance(&self, slot: usize, take: usize, chance: f32) {
        lock(&self.plan).set_chance(slot, take, chance);
    }

    /// What is planned for the next `seconds`, with times relative to now.
    pub fn upcoming(&self, seconds: f64) -> Vec<(usize, Planned)> {
        let now = self.now();
        lock(&self.plan)
            .upcoming(now + seconds)
            .into_iter()
            .map(|(slot, planned)| {
                (
                    slot,
                    Planned {
                        at: planned.at - now,
                        ..planned
                    },
                )
            })
            .collect()
    }
}

impl Drop for Planner {
    fn drop(&mut self) {
        if let Driver::Thread { stop, thread } = &mut self.driver {
            drop(stop.take());
            if let Some(thread) = thread.take() {
                let _ = thread.join();
            }
        }
    }
}

/// What is due before `audio_seconds` on the audio clock plus the lead, as
/// the audio thread is told it: each moment turned from scene time into the
/// clock's samples at `rate`. Scene time is the audio clock moved by the
/// offset of any seek.
fn take_due(
    plan: &Mutex<Plan>,
    offset: &AtomicU64,
    rate: f32,
    audio_seconds: f64,
) -> impl Iterator<Item = Scheduled> {
    let mut plan = lock(plan);
    let moved_by = f64::from_bits(offset.load(Ordering::Acquire));
    let due = plan.take_due(audio_seconds + moved_by + LEAD_SECONDS);
    drop(plan);
    due.into_iter()
        .map(move |due| due.scheduled(rate, moved_by))
}

/// A poisoned lock only means a call panicked mid-change; the plan is still
/// usable.
fn lock(plan: &Mutex<Plan>) -> MutexGuard<'_, Plan> {
    plan.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
mod tests;
