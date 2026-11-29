//! Running a command: checked, kept in the right history, put back if it
//! panics, and reported.
//!
//! What a command is (its name in an undo list, its kind, its body) is
//! decided by `dispatch`; this file decides what happens around the body for
//! each kind. The model is SoundCraft's `Engine::execute` (Apache-2.0,
//! `storytold/soundcraft`).

use std::panic::{catch_unwind, AssertUnwindSafe};

use super::dispatch::{can_run, dispatch, Body, CommandKind, Dispatch, Reported};
use crate::api::{Availability, EditHistory, EngineError};
use crate::command::{Command, Document, Outcome};
use crate::engine::undo::Version;
use crate::engine::{lock, Engine};

#[uniffi::export]
impl Engine {
    /// Do what `command` asks, and say what came of it.
    ///
    /// The command is checked before anything changes: a sound it names that
    /// the scene does not have, a number that is not one or is out of its
    /// range, a text that is empty, is `EngineError::Refused`, naming what
    /// to fix, and nothing is changed. A command that changes the scene or
    /// the lab's mixer is then kept in that document's history under its
    /// name, but only when it changed something: one that changed nothing
    /// leaves no step. If it fails half way, or panics (`EngineError::Internal`),
    /// the document is put back as it was, and what is heard with it.
    ///
    /// Commands that change a sound take a moment when they build one, as
    /// adding a sound or making it ambient do: call from a thread that is not
    /// the UI's.
    pub fn execute(&self, command: Command) -> Result<Outcome, EngineError> {
        self.run(command, None)
    }

    /// Do what `command` asks as a step of `gesture`, a name the caller gives
    /// to everything one drag does, such as `level:frog:7`. A step of the
    /// same gesture straight after another joins it, so a drag is one undo
    /// step that goes back to before its first call. What joins is decided by
    /// the name alone, never by time: another gesture, any other step that
    /// can be undone, and an undo or redo, end it. A command that is never in
    /// a history ignores the gesture.
    pub fn execute_merged(
        &self,
        command: Command,
        gesture: String,
    ) -> Result<Outcome, EngineError> {
        if gesture.trim().is_empty() {
            return Err(EngineError::Refused("a gesture needs a name".into()));
        }
        self.run(command, Some(gesture))
    }

    /// Whether `command` can run now, and if not, why, without running it or
    /// changing anything. The reason is what `execute` would refuse with:
    /// both ask the same check, so they cannot differ. A control that
    /// depends on it asks again when the state it depends on changes (the
    /// scene, the selection, the history), not every frame. What only
    /// running a command can find (a file that will not decode, a full
    /// command ring) is not foreseen, and `execute` still refuses it.
    pub fn check(&self, command: &Command) -> Availability {
        Availability::of(can_run(self, command))
    }

    /// The steps that can be undone and redone in `document`, by name.
    pub fn history(&self, document: Document) -> EditHistory {
        match document {
            Document::Scene => {
                let track = lock(&self.track);
                EditHistory {
                    undoable: track.history.undoable(),
                    redoable: track.history.redoable(),
                }
            }
            Document::Lab => {
                let lab = lock(&self.lab);
                EditHistory {
                    undoable: lab.history.undoable(),
                    redoable: lab.history.redoable(),
                }
            }
        }
    }

    /// Whether the scene differs from the version last saved or loaded, or,
    /// for a new scene, from how it started: there is nothing to lose until
    /// something is changed. One that is changed and then undone to where
    /// it was is saved again.
    pub fn unsaved(&self) -> bool {
        self.unsaved.load(std::sync::atomic::Ordering::Relaxed)
    }
}

impl Engine {
    fn run(&self, command: Command, gesture: Option<String>) -> Result<Outcome, EngineError> {
        let named = self.named_in(&command);
        let checked = command.clone();
        let Dispatch { label, kind, body } = dispatch(command);
        let label = match named {
            Some(named) => format!("{label} · {named}"),
            None => label.to_owned(),
        };
        match kind {
            CommandKind::Edit => self.run_scene_edit(&label, &checked, body, gesture),
            CommandKind::LabEdit => self.run_lab_edit(&label, &checked, body, gesture),
            CommandKind::Travel => self.run_travel(&checked, body),
            CommandKind::Listener => {
                can_run(self, &checked)?;
                let reported = self.guarded(body)?;
                Ok(Outcome {
                    changed: false,
                    step: None,
                    created: reported.created,
                })
            }
            CommandKind::File => {
                // A file is written from the scene as it stands, and what it
                // holds is noted as saved: no edit may come between.
                let _exclusive = lock(&self.execution);
                can_run(self, &checked)?;
                let reported = self.guarded(body)?;
                Ok(Outcome {
                    changed: false,
                    step: None,
                    created: reported.created,
                })
            }
        }
    }

