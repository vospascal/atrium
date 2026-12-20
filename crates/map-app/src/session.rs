//! The map being made and everything that decides what a click, a drag, an undo
//! or a finished drawing does to it. No window and no GPU in here: the app
//! tells it what the pointer did and asks what to draw.
//!
//! A changed tile is shown at once as a flat hexagon. It stays shown until a
//! blueprint that includes the change arrives, which is tracked by a revision
//! number: every change to the map has the next one, a blueprint is laid out
//! from the map as of one, and a hexagon goes when a blueprint of its revision
//! or a later one has arrived.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use atrium_tiles::{Lift, Place, Start, TileKind, TileMap, Way};

use crate::extent;
use crate::history::{History, Step};
use crate::hover::Hover;
use crate::palette::Choice;
use crate::path_preview::Preview;
use crate::path_tool::{self, Others, PathTool, ERASE_RADIUS_METRES};
use crate::rim::{self, Side};
use crate::scene::{FlatHex, BACKGROUND};
use crate::spots;
use crate::stroke::places_along;
use crate::tool::{self, Outcome};

/// A spot is drawn this fraction of a tile across, so a gap shows between spots
/// and between a spot and the map.
const SPOT_SIZE: f64 = 0.88;

/// A spot is white this much, over the paper: a little lighter than it, so that
/// it shows without being a colour.
const SPOT_ALPHA: u8 = 150;

/// The spot under the pointer is the chosen kind's colour this much.
const POINTER_SPOT_ALPHA: u8 = 128;

/// How much a raised tile is lightened and a lowered one darkened, so the flat
/// hexagon carries the mark until the blueprint shows the hill.
const LIFT_SHADE: f64 = 0.16;

struct Stroke {
    before: TileMap,
    visited: HashSet<Place>,
    changed: Vec<Place>,
    last_point: (f64, f64),
}

/// A drag of the path eraser: the map as it was before it, which the drag is one step of the history
/// from, and where the pointer was last.
struct WayErasing {
    before: TileMap,
    last_point: (f64, f64),
}

/// A map to draw as a page picture.
#[derive(Debug, PartialEq)]
pub struct Refresh {
    pub revision: u64,
    /// The seed the map is laid out with: another map's start has another.
    pub seed: u64,
    pub map: TileMap,
}

pub struct Session {
    /// The start map the map was made from, which the share code is a change to.
    /// A map begun from one tile has none, and so has no code.
    start: Option<Start>,
    seed: u64,
    map: TileMap,
    history: History,
    /// The row of the palette that is chosen; none after a click on the chosen row, and then a click or a
    /// drag on the map changes nothing.
    choice: Option<Choice>,
    revision: u64,
    /// Changes the shown blueprint does not include yet, the oldest first.
    unshown: Vec<Unshown>,
    stroke: Option<Stroke>,
    /// The path tools' start of a straight way and drag (`path_tool.rs`).
    path_tool: PathTool,
    /// The way being drawn as it would be drawn, with the reason the map would refuse it.
    path_preview: Option<Preview>,
    way_erasing: Option<WayErasing>,
    note: Option<String>,
    share_code: Option<String>,
    /// The places a tile can be added, worked out once for each revision of the map.
    spots: BTreeSet<Place>,
    /// The sides of tiles with no tile beside them, where the map has a wall.
    rim: Vec<Side>,
    refresh_requested: Option<u64>,
}

/// A change the shown blueprint does not include yet.
struct Unshown {
    /// The revision the change made.
    revision: u64,
    /// The places it changed, each with the kind it was of before.
    places: Vec<(Place, Option<TileKind>)>,
}

impl Session {
    pub fn new(start: Option<Start>, seed: u64, map: TileMap, choice: Choice) -> Session {
        let share_code = start.as_ref().map(|start| map.shared(start, seed));
        Session {
            spots: spots::of(&map),
            rim: rim::of(&map),
            start,
            seed,
            map,
            history: History::default(),
            choice: Some(choice),
            revision: 0,
            unshown: Vec::new(),
            stroke: None,
            path_tool: PathTool::default(),
            path_preview: None,
            way_erasing: None,
            note: None,
            share_code,
            refresh_requested: None,
        }
    }

    /// The row of the palette that is chosen, if one is.
    pub fn choice(&self) -> Option<Choice> {
        self.choice
    }

    /// Chooses a row of the palette. A start of a straight way is forgotten, as a drag is not
    /// carried from one tool to another.
    pub fn choose(&mut self, choice: Choice) {
        self.chosen(Some(choice));
    }

    /// No row of the palette is chosen from now on: the map is looked at, and a click or a drag on it
    /// changes nothing, until a row is chosen again.
    pub fn choose_none(&mut self) {
        self.chosen(None);
    }

    /// A click on a row of the palette: it is chosen, or, if it was the chosen one, none is (Pascal,
    /// 2026-12-17: "can you also allow deselecting the option").
    pub fn row_clicked(&mut self, choice: Choice) {
        self.chosen((self.choice != Some(choice)).then_some(choice));
    }

    fn chosen(&mut self, choice: Option<Choice>) {
        self.choice = choice;
        self.note = None;
        self.path_tool.forget();
        self.path_preview = None;
    }

    /// Applies `choice` once at `place` as a click does, and leaves the choice and the path being
    /// drawn as they were: what the `paint` tool does.
    pub fn paint_once(&mut self, place: Place, choice: Choice) {
        let chosen = self.choice.replace(choice);
        self.press(place.centre(), false);
        self.release();
        self.choice = chosen;
    }

    pub fn map(&self) -> &TileMap {
        &self.map
    }

    /// The seed of the start map and of the layout of the map.
    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// What the title says after the choice and the code, if anything: the last thing the session
    /// said, or while a path is being drawn the reason the map would refuse it.
    pub fn note(&self) -> Option<&str> {
        self.note.as_deref().or_else(|| {
            self.path_preview
                .as_ref()
                .and_then(|preview| preview.refusal.as_deref())
        })
    }

    pub fn map_text(&self) -> String {
        self.map.to_string()
    }

