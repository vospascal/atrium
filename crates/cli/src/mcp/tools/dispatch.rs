//! Which function each tool runs, and what each says of itself: the
//! exhaustive `match`es, so a tool added to `Tool` without a name, a
//! description, a schema and a body does not compile.

use serde_json::Value;

use super::analysis::{self, AnalyseArguments, CompareArguments};
use super::app::{
    self, ScreenshotArguments, UiClickArguments, UiDragArguments, UiInspectArguments,
    UiKeyArguments, UiScrollArguments, UiTypeArguments,
};
use super::engine::{
    self, BatchArguments, ExecuteArguments, ListCommandsArguments, OpenSceneArguments,
    QueryArguments,
};
use super::recording::{self, RecordArguments};
use super::{read, schema_of, NoArguments, Tool};
use crate::mcp::context::{Context, ToolError, ToolOutput};

impl Tool {
    pub(in crate::mcp) fn name(self) -> &'static str {
        match self {
            Tool::ListCommands => "list_commands",
            Tool::OpenScene => "open_scene",
            Tool::Execute => "execute",
            Tool::Batch => "batch",
            Tool::Query => "query",
            Tool::InspectScene => "inspect_scene",
            Tool::Undo => "undo",
            Tool::Redo => "redo",
            Tool::Render => "render",
            Tool::Capture => "capture",
            Tool::Analyse => "analyse",
            Tool::Compare => "compare",
            Tool::Screenshot => "screenshot",
            Tool::UiInspect => "ui_inspect",
            Tool::UiClick => "ui_click",
            Tool::UiDrag => "ui_drag",
            Tool::UiKey => "ui_key",
            Tool::UiType => "ui_type",
            Tool::UiScroll => "ui_scroll",
        }
    }

    pub(in crate::mcp) fn title(self) -> &'static str {
        match self {
            Tool::ListCommands => "List commands and queries",
            Tool::OpenScene => "Open a scene",
            Tool::Execute => "Run a command",
            Tool::Batch => "Run steps in order",
            Tool::Query => "Ask a query",
            Tool::InspectScene => "Inspect the scene",
            Tool::Undo => "Undo",
            Tool::Redo => "Redo",
            Tool::Render => "Render the session to a file",
            Tool::Capture => "Capture what the session plays",
            Tool::Analyse => "Analyse a file",
            Tool::Compare => "Compare files",
            Tool::Screenshot => "Screenshot the app",
            Tool::UiInspect => "Inspect the app's controls",
            Tool::UiClick => "Click in the app",
            Tool::UiDrag => "Drag in the app",
            Tool::UiKey => "Press a key in the app",
            Tool::UiType => "Type into the app",
            Tool::UiScroll => "Scroll in the app",
        }
    }

    pub(in crate::mcp) fn description(self) -> &'static str {
        match self {
            Tool::ListCommands => {
                "List every command and query the session takes: id, kind, documentation, the \
                 JSON Schema of its parameters and an example. `filter` keeps those whose id or \
                 summary contains the text, in any case."
            }
            Tool::OpenScene => {
                "Headless only. Open a scene file as a stepped session with no sound device, \
                 built as `atrium-cli run` builds it, in place of any session open, and return \
                 its description. `headphones` hears it binaurally on two channels, whatever \
                 speakers it names; `seed` fixes the session seed (default: the scene's own, else \
                 1). The path must lie inside the read root."
            }
            Tool::Execute => {
                "Run one command (`list_commands` lists them with their parameters) and return \
                 its outcome: whether the scene changed, the undo step it made and the sound it \
                 created. A command that is refused changes nothing and says what to fix. \
                 `gesture` names a drag: commands with the same gesture are one undo step."
            }
            Tool::Batch => {
                "Run steps in order: `{\"command\": id, \"params\": {...}}`, `{\"query\": id, \
                 \"params\": {...}}`, and in a headless session `{\"advance\": seconds}`, which \
                 moves time on (an edit is heard from the next block). At most 10000 steps, all \
                 read before the first is taken. It stops at the first that fails and says which \
                 (`step`, from 1) and what the steps before it answered (`results`); their \
                 effects stay."
            }
            Tool::Query => {
                "Ask one read-only query (`list_commands` lists them) and return its answer as \
                 JSON."
            }
            Tool::InspectScene => {
                "The scene as it is now: its description (`scene.describe`), its undo history \
                 (`edit.history`) and whether it has changes not saved (`scene.unsaved`)."
            }
            Tool::Undo => "Take the scene back one step of its history.",
            Tool::Redo => "Take again the last step of the scene that was undone.",
            Tool::Render => {
                "Headless only. Advance the session `seconds` and write what it played as a WAV \
                 with a JSON sidecar, inside the write root (`path` ends in .wav; default \
                 `renders/render-<time>-<n>.wav`). Answers with the path, each channel's peak and \
                 RMS, and the analyser's summary. Levels are calibrated dB SPL, as the engine \
                 models them. At most 600 s."
            }
            Tool::Capture => {
                "Record the next `seconds` of what the session plays, exactly what its output \
                 played, and write it as a WAV with a JSON sidecar inside the write root (`path` \
                 ends in .wav; default `captures/capture-<time>-<n>.wav`). Bridged to an app or \
                 player it takes that long in real time; headless it advances the session. \
                 Answers with the path, each channel's peak and RMS, and the analyser's summary. \
                 Levels are calibrated dB SPL, corrected for the master volume. At most 600 s."
            }
            Tool::Analyse => {
                "Analyse a WAV or MP3 and return the one-screen summary: level, colour, texture, \
                 events, movement, space and, for a calibrated file, loudness (sone), sharpness \
                 (acum) and roughness (asper). The file must lie inside the read root or the \
                 write root; the report JSON is written under `analysis/` in the write root. A \
                 render or capture's sidecar beside it gives the calibration, so levels are dB \
                 SPL."
            }
            Tool::Compare => {
                "Compare files with a reference and say where they differ: level shape, colour, \
                 what is heard (loudness, sharpness, roughness), texture, events, space, \
                 movement. `reference` and `others` are audio files or report JSONs inside the \
                 read or write root. `parts` also compares tones, transients and noise apart; \
                 `ab` writes the reference and each file alternating every 10 s; `match_colour` \
                 writes each file filtered to the reference's colour. Files go under `analysis/` \
                 and `parts/` in the write root."
            }
            Tool::Screenshot => {
                "Bridged only (the app: `--connect`). A picture of the app's window as an image, \
                 and what it shows. With no size it is the window itself; with a size or a theme \
                 the screen is drawn offscreen (without the player's tab, the selection or an \
                 open dialog). Sides are clamped to 16 to 4096 (dp). The PNG is kept in \
                 `screenshots/` in the write root."
            }
            Tool::UiInspect => {
                "Bridged only. The app's controls as data: each with an id, a role, a name, its \
                 state, its rectangle in dp and what can be done to it. `panel` limits it to one \
                 part of the window (`panel.layers`, `panel.inspector`, `map`, …)."
            }
            Tool::UiClick => {
                "Bridged only. Press a control by its `target` (an id, or an exact name from \
                 `ui_inspect`; `role` tells two of one name apart), or the point `x`, `y` in dp \
                 from the window's top left."
            }
            Tool::UiDrag => {
                "Bridged only. Press at `from`, move, and release at `to`: each a control (an id \
                 or an exact name) or a point `{\"x\", \"y\"}` in dp. `role` tells two controls \
                 of one name apart for `from`."
            }
            Tool::UiKey => {
                "Bridged only. Send a key as the focused control receives it: a name (`Escape`, \
                 `Enter`, `Space`, `ArrowLeft`, `z`, `1`) with `modifiers` from `meta`, `shift`, \
                 `alt`, `ctrl`. Answers whether the app handled it."
            }
            Tool::UiType => "Bridged only. Type text into the control that has the keyboard.",
            Tool::UiScroll => {
                "Bridged only. Scroll the control at `target`, or at the point `x`, `y`, by `dx` \
                 and `dy` wheel notches (positive `dy` scrolls down)."
            }
        }
    }
}

