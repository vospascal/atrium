//! The birds in the sky over what the window shows. They belong to the view, not to the map (Pascal,
//! 2026-12-17: "Like fly for 15 sec or so only from a far if moving out of screen it's gone and if zooming it
//! flys out of screen"): while the map is seen from afar a bird comes into sight every now and then somewhere
//! in the window and flies its flight (`habit.rs`), its species by what is under the window (`choice.rs`);
//! one that is out of the window is gone and is not kept
//! or brought back; and when the person comes nearer, the birds in sight roll out of their circles and fly on,
//! out of the window, and no more come.
//!
//! The clock is cut into slots, and whether a bird comes in a slot, when, where in the window and how it flies
//! are numbers that belong to the slot. So what is in the sky is the same whenever it is worked out for a
//! camera that stood still: a picture of a moment has the birds a window left open has. Only where a bird came
//! is kept, as the window may have moved since.

use super::choice::{self, Underfoot};
use super::course::Course;
use super::flight::{chance, Flight, Flying, Visit};
use super::habit::{Habit, Passing, Soaring, DRIFT_MOST, OVER_AT};
use super::outing::Afoot;
use super::{drawn, Species};

/// How many of a gull's circles the window shows across its narrower way, at least, for the map to be seen
/// from afar (by eye: with less room a circle does not fit in the window with a way to fly on, and the bird
/// is gone out of the window in a moment). A gull's circle is 36 m across: from where the window shows 54 m
/// of the birds' level top to bottom, the eye 86 m over them, a gull about 23 pixels wide. The one measure of
/// afar for every species, so adding one does not move the level the others fly at.
const ROOM: f64 = 1.5;

/// The radius of the circle that measures the window's room, in metres: the gull's.
const ROOM_CIRCLE: f64 = 18.0;

/// How high over the ground under the middle of the window the birds fly, in metres, at least (by eye).
/// Above that they fly as high under the eye as leaves the window `ROOM_TO_FLY` of their circles (Pascal,
/// 2026-12-17, of gulls 25 m up seen from 150 m: "i think it needs to fly higher"): the nearer the eye a bird
/// is, the larger it is in the window, and with that room a life-size gull is some 21 pixels wide from
/// wherever the map is looked at. A ceiling of 300 m was tried, and with a map of 70 by 70 tiles whole in the
/// window the gulls were one to three pixels ("i dont see any"); the most is a share of the eye's height
/// now (`OF_THE_EYES_HEIGHT`). The birds are of the view, so over a whole large map they fly a kilometre up,
/// which no gull does.
const ABOVE_GROUND: f64 = 25.0;

/// How many of its circles the window shows of the level a bird flies at, across its narrower way: a little
/// more than `ROOM`, so that the map is seen from afar where the birds fly (by eye).
const ROOM_TO_FLY: f64 = 1.6;

/// The most of the eye's height over the ground the birds fly at (Pascal, 2026-12-17, of gulls 91 m under an
/// eye 1.3 km up: "i think they should fly halve the height"). Where that is further under the eye than their
/// room asks, they fly larger (`View::larger`).
const OF_THE_EYES_HEIGHT: f64 = 0.5;

/// The length of a slot of the clock, in seconds, and the chance a bird comes in one: one every twenty-four
/// seconds or so, each in sight for 20 to 45, so one or two in the window most of the time and never more than
/// four (by eye).
const SLOT: f64 = 12.0;
const COMES: f64 = 0.5;

/// How far past the window's edge a bird is gone at least, in metres. One drawn larger than that is gone when
/// half its wingspan is past the edge, so none is taken away while a wing of it shows.
const PAST_THE_EDGE: f64 = 1.0;

/// The level a crow flies at, as a share of the way from the ground to the birds' level (by eye: lower than
/// the gulls).
const CROW_LOW: f64 = 0.75;

/// How many crows come together: one in this share of the arrivals, two in the next, three in the rest.
const CROWS_ALONE: f64 = 0.45;
const CROWS_TWO: f64 = 0.8;

/// How far behind the one before a crow that comes with it follows, in seconds, at least and at most, and how
/// far to a side of it, in metres at life size, at least and at most.
const FOLLOWS_AFTER: [f64; 2] = [1.1, 2.4];
const FOLLOWS_ASIDE: [f64; 2] = [2.0, 5.0];

/// How many times nearer or further than the view a bird came for the view may get before the bird flies on
/// (by eye): it is flown and drawn so many times life size for the view it came into (`View::larger`).
const OTHER_VIEW: f64 = 1.5;

/// Still air, which the birds of the sky fly in (`Sky::keep`).
const STILL: [f64; 2] = [0.0, 0.0];

/// What the window shows, as the birds over it need it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// The level the birds fly at, in the map's metres up.
    pub up: f64,
    /// The corners of what the window shows of that level, in metres east and north, going round from the
    /// window's top left; none when the window does not show four (the horizon is in it, or the eye is under
    /// the level).
    pub corners: Option<[[f64; 2]; 4]>,
    /// The corners of what the window shows of the ground, the same way round: what is under it.
    pub beneath: Option<[[f64; 2]; 4]>,
    /// The height of the ground under the middle of the window, in metres up.
    pub ground: f64,
    /// Where the eye is, in metres east, north and up.
    pub eye: [f64; 3],
    /// How many times life size the birds that come now fly (`Visit::flown_larger`) and are drawn: 1 while
    /// their level is as near the eye as their room asks, and more where it is held to a share of the eye's
    /// height, by as much as the window shows more of the level than the room, so that a bird is as large
    /// and as fast in the window from wherever the map is looked at.
    pub larger: f64,
}

