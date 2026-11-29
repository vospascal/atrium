//! `analyse` and `compare`: the analyser's summaries as text, with the files it
//! writes kept inside the write root.

use std::path::{Path, PathBuf};

use atrium::audio::file_stretch::FileStretch;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

use super::Arguments;
use crate::analyse::{self, Arguments as Analysis};
use crate::mcp::context::{Context, ToolError, ToolOutput};

/// The most files one comparison may hold besides its reference.
const MOST_OTHERS: usize = 16;

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct AnalyseArguments {
    /// The file to analyse: a WAV or MP3 inside the read root or the write
    /// root.
    file: String,
    /// Analyse from this time (s). Default: the start.
    from: Option<f64>,
    /// Analyse up to this time (s). Default: the end.
    to: Option<f64>,
}

impl Arguments for AnalyseArguments {
    fn check(&self) -> Result<(), String> {
        check_stretch(self.from, self.to)
    }
}

/// A stretch of a file: times that are times, in order.
fn check_stretch(from: Option<f64>, to: Option<f64>) -> Result<(), String> {
    for (name, seconds) in [("from", from), ("to", to)] {
        if seconds.is_some_and(|seconds| !seconds.is_finite() || seconds < 0.0) {
            return Err(format!("{name} is a time in seconds, 0 or more"));
        }
    }
    match (from, to) {
        (Some(from), Some(to)) if to <= from => Err(format!("to {to} is not after from {from}")),
        _ => Ok(()),
    }
}

/// `analyse`: one file, its report written to `analysis/` in the write root.
pub(super) fn analyse(
    context: &mut Context,
    arguments: AnalyseArguments,
) -> Result<ToolOutput, ToolError> {
    let file = readable_file(context, &arguments.file)?;
    let report = write_path(context, &format!("analysis/{}.json", stem(&file)))?;
    let mut analysis = Analysis::new(vec![FileStretch {
        path: file,
        range: None,
    }]);
    analysis.from = arguments.from;
    analysis.to = arguments.to;
    analysis.output = Some(report.clone());
    run(&analysis, json!({"report": report}))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct CompareArguments {
    /// The reference: an audio file or a report JSON inside the read root or
    /// the write root.
    reference: String,
    /// The files to compare with it, each audio or a report JSON.
    #[schemars(length(min = 1, max = 16))]
    others: Vec<String>,
    /// Also split every file into tones, transients and noise, write the
    /// parts to listen to, and compare them part by part. Needs audio files.
    parts: Option<bool>,
    /// Also write the reference and each file alternating every 10 s, to
    /// listen to the difference. Needs audio files of one rate and channel
    /// count.
    ab: Option<bool>,
    /// Also write each file filtered to the reference's colour. Needs audio
    /// files.
    match_colour: Option<bool>,
}

impl Arguments for CompareArguments {
    fn check(&self) -> Result<(), String> {
        if self.others.is_empty() || self.others.len() > MOST_OTHERS {
            return Err(format!(
                "others holds 1 to {MOST_OTHERS} files, not {}",
                self.others.len()
            ));
        }
        Ok(())
    }
}

/// `compare`: the others against the reference; the comparison and the files to
/// listen to are written under `analysis/` and `parts/` in the write root.
pub(super) fn compare(
    context: &mut Context,
    arguments: CompareArguments,
) -> Result<ToolOutput, ToolError> {
    let mut files = Vec::new();
    for name in std::iter::once(&arguments.reference).chain(&arguments.others) {
        files.push(FileStretch {
            path: readable_file(context, name)?,
            range: None,
        });
    }
    let (parts, ab, match_colour) = (
        arguments.parts.unwrap_or(false),
        arguments.ab.unwrap_or(false),
        arguments.match_colour.unwrap_or(false),
    );
    if (parts || ab || match_colour)
        && files.iter().any(|file| {
            file.path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("json"))
        })
    {
        return Err(ToolError::failed(
            "parts, ab and match_colour need the audio of every file, not a report JSON",
        ));
    }
    let others: Vec<String> = files[1..].iter().map(|file| stem(&file.path)).collect();
    let mut name = format!("{}-against-{}", stem(&files[0].path), others.join("-"));
    if name.len() > 120 {
        name = format!("{}-against-{}-files", stem(&files[0].path), others.len());
    }
    let comparison = write_path(context, &format!("analysis/{name}.json"))?;
    let listening = write_path(context, "parts")?;

    let mut analysis = Analysis::new(files);
    analysis.compare = true;
    analysis.parts = parts;
    analysis.ab = ab;
    analysis.match_colour = match_colour;
    analysis.output = Some(comparison.clone());
    analysis.listening_directory = listening.clone();
    let written = json!({
        "comparison": comparison,
        "listening_files": (parts || ab || match_colour).then_some(listening),
    });
    run(&analysis, written)
}

/// Check what was asked, run the analyser with its text kept, and answer with
/// that text and `written`: where the files went.
fn run(analysis: &Analysis, written: serde_json::Value) -> Result<ToolOutput, ToolError> {
    analysis.check().map_err(ToolError::failed)?;
    let mut text = Vec::new();
    analyse::execute(analysis, &mut text).map_err(|error| ToolError::failed(error.to_string()))?;
    Ok(ToolOutput::text(String::from_utf8_lossy(&text)).and_text(written.to_string()))
}

/// `name` as a file to read: inside the roots, and so is the render's sidecar
/// the analyser reads beside it, which could be a link out.
fn readable_file(context: &Context, name: &str) -> Result<PathBuf, ToolError> {
    let file = context.readable(name)?;
    let sidecar = file.with_extension("json");
    if sidecar != file && sidecar.exists() {
        context.readable(&sidecar.to_string_lossy())?;
    }
    Ok(file)
}

/// `relative` inside the write root, held to it with links followed: a folder
/// there that is a link out is refused.
fn write_path(context: &Context, relative: &str) -> Result<PathBuf, ToolError> {
    let path = context.roots().write_root().join(relative);
    context.writable(&path.to_string_lossy())
}

fn stem(path: &Path) -> String {
    path.file_stem().map_or_else(
        || "analysis".to_owned(),
        |stem| stem.to_string_lossy().into_owned(),
    )
}
