//! `atrium-cli tiles heights`: the real ground height of each tile of a map, from the AHN ground model.
//!
//! Three steps, each a function of its inputs and none of them knowing the others:
//!
//! 1. `fit`: where the map lies on the Dutch grid (RD). A map read off a picture has no coordinates, so
//!    the shift is found by the agreement of the data's land mask with the map's tiles (land tiles that
//!    have data, sea tiles that have none). The command stops below `LEAST_AGREEMENT` on either, as
//!    `judge` counts it: land the sheets do not reach is not counted (it gets no number), and a sea tile
//!    with data beside a land tile is the picture's coast one tile off, not a wrong fit.
//! 2. `tally`: every pixel with data goes to the hexagon it lies in (`Place::at`, the layout's own
//!    hexagons), and a tile's height is the mean of its pixels, none when under half of its area has data.
//! 3. The numbers are written as `height <row> <column> <metres>` lines after the rows of the map file,
//!    the rest of the file untouched.

use std::collections::HashMap;
use std::path::PathBuf;

use atrium_tiles::{Place, TileKind, TileMap};

use super::ahn::{self, Sheet};

pub(super) const USAGE: &str = "\
usage: atrium-cli tiles heights --ahn <folder> --map <file> [--tile-metres <metres>] [--at <east,north>] [--out <file>]

  --ahn <folder>           the folder of the AHN ground model sheets, M5_<SHEET>.TIF (5 m, uncompressed
                           float32 GeoTIFF, RD New; the page to fetch them from is in
                           docs/texel-real-heights-plan.md)
  --map <file>             a map of tiles whose rows are read off a picture of the land
  --tile-metres <metres>   how long a tile is in the world, centre to centre (default 150)
  --at <east,north>        where the centre of row 0, column 0 lies in RD metres: the search for the shift is
                           skipped and the agreement is counted there. A map made by `tiles landuse` says it
                           in its second line and needs no --at. Without either the shift is searched, which
                           finds the shift of a map read off a picture but can settle in a wrong place on a
                           long thin island (Schiermonnikoog, 1.3 km off)
  --out <file>             where to write the map with its `height` lines (default: --map itself, its
                           rows and comments as they are; the lines of the tiles it measures are replaced
                           and the lines of any other tile kept)

Finds where the map lies on the Dutch grid, prints how well the data's land agrees with the map's land
and sea, and gives each land tile the mean height of the data inside it. It refuses to write when the
agreement is under 90 % for either land or sea.
";

/// The agreement of the map with the data under which the command stops, for land and for sea each.
pub(super) const LEAST_AGREEMENT: f64 = 0.9;

/// A sea tile whose data has a mean under this many metres above NAP is a drying flat, not land: the Wadden
/// Sea's high water is about 1 m above NAP, and a tile under it is the sea's bed at high water, which the
/// model's sea is (AHN measured it at low tide). Where a map shows the sea over such ground the data and
/// the map agree.
const FLATS_UNDER_NAP: f64 = 1.0;

/// The side of the cells of the mask the shift is searched on, in metres.
const CELL: f64 = 25.0;
/// How far from the best shift of the coarse search the fine one looks, and its step, in metres.
const FINE_REACH: f64 = 150.0;
const FINE_STEP: f64 = 15.0;
const COARSE_STEP: f64 = 100.0;
/// How far past the data's box the map's frame may lie in the search, in metres.
const SEARCH_MARGIN: f64 = 3000.0;

struct Arguments {
    ahn: PathBuf,
    map: PathBuf,
    tile_metres: f64,
    at: Option<(f64, f64)>,
    out: Option<PathBuf>,
}

fn parse(arguments: &[String]) -> Result<Option<Arguments>, String> {
    let (mut ahn, mut map, mut out, mut tile_metres, mut at) = (None, None, None, 150.0, None);
    let mut words = arguments.iter();
    while let Some(word) = words.next() {
        let mut value = |name: &str| {
            words
                .next()
                .cloned()
                .ok_or_else(|| format!("{name} needs a value"))
        };
        match word.as_str() {
            "--help" | "-h" => return Ok(None),
            "--ahn" => ahn = Some(PathBuf::from(value("--ahn")?)),
            "--map" => map = Some(PathBuf::from(value("--map")?)),
            "--out" => out = Some(PathBuf::from(value("--out")?)),
            "--at" => {
                let numbers: Vec<f64> = value("--at")?
                    .split(',')
                    .map(|number| number.trim().parse::<f64>())
                    .collect::<Result<_, _>>()
                    .map_err(|_| "--at takes east,north in RD metres")?;
                at = match numbers[..] {
                    [east, north] => Some((east, north)),
                    _ => return Err("--at takes east,north in RD metres".into()),
                };
            }
            "--tile-metres" => {
                tile_metres = value("--tile-metres")?
                    .parse()
                    .ok()
                    .filter(|metres: &f64| metres.is_finite() && *metres > 0.0)
                    .ok_or("--tile-metres takes a number of metres above 0")?;
            }
            other => return Err(format!("unknown argument `{other}`")),
        }
    }
    Ok(Some(Arguments {
        ahn: ahn.ok_or("--ahn <folder> is required")?,
        map: map.ok_or("--map <file> is required")?,
        tile_metres,
        at,
        out,
    }))
}