impl View {
    /// What the window shows of the level the birds fly at: over ground `ground` metres up, the eye at `eye`
    /// (east, north, up), `corners_at` giving the corners of what the window shows of a level. The level is the
    /// highest that leaves the birds their room, no lower than the least and no higher than a share of the
    /// eye's height: what a window shows of a level grows with how far under the eye the level is, so the
    /// room is a distance under the eye, and a level further under it than that shows more than the room.
    pub fn of(
        ground: f64,
        eye: [f64; 3],
        corners_at: impl Fn(f64) -> Option<[[f64; 2]; 4]>,
    ) -> View {
        let lowest = ground + ABOVE_GROUND;
        let low = View {
            up: lowest,
            corners: corners_at(lowest),
            beneath: corners_at(ground),
            ground,
            eye,
            larger: 1.0,
        };
        let room = ROOM_TO_FLY * 2.0 * ROOM_CIRCLE;
        let eye = eye[2];
        let up = match low.shows() {
            Some([across, down]) if eye > lowest => {
                let shown_a_metre_under = across.min(down) / (eye - lowest);
                (eye - room / shown_a_metre_under)
                    .min(ground + (eye - ground) * OF_THE_EYES_HEIGHT)
                    .max(lowest)
            }
            _ => lowest,
        };
        if up == lowest {
            return low;
        }
        let view = View {
            up,
            corners: corners_at(up),
            ..low
        };
        let larger = view
            .shows()
            .map_or(1.0, |[across, down]| (across.min(down) / room).max(1.0));
        View { larger, ..view }
    }

    /// How much of that level the window shows, in metres: along its top or bottom, the shorter, and down its
    /// sides, the shorter.
    fn shows(&self) -> Option<[f64; 2]> {
        let corners = self.corners.as_ref()?;
        let long = |from: usize, to: usize| {
            (corners[to][0] - corners[from][0]).hypot(corners[to][1] - corners[from][1])
        };
        Some([long(0, 1).min(long(3, 2)), long(1, 2).min(long(0, 3))])
    }

    /// Whether the map is seen from afar: birds come, and those in sight stay.
    pub fn afar(&self) -> bool {
        self.shows().is_some_and(|[across, down]| {
            across.min(down) >= ROOM * 2.0 * ROOM_CIRCLE * self.larger
        })
    }

    /// Where a point of the air is in the window: where the eye's ray through it crosses the level the birds
    /// fly at, which the window's corners are of.
    fn shown_at(&self, [east, north, up]: [f64; 3]) -> Option<[f64; 2]> {
        let under = self.eye[2] - up;
        (under > 0.0).then(|| {
            let along = (self.eye[2] - self.up) / under;
            [
                self.eye[0] + (east - self.eye[0]) * along,
                self.eye[1] + (north - self.eye[1]) * along,
            ]
        })
    }
}

/// A bird in the sky: the slot of the clock that brought it (none for one that was asked for), what it is,
/// how many times life size it is drawn, its flight and the moment it comes into sight.
#[derive(Debug, Clone, PartialEq)]
struct Visitor {
    slot: Option<i64>,
    species: Species,
    size: f64,
    flight: Flight,
    came: f64,
    leaving: bool,
}

/// Which birds come by the clock.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Comes {
    #[default]
    Nobody,
    /// Each as what is under the window says.
    Any,
    /// Only those of one species, when the clock would bring a bird at all: a scenario's.
    Only(Species),
}

/// A number between two, by a share from 0 up to 1.
fn between([least, most]: [f64; 2], share: f64) -> f64 {
    least + (most - least) * share
}

/// A soarer's course round `centre` at the view's level, drifting with a wind no faster than `DRIFT_MOST`, its
/// circle beginning half the drift of its circling upwind of there.
fn soaring_from(
    soaring: &Soaring,
    centre: [f64; 2],
    view: &View,
    wind: [f64; 2],
    own: impl Fn(u64) -> f64,
) -> Course {
    let speed = wind[0].hypot(wind[1]);
    let held = if speed > DRIFT_MOST {
        DRIFT_MOST / speed
    } else {
        1.0
    };
    let drift = wind.map(|part| part * held);
    let turns = between(soaring.turns, own(3));
    let circling = turns * std::f64::consts::TAU * soaring.radius / soaring.circles_at;
    let upwind: [f64; 2] =
        std::array::from_fn(|way| centre[way] - drift[way] * view.larger * circling / 2.0);
    soaring
        .course(upwind, view.up, soaring.radius, drift, own)
        .flown_larger(view.larger)
}

/// A crow asked for: it comes in at the side of the window it flies away from, and is over `place` a few
/// seconds after.
fn passing_over(
    passing: &Passing,
    place: [f64; 2],
    view: &View,
    heading: f64,
    own: impl Fn(u64) -> f64,
) -> Course {
    let up = view.ground + (view.up - view.ground) * CROW_LOW;
    passing
        .course(
            [place[0], place[1], up],
            heading * std::f64::consts::TAU,
            own,
        )
        .flown_larger(view.larger)
        .over(place, OVER_AT)
}

/// The birds in the sky now, the moment they were last kept to, and how many were asked for so far.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sky {
    visitors: Vec<Visitor>,
    kept_to: Option<f64>,
    asked: i64,
}

/// A bird that came because it was asked for (`Sky::call`): the middle of its circle and how high it flies,
/// in the map's metres, how many times life size it is drawn, how long its visit lasts in seconds, and
/// whether the map is seen from too near for its circle, so that it flies straight on out of the window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Called {
    pub place: [f64; 2],
    pub up: f64,
    pub size: f64,
    pub lasts: f64,
    pub flies_on_at_once: bool,
}

