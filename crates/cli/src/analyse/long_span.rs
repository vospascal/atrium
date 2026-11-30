//! `analyse --long-span`: only how a file changes over long spans, for files
//! an hour long, where the whole report would need tens of gigabytes. One
//! JSON per file (`<stem>-long-span.json`: the section as the report holds
//! it, with the file it is of) and, with `--compare`, the files side by side.

use std::io::Write;
use std::path::Path;
use std::time::Instant;

use atrium_analysis::{
    compare_long_span, long_span, long_span_comparison_summary, long_span_picture,
    long_span_summary, LongSpan, LongSpanDifferences, REPORT_VERSION,
};
use serde_json::{json, Value};

use super::{default_path, file_name, is_report, stem, write, Arguments, Audio};

/// A file's long span, and what it is.
struct Loaded {
    name: String,
    heading: String,
    long_span: LongSpan,
    /// Where it came from, for the JSON written.
    input: Value,
}

/// Each file's long span, its summary written to `out`.
pub(super) fn run(
    arguments: &Arguments,
    out: &mut dyn Write,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut summaries = String::new();
    for input in &arguments.files {
        let started = Instant::now();
        let loaded = load(input, arguments)?;
        let measured_in = started.elapsed().as_secs_f64();
        let default =
            |extension: &str| default_path(&format!("{}-long-span", stem(&input.path)), extension);
        let output = arguments.output.clone().unwrap_or_else(|| default("json"));
        let document = json!({
            "kind": "long_span",
            "report_version": REPORT_VERSION,
            "heading": loaded.heading,
            "long_span": loaded.long_span,
            "input": loaded.input,
        });
        write(
            &output,
            (serde_json::to_string_pretty(&document)? + "\n").as_bytes(),
        )?;
        let picture_path = arguments
            .picture
            .as_ref()
            .map(|path| path.clone().unwrap_or_else(|| default("png")));
        if let Some(path) = &picture_path {
            write(path, &long_span_picture(&loaded.heading, &loaded.long_span))?;
        }
        let text = long_span_summary(&loaded.heading, &loaded.long_span);
        write!(out, "{text}")?;
        writeln!(
            out,
            "{:<12}{} (measured in {measured_in:.2} s)",
            "wrote",
            output.display()
        )?;
        if let Some(path) = &picture_path {
            writeln!(out, "{:<12}{}", "", path.display())?;
        }
        writeln!(out)?;
        summaries += &text;
        summaries += "\n";
    }
    if let Some(path) = &arguments.summary {
        write(path, summaries.as_bytes())?;
        writeln!(out, "Summaries written to {}", path.display())?;
    }
    Ok(())
}

/// The others' long spans against the first's, written to `out`.
pub(super) fn run_comparison(
    arguments: &Arguments,
    out: &mut dyn Write,
) -> Result<(), Box<dyn std::error::Error>> {
    let started = Instant::now();
    let loaded: Vec<Loaded> = arguments
        .files
        .iter()
        .map(|input| load(input, arguments))
        .collect::<Result<_, _>>()?;
    let measured_in = started.elapsed().as_secs_f64();
    let (reference, others) = loaded.split_first().expect("two or more files");
    let differences: Vec<(String, LongSpanDifferences)> = others
        .iter()
        .map(|other| {
            (
                other.name.clone(),
                compare_long_span(&reference.long_span, &other.long_span),
            )
        })
        .collect();

    // A long-span JSON's stem already says so.
    let long_stem = |input: &atrium::audio::file_stretch::FileStretch| {
        let stem = stem(&input.path);
        stem.strip_suffix("-long-span").unwrap_or(&stem).to_owned()
    };
    let names: Vec<String> = arguments.files[1..].iter().map(long_stem).collect();
    let output = arguments.output.clone().unwrap_or_else(|| {
        default_path(
            &format!(
                "{}-against-{}-long-span",
                long_stem(&arguments.files[0]),
                names.join("-")
            ),
            "json",
        )
    });
    let document = json!({
        "kind": "long_span_comparison",
        "report_version": REPORT_VERSION,
        "reference": reference.name,
        "others": differences
            .iter()
            .map(|(name, differences)| json!({"name": name, "differences": differences}))
            .collect::<Vec<_>>(),
        "inputs": loaded.iter().map(|file| file.input.clone()).collect::<Vec<_>>(),
    });
    write(
        &output,
        (serde_json::to_string_pretty(&document)? + "\n").as_bytes(),
    )?;

    let mut text = String::new();
    for (index, file) in loaded.iter().enumerate() {
        let label = if index == 0 {
            "ref".to_owned()
        } else {
            index.to_string()
        };
        // An audio file's heading starts with its name; a JSON's does not.
        let described = if file.heading.starts_with(&file.name) {
            file.heading.clone()
        } else {
            format!("{} | {}", file.name, file.heading)
        };
        text += &format!("{label:<12}{described}\n");
    }
    text += &long_span_comparison_summary(&reference.name, &differences);
    write!(out, "{text}")?;
    writeln!(
        out,
        "{:<12}{} (measured in {measured_in:.2} s)",
        "wrote",
        output.display()
    )?;
    if let Some(path) = &arguments.summary {
        write(path, text.as_bytes())?;
        writeln!(out, "{:<12}{}", "summary", path.display())?;
    }
    Ok(())
}

/// A file's long span: measured from its audio (which is dropped again
/// before the next file is read), or read from a JSON this wrote.
fn load(
    input: &atrium::audio::file_stretch::FileStretch,
    arguments: &Arguments,
) -> Result<Loaded, Box<dyn std::error::Error>> {
    if is_report(&input.path) {
        if input.range.is_some() {
            return Err(format!(
                "{}: a long-span JSON is already cut; give the range when analysing the file",
                input.path.display()
            )
            .into());
        }
        return read(&input.path);
    }
    let audio = Audio::load(input, arguments)?;
    let signal = audio.cut();
    let long_span = long_span(&signal, &audio.settings()).ok_or_else(|| {
        format!(
            "{}: {:.0} s is under the four minutes a long span needs",
            input.path.display(),
            signal.interleaved.len() as f64
                / signal.channels as f64
                / f64::from(signal.sample_rate)
        )
    })?;
    Ok(Loaded {
        name: audio.name(),
        heading: audio.heading(),
        long_span,
        input: audio.input(),
    })
}

/// A long-span JSON `--long-span` wrote.
fn read(path: &Path) -> Result<Loaded, Box<dyn std::error::Error>> {
    let text = std::fs::read_to_string(path)?;
    let document: Value =
        serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?;
    if document["kind"].as_str() != Some("long_span") {
        return Err(format!(
            "{}: not a long-span JSON (analyse <file> --long-span writes one)",
            path.display()
        )
        .into());
    }
    let version = document["report_version"].as_u64();
    if version != Some(u64::from(REPORT_VERSION)) {
        return Err(format!(
            "{}: report_version {version:?}, this analyser reads {REPORT_VERSION}",
            path.display()
        )
        .into());
    }
    let long_span: LongSpan = serde_json::from_value(document["long_span"].clone())
        .map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(Loaded {
        name: file_name(path),
        heading: format!(
            "long-span JSON of {}",
            document["heading"].as_str().unwrap_or("?")
        ),
        long_span,
        input: json!({ "long_span": path.display().to_string(), "of": document["input"] }),
    })
}