pub(super) fn main(arguments: &[String]) -> i32 {
    let arguments = match parse(arguments) {
        Ok(Some(arguments)) => arguments,
        Ok(None) => {
            print!("{USAGE}");
            return 0;
        }
        Err(message) => {
            eprintln!("atrium-cli tiles heights: {message}\n\n{USAGE}");
            return 2;
        }
    };
    match run(&arguments) {
        Ok(()) => 0,
        Err(message) => {
            eprintln!("atrium-cli tiles heights: {message}");
            1
        }
    }
}

fn run(arguments: &Arguments) -> Result<(), String> {
    let text = std::fs::read_to_string(&arguments.map)
        .map_err(|error| format!("cannot read {}: {error}", arguments.map.display()))?;
    // Where each tile is written, whatever the text moves to: the lines name rows and columns of the text.
    let map = TileMap::parse_where_written(&text)
        .map_err(|error| format!("{}: {error}", arguments.map.display()))?;
    let tiles: Vec<(Place, Class)> = map
        .places()
        .map(|(place, kind)| (place, Class::of(kind)))
        .collect();
    let given = arguments.at.or_else(|| frame_of_header(&text));
    let sheets = ahn::read_folder(&arguments.ahn)?;
    println!(
        "# {} sheets, {} tiles of {} m",
        sheets.len(),
        tiles.len(),
        arguments.tile_metres
    );
    let mask = Mask::of(&sheets);
    let fit = fit(&mask, &tiles, arguments.tile_metres, given);
    println!("{}", fit.report());
    let frame = Frame::new(fit.east, fit.north, arguments.tile_metres);
    let tallies = tally(&sheets, &frame);
    let verdict = judge(&tiles, &tallies, &frame, &mask, sheets[0].pixel);
    println!("{}", verdict.report());
    if verdict.land < LEAST_AGREEMENT || verdict.sea < LEAST_AGREEMENT {
        return Err(format!(
            "the map and the data agree on {:.1} % of the land and {:.1} % of the sea: under {:.0} % on one, so no heights are written (is --tile-metres right?)",
            100.0 * verdict.land,
            100.0 * verdict.sea,
            100.0 * LEAST_AGREEMENT
        ));
    }
    let kinds: HashMap<Place, TileKind> = map.places().collect();
    let heights = heights_of(&tallies, &kinds, &frame, sheets[0].pixel);
    println!("{}", table(&heights, &kinds, &frame));
    let lines: Vec<(Place, f64)> = heights
        .iter()
        .map(|(place, height)| (*place, height.metres))
        .collect();
    let written = TileMap::set_height_lines(&text, &lines).map_err(|error| error.to_string())?;
    let out = arguments.out.as_ref().unwrap_or(&arguments.map);
    std::fs::write(out, written)
        .map_err(|error| format!("cannot write {}: {error}", out.display()))?;
    println!(
        "# wrote {} height lines into {}",
        lines.len(),
        out.display()
    );
    Ok(())
}

/// Where a map made by `tiles landuse` says its row 0, column 0 lies in RD metres.
pub(super) fn frame_of_header(text: &str) -> Option<(f64, f64)> {
    let line = text
        .lines()
        .find_map(|line| line.strip_prefix(super::landuse::FRAME_COMMENT))?;
    let (east, rest) = line.split_once(',')?;
    let north: String = rest
        .chars()
        .take_while(|character| character.is_ascii_digit() || *character == '.')
        .collect();
    Some((east.parse().ok()?, north.parse().ok()?))
}

/// What a tile is to the fit: land has data, the sea has none, other water (a lake, a canal) is no evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Class {
    Land,
    Sea,
    OtherWater,
}

impl Class {
    pub(super) fn of(kind: TileKind) -> Class {
        if kind.is_sea() {
            Class::Sea
        } else if kind.is_water() {
            Class::OtherWater
        } else {
            Class::Land
        }
    }
}

/// How far a map's frame is from the Dutch grid, and the length of a tile in the world: a place's centre in
/// the layout's metres times `scale` is its offset in the world's, and the frame's origin is the centre of
/// the place at row 0, column 0.
#[derive(Debug, Clone, Copy)]
pub(super) struct Frame {
    /// The RD coordinates of the centre of the place at row 0, column 0.
    pub(super) east: f64,
    pub(super) north: f64,
    pub(super) tile_metres: f64,
    /// World metres for a metre of the layout's grid.
    scale: f64,
}

impl Frame {
    pub(super) fn new(east: f64, north: f64, tile_metres: f64) -> Frame {
        let (first, _) = Place::new(0, 0).centre();
        let (second, _) = Place::new(0, 1).centre();
        Frame {
            east,
            north,
            tile_metres,
            scale: tile_metres / (second - first),
        }
    }

