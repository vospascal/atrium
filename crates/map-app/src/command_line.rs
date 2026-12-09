//! The command line, read into what to do. Nothing here opens a window or a
//! file, so every way of getting it wrong is tested.

use std::path::PathBuf;

use atrium_tiles::{Place, Start};

use crate::palette::Choice;
use crate::parallel;

const USAGE: &str = "\
usage: atrium-map [--start <columns>x<rows>] [--seed <n>] [--file <path.map>] [--timings]
                   [--threads <n>]
       atrium-map --picture <out.png> [--size <width>x<height>] [--scale <factor>]
                  [--view <centre east>,<centre north>,<metres across>]
                  [--paint <row>,<column>=<kind or tool>]... [--choose <kind or tool>]
                  [--unrefreshed | --patched] [--seams] [--start ...] [--seed ...] [--file ...] [--timings]

  --start      the size of the start map, at least 20x16 (default 30x26)
  --seed       the seed of the start map and of the layout (default 1)
  --file       a map to read if the file exists, and where Cmd+S saves
  --timings    print how long each part of a refresh and of a sharpening took
  --threads    how many threads draw chunks side by side (default: the cores but one)
  --picture    draw one frame offscreen to a PNG instead of opening a window
  --size       the picture's size in pixels, the palette included (default 1440x900)
  --scale      the screen's scale factor the picture is drawn for (default 1)
  --view       the ground to show: its centre in metres and how many metres the map area is wide
  --paint      before drawing, apply a kind or a tool (raise, lower, level, erase) to a tile
  --choose     the chosen row of the palette (default pasture)
  --unrefreshed  with --paint: draw the flat hexagons over the old blueprint, as at the
               moment of the click, instead of the blueprint laid out again
  --patched    with --paint: after the paints, draw only the pieces whose fingerprint changed, as the
               window does after an edit, then draw every chunk again from its piece and say how
               the page differs from that (it should not)
  --seams      also draw the frame with the page in one piece (the generator's whole drawing)
               instead of the chunks, and say how far the two frames differ and where, which is
               the chunks' seams and the gutter; at a close view, the same for the close picture";

const DEFAULT_START: (usize, usize) = (30, 26);

#[derive(Debug, PartialEq)]
pub struct MapSource {
    pub start: Start,
    pub seed: u64,
    pub file: Option<PathBuf>,
}

#[derive(Debug, PartialEq)]
pub struct ViewRequest {
    pub east: f64,
    pub north: f64,
    pub metres_across: f64,
}

#[derive(Debug, PartialEq)]
pub struct Paint {
    pub place: Place,
    pub choice: Choice,
}

#[derive(Debug, PartialEq)]
pub struct PictureRequest {
    pub output: PathBuf,
    pub width: u32,
    pub height: u32,
    pub scale_factor: f64,
    pub view: Option<ViewRequest>,
    pub paints: Vec<Paint>,
    pub choice: Choice,
    pub unrefreshed: bool,
    pub patched: bool,
    pub seams: bool,
}

#[derive(Debug, PartialEq)]
pub enum Command {
    Window {
        source: MapSource,
        timings: bool,
        threads: usize,
    },
    Picture {
        source: MapSource,
        picture: PictureRequest,
        timings: bool,
        threads: usize,
    },
}

pub fn parse(arguments: impl IntoIterator<Item = String>) -> Result<Command, String> {
    let mut arguments = arguments.into_iter();
    let mut start = DEFAULT_START;
    let mut seed = 1;
    let mut file = None;
    let mut timings = false;
    let mut output = None;
    let mut size = (1440, 900);
    let mut scale_factor = 1.0;
    let mut view = None;
    let mut paints = Vec::new();
    let mut choice = Choice::Kind(atrium_tiles::TileKind::Pasture);
    let mut unrefreshed = false;
    let mut patched = false;
    let mut seams = false;
    let mut threads = parallel::default_threads();
    let mut picture_option_seen = None;

    while let Some(argument) = arguments.next() {
        let mut value = |name: &str| {
            arguments
                .next()
                .ok_or_else(|| format!("{name} needs a value\n\n{USAGE}"))
        };
        match argument.as_str() {
            "--start" => start = pair(&value("--start")?, 'x', "--start", "<columns>x<rows>")?,
            "--seed" => {
                let text = value("--seed")?;
                seed = text
                    .parse()
                    .map_err(|_| format!("--seed wants a whole number, not `{text}`"))?;
            }
            "--file" => file = Some(PathBuf::from(value("--file")?)),
            "--timings" => timings = true,
            "--threads" => {
                let text = value("--threads")?;
                threads = text
                    .parse::<usize>()
                    .ok()
                    .filter(|threads| *threads >= 1)
                    .ok_or_else(|| {
                        format!("--threads wants a whole number from 1, not `{text}`")
                    })?;
            }
            "--picture" => output = Some(PathBuf::from(value("--picture")?)),
            "--size" => {
                picture_option_seen = Some("--size");
                size = pair(&value("--size")?, 'x', "--size", "<width>x<height>")?;
            }
            "--scale" => {
                picture_option_seen = Some("--scale");
                let text = value("--scale")?;
                scale_factor = text
                    .parse::<f64>()
                    .ok()
                    .filter(|factor| *factor >= 0.5 && *factor <= 4.0)
                    .ok_or_else(|| format!("--scale wants a number from 0.5 to 4, not `{text}`"))?;
            }
            "--view" => {
                picture_option_seen = Some("--view");
                view = Some(view_request(&value("--view")?)?);
            }
            "--paint" => {
                picture_option_seen = Some("--paint");
                paints.push(paint(&value("--paint")?)?);
            }
            "--choose" => {
                picture_option_seen = Some("--choose");
                let name = value("--choose")?;
                choice = Choice::from_label(&name)
                    .ok_or_else(|| format!("--choose: `{name}` is not a kind or a tool"))?;
            }
            "--unrefreshed" => {
                picture_option_seen = Some("--unrefreshed");
                unrefreshed = true;
            }
            "--patched" => {
                picture_option_seen = Some("--patched");
                patched = true;
            }
            "--seams" => {
                picture_option_seen = Some("--seams");
                seams = true;
            }
            "--help" | "-h" => return Err(USAGE.into()),
            other => return Err(format!("unknown argument `{other}`\n\n{USAGE}")),
        }
    }

    let source = MapSource {
        start: Start::new(start.0, start.1).map_err(|why| why.to_string())?,
        seed,
        file,
    };
    if unrefreshed && patched {
        return Err(format!(
            "--unrefreshed and --patched exclude each other\n\n{USAGE}"
        ));
    }
    match output {
        Some(output) => Ok(Command::Picture {
            source,
            picture: PictureRequest {
                output,
                width: size.0,
                height: size.1,
                scale_factor,
                view,
                paints,
                choice,
                unrefreshed,
                patched,
                seams,
            },
            timings,
            threads,
        }),
        None => match picture_option_seen {
            Some(option) => Err(format!("{option} goes with --picture\n\n{USAGE}")),
            None => Ok(Command::Window {
                source,
                timings,
                threads,
            }),
        },
    }
}

fn pair<T: std::str::FromStr>(
    text: &str,
    separator: char,
    option: &str,
    shape: &str,
) -> Result<(T, T), String> {
    text.split_once(separator)
        .and_then(|(first, second)| Some((first.trim().parse().ok()?, second.trim().parse().ok()?)))
        .ok_or_else(|| format!("{option} wants {shape}, not `{text}`"))
}

fn view_request(text: &str) -> Result<ViewRequest, String> {
    let wrong =
        || format!("--view wants <centre east>,<centre north>,<metres across>, not `{text}`");
    let numbers: Vec<f64> = text
        .split(',')
        .map(|number| number.trim().parse::<f64>().map_err(|_| wrong()))
        .collect::<Result<_, _>>()?;
    match numbers[..] {
        [east, north, metres_across] if metres_across > 0.0 => Ok(ViewRequest {
            east,
            north,
            metres_across,
        }),
        _ => Err(wrong()),
    }
}

fn paint(text: &str) -> Result<Paint, String> {
    let wrong = || format!("--paint wants <row>,<column>=<kind or tool>, not `{text}`");
    let (place, name) = text.split_once('=').ok_or_else(wrong)?;
    let (row, column): (i32, i32) = pair(place, ',', "--paint", "<row>,<column>=<kind or tool>")?;
    let choice = Choice::from_label(name.trim())
        .ok_or_else(|| format!("--paint: `{}` is not a kind or a tool", name.trim()))?;
    Ok(Paint {
        place: Place::new(row, column),
        choice,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use atrium_tiles::TileKind;

    fn parse_words(words: &[&str]) -> Result<Command, String> {
        parse(words.iter().map(|word| word.to_string()))
    }

    #[test]
    fn no_arguments_open_the_window_on_the_default_start() {
        let Ok(Command::Window {
            source,
            timings,
            threads,
        }) = parse_words(&[])
        else {
            panic!("a window");
        };
        assert_eq!(source.start, Start::new(30, 26).unwrap());
        assert_eq!((source.seed, source.file, timings), (1, None, false));
        assert_eq!(threads, parallel::default_threads());
    }

    #[test]
    fn a_start_a_seed_and_a_file_are_read() {
        let Ok(Command::Window { source, .. }) =
            parse_words(&["--start", "44x36", "--seed", "7", "--file", "a/b.map"])
        else {
            panic!("a window");
        };
        assert_eq!(source.start, Start::new(44, 36).unwrap());
        assert_eq!(source.seed, 7);
        assert_eq!(source.file, Some(PathBuf::from("a/b.map")));
    }

    #[test]
    fn a_start_that_is_too_small_says_why_in_the_generators_words() {
        let error = parse_words(&["--start", "10x10"]).unwrap_err();
        assert!(error.contains("at least 20 columns"), "{error}");
    }

    #[test]
    fn a_picture_reads_its_size_view_and_paints() {
        let Ok(Command::Picture { picture, .. }) = parse_words(&[
            "--picture",
            "out.png",
            "--size",
            "800x600",
            "--scale",
            "2",
            "--view",
            "120.5,-40,60",
            "--paint",
            "3,4=wood",
            "--paint",
            "5,6=raise",
            "--choose",
            "heath",
            "--unrefreshed",
        ]) else {
            panic!("a picture");
        };
        assert_eq!((picture.width, picture.height), (800, 600));
        assert_eq!(picture.scale_factor, 2.0);
        assert_eq!(
            picture.view,
            Some(ViewRequest {
                east: 120.5,
                north: -40.0,
                metres_across: 60.0
            })
        );
        assert_eq!(
            picture.paints,
            [
                Paint {
                    place: Place::new(3, 4),
                    choice: Choice::Kind(TileKind::Wood)
                },
                Paint {
                    place: Place::new(5, 6),
                    choice: Choice::Raise
                }
            ]
        );
        assert_eq!(picture.choice, Choice::Kind(TileKind::Heath));
        assert!(picture.unrefreshed);
    }

    #[test]
    fn what_is_wrong_is_named() {
        for (words, expected) in [
            (&["--seed", "x"][..], "--seed wants a whole number"),
            (&["--start"][..], "--start needs a value"),
            (&["--picture", "o.png", "--view", "1,2"][..], "--view wants"),
            (
                &["--picture", "o.png", "--paint", "1,2=water"][..],
                "not a kind or a tool",
            ),
            (
                &["--picture", "o.png", "--paint", "1,2"][..],
                "--paint wants",
            ),
            (&["--picture", "o.png", "--size", "800"][..], "--size wants"),
            (&["--size", "800x600"][..], "--size goes with --picture"),
            (&["--bogus"][..], "unknown argument"),
        ] {
            let error = parse_words(words).unwrap_err();
            assert!(error.contains(expected), "{words:?}: {error}");
        }
    }
}
