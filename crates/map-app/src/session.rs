//! The map being made and everything that decides what a click, a drag, an undo
//! or a finished drawing does to it. No window and no GPU in here: the app
//! tells it what the pointer did and asks what to draw.
//!
//! A changed tile is shown at once as a flat hexagon. It stays shown until a
//! blueprint that includes the change arrives, which is tracked by a revision
//! number: every change to the map has the next one, a blueprint is laid out
//! from the map as of one, and a hexagon goes when a blueprint of its revision
//! or a later one has arrived.

use std::collections::{BTreeSet, HashSet};

use atrium_tiles::{Lift, Place, Start, TileKind, TileMap};

use crate::history::{History, Step};
use crate::palette::Choice;
use crate::scene::{FlatHex, BACKGROUND};
use crate::stroke::places_along;
use crate::tool::{self, Outcome};

/// How much a raised tile is lightened and a lowered one darkened, so the flat
/// hexagon carries the mark until the blueprint shows the hill.
const LIFT_SHADE: f64 = 0.16;

struct Stroke {
    before: TileMap,
    visited: HashSet<Place>,
    changed: Vec<Place>,
    last_point: (f64, f64),
}

/// A map to draw as a page picture.
#[derive(Debug, PartialEq)]
pub struct Refresh {
    pub revision: u64,
    pub map: TileMap,
}

pub struct Session {
    start: Start,
    seed: u64,
    map: TileMap,
    history: History,
    choice: Choice,
    revision: u64,
    /// Changes the shown blueprint does not include yet, with the revision each made.
    unshown: Vec<(u64, Vec<Place>)>,
    stroke: Option<Stroke>,
    note: Option<String>,
    share_code: String,
    refresh_requested: Option<u64>,
    refresh_running: bool,
}

impl Session {
    pub fn new(start: Start, seed: u64, map: TileMap, choice: Choice) -> Session {
        let share_code = map.shared(&start, seed);
        Session {
            start,
            seed,
            map,
            history: History::default(),
            choice,
            revision: 0,
            unshown: Vec::new(),
            stroke: None,
            note: None,
            share_code,
            refresh_requested: None,
            refresh_running: false,
        }
    }

    pub fn choice(&self) -> Choice {
        self.choice
    }

    pub fn choose(&mut self, choice: Choice) {
        self.choice = choice;
        self.note = None;
    }

    pub fn map_text(&self) -> String {
        self.map.to_string()
    }

    /// Says something in the title after the choice and the share code.
    pub fn say(&mut self, note: String) {
        self.note = Some(note);
    }

    pub fn title(&self) -> String {
        let mut title = format!("Atrium map: {}, {}", self.choice.label(), self.share_code);
        if let Some(note) = &self.note {
            title.push_str(" \u{2014} ");
            title.push_str(note);
        }
        title
    }

    /// The pointer went down on the map at a point (metres). With `take` held
    /// it takes the kind there as the choice instead of starting a gesture.
    pub fn press(&mut self, point: (f64, f64), take: bool) {
        if self.stroke.is_some() {
            return;
        }
        self.note = None;
        let place = Place::at(point.0, point.1);
        if take {
            match self.map.kind(place) {
                Some(kind) => self.choice = Choice::Kind(kind),
                None => self.note = Some("there is no tile there to take a kind from".into()),
            }
            return;
        }
        self.stroke = Some(Stroke {
            before: self.map.clone(),
            visited: HashSet::new(),
            changed: Vec::new(),
            last_point: point,
        });
        self.touch(place);
    }

    /// The pointer moved with the button down.
    pub fn drag_to(&mut self, point: (f64, f64)) {
        let Some(stroke) = &mut self.stroke else {
            return;
        };
        let from = std::mem::replace(&mut stroke.last_point, point);
        for place in places_along(from, point) {
            self.touch(place);
        }
    }

    /// The button went up: what the gesture changed is one step of the history.
    pub fn release(&mut self) {
        if let Some(stroke) = self.stroke.take() {
            if !stroke.changed.is_empty() {
                self.history.record(stroke.before, stroke.changed);
            }
        }
    }

    pub fn undo(&mut self) {
        if self.stroke.is_some() {
            return;
        }
        let step = self.history.undo(&self.map);
        self.restore(step, "nothing to undo");
    }

    pub fn redo(&mut self) {
        if self.stroke.is_some() {
            return;
        }
        let step = self.history.redo(&self.map);
        self.restore(step, "nothing to redo");
    }

    fn restore(&mut self, step: Option<Step>, nothing: &str) {
        match step {
            Some(step) => {
                self.note = None;
                self.changed(step.map, step.places);
            }
            None => self.note = Some(nothing.into()),
        }
    }

    fn touch(&mut self, place: Place) {
        let Some(stroke) = &mut self.stroke else {
            return;
        };
        if !stroke.visited.insert(place) {
            return;
        }
        match tool::apply(self.choice, &self.map, place) {
            Outcome::Changed(map) => {
                self.note = None;
                if let Some(stroke) = &mut self.stroke {
                    stroke.changed.push(place);
                }
                self.changed(map, vec![place]);
            }
            Outcome::Unchanged => {}
            Outcome::Refused(why) => self.note = Some(why),
        }
    }

