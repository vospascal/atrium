//! The birds in the sky over what the window shows. They belong to the view, not to the map (Pascal,
//! 2026-12-17: "Like fly for 15 sec or so only from a far if moving out of screen it's gone and if zooming it
//! flys out of screen"): while the map is seen from afar a bird comes into sight every now and then somewhere
//! in the window and flies its visit (`flight::Visit`); one that is out of the window is gone and is not kept
//! or brought back; and when the person comes nearer, the birds in sight roll out of their circles and fly on,
//! out of the window, and no more come.
//!
//! The clock is cut into slots, and whether a bird comes in a slot, when, where in the window and how it flies
//! are numbers that belong to the slot. So what is in the sky is the same whenever it is worked out for a
//! camera that stood still: a picture of a moment has the birds a window left open has. Only where a bird came
//! is kept, as the window may have moved since.

use super::flight::{chance, Flying, Visit};
use super::Species;

/// How many of a bird's circles the window shows across its narrower way, at least, for the map to be seen
/// from afar (by eye: with less room a circle does not fit in the window with a way to fly on, and the bird
/// is gone out of the window in a moment). A gull's circle is 36 m across: from where the window shows 54 m
/// of the birds' level top to bottom, the eye 86 m over them, a gull about 23 pixels wide.
const ROOM: f64 = 1.5;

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

/// How far past the window's edge a bird is gone, in metres: half a gull's wingspan and a little.
const PAST_THE_EDGE: f64 = 1.0;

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
    /// How many times life size the birds that come now fly (`Visit::flown_larger`) and are drawn: 1 while
    /// their level is as near the eye as their room asks, and more where it is held to a share of the eye's
    /// height, by as much as the window shows more of the level than the room, so that a bird is as large
    /// and as fast in the window from wherever the map is looked at.
    pub larger: f64,
}

impl View {
    /// What the window shows of the level the birds fly at: over ground `ground` metres up, the eye `eye`
    /// metres up, `corners_at` giving the corners of what the window shows of a level. The level is the
    /// highest that leaves the birds their room, no lower than the least and no higher than a share of the
    /// eye's height: what a window shows of a level grows with how far under the eye the level is, so the
    /// room is a distance under the eye, and a level further under it than that shows more than the room.
    pub fn of(ground: f64, eye: f64, corners_at: impl Fn(f64) -> Option<[[f64; 2]; 4]>) -> View {
        let lowest = ground + ABOVE_GROUND;
        let low = View {
            up: lowest,
            corners: corners_at(lowest),
            larger: 1.0,
        };
        let widest = Species::ALL
            .into_iter()
            .map(|species| species.form().circles_round)
            .fold(0.0, f64::max);
        let room = ROOM_TO_FLY * 2.0 * widest;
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
            larger: 1.0,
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

    /// Whether the map is seen from afar: a bird that circles round `radius` metres comes, and those in sight
    /// stay.
    fn afar_for(&self, radius: f64) -> bool {
        self.shows()
            .is_some_and(|[across, down]| across.min(down) >= ROOM * 2.0 * radius * self.larger)
    }

    /// Whether the map is seen from afar for a bird of some species.
    pub fn afar(&self) -> bool {
        Species::ALL
            .into_iter()
            .any(|species| self.afar_for(species.form().circles_round))
    }
}

/// A bird in the sky: the slot of the clock that brought it (none for one that was asked for), what it is,
/// how many times life size it is drawn, its visit and the moment it came into sight.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Visitor {
    slot: Option<i64>,
    species: Species,
    size: f64,
    visit: Visit,
    came: f64,
    leaving: bool,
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
}

/// What a slot of the clock brings, if a bird comes in it: the moment, where in the room the window has for
/// its circle as shares across and down, which species, the three numbers its visit has of its own, and the
/// one its size has.
struct Arrival {
    moment: f64,
    room: [f64; 2],
    species: Species,
    own: [f64; 3],
    large: f64,
}

fn arrival(slot: i64) -> Option<Arrival> {
    let own = |salt: u64| chance([0.0, 0.0], slot, salt);
    (own(1) < COMES).then(|| Arrival {
        moment: (slot as f64 + own(2)) * SLOT,
        room: [own(3), own(4)],
        species: Species::ALL[(own(5) * Species::ALL.len() as f64) as usize],
        own: [own(6), own(7), own(8)],
        large: own(9),
    })
}