    /// The place whose hexagon holds the RD point.
    pub(super) fn place_at(&self, x: f64, y: f64) -> Place {
        Place::at((x - self.east) / self.scale, (y - self.north) / self.scale)
    }

    /// The RD point of the centre of `place`.
    pub(super) fn centre_of(&self, place: Place) -> (f64, f64) {
        let (east, north) = place.centre();
        (
            self.east + east * self.scale,
            self.north + north * self.scale,
        )
    }

    /// The world's metres from a tile's centre to a corner.
    fn radius(&self) -> f64 {
        self.tile_metres / 3.0_f64.sqrt()
    }

    /// The area of a tile in square metres.
    fn area(&self) -> f64 {
        self.tile_metres * 1.5 * self.radius()
    }
}

/// The share of each `CELL` square of the data's box that has data, from 0 to 1.
pub(super) struct Mask {
    west: f64,
    north: f64,
    columns: usize,
    rows: usize,
    share: Vec<f32>,
    /// Whether any sheet has a pixel in the cell.
    reached: Vec<bool>,
}

impl Mask {
    pub(super) fn of(sheets: &[Sheet]) -> Mask {
        let west = sheets
            .iter()
            .map(|sheet| sheet.west)
            .fold(f64::MAX, f64::min);
        let north = sheets
            .iter()
            .map(|sheet| sheet.north)
            .fold(f64::MIN, f64::max);
        let east = sheets
            .iter()
            .map(|sheet| sheet.west + sheet.width as f64 * sheet.pixel)
            .fold(f64::MIN, f64::max);
        let south = sheets
            .iter()
            .map(|sheet| sheet.north - sheet.height as f64 * sheet.pixel)
            .fold(f64::MAX, f64::min);
        let columns = ((east - west) / CELL).ceil() as usize;
        let rows = ((north - south) / CELL).ceil() as usize;
        let mut valid = vec![0_u32; columns * rows];
        let mut pixels = vec![0_u32; columns * rows];
        for sheet in sheets {
            // a pixel is counted by the cell its centre is in, whether it has data or not
            for row in 0..sheet.height {
                let y = sheet.north - (row as f64 + 0.5) * sheet.pixel;
                let cell_row = ((north - y) / CELL) as usize;
                for column in 0..sheet.width {
                    let x = sheet.west + (column as f64 + 0.5) * sheet.pixel;
                    let cell = cell_row.min(rows - 1) * columns
                        + (((x - west) / CELL) as usize).min(columns - 1);
                    pixels[cell] += 1;
                    if !sheet.heights[row * sheet.width + column].is_nan() {
                        valid[cell] += 1;
                    }
                }
            }
        }
        Mask {
            west,
            north,
            columns,
            rows,
            share: valid
                .iter()
                .zip(&pixels)
                .map(|(valid, pixels)| *valid as f32 / (*pixels).max(1) as f32)
                .collect(),
            reached: pixels.iter().map(|pixels| *pixels > 0).collect(),
        }
    }

    /// Whether a sheet reaches the RD point.
    fn reaches(&self, x: f64, y: f64) -> bool {
        let (column, row) = ((x - self.west) / CELL, (self.north - y) / CELL);
        column >= 0.0
            && row >= 0.0
            && column < self.columns as f64
            && row < self.rows as f64
            && self.reached[row as usize * self.columns + column as usize]
    }

    /// The share of data in the cell the RD point is in; 0 off the data's box, where there is none.
    fn at(&self, x: f64, y: f64) -> f32 {
        let (column, row) = ((x - self.west) / CELL, (self.north - y) / CELL);
        if column < 0.0 || row < 0.0 || column >= self.columns as f64 || row >= self.rows as f64 {
            return 0.0;
        }
        self.share[row as usize * self.columns + column as usize]
    }
}

/// Where the map lies and how well the data agrees with it there.
#[derive(Debug, Clone, Copy)]
pub(super) struct Fit {
    pub(super) east: f64,
    pub(super) north: f64,
    /// The share of the land tiles that have data (at least half of their ground).
    pub(super) land: f64,
    /// The share of the sea tiles that have none.
    pub(super) sea: f64,
    land_tiles: usize,
    sea_tiles: usize,
    /// The shares of data over land and of none over sea, not cut at a half, as the sum of both means:
    /// what the search maximises, so that shifts that agree on the same tiles are told apart.
    score: f64,
}

impl Fit {
    fn report(&self) -> String {
        format!(
            "# fit: the centre of row 0, column 0 lies at RD ({:.0}, {:.0}); land tiles with data {:.1} % of {}, sea tiles without {:.1} % of {}",
            self.east,
            self.north,
            100.0 * self.land,
            self.land_tiles,
            100.0 * self.sea,
            self.sea_tiles
        )
    }
}