/// The JSON Schema of `tool`'s arguments.
pub(in crate::mcp) fn schema(tool: Tool) -> Value {
    match tool {
        Tool::ListCommands => schema_of::<ListCommandsArguments>(),
        Tool::OpenScene => schema_of::<OpenSceneArguments>(),
        Tool::Execute => schema_of::<ExecuteArguments>(),
        Tool::Batch => schema_of::<BatchArguments>(),
        Tool::Query => schema_of::<QueryArguments>(),
        Tool::InspectScene | Tool::Undo | Tool::Redo => schema_of::<NoArguments>(),
        Tool::Render | Tool::Capture => schema_of::<RecordArguments>(),
        Tool::Analyse => schema_of::<AnalyseArguments>(),
        Tool::Compare => schema_of::<CompareArguments>(),
        Tool::Screenshot => schema_of::<ScreenshotArguments>(),
        Tool::UiInspect => schema_of::<UiInspectArguments>(),
        Tool::UiClick => schema_of::<UiClickArguments>(),
        Tool::UiDrag => schema_of::<UiDragArguments>(),
        Tool::UiKey => schema_of::<UiKeyArguments>(),
        Tool::UiType => schema_of::<UiTypeArguments>(),
        Tool::UiScroll => schema_of::<UiScrollArguments>(),
    }
}

/// Run `tool`: read its arguments, then its body.
pub(super) fn call(
    tool: Tool,
    context: &mut Context,
    arguments: Value,
) -> Result<ToolOutput, ToolError> {
    match tool {
        Tool::ListCommands => engine::list_commands(context, read(arguments)?),
        Tool::OpenScene => engine::open_scene(context, read(arguments)?),
        Tool::Execute => engine::execute(context, read(arguments)?),
        Tool::Batch => engine::batch(context, read(arguments)?),
        Tool::Query => engine::query(context, read(arguments)?),
        Tool::InspectScene => {
            read::<NoArguments>(arguments)?;
            engine::inspect_scene(context)
        }
        Tool::Undo => {
            read::<NoArguments>(arguments)?;
            engine::travel(context, engine::Travel::Undo)
        }
        Tool::Redo => {
            read::<NoArguments>(arguments)?;
            engine::travel(context, engine::Travel::Redo)
        }
        Tool::Render => recording::render(context, read(arguments)?),
        Tool::Capture => recording::capture(context, read(arguments)?),
        Tool::Analyse => analysis::analyse(context, read(arguments)?),
        Tool::Compare => analysis::compare(context, read(arguments)?),
        Tool::Screenshot => app::screenshot(context, read(arguments)?),
        Tool::UiInspect => app::inspect(context, read(arguments)?),
        Tool::UiClick => app::click(context, read(arguments)?),
        Tool::UiDrag => app::drag(context, read(arguments)?),
        Tool::UiKey => app::key(context, read(arguments)?),
        Tool::UiType => app::type_text(context, read(arguments)?),
        Tool::UiScroll => app::scroll(context, read(arguments)?),
    }
}
