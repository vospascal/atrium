//! The tools that see and press the app: its pictures, its controls, its
//! input. Each is a `ui.*` request to the app over the control channel, so
//! they need a bridged server.

use std::path::Path;

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Map, Value};

use super::Arguments;
use crate::mcp::context::{Context, ToolError, ToolOutput};

/// The smallest and largest side of a picture, in dp.
const SIDE_RANGE: (u32, u32) = (16, 4096);

/// The largest PNG that goes back to the agent as an image (bytes). A client
/// reads a message of this size, and asking for fewer pixels gets under it.
const MOST_PICTURE_BYTES: u64 = 8 * 1024 * 1024;

/// Fail unless this server is bridged to an app.
fn require_app(context: &Context, tool: &str) -> Result<(), ToolError> {
    if context.is_bridged() {
        Ok(())
    } else {
        Err(ToolError::failed(format!(
            "`{tool}` needs a running app: start this server with --connect <port> of the app \
             (`ATRIUM_CONTROL_PORT=0 ./gradlew run`) or of `atrium-cli play --control 0`"
        )))
    }
}

/// `method` with the fields of `arguments` that are set, as the app takes them.
fn forward(
    context: &mut Context,
    tool: &str,
    method: &str,
    arguments: &impl serde::Serialize,
) -> Result<Value, ToolError> {
    require_app(context, tool)?;
    let params =
        serde_json::to_value(arguments).map_err(|error| ToolError::failed(error.to_string()))?;
    context.call(method, params)
}

#[derive(Deserialize, serde::Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum Theme {
    Light,
    Dark,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct ScreenshotArguments {
    /// Width in dp, 16 to 4096 (larger or smaller is brought to the limit).
    /// Default: the window's.
    width: Option<u32>,
    /// Height in dp, 16 to 4096. Default: the window's.
    height: Option<u32>,
    /// `light` or `dark`. Default: the app's.
    theme: Option<Theme>,
}

impl Arguments for ScreenshotArguments {}

/// `screenshot`: the app writes the PNG to a file this server names inside its
/// own write root, and the server reads it back as an image block.
pub(super) fn screenshot(
    context: &mut Context,
    arguments: ScreenshotArguments,
) -> Result<ToolOutput, ToolError> {
    require_app(context, "screenshot")?;
    let path = context.named_file("screenshots", "screenshot", "png");
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)
            .map_err(|error| ToolError::failed(format!("{}: {error}", folder.display())))?;
    }
    let mut params = Map::new();
    params.insert("path".into(), json!(path.to_string_lossy()));
    for (name, side) in [("width", arguments.width), ("height", arguments.height)] {
        if let Some(side) = side {
            params.insert(name.into(), json!(side.clamp(SIDE_RANGE.0, SIDE_RANGE.1)));
        }
    }
    if let Some(theme) = &arguments.theme {
        params.insert("theme".into(), json!(theme));
    }
    let shown = context.call("ui.screenshot", Value::Object(params))?;
    let png = read_picture(&path)?;
    Ok(ToolOutput::image(&png).and_text(shown.to_string()))
}

/// The PNG the app wrote to `path`, if it is one of a size to send.
fn read_picture(path: &Path) -> Result<Vec<u8>, ToolError> {
    let unreadable = |error: std::io::Error| {
        ToolError::failed(format!(
            "the app answered but {} cannot be read: {error}. The app and this server must run \
             on one computer",
            path.display()
        ))
    };
    let size = std::fs::metadata(path).map_err(unreadable)?.len();
    if size > MOST_PICTURE_BYTES {
        return Err(ToolError::failed(format!(
            "the picture {} is {size} bytes, more than the {MOST_PICTURE_BYTES} an image carries: \
             ask for a smaller width and height",
            path.display()
        )));
    }
    let png = std::fs::read(path).map_err(unreadable)?;
    if !png.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err(ToolError::failed(format!(
            "{} is not a PNG",
            path.display()
        )));
    }
    Ok(png)
}

#[derive(Deserialize, serde::Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct UiInspectArguments {
    /// Limit the answer to one part of the window by its id: `panel.topbar`,
    /// `panel.layers`, `panel.library`, `panel.history`, `panel.inspector`,
    /// `panel.bottom`, `map`, `panel.home`, `panel.scenes`, `panel.settings`.
    #[serde(skip_serializing_if = "Option::is_none")]
    panel: Option<String>,
}

impl Arguments for UiInspectArguments {}

pub(super) fn inspect(
    context: &mut Context,
    arguments: UiInspectArguments,
) -> Result<ToolOutput, ToolError> {
    answer(forward(context, "ui_inspect", "ui.inspect", &arguments)?)
}

