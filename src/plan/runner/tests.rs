//! A planner hands the audio thread the same takes whether it runs on its own
//! thread or is stepped by the caller, and a scene built again carries on
//! where the earlier one stood.

use std::sync::Arc;
use std::time::Duration;

use atrium_core::source::Utterance;

use super::*;
use crate::config::{BuildResult, SceneConfig};
use crate::plan::Story;

const RATE: f32 = 48_000.0;
const SECONDS: f64 = 20.0;

/// A planner for a passing storm from `seed`, on a clock of its own.
fn planner(seed: u64) -> Planner {
    let mut plan = Plan::new(seed);
    plan.set_weather(Some(Weather::new(
        Story::PassingStorm,
        [(0.1, 0.6), (0.0, 0.8), (0.0, 1.0), (0.3, 1.0)],
        seed,
    )));
    let (audio, _) = rtrb::RingBuffer::new(16);
    Planner::start(plan, Arc::new(Clock::default()), audio)
}

/// A scene built again in another place carries on where it stood: the
/// same moment, and the weather at the same point of its story, running
/// as fast. A seek alone would put a time-lapsed story elsewhere.
#[test]
fn a_planner_carries_on_where_the_earlier_one_stood() {
    let earlier = planner(7);
    earlier.clock.advance((90.0 * RATE as f64) as u64, RATE);
    earlier.set_weather_speed(60.0);
    earlier.clock.advance((30.0 * RATE as f64) as u64, RATE);
    earlier.seek(150.0);

    let later = planner(7);
    later.carry_on_from(&earlier);
    assert_eq!(later.now(), earlier.now());
    assert_eq!(later.weather_speed(), 60.0);
    for ahead in [0.0, 10.0, 600.0] {
        assert_eq!(later.conditions(ahead), earlier.conditions(ahead));
    }

    let sought = planner(7);
    sought.seek(earlier.now());
    assert_ne!(sought.conditions(0.0), earlier.conditions(0.0));
}

/// The meadow for `seed`, as its file builds it.
fn meadow(seed: u64) -> SceneConfig {
    let mut scene = SceneConfig::load("scenes/meadow-birds.yaml").expect("scene loads");
    scene.seed = Some(seed);
    scene
}

/// The utterances handed over so far, in order, for each slot. Handed over in
/// a different grouping, slots interleave differently; each slot's own order
/// is what a voice hears.
struct Utterances {
    handed_over: rtrb::Consumer<Scheduled>,
    by_slot: Vec<Vec<Utterance>>,
}

impl Utterances {
    /// Read what the planner has handed over, from the scene's own ring.
    fn from(built: &mut BuildResult) -> Self {
        Self {
            handed_over: built.scene.plan_in.take().expect("the scene reads a ring"),
            by_slot: vec![Vec::new(); atrium_core::telemetry::MAX_SOURCES],
        }
    }

    fn collect(&mut self) {
        while let Ok(scheduled) = self.handed_over.pop() {
            if let Scheduled::Utter { slot, utterance } = scheduled {
                self.by_slot[slot as usize].push(utterance);
            }
        }
    }

    /// Everything that begins before `before_sample`.
    fn before(mut self, before_sample: u64) -> Vec<Vec<Utterance>> {
        self.collect();
        for utterances in &mut self.by_slot {
            utterances.retain(|utterance| utterance.at_sample < before_sample);
        }
        self.by_slot
    }
}