/// A bird in sight: what it is, how it flies, how long it has been in sight and how many times life size it
/// is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InSight {
    pub species: Species,
    pub flying: Flying,
    pub into: f64,
    pub size: f64,
    pub afoot: Afoot,
    /// How light it is, as a share of its picture.
    pub coat: f64,
}

/// What a slot of the clock brings, if a bird comes in it: the moment, where in the room the window has for
/// it as shares across and down, the number its species is picked by, the three numbers its visit has of its
/// own, and the one its size has.
struct Arrival {
    moment: f64,
    room: [f64; 2],
    species: f64,
    own: [f64; 3],
    large: f64,
}

fn arrival(slot: i64) -> Option<Arrival> {
    let own = |salt: u64| chance([0.0, 0.0], slot, salt);
    (own(1) < COMES).then(|| Arrival {
        moment: (slot as f64 + own(2)) * SLOT,
        room: [own(3), own(4)],
        species: own(5),
        own: [own(6), own(7), own(8)],
        large: own(9),
    })
}

/// The point of a four-cornered shape at shares across and down it, its corners going round from the first.
pub fn within(corners: &[[f64; 2]; 4], [across, down]: [f64; 2]) -> [f64; 2] {
    std::array::from_fn(|axis| {
        let top = corners[0][axis] + (corners[1][axis] - corners[0][axis]) * across;
        let bottom = corners[3][axis] + (corners[2][axis] - corners[3][axis]) * across;
        top + (bottom - top) * down
    })
}

/// Whether a point is in a four-cornered shape or within `past` metres of it (for a shape with no dent, its
/// corners going round either way: off its corners a little more is taken as near).
fn shown(corners: &[[f64; 2]; 4], point: [f64; 2], past: f64) -> bool {
    let cross = |from: [f64; 2], to: [f64; 2], point: [f64; 2]| {
        (to[0] - from[0]) * (point[1] - from[1]) - (to[1] - from[1]) * (point[0] - from[0])
    };
    let middle = within(corners, [0.5, 0.5]);
    (0..4).all(|corner| {
        let (from, to) = (corners[corner], corners[(corner + 1) % 4]);
        let long = (to[0] - from[0]).hypot(to[1] - from[1]).max(1e-9);
        // how far the point is to the side of this edge the middle is on
        let side = cross(from, to, middle).signum();
        cross(from, to, point) * side / long >= -past
    })
}

/// How a course or a visit comes into a window: where, as shares of it, and which way it sets off.
struct Entry {
    at: [f64; 2],
    heading: f64,
}

/// A crow comes in at one side of the window and goes out at the other, somewhere along each.
fn across_the_window(corners: &[[f64; 2]; 4], room: [f64; 2], own: [f64; 3]) -> Entry {
    let along = 0.2 + 0.6 * room[1];
    let towards = 0.2 + 0.6 * own[0];
    let side = (room[0] * 4.0) as u32;
    let (from, to) = match side {
        0 => ([0.08, along], [0.92, towards]),
        1 => ([0.92, along], [0.08, towards]),
        2 => ([along, 0.08], [towards, 0.92]),
        _ => ([along, 0.92], [towards, 0.08]),
    };
    let (at, to) = (within(corners, from), within(corners, to));
    Entry {
        at,
        heading: (to[1] - at[1]).atan2(to[0] - at[0]),
    }
}

impl Sky {
    /// The sky brought to `seconds` of the clock for what the window shows now, over `underfoot`, in a wind
    /// (metres a second east and north). Seen from afar, the birds whose moment has come since it was last
    /// kept come into sight where the window is now, if birds come by the clock (`comes`). Not from afar,
    /// those in sight are told to make off. A bird whose flight is over or that is out of the window is gone.
    /// When the clock was put back, or on by more than a flight lasts, the sky is made anew: with the birds
    /// that would have come while a flight lasts had the window been where it is, and those that were asked
    /// for and are still on theirs.
    ///
    /// The gulls and the crows fly in still air, whatever the map's wind: the window shows 58 m of their
    /// level however far the map is seen from, and a circle that went with a wind of 4 m/s was out of it, and
    /// the bird gone, in ten seconds (Pascal: "they are gone to fast"). A soaring bird drifts with the wind,
    /// slowed to `DRIFT_MOST`.
    pub fn keep(
        &mut self,
        seconds: f64,
        view: &View,
        comes: Comes,
        underfoot: &Underfoot,
        wind: [f64; 2],
    ) {
        let longest = Species::ALL
            .into_iter()
            .map(|species| {
                let habit = &species.form().habit;
                habit.longest(habit.circles_round().unwrap_or(0.0))
            })
            .fold(0.0, f64::max)
            + FOLLOWS_AFTER[1] * 2.0;
        let since = match self.kept_to {
            Some(kept) if kept <= seconds && seconds - kept <= longest => kept,
            _ => {
                self.visitors.retain(|visitor| visitor.slot.is_none());
                seconds - longest
            }
        };
        self.kept_to = Some(seconds);
        if let (true, Some(corners), Some(shows)) = (view.afar(), &view.corners, view.shows()) {
            let slots = (since / SLOT).floor() as i64..=(seconds / SLOT).floor() as i64;
            for slot in slots.filter(|_| comes != Comes::Nobody) {
                let Some(arrival) = arrival(slot) else {
                    continue;
                };
                let comes_now = arrival.moment > since && arrival.moment <= seconds;
                if !comes_now
                    || self
                        .visitors
                        .iter()
                        .any(|visitor| visitor.slot == Some(slot))
                {
                    continue;
                }
                let species = match comes {
                    Comes::Only(species) => species,
                    _ => {
                        let beneath = view.beneath.map(|beneath| underfoot.under(&beneath));
                        choice::picked(
                            choice::weights(&beneath.unwrap_or_default()),
                            arrival.species,
                        )
                    }
                };
                self.come(slot, species, &arrival, view, corners, shows, wind);
            }
        }
        // a bird makes off when the window has no room, and when it came for a view much nearer or further
        // than this one: it is flown and drawn for that view, not this
        let afar = view.afar();
        for visitor in self.visitors.iter_mut().filter(|visitor| !visitor.leaving) {
            let as_it_came = view.larger / visitor.flight.larger();
            if !afar || !(1.0 / OTHER_VIEW..=OTHER_VIEW).contains(&as_it_came) {
                visitor.flight = visitor.flight.leaving_from(seconds - visitor.came);
                visitor.leaving = true;
            }
        }
        self.visitors.retain(|visitor| {
            let into = seconds - visitor.came;
            // one that follows another has not come yet, and none comes once the view is nearer
            if into < 0.0 {
                return !visitor.leaving;
            }
            visitor.flight.at(into, STILL).is_some_and(|flying| {
                let past = PAST_THE_EDGE.max(visitor.species.form().span * visitor.size / 2.0);
                view.corners.as_ref().is_none_or(|corners| {
                    view.shown_at(flying.at)
                        .is_some_and(|point| shown(corners, point, past))
                })
            })
        });
    }

