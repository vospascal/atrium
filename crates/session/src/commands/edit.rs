//! Taking a document back along its history, and forward again.

use super::dispatch::Reported;
use super::validate::refuse;
use crate::api::EngineError;
use crate::command::Document;
use crate::engine::undo::Version;
use crate::engine::{lock, Engine};

/// Which way along a history.
#[derive(Clone, Copy)]
pub(super) enum Direction {
    Back,
    Forward,
}

impl Engine {
    /// Whether `document` has a step to go to in `direction`: the check of
    /// `edit.undo` and `edit.redo`.
    pub(super) fn check_travel(
        &self,
        document: Document,
        direction: Direction,
    ) -> Result<(), EngineError> {
        let possible = match document {
            Document::Scene => {
                let current = Version::of(&lock(&self.scene));
                let track = lock(&self.track);
                match direction {
                    Direction::Back => track.history.can_undo(&current),
                    Direction::Forward => track.history.can_redo(),
                }
            }
            Document::Lab => {
                let lab = lock(&self.lab);
                match direction {
                    Direction::Back => lab.history.can_undo(&lab.mix()),
                    Direction::Forward => lab.history.can_redo(),
                }
            }
        };
        if possible {
            return Ok(());
        }
        let what = match direction {
            Direction::Back => "undo",
            Direction::Forward => "redo",
        };
        refuse(match document {
            Document::Scene => format!("there is nothing to {what}"),
            Document::Lab => format!("there is nothing to {what} in the lab's mixer"),
        })
    }

    /// Take `document` one step back or forward, which `check_travel` has
    /// found there is. Bringing back a removed sound builds it again, which
    /// takes a moment, like adding one.
    pub(super) fn edit_travel(
        &self,
        document: Document,
        direction: Direction,
    ) -> Result<Reported, EngineError> {
        let travelled = match document {
            Document::Scene => {
                let current = Version::of(&lock(&self.scene));
                let moved = {
                    let mut track = lock(&self.track);
                    match direction {
                        Direction::Back => track.history.undo(current),
                        Direction::Forward => track.history.redo(current),
                    }
                };
                match moved {
                    Some((label, version)) => {
                        self.restore(version)?;
                        self.note_unsaved(&Version::of(&lock(&self.scene)));
                        Some(label)
                    }
                    None => None,
                }
            }
            Document::Lab => {
                let mut lab = lock(&self.lab);
                let current = lab.mix();
                let moved = match direction {
                    Direction::Back => lab.history.undo(current),
                    Direction::Forward => lab.history.redo(current),
                };
                match moved {
                    Some((label, mix)) => {
                        lab.put_back_mix(mix, &self.analysis)?;
                        Some(label)
                    }
                    None => None,
                }
            }
        };
        Ok(Reported {
            travelled,
            ..Reported::default()
        })
    }
}