    fn changed(&mut self, map: TileMap, places: Vec<Place>) {
        self.map = map;
        self.revision += 1;
        self.unshown.push((self.revision, places));
        self.share_code = self.map.shared(&self.start, self.seed);
    }

    /// The hexagons that stand in for the blueprint until it catches up.
    pub fn flat_hexes(&self) -> Vec<FlatHex> {
        let places: BTreeSet<Place> = self
            .unshown
            .iter()
            .flat_map(|(_, places)| places.iter().copied())
            .collect();
        places
            .into_iter()
            .map(|place| FlatHex {
                corners: place.corners(),
                colour: flat_colour(self.map.kind(place), self.map.lift(place)),
            })
            .collect()
    }

    /// The map to lay out again, if it has changed since the last time one was
    /// asked for and none is being laid out. An edit made while one runs is
    /// picked up by the next ask, once that one is done.
    pub fn next_refresh(&mut self) -> Option<Refresh> {
        if self.refresh_running || self.refresh_requested == Some(self.revision) {
            return None;
        }
        self.refresh_requested = Some(self.revision);
        self.refresh_running = true;
        Some(Refresh {
            revision: self.revision,
            map: self.map.clone(),
        })
    }

    /// The revision of the map as it is now: it goes up with every change.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// A blueprint of the map as of `revision` is shown now.
    pub fn blueprint_arrived(&mut self, revision: u64) {
        self.refresh_running = false;
        self.unshown.retain(|(made_at, _)| *made_at > revision);
    }

    /// The blueprint of the map as of the revision could not be made. The map
    /// is not asked for again until it changes.
    pub fn blueprint_failed(&mut self, why: String) {
        self.refresh_running = false;
        self.note = Some(why);
    }
}

