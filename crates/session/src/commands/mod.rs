//! Every action on a session: what [`crate::Command`] means.
//!
//! `execute` runs a command around its body (checks, history, a panic put
//! back); `dispatch` is the one `match` that gives each command its name, its
//! kind and its body; each other file holds the bodies of one area. The
//! parameter checks they share are in `validate`. The bodies write the scene
//! file and call the `play_` helpers of `crate::engine`, which change what is
//! heard; nothing outside this module and `engine` can reach either.

mod audition;
mod dispatch;
mod edit;
mod execute;
mod lab;
mod layers;
mod listener;
mod output;
mod rhythm;
mod scene;
mod shape;
mod sounds;
#[cfg(test)]
mod tests;
mod transport;
mod validate;

pub use dispatch::CommandKind;
pub(crate) use output::DEVICE_FULL_SCALE_RANGE;

use crate::command::Command;

/// What an undo list calls `command` and what kind of command it is, from
/// the one `match` that decides both, without running it.
pub(crate) fn label_and_kind(command: Command) -> (&'static str, CommandKind) {
    let resolved = dispatch::dispatch(command);
    (resolved.label, resolved.kind)
}
