//! Undo and redo, as two stacks of earlier and later versions.
//!
//! It knows nothing of scenes: it keeps whatever versions it is given, each
//! under the name of the step that followed it, so a menu can say "Undo Move
//! robin". The engine decides what a version holds and how to go back to one.

/// The most steps kept; older ones are forgotten.
const MOST_STEPS: usize = 200;

/// A version, and the name of the step that left it.
#[derive(Debug, Clone)]
struct Step<T> {
    label: String,
    version: T,
}

/// Versions before and after the one in use.
#[derive(Debug, Clone)]
pub(crate) struct History<T> {
    /// Oldest first.
    past: Vec<Step<T>>,
    /// Nearest last, so the next redo is popped.
    future: Vec<Step<T>>,
    /// The gesture that made the newest step, while nothing since could end
    /// it: a later step of the same gesture joins that step.
    gesture: Option<String>,
}

impl<T> Default for History<T> {
    fn default() -> Self {
        Self {
            past: Vec::new(),
            future: Vec::new(),
            gesture: None,
        }
    }
}

impl<T: Clone + PartialEq> History<T> {
    /// Keep `version`, the one in use just before the step `label`. Anything
    /// that could be redone is gone: a new step starts a new future, and
    /// ends any gesture.
    pub(crate) fn remember(&mut self, label: &str, version: T) {
        self.gesture = None;
        self.push(label, version);
    }

    /// Keep `version`, the one in use just before a step of `gesture` named
    /// `label`, unless the newest step is of the same gesture: then this
    /// step joins it, and going back still goes to before its first. A
    /// gesture is a drag the caller names; nothing else, such as a time
    /// window, decides what joins. Returns the name of the step joined or
    /// started.
    pub(crate) fn remember_gesture(&mut self, gesture: &str, label: &str, version: T) -> String {
        if self.gesture.as_deref() == Some(gesture) {
            if let Some(newest) = self.past.last() {
                return newest.label.clone();
            }
        }
        self.push(label, version);
        self.gesture = Some(gesture.to_owned());
        label.to_owned()
    }

    fn push(&mut self, label: &str, version: T) {
        self.future.clear();
        self.past.push(Step {
            label: label.to_owned(),
            version,
        });
        if self.past.len() > MOST_STEPS {
            self.past.remove(0);
        }
    }

    /// The step to go back from `current`, and the version it left, which can
    /// be redone from then on. A step that changed nothing, such as a drag
    /// let go where it began, is passed over rather than undone to no
    /// effect. Ends any gesture.
    pub(crate) fn undo(&mut self, current: T) -> Option<(String, T)> {
        self.gesture = None;
        while let Some(step) = self.past.pop() {
            if step.version != current {
                self.future.push(Step {
                    label: step.label.clone(),
                    version: current,
                });
                return Some((step.label, step.version));
            }
        }
        None
    }

    /// Whether an undo from `current` has a step to go back: one that left a
    /// version other than `current`, as `undo` finds it.
    pub(crate) fn can_undo(&self, current: &T) -> bool {
        self.past.iter().any(|step| step.version != *current)
    }

    /// Whether there is a step to redo.
    pub(crate) fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    /// The step to go forward again from `current`, and the version it led
    /// to, which can be undone again. Ends any gesture.
    pub(crate) fn redo(&mut self, current: T) -> Option<(String, T)> {
        self.gesture = None;
        let step = self.future.pop()?;
        self.past.push(Step {
            label: step.label.clone(),
            version: current,
        });
        Some((step.label, step.version))
    }

    /// The steps that can be undone, oldest first.
    pub(crate) fn undoable(&self) -> Vec<String> {
        self.past.iter().map(|step| step.label.clone()).collect()
    }

