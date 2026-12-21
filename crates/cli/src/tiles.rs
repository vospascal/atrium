//! `atrium-cli tiles`: a hex map of tile kinds laid out as regions, borders,
//! water, a path, trees, pools and reeds, and drawn as an SVG outline, from above
//! or tilted, or written as a 3D model (glTF binary).

use atrium_tiles::{Coast, Layout, PatchSize, Picks, Start, TileKind, TileMap, View};

mod ahn;
mod heights;
mod landuse;
mod lgn;
mod vector;

const USAGE: &str = "\
usage: atrium-cli tiles (--map <file> [--share <columns>x<rows>] | --pick <kind>=<n>,... [--raise <n>]
                        [--lower <n>] [--patches calm|mixed] | --start <columns>x<rows> | --code <code>)
                        [--coast dutch|chalk|cornish]
                        --out <file.svg|file.glb|file.map> [--seed <n>] [--view top|tilted]
       atrium-cli tiles heights --ahn <folder> --map <file> [--tile-metres <m>] [--out <file>]
                        (real ground heights of a map's tiles from the AHN model: `tiles heights --help`)
       atrium-cli tiles landuse --box <w,s,e,n> --data <folder> --out <file.map> [--tile-metres <m>] [--fetch]
                        (a kind map of a stretch of the Netherlands from TOP10NL: `tiles landuse --help`)

Lay a hex map out and draw it as an SVG outline, or write it as a 3D model (.glb): merged regions with organic outlines, what
stands where two kinds meet, lakes, the sea, ponds, streams, ditches, canals, dikes and willow
lanes, tidal creeks in marshes, one walking path with gates and bridges, and trees, pools and
reeds, shaded by the slope of the ground and tinted by the depth of the water, with hills and
hollows where tiles are raised or lowered, drawn with contour lines (every 0.5, 1 or 2 m by how
high the land is; every fourth is heavy and numbered, and where the interval is over 0.5 m a dashed
line half way between on gentle ground), ticks that point downhill on the innermost lines and the
heights of hilltops, and small chevrons along every stream, ditch, canal and creek that show which
way its water flows. The model has the ground over every hex as one welded triangle lattice
with a part for each kind of ground, one flat sheet of water whose vertices carry the way the
water moves in a `_FLOW` attribute (east, north, metres per second, in the map's axes, not the
file's), the path as a ribbon on the ground and the trees as placed copies of a crown and a
trunk that carry their kind, class and size.
Metres, y up, the water at 0. The same map, seed and view always give the same file.

  --map <file>      the map as text, one line per row, the top row north, a two-letter code for
                    each tile separated by spaces, odd rows half a tile to the right:
                      ground      pa pasture  me meadow  ha hay  da damp  cr crop  bu bulbs
                                  or orchard  wo wood  ca carr  he heath  bo bog  sa sand
                                  ma marsh  ch chalk (raised: a down, 12 m a ring in)
                                  sl slate (raised: a down, 10 m a ring in)
                      open water  la lake  se sea
                      pond        po pond
                      lines       st stream  di ditch  cn canal  dk dike  wi willows
                      no tile     ..
                    A + straight after a code raises that tile into a hill and a - lowers it
                    into a hollow, on land and on dikes and willows but not on water:
                      he he+ he+ wo        a ridge of two raised heath tiles by a plain one
                      pa- pa pa            and a lowered pasture, a wet dip
                    Blank lines and lines starting with # are skipped.
  --pick <list>     instead of a file, arrange a map: `pasture=8,wood=5,lake=3` is that many
                    tiles of each kind (any kind name), arranged from the seed into one
                    compact map: lines first, as chains, then ponds and open water, then
                    land. The map is printed as text, so it can be saved and edited by hand
                    and given to --map.
  --start <c>x<r>   instead of a file or picks, a start map of that many columns and rows, made from
                    the seed: sea on one side, a river that winds from the sand country into it,
                    a salt marsh, dunes, polders behind river dikes, a canal, a stream and a duck
                    decoy, each landscape only a few tiles wide. At least 20x16, `30x26` is a good
                    size. It is where hand crafting begins: save it with `--out start.map`, change
                    tiles by hand and draw it again with --map. The seed picks the mirror (which
                    side the sea is on, which bank has the marsh), the bends of the river, the
                    widths of the belts and where each place lies. The share code of the start
                    map, as it is, is printed too (see --code).
  --coast <name>    with --start or --share: which coast the start map is. dutch (the default) is
                    the estuary above; chalk is downs cut off at the sea by white cliffs, with a
                    bay, dry valleys, a stretch slipped into ledges and a river's valley with a
                    tidal creek; cornish is slate cliffs with heath over them, a headland, coves
                    with a beach and a stream each, and a wooded tidal creek.
  --code <code>     instead of a file, picks or a start, the map a share code stands for: the start
                    map it was crafted from (a size and a seed are in the code) and the tiles that
                    differ from it. Reading ignores case, spaces and dashes and takes o for 0 and
                    i or l for 1. A code that was mistyped, cut short or made by another version of
                    the start maps is refused and says so. Like --map it prints no map; --out .map
                    writes it. The code holds the map, not the layout: --seed is the layout's
                    (default 1), as with --map.
  --share <c>x<r>   with --map only: print the share code of that map as changes on the start map
                    of that size and --seed (the size and seed the map was crafted from, with
                    `--start 30x26 --seed 11 --out start.map`, edited by hand): a short text made
                    of the seed and the tiles that differ, that --code reads back to this map.
                    A code only holds as long as the start rules do: when they change, an old code
                    is refused, never read as another map. Any map can be shared against any
                    start, it only costs a longer code.
  --raise <n>       with --pick: raise that many land tiles, in groups that mostly stand on
                    heath, sand and wood, so hills are ridges (default 0)
  --lower <n>       with --pick: lower that many land tiles, in groups, into hollows (default 0)
  --patches <size>  with --pick: calm (default): each land kind is one compact patch where the
                    board allows; mixed: patches of three to five tiles, scattered. With --map
                    the marks are written in the map, as above.
  --out <file>      where to write it; the extension chooses: .svg is the drawing, .glb the
                    3D model (glTF binary, for Blender or an engine), .map the map as text,
                    the form --map reads back (from any source, with no drawing made). Any
                    other extension is an error.
  --seed <n>        the seed of the arranging or the start map and of the layout (default 1); with
                    --share it is the seed of the start map the changes are counted from
  --view <view>     for a .svg only, a model and a map have no view. top (default): straight down, a map. tilted: from the south, looking north,
                    50 degrees above the horizon, with real heights: trees stand, hedges, scrub
                    and alders have thickness, reeds stand up, and the cut face of the block
                    shows along the southern rim. The scale bar then measures east-west.
";

/// What `--out` writes, chosen by the extension of the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Output {
    /// A drawing, seen from a view.
    Svg,
    /// A 3D model, which has no view.
    Glb,
    /// The map as text, to be edited by hand and read back with `--map`; no layout is made.
    Map,
}

struct Arguments {
    map: Option<String>,
    picks: Option<Picks>,
    start: Option<Start>,
    code: Option<String>,
    /// The start map `--share` counts the changes from, and the size as it was written.
    share: Option<(Start, String)>,
    out: String,
    output: Output,
    seed: u64,
    view: View,
}

/// What the extension of `path` says to write.
fn parse_output(path: &str) -> Result<Output, String> {
    let extension = std::path::Path::new(path)
        .extension()
        .map(|extension| extension.to_string_lossy().to_ascii_lowercase());
    match extension.as_deref() {
        Some("svg") => Ok(Output::Svg),
        Some("glb") => Ok(Output::Glb),
        Some("map") => Ok(Output::Map),
        _ => Err(format!(
            "--out `{path}` is not a .svg (a drawing), a .glb (a 3D model) or a .map (the map as text): the extension chooses what is written"
        )),
    }
}

/// The picks in `pasture=3,wood=5`.
fn parse_picks(text: &str) -> Result<Vec<(TileKind, usize)>, String> {
    let mut picks = Vec::new();
    for entry in text.split(',') {
        let (name, count) = entry
            .split_once('=')
            .ok_or_else(|| format!("`{entry}` is not <kind>=<n>"))?;
        let kind = TileKind::from_name(name.trim()).ok_or_else(|| {
            let names: Vec<&str> = TileKind::ALL.iter().map(|kind| kind.name()).collect();
            format!(
                "`{}` is not a kind; the kinds are {}",
                name.trim(),
                names.join(", ")
            )
        })?;
        let count = count
            .trim()
            .parse::<usize>()
            .map_err(|_| format!("`{}` is not a number of tiles", count.trim()))?;
        picks.push((kind, count));
    }
    Ok(picks)
}

/// The size of the patches in `--patches calm` or `--patches mixed`.
fn parse_patches(text: &str) -> Result<PatchSize, String> {
    match text {
        "calm" => Ok(PatchSize::Calm),
        "mixed" => Ok(PatchSize::Mixed),
        other => Err(format!(
            "`{other}` is not a size of patches; the sizes are calm and mixed"
        )),
    }
}

/// The size in `--start 30x26` or `--share 30x26`.
fn parse_start(name: &str, text: &str) -> Result<Start, String> {
    let size = text.split_once('x').and_then(|(columns, rows)| {
        Some((columns.parse::<usize>().ok()?, rows.parse::<usize>().ok()?))
    });
    let (columns, rows) = size.ok_or_else(|| {
        format!("{name} takes a size like 30x26, columns then rows, not `{text}`")
    })?;
    Start::new(columns, rows).map_err(|error| format!("{name} {text}: {error}"))
}

/// The number of tiles in `--raise <n>` or `--lower <n>`.
fn parse_count(name: &str, text: &str) -> Result<usize, String> {
    text.parse()
        .map_err(|_| format!("{name} takes a whole number of tiles, not `{text}`"))
}

/// The view in `--view top` or `--view tilted`.
fn parse_view(text: &str) -> Result<View, String> {
    match text {
        "top" => Ok(View::Top),
        "tilted" => Ok(View::Tilted),
        other => Err(format!(
            "`{other}` is not a view; the views are top and tilted"
        )),
    }
}

/// The arguments, or what is wrong with them. `Ok(None)` is `--help`.
fn parse(arguments: &[String]) -> Result<Option<Arguments>, String> {
    let (mut map, mut picks, mut start, mut out, mut seed, mut view) =
        (None, None, None, None, 1u64, None);
    let (mut code, mut share) = (None, None);
    let mut coast = None;
    let (mut raised, mut lowered, mut patches) = (None, None, None);
    let mut remaining = arguments.iter();
    while let Some(argument) = remaining.next() {
        let mut value = |name: &str| {
            remaining
                .next()
                .cloned()
                .ok_or_else(|| format!("{name} needs a value"))
        };
        match argument.as_str() {
            "--help" | "-h" => return Ok(None),
            "--map" => map = Some(value("--map")?),
            "--pick" => picks = Some(parse_picks(&value("--pick")?)?),
            "--start" => start = Some(parse_start("--start", &value("--start")?)?),
            "--coast" => {
                let name = value("--coast")?;
                coast = Some(Coast::from_name(&name).ok_or_else(|| {
                    format!(
                        "--coast takes one of {}, not `{name}`",
                        Coast::ALL.map(Coast::name).join(", ")
                    )
                })?);
            }
            "--code" => code = Some(value("--code")?),
            "--share" => {
                let size = value("--share")?;
                share = Some((parse_start("--share", &size)?, size));
            }
            "--raise" => raised = Some(parse_count("--raise", &value("--raise")?)?),
            "--lower" => lowered = Some(parse_count("--lower", &value("--lower")?)?),
            "--patches" => patches = Some(parse_patches(&value("--patches")?)?),
            "--out" => out = Some(value("--out")?),
            "--seed" => {
                seed = value("--seed")?
                    .parse()
                    .map_err(|_| "--seed takes a whole number".to_owned())?;
            }
            "--view" => view = Some(parse_view(&value("--view")?)?),
            other => return Err(format!("`{other}` is not an option")),
        }
    }
    if [
        map.is_some(),
        picks.is_some(),
        start.is_some(),
        code.is_some(),
    ]
    .iter()
    .filter(|given| **given)
    .count()
        != 1
    {
        return Err("give exactly one of --map, --pick, --start and --code".to_owned());
    }
    if share.is_some() && map.is_none() {
        return Err("--share goes with --map: it prints the code of that map as changes on a start map of that size; a --start prints the code of its own start map, and a --code already is one".to_owned());
    }
    let out = out.ok_or_else(|| "--out <file.svg|file.glb|file.map> is required".to_owned())?;
    let output = parse_output(&out)?;
    if output == Output::Glb && view.is_some() {
        return Err(
            "--view goes with a .svg drawing: a model has no view, it is the whole 3D scene"
                .to_owned(),
        );
    }
    if output == Output::Map && view.is_some() {
        return Err("--view goes with a .svg drawing: a .map is the map as text".to_owned());
    }
    if map.is_some() {
        for (given, name) in [
            (raised.is_some(), "--raise"),
            (lowered.is_some(), "--lower"),
            (patches.is_some(), "--patches"),
        ] {
            if given {
                return Err(format!(
                    "{name} goes with --pick: with --map the marks are written in the map, `he+` for a raised tile and `pa-` for a lowered one"
                ));
            }
        }
    }
    if code.is_some() {
        for (given, name) in [
            (raised.is_some(), "--raise"),
            (lowered.is_some(), "--lower"),
            (patches.is_some(), "--patches"),
        ] {
            if given {
                return Err(format!(
                    "{name} goes with --pick: a share code stands for a finished map, marks and all"
                ));
            }
        }
    }
    if start.is_some() {
        for (given, name) in [
            (raised.is_some(), "--raise"),
            (lowered.is_some(), "--lower"),
            (patches.is_some(), "--patches"),
        ] {
            if given {
                return Err(format!(
                    "{name} goes with --pick: a start map makes its own hills, edit the marks in the map it writes"
                ));
            }
        }
    }
    let picks = picks.map(|kinds| {
        Picks::new(&kinds)
            .raised(raised.unwrap_or(0))
            .lowered(lowered.unwrap_or(0))
            .patches(patches.unwrap_or_default())
    });
    if coast.is_some() && start.is_none() && share.is_none() {
        return Err(
            "--coast goes with --start or --share: it says which coast the start map is".to_owned(),
        );
    }
    let coast = coast.unwrap_or_default();
    let start = start.map(|start: Start| start.with_coast(coast));
    let share = share.map(|(start, size): (Start, String)| (start.with_coast(coast), size));
    Ok(Some(Arguments {
        map,
        picks,
        start,
        code,
        share,
        out,
        output,
        seed,
        view: view.unwrap_or(View::Top),
    }))
}

pub fn main(arguments: &[String]) -> i32 {
    if arguments.first().map(String::as_str) == Some("heights") {
        return heights::main(&arguments[1..]);
    }
    if arguments.first().map(String::as_str) == Some("landuse") {
        return landuse::main(&arguments[1..]);
    }
    let arguments = match parse(arguments) {
        Ok(Some(arguments)) => arguments,
        Ok(None) => {
            print!("{USAGE}");
            return 0;
        }
        Err(message) => {
            eprintln!("atrium-cli tiles: {message}\n\n{USAGE}");
            return 2;
        }
    };

    let map = if let Some(path) = &arguments.map {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) => {
                eprintln!("atrium-cli tiles: cannot read {path}: {error}");
                return 1;
            }
        };
        match TileMap::parse(&text) {
            Ok(map) => map,
            Err(error) => {
                eprintln!("atrium-cli tiles: {path}: {error}");
                return 1;
            }
        }
    } else if let Some(code) = &arguments.code {
        match TileMap::from_shared(code) {
            Ok(map) => map,
            Err(error) => {
                eprintln!("atrium-cli tiles: --code: {error}");
                return 1;
            }
        }
    } else if let Some(start) = &arguments.start {
        TileMap::started(start, arguments.seed)
    } else {
        let picks = arguments.picks.unwrap_or_default();
        match TileMap::arranged(&picks, arguments.seed) {
            Ok(map) => map,
            Err(error) => {
                eprintln!("atrium-cli tiles: {error}\n\n{USAGE}");
                return 2;
            }
        }
    };
    // A map that was made, not read, is what is on standard output, to be saved and edited
    // (unless `--out` writes it).
    if arguments.map.is_none() && arguments.code.is_none() && arguments.output != Output::Map {
        print!("{map}");
    }
    // The code of a start map as it is, and of a map as changes on the start it was crafted from.
    // A comment, so that standard output stays a map.
    if let Some(start) = &arguments.start {
        println!(
            "# share code of this start map: {}",
            map.shared(start, arguments.seed)
        );
    }
    if let Some((start, size)) = &arguments.share {
        println!(
            "# share code of this map as changes on the {size} start map of seed {}: {}",
            arguments.seed,
            map.shared(start, arguments.seed)
        );
    }

    if arguments.output == Output::Map {
        if let Err(error) = std::fs::write(&arguments.out, map.to_string()) {
            eprintln!("atrium-cli tiles: cannot write {}: {error}", arguments.out);
            return 1;
        }
        println!("# wrote {}: the map as text", arguments.out);
        return 0;
    }
    let layout = Layout::new(&map, arguments.seed);
    let written = match arguments.output {
        Output::Svg => layout.svg(arguments.view).into_bytes(),
        Output::Glb => layout.glb(),
        Output::Map => unreachable!("a map as text is written above"),
    };
    if let Err(error) = std::fs::write(&arguments.out, written) {
        eprintln!("atrium-cli tiles: cannot write {}: {error}", arguments.out);
        return 1;
    }
    // A comment in the text form, so that standard output stays a map.
    println!("# wrote {}: {}", arguments.out, layout.summary());
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arguments(text: &str) -> Vec<String> {
        text.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn the_view_is_top_unless_asked_and_top_and_tilted_are_the_two_there_are() {
        let parsed = parse(&arguments("--map a.map --out a.svg"))
            .unwrap()
            .unwrap();
        assert_eq!(parsed.view, View::Top);
        let parsed = parse(&arguments("--map a.map --out a.svg --view tilted"))
            .unwrap()
            .unwrap();
        assert_eq!(parsed.view, View::Tilted);
        let parsed = parse(&arguments("--view top --pick pasture=2 --out a.svg"))
            .unwrap()
            .unwrap();
        assert_eq!(parsed.view, View::Top);
    }

    #[test]
    fn any_other_view_is_an_argument_error_that_exits_with_2() {
        for text in [
            "--map a.map --out a.svg --view sideways",
            "--map a.map --out a.svg --view Top",
            "--map a.map --out a.svg --view",
        ] {
            assert!(parse(&arguments(text)).is_err(), "{text}");
            // main prints the message and the usage and returns 2, before it reads a file.
            assert_eq!(main(&arguments(text)), 2, "{text}");
        }
        let message = parse(&arguments("--map a.map --out a.svg --view sideways"))
            .err()
            .unwrap();
        assert!(message.contains("`sideways`") && message.contains("top and tilted"));
        assert!(USAGE.contains("--view <view>"));
    }

    #[test]
    fn the_extension_of_out_chooses_what_is_written() {
        for (text, wanted) in [
            ("--map a.map --out a.svg", Output::Svg),
            ("--map a.map --out hills.glb", Output::Glb),
            ("--map a.map --out dir.v2/hills.GLB", Output::Glb),
            ("--map a.map --out a.svg --view tilted", Output::Svg),
        ] {
            let parsed = parse(&arguments(text)).unwrap().unwrap();
            assert_eq!(parsed.output, wanted, "{text}");
        }
        assert!(USAGE.contains("file.glb") && USAGE.contains(".glb the"));
    }

    #[test]
    fn any_other_extension_is_an_argument_error_that_names_the_two_and_exits_with_2() {
        for text in [
            "--map a.map --out a.png",
            "--map a.map --out a",
            "--map a.map --out a.svg.txt",
            "--map a.map --out .glb",
        ] {
            let message = parse(&arguments(text)).err().expect(text);
            assert!(
                message.contains(".svg") && message.contains(".glb"),
                "{text}: {message}"
            );
            assert_eq!(main(&arguments(text)), 2, "{text}");
        }
    }

    #[test]
    fn a_view_with_a_model_is_an_argument_error_that_says_a_model_has_no_view() {
        for text in [
            "--map a.map --out a.glb --view top",
            "--map a.map --out a.glb --view tilted",
            "--view tilted --map a.map --out a.glb",
        ] {
            let message = parse(&arguments(text)).err().expect(text);
            assert!(message.contains("a model has no view"), "{text}: {message}");
            assert_eq!(main(&arguments(text)), 2, "{text}");
        }
    }

    #[test]
    fn writing_a_glb_writes_a_glb_and_writing_a_svg_still_writes_a_svg() {
        let directory = std::env::temp_dir();
        let glb = directory.join(format!("atrium-tiles-cli-{}.glb", std::process::id()));
        let svg = directory.join(format!("atrium-tiles-cli-{}-model.svg", std::process::id()));
        let mut codes = Vec::new();
        for path in [&glb, &svg] {
            codes.push(main(&[
                "--pick".to_owned(),
                "pasture=3,wood=2".to_owned(),
                "--out".to_owned(),
                path.to_string_lossy().into_owned(),
            ]));
        }
        let model = std::fs::read(&glb).unwrap_or_default();
        let drawing = std::fs::read(&svg).unwrap_or_default();
        let _ = std::fs::remove_file(&glb);
        let _ = std::fs::remove_file(&svg);
        assert_eq!(codes, [0, 0]);
        assert_eq!(&model[..4], b"glTF");
        assert_eq!(
            u32::from_le_bytes(model[8..12].try_into().unwrap()) as usize,
            model.len()
        );
        assert!(drawing.starts_with(b"<svg"));
    }

    #[test]
    fn raise_lower_and_patches_go_into_the_picks_and_calm_is_the_default() {
        let parsed = parse(&arguments("--pick heath=6,pasture=6 --out a.svg"))
            .unwrap()
            .unwrap();
        let kinds = [(TileKind::Heath, 6), (TileKind::Pasture, 6)];
        assert_eq!(parsed.picks, Some(Picks::new(&kinds)));
        let parsed = parse(&arguments(
            "--pick heath=6,pasture=6 --raise 3 --lower 2 --patches mixed --out a.svg",
        ))
        .unwrap()
        .unwrap();
        assert_eq!(
            parsed.picks,
            Some(
                Picks::new(&kinds)
                    .raised(3)
                    .lowered(2)
                    .patches(PatchSize::Mixed)
            )
        );
        let parsed = parse(&arguments("--patches calm --pick heath=2 --out a.svg"))
            .unwrap()
            .unwrap();
        assert_eq!(parsed.picks, Some(Picks::new(&[(TileKind::Heath, 2)])));
    }

    #[test]
    fn with_a_map_the_marks_are_written_in_it_so_the_options_are_an_error_that_says_so() {
        for text in [
            "--map a.map --out a.svg --raise 2",
            "--map a.map --out a.svg --lower 1",
            "--map a.map --out a.svg --patches mixed",
            "--out a.svg --patches calm --map a.map",
        ] {
            let message = parse(&arguments(text)).err().expect(text);
            assert!(
                message.contains("marks are written in the map") && message.contains("--pick"),
                "{text}: {message}"
            );
            assert_eq!(main(&arguments(text)), 2, "{text}");
        }
    }

    #[test]
    fn a_bad_count_or_size_of_patches_is_an_argument_error_that_exits_with_2() {
        for text in [
            "--pick pasture=3 --out a.svg --raise two",
            "--pick pasture=3 --out a.svg --raise -1",
            "--pick pasture=3 --out a.svg --lower",
            "--pick pasture=3 --out a.svg --patches big",
            "--pick pasture=3 --out a.svg --patches Calm",
        ] {
            assert!(parse(&arguments(text)).is_err(), "{text}");
            assert_eq!(main(&arguments(text)), 2, "{text}");
        }
        let message = parse(&arguments("--pick pasture=3 --out a.svg --patches big"))
            .err()
            .unwrap();
        assert!(message.contains("`big`") && message.contains("calm and mixed"));
    }

    #[test]
    fn more_marks_than_there_is_land_is_an_error_that_counts_the_land_and_exits_with_2() {
        let text = "--pick pasture=2,lake=3 --raise 3 --out a.svg";
        assert!(parse(&arguments(text)).is_ok());
        assert_eq!(main(&arguments(text)), 2);
    }

    #[test]
    fn picking_with_hills_draws_them_and_the_usage_describes_the_marks_and_the_options() {
        let path =
            std::env::temp_dir().join(format!("atrium-tiles-cli-{}.svg", std::process::id()));
        let path_text = path.to_string_lossy().into_owned();
        let code = main(&[
            "--pick".to_owned(),
            "heath=6,sand=4,pasture=8".to_owned(),
            "--raise".to_owned(),
            "3".to_owned(),
            "--lower".to_owned(),
            "2".to_owned(),
            "--patches".to_owned(),
            "mixed".to_owned(),
            "--out".to_owned(),
            path_text,
        ]);
        let svg = std::fs::read_to_string(&path).unwrap_or_default();
        let _ = std::fs::remove_file(&path);
        assert_eq!(code, 0);
        assert!(svg.starts_with("<svg") || svg.contains("<svg"));
        for wanted in [
            "--raise <n>",
            "--lower <n>",
            "--patches <size>",
            "he+",
            "pa-",
        ] {
            assert!(USAGE.contains(wanted), "{wanted}");
        }
    }

    #[test]
    fn start_takes_a_size_of_columns_by_rows_and_any_other_is_an_argument_error_that_exits_with_2()
    {
        let parsed = parse(&arguments("--start 30x26 --out a.svg --seed 7"))
            .expect("a good size")
            .expect("not help");
        assert_eq!(parsed.seed, 7);
        assert!(parsed.start.is_some() && parsed.map.is_none() && parsed.picks.is_none());
        for text in [
            "--start 30 --out a.svg",
            "--start 30x --out a.svg",
            "--start x26 --out a.svg",
            "--start 30by26 --out a.svg",
            "--start -3x26 --out a.svg",
            "--start 19x16 --out a.svg",
            "--start 20x15 --out a.svg",
            "--start 500x500 --out a.svg",
            "--start --out a.svg",
        ] {
            let message = parse(&arguments(text)).err().expect(text);
            assert!(message.contains("--start"), "{text}: {message}");
            assert_eq!(main(&arguments(text)), 2, "{text}");
        }
    }

    #[test]
    fn a_coast_goes_with_a_start_map_and_one_that_is_no_coast_names_the_coasts() {
        let parsed = parse(&arguments("--start 30x26 --coast chalk --out a.svg"))
            .expect("a coast")
            .expect("not help");
        assert_eq!(parsed.start.map(|start| start.coast()), Some(Coast::Chalk));
        let plain = parse(&arguments("--start 30x26 --out a.svg"))
            .expect("no coast")
            .expect("not help");
        assert_eq!(plain.start.map(|start| start.coast()), Some(Coast::Dutch));
        let message = parse(&arguments("--start 30x26 --coast norway --out a.svg"))
            .err()
            .expect("no such coast");
        for name in ["dutch", "chalk", "cornish", "norway"] {
            assert!(message.contains(name), "{message}");
        }
        let message = parse(&arguments("--map a.map --coast chalk --out a.svg"))
            .err()
            .expect("a coast with a map");
        assert!(message.contains("--coast goes with"), "{message}");
    }

    #[test]
    fn exactly_one_of_map_pick_and_start_is_given() {
        for text in [
            "--start 30x26 --pick pasture=3 --out a.svg",
            "--start 30x26 --map a.map --out a.svg",
            "--out a.svg",
        ] {
            let message = parse(&arguments(text)).err().expect(text);
            assert!(message.contains("exactly one"), "{text}: {message}");
        }
    }

    #[test]
    fn the_options_of_picking_are_an_argument_error_with_a_start_map() {
        for text in [
            "--start 30x26 --out a.svg --raise 2",
            "--start 30x26 --out a.svg --lower 1",
            "--start 30x26 --out a.svg --patches mixed",
        ] {
            let message = parse(&arguments(text)).err().expect(text);
            assert!(message.contains("a start map"), "{text}: {message}");
            assert_eq!(main(&arguments(text)), 2, "{text}");
        }
    }

    #[test]
    fn a_map_out_writes_the_map_as_text_for_every_source_and_draws_nothing() {
        let directory = std::env::temp_dir();
        let identity = std::process::id();
        let started = directory.join(format!("atrium-tiles-cli-{identity}-started.map"));
        let picked = directory.join(format!("atrium-tiles-cli-{identity}-picked.map"));
        let copied = directory.join(format!("atrium-tiles-cli-{identity}-copied.map"));
        let text_of = |path: &std::path::Path| path.to_string_lossy().into_owned();
        let codes = [
            main(&[
                "--start".to_owned(),
                "20x16".to_owned(),
                "--seed".to_owned(),
                "3".to_owned(),
                "--out".to_owned(),
                text_of(&started),
            ]),
            main(&[
                "--pick".to_owned(),
                "pasture=3,wood=2".to_owned(),
                "--out".to_owned(),
                text_of(&picked),
            ]),
        ];
        // The start map read back with --map and written again is the same text.
        let copy_code = main(&[
            "--map".to_owned(),
            text_of(&started),
            "--out".to_owned(),
            text_of(&copied),
        ]);
        let started_text = std::fs::read_to_string(&started).unwrap_or_default();
        let picked_text = std::fs::read_to_string(&picked).unwrap_or_default();
        let copied_text = std::fs::read_to_string(&copied).unwrap_or_default();
        for path in [&started, &picked, &copied] {
            let _ = std::fs::remove_file(path);
        }
        assert_eq!(codes, [0, 0]);
        assert_eq!(copy_code, 0);
        assert!(!started_text.contains("<svg"));
        assert_eq!(
            TileMap::parse(&started_text)
                .expect("reads back")
                .to_string(),
            started_text
        );
        assert_eq!(
            TileMap::started(&Start::new(20, 16).expect("a size"), 3).to_string(),
            started_text
        );
        assert!(TileMap::parse(&picked_text).is_ok());
        assert_eq!(copied_text, started_text);
    }

    #[test]
    fn a_view_with_a_map_out_is_an_argument_error_and_the_usage_describes_start_and_map() {
        let message = parse(&arguments("--start 30x26 --out a.map --view top"))
            .err()
            .expect("a map has no view");
        assert!(message.contains(".map"), "{message}");
        for wanted in ["--start <columns>x<rows>", "--start <c>x<r>", "file.map"] {
            assert!(USAGE.contains(wanted), "{wanted}");
        }
    }

    #[test]
    fn code_is_a_fourth_source_and_exactly_one_of_the_four_is_given() {
        let parsed = parse(&arguments("--code 27ht6-w009j-j --out a.svg"))
            .expect("a code")
            .expect("not help");
        assert_eq!(parsed.code.as_deref(), Some("27ht6-w009j-j"));
        assert!(parsed.map.is_none() && parsed.start.is_none() && parsed.picks.is_none());
        for text in [
            "--code abc --map a.map --out a.svg",
            "--code abc --start 30x26 --out a.svg",
            "--code abc --pick pasture=3 --out a.svg",
            "--code --out a.svg",
        ] {
            assert!(parse(&arguments(text)).is_err(), "{text}");
        }
        let message = parse(&arguments("--code abc --start 30x26 --out a.svg"))
            .err()
            .unwrap();
        assert!(message.contains("exactly one"), "{message}");
        for text in [
            "--code abc --out a.svg --raise 2",
            "--code abc --out a.svg --lower 1",
            "--code abc --out a.svg --patches mixed",
        ] {
            let message = parse(&arguments(text)).err().expect(text);
            assert!(message.contains("a share code"), "{text}: {message}");
        }
    }

    #[test]
    fn share_takes_a_size_and_goes_with_map_only() {
        let parsed = parse(&arguments(
            "--map a.map --share 30x26 --out a.map --seed 11",
        ))
        .expect("a good size")
        .expect("not help");
        assert_eq!(parsed.seed, 11);
        assert_eq!(parsed.share.map(|(_, size)| size).as_deref(), Some("30x26"));
        for text in [
            "--start 30x26 --share 30x26 --out a.svg",
            "--pick pasture=3 --share 30x26 --out a.svg",
            "--code abc --share 30x26 --out a.svg",
        ] {
            let message = parse(&arguments(text)).err().expect(text);
            assert!(
                message.contains("--share goes with --map"),
                "{text}: {message}"
            );
            assert_eq!(main(&arguments(text)), 2, "{text}");
        }
        for text in [
            "--map a.map --share 30 --out a.svg",
            "--map a.map --share 19x16 --out a.svg",
            "--map a.map --share --out a.svg",
        ] {
            let message = parse(&arguments(text)).err().expect(text);
            assert!(message.contains("--share"), "{text}: {message}");
            assert_eq!(main(&arguments(text)), 2, "{text}");
        }
        for wanted in [
            "--code <code>",
            "--share <c>x<r>",
            "--share <columns>x<rows>",
        ] {
            assert!(USAGE.contains(wanted), "{wanted}");
        }
    }

    #[test]
    fn a_code_writes_the_map_it_stands_for_and_a_bad_code_is_an_error_that_exits_with_1() {
        let directory = std::env::temp_dir();
        let identity = std::process::id();
        let written = directory.join(format!("atrium-tiles-cli-{identity}-code.map"));
        let crafted_file = directory.join(format!("atrium-tiles-cli-{identity}-crafted.map"));
        let reshared = directory.join(format!("atrium-tiles-cli-{identity}-reshared.map"));
        let text_of = |path: &std::path::Path| path.to_string_lossy().into_owned();
        // The start map with a tile changed, shared, and written from its code.
        let start = Start::new(20, 16).expect("a size");
        let mut text = TileMap::started(&start, 5).to_string();
        text = text.replacen("sa", "wo", 1);
        let crafted = TileMap::parse(&text).expect("a map");
        let code = crafted.shared(&start, 5);
        let code_result = main(&[
            "--code".to_owned(),
            code.to_uppercase(),
            "--out".to_owned(),
            text_of(&written),
        ]);
        let written_text = std::fs::read_to_string(&written).unwrap_or_default();
        // The same map shared from a file, with `--share`, and written again.
        std::fs::write(&crafted_file, crafted.to_string()).expect("a temporary file");
        let share_result = main(&[
            "--map".to_owned(),
            text_of(&crafted_file),
            "--share".to_owned(),
            "20x16".to_owned(),
            "--seed".to_owned(),
            "5".to_owned(),
            "--out".to_owned(),
            text_of(&reshared),
        ]);
        let reshared_text = std::fs::read_to_string(&reshared).unwrap_or_default();
        for path in [&written, &crafted_file, &reshared] {
            let _ = std::fs::remove_file(path);
        }
        assert_eq!(code_result, 0);
        assert_eq!(written_text, crafted.to_string());
        assert_eq!(share_result, 0);
        assert_eq!(reshared_text, crafted.to_string());
        for bad in ["", "27ht6-w009j", "27ht6-w009j-k", "!!!"] {
            assert_eq!(
                main(&[
                    "--code".to_owned(),
                    bad.to_owned(),
                    "--out".to_owned(),
                    "a.map".to_owned()
                ]),
                1,
                "{bad:?}"
            );
        }
    }
}