/// The point of a four-cornered shape at shares across and down it, its corners going round from the first.
fn within(corners: &[[f64; 2]; 4], [across, down]: [f64; 2]) -> [f64; 2] {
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

impl Sky {
    /// The sky brought to `seconds` of the clock for what the window shows now. Seen from afar, and if birds
    /// come by the clock (`come`), those whose moment has come since it was last kept come into sight where
    /// the window is now. Not from afar, those that circle are told to fly on. A bird whose visit is over or
    /// that is out of the window is gone. When the clock was put back, or on by more than a visit lasts, the
    /// sky is made anew: with the birds that would have come while a visit lasts had the window been where it
    /// is, and those that were asked for and are still on their visit.
    ///
    /// The birds of the sky fly in still air, whatever the map's wind: the window shows 58 m of their level
    /// however far the map is seen from, and a circle that went with a wind of 4 m/s was out of it, and the
    /// bird gone, in ten seconds (Pascal: "they are gone to fast").
    pub fn keep(&mut self, seconds: f64, view: &View, come: bool) {
        let longest = Species::ALL
            .into_iter()
            .map(|species| species.form().manner.longest(species.form().circles_round))
            .fold(0.0, f64::max);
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
            for slot in slots.filter(|_| come) {
                let Some(Arrival {
                    moment,
                    room,
                    species,
                    own,
                    large,
                }) = arrival(slot)
                else {
                    continue;
                };
                let form = species.form();
                let comes_now = moment > since && moment <= seconds;
                let comes_here = comes_now && view.afar_for(form.circles_round);
                if comes_here
                    && !self
                        .visitors
                        .iter()
                        .any(|visitor| visitor.slot == Some(slot))
                {
                    // the middle of its circle is a radius and the edge's margin from every side of the window
                    let where_in: [f64; 2] = std::array::from_fn(|way| {
                        let edge = (form.circles_round + PAST_THE_EDGE) * view.larger / shows[way];
                        edge + (1.0 - 2.0 * edge) * room[way]
                    });
                    self.visitors.push(Visitor {
                        slot: Some(slot),
                        species,
                        size: form.drawn(large) * view.larger,
                        visit: Visit::new(
                            within(corners, where_in),
                            view.up,
                            form.circles_round,
                            &form.manner,
                            own,
                        )
                        .flown_larger(view.larger),
                        came: moment,
                        leaving: false,
                    });
                }
            }
        }
        // a bird flies on when the window has no room for its circle, and when it came for a view much
        // nearer or further than this one: it is flown and drawn for that view, not this
        let afar = view.afar();
        for visitor in self.visitors.iter_mut().filter(|visitor| !visitor.leaving) {
            let as_it_came = view.larger / visitor.visit.larger();
            if !afar || !(1.0 / OTHER_VIEW..=OTHER_VIEW).contains(&as_it_came) {
                visitor.visit = visitor.visit.leaving_from(seconds - visitor.came);
                visitor.leaving = true;
            }
        }
        self.visitors.retain(|visitor| {
            visitor
                .visit
                .at(seconds - visitor.came, STILL)
                .is_some_and(|flying| {
                    view.corners.as_ref().is_none_or(|corners| {
                        shown(corners, [flying.at[0], flying.at[1]], PAST_THE_EDGE)
                    })
                })
        });
    }

    /// A bird of a species comes into sight now, at `seconds` of the clock, because it was asked for: its
    /// circle round `at`, or round the middle of what the window shows, at the level the view's birds fly at,
    /// drawn `size` times life size (its species' own if not said), and as much larger as the view's birds
    /// are. It comes whatever the clock brings and
    /// however near the map is seen from; after that it is a bird of the sky as the others are: gone when out
    /// of the window, and flying straight on where the window has no room for its circle. Each bird asked for
    /// has numbers of its own, so one after another they circle either way and for more or less of a turn.
    pub fn call(
        &mut self,
        species: Species,
        size: Option<f64>,
        at: Option<[f64; 2]>,
        seconds: f64,
        view: &View,
    ) -> Result<Called, String> {
        let form = species.form();
        let place = match (at, &view.corners) {
            (Some(at), _) => at,
            (None, Some(corners)) => within(corners, [0.5, 0.5]),
            (None, None) => return Err(
                "the horizon is in the window, so it has no middle to come to: say where with `at`"
                    .to_string(),
            ),
        };
        self.asked += 1;
        let own = |salt: u64| chance([0.0, 0.0], self.asked, salt);
        let visit = Visit::new(
            place,
            view.up,
            form.circles_round,
            &form.manner,
            [own(11), own(12), own(13)],
        )
        .flown_larger(view.larger);
        let size = size.unwrap_or_else(|| form.drawn(own(14)));
        self.visitors.push(Visitor {
            slot: None,
            species,
            size: size * view.larger,
            visit,
            came: seconds,
            leaving: false,
        });
        Ok(Called {
            place,
            up: view.up,
            size,
            lasts: visit.lasts(),
            flies_on_at_once: !view.afar_for(form.circles_round),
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
                    flying: visitor.visit.at(into, STILL)?,
                    into,
                    size: visitor.size,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A window looking straight down at a square of the level the birds fly at, `across` metres wide, with
    /// its middle at `middle`.
    fn looking_down(middle: [f64; 2], across: f64) -> View {
        let half = across / 2.0;
        View {
            up: 40.0,
            larger: 1.0,
            corners: Some([
                [middle[0] - half, middle[1] + half],
                [middle[0] + half, middle[1] + half],
                [middle[0] + half, middle[1] - half],
                [middle[0] - half, middle[1] - half],
            ]),
        }
    }

    /// A sky kept from 0 to `seconds` in steps of a frame, the window standing still.
    fn kept_to(seconds: f64, view: &View) -> Sky {
        let mut sky = Sky::default();
        for frame in 0..=(seconds * 60.0).round() as usize {
            sky.keep(frame as f64 / 60.0, view, true);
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
            sky.keep(seconds, &view, true);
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
            sky.keep(seconds, &view, true);
            for visitor in &sky.visitors {
                if slots.insert(visitor.slot) {
                    // just come: hardly seen yet, and all of its circle inside the window
                    let place = visitor.visit.at(0.0, STILL).unwrap();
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
        sky.keep(seconds + 0.02, &looking_down([1000.0, 0.0], 400.0), true);
        assert!(!sky.any());
        // and moving back does not bring them back
        sky.keep(seconds + 0.04, &view, true);
        assert!(!sky.any());
        // a bird that only flew out of a window that stood still is gone the same way
        let small = looking_down([0.0, 0.0], 60.0);
        let mut sky = Sky::default();
        let mut gone = 0;
        for tenth in 0..24_000 {
            let seconds = f64::from(tenth) / 10.0;
            let had: Vec<Option<i64>> = sky.visitors.iter().map(|visitor| visitor.slot).collect();
            sky.keep(seconds, &small, true);
            for InSight { flying, .. } in sky.flying(seconds) {
                assert!(flying.at[0].abs() <= 31.0 + 1e-9 && flying.at[1].abs() <= 31.0 + 1e-9);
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
            sky.keep(now, &near, true);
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
            sky.keep(now, &near, true);
            assert!(!sky.any(), "{now}");
        }
        // and from afar again they come again
        let mut came = false;
        for frame in 0..3600 {
            let now = seconds + 64.0 + f64::from(frame) / 60.0;
            sky.keep(now, &far, true);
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
                open.keep(frame as f64 / 60.0, &view, true);
            }
            let mut picture = Sky::default();
            picture.keep(seconds, &view, true);
            assert_eq!(open.flying(seconds), picture.flying(seconds), "{seconds}");
        }
        // and a clock put back makes the sky anew, as does one put far on
        let mut sky = kept_to(100.0, &view);
        sky.keep(33.5, &view, true);
        let mut picture = Sky::default();
        picture.keep(33.5, &view, true);
        assert_eq!(sky.flying(33.5), picture.flying(33.5));
    }

    #[test]
    fn the_map_is_seen_from_afar_when_the_window_has_room_for_a_circle_and_a_half() {
        // a gull's circle is 36 m across: 54 m of the birds' level is room, less is not, either way of the window
        assert!(looking_down([0.0, 0.0], 54.0).afar());
        assert!(!looking_down([0.0, 0.0], 53.0).afar());
        let wide = View {
            up: 40.0,
            larger: 1.0,
            corners: Some([[0.0, 40.0], [300.0, 40.0], [300.0, 0.0], [0.0, 0.0]]),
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
        let view = View::of(10.0, 160.0, from_above(160.0));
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
            let view = View::of(10.0, eye + 10.0, from_above(eye + 10.0));
            assert_eq!((view.up, view.larger), (35.0, 1.0));
            assert!(!view.afar(), "{eye}");
        }
        // just from afar the birds are at the least still
        let view = View::of(0.0, 112.0, from_above(112.0));
        assert!(view.afar() && view.up == 25.0);
        // from over 183 m they fly at half the eye's height, and as much larger as the window shows more of
        // that level than their room: a whole large map in the window has them as large as a small one
        for eye in [250.0, 2500.0] {
            let view = View::of(10.0, eye + 10.0, from_above(eye + 10.0));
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
        let view = View::of(0.0, 500.0, |_| None);
        assert_eq!((view.up, view.afar()), (25.0, false));
    }

    #[test]
    fn a_bird_of_a_far_view_is_flown_and_drawn_larger_and_flies_on_when_the_view_comes_much_nearer()
    {
        let far = View::of(0.0, 2000.0, from_above(2000.0));
        let mut sky = Sky::default();
        let called = sky
            .call(Species::HerringGull, Some(2.0), None, 0.0, &far)
            .unwrap();
        assert_eq!((called.size, called.up), (2.0, 1000.0));
        sky.keep(5.0, &far, false);
        let bird = sky.flying(5.0)[0];
        assert!((bird.size - 2.0 * far.larger).abs() < 1e-9 && far.larger > 10.0);
        // its circle is as much wider: it is a circle's radius from where it came
        let from = (bird.flying.at[0]).hypot(bird.flying.at[1]);
        assert!((from - 18.0 * far.larger).abs() < 1e-6, "{from}");
        assert!(!sky.visitors[0].leaving);
        // a little nearer it stays; from half as far it flies on
        sky.keep(5.5, &View::of(0.0, 1700.0, from_above(1700.0)), false);
        assert!(!sky.visitors[0].leaving);
        sky.keep(6.0, &View::of(0.0, 1000.0, from_above(1000.0)), false);
        assert!(sky.visitors.first().is_none_or(|visitor| visitor.leaving));
    }

    #[test]
    fn a_bird_asked_for_comes_now_in_the_middle_of_the_window_whatever_the_clock_brings() {
        let view = looking_down([500.0, -300.0], 200.0);
        let mut sky = Sky::default();
        // no bird comes by the clock, and the sky was never kept: one asked for is there at once
        let called = sky
            .call(Species::HerringGull, Some(3.0), None, 100.0, &view)
            .unwrap();
        assert_eq!(called.place, [500.0, -300.0]);
        assert_eq!((called.up, called.size), (view.up, 3.0));
        assert!(!called.flies_on_at_once && (19.5..46.0).contains(&called.lasts));
        for frame in 0..=((called.lasts + 2.0) * 30.0) as u32 {
            let now = 100.0 + f64::from(frame) / 30.0;
            sky.keep(now, &view, false);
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
            .call(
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
                sky.call(Species::HerringGull, None, None, 200.0, &view)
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
            .call(Species::HerringGull, None, None, 0.0, &near)
            .unwrap();
        assert!(called.flies_on_at_once);
        sky.keep(0.5, &near, true);
        assert_eq!(sky.flying(0.5).len(), 1);
        // and with the horizon in the window it has to be told where
        let horizon = View {
            up: 25.0,
            larger: 1.0,
            corners: None,
        };
        assert!(sky
            .call(Species::HerringGull, None, None, 0.0, &horizon)
            .is_err());
        assert!(sky
            .call(Species::HerringGull, None, Some([0.0, 0.0]), 0.0, &horizon)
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
            sky.keep(f64::from(second), &view, true);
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
}