    /// The steps that can be redone, next first.
    pub(crate) fn redoable(&self) -> Vec<String> {
        self.future
            .iter()
            .rev()
            .map(|step| step.label.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_and_redo_walk_back_and_forth() {
        let mut history = History::default();
        history.remember("Move robin", 1);
        assert!(history.can_undo(&2));
        assert!(
            !history.can_undo(&1),
            "a step that changed nothing is passed over"
        );
        assert!(!history.can_redo());
        history.undo(2);
        assert!(history.can_redo());
    }

    #[test]
    fn undo_and_redo_walk_back_and_forth_in_order() {
        let mut history = History::default();
        history.remember("Move robin", 1);
        history.remember("Louder", 2);
        assert_eq!(history.undoable(), ["Move robin", "Louder"]);
        assert_eq!(history.undo(3), Some(("Louder".into(), 2)));
        assert_eq!(history.redoable(), ["Louder"]);
        assert_eq!(history.undo(2), Some(("Move robin".into(), 1)));
        assert_eq!(history.undo(1), None);
        assert_eq!(history.redoable(), ["Move robin", "Louder"]);
        assert_eq!(history.redo(1), Some(("Move robin".into(), 2)));
        assert_eq!(history.redo(2), Some(("Louder".into(), 3)));
        assert_eq!(history.redo(3), None);
        assert_eq!(history.undoable(), ["Move robin", "Louder"]);
    }

    /// Undoing what changed nothing would look like a broken undo.
    #[test]
    fn steps_that_changed_nothing_are_passed_over() {
        let mut history = History::default();
        history.remember("Move robin", 1);
        history.remember("Drag let go where it began", 2);
        assert_eq!(history.undo(2), Some(("Move robin".into(), 1)));
        assert_eq!(history.redoable(), ["Move robin"]);
    }

    #[test]
    fn a_new_step_forgets_what_could_be_redone() {
        let mut history = History::default();
        history.remember("Move robin", 1);
        assert_eq!(history.undo(2), Some(("Move robin".into(), 1)));
        history.remember("Louder", 1);
        assert!(history.redoable().is_empty());
    }

    #[test]
    fn only_the_newest_steps_are_kept() {
        let mut history = History::default();
        for version in 0..MOST_STEPS + 5 {
            history.remember("Step", version);
        }
        assert_eq!(history.undoable().len(), MOST_STEPS);
        assert_eq!(
            history.undo(usize::MAX),
            Some(("Step".into(), MOST_STEPS + 4))
        );
    }

    /// A drag is one step that goes back to before its first call; another
    /// gesture, a step of no gesture, an undo or a redo ends it.
    #[test]
    fn a_gesture_joins_its_own_newest_step_only() {
        let mut history = History::default();
        assert_eq!(history.remember_gesture("drag-1", "Level", 1), "Level");
        assert_eq!(
            history.remember_gesture("drag-1", "Other label", 2),
            "Level"
        );
        assert_eq!(history.remember_gesture("drag-1", "Level", 3), "Level");
        assert_eq!(history.undoable(), ["Level"]);
        assert_eq!(history.undo(4), Some(("Level".into(), 1)));

        history.remember_gesture("drag-1", "Level", 1);
        history.remember_gesture("drag-2", "Level", 2);
        assert_eq!(history.undoable().len(), 2, "another gesture starts a step");
        history.remember("Louder", 3);
        history.remember_gesture("drag-2", "Level", 4);
        assert_eq!(history.undoable().len(), 4, "a step in between ends it");

        assert_eq!(history.undo(5), Some(("Level".into(), 4)));
        history.remember_gesture("drag-2", "Level", 4);
        assert_eq!(
            history.undoable().len(),
            4,
            "an undo ended it: this starts a step"
        );
        assert!(history.redoable().is_empty());
        assert_eq!(history.undo(5), Some(("Level".into(), 4)));
        assert!(history.redo(4).is_some());
        history.remember_gesture("drag-2", "Level", 6);
        assert_eq!(history.undoable().len(), 5, "a redo ended it too");
    }
}