/// The agreement of `tiles` with `mask` when the frame's origin is at (`east`, `north`): the tiles are
/// sampled at their centre and halfway to their six corners, which is the half of a tile's ground in the
/// cell mask's resolution.
fn agreement(mask: &Mask, offsets: &[(Class, [(f64, f64); 7])], east: f64, north: f64) -> Fit {
    let (mut land, mut land_with, mut sea, mut sea_without) = (0, 0, 0, 0);
    let (mut land_share, mut sea_share) = (0.0_f64, 0.0_f64);
    for (class, points) in offsets {
        if *class == Class::OtherWater {
            continue;
        }
        let share: f32 = points
            .iter()
            .map(|(x, y)| mask.at(east + x, north + y))
            .sum::<f32>()
            / points.len() as f32;
        match class {
            Class::Land => {
                land += 1;
                land_share += f64::from(share);
                land_with += usize::from(share >= 0.5);
            }
            Class::Sea => {
                sea += 1;
                sea_share += 1.0 - f64::from(share);
                sea_without += usize::from(share < 0.5);
            }
            Class::OtherWater => {}
        }
    }
    Fit {
        east,
        north,
        land: land_with as f64 / land.max(1) as f64,
        sea: sea_without as f64 / sea.max(1) as f64,
        land_tiles: land,
        sea_tiles: sea,
        score: land_share / land.max(1) as f64 + sea_share / sea.max(1) as f64,
    }
}

/// Where the map's frame lies: the shift with the most land that has data and sea that has none, searched
/// coarsely over the whole data and then finely round the best.
/// With `at` the frame is given and only its agreement is counted.
pub(super) fn fit(
    mask: &Mask,
    tiles: &[(Place, Class)],
    tile_metres: f64,
    at: Option<(f64, f64)>,
) -> Fit {
    let frame = Frame::new(0.0, 0.0, tile_metres);
    let radius = frame.radius();
    let offsets: Vec<(Class, [(f64, f64); 7])> = tiles
        .iter()
        .map(|(place, class)| {
            let (x, y) = frame.centre_of(*place);
            let mut points = [(x, y); 7];
            for (corner, point) in points.iter_mut().skip(1).enumerate() {
                let angle = (corner as f64) * std::f64::consts::FRAC_PI_3;
                *point = (
                    x + 0.5 * radius * angle.cos(),
                    y + 0.5 * radius * angle.sin(),
                );
            }
            (*class, points)
        })
        .collect();
    if let Some((east, north)) = at {
        return agreement(mask, &offsets, east, north);
    }
    let (mut first, mut last) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
    for (_, points) in &offsets {
        first = (first.0.min(points[0].0), first.1.min(points[0].1));
        last = (last.0.max(points[0].0), last.1.max(points[0].1));
    }
    let data_east = mask.west + mask.columns as f64 * CELL;
    let data_south = mask.north - mask.rows as f64 * CELL;
    // the frame's origin is placed so that the map's box lies in the data's box, give or take the margin
    let east_range = (
        mask.west - first.0 - SEARCH_MARGIN,
        data_east - last.0 + SEARCH_MARGIN,
    );
    let north_range = (
        data_south - first.1 - SEARCH_MARGIN,
        mask.north - last.1 + SEARCH_MARGIN,
    );
    let coarse = best_in(mask, &offsets, east_range, north_range, COARSE_STEP);
    best_in(
        mask,
        &offsets,
        (coarse.east - FINE_REACH, coarse.east + FINE_REACH),
        (coarse.north - FINE_REACH, coarse.north + FINE_REACH),
        FINE_STEP,
    )
}

/// The best fit over the shifts of a box, `step` metres apart.
fn best_in(
    mask: &Mask,
    offsets: &[(Class, [(f64, f64); 7])],
    east_range: (f64, f64),
    north_range: (f64, f64),
    step: f64,
) -> Fit {
    let mut best: Option<Fit> = None;
    let mut east = east_range.0;
    while east <= east_range.1 {
        let mut north = north_range.0;
        while north <= north_range.1 {
            let candidate = agreement(mask, offsets, east, north);
            if best.is_none_or(|best| candidate.score > best.score) {
                best = Some(candidate);
            }
            north += step;
        }
        east += step;
    }
    best.expect("a search range holds a shift")
}

/// What the data says of the map at the fitted frame, tile by exact tile: the numbers the command stops on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Verdict {
    /// The share of the land tiles the sheets reach that have data over at least half of their ground.
    pub(super) land: f64,
    /// The share of the sea tiles the sheets reach that have none, or have some but lie beside a land tile.
    pub(super) sea: f64,
    land_tiles: usize,
    land_without: usize,
    land_not_reached: usize,
    sea_tiles: usize,
    sea_with_data_beside_land: usize,
    /// Sea tiles with data whose mean is under `FLATS_UNDER_NAP`: drying flats, the sea's bed at high water.
    sea_flats: usize,
    sea_with_data_far: usize,
}

impl Verdict {
    fn report(&self) -> String {
        format!(
            "# agreement: land {:.1} % of {} tiles the sheets reach ({} without data; {} more lie off the sheets and get no number); sea {:.1} % of {} tiles ({} with data beside land, one tile of the picture's coast; {} drying flats, data under {FLATS_UNDER_NAP} m; {} with data further out)",
            100.0 * self.land,
            self.land_tiles,
            self.land_without,
            self.land_not_reached,
            100.0 * self.sea,
            self.sea_tiles,
            self.sea_with_data_beside_land,
            self.sea_flats,
            self.sea_with_data_far
        )
    }
}