    /// The bird, or birds, of a species that a slot of the clock brings into the window.
    #[allow(clippy::too_many_arguments)]
    fn come(
        &mut self,
        slot: i64,
        species: Species,
        arrival: &Arrival,
        view: &View,
        corners: &[[f64; 2]; 4],
        shows: [f64; 2],
        wind: [f64; 2],
    ) {
        let Arrival {
            moment,
            room,
            own,
            large,
            ..
        } = *arrival;
        let size = drawn(large) * view.larger;
        // the numbers a course has of its own, apart from the gull's
        let more = move |salt: u64| chance([1.0, 0.0], slot, salt);
        // the middle of a circle is a radius and the edge's margin from every side of the window
        let centred = |radius: f64| {
            let where_in: [f64; 2] = std::array::from_fn(|way| {
                let edge = ((radius + PAST_THE_EDGE) * view.larger / shows[way]).min(0.5);
                edge + (1.0 - 2.0 * edge) * room[way]
            });
            within(corners, where_in)
        };
        let mut arrive = |flight: Flight, came: f64, size: f64| {
            self.visitors.push(Visitor {
                slot: Some(slot),
                species,
                size,
                flight,
                came,
                leaving: false,
            });
        };
        match species.form().habit {
            Habit::Visits { manner, radius } => {
                let visit = Visit::new(centred(radius), view.up, radius, &manner, own)
                    .flown_larger(view.larger);
                arrive(Flight::Visit(visit), moment, size);
            }
            Habit::Soars(soaring) => {
                let course = soaring_from(&soaring, centred(soaring.radius), view, wind, more);
                arrive(Flight::Course(course), moment, size);
            }
            Habit::Passes(passing) => {
                let entry = across_the_window(corners, room, own);
                let up = view.ground + (view.up - view.ground) * CROW_LOW;
                let crows = match own[1] {
                    alone if alone < CROWS_ALONE => 1,
                    two if two < CROWS_TWO => 2,
                    _ => 3,
                };
                let mut came = moment;
                for crow in 0..crows {
                    // each after the one before, a little to a side of it, beating in its own time
                    let salt = 40 + 3 * crow as u64;
                    let aside = if crow == 0 {
                        0.0
                    } else {
                        came += between(FOLLOWS_AFTER, more(salt));
                        let side = if more(salt + 1) < 0.5 { 1.0 } else { -1.0 };
                        side * between(FOLLOWS_ASIDE, more(salt + 2)) * view.larger
                    };
                    let (sin, cos) = entry.heading.sin_cos();
                    let at = [entry.at[0] - aside * sin, entry.at[1] + aside * cos, up];
                    let course = passing
                        .course(at, entry.heading, |salt| {
                            // the followers hold the leader's course, and only beat out of step with it
                            if salt == 16 {
                                chance([2.0, crow as f64], slot, salt)
                            } else {
                                more(salt)
                            }
                        })
                        .flown_larger(view.larger);
                    arrive(Flight::Course(course), came, size);
                }
            }
        }
    }

    /// A bird of a species comes into sight now, at `seconds` of the clock, because it was asked for: a gull, a
    /// buzzard or a stork circling round `at`, and a crow passing over it, or over the middle of what the
    /// window shows, at the level the view's birds fly at, drawn `size` times life size (its own if not said),
    /// and as much larger as the view's birds are. It comes whatever the clock brings and however near the map
    /// is seen from; after that it is a bird of the sky as the others are: gone when out of the window, and
    /// making off where the window has no room. Each bird asked for has numbers of its own, so one after
    /// another they fly each their way.
    pub fn call(
        &mut self,
        species: Species,
        size: Option<f64>,
        at: Option<[f64; 2]>,
        seconds: f64,
        view: &View,
        wind: [f64; 2],
    ) -> Result<Called, String> {
        let place = match (at, &view.corners) {
            (Some(at), _) => at,
            (None, Some(corners)) => within(corners, [0.5, 0.5]),
            (None, None) => return Err(
                "the horizon is in the window, so it has no middle to come to: say where with `at`"
                    .to_string(),
            ),
        };
        self.asked += 1;
        let asked = self.asked;
        let own = move |salt: u64| chance([0.0, 0.0], asked, salt);
        let flight = match species.form().habit {
            Habit::Visits { manner, radius } => Flight::Visit(
                Visit::new(place, view.up, radius, &manner, [own(11), own(12), own(13)])
                    .flown_larger(view.larger),
            ),
            Habit::Soars(soaring) => {
                Flight::Course(soaring_from(&soaring, place, view, wind, |salt| {
                    own(salt + 30)
                }))
            }
            Habit::Passes(passing) => {
                Flight::Course(passing_over(&passing, place, view, own(11), |salt| {
                    own(salt + 30)
                }))
            }
        };
        let size = size.unwrap_or_else(|| drawn(own(14)));
        let lasts = flight.lasts();
        self.visitors.push(Visitor {
            slot: None,
            species,
            size: size * view.larger,
            flight,
            came: seconds,
            leaving: false,
        });
        Ok(Called {
            place,
            up: view.up,
            size,
            lasts,
            flies_on_at_once: !view.afar(),
        })
    }