/// The planner on its own thread, its clock moved forward by hand `step`
/// seconds at a time with a wake-up between steps, as an audio thread moves
/// it. `seek` moves the scene first, as the timeline does.
fn live(seed: u64, seek: Option<f64>, step: f64) -> Vec<Vec<Utterance>> {
    let mut built = meadow(seed).build().expect("scene builds");
    let mut uttered = Utterances::from(&mut built);
    let clock = built.scene.clock.clone();
    if let Some(seconds) = seek {
        built.planner.seek(seconds);
    }
    let step_frames = (step * RATE as f64).round() as u64;
    let end_sample = (SECONDS * RATE as f64) as u64;
    while clock.samples() < end_sample {
        clock.advance(step_frames, RATE);
        // Long enough for the planner to wake at least once. A wake missed
        // under load only makes it take more at the next: what it decides
        // does not depend on when it looks.
        std::thread::sleep(Duration::from_millis(70));
        uttered.collect();
    }
    std::thread::sleep(Duration::from_millis(150));
    drop(built.planner);
    uttered.before(end_sample)
}

/// The same scene with a stepped planner, handed over in `block`-frame
/// blocks, from `start` seconds in as `Rendering` starts it.
fn stepped(seed: u64, start: f64, block: usize) -> Vec<Vec<Utterance>> {
    let mut built = meadow(seed).build_stepped().expect("scene builds");
    let mut uttered = Utterances::from(&mut built);
    built.scene.clock.open(RATE);
    built.planner.set_weather_speed(1.0);
    if start > 0.0 {
        built.planner.seek(start);
    }
    let end_sample = (SECONDS * RATE as f64) as usize;
    let mut handed = 0;
    while handed < end_sample {
        handed += block.min(end_sample - handed);
        built.planner.hand_over(handed as f64 / RATE as f64);
        uttered.collect();
    }
    uttered.before(end_sample as u64)
}

/// Stepped with a clock moved by hand, the planner hands over exactly the
/// takes a threaded one does: the same take, sample, gain, rate and skip, for
/// every bird, whatever the block size. Moved to 20 s first, both start the
/// take under way there partway and go on alike.
#[test]
fn a_stepped_planner_utters_what_a_threaded_one_utters() {
    let cases = [(3, None), (11, None), (3, Some(20.0)), (11, Some(20.0))];
    // The threaded planners wait on the wall clock; run them side by side.
    let live_runs: Vec<_> = cases
        .iter()
        .map(|&(seed, seek)| std::thread::spawn(move || live(seed, seek, 0.3)))
        .collect();
    for ((seed, seek), live_run) in cases.into_iter().zip(live_runs) {
        let start = seek.unwrap_or(0.0);
        let in_step = stepped(seed, start, 512);
        let uttered: usize = in_step.iter().map(Vec::len).sum();
        assert!(
            uttered >= 8,
            "seed {seed} from {start} s: only {uttered} takes in 20 s"
        );
        assert_eq!(
            live_run.join().expect("the live run"),
            in_step,
            "seed {seed} from {start} s: the threaded planner uttered otherwise"
        );
        assert_eq!(
            stepped(seed, start, 37),
            in_step,
            "seed {seed} from {start} s: the block size changed what is uttered"
        );
    }
}

/// Before the output is open the clock has no rate to turn scene time into
/// samples with, so a stepped planner holds everything back, as a threaded
/// one does until its first wake after the device opens.
#[test]
fn a_stepped_planner_waits_for_the_output_to_open() {
    let mut built = meadow(3).build_stepped().expect("scene builds");
    let mut uttered = Utterances::from(&mut built);
    built.planner.hand_over(5.0);
    uttered.collect();
    assert!(uttered.by_slot.iter().all(Vec::is_empty));
    assert!(uttered.handed_over.is_empty());

    built.scene.clock.open(RATE);
    built.planner.hand_over(5.0);
    uttered.collect();
    assert!(
        uttered
            .by_slot
            .iter()
            .any(|utterances| !utterances.is_empty()),
        "the first five seconds have takes"
    );
}

/// A planner on its own thread hands over by itself; a second hand-over
/// would repeat the plan, so it is refused rather than ignored.
#[test]
#[should_panic(expected = "hands over by itself")]
fn a_threaded_planner_is_not_handed_over_by_the_caller() {
    planner(1).hand_over(1.0);
}