/// How well the data agrees with the map at `frame`. A map read off a picture has its coast up to a tile from
/// the true one: a sea tile with data next to a land tile agrees, and so does one over a drying flat. And the sheets may not reach all
/// of the island: tiles off them are left out, and the number of them is said.
pub(super) fn judge(
    tiles: &[(Place, Class)],
    tallies: &HashMap<Place, Tally>,
    frame: &Frame,
    mask: &Mask,
    pixel: f64,
) -> Verdict {
    let whole = frame.area() / (pixel * pixel);
    let has_data = |place: &Place| {
        tallies
            .get(place)
            .is_some_and(|tally| f64::from(tally.count) * 2.0 >= whole)
    };
    let land_centres: Vec<(f64, f64)> = tiles
        .iter()
        .filter(|(_, class)| *class == Class::Land)
        .map(|(place, _)| frame.centre_of(*place))
        .collect();
    let beside = frame.tile_metres * 1.1;
    let mut verdict = Verdict {
        land: 0.0,
        sea: 0.0,
        land_tiles: 0,
        land_without: 0,
        land_not_reached: 0,
        sea_tiles: 0,
        sea_with_data_beside_land: 0,
        sea_flats: 0,
        sea_with_data_far: 0,
    };
    for (place, class) in tiles {
        let (x, y) = frame.centre_of(*place);
        match class {
            Class::OtherWater => {}
            _ if !mask.reaches(x, y) => {
                verdict.land_not_reached += usize::from(*class == Class::Land)
            }
            Class::Land => {
                verdict.land_tiles += 1;
                verdict.land_without += usize::from(!has_data(place));
            }
            Class::Sea => {
                verdict.sea_tiles += 1;
                if has_data(place) {
                    let near = land_centres
                        .iter()
                        .any(|(east, north)| (east - x).hypot(north - y) <= beside);
                    let flats = tallies
                        .get(place)
                        .is_some_and(|tally| tally.sum / f64::from(tally.count) < FLATS_UNDER_NAP);
                    if near {
                        verdict.sea_with_data_beside_land += 1;
                    } else if flats {
                        verdict.sea_flats += 1;
                    } else {
                        verdict.sea_with_data_far += 1;
                    }
                }
            }
        }
    }
    verdict.land = 1.0 - verdict.land_without as f64 / verdict.land_tiles.max(1) as f64;
    verdict.sea = 1.0 - verdict.sea_with_data_far as f64 / verdict.sea_tiles.max(1) as f64;
    verdict
}

/// The sum and count of the pixels with data inside one hexagon.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Tally {
    pub(super) sum: f64,
    pub(super) count: u32,
}

/// Every pixel with data of `sheets` in the hexagon it lies in.
pub(super) fn tally(sheets: &[Sheet], frame: &Frame) -> HashMap<Place, Tally> {
    let mut tallies: HashMap<Place, Tally> = HashMap::new();
    for sheet in sheets {
        sheet.each_valid(|x, y, height| {
            let tally = tallies.entry(frame.place_at(x, y)).or_default();
            tally.sum += f64::from(height);
            tally.count += 1;
        });
    }
    tallies
}

/// What a tile is given: the mean of the data in it, and the same before the water's level cut it at 0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct TileHeight {
    /// Metres above the water, from 0: NAP 0 is the water and nothing stands below it.
    pub(super) metres: f64,
    /// The mean as the data has it, which is below 0 on land under the sea.
    pub(super) mean: f64,
}

/// The height of each land tile that has data over at least half of its area: the mean of its pixels,
/// at least 0.
pub(super) fn heights_of(
    tallies: &HashMap<Place, Tally>,
    kinds: &HashMap<Place, TileKind>,
    frame: &Frame,
    pixel: f64,
) -> Vec<(Place, TileHeight)> {
    let whole = frame.area() / (pixel * pixel);
    let mut heights: Vec<(Place, TileHeight)> = tallies
        .iter()
        .filter(|(place, tally)| {
            kinds.get(place).is_some_and(|kind| !kind.is_water())
                && f64::from(tally.count) * 2.0 >= whole
        })
        .map(|(place, tally)| {
            let mean = tally.sum / f64::from(tally.count);
            (
                *place,
                TileHeight {
                    metres: mean.max(0.0),
                    mean,
                },
            )
        })
        .collect();
    heights.sort_by_key(|(place, _)| (place.row(), place.column()));
    heights
}

