//! When each chord comes, how long it holds and how it swells: decided ahead,
//! from the recipe and a seed. The same seed gives the same piece; a new seed
//! a new performance of it.
//!
//! A chord's `hold` is the time from its arrival to the next chord's: the
//! next begins to swell in when this one begins to swell out, so the two
//! overlap for as long as the fades last and the change has no edge. The
//! first chord is already sounding (no swell in): the piece begins in the
//! middle of itself, and its level from the first second is its level.
//!
//! A chord that nothing but itself can follow (the only chord, or one whose
//! chances lead only back to it) holds for good once it arrives: its turn's
//! hold is unbounded and no turn follows it. Planned as turns of the same
//! chord, it would swell out and in again over itself every `hold`.

use crate::api::{Change, Recipe};
use crate::random::Random;
use crate::span::Span;

/// One chord's turn.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct ChordEvent {
    /// Which chord, as an index into [`Recipe::chords`].
    pub chord: usize,
    /// When it begins to swell in (s from the start).
    pub at: f64,
    /// Until the next chord arrives (s); this one then swells out. Infinite
    /// for a chord that holds for good: no next chord arrives.
    pub hold: f64,
    pub swell_in: f64,
    pub swell_out: f64,
}

/// Decides the chords' turns one after another. Allocation-free after
/// [`Planner::new`], so an audio thread may ask it for the next turn.
#[derive(Clone, Debug)]
pub struct Planner {
    change: Change,
    hold: Vec<Span>,
    /// For each chord, whether it holds for good once it arrives.
    holds: Vec<bool>,
    swell_in: Span,
    swell_out: Span,
    start: usize,
    seed: u64,
    random: Random,
    chord: usize,
    at: f64,
    first: bool,
    /// A chord that holds for good has been given: there is no next turn.
    held: bool,
}

impl Planner {
    pub fn new(recipe: &Recipe, seed: u64) -> Self {
        Self {
            change: recipe.change.clone(),
            hold: recipe.hold.clone(),
            holds: (0..recipe.chords.len())
                .map(|chord| recipe.change.leads_only_back(chord, recipe.chords.len()))
                .collect(),
            swell_in: recipe.swell_in,
            swell_out: recipe.swell_out,
            start: recipe.start,
            seed,
            random: Random::new(seed),
            chord: recipe.start,
            at: 0.0,
            first: true,
            held: false,
        }
    }

    /// Back to the start of the same performance.
    pub fn restart(&mut self) {
        self.random = Random::new(self.seed);
        self.chord = self.start;
        self.at = 0.0;
        self.first = true;
        self.held = false;
    }

    fn following(&mut self, chord: usize) -> usize {
        match &self.change {
            Change::InOrder => (chord + 1) % self.hold.len(),
            Change::Table(rows) => {
                let draw = self.random.unit();
                let row = &rows[chord];
                row.iter()
                    .find(|(_, running)| draw < *running)
                    .or(row.last())
                    .map_or(chord, |(next, _)| *next)
            }
        }
    }
}

impl Iterator for Planner {
    type Item = ChordEvent;