    /// Says something in the title after the choice and the share code.
    pub fn say(&mut self, note: String) {
        self.note = Some(note);
    }

    pub fn title(&self) -> String {
        let mut title = format!(
            "Atrium map: {}",
            self.choice.map_or("nothing chosen", Choice::label)
        );
        if let Some(code) = &self.share_code {
            title.push_str(", ");
            title.push_str(code);
        }
        if let Some(note) = self.note() {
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
                Some(kind) => self.choice = Some(Choice::Kind(kind)),
                None => self.note = Some("there is no tile there to take a kind from".into()),
            }
            return;
        }
        if self.choice.is_none() {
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
        if self.is_gesturing() {
            return;
        }
        let step = self.history.undo(&self.map);
        self.restore(step, "nothing to undo");
    }

    pub fn redo(&mut self) {
        if self.is_gesturing() {
            return;
        }
        let step = self.history.redo(&self.map);
        self.restore(step, "nothing to redo");
    }

    /// Draws `way` on the map: one step of the history. Refused, and the map as it was, where the way
    /// goes into open water or off the map.
    pub fn draw_way(&mut self, way: Way) -> Result<(), String> {
        let map = self.map.with_way(way).map_err(|why| why.to_string())?;
        self.replaced_by_hand(map)
    }

    /// Takes away the parts of the drawn ways within `radius` metres of `at` (east, north): one step of
    /// the history. The map as it was, and a note saying so, when no way comes that near.
    pub fn erase_ways_near(&mut self, at: (f64, f64), radius: f64) -> Result<(), String> {
        let map = self.map.without_ways_near(at, radius);
        if map == self.map {
            self.note = Some(format!("no way within {radius} m of there"));
            return Ok(());
        }
        self.replaced_by_hand(map)
    }

    /// Takes away the path the generator makes: one step of the history. The map as it was, and a note
    /// saying so, when it is gone already.
    pub fn erase_generated_path(&mut self) -> Result<(), String> {
        if !self.map.has_generated_path() {
            self.note = Some("the generated path is erased already".into());
            return Ok(());
        }
        self.replaced_by_hand(self.map.without_generated_path())
    }

    /// Says it is `days` since a storm (`None`: says nothing, the beach as the generator makes it): one step
    /// of the history. The bar and the muis of a sandy beach follow it. The map as it was, and a note saying
    /// so, when it says that already.
    pub fn set_days_since_storm(&mut self, days: Option<u32>) -> Result<(), String> {
        if self.map.days_since_storm() == days {
            self.note = Some("the map says so already".into());
            return Ok(());
        }
        self.replaced_by_hand(self.map.with_days_since_storm(days))
    }

    /// Another start map in place of the map, in the same session: the revision goes on from where it was, so
    /// that what was asked of older revisions stays older. Every place of the map before and of the new one
    /// shows as a flat hexagon until a blueprint of it arrives. The history is emptied: undo does not cross
    /// from one start map to another. Refused while a stroke or a drag of the eraser is going on.
    pub fn start_again(&mut self, start: Start, seed: u64) -> Result<(), String> {
        if self.is_gesturing() {
            return Err("a stroke is being drawn: let the button go first".into());
        }
        let map = TileMap::started(&start, seed);
        let places: Vec<Place> = extent::tiles(&self.map)
            .into_iter()
            .chain(extent::tiles(&map))
            .collect();
        self.note = None;
        self.history = History::default();
        self.start = Some(start);
        self.seed = seed;
        self.changed(map, places);
        Ok(())
    }

    /// `map` in place of the map by an edit that changes no tile: one step of the history.
    fn replaced_by_hand(&mut self, map: TileMap) -> Result<(), String> {
        if self.is_gesturing() {
            return Err("a stroke is being drawn: let the button go first".into());
        }
        self.note = None;
        self.history.record(self.map.clone(), Vec::new());
        self.changed(map, Vec::new());
        Ok(())
    }

    /// Whether a tile stroke or a drag of the path eraser is going on, which is one step of the
    /// history when it ends and so lets nothing else change the map.
    fn is_gesturing(&self) -> bool {
        self.stroke.is_some() || self.way_erasing.is_some()
    }

    /// The pointer went down on the map at `point` with a path tool chosen: a drag of a way
    /// begins there, or a drag of the eraser, which may still turn out to be a click.
    pub fn path_press(&mut self, point: (f64, f64)) {
        if self.is_gesturing() {
            return;
        }
        self.note = None;
        match self.choice {
            Some(Choice::ErasePath) => {
                self.way_erasing = Some(WayErasing {
                    before: self.map.clone(),
                    last_point: point,
                });
            }
            Some(Choice::Footpath | Choice::Track) => self.path_tool.begin_drag(point),
            _ => {}
        }
    }

    /// The pointer moved to `point` with the button down: the way being drawn follows it, or the
    /// eraser takes away what lies between the last point and this one.
    pub fn path_drag_to(&mut self, point: (f64, f64), others: Others) {
        match self.choice {
            Some(Choice::ErasePath) => self.erase_ways_along(point),
            Some(Choice::Footpath | Choice::Track) => {
                self.path_tool.drag_to(point);
                let line = self
                    .path_tool
                    .dragged()
                    .and_then(|ground| path_tool::freehand_line(ground, others));
                self.show_path(line);
            }
            _ => {}
        }
    }

    /// The pointer moved to `point` with no drag going on: with a start set, the straight way from
    /// it to the pointer is shown.
    pub fn path_hover(&mut self, point: (f64, f64), others: Others) {
        if !matches!(self.choice, Some(Choice::Footpath | Choice::Track))
            || self.way_erasing.is_some()
        {
            return;
        }
        let line = self
            .path_tool
            .start()
            .and_then(|start| path_tool::straight_line(start, point, others));
        self.show_path(line);
    }

