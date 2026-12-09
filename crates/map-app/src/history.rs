//! Undo and redo. A step is a whole gesture, however many tiles it changed.
//! A map is cheap to keep (a table of some hundreds of tiles) and a restored
//! map is exactly what it was, so a step holds the map to go back to rather
//! than the inverse of each change, which would have to know how to put back a
//! tile's kind, its mark and its absence one by one.

use atrium_tiles::{Place, TileMap};

/// The map to restore, and the places that differ between it and the map it replaces.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub map: TileMap,
    pub places: Vec<Place>,
}

#[derive(Debug, Default)]
pub struct History {
    undoable: Vec<Step>,
    redoable: Vec<Step>,
}

impl History {
    /// A gesture changed `places` of `before`. A new gesture ends what could be redone.
    pub fn record(&mut self, before: TileMap, places: Vec<Place>) {
        self.undoable.push(Step {
            map: before,
            places,
        });
        self.redoable.clear();
    }

    /// Takes the last step back. `current` is what it replaces, which redo restores.
    pub fn undo(&mut self, current: &TileMap) -> Option<Step> {
        let step = self.undoable.pop()?;
        self.redoable.push(Step {
            map: current.clone(),
            places: step.places.clone(),
        });
        Some(step)
    }

    pub fn redo(&mut self, current: &TileMap) -> Option<Step> {
        let step = self.redoable.pop()?;
        self.undoable.push(Step {
            map: current.clone(),
            places: step.places.clone(),
        });
        Some(step)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use atrium_tiles::TileKind;

    fn map(text: &str) -> TileMap {
        TileMap::parse(text).unwrap()
    }

    #[test]
    fn undo_gives_back_the_map_before_and_redo_the_map_after() {
        let first = map("pa pa");
        let second = first.painted(Place::new(0, 1), TileKind::Wood);
        let mut history = History::default();
        history.record(first.clone(), vec![Place::new(0, 1)]);

        let undone = history.undo(&second).unwrap();
        assert_eq!(undone.map, first);
        assert_eq!(undone.places, [Place::new(0, 1)]);
        let redone = history.redo(&first).unwrap();
        assert_eq!(redone.map, second);
    }

    #[test]
    fn nothing_to_undo_or_redo_is_none() {
        let mut history = History::default();
        let current = map("pa");
        assert_eq!(history.undo(&current), None);
        assert_eq!(history.redo(&current), None);
    }

    #[test]
    fn a_new_gesture_after_an_undo_ends_the_redo() {
        let first = map("pa pa");
        let second = first.painted(Place::new(0, 0), TileKind::Wood);
        let mut history = History::default();
        history.record(first.clone(), vec![Place::new(0, 0)]);
        history.undo(&second);
        history.record(first, vec![Place::new(0, 1)]);
        assert_eq!(history.redo(&second), None);
    }

    #[test]
    fn steps_come_back_last_first() {
        let zero = map("pa pa pa");
        let one = zero.painted(Place::new(0, 0), TileKind::Wood);
        let two = one.painted(Place::new(0, 1), TileKind::Wood);
        let mut history = History::default();
        history.record(zero.clone(), vec![Place::new(0, 0)]);
        history.record(one.clone(), vec![Place::new(0, 1)]);
        assert_eq!(history.undo(&two).unwrap().map, one);
        assert_eq!(history.undo(&one).unwrap().map, zero);
        assert_eq!(history.undo(&zero), None);
    }
}
