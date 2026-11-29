//! What the app answers over the control channel: screenshots, inspection and
//! synthetic input.

/// Why the app could not do what a `ui.*` request asked.
///
/// Not `EngineError`, which is a flat error: a flat error is lowered to
/// Kotlin as its message and cannot be lifted back, so Rust panics when
/// Kotlin throws one from a callback (found 2026-11-29: the request failed
/// with "inside the session" instead of the app's reason).
#[derive(Debug, uniffi::Error)]
pub enum UiError {
    /// The app refused, or could not, and says why: an unknown target, a
    /// window that is not showing, a file it could not write.
    Failed { reason: String },
}

impl std::fmt::Display for UiError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self::Failed { reason } = self;
        write!(formatter, "{reason}")
    }
}

impl std::error::Error for UiError {}

/// An exception the app did not declare (anything but `UiException.Failed`)
/// reaches Rust as one of these, and is reported with its message.
impl From<uniffi::UnexpectedUniFFICallbackError> for UiError {
    fn from(error: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Failed {
            reason: error.reason,
        }
    }
}

/// The app's side of the control channel. A request whose method starts with
/// `ui.` is handed to the handler the app set with `Engine::set_ui_control`,
/// so an agent can see and drive the app as a person does.
///
/// Implemented in Kotlin (a UniFFI trait with foreign implementations).
/// `handle` is called on a thread of the control server, not the UI's: the
/// app must move the work to its UI thread and wait for it.
#[uniffi::export(with_foreign)]
pub trait UiControl: Send + Sync {
    /// Do what the request `method` (`ui.screenshot`, `ui.inspect`, …) asks.
    /// `params_json` is the request's `params` as a JSON object text, with
    /// `read_root` and `write_root` added: the folders a file the request
    /// names must lie in, which the server has already checked for a `path`.
    /// Returns the reply's `result` as JSON text. A `UiError` is sent back as
    /// the request's error, with its reason.
    fn handle(&self, method: String, params_json: String) -> Result<String, UiError>;
}