fn flat_colour(kind: Option<TileKind>, lift: Option<Lift>) -> [u8; 3] {
    let Some(kind) = kind else {
        return BACKGROUND;
    };
    let toward = |colour: [u8; 3], target: f64| {
        colour.map(|channel| {
            let channel = f64::from(channel);
            (channel + (target - channel) * LIFT_SHADE).round() as u8
        })
    };
    match lift {
        None => kind.colour(),
        Some(Lift::Raised) => toward(kind.colour(), 255.0),
        Some(Lift::Lowered) => toward(kind.colour(), 0.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(text: &str) -> Session {
        Session::new(
            Start::new(20, 16).unwrap(),
            1,
            TileMap::parse(text).unwrap(),
            Choice::Kind(TileKind::Wood),
        )
    }

    fn centre(row: i32, column: i32) -> (f64, f64) {
        Place::new(row, column).centre()
    }

    #[test]
    fn a_click_with_a_kind_paints_the_tile_under_the_pointer() {
        let mut session = session("pa pa pa");
        session.press(centre(0, 1), false);
        session.release();
        assert_eq!(session.map.kind(Place::new(0, 1)), Some(TileKind::Wood));
        assert_eq!(session.map.kind(Place::new(0, 0)), Some(TileKind::Pasture));
    }

    #[test]
    fn a_drag_paints_every_tile_it_passes_once_and_is_one_step_of_the_history() {
        let mut session = session("pa pa pa pa pa pa");
        session.press(centre(0, 0), false);
        session.drag_to(centre(0, 5));
        session.drag_to(centre(0, 1));
        session.release();
        for column in 0..6 {
            assert_eq!(
                session.map.kind(Place::new(0, column)),
                Some(TileKind::Wood)
            );
        }
        session.undo();
        for column in 0..6 {
            assert_eq!(
                session.map.kind(Place::new(0, column)),
                Some(TileKind::Pasture)
            );
        }
        session.redo();
        assert_eq!(session.map.kind(Place::new(0, 3)), Some(TileKind::Wood));
    }

    #[test]
    fn a_tile_is_changed_once_per_drag_even_if_the_pointer_comes_back_to_it() {
        let mut session = session("pa pa pa");
        session.choose(Choice::Raise);
        session.press(centre(0, 1), false);
        session.choose(Choice::Lower);
        session.drag_to(centre(0, 2));
        session.drag_to(centre(0, 1));
        session.release();
        assert_eq!(session.map.lift(Place::new(0, 1)), Some(Lift::Raised));
        assert_eq!(session.map.lift(Place::new(0, 2)), Some(Lift::Lowered));
    }

    #[test]
    fn a_gesture_that_changed_nothing_is_not_a_step() {
        let mut session = session("wo wo");
        session.press(centre(0, 0), false);
        session.release();
        session.undo();
        assert_eq!(session.note.as_deref(), Some("nothing to undo"));
    }

    #[test]
    fn a_refusal_is_the_reason_as_the_tiles_crate_wrote_it_and_changes_nothing() {
        let mut session = session("pa la");
        session.choose(Choice::Raise);
        let expected = session
            .map
            .marked(Place::new(0, 1), Some(Lift::Raised))
            .unwrap_err()
            .to_string();
        session.press(centre(0, 1), false);
        session.release();
        assert!(session.title().ends_with(&expected), "{}", session.title());
        assert_eq!(session.map, TileMap::parse("pa la").unwrap());
        assert!(session.flat_hexes().is_empty());
    }

    #[test]
    fn taking_a_kind_chooses_it_and_changes_nothing() {
        let mut session = session("pa he");
        session.press(centre(0, 1), true);
        assert_eq!(session.choice(), Choice::Kind(TileKind::Heath));
        assert_eq!(session.map, TileMap::parse("pa he").unwrap());
        session.press(centre(0, 9), true);
        assert!(session.note.is_some());
        assert_eq!(session.choice(), Choice::Kind(TileKind::Heath));
    }

    #[test]
    fn a_changed_tile_is_a_flat_hexagon_until_a_blueprint_with_the_change_arrives() {
        let mut session = session("pa pa");
        let first = session.next_refresh().unwrap().revision;
        assert_eq!(first, 0);
        session.press(centre(0, 1), false);
        session.release();
        let hexes = session.flat_hexes();
        assert_eq!(hexes.len(), 1);
        assert_eq!(hexes[0].corners, Place::new(0, 1).corners());
        assert_eq!(hexes[0].colour, TileKind::Wood.colour());
        // the blueprint of revision 0 does not hold the change
        session.blueprint_arrived(first);
        assert_eq!(session.flat_hexes().len(), 1);
        let second = session.next_refresh().unwrap().revision;
        session.blueprint_arrived(second);
        assert!(session.flat_hexes().is_empty());
    }

    #[test]
    fn edits_made_while_a_refresh_runs_are_not_lost() {
        let mut session = session("pa pa pa");
        let running = session.next_refresh().unwrap().revision;
        session.press(centre(0, 0), false);
        session.release();
        assert_eq!(session.next_refresh(), None, "one at a time");
        session.press(centre(0, 1), false);
        session.release();
        session.blueprint_arrived(running);
        assert_eq!(session.flat_hexes().len(), 2);
        let refresh = session
            .next_refresh()
            .expect("the changed map is laid out again");
        assert_eq!(refresh.revision, 2);
        assert_eq!(refresh.map, session.map);
        session.blueprint_arrived(refresh.revision);
        assert!(session.flat_hexes().is_empty());
        assert_eq!(session.next_refresh(), None, "nothing changed since");
    }

    #[test]
    fn a_refresh_that_failed_leaves_its_places_flat_for_the_next() {
        let mut session = session("pa pa pa");
        let first = session.next_refresh().unwrap();
        session.blueprint_arrived(first.revision);
        session.press(centre(0, 1), false);
        session.release();
        session.next_refresh().unwrap();
        session.blueprint_failed("no".into());
        session.press(centre(0, 2), false);
        session.release();
        let again = session.next_refresh().unwrap();
        assert_eq!(again.map, session.map);
        // both places are still drawn as flat hexagons: no page with them has arrived
        assert_eq!(session.flat_hexes().len(), 2);
    }

    #[test]
    fn undo_shows_the_restored_tile_at_once_too() {
        let mut session = session("pa pa");
        let first = session.next_refresh().unwrap().revision;
        session.blueprint_arrived(first);
        session.press(centre(0, 0), false);
        session.release();
        let second = session.next_refresh().unwrap().revision;
        session.blueprint_arrived(second);
        session.undo();
        let hexes = session.flat_hexes();
        assert_eq!(hexes.len(), 1);
        assert_eq!(hexes[0].colour, TileKind::Pasture.colour());
    }

    #[test]
    fn an_erased_tile_is_the_background_and_a_raised_one_is_lighter_than_its_kind() {
        let mut session = session("pa pa pa");
        session.choose(Choice::Erase);
        session.press(centre(0, 2), false);
        session.release();
        assert_eq!(session.flat_hexes()[0].colour, BACKGROUND);
        session.choose(Choice::Raise);
        session.press(centre(0, 1), false);
        session.release();
        let raised = session.flat_hexes()[0].colour;
        let plain = TileKind::Pasture.colour();
        assert!(raised
            .iter()
            .zip(plain)
            .all(|(raised, plain)| *raised >= plain));
        assert_ne!(raised, plain);
    }

    #[test]
    fn the_title_names_the_choice_and_the_share_code_and_then_the_note() {
        let mut session = session("pa");
        let code = session.share_code.clone();
        assert_eq!(session.title(), format!("Atrium map: wood, {code}"));
        session.say("saved".into());
        assert_eq!(
            session.title(),
            format!("Atrium map: wood, {code} \u{2014} saved")
        );
    }

    #[test]
    fn the_share_code_follows_every_change() {
        let mut session = session("pa pa");
        let before = session.share_code.clone();
        session.press(centre(0, 1), false);
        session.release();
        assert_ne!(session.share_code, before);
        session.undo();
        assert_eq!(session.share_code, before);
    }
}
