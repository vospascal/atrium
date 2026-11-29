//! `render` and `capture`: what the session plays, written to a file inside
//! the write root and measured.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

use super::Arguments;
use crate::mcp::context::{Context, ToolError, ToolOutput};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct RecordArguments {
    /// How long to record: more than 0, at most 600.
    #[schemars(range(min = 0.0, max = 600.0))]
    seconds: f64,
    /// Where to write the WAV: a path ending in `.wav` inside the write root.
    /// A JSON sidecar is written beside it. Default: a new file under
    /// `renders/` (render) or `captures/` (capture) in the write root.
    path: Option<String>,
}

impl Arguments for RecordArguments {
    fn check(&self) -> Result<(), String> {
        if self.seconds.is_finite() && self.seconds > 0.0 && self.seconds <= 600.0 {
            Ok(())
        } else {
            Err(format!(
                "seconds is more than 0 and at most 600, not {}",
                self.seconds
            ))
        }
    }
}

/// `render`: a headless session advanced and written.
pub(super) fn render(
    context: &mut Context,
    arguments: RecordArguments,
) -> Result<ToolOutput, ToolError> {
    if context.is_bridged() {
        return Err(ToolError::failed(
            "`render` advances a headless session; a bridged session plays in real time. Use \
             `capture` to record what it plays",
        ));
    }
    record(context, arguments, "renders", "render")
}

/// `capture`: what the session plays, bridged or headless.
pub(super) fn capture(
    context: &mut Context,
    arguments: RecordArguments,
) -> Result<ToolOutput, ToolError> {
    record(context, arguments, "captures", "capture")
}

/// The session's `capture`, always to a file this server has named inside its
/// own write root: a file the session chose itself would be inside the
/// session's write root, which a bridged app or player may have set elsewhere.
fn record(
    context: &mut Context,
    arguments: RecordArguments,
    folder: &str,
    stem: &str,
) -> Result<ToolOutput, ToolError> {
    let path = match &arguments.path {
        Some(path) => context.writable(path)?,
        None => context.named_file(folder, stem, "wav"),
    };
    let mut answer = context.call(
        "capture",
        json!({"seconds": arguments.seconds, "path": path.to_string_lossy()}),
    )?;
    let summary = match &mut answer {
        Value::Object(fields) => fields.remove("summary"),
        _ => None,
    };
    let mut output = ToolOutput::json(&answer);
    if let Some(Value::String(summary)) = summary {
        output = output.and_text(summary);
    }
    Ok(output)
}