#[derive(Deserialize, serde::Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct UiClickArguments {
    /// A control's id or exact name, as `ui_inspect` lists it.
    #[serde(skip_serializing_if = "Option::is_none")]
    target: Option<String>,
    /// Tells two controls of one name apart (a sound's pin and its layers row):
    /// `button`, `switch`, `slider`, `row`, `map`, `pin`, …
    #[serde(skip_serializing_if = "Option::is_none")]
    role: Option<String>,
    /// Horizontal point in dp from the window's left, with `y`, instead of a
    /// target.
    #[serde(skip_serializing_if = "Option::is_none")]
    x: Option<f64>,
    /// Vertical point in dp from the window's top.
    #[serde(skip_serializing_if = "Option::is_none")]
    y: Option<f64>,
    /// `left` (default) or `right`.
    #[serde(skip_serializing_if = "Option::is_none")]
    button: Option<String>,
}

impl Arguments for UiClickArguments {
    fn check(&self) -> Result<(), String> {
        point_or_target(self.target.as_ref(), self.x, self.y)
    }
}

/// A `target`, or both coordinates of a point, and not both.
fn point_or_target(target: Option<&String>, x: Option<f64>, y: Option<f64>) -> Result<(), String> {
    match (target, x, y) {
        (Some(_), None, None) | (None, Some(_), Some(_)) => Ok(()),
        _ => Err("give a `target`, or both `x` and `y`, and not both".into()),
    }
}

pub(super) fn click(
    context: &mut Context,
    arguments: UiClickArguments,
) -> Result<ToolOutput, ToolError> {
    answer(forward(context, "ui_click", "ui.click", &arguments)?)
}

/// One end of a drag: a control, or a point.
#[derive(Deserialize, serde::Serialize, JsonSchema)]
#[serde(untagged)]
enum Place {
    /// A control's id or exact name.
    Control(String),
    /// A point in dp from the window's top left.
    Point { x: f64, y: f64 },
}

#[derive(Deserialize, serde::Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct UiDragArguments {
    /// Where the press is: a control's id or exact name, or `{"x", "y"}`.
    from: Place,
    /// Where it is released.
    to: Place,
    /// Tells two controls of one name apart for `from`.
    #[serde(skip_serializing_if = "Option::is_none")]
    role: Option<String>,
}

impl Arguments for UiDragArguments {}

pub(super) fn drag(
    context: &mut Context,
    arguments: UiDragArguments,
) -> Result<ToolOutput, ToolError> {
    answer(forward(context, "ui_drag", "ui.drag", &arguments)?)
}

#[derive(Deserialize, serde::Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum Modifier {
    Meta,
    Shift,
    Alt,
    Ctrl,
}

#[derive(Deserialize, serde::Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct UiKeyArguments {
    /// A key's name: `Escape`, `Enter`, `Space`, `Tab`, `Backspace`, `Delete`,
    /// `ArrowLeft`, `F1`, `a`, `1`.
    key: String,
    /// Held while the key is pressed.
    #[serde(skip_serializing_if = "Option::is_none")]
    modifiers: Option<Vec<Modifier>>,
}

impl Arguments for UiKeyArguments {}

pub(super) fn key(
    context: &mut Context,
    arguments: UiKeyArguments,
) -> Result<ToolOutput, ToolError> {
    answer(forward(context, "ui_key", "ui.key", &arguments)?)
}

#[derive(Deserialize, serde::Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct UiTypeArguments {
    /// The text, typed into whatever has the keyboard.
    text: String,
}

impl Arguments for UiTypeArguments {}

pub(super) fn type_text(
    context: &mut Context,
    arguments: UiTypeArguments,
) -> Result<ToolOutput, ToolError> {
    answer(forward(context, "ui_type", "ui.type", &arguments)?)
}

#[derive(Deserialize, serde::Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct UiScrollArguments {
    /// A control's id or exact name, or leave it out for the point `x`, `y`.
    #[serde(skip_serializing_if = "Option::is_none")]
    target: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    x: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    y: Option<f64>,
    /// Wheel notches sideways, positive to the right.
    dx: f64,
    /// Wheel notches down, positive scrolls down.
    dy: f64,
}

impl Arguments for UiScrollArguments {
    fn check(&self) -> Result<(), String> {
        point_or_target(self.target.as_ref(), self.x, self.y)
    }
}

pub(super) fn scroll(
    context: &mut Context,
    arguments: UiScrollArguments,
) -> Result<ToolOutput, ToolError> {
    answer(forward(context, "ui_scroll", "ui.scroll", &arguments)?)
}

fn answer(value: Value) -> Result<ToolOutput, ToolError> {
    Ok(ToolOutput::json(&value))
}