    /// Whether a bird is in the sky.
    pub fn any(&self) -> bool {
        !self.visitors.is_empty()
    }

    /// The birds in the sky at `seconds` of the clock, which is the moment it was last kept to or a little
    /// after.
    pub fn flying(&self, seconds: f64) -> Vec<InSight> {
        self.visitors
            .iter()
            .filter_map(|visitor| {
                let into = seconds - visitor.came;
                Some(InSight {
                    species: visitor.species,
                    flying: visitor.flight.at(into, STILL)?,
                    into,
                    size: visitor.size,
                    afoot: Afoot::default(),
                    coat: 1.0,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    impl Sky {
        /// Kept for a window over no tiles, where only gulls come, in still air.
        fn kept(&mut self, seconds: f64, view: &View, come: bool) {
            let comes = if come { Comes::Any } else { Comes::Nobody };
            self.keep(seconds, view, comes, &Underfoot::default(), STILL);
        }

        fn asked_for(
            &mut self,
            species: Species,
            size: Option<f64>,
            at: Option<[f64; 2]>,
            seconds: f64,
            view: &View,
        ) -> Result<Called, String> {
            self.call(species, size, at, seconds, view, STILL)
        }
    }

    /// A window looking straight down at a square of the level the birds fly at, `across` metres wide, with
    /// its middle at `middle`.
    fn looking_down(middle: [f64; 2], across: f64) -> View {
        let half = across / 2.0;
        let corners = Some([
            [middle[0] - half, middle[1] + half],
            [middle[0] + half, middle[1] + half],
            [middle[0] + half, middle[1] - half],
            [middle[0] - half, middle[1] - half],
        ]);
        View {
            up: 40.0,
            larger: 1.0,
            corners,
            beneath: corners,
            ground: 0.0,
            eye: [middle[0], middle[1], 200.0],
        }
    }

    /// A sky kept from 0 to `seconds` in steps of a frame, the window standing still.
    fn kept_to(seconds: f64, view: &View) -> Sky {
        let mut sky = Sky::default();
        for frame in 0..=(seconds * 60.0).round() as usize {
            sky.kept(frame as f64 / 60.0, view, true);
        }
        sky
    }

    #[test]
    fn from_afar_a_bird_comes_every_twenty_four_seconds_or_so_and_one_or_two_are_in_the_window() {
        let view = looking_down([0.0, 0.0], 400.0);
        let mut sky = Sky::default();
        let (mut came, mut counted, mut seen) = (std::collections::BTreeSet::new(), 0, 0);
        for tenth in 0..36_000 {
            let seconds = f64::from(tenth) / 10.0;
            sky.kept(seconds, &view, true);
            came.extend(sky.visitors.iter().map(|visitor| visitor.slot));
            counted += sky.flying(seconds).len();
            seen += 1;
        }
        // an hour: 300 slots, a bird in about half of them
        assert!((120..=180).contains(&came.len()), "{}", came.len());
        let mean = counted as f64 / f64::from(seen);
        assert!((0.9..1.6).contains(&mean), "{mean}");
    }

    #[test]
    fn a_bird_comes_into_sight_inside_the_window_and_flies_at_the_views_level() {
        let view = looking_down([500.0, -300.0], 200.0);
        let mut sky = Sky::default();
        let mut slots = std::collections::BTreeSet::new();
        for tenth in 0..12_000 {
            let seconds = f64::from(tenth) / 10.0;
            sky.kept(seconds, &view, true);
            for visitor in &sky.visitors {
                if slots.insert(visitor.slot) {
                    // just come: hardly seen yet, and all of its circle inside the window
                    let place = visitor.flight.at(0.0, STILL).unwrap();
                    assert!(seconds - visitor.came < 0.1001);
                    assert!(sky
                        .flying(seconds)
                        .iter()
                        .any(|bird| bird.flying.seen < 0.02 && bird.into < 0.1001));
                    assert!((place.at[0] - 500.0).abs() < 100.0 - PAST_THE_EDGE + 1e-9);
                    assert!((place.at[1] + 300.0).abs() < 100.0 - PAST_THE_EDGE + 1e-9);
                    assert_eq!(place.at[2], 40.0);
                }
            }
        }
        assert!(slots.len() > 30);
    }

    #[test]
    fn a_bird_out_of_the_window_is_gone_and_does_not_come_back() {
        let view = looking_down([0.0, 0.0], 400.0);
        let seconds = (0..2000)
            .map(|tenth| f64::from(tenth) / 10.0)
            .find(|seconds| kept_to(*seconds, &view).any())
            .unwrap()
            + 2.0;
        let mut sky = kept_to(seconds, &view);
        let before = sky.visitors.clone();
        assert!(!before.is_empty());
        // the person moves the map a kilometre: every bird is out of the window
        sky.kept(seconds + 0.02, &looking_down([1000.0, 0.0], 400.0), true);
        assert!(!sky.any());
        // and moving back does not bring them back
        sky.kept(seconds + 0.04, &view, true);
        assert!(!sky.any());
        // a bird that only flew out of a window that stood still is gone the same way
        let small = looking_down([0.0, 0.0], 60.0);
        let mut sky = Sky::default();
        let mut gone = 0;
        for tenth in 0..24_000 {
            let seconds = f64::from(tenth) / 10.0;
            let had: Vec<Option<i64>> = sky.visitors.iter().map(|visitor| visitor.slot).collect();
            sky.kept(seconds, &small, true);
            for InSight { flying, .. } in sky.flying(seconds) {
                // gone once half its wingspan, at the largest it is drawn, is past the window's edge
                let past = 30.0 + 1.36 * 3.5 / 2.0 + 1e-9;
                assert!(flying.at[0].abs() <= past && flying.at[1].abs() <= past);
            }
            gone += had
                .iter()
                .filter(|slot| !sky.visitors.iter().any(|visitor| visitor.slot == **slot))
                .count();
        }
        assert!(gone > 50, "{gone}");
    }

    #[test]
    fn coming_nearer_no_bird_comes_and_those_in_sight_fly_on_out_of_the_window() {
        let far = looking_down([0.0, 0.0], 400.0);
        // a moment a bird has circled for two seconds and has seconds of circling to go
        let (seconds, mut sky) = (0..3000)
            .map(|tenth| f64::from(tenth) / 10.0)
            .map(|seconds| (seconds, kept_to(seconds, &far)))
            .find(|(seconds, sky)| {
                sky.flying(*seconds)
                    .iter()
                    .any(|bird| bird.flying.flapping == 0.0 && (2.0..3.0).contains(&bird.into))
            })
            .unwrap();
        // the person zooms in: the window shows 30 m of the birds' level, less than a circle
        let at = sky.flying(seconds)[0].flying.at;
        let near = looking_down([at[0], at[1]], 30.0);
        assert!(!near.afar());
        let mut last = sky.flying(seconds)[0].flying;
        let mut flew_on = false;
        for frame in 1..=600 {
            let now = seconds + f64::from(frame) / 60.0;
            sky.kept(now, &near, true);
            let Some(InSight { flying, .. }) = sky.flying(now).first().copied() else {
                break;
            };
            // without a jump, and after its roll out level and flapping
            assert!((flying.at[0] - last.at[0]).hypot(flying.at[1] - last.at[1]) < 0.25);
            assert!(
                (flying.bank - last.bank).abs() < 0.05
                    && (flying.flapping - last.flapping).abs() < 0.1
            );
            if frame > 60 {
                assert_eq!((flying.flapping, flying.bank), (1.0, 0.0));
                flew_on = true;
            }
            last = flying;
        }
        assert!(flew_on);
        // it is gone within the few seconds 12 m/s takes out of 30 m, and no other comes for a minute
        for frame in 0..3600 {
            let now = seconds + 4.0 + f64::from(frame) / 60.0;
            sky.kept(now, &near, true);
            assert!(!sky.any(), "{now}");
        }
        // and from afar again they come again
        let mut came = false;
        for frame in 0..3600 {
            let now = seconds + 64.0 + f64::from(frame) / 60.0;
            sky.kept(now, &far, true);
            came |= sky.any();
        }
        assert!(came);
    }

    #[test]
    fn a_picture_of_a_moment_has_the_birds_a_window_left_open_has() {
        let view = looking_down([120.0, 40.0], 400.0);
        for seconds in [0.0, 7.3, 33.5, 61.0, 250.0] {
            let mut open = Sky::default();
            for frame in 0..=(seconds * 60.0_f64).round() as usize {
                open.kept(frame as f64 / 60.0, &view, true);
            }
            let mut picture = Sky::default();
            picture.kept(seconds, &view, true);
            assert_eq!(open.flying(seconds), picture.flying(seconds), "{seconds}");
        }
        // and a clock put back makes the sky anew, as does one put far on
        let mut sky = kept_to(100.0, &view);
        sky.kept(33.5, &view, true);
        let mut picture = Sky::default();
        picture.kept(33.5, &view, true);
        assert_eq!(sky.flying(33.5), picture.flying(33.5));
    }

    #[test]
    fn the_map_is_seen_from_afar_when_the_window_has_room_for_a_circle_and_a_half() {
        // a gull's circle is 36 m across: 54 m of the birds' level is room, less is not, either way of the window
        assert!(looking_down([0.0, 0.0], 54.0).afar());
        assert!(!looking_down([0.0, 0.0], 53.0).afar());
        let wide = View {
            corners: Some([[0.0, 40.0], [300.0, 40.0], [300.0, 0.0], [0.0, 0.0]]),
            ..looking_down([0.0, 0.0], 40.0)
        };
        assert_eq!(wide.shows(), Some([300.0, 40.0]));
        assert!(!wide.afar());
    }

    /// What a window looking straight down from `eye` metres up shows of a level: 0.63 m top to bottom and
    /// 1.0 m across for each metre the level is under the eye, the map window's.
    fn from_above(eye: f64) -> impl Fn(f64) -> Option<[[f64; 2]; 4]> {
        move |level| {
            let under = eye - level;
            (under > 0.0).then(|| {
                let (across, down) = (0.5 * under, 0.315 * under);
                [
                    [-across, down],
                    [across, down],
                    [across, -down],
                    [-across, -down],
                ]
            })
        }
    }

    #[test]
    fn the_birds_fly_as_high_as_leaves_them_room_from_the_least_to_half_the_eyes_height() {
        // a gull's circle is 36 m across and it is left 1.6 of them: 57.6 m, which the window shows 91.4 m
        // under the eye
        let room = 1.6 * 36.0;
        let view = View::of(10.0, [0.0, 0.0, 160.0], from_above(160.0));
        assert!(
            (view.up - 10.0 - (150.0 - room / 0.63)).abs() < 1e-9,
            "{}",
            view.up
        );
        let shows = view.shows().unwrap();
        assert!((shows[1] - room).abs() < 1e-9 && shows[0] > shows[1]);
        assert!(view.afar() && (view.larger - 1.0).abs() < 1e-9);
        // from near, the least: 25 m over the ground, and the map is not seen from afar
        for eye in [20.0, 60.0, 110.0] {
            let view = View::of(10.0, [0.0, 0.0, eye + 10.0], from_above(eye + 10.0));
            assert_eq!((view.up, view.larger), (35.0, 1.0));
            assert!(!view.afar(), "{eye}");
        }
        // just from afar the birds are at the least still
        let view = View::of(0.0, [0.0, 0.0, 112.0], from_above(112.0));
        assert!(view.afar() && view.up == 25.0);
        // from over 183 m they fly at half the eye's height, and as much larger as the window shows more of
        // that level than their room: a whole large map in the window has them as large as a small one
        for eye in [250.0, 2500.0] {
            let view = View::of(10.0, [0.0, 0.0, eye + 10.0], from_above(eye + 10.0));
            assert!(
                (view.up - 10.0 - eye / 2.0).abs() < 1e-9,
                "{eye}: {}",
                view.up
            );
            let shows = view.shows().unwrap();
            assert!((view.larger - shows[1] / room).abs() < 1e-9 && view.larger > 1.3);
            assert!(view.afar());
        }
        // with the horizon in the window there is no level to raise them to
        let view = View::of(0.0, [0.0, 0.0, 500.0], |_| None);
        assert_eq!((view.up, view.afar()), (25.0, false));
    }

    #[test]
    fn a_bird_of_a_far_view_is_flown_and_drawn_larger_and_flies_on_when_the_view_comes_much_nearer()
    {
        let far = View::of(0.0, [0.0, 0.0, 2000.0], from_above(2000.0));
        let mut sky = Sky::default();
        let called = sky
            .asked_for(Species::HerringGull, Some(2.0), None, 0.0, &far)
            .unwrap();
        assert_eq!((called.size, called.up), (2.0, 1000.0));
        sky.kept(5.0, &far, false);
        let bird = sky.flying(5.0)[0];
        assert!((bird.size - 2.0 * far.larger).abs() < 1e-9 && far.larger > 10.0);
        // its circle is as much wider: it is a circle's radius from where it came
        let from = (bird.flying.at[0]).hypot(bird.flying.at[1]);
        assert!((from - 18.0 * far.larger).abs() < 1e-6, "{from}");
        assert!(!sky.visitors[0].leaving);
        // a little nearer it stays; from half as far it flies on
        sky.kept(
            5.5,
            &View::of(0.0, [0.0, 0.0, 1700.0], from_above(1700.0)),
            false,
        );
        assert!(!sky.visitors[0].leaving);
        sky.kept(
            6.0,
            &View::of(0.0, [0.0, 0.0, 1000.0], from_above(1000.0)),
            false,
        );
        assert!(sky.visitors.first().is_none_or(|visitor| visitor.leaving));
    }

    #[test]
    fn a_bird_asked_for_comes_now_in_the_middle_of_the_window_whatever_the_clock_brings() {
        let view = looking_down([500.0, -300.0], 200.0);
        let mut sky = Sky::default();
        // no bird comes by the clock, and the sky was never kept: one asked for is there at once
        let called = sky
            .asked_for(Species::HerringGull, Some(3.0), None, 100.0, &view)
            .unwrap();
        assert_eq!(called.place, [500.0, -300.0]);
        assert_eq!((called.up, called.size), (view.up, 3.0));
        assert!(!called.flies_on_at_once && (19.5..46.0).contains(&called.lasts));
        for frame in 0..=((called.lasts + 2.0) * 30.0) as u32 {
            let now = 100.0 + f64::from(frame) / 30.0;
            sky.kept(now, &view, false);
            let in_sight = sky.flying(now);
            assert_eq!(
                in_sight.len(),
                usize::from(now - 100.0 < called.lasts),
                "{now}"
            );
            assert!(in_sight.iter().all(|bird| bird.size == 3.0));
        }
        // the next has numbers of its own and a size of its own, one of its species'; said where, it comes there
        let next = sky
            .asked_for(
                Species::HerringGull,
                None,
                Some([520.0, -310.0]),
                200.0,
                &view,
            )
            .unwrap();
        assert_eq!(next.place, [520.0, -310.0]);
        assert_ne!(next.lasts, called.lasts);
        let sizes: Vec<f64> = (0..40)
            .map(|_| {
                sky.asked_for(Species::HerringGull, None, None, 200.0, &view)
                    .unwrap()
                    .size
            })
            .chain([next.size])
            .collect();
        assert!(sizes.iter().all(|size| (1.5..=3.5).contains(size)));
        let least = sizes.iter().copied().fold(f64::MAX, f64::min);
        let most = sizes.iter().copied().fold(f64::MIN, f64::max);
        assert!(least < 1.8 && most > 3.2, "{least} to {most}");
        // seen from too near for its circle it comes all the same, and flies straight on
        let near = looking_down([500.0, -300.0], 50.0);
        let mut sky = Sky::default();
        let called = sky
            .asked_for(Species::HerringGull, None, None, 0.0, &near)
            .unwrap();
        assert!(called.flies_on_at_once);
        sky.kept(0.5, &near, true);
        assert_eq!(sky.flying(0.5).len(), 1);
        // and with the horizon in the window it has to be told where
        let horizon = View {
            up: 25.0,
            corners: None,
            ..looking_down([0.0, 0.0], 40.0)
        };
        assert!(sky
            .asked_for(Species::HerringGull, None, None, 0.0, &horizon)
            .is_err());
        assert!(sky
            .asked_for(Species::HerringGull, None, Some([0.0, 0.0]), 0.0, &horizon)
            .is_ok());
    }

    #[test]
    fn with_the_horizon_in_the_window_no_bird_comes() {
        let view = View {
            corners: None,
            ..looking_down([0.0, 0.0], 400.0)
        };
        assert!(!view.afar());
        let mut sky = Sky::default();
        for second in 0..600 {
            sky.kept(f64::from(second), &view, true);
            assert!(!sky.any());
        }
    }

    #[test]
    fn a_point_is_shown_inside_a_shape_and_a_little_past_its_edge_whichever_way_its_corners_go() {
        let corners = [[0.0, 10.0], [20.0, 10.0], [30.0, 0.0], [-10.0, 0.0]];
        let other_way = [corners[3], corners[2], corners[1], corners[0]];
        for corners in [corners, other_way] {
            assert!(shown(&corners, [10.0, 5.0], 0.0));
            assert!(!shown(&corners, [10.0, 10.5], 0.0));
            assert!(shown(&corners, [10.0, 10.5], 1.0));
            assert!(!shown(&corners, [10.0, 11.5], 1.0));
            assert!(!shown(&corners, [40.0, 5.0], 1.0));
        }
        assert_eq!(within(&corners, [0.5, 0.5]), [10.0, 5.0]);
        assert_eq!(within(&corners, [0.0, 1.0]), [-10.0, 0.0]);
    }

    /// A sky that only one species comes into, kept an hour at a tenth of a second: how many are in sight at
    /// each step, and each bird's last moment in it.
    fn an_hour_of(species: Species, view: &View) -> (Vec<usize>, Vec<([f64; 3], f64)>) {
        let mut sky = Sky::default();
        let (mut counted, mut gone) = (Vec::new(), Vec::new());
        let mut before: Vec<(Option<i64>, f64, Flying)> = Vec::new();
        for tenth in 0..36_000 {
            let seconds = f64::from(tenth) / 10.0;
            sky.keep(
                seconds,
                view,
                Comes::Only(species),
                &Underfoot::default(),
                [3.0, -2.0],
            );
            let now: Vec<(Option<i64>, f64, Flying)> = sky
                .visitors
                .iter()
                .filter_map(|visitor| {
                    let flying = visitor.flight.at(seconds - visitor.came, STILL)?;
                    Some((visitor.slot, visitor.came, flying))
                })
                .collect();
            for (slot, came, flying) in &before {
                if !now.iter().any(|bird| (bird.0, bird.1) == (*slot, *came)) {
                    gone.push((flying.at, flying.seen));
                }
            }
            counted.push(now.len());
            before = now;
        }
        (counted, gone)
    }

    #[test]
    fn of_any_species_a_few_are_in_sight_at_most_and_none_is_taken_away_while_it_is_seen() {
        let view = looking_down([0.0, 0.0], 130.0);
        for species in Species::ALL {
            let (counted, gone) = an_hour_of(species, &view);
            let mean = counted.iter().sum::<usize>() as f64 / counted.len() as f64;
            let most = counted.iter().copied().max().unwrap();
            assert!((0.4..2.5).contains(&mean), "{species:?}: {mean}");
            assert!(most <= 7, "{species:?}: {most}");
            assert!(gone.len() > 50, "{species:?}: {}", gone.len());
            for (at, seen) in gone {
                // at the window's edge or past it (a tenth of a second is a metre or two of flight), or
                // faded away
                let point = view.shown_at(at).unwrap();
                let inside = shown(&view.corners.unwrap(), point, -2.0);
                assert!(!inside || seen < 0.15, "{species:?}: {at:?} {seen}");
            }
        }
    }

    #[test]
    fn crows_come_alone_and_in_twos_and_threes_strung_out() {
        let view = looking_down([0.0, 0.0], 300.0);
        let mut sky = Sky::default();
        let mut groups: std::collections::BTreeMap<i64, Vec<(f64, f64)>> = Default::default();
        for tenth in 0..36_000 {
            let seconds = f64::from(tenth) / 10.0;
            sky.keep(
                seconds,
                &view,
                Comes::Only(Species::CarrionCrow),
                &Underfoot::default(),
                STILL,
            );
            for visitor in &sky.visitors {
                let slot = visitor.slot.unwrap();
                let group = groups.entry(slot).or_default();
                if !group.iter().any(|(came, _)| *came == visitor.came) {
                    let heading = visitor.flight.at(0.0, STILL).unwrap().heading;
                    group.push((visitor.came, heading));
                }
            }
        }
        for many in 1..=3 {
            let of_many = groups.values().filter(|group| group.len() == many).count();
            assert!(of_many * 8 > groups.len(), "{many}: {of_many}");
        }
        for group in groups.values() {
            for two in group.windows(2) {
                let apart = two[1].0 - two[0].0;
                assert!((1.0..2.5).contains(&apart), "{apart}");
                // the follower holds the leader's way
                assert!((two[1].1 - two[0].1).abs() < 1e-9, "{two:?}");
            }
        }
    }
}