    /// The press of a path tool came up where it went down, at `point`: a click. The first click
    /// of a footpath or a track sets the start of a straight way and the next ends it; the eraser
    /// takes away the drawn ways within `ERASE_RADIUS_METRES` of it, and the generated path where
    /// it was clicked on.
    pub fn path_click(&mut self, point: (f64, f64), others: Others) {
        match self.choice {
            Some(Choice::ErasePath) => self.erase_paths_at(point, others),
            Some(Choice::Footpath | Choice::Track) => {
                self.path_tool.finish_drag();
                match self.path_tool.start() {
                    None => self.path_tool.set_start(point),
                    Some(start) => {
                        let Some(line) = path_tool::straight_line(start, point, others) else {
                            return;
                        };
                        // refused: the start stays, so that another click can end it elsewhere
                        if self.commit_way(&line) {
                            self.path_tool.forget_start();
                        }
                    }
                }
                self.show_path(None);
            }
            _ => {}
        }
    }

    /// The press of a path tool, a drag that has gone somewhere, came up: the way is drawn, or the
    /// eraser's drag is one step of the history.
    pub fn path_release(&mut self, others: Others) {
        match self.choice {
            Some(Choice::ErasePath) => self.end_way_erasing(),
            Some(Choice::Footpath | Choice::Track) => {
                let dragged = self.path_tool.finish_drag();
                self.show_path(None);
                let Some(line) =
                    dragged.and_then(|ground| path_tool::freehand_line(&ground, others))
                else {
                    return;
                };
                self.path_tool.forget_start();
                self.commit_way(&line);
            }
            _ => {}
        }
    }

    /// Escape: the start of a straight way and the way being drawn are forgotten.
    pub fn path_cancel(&mut self) {
        self.path_tool.forget();
        self.path_preview = None;
    }

    /// The way being drawn as it would be drawn, and why the map would refuse it if it would.
    pub fn path_preview(&self) -> Option<&Preview> {
        self.path_preview.as_ref()
    }

    /// Draws the chosen kind of way along `line`. Whether it was drawn: a way the map refuses is
    /// said in the title and changes nothing.
    fn commit_way(&mut self, line: &[(f64, f64)]) -> bool {
        let Some(kind) = self.choice.and_then(Choice::way_kind) else {
            return false;
        };
        let drawn = Way::new(kind, line)
            .map_err(|why| why.to_string())
            .and_then(|way| self.draw_way(way));
        match drawn {
            Ok(()) => true,
            Err(why) => {
                self.note = Some(why);
                false
            }
        }
    }

    /// Shows `line` as the way being drawn, red when the map would refuse it; nothing for none.
    fn show_path(&mut self, line: Option<Vec<(f64, f64)>>) {
        self.path_preview = line.and_then(|line| {
            let kind = self.choice.and_then(Choice::way_kind)?;
            let way = Way::new(kind, &line).ok()?;
            Some(Preview {
                points: way.points(),
                kind,
                refusal: self.map.with_way(way).err().map(|why| why.to_string()),
            })
        });
    }

    /// The eraser went from where it was to `point`: every drawn way within the eraser's radius of
    /// the line between them is cut there, shown at once; the whole drag is one step when it ends.
    fn erase_ways_along(&mut self, point: (f64, f64)) {
        let Some(erasing) = &mut self.way_erasing else {
            return;
        };
        let from = std::mem::replace(&mut erasing.last_point, point);
        let length = (point.0 - from.0).hypot(point.1 - from.1);
        // circles a metre apart, each 2 m across: no gap a way could go through
        let parts = length.ceil().max(1.0) as usize;
        let mut map = self.map.clone();
        for part in 0..=parts {
            let along = part as f64 / parts as f64;
            let at = (
                from.0 + (point.0 - from.0) * along,
                from.1 + (point.1 - from.1) * along,
            );
            map = map.without_ways_near(at, ERASE_RADIUS_METRES);
        }
        if map != self.map {
            self.changed(map, Vec::new());
        }
    }

    /// A click of the eraser at `point`, which is the whole of its step: the drawn ways within the
    /// eraser's radius, and the generated path if the click is on it.
    fn erase_paths_at(&mut self, point: (f64, f64), others: Others) {
        let generated = self.map.has_generated_path()
            && path_tool::on_generated_path(point, &others(point), self.map.ways());
        let mut map = self.map.without_ways_near(point, ERASE_RADIUS_METRES);
        if generated {
            map = map.without_generated_path();
        }
        if map == self.map {
            self.note = Some(format!(
                "no path within {ERASE_RADIUS_METRES} m of there to erase"
            ));
        } else {
            self.changed(map, Vec::new());
        }
        self.end_way_erasing();
    }