/// The text of what was found, for a person to read before any picture: the highest tiles, and for each
/// kind how many tiles have a number and how they stand.
pub(super) fn table(
    heights: &[(Place, TileHeight)],
    kinds: &HashMap<Place, TileKind>,
    frame: &Frame,
) -> String {
    let mut text = String::new();
    let mut highest: Vec<&(Place, TileHeight)> = heights.iter().collect();
    highest.sort_by(|first, second| second.1.metres.total_cmp(&first.1.metres));
    text.push_str("# the 20 highest tiles: row column kind metres RD-east RD-north\n");
    for (place, height) in highest.iter().take(20) {
        let (east, north) = frame.centre_of(*place);
        text.push_str(&format!(
            "#   {:4} {:3} {:3} {:6.2}  {:.0} {:.0}\n",
            place.row(),
            place.column(),
            kinds[place].name(),
            height.metres,
            east,
            north
        ));
    }
    let numbered: HashMap<Place, TileHeight> = heights.iter().copied().collect();
    let land = kinds.values().filter(|kind| !kind.is_water()).count();
    text.push_str(&format!(
        "# land tiles with a number: {} of {} ({:.1} %); water tiles with a number: 0\n",
        numbered.len(),
        land,
        100.0 * numbered.len() as f64 / land.max(1) as f64
    ));
    text.push_str(
        "# by kind: land tiles, with a number, cut at 0 (mean under 0), under 0.5 m, mean m, highest m\n",
    );
    for kind in TileKind::ALL.into_iter().filter(|kind| !kind.is_water()) {
        let places: Vec<&Place> = kinds
            .iter()
            .filter(|(_, held)| **held == kind)
            .map(|(place, _)| place)
            .collect();
        if places.is_empty() {
            continue;
        }
        let with: Vec<&TileHeight> = places
            .iter()
            .filter_map(|place| numbered.get(place))
            .collect();
        let cut = with.iter().filter(|height| height.mean < 0.0).count();
        let low = with.iter().filter(|height| height.metres < 0.5).count();
        let mean = with.iter().map(|height| height.metres).sum::<f64>() / with.len().max(1) as f64;
        let highest = with.iter().map(|height| height.metres).fold(0.0, f64::max);
        text.push_str(&format!(
            "#   {:9} {:5} {:5} {:5} {:5} {:6.2} {:6.2}\n",
            kind.name(),
            places.len(),
            with.len(),
            cut,
            low,
            mean,
            highest
        ));
    }
    text.trim_end().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sheet of `columns` by `rows` pixels of 5 m whose north-west corner is at RD (`west`, `north`).
    fn sheet(
        west: f64,
        north: f64,
        columns: usize,
        rows: usize,
        height: impl Fn(usize, usize) -> f32,
    ) -> Sheet {
        Sheet {
            west,
            north,
            pixel: 5.0,
            width: columns,
            height: rows,
            heights: (0..rows)
                .flat_map(|row| (0..columns).map(move |column| (row, column)))
                .map(|(row, column)| height(row, column))
                .collect(),
        }
    }

    #[test]
    fn a_pixel_goes_to_the_hexagon_it_is_in_and_a_tile_height_is_the_mean_of_its_pixels() {
        let frame = Frame::new(1000.0, 2000.0, 150.0);
        // one tile's centre, and a sheet of 10 m pixels... of 5 m, a 50 m square round it: all inside
        let (centre_x, centre_y) = frame.centre_of(Place::new(3, 4));
        let around = sheet(centre_x - 25.0, centre_y + 25.0, 10, 10, |row, _| {
            if row < 5 {
                2.0
            } else {
                6.0
            }
        });
        let tallies = tally(std::slice::from_ref(&around), &frame);
        assert_eq!(tallies.len(), 1);
        assert_eq!(
            tallies[&Place::new(3, 4)],
            Tally {
                sum: 400.0,
                count: 100
            }
        );
        // a tile with under half of its ground in the data has none
        let kinds: HashMap<Place, TileKind> =
            HashMap::from([(Place::new(3, 4), TileKind::Pasture)]);
        assert!(heights_of(&tallies, &kinds, &frame, 5.0).is_empty());
    }

    #[test]
    fn a_tile_with_most_of_its_ground_in_the_data_has_the_mean_cut_at_the_water() {
        let frame = Frame::new(0.0, 0.0, 150.0);
        let (centre_x, centre_y) = frame.centre_of(Place::new(0, 0));
        // 150 m square round the centre: more than the hexagon's half, the hexagon's whole except corners
        let big = sheet(centre_x - 75.0, centre_y + 75.0, 30, 30, |_, column| {
            if column < 20 {
                -1.0
            } else {
                0.5
            }
        });
        let tallies = tally(std::slice::from_ref(&big), &frame);
        let kinds: HashMap<Place, TileKind> = HashMap::from([
            (Place::new(0, 0), TileKind::Crop),
            (Place::new(0, 1), TileKind::Sea),
        ]);
        let heights = heights_of(&tallies, &kinds, &frame, 5.0);
        assert_eq!(
            heights.len(),
            1,
            "the neighbour is sea, which has no number"
        );
        let (place, height) = heights[0];
        assert_eq!(place, Place::new(0, 0));
        assert!(height.mean < 0.0 && height.metres == 0.0, "{height:?}");
        // the same with the data above the water: the mean is the number
        let above = sheet(centre_x - 75.0, centre_y + 75.0, 30, 30, |_, column| {
            if column < 15 {
                3.0
            } else {
                5.0
            }
        });
        let heights = heights_of(
            &tally(std::slice::from_ref(&above), &frame),
            &kinds,
            &frame,
            5.0,
        );
        assert!((heights[0].1.metres - 4.0).abs() < 0.2, "{heights:?}");
    }

    #[test]
    fn the_fit_finds_a_shift_of_a_made_up_island_and_stays_under_the_least_agreement_for_a_wrong_scale(
    ) {
        // an island of 4 x 4 land tiles and a ring of sea, as data: land has data in the hexagons' area
        let truth = Frame::new(5000.0, 7000.0, 150.0);
        let land: Vec<Place> = (0..4)
            .flat_map(|row| (0..4).map(move |column| Place::new(row + 2, column + 2)))
            .collect();
        let mut tiles = Vec::new();
        for row in 0..8 {
            for column in 0..8 {
                let place = Place::new(row, column);
                tiles.push((
                    place,
                    if land.contains(&place) {
                        Class::Land
                    } else {
                        Class::Sea
                    },
                ));
            }
        }
        let (west, north, size) = (3000.0, 8500.0, 3500);
        let data = sheet(west, north, size / 5, size / 5, |row, column| {
            let (x, y) = (
                west + (column as f64 + 0.5) * 5.0,
                north - (row as f64 + 0.5) * 5.0,
            );
            if land.contains(&truth.place_at(x, y)) {
                2.0
            } else {
                f32::NAN
            }
        });
        let mask = Mask::of(std::slice::from_ref(&data));
        let found = fit(&mask, &tiles, 150.0, None);
        assert!(found.land > 0.99 && found.sea > 0.99, "{}", found.report());
        // A frame that is given is not searched for: it is where it was said to be, with its agreement.
        let given = fit(&mask, &tiles, 150.0, Some((truth.east, truth.north)));
        assert_eq!((given.east, given.north), (truth.east, truth.north));
        assert!(given.land > 0.99 && given.sea > 0.99, "{}", given.report());
        assert!(
            (found.east - truth.east).abs() <= 2.0 * FINE_STEP
                && (found.north - truth.north).abs() <= 2.0 * FINE_STEP,
            "{}",
            found.report()
        );
        // a map whose tiles are twice as long cannot agree with it
        let wrong = fit(&mask, &tiles, 300.0, None);
        assert!(
            wrong.land < LEAST_AGREEMENT || wrong.sea < LEAST_AGREEMENT,
            "{}",
            wrong.report()
        );
    }

    #[test]
    fn the_arguments_need_a_folder_and_a_map_and_take_a_tile_length() {
        let words = |text: &str| {
            text.split_whitespace()
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        let parsed = parse(&words("--ahn sheets --map a.map")).unwrap().unwrap();
        assert_eq!((parsed.tile_metres, parsed.out), (150.0, None));
        let parsed = parse(&words(
            "--ahn sheets --map a.map --tile-metres 75 --out b.map",
        ))
        .unwrap()
        .unwrap();
        assert_eq!(parsed.tile_metres, 75.0);
        assert!(parse(&words("--map a.map")).is_err());
        assert!(parse(&words("--ahn sheets --map a.map --tile-metres 0")).is_err());
        assert!(parse(&words("--ahn sheets --map a.map --tile-metres")).is_err());
    }

    #[test]
    fn a_sea_tile_with_data_beside_land_agrees_one_further_out_does_not_and_land_off_the_sheets_is_not_counted(
    ) {
        let truth = Frame::new(5000.0, 7000.0, 150.0);
        let land: Vec<Place> = (2..6)
            .flat_map(|row| (2..6).map(move |column| Place::new(row, column)))
            .collect();
        let beside = Place::new(1, 2);
        let far = Place::new(0, 6);
        // Drying flat: data, but under the sea's high water, so the sea of the map agrees with it.
        let flat = Place::new(0, 1);
        let tiles: Vec<(Place, Class)> = (0..8)
            .flat_map(|row| (0..8).map(move |column| Place::new(row, column)))
            .map(|place| {
                (
                    place,
                    if land.contains(&place) {
                        Class::Land
                    } else {
                        Class::Sea
                    },
                )
            })
            .collect();
        // the sheet reaches from the west to the east of the island but not the south of it: the last row of land is off it
        let (west, north, size) = (3000.0, 8500.0, 3500);
        let cut_off_at = truth.centre_of(Place::new(5, 2)).1 + 60.0;
        let data = sheet(
            west,
            north,
            size / 5,
            ((north - cut_off_at) / 5.0) as usize,
            |row, column| {
                let (x, y) = (
                    west + (column as f64 + 0.5) * 5.0,
                    north - (row as f64 + 0.5) * 5.0,
                );
                let place = truth.place_at(x, y);
                if land.contains(&place) || place == beside || place == far {
                    2.0
                } else if place == flat {
                    -0.5
                } else {
                    f32::NAN
                }
            },
        );
        let sheets = [data];
        let verdict = judge(
            &tiles,
            &tally(&sheets, &truth),
            &truth,
            &Mask::of(&sheets),
            5.0,
        );
        assert_eq!(verdict.land_not_reached, 4, "{}", verdict.report());
        assert_eq!(verdict.land_tiles, 12, "{}", verdict.report());
        assert_eq!(verdict.land_without, 0, "{}", verdict.report());
        assert_eq!(verdict.sea_flats, 1, "{}", verdict.report());
        assert_eq!(
            (verdict.sea_with_data_beside_land, verdict.sea_with_data_far),
            (1, 1),
            "{}",
            verdict.report()
        );
        assert!(
            verdict.land == 1.0 && verdict.sea < 1.0 && verdict.sea > 0.95,
            "{}",
            verdict.report()
        );
    }

    #[test]
    fn a_map_made_from_the_data_says_where_it_lies() {
        let text = "# Vlieland: one tile is 150 m.\n# Row 0 column 0 is at RD 118200,591946. Villages are pasture.\n..\n";
        assert_eq!(frame_of_header(text), Some((118_200.0, 591_946.0)));
        assert_eq!(frame_of_header("# a map read off a picture\n..\n"), None);
    }

    /// The real sheets, when `ATRIUM_AHN_WADDEN` names a folder with a folder of sheets for each island (skipped
    /// otherwise): each of the four island maps agrees with them at the least, where its own header says it lies.
    #[test]
    fn the_wadden_island_maps_agree_with_the_real_sheets() {
        let Ok(folder) = std::env::var("ATRIUM_AHN_WADDEN") else {
            eprintln!("skipped: ATRIUM_AHN_WADDEN is not set");
            return;
        };
        for name in ["vlieland", "terschelling", "ameland", "schiermonnikoog"] {
            let path = format!(
                "{}/../../art/map/tiles/{name}.map",
                env!("CARGO_MANIFEST_DIR")
            );
            let text = std::fs::read_to_string(path).unwrap();
            let map = TileMap::parse_where_written(&text).unwrap();
            let tiles: Vec<(Place, Class)> = map
                .places()
                .map(|(place, kind)| (place, Class::of(kind)))
                .collect();
            let sheets = ahn::read_folder(&std::path::Path::new(&folder).join(name)).unwrap();
            let mask = Mask::of(&sheets);
            let (east, north) = frame_of_header(&text).expect("a header with the frame");
            let frame = Frame::new(east, north, 150.0);
            let verdict = judge(
                &tiles,
                &tally(&sheets, &frame),
                &frame,
                &mask,
                sheets[0].pixel,
            );
            assert!(
                verdict.land >= LEAST_AGREEMENT && verdict.sea >= LEAST_AGREEMENT,
                "{name}: {}",
                verdict.report()
            );
        }
    }

    /// The real sheets, when `ATRIUM_AHN_FOLDER` names the folder of them (skipped otherwise: they are 65 MB
    /// and not in the repository): `texel.map` agrees with them at the least, and the Hoge Berg's tile is
    /// 12 to 16 m, the polders' crop tiles are low, and no water tile has a number.
    #[test]
    fn the_texel_map_agrees_with_the_real_sheets() {
        let Ok(folder) = std::env::var("ATRIUM_AHN_FOLDER") else {
            eprintln!("skipped: ATRIUM_AHN_FOLDER is not set");
            return;
        };
        let path = format!(
            "{}/../../art/map/tiles/texel.map",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(path).unwrap();
        let map = TileMap::parse_where_written(&text).unwrap();
        let tiles: Vec<(Place, Class)> = map
            .places()
            .map(|(place, kind)| (place, Class::of(kind)))
            .collect();
        let sheets = ahn::read_folder(std::path::Path::new(&folder)).unwrap();
        let mask = Mask::of(&sheets);
        let fitted = fit(&mask, &tiles, 150.0, None);
        let frame = Frame::new(fitted.east, fitted.north, 150.0);
        let tallies = tally(&sheets, &frame);
        let verdict = judge(&tiles, &tallies, &frame, &mask, sheets[0].pixel);
        assert!(
            verdict.land >= LEAST_AGREEMENT && verdict.sea >= LEAST_AGREEMENT,
            "{}",
            verdict.report()
        );
        let kinds: HashMap<Place, TileKind> = map.places().collect();
        let heights = heights_of(&tallies, &kinds, &frame, sheets[0].pixel);
        assert!(heights.iter().all(|(place, _)| !kinds[place].is_water()));
        // the Hoge Berg is at RD (117182, 561782)
        let hoge_berg = frame.place_at(117_182.0, 561_782.0);
        let height = heights
            .iter()
            .find(|(place, _)| *place == hoge_berg)
            .expect("the Hoge Berg's tile has a number")
            .1;
        assert!((12.0..=16.0).contains(&height.metres), "{height:?}");
        let crops: Vec<f64> = heights
            .iter()
            .filter(|(place, _)| kinds[place] == TileKind::Crop)
            .map(|(_, height)| height.metres)
            .collect();
        let low = crops.iter().filter(|metres| **metres < 0.5).count();
        assert!(
            low as f64 > 0.7 * crops.len() as f64,
            "{low} of {} crop tiles are under 0.5 m",
            crops.len()
        );
    }
}