    /// Run `body`, turning a panic into `EngineError::Internal`.
    fn guarded(&self, body: Body) -> Result<Reported, EngineError> {
        match catch_unwind(AssertUnwindSafe(|| body(self))) {
            Ok(result) => result,
            Err(panic) => {
                let reason = panic
                    .downcast_ref::<&str>()
                    .map(|reason| (*reason).to_owned())
                    .or_else(|| panic.downcast_ref::<String>().cloned())
                    .unwrap_or_else(|| "a panic with no message".to_owned());
                Err(EngineError::Internal(reason))
            }
        }
    }

    /// What an undo list adds to a command's name so a step can be told
    /// from its neighbours: the name of the sound it changes, and of the
    /// layer, as the scene shows them now ("Level · robin", "Place layer ·
    /// robin · body"). Every command that changes a sound names it in a
    /// field called `sound`, and a layer in one called `layer`, so they are
    /// read from the command's parameters as the JSON form carries them;
    /// a sound the scene does not have adds nothing (the command is refused
    /// anyway).
    fn named_in(&self, command: &Command) -> Option<String> {
        let parameters = serde_json::to_value(command).ok()?;
        let parameters = parameters.get("params")?;
        let sound_id = parameters.get("sound")?.as_str()?;
        let scene = lock(&self.scene);
        let sound = scene
            .description
            .sources
            .iter()
            .find(|source| source.id == sound_id)?;
        let layer = parameters
            .get("layer")
            .and_then(|layer| layer.as_str())
            .and_then(|key| sound.layers.iter().find(|layer| layer.key == key));
        Some(match layer {
            Some(layer) => format!("{} · {}", sound.name, layer.name),
            None => sound.name.clone(),
        })
    }

    /// A command that can change the scene: kept in its history when it did.
    fn run_scene_edit(
        &self,
        label: &str,
        command: &Command,
        body: Body,
        gesture: Option<String>,
    ) -> Result<Outcome, EngineError> {
        let _exclusive = lock(&self.execution);
        can_run(self, command)?;
        let before = Version::of(&lock(&self.scene));
        match self.guarded(body) {
            Ok(reported) => {
                let after = Version::of(&lock(&self.scene));
                let changed = after != before;
                let step = changed.then(|| {
                    let mut track = lock(&self.track);
                    match &gesture {
                        Some(gesture) => track.history.remember_gesture(gesture, label, before),
                        None => {
                            track.history.remember(label, before);
                            label.to_owned()
                        }
                    }
                });
                self.note_unsaved(&after);
                Ok(Outcome {
                    changed,
                    step,
                    created: reported.created,
                })
            }
            Err(error) => {
                // What the body wrote before it failed is taken back, and
                // what is heard follows.
                let now = Version::of(&lock(&self.scene));
                if now != before {
                    let _ = self.restore(before.clone());
                }
                self.note_unsaved(&before);
                Err(error)
            }
        }
    }

    /// A command that can change the lab's mixer: kept in the lab's history
    /// when it did.
    fn run_lab_edit(
        &self,
        label: &str,
        command: &Command,
        body: Body,
        gesture: Option<String>,
    ) -> Result<Outcome, EngineError> {
        let _exclusive = lock(&self.execution);
        can_run(self, command)?;
        let before = lock(&self.lab).mix();
        match self.guarded(body) {
            Ok(reported) => {
                let mut lab = lock(&self.lab);
                let after = lab.mix();
                let changed = after != before;
                let step = changed.then(|| match &gesture {
                    Some(gesture) => lab.history.remember_gesture(gesture, label, before),
                    None => {
                        lab.history.remember(label, before);
                        label.to_owned()
                    }
                });
                Ok(Outcome {
                    changed,
                    step,
                    created: reported.created,
                })
            }
            Err(error) => {
                let mut lab = lock(&self.lab);
                if lab.mix() != before {
                    let _ = lab.put_back_mix(before, &self.analysis);
                }
                Err(error)
            }
        }
    }

    /// An undo or a redo: moves a document along its history.
    fn run_travel(&self, command: &Command, body: Body) -> Result<Outcome, EngineError> {
        let _exclusive = lock(&self.execution);
        can_run(self, command)?;
        let before = Version::of(&lock(&self.scene));
        match self.guarded(body) {
            Ok(reported) => Ok(Outcome {
                changed: reported.travelled.is_some(),
                step: reported.travelled,
                created: None,
            }),
            Err(error) => {
                let now = Version::of(&lock(&self.scene));
                if now != before {
                    let _ = self.restore(before.clone());
                }
                self.note_unsaved(&before);
                Err(error)
            }
        }
    }

    /// Record whether the scene, as it is in `current`, differs from the
    /// version saved.
    pub(crate) fn note_unsaved(&self, current: &Version) {
        let unsaved = lock(&self.track).saved.as_ref() != Some(current);
        self.unsaved
            .store(unsaved, std::sync::atomic::Ordering::Relaxed);
    }
}
