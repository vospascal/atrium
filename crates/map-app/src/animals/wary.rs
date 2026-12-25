//! How an animal takes a walker: what it does next, from how near they are, how they move and what it is doing. Pure;
//! where it goes is `flight.rs`, how it gets there `body.rs`, and who remembers it `reactions.rs`.
//!
//! The order is what makes it natural: the head up and still, a few steps off where its kind does that, the run or
//! the way to the water, a look back, and after a while the slow way back.

use super::species::Clip;

/// How a species takes a walker and bad weather. Distances in metres, times in seconds; README, "What an animal does
/// when somebody comes", says which are published.
#[derive(Debug, Clone, Copy)]
pub struct Wary {
    /// How near a walker who comes straight at it gets before it flees: each herd has its own between the two.
    pub flight: [f32; 2],
    /// How many times as far off it lifts its head.
    pub alert: f32,
    /// How long it stands with its head up at the least before it goes.
    pub reaction: [f32; 2],
    /// What it does with its head up.
    pub alarm: Clip,
    /// Whether it first walks off a little from a walker who comes on.
    pub edges: bool,
    /// How fast it flees, in the loop that has that speed: a run, a walk, or paddling.
    pub speed: f32,
    /// How far it goes at a time.
    pub far: f32,
    /// The ground it makes for (`habitat`), 0 for none.
    pub cover: u16,
    /// The ground it goes over.
    pub over: u16,
    /// Whether the group goes as one.
    pub together: bool,
    pub foul: Foul,
}

/// What a species does in heavy rain and a gale (`foul.rs`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Foul {
    /// The herd bunches with its backs to the wind, in the lee of trees where there are some near.
    Bunch,
    /// A bird sits it out where it is, its bill to the wind so that its feathers lie flat, in this loop.
    FaceWind(Clip),
    /// It lies up out of sight.
    GoesToGround,
    /// It minds no weather.
    Unmoved,
}

/// A walker as one animal has them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Walker {
    /// How far off, in metres.
    pub distance: f32,
    /// How straight they come: 1 at the animal, 0 across, -1 away; 0 for one who stands.
    pub closing: f32,
    /// How fast, in metres a second.
    pub pace: f32,
}

/// Slower than this a walker stands still.
pub const STANDS: f32 = 0.3;

impl Walker {
    /// How much of an animal's distances this walker is given: all of it who comes straight on, less who passes, and
    /// half who stands still (by eye; that a straight approach is feared more is Grandin's, of livestock).
    fn feared(&self) -> f32 {
        if self.pace < STANDS {
            0.5
        } else {
            0.7 + 0.3 * self.closing.max(0.0)
        }
    }
}

/// One animal's own measures, between its species'.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Temper {
    pub flight: f32,
    pub alert: f32,
    pub reaction: f32,
    /// How long after a walker has gone it stays on its guard.
    pub calms: f32,
    pub edges: bool,
}

/// The shortest and longest an animal looks after a walker who has gone before it goes back, in seconds (by eye).
const CALMS: [f32; 2] = [6.0, 16.0];

impl Temper {
    /// The temper of an animal: its herd's distances, for a flock is as wild as its field, and its own quickness.
    /// `herd` and `own` are numbers in [0, 1).
    pub fn of(wary: &Wary, herd: f32, own: [f32; 2]) -> Temper {
        let between = |[low, high]: [f32; 2], share: f32| low + (high - low) * share;
        let flight = between(wary.flight, herd);
        Temper {
            flight,
            alert: flight * wary.alert,
            reaction: between(wary.reaction, own[0]),
            calms: between(CALMS, own[1]),
            edges: wary.edges,
        }
    }

    /// How near this walker may come before it flees.
    pub fn flees_from(&self, walker: &Walker) -> f32 {
        self.flight * walker.feared()
    }

    /// How near this walker may come before it lifts its head.
    pub fn alert_to(&self, walker: &Walker) -> f32 {
        self.alert * walker.feared().max(0.6)
    }
}

/// What an animal is about, where a walker or the weather has a hand in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mood {
    /// Living its life (`behaviour.rs`).
    Calm,
    /// Its head up, still, looking at the walker.
    Alert,
    /// Walking a few steps off.
    Edging,
    Fleeing,
    /// In the air, or running to be (`wing.rs`).
    Flying,
    /// Away, looking back.
    Watching,
    /// On its way back to its life, or to its place in the shelter.
    Returning,
    /// Sitting out bad weather.
    Sheltering,
}

/// How long an animal watches a walker coming on before it walks off a little, in seconds, and how much further off
/// than its flight distance.
const EDGES_AFTER: f32 = 1.5;
const EDGES_FROM: f32 = 1.35;