    /// The eraser's drag is over: if it took anything away it is one step of the history.
    fn end_way_erasing(&mut self) {
        if let Some(erasing) = self.way_erasing.take() {
            if erasing.before != self.map {
                self.history.record(erasing.before, Vec::new());
            }
        }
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
        let Some(choice) = self.choice else {
            return;
        };
        match tool::apply(choice, &self.map, place) {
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
        let places = places
            .into_iter()
            .map(|place| (place, self.map.kind(place)))
            .collect();
        self.map = map;
        self.revision += 1;
        self.unshown.push(Unshown {
            revision: self.revision,
            places,
        });
        self.share_code = self
            .start
            .as_ref()
            .map(|start| self.map.shared(start, self.seed));
        self.spots = spots::of(&self.map);
        self.rim = rim::of(&self.map);
    }

    /// The places a tile can be added.
    #[cfg(test)]
    pub fn spots(&self) -> &BTreeSet<Place> {
        &self.spots
    }

    /// The sides of tiles with no tile beside them.
    pub fn rim(&self) -> &[Side] {
        &self.rim
    }

    /// The hexagons that show where a tile can be added, when a kind is chosen:
    /// each spot a pale hexagon a little smaller than a tile, and the spot under
    /// the pointer (`pointer` is a point of the ground) in the kind's colour,
    /// half see-through, over it. Nothing for a tool: they work on tiles.
    pub fn spot_hexes(&self, pointer: Option<(f64, f64)>) -> Vec<FlatHex> {
        let Some(Choice::Kind(kind)) = self.choice else {
            return Vec::new();
        };
        let hex = |place: Place, colour: [u8; 3], alpha: u8| {
            let (centre_east, centre_north) = place.centre();
            FlatHex {
                corners: place.corners().map(|(east, north)| {
                    (
                        centre_east + (east - centre_east) * SPOT_SIZE,
                        centre_north + (north - centre_north) * SPOT_SIZE,
                    )
                }),
                colour,
                alpha,
                cleared: false,
            }
        };
        let mut hexes: Vec<FlatHex> = self
            .spots
            .iter()
            .map(|place| hex(*place, [255, 255, 255], SPOT_ALPHA))
            .collect();
        if let Some((east, north)) = pointer {
            let under = Place::at(east, north);
            if self.spots.contains(&under) {
                hexes.push(hex(under, kind.colour(), POINTER_SPOT_ALPHA));
            }
        }
        hexes
    }

    /// The tile under the pointer (`pointer` is a point of the ground), when a kind is chosen: it is lit up
    /// (`hover.rs`). A tile of the chosen kind too: left dark, as it was at first to say that a press does
    /// nothing there, the dunes did not light up with sand chosen and the light looked broken (Pascal
    /// 2026-12-17: "bij de duinen werkt het niet"). Nothing for a place with no tile (the spots show those)
    /// and for a tool.
    pub fn hover(&self, pointer: Option<(f64, f64)>) -> Option<Hover> {
        let Some(Choice::Kind(_)) = self.choice else {
            return None;
        };
        let (east, north) = pointer?;
        let place = Place::at(east, north);
        self.map.kind(place).map(|_| Hover {
            corners: place.corners(),
        })
    }

    /// The hexagons that stand in for the blueprint until it catches up: one for each changed tile, in the
    /// colour of what it is now, and cleared of what stands on it where it is of another kind than the
    /// blueprint shows.
    pub fn flat_hexes(&self) -> Vec<FlatHex> {
        // the blueprint shows a place as it was before the first change it does not include
        let mut shown: BTreeMap<Place, Option<TileKind>> = BTreeMap::new();
        for (place, before) in self.unshown.iter().flat_map(|change| &change.places) {
            shown.entry(*place).or_insert(*before);
        }
        shown
            .into_iter()
            .map(|(place, shown)| {
                let kind = self.map.kind(place);
                FlatHex {
                    corners: place.corners(),
                    colour: flat_colour(kind, self.map.lift(place)),
                    alpha: 255,
                    cleared: kind != shown,
                }
            })
            .collect()
    }

    /// The map to lay out again, if it has changed since the last time one was
    /// asked for. An edit made while one is laid out is asked for at once: the
    /// threads take the newest when they are free (`workers.rs`).
    pub fn next_refresh(&mut self) -> Option<Refresh> {
        if self.refresh_requested == Some(self.revision) {
            return None;
        }
        self.refresh_requested = Some(self.revision);
        Some(Refresh {
            revision: self.revision,
            seed: self.seed,
            map: self.map.clone(),
        })
    }

    /// The revision of the map as it is now: it goes up with every change.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// A blueprint of the map as of `revision` is shown now.
    pub fn blueprint_arrived(&mut self, revision: u64) {
        self.unshown.retain(|change| change.revision > revision);
    }

    /// The blueprint of the map as of the revision could not be made. The map
    /// is not asked for again until it changes.
    pub fn blueprint_failed(&mut self, why: String) {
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
            Some(Start::new(20, 16).unwrap()),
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
    fn a_way_is_a_step_of_the_history_and_its_erasing_is_another() {
        use atrium_tiles::WayKind;
        let mut session = session("pa pa pa pa");
        let (west, north) = centre(0, 0);
        let (east, _) = centre(0, 3);
        let way = Way::new(WayKind::Footpath, &[(west, north), (east, north)]).unwrap();
        let first = session.revision();
        session.draw_way(way.clone()).unwrap();
        assert_eq!(session.map.ways(), std::slice::from_ref(&way));
        assert!(session.revision() > first);
        // a way changes no tile: no hexagon stands in for the blueprint
        assert!(session.flat_hexes().is_empty());
        let middle = ((west + east) / 2.0, north);
        session.erase_ways_near(middle, 10.0).unwrap();
        assert_eq!(session.map.ways().len(), 2);
        session.erase_generated_path().unwrap();
        assert!(!session.map.has_generated_path());
        session.undo();
        assert!(session.map.has_generated_path());
        session.undo();
        assert_eq!(session.map.ways(), std::slice::from_ref(&way));
        session.redo();
        assert_eq!(session.map.ways().len(), 2);
        session.undo();
        session.undo();
        assert!(session.map.ways().is_empty());
        assert_eq!(session.map, TileMap::parse("pa pa pa pa").unwrap());
        // the map as text keeps them
        session.redo();
        assert_eq!(
            TileMap::parse(&session.map_text()).unwrap().ways(),
            session.map.ways()
        );
    }

    #[test]
    fn the_days_since_a_storm_are_a_step_of_the_history_that_changes_no_tile_and_the_text_keeps_them(
    ) {
        let mut session = session("pa pa");
        let first = session.revision();
        session.set_days_since_storm(Some(4)).unwrap();
        assert!(session.revision() > first);
        assert_eq!(session.map.days_since_storm(), Some(4));
        assert!(session.flat_hexes().is_empty());
        assert!(session.map_text().contains("storm 4"));
        assert_eq!(
            TileMap::parse(&session.map_text())
                .unwrap()
                .days_since_storm(),
            Some(4)
        );
        // said again it is no step, and a note says so
        let said = session.revision();
        session.set_days_since_storm(Some(4)).unwrap();
        assert_eq!(session.revision(), said);
        assert!(session
            .note
            .as_deref()
            .is_some_and(|note| note.contains("already")));
        session.set_days_since_storm(None).unwrap();
        assert_eq!(session.map, TileMap::parse("pa pa").unwrap());
        session.undo();
        assert_eq!(session.map.days_since_storm(), Some(4));
        session.undo();
        assert_eq!(session.map.days_since_storm(), None);
    }

    #[test]
    fn a_way_that_is_refused_and_an_erasing_of_nothing_are_no_step() {
        use atrium_tiles::WayKind;
        let mut session = session("pa la");
        let before = session.revision();
        let (east, north) = centre(0, 0);
        let (lake_east, _) = centre(0, 1);
        let refusal = session
            .draw_way(Way::new(WayKind::Track, &[(east, north), (lake_east, north)]).unwrap())
            .unwrap_err();
        assert!(refusal.contains("the lake"), "{refusal}");
        session.erase_ways_near((east, north), 5.0).unwrap();
        assert!(session.note().unwrap().contains("no way within"));
        session.erase_generated_path().unwrap();
        session.erase_generated_path().unwrap();
        assert!(session.note().unwrap().contains("erased already"));
        // only the one erasing of the generated path was a step
        assert_eq!(session.revision(), before + 1);
        session.undo();
        session.undo();
        assert_eq!(session.note(), Some("nothing to undo"));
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
    fn a_click_on_the_chosen_row_chooses_none_and_then_the_map_is_looked_at_not_changed() {
        let mut session = session("pa la");
        assert_eq!(session.choice(), Some(Choice::Kind(TileKind::Wood)));
        session.row_clicked(Choice::Kind(TileKind::Wood));
        assert_eq!(session.choice(), None);
        assert!(session.title().starts_with("Atrium map: nothing chosen"));
        // a click and a stroke change nothing, no tile lights up and no place is offered
        let before = session.revision();
        session.press(centre(0, 0), false);
        session.drag_to(centre(0, 1));
        session.release();
        assert_eq!(session.map, TileMap::parse("pa la").unwrap());
        assert_eq!(session.revision(), before);
        assert!(session.hover(Some(centre(0, 0))).is_none());
        assert!(session.spot_hexes(Some(centre(0, 5))).is_empty());
        // a click on another row chooses it, and on a row that is not the chosen one that row
        session.row_clicked(Choice::Raise);
        assert_eq!(session.choice(), Some(Choice::Raise));
        session.row_clicked(Choice::Kind(TileKind::Wood));
        assert_eq!(session.choice(), Some(Choice::Kind(TileKind::Wood)));
        // with none chosen, taking the kind under the pointer chooses it
        session.choose_none();
        session.press(centre(0, 1), true);
        assert_eq!(session.choice(), Some(Choice::Kind(TileKind::Lake)));
    }

    #[test]
    fn taking_a_kind_chooses_it_and_changes_nothing() {
        let mut session = session("pa he");
        session.press(centre(0, 1), true);
        assert_eq!(session.choice(), Some(Choice::Kind(TileKind::Heath)));
        assert_eq!(session.map, TileMap::parse("pa he").unwrap());
        session.press(centre(0, 9), true);
        assert!(session.note.is_some());
        assert_eq!(session.choice(), Some(Choice::Kind(TileKind::Heath)));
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
    fn an_edit_made_while_a_refresh_runs_is_asked_for_at_once_and_stays_flat_until_its_own_arrives()
    {
        let mut session = session("pa pa pa");
        let running = session.next_refresh().unwrap().revision;
        session.press(centre(0, 0), false);
        session.release();
        // not held back until the running one is done: the layout thread is free while its pieces are cut
        let first = session.next_refresh().expect("asked for at once");
        assert_eq!(first.revision, 1);
        assert_eq!(session.next_refresh(), None, "once for each change");
        session.press(centre(0, 1), false);
        session.release();
        let second = session.next_refresh().expect("and so is the next");
        assert_eq!(second.revision, 2);
        assert_eq!(second.map, session.map);
        session.blueprint_arrived(running);
        assert_eq!(session.flat_hexes().len(), 2);
        session.blueprint_arrived(first.revision);
        assert_eq!(session.flat_hexes().len(), 1);
        session.blueprint_arrived(second.revision);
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
    fn a_changed_tile_is_cleared_only_while_it_is_of_another_kind_than_the_blueprint_shows() {
        let mut session = session("pa pa");
        let shown = session.next_refresh().unwrap().revision;
        session.blueprint_arrived(shown);
        let cleared = |session: &Session, place: Place| {
            session
                .flat_hexes()
                .into_iter()
                .find(|hex| hex.corners == place.corners())
                .expect("a changed tile")
                .cleared
        };
        session.press(centre(0, 1), false);
        session.release();
        assert!(cleared(&session, Place::new(0, 1)), "pasture is wood now");
        // undone before a blueprint with it came: the tile is what the blueprint shows again
        session.undo();
        assert!(!cleared(&session, Place::new(0, 1)));
        session.redo();
        assert!(cleared(&session, Place::new(0, 1)));
        // a raised tile is of the kind it was: what stands on it stays
        session.choose(Choice::Raise);
        session.press(centre(0, 0), false);
        session.release();
        assert!(!cleared(&session, Place::new(0, 0)));
        // once the blueprint shows the wood, painting it pasture again clears it
        let wood = session.next_refresh().unwrap().revision;
        session.blueprint_arrived(wood);
        session.choose(Choice::Kind(TileKind::Pasture));
        session.press(centre(0, 1), false);
        session.release();
        assert!(cleared(&session, Place::new(0, 1)));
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
        let code = session.share_code.clone().unwrap();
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

    fn blank(choice: Choice) -> Session {
        Session::new(None, 1, TileMap::parse("pa").unwrap(), choice)
    }

    #[test]
    fn a_map_begun_from_one_tile_has_no_share_code_and_says_so_by_leaving_it_out() {
        let mut blank = blank(Choice::Kind(TileKind::Wood));
        assert_eq!(blank.title(), "Atrium map: wood");
        blank.press(centre(0, 1), false);
        blank.release();
        assert_eq!(blank.title(), "Atrium map: wood");
        assert_eq!(blank.map.kind(Place::new(0, 1)), Some(TileKind::Wood));
    }

    #[test]
    fn the_spots_follow_every_change_and_undo() {
        let mut session = session("pa");
        assert_eq!(session.spots().len(), 6);
        session.press(centre(0, 1), false);
        session.release();
        assert_eq!(session.spots().len(), 8);
        assert!(!session.spots().contains(&Place::new(0, 1)));
        session.undo();
        assert_eq!(session.spots().len(), 6);
    }

    #[test]
    fn a_kind_shows_a_pale_hexagon_smaller_than_a_tile_on_every_spot() {
        let session = session("pa");
        let hexes = session.spot_hexes(None);
        assert_eq!(hexes.len(), 6);
        for hex in &hexes {
            assert_eq!(hex.colour, [255, 255, 255]);
            assert!(hex.alpha < 255 && hex.alpha > 0);
        }
        // each is inside the tile of its place, and closer to its centre than the tile's corners
        for (hex, place) in hexes.iter().zip(session.spots()) {
            let (east, north) = place.centre();
            for (corner, tile_corner) in hex.corners.iter().zip(place.corners()) {
                let inner = (corner.0 - east).hypot(corner.1 - north);
                let outer = (tile_corner.0 - east).hypot(tile_corner.1 - north);
                assert!(inner < outer && inner > outer * 0.7);
            }
        }
    }

    #[test]
    fn the_spot_under_the_pointer_is_the_kinds_colour_and_half_see_through_over_the_pale_one() {
        let session = session("pa");
        let spot = *session.spots().iter().next().unwrap();
        let hexes = session.spot_hexes(Some(spot.centre()));
        assert_eq!(hexes.len(), 7);
        let last = hexes.last().unwrap();
        assert_eq!(last.colour, TileKind::Wood.colour());
        assert_eq!(last.alpha, 128);
        // a pointer on the tile or far away shows no such spot
        assert_eq!(session.spot_hexes(Some(centre(0, 0))).len(), 6);
        assert_eq!(session.spot_hexes(Some(centre(0, 9))).len(), 6);
    }

    #[test]
    fn the_tile_under_the_pointer_lights_up_when_a_kind_is_chosen() {
        let mut session = session("pa wo");
        let lit = session.hover(Some(centre(0, 0))).expect("a tile");
        assert_eq!(lit.corners, Place::new(0, 0).corners());
        // a tile of the chosen kind lights up as any other
        let same = session.hover(Some(centre(0, 1))).expect("a tile");
        assert_eq!(same.corners, Place::new(0, 1).corners());
        // a place with no tile, no pointer and a tool light nothing up
        assert_eq!(session.hover(Some(centre(0, 2))), None);
        assert_eq!(session.hover(None), None);
        session.choose(Choice::Raise);
        assert_eq!(session.hover(Some(centre(0, 0))), None);
    }

    #[test]
    fn a_tool_shows_no_spots() {
        let mut session = session("pa");
        for choice in [Choice::Raise, Choice::Lower, Choice::Level, Choice::Erase] {
            session.choose(choice);
            assert!(
                session.spot_hexes(Some(centre(0, 1))).is_empty(),
                "{choice:?}"
            );
        }
    }

    fn nothing_near(_: (f64, f64)) -> Vec<atrium_tiles::Stretch> {
        Vec::new()
    }

    /// A drag of the footpath tool over `points`, as the window reports it: the press at the first,
    /// the others as the pointer moves, then the release.
    fn drag_path(session: &mut Session, points: &[(f64, f64)]) {
        session.path_press(points[0]);
        for point in &points[1..] {
            session.path_drag_to(*point, &nothing_near);
        }
        session.path_release(&nothing_near);
    }

    /// Points along a gentle wave from `from` east for `metres`, a point every metre.
    fn wave(from: (f64, f64), metres: usize) -> Vec<(f64, f64)> {
        (0..=metres)
            .map(|step| {
                let along = step as f64;
                (from.0 + along, from.1 + (along * 0.9).sin() * 0.4)
            })
            .collect()
    }

    #[test]
    fn a_freehand_drag_draws_one_smoothed_way_of_the_chosen_kind_and_is_one_step() {
        let mut session = session("pa pa pa pa");
        session.choose(Choice::Track);
        let from = centre(0, 0);
        let drag = wave(from, 40);
        drag_path(&mut session, &drag);
        let [way] = session.map.ways() else {
            panic!("one way: {:?}", session.map.ways());
        };
        assert_eq!(way.kind(), atrium_tiles::WayKind::Track);
        let points = way.points();
        // the ends are where the hand began and ended, to the decimetre it is kept to
        let (first, last) = (points[0], points[points.len() - 1]);
        assert!((first.0 - drag[0].0).hypot(first.1 - drag[0].1) < 0.1);
        assert!((last.0 - drag[40].0).hypot(last.1 - drag[40].1) < 0.1);
        // smoothed and kept about every metre: forty metres is about forty points
        assert!(points.len() > 35 && points.len() < 50, "{}", points.len());
        assert!(session.path_preview().is_none());
        session.undo();
        assert!(session.map.ways().is_empty());
        session.redo();
        assert_eq!(session.map.ways().len(), 1);
    }

    #[test]
    fn a_drag_of_under_two_metres_draws_nothing_and_is_no_step() {
        let mut session = session("pa pa pa pa");
        session.choose(Choice::Footpath);
        let before = session.revision();
        drag_path(&mut session, &wave(centre(0, 0), 1));
        assert!(session.map.ways().is_empty());
        assert_eq!(session.revision(), before);
        assert!(session.path_preview().is_none());
        session.undo();
        assert_eq!(session.note(), Some("nothing to undo"));
    }

    #[test]
    fn a_way_being_dragged_is_previewed_as_it_will_be_drawn() {
        let mut session = session("pa pa pa pa");
        session.choose(Choice::Footpath);
        let drag = wave(centre(0, 0), 30);
        session.path_press(drag[0]);
        session.path_drag_to(drag[1], &nothing_near);
        assert!(session.path_preview().is_none(), "under 2 m is no way yet");
        for point in &drag[2..] {
            session.path_drag_to(*point, &nothing_near);
        }
        let preview = session.path_preview().expect("a way to show");
        assert_eq!(preview.kind, atrium_tiles::WayKind::Footpath);
        assert_eq!(preview.refusal, None);
        assert!(preview.points.len() > 25, "{}", preview.points.len());
        // not committed until it is let go
        assert!(session.map.ways().is_empty());
    }

    #[test]
    fn a_click_starts_a_straight_way_the_next_ends_and_the_preview_follows_the_pointer() {
        let mut session = session("pa pa pa pa");
        session.choose(Choice::Footpath);
        let (start, end) = (centre(0, 0), centre(0, 3));
        session.path_click(start, &nothing_near);
        assert_eq!(session.path_tool.start(), Some(start));
        assert!(session.map.ways().is_empty());
        assert!(session.path_preview().is_none());
        session.path_hover(centre(0, 2), &nothing_near);
        let preview = session
            .path_preview()
            .expect("the way as far as the pointer");
        assert_eq!(preview.points.len(), 2);
        assert!((preview.points[0].0 - start.0).abs() < 0.1);
        assert!((preview.points[1].0 - centre(0, 2).0).abs() < 0.1);
        session.path_click(end, &nothing_near);
        let [way] = session.map.ways() else {
            panic!("one straight way");
        };
        assert_eq!(way.points().len(), 2);
        // the start is forgotten with the click that used it; a third click starts another
        assert_eq!(session.path_tool.start(), None);
        assert!(session.path_preview().is_none());
        session.path_click(start, &nothing_near);
        assert_eq!(session.path_tool.start(), Some(start));
        assert_eq!(session.map.ways().len(), 1);
        session.undo();
        assert!(session.map.ways().is_empty());
    }

    #[test]
    fn escape_and_choosing_a_tool_forget_the_start_and_the_pointer_without_one_shows_nothing() {
        let mut session = session("pa pa pa pa");
        session.choose(Choice::Footpath);
        session.path_hover(centre(0, 1), &nothing_near);
        assert!(session.path_preview().is_none(), "no start, no preview");
        session.path_click(centre(0, 0), &nothing_near);
        session.path_cancel();
        assert_eq!(session.path_tool.start(), None);
        session.path_hover(centre(0, 1), &nothing_near);
        assert!(session.path_preview().is_none());
        for other in [Choice::Track, Choice::Raise, Choice::Footpath] {
            session.choose(Choice::Footpath);
            session.path_click(centre(0, 0), &nothing_near);
            session.choose(other);
            assert_eq!(session.path_tool.start(), None, "{other:?}");
        }
    }

    #[test]
    fn painting_a_tile_with_the_paint_tool_leaves_the_start_and_the_choice_as_they_were() {
        let mut session = session("pa pa pa pa");
        session.choose(Choice::Footpath);
        session.path_click(centre(0, 0), &nothing_near);
        session.paint_once(Place::new(0, 2), Choice::Kind(TileKind::Wood));
        assert_eq!(session.map.kind(Place::new(0, 2)), Some(TileKind::Wood));
        assert_eq!(session.choice(), Some(Choice::Footpath));
        assert_eq!(session.path_tool.start(), Some(centre(0, 0)));
    }

    #[test]
    fn a_way_the_map_refuses_is_previewed_red_says_why_in_the_title_and_commits_nothing() {
        let mut session = session("pa la pa");
        session.choose(Choice::Footpath);
        let before = session.revision();
        session.path_click(centre(0, 0), &nothing_near);
        // the pointer over the lake: the preview is red, with the tiles crate's reason
        session.path_hover(centre(0, 1), &nothing_near);
        let preview = session.path_preview().expect("a preview, red");
        let why = preview.refusal.clone().expect("refused");
        assert!(why.contains("the lake"), "{why}");
        assert!(session.title().ends_with(&why), "{}", session.title());
        // a click ends it there: nothing is drawn, the title says why, and the start is kept
        session.path_click(centre(0, 1), &nothing_near);
        assert!(session.map.ways().is_empty());
        assert_eq!(session.revision(), before);
        assert_eq!(session.note(), Some(why.as_str()));
        assert_eq!(session.path_tool.start(), Some(centre(0, 0)));
        // the pointer back over land: no longer red, and the title is clear again once the note is
        session.choose(Choice::Footpath);
        session.path_click(centre(0, 0), &nothing_near);
        let (east, north) = centre(0, 0);
        session.path_hover((east + 5.0, north), &nothing_near);
        assert_eq!(session.path_preview().unwrap().refusal, None);
        assert_eq!(session.note(), None);
    }

    #[test]
    fn a_freehand_way_into_the_lake_is_refused_on_release_and_changes_nothing() {
        let mut session = session("pa la");
        session.choose(Choice::Track);
        let before = session.revision();
        let (east, north) = centre(0, 0);
        let (lake_east, _) = centre(0, 1);
        let across: Vec<(f64, f64)> = (0..)
            .map(|step| (east + f64::from(step), north))
            .take_while(|point| point.0 <= lake_east)
            .collect();
        session.path_press(across[0]);
        for point in &across[1..] {
            session.path_drag_to(*point, &nothing_near);
        }
        assert!(
            session.path_preview().unwrap().refusal.is_some(),
            "red while drawn"
        );
        session.path_release(&nothing_near);
        assert!(session.map.ways().is_empty());
        assert_eq!(session.revision(), before);
        assert!(session.note().unwrap().contains("the lake"));
        assert!(session.path_preview().is_none());
    }

    /// Five rows of four tiles, room for paths across the middle of it.
    const FIELD: &str = "pa pa pa pa\n pa pa pa pa\npa pa pa pa\n pa pa pa pa\npa pa pa pa";

    /// Three footpaths drawn across the middle of the field, each 10 m south of the one before it;
    /// the middle one is at the point returned.
    fn striped(session: &mut Session) -> (f64, f64) {
        let (east, north) = centre(2, 1);
        for stripe in 0..3 {
            let across = north + (f64::from(stripe) - 1.0) * 10.0;
            let way = Way::new(
                atrium_tiles::WayKind::Footpath,
                &[(east - 20.0, across), (east + 20.0, across)],
            )
            .unwrap();
            session.draw_way(way).unwrap();
        }
        (east, north)
    }

    #[test]
    fn an_erase_drag_over_several_ways_is_one_step_of_the_history() {
        let mut session = session(FIELD);
        let (east, north) = striped(&mut session);
        session.choose(Choice::ErasePath);
        let revision = session.revision();
        // down across all three stripes in a few reports of the pointer, as the hand makes them
        session.path_press((east, north - 13.0));
        for step in 1..=5 {
            session.path_drag_to((east, north - 13.0 + f64::from(step) * 7.0), &nothing_near);
        }
        // each report changed the map at once, and the stripes are cut where it went through
        assert!(session.revision() > revision);
        assert_eq!(session.map.ways().len(), 6, "each cut in two");
        session.path_release(&nothing_near);
        assert_eq!(session.map.ways().len(), 6);
        // one undo gives back all three, whole
        session.undo();
        assert_eq!(session.map.ways().len(), 3);
        session.redo();
        assert_eq!(session.map.ways().len(), 6);
        // the three stripes were three steps before it
        for _ in 0..4 {
            session.undo();
        }
        assert!(session.map.ways().is_empty());
        session.undo();
        assert_eq!(session.note(), Some("nothing to undo"));
    }

    #[test]
    fn an_erase_drag_that_touches_nothing_is_no_step_and_leaves_what_is_drawn() {
        let mut session = session(FIELD);
        let (east, north) = striped(&mut session);
        session.choose(Choice::ErasePath);
        session.path_press((east, north + 50.0));
        session.path_drag_to((east + 15.0, north + 50.0), &nothing_near);
        session.path_release(&nothing_near);
        assert_eq!(session.map.ways().len(), 3);
        session.undo();
        assert_eq!(
            session.map.ways().len(),
            2,
            "that undid the last way, not an erasing"
        );
    }

    #[test]
    fn a_click_of_the_eraser_takes_a_way_within_two_metres_and_the_generated_path_where_it_is() {
        let mut session = session(FIELD);
        let (east, north) = striped(&mut session);
        session.choose(Choice::ErasePath);
        // 1.5 m from the first stripe: it is cut at the click, two ways, and one step
        session.path_press((east, north + 1.5));
        session.path_click((east, north + 1.5), &nothing_near);
        assert_eq!(session.map.ways().len(), 4);
        session.undo();
        assert_eq!(session.map.ways().len(), 3);
        // 5 m from any: nothing, and it says so
        let before = session.revision();
        session.path_press((east, north + 5.0));
        session.path_click((east, north + 5.0), &nothing_near);
        assert_eq!(session.revision(), before);
        assert!(session.note().unwrap().contains("no path within"));
        // on the generated path, whose stretch the pieces would give: it goes, in the same one step
        let generated = atrium_tiles::Stretch {
            from: (east - 30.0, north + 30.0),
            to: (east + 30.0, north + 30.0),
            kind: atrium_tiles::WayKind::Footpath,
        };
        let near_generated = move |_: (f64, f64)| vec![generated];
        session.path_press((east, north + 30.5));
        session.path_click((east, north + 30.5), &near_generated);
        assert!(!session.map.has_generated_path());
        assert_eq!(session.map.ways().len(), 3);
        session.undo();
        assert!(session.map.has_generated_path());
    }

    #[test]
    fn nothing_changes_the_map_while_the_eraser_is_down() {
        let mut session = session(FIELD);
        let (east, north) = striped(&mut session);
        session.choose(Choice::ErasePath);
        session.path_press((east, north));
        let way = Way::new(
            atrium_tiles::WayKind::Track,
            &[(east - 5.0, north + 5.0), (east + 5.0, north + 5.0)],
        )
        .unwrap();
        assert!(session.draw_way(way).is_err());
        session.undo();
        session.path_release(&nothing_near);
        assert_eq!(session.map.ways().len(), 3);
    }

    #[test]
    fn another_start_map_is_the_same_session_with_the_history_emptied_and_every_tile_shown_flat() {
        let first = Start::new(20, 16).unwrap();
        let mut session = Session::new(
            Some(first),
            1,
            TileMap::started(&first, 1),
            Choice::Kind(TileKind::Wood),
        );
        session.press(centre(8, 10), false);
        session.release();
        let before = session.revision();
        let refresh = session.next_refresh().unwrap();
        assert_eq!(refresh.seed, 1);
        session.blueprint_arrived(refresh.revision);
        assert!(session.flat_hexes().is_empty());

        let second = Start::new(24, 18)
            .unwrap()
            .with_coast(atrium_tiles::Coast::Chalk);
        session.start_again(second, 3).unwrap();
        let started = TileMap::started(&second, 3);
        assert_eq!(session.map(), &started);
        assert_eq!(session.seed(), 3);
        assert_eq!(
            session.share_code,
            Some(started.shared(&second, 3)),
            "the share code is of the new start"
        );
        assert!(
            session.revision() > before,
            "the revision goes on, never back"
        );
        assert_eq!(session.next_refresh().map(|refresh| refresh.seed), Some(3));
        session.undo();
        assert_eq!(session.note(), Some("nothing to undo"));
        assert_eq!(session.map(), &started);
        let shown: BTreeSet<Place> = session
            .flat_hexes()
            .iter()
            .map(|hex| {
                let corners = hex.corners.len() as f64;
                Place::at(
                    hex.corners.iter().map(|corner| corner.0).sum::<f64>() / corners,
                    hex.corners.iter().map(|corner| corner.1).sum::<f64>() / corners,
                )
            })
            .collect();
        for place in extent::tiles(&started) {
            assert!(shown.contains(&place), "{place:?} is shown flat");
        }
        session.blueprint_arrived(session.revision());
        assert!(session.flat_hexes().is_empty());
    }

    #[test]
    fn another_start_map_is_refused_while_a_stroke_is_going_on() {
        let first = Start::new(20, 16).unwrap();
        let mut session = Session::new(
            Some(first),
            1,
            TileMap::started(&first, 1),
            Choice::Kind(TileKind::Wood),
        );
        session.press(centre(8, 10), false);
        let revision = session.revision();
        assert!(session.start_again(first, 2).is_err());
        assert_eq!((session.revision(), session.seed()), (revision, 1));
    }
}
