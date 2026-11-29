//! The generator lab's commands that take parameters to check. The lab
//! itself, the session it keeps and how it plays are in `engine/lab.rs`.

use atrium_core::layers::LAYER_LEVEL_RANGE_DB;

use super::validate::{
    named, number, number_within, refuse, short, MOST_NAME_CHARS, MOST_PATH_CHARS, MOST_TEXT_CHARS,
};
use crate::api::EngineError;
use crate::engine::lab::records::{LabFader, LabPassage};
use crate::engine::Engine;

impl Engine {
    /// Open `file` as the reference recording. A passage marked in another
    /// recording is let go. Decoding takes a moment.
    pub(super) fn lab_open_recording(&self, file: &str) -> Result<(), EngineError> {
        self.open_lab_recording(file)
    }

    /// Mark `passage` and loop it. Its markers must be numbers, and its end
    /// at least a quarter second after its start.
    pub(super) fn lab_mark_passage(&self, passage: &LabPassage) -> Result<(), EngineError> {
        self.mark_lab_passage(passage)
    }

    /// Set one strip of the working generator's mixer, heard at once. Its
    /// level is from −60 to +12 dB.
    pub(super) fn lab_fader(&self, fader: LabFader) -> Result<(), EngineError> {
        self.set_lab_fader(fader)
    }

    /// Set the working generator's setting `name` to `value`, within its
    /// range. A name the lab does not know is refused, and so is a value
    /// that is not a number.
    pub(super) fn lab_setting(&self, name: &str, value: f32) -> Result<(), EngineError> {
        self.set_lab_setting(name, value)
    }

    /// Pin `text` to the moment heard now. An empty note is refused.
    pub(super) fn lab_pin_note(&self, text: &str) -> Result<(), EngineError> {
        self.pin_lab_note(text);
        Ok(())
    }

    /// What this round listens for.
    pub(super) fn lab_question(&self, question: &str) -> Result<(), EngineError> {
        self.set_lab_question(question);
        Ok(())
    }

    /// The round's verdict, in the listener's own words.
    pub(super) fn lab_verdict(&self, verdict: &str) -> Result<(), EngineError> {
        self.set_lab_verdict(verdict);
        Ok(())
    }
}

impl Engine {
    /// Whether `lab.mark_passage` can run: the markers are numbers, a
    /// recording is open, the passage is at least a quarter second, and the
    /// lab's voice can be put in place.
    pub(super) fn check_lab_mark_passage(&self, passage: &LabPassage) -> Result<(), EngineError> {
        number("reference_from", passage.reference_from)?;
        number("reference_to", passage.reference_to)?;
        number("generator_cue", passage.generator_cue)?;
        short("name", &passage.name, MOST_NAME_CHARS)?;
        self.require_passage(passage)?;
        self.require_audition_voice()
    }

    /// Whether `lab.setting` can run: the value is a number and the lab
    /// changes a setting of that name.
    pub(super) fn check_lab_setting(&self, name: &str, value: f32) -> Result<(), EngineError> {
        number("value", value)?;
        self.require_lab_setting(name)
    }
}

/// Whether `lab.open_recording` can run: the file has a name. Whether it
/// decodes is only known when it is opened.
pub(super) fn check_lab_open_recording(file: &str) -> Result<(), EngineError> {
    named("file", file, MOST_PATH_CHARS).map(drop)
}

/// Whether `lab.fader` can run: the level is one a strip can be set to.
pub(super) fn check_lab_fader(fader: &LabFader) -> Result<(), EngineError> {
    number_within(
        "level_db",
        fader.level_db,
        LAYER_LEVEL_RANGE_DB.0,
        LAYER_LEVEL_RANGE_DB.1,
    )
    .map(drop)
}

/// Whether `lab.pin_note` can run: the note has text, and not endlessly much.
pub(super) fn check_lab_note(text: &str) -> Result<(), EngineError> {
    if text.trim().is_empty() {
        return refuse("a note needs text");
    }
    short("text", text, MOST_TEXT_CHARS).map(drop)
}

/// Whether `lab.question` or `lab.verdict` can run: the text is not endless.
pub(super) fn check_lab_text(field: &str, text: &str) -> Result<(), EngineError> {
    short(field, text, MOST_TEXT_CHARS).map(drop)
}