/// What an animal does next. `since` is how long it has been in `mood`, `there` whether it has got to where it was
/// going, and `home` how far the walker is from where it would go back to.
pub fn next(
    temper: &Temper,
    mood: Mood,
    since: f32,
    walker: Option<&Walker>,
    there: bool,
    home: f32,
) -> Mood {
    let Some(walker) = walker else {
        return match mood {
            Mood::Alert if since > 2.0 => Mood::Returning,
            Mood::Watching if since > temper.calms => Mood::Returning,
            Mood::Edging | Mood::Fleeing if there => Mood::Watching,
            other => other,
        };
    };
    let flees = walker.distance < temper.flees_from(walker);
    let alert = walker.distance < temper.alert_to(walker);
    // with room to spare, so that it does not go to and fro at the edge of it
    let at_ease = walker.distance > temper.alert_to(walker) * 1.1
        || walker.pace < STANDS && walker.distance > temper.flees_from(walker) * 1.1;
    let may_return = at_ease && home > temper.flees_from(walker) * 1.2;
    match mood {
        Mood::Calm | Mood::Sheltering if alert => Mood::Alert,
        Mood::Alert if flees && since >= temper.reaction => Mood::Fleeing,
        Mood::Alert
            if temper.edges
                && since >= EDGES_AFTER.max(temper.reaction)
                && walker.closing > 0.5
                && walker.distance < temper.flees_from(walker) * EDGES_FROM =>
        {
            Mood::Edging
        }
        Mood::Alert if may_return && since > temper.calms * 0.4 => Mood::Returning,
        Mood::Edging if flees && since > 0.5 => Mood::Fleeing,
        Mood::Edging | Mood::Fleeing if there => Mood::Watching,
        Mood::Watching if flees && since > temper.reaction * 0.6 => Mood::Fleeing,
        Mood::Watching if may_return && since > temper.calms => Mood::Returning,
        Mood::Returning if flees && since > 0.5 => Mood::Fleeing,
        Mood::Returning if alert && walker.closing > 0.3 && since > 1.0 => Mood::Alert,
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animals::species::ALL;

    const AT_IT: f32 = 1.0;

    fn walker(distance: f32, closing: f32, pace: f32) -> Walker {
        Walker {
            distance,
            closing,
            pace,
        }
    }

    fn tempers() -> impl Iterator<Item = (&'static str, Temper)> {
        ALL.iter().flat_map(|species| {
            [0.0, 0.5, 0.99].map(|share| {
                (
                    species.name,
                    Temper::of(&species.wary, share, [share, 1.0 - share]),
                )
            })
        })
    }

    #[test]
    fn nothing_minds_a_walker_past_its_alert_distance() {
        for (name, temper) in tempers() {
            assert!(temper.alert > temper.flight, "{name}");
            for closing in [-1.0, 0.0, AT_IT] {
                for pace in [0.0, 1.4, 6.0, 18.0] {
                    let walker = walker(temper.alert * 1.001, closing, pace);
                    let next = next(&temper, Mood::Calm, 100.0, Some(&walker), true, 1e6);
                    assert_eq!(next, Mood::Calm, "{name} at {closing} and {pace} m/s");
                }
            }
        }
    }

    #[test]
    fn a_head_goes_up_before_a_leg_moves_and_then_it_flees_in_time() {
        for (name, temper) in tempers() {
            let near = walker(temper.flight * 0.9, AT_IT, 1.4);
            assert_eq!(
                next(&temper, Mood::Calm, 9.0, Some(&near), true, 0.0),
                Mood::Alert,
                "{name}"
            );
            let early = temper.reaction * 0.9;
            let first = next(&temper, Mood::Alert, early, Some(&near), true, 0.0);
            assert_eq!(first, Mood::Alert, "{name}");
            let then = next(
                &temper,
                Mood::Alert,
                temper.reaction,
                Some(&near),
                true,
                0.0,
            );
            assert_eq!(then, Mood::Fleeing, "{name}");
        }
    }

    #[test]
    fn a_walker_who_stands_or_passes_does_not_put_to_flight_at_the_distance_one_who_comes_does() {
        for (name, temper) in tempers() {
            let distance = temper.flight * 0.8;
            for (closing, pace) in [(0.0, 0.0), (0.0, 1.4), (-1.0, 1.4)] {
                let next = next(
                    &temper,
                    Mood::Alert,
                    temper.reaction,
                    Some(&walker(distance, closing, pace)),
                    true,
                    distance,
                );
                assert_ne!(next, Mood::Fleeing, "{name} from {closing}, {pace} m/s");
            }
        }
    }

    #[test]
    fn once_the_walker_has_gone_every_mood_leads_back() {
        for (name, temper) in tempers() {
            for start in [Mood::Alert, Mood::Edging, Mood::Fleeing, Mood::Watching] {
                let mut mood = start;
                for _ in 0..3 {
                    mood = next(&temper, mood, 60.0, None, true, f32::MAX);
                }
                assert_eq!(mood, Mood::Returning, "{name} from {start:?}");
            }
        }
    }
}
