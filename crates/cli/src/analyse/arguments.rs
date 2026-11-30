//! `atrium-cli analyse`'s command line: what it asks for and how it is read.

use std::path::PathBuf;

use atrium::audio::file_stretch::FileStretch;

use super::is_report;

pub(super) const USAGE: &str = "\
usage: atrium-cli analyse <file.wav|mp3>... [options]
       atrium-cli analyse --compare <reference> <other>... [options]

  <file>@<from>-<to>   only this stretch of the file, in seconds (file.mp3@30-60)
  --compare            compare: the first file is the reference; each file is
                       audio (analysed) or a report JSON (target/analysis/*.json)
  --long-span          only how the file changes over long spans (30 s windows:
                       notes, tuning, layers, likeness by distance, change points),
                       for files an hour long, where the whole report needs tens of
                       gigabytes; needs 4 minutes. Writes
                       target/analysis/<stem>-long-span.json and prints its summary;
                       --picture draws the self-similarity matrix. With --compare,
                       the files are audio or such a JSON
  --from <s>           analyse from this time (default 0), where no @ says
  --to <s>             analyse up to this time (default: the end), where no @ says
  --output <path>      the JSON: the report (one file only; default
                       target/analysis/<stem>.json) or the comparison (default
                       target/analysis/<reference>-against-<others>.json); with
                       --long-span, target/analysis/<stem>-long-span.json and
                       <reference>-against-<others>-long-span.json
  --picture[=<path>]   also draw the picture (default beside the JSON, .png;
                       a path only with one file, or with --compare)
  --summary <path>     also write the printed summaries to this file

With --compare, files to listen to (audio files only, not report JSONs):
  --parts[=<dir>]      split every file into tones, transients, noise and each of
                       tones and noise low/middle/high, as <dir>/<stem>/<part>.wav
                       (default dir target/parts), and compare tones, transients
                       and noise part by part (printed, and <comparison>-parts.json)
  --ab                 the reference and each file alternating every 10 s from the
                       same moment: <dir>/<reference>-against-<file>/whole-ab.wav,
                       and with --parts <part>-ab.wav for every part
  --match-colour       each file filtered to the reference's colour:
                       <dir>/<file>-coloured-like-<reference>.wav, its gains
                       printed; with --ab also coloured-ab.wav

A render's sidecar (<file>.json beside it) gives the channel names and the
calibration, so levels are in dB SPL; without one they are in dBFS.
";

/// What the command line asked for.
#[derive(Debug, PartialEq)]
pub(crate) struct Arguments {
    pub(crate) files: Vec<FileStretch>,
    pub(crate) compare: bool,
    /// Only the long-span section, written as its own JSON.
    pub(crate) long_span: bool,
    pub(crate) from: Option<f64>,
    pub(crate) to: Option<f64>,
    pub(crate) output: Option<PathBuf>,
    /// Some(None): the default path.
    pub(crate) picture: Option<Option<PathBuf>>,
    pub(crate) summary: Option<PathBuf>,
    /// Split every file into its parts and compare them part by part.
    pub(crate) parts: bool,
    /// The reference and each file alternating, for listening.
    pub(crate) ab: bool,
    /// Each file filtered to the reference's colour.
    pub(crate) match_colour: bool,
    /// Where the parts, A/B and coloured files go.
    pub(crate) listening_directory: PathBuf,
}

impl Arguments {
    /// The defaults, for `files`: nothing but the summary and the report.
    pub(crate) fn new(files: Vec<FileStretch>) -> Self {
        Self {
            files,
            compare: false,
            long_span: false,
            from: None,
            to: None,
            output: None,
            picture: None,
            summary: None,
            parts: false,
            ab: false,
            match_colour: false,
            listening_directory: PathBuf::from(LISTENING_DIRECTORY),
        }
    }

    /// Whether any file to listen to is asked for.
    pub(crate) fn listening(&self) -> bool {
        self.parts || self.ab || self.match_colour
    }

    /// Whether the combination asked for makes sense: the files given, the
    /// comparison's needs, the stretch. The command line and the MCP server's
    /// tools build `Arguments` differently and hold them to the same rules.
    pub(crate) fn check(&self) -> Result<(), String> {
        if self.files.is_empty() {
            return Err("which file? give one or more".into());
        }
        if self.long_span && self.listening() {
            return Err("--long-span does not go with --parts, --ab or --match-colour".into());
        }
        if self.compare {
            if self.files.len() < 2 {
                return Err("--compare needs a reference and at least one file to compare".into());
            }
            if self.listening() && self.files.iter().any(|file| is_report(&file.path)) {
                return Err(
                    "--parts, --ab and --match-colour need the audio of every file, not a report JSON"
                        .into(),
                );
            }
        } else {
            if self.listening() {
                return Err("--parts, --ab and --match-colour work with --compare".into());
            }
            if self.files.iter().any(|file| is_report(&file.path)) {
                return Err("a report JSON is read only with --compare".into());
            }
            if self.files.len() > 1 {
                if self.output.is_some() {
                    return Err("--output names one report; give one file, or leave it out".into());
                }
                if matches!(self.picture, Some(Some(_))) {
                    return Err(
                        "--picture=<path> names one picture; give one file, or leave the path out"
                            .into(),
                    );
                }
            }
        }
        if let (Some(from), Some(to)) = (self.from, self.to) {
            if to <= from {
                return Err(format!("--to {to} is not after --from {from}"));
            }
        }
        Ok(())
    }
}

/// Where the files to listen to go unless `--parts=<dir>` says.
const LISTENING_DIRECTORY: &str = "target/parts";

pub(super) fn parse(arguments: &[String]) -> Result<Arguments, String> {
    let mut parsed = Arguments::new(Vec::new());
    let mut remaining = arguments.iter();
    while let Some(argument) = remaining.next() {
        if !argument.starts_with("--") {
            parsed.files.push(FileStretch::parse(argument)?);
            continue;
        }
        let (flag, inline) = match argument.split_once('=') {
            Some((flag, value)) => (flag, Some(value.to_owned())),
            None => (argument.as_str(), None),
        };
        // Its path only with `=`, so a file after it is never taken for it.
        if flag == "--picture" {
            parsed.picture = Some(inline.map(PathBuf::from));
            continue;
        }
        if flag == "--parts" {
            parsed.parts = true;
            if let Some(directory) = inline {
                parsed.listening_directory = PathBuf::from(directory);
            }
            continue;
        }
        let switch = match flag {
            "--compare" => Some(&mut parsed.compare),
            "--long-span" => Some(&mut parsed.long_span),
            "--ab" => Some(&mut parsed.ab),
            "--match-colour" => Some(&mut parsed.match_colour),
            _ => None,
        };
        if let Some(switch) = switch {
            if inline.is_some() {
                return Err(format!("{flag} takes no value"));
            }
            *switch = true;
            continue;
        }
        let value = match inline {
            Some(value) => value,
            None => remaining
                .next()
                .cloned()
                .ok_or_else(|| format!("{flag} needs a value"))?,
        };
        let seconds = |value: &str| -> Result<f64, String> {
            value
                .parse::<f64>()
                .ok()
                .filter(|seconds| seconds.is_finite() && *seconds >= 0.0)
                .ok_or_else(|| format!("{flag} `{value}` is not a time in seconds"))
        };
        match flag {
            "--from" => parsed.from = Some(seconds(&value)?),
            "--to" => parsed.to = Some(seconds(&value)?),
            "--output" => parsed.output = Some(PathBuf::from(value)),
            "--summary" => parsed.summary = Some(PathBuf::from(value)),
            other => return Err(format!("unknown option {other}")),
        }
    }
    parsed.check()?;
    Ok(parsed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arguments(text: &str) -> Result<Arguments, String> {
        parse(
            &text
                .split_whitespace()
                .map(str::to_owned)
                .collect::<Vec<_>>(),
        )
    }

    fn whole(path: &str) -> FileStretch {
        FileStretch::whole(path)
    }

    #[test]
    fn options_and_files() {
        let read =
            arguments("a.wav b.mp3 --from 2 --to=5.5 --picture --summary s.txt").expect("reads");
        assert_eq!(read.files, [whole("a.wav"), whole("b.mp3")]);
        assert_eq!((read.from, read.to), (Some(2.0), Some(5.5)));
        assert_eq!(read.picture, Some(None));
        assert_eq!(read.summary, Some(PathBuf::from("s.txt")));
        assert!(!read.compare);
        assert_eq!(
            arguments("a.wav --picture=p.png").expect("reads").picture,
            Some(Some(PathBuf::from("p.png")))
        );
        assert!(arguments("a.wav b.wav --output r.json").is_err());
        assert!(arguments("a.wav b.wav --picture=p.png").is_err());
        assert!(arguments("a.wav --from 3 --to 2").is_err());
        assert!(arguments("--from 3").is_err());
        assert!(arguments("a.wav --from soon").is_err());
    }

    #[test]
    fn a_comparison_and_its_stretches() {
        let read =
            arguments("--compare ref.mp3@0-28 a.json b.wav@1.5-3 --picture=c.png").expect("reads");
        assert!(read.compare);
        assert_eq!(
            read.files,
            [
                FileStretch {
                    path: PathBuf::from("ref.mp3"),
                    range: Some((0.0, 28.0)),
                },
                whole("a.json"),
                FileStretch {
                    path: PathBuf::from("b.wav"),
                    range: Some((1.5, 3.0)),
                },
            ]
        );
        assert_eq!(read.picture, Some(Some(PathBuf::from("c.png"))));
        // A name with an @ that is not a stretch is a name.
        assert_eq!(
            arguments("take@home.wav").expect("reads").files,
            [whole("take@home.wav")]
        );
        assert!(arguments("a.wav@5-2").is_err());
        assert!(arguments("--compare a.wav").is_err());
        assert!(arguments("a.json").is_err());
    }

    #[test]
    fn the_long_span_alone() {
        let read = arguments("a.wav --long-span --picture").expect("reads");
        assert!(read.long_span && !read.compare);
        let read = arguments("--compare a.wav b.json --long-span").expect("reads");
        assert!(read.long_span && read.compare);
        assert!(arguments("--compare a.wav b.wav --long-span --parts").is_err());
        assert!(arguments("--long-span=yes a.wav").is_err());
    }

    #[test]
    fn files_to_listen_to() {
        let read =
            arguments("--compare a.wav@6-180 b.wav --parts --ab --match-colour").expect("reads");
        assert!(read.parts && read.ab && read.match_colour);
        assert_eq!(read.listening_directory, PathBuf::from("target/parts"));
        let read = arguments("--compare a.wav b.wav --parts=out/parts").expect("reads");
        assert_eq!(read.listening_directory, PathBuf::from("out/parts"));
        assert!(read.parts && !read.ab && !read.match_colour);
        // A folder only with `=`, so a file after it is never taken for it.
        let read = arguments("--compare --parts a.wav b.wav").expect("reads");
        assert_eq!(read.files, [whole("a.wav"), whole("b.wav")]);
        // --ab alone writes only the whole file's A/B, in the default folder.
        let read = arguments("--compare a.wav b.wav --ab").expect("reads");
        assert!(read.ab && !read.parts);
        assert!(!arguments("--compare a.wav b.wav")
            .expect("reads")
            .listening());
        assert!(arguments("a.wav --parts").is_err());
        assert!(arguments("a.wav --ab").is_err());
        assert!(arguments("--compare a.wav b.json --match-colour").is_err());
        assert!(arguments("--compare a.wav b.wav --ab=yes").is_err());
    }
}