    /// The next chord's turn. It never ends, unless a chord that holds for
    /// good arrives: that turn is the last, its hold infinite, and nothing
    /// follows it. A held chord draws no hold and no swell out, which it
    /// never uses.
    fn next(&mut self) -> Option<ChordEvent> {
        if self.held {
            return None;
        }
        let chord = self.chord;
        let holds = self.holds[chord];
        let hold = if holds {
            f64::INFINITY
        } else {
            self.hold[chord].draw(&mut self.random)
        };
        let swell_in = if self.first {
            0.0
        } else {
            self.swell_in.draw(&mut self.random).min(hold)
        };
        let swell_out = if holds {
            0.0
        } else {
            self.swell_out.draw(&mut self.random)
        };
        let event = ChordEvent {
            chord,
            at: self.at,
            hold,
            swell_in,
            swell_out,
        };
        self.first = false;
        if holds {
            self.held = true;
            return Some(event);
        }
        self.at += hold;
        self.chord = self.following(chord);
        Some(event)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::RecipeDef;

    fn recipe(yaml: &str) -> Recipe {
        serde_yaml::from_str::<RecipeDef>(yaml)
            .expect("parses")
            .resolve()
            .expect("valid")
    }

    const ROCKING: &str = "
chords:
  - { name: D, notes: [D3] }
  - { name: C, notes: [C3] }
change: alternate
hold: 12..16 s
swell: { in: 0.5..6 s, out: 5..24 s }
";

    #[test]
    fn alternate_rocks_and_every_turn_follows_the_last() {
        let turns: Vec<ChordEvent> = Planner::new(&recipe(ROCKING), 1).take(20).collect();
        for (index, turn) in turns.iter().enumerate() {
            assert_eq!(turn.chord, index % 2);
            assert!((12.0..=16.0).contains(&turn.hold), "{turn:?}");
            assert!((5.0..=24.0).contains(&turn.swell_out), "{turn:?}");
            if index > 0 {
                let before = &turns[index - 1];
                assert!((turn.at - (before.at + before.hold)).abs() < 1e-9);
                assert!((0.5..=6.0).contains(&turn.swell_in), "{turn:?}");
            }
        }
        assert_eq!(turns[0].at, 0.0);
        assert_eq!(turns[0].swell_in, 0.0, "the piece begins already sounding");
    }

    #[test]
    fn the_same_seed_is_the_same_piece_and_a_restart_replays_it() {
        let rocking = recipe(ROCKING);
        let first: Vec<ChordEvent> = Planner::new(&rocking, 5).take(10).collect();
        let again: Vec<ChordEvent> = Planner::new(&rocking, 5).take(10).collect();
        assert_eq!(first, again);
        let other: Vec<ChordEvent> = Planner::new(&rocking, 6).take(10).collect();
        assert_ne!(first, other);
        let mut planner = Planner::new(&rocking, 5);
        planner.by_ref().take(7).for_each(drop);
        planner.restart();
        assert_eq!(planner.take(10).collect::<Vec<_>>(), first);
    }

    /// From D, C 80 % and Am7 20 %; Am7 always back to D; C always to D. Over
    /// 5000 turns from D the share going to C is 0.8 within 0.02.
    #[test]
    fn a_table_of_chances_is_followed() {
        let table = recipe(
            "
chords:
  - { name: D, notes: [D3] }
  - { name: C, notes: [C3] }
  - { name: Am7, notes: [A2] }
change: { D: { C: 0.8, Am7: 0.2 }, C: { D: 1 }, Am7: { D: 1 } }
",
        );
        let turns: Vec<usize> = Planner::new(&table, 9)
            .take(10_000)
            .map(|turn| turn.chord)
            .collect();
        let (mut from_d, mut to_c) = (0, 0);
        for pair in turns.windows(2) {
            assert!(
                pair[0] == 0 || pair[1] == 0,
                "C and Am7 always go back to D"
            );
            if pair[0] == 0 {
                from_d += 1;
                if pair[1] == 1 {
                    to_c += 1;
                }
            }
        }
        let share = to_c as f64 / from_d as f64;
        assert!((share - 0.8).abs() < 0.02, "{share}");
    }

    #[test]
    fn a_swell_in_never_outlasts_its_hold() {
        let long = recipe(
            "
chords: [{ name: D, notes: [D3] }, { name: C, notes: [C3] }]
hold: 2 s
swell: { in: 10 s, out: 1 s }
",
        );
        for turn in Planner::new(&long, 2).take(10).skip(1) {
            assert_eq!(turn.swell_in, 2.0);
        }
    }

    /// One chord, with no `change`: one turn from time 0, already sounding,
    /// its hold infinite, and nothing after it; a restart gives it again.
    /// Before, the planner gave the same chord a new turn every `hold`
    /// (14 s by default), each swelling in over the last.
    #[test]
    fn one_chord_holds_for_good() {
        let one = recipe(
            "chords: [{ name: E, notes: [E3, F#3] }]\nhold: 6 s\nswell: { in: 2 s, out: 4 s }",
        );
        let mut planner = Planner::new(&one, 3);
        let turns: Vec<ChordEvent> = planner.by_ref().take(5).collect();
        assert_eq!(turns.len(), 1, "{turns:?}");
        let turn = turns[0];
        assert_eq!((turn.chord, turn.at, turn.swell_in), (0, 0.0, 0.0));
        assert!(turn.hold.is_infinite() && turn.hold > 0.0, "{turn:?}");
        assert_eq!(planner.next(), None);
        planner.restart();
        assert_eq!(planner.take(5).collect::<Vec<_>>(), turns);
        // A table naming only the chord itself holds as well.
        let table = recipe("chords: [{ name: E, notes: [E3] }]\nchange: { E: { E: 1 } }");
        assert_eq!(Planner::new(&table, 1).take(5).count(), 1);
    }

    /// From D, C always (and E never: a chance of 0); C leads only back to
    /// itself. D's turn (hold 6 s), then C's at 6 s, swelling in, holding for
    /// good; nothing after. A chord that can still move on keeps turning.
    #[test]
    fn a_chord_whose_chances_lead_only_back_holds_once_it_arrives() {
        let leading = recipe(
            "
chords: [{ name: D, notes: [D3] }, { name: C, notes: [C3] }, { name: E, notes: [E3] }]
change: { D: { C: 1, E: 0 }, C: { C: 1 }, E: { D: 1 } }
hold: 6 s
swell: { in: 2 s, out: 3 s }
",
        );
        let turns: Vec<ChordEvent> = Planner::new(&leading, 4).take(5).collect();
        assert_eq!(turns.len(), 2, "{turns:?}");
        assert_eq!((turns[0].chord, turns[0].hold), (0, 6.0));
        assert_eq!(
            (turns[1].chord, turns[1].at, turns[1].swell_in),
            (1, 6.0, 2.0)
        );
        assert!(turns[1].hold.is_infinite());
        let moving = recipe(
            "
chords: [{ name: D, notes: [D3] }, { name: C, notes: [C3] }]
change: { D: { D: 0.5, C: 0.5 }, C: { D: 1 } }
",
        );
        assert_eq!(Planner::new(&moving, 4).take(50).count(), 50);
    }
}
