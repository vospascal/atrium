//! `atrium-cli tiles landuse`: the kind map of a stretch of the Netherlands, from TOP10NL's land use.
//!
//! Four steps, each a function of its inputs:
//!
//! 1. `fetch`: the two layers of the box from PDOK, one file a page (the data stays out of the repository).
//! 2. `cover`: the polygons painted on a raster of 10 m cells, water over ground; a cell no polygon
//!    covers is the sea, or in a box whose data has no sea a road or a house, which is not counted.
//! 3. `kinds`: every cell goes to the layout's own hexagon (`Place::at`), and a tile is the kind with the
//!    largest share of its cells; the sea is cleaned (one connected water) and so is the land (the largest
//!    piece), and the sea far from land is not written. A box with no sea is kept whole.
//! 4. `text`: the map as rows of two-letter codes, with the frame in a comment, ready for `tiles heights`.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Command;

use atrium_tiles::{Place, TileKind};

use super::heights::Frame;
use super::lgn::Lgn;
use super::vector::{self, Feature, Raster};

pub(super) const USAGE: &str = "\
usage: atrium-cli tiles landuse --box <west,south,east,north> --data <folder> --out <file.map>
                                [--tile-metres <metres>] [--margin <tiles>] [--fetch] [--name <text>] [--lgn <file.tif>]

  --box <w,s,e,n>          the stretch to map, in RD metres (the Dutch grid): the whole island and its sea,
                           or any box inland
  --data <folder>          where the TOP10NL pages are: terrein_vlak-<n>.json and waterdeel_vlak-<n>.json
  --fetch                  first download the pages of the box from PDOK into --data (needs curl)
  --out <file.map>         where to write the map (its rows only: `tiles heights` gives the heights)
  --tile-metres <metres>   how long a tile is in the world, centre to centre (default 150)
  --margin <tiles>         how many tiles of sea are kept around the land (default 5)
  --name <text>            what the first comment line of the map calls it
  --lgn <file.tif>         the national land-use grid (LGN2025.tif, from lgn.nl, CC BY 4.0): where TOP10NL says grass
                           or sand, it says salt marsh, open sand, dune grass, dune heath or heath

A tile is the kind that most of its ground is, by TOP10NL's land use (docs/wadden-islands-plan.md, the class
table); a tile no data covers, and the sea and the drying flats, are sea. Only the largest piece of land of the
box is kept, and only the sea connected to the box's edge stays sea (any other water is a lake). A box whose data
has no sea is inland: what no polygon covers there is roads and houses, which are not counted, and every tile is
kept.
";

/// What the second line of a map made here says before the RD point of row 0, column 0 (`tiles heights` reads it).
pub(super) const FRAME_COMMENT: &str = "# Row 0 column 0 is at RD ";

/// How many metres a cell of the raster is on a side.
const CELL: f64 = 10.0;
/// A piece of land of this many tiles or more, besides the largest, is another island or the mainland (not
/// this map's: its tiles are left out); a smaller one is a sandbank, and is sea.
const OTHER_LAND_FROM: usize = 100;
/// Where the pages are fetched from.
const API: &str = "https://api.pdok.nl/brt/top10nl/ogc/v1/collections";
const RD: &str = "http://www.opengis.net/def/crs/EPSG/0/28992";
/// More pages than any island needs: a guard against a link that never ends.
const MOST_PAGES: usize = 400;

struct Arguments {
    area: (f64, f64, f64, f64),
    data: PathBuf,
    out: PathBuf,
    tile_metres: f64,
    margin: u32,
    fetch: bool,
    name: String,
    lgn: Option<PathBuf>,
}

fn parse(arguments: &[String]) -> Result<Option<Arguments>, String> {
    let (mut area, mut data, mut out, mut tile_metres, mut margin) = (None, None, None, 150.0, 5);
    let (mut fetch, mut name) = (false, String::from("a map from TOP10NL"));
    let mut lgn = None;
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
            "--box" => {
                let numbers: Vec<f64> = value("--box")?
                    .split(',')
                    .map(|number| number.trim().parse::<f64>())
                    .collect::<Result<_, _>>()
                    .map_err(|_| "--box takes west,south,east,north in RD metres")?;
                area = match numbers[..] {
                    [west, south, east, north] if west < east && south < north => {
                        Some((west, south, east, north))
                    }
                    _ => return Err("--box takes west,south,east,north in RD metres".into()),
                };
            }
            "--data" => data = Some(PathBuf::from(value("--data")?)),
            "--out" => out = Some(PathBuf::from(value("--out")?)),
            "--name" => name = value("--name")?,
            "--lgn" => lgn = Some(PathBuf::from(value("--lgn")?)),
            "--fetch" => fetch = true,
            "--tile-metres" => {
                tile_metres = value("--tile-metres")?
                    .parse()
                    .ok()
                    .filter(|metres: &f64| metres.is_finite() && *metres > 0.0)
                    .ok_or("--tile-metres takes a number of metres above 0")?;
            }
            "--margin" => {
                margin = value("--margin")?
                    .parse()
                    .map_err(|_| "--margin takes a number of tiles")?;
            }
            other => return Err(format!("unknown argument `{other}`")),
        }
    }
    Ok(Some(Arguments {
        area: area.ok_or("--box <west,south,east,north> is required")?,
        data: data.ok_or("--data <folder> is required")?,
        out: out.ok_or("--out <file.map> is required")?,
        tile_metres,
        margin,
        fetch,
        name,
        lgn,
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
            eprintln!("atrium-cli tiles landuse: {message}\n\n{USAGE}");
            return 2;
        }
    };
    match run(&arguments) {
        Ok(()) => 0,
        Err(message) => {
            eprintln!("atrium-cli tiles landuse: {message}");
            1
        }
    }
}

fn run(arguments: &Arguments) -> Result<(), String> {
    if arguments.fetch {
        fetch(arguments.area, &arguments.data)?;
    }
    let mut cover = cover(arguments.area, &arguments.data)?;
    if let Some(path) = &arguments.lgn {
        let mut lgn = Lgn::open(path)?;
        let changed = refine(&mut cover, &mut lgn)?;
        println!(
            "# LGN changed {changed} cells of {} by its classes",
            cover.columns * cover.rows
        );
    }
    println!(
        "# raster {} x {} cells of {CELL} m",
        cover.columns, cover.rows
    );
    let (west, south, east, north) = arguments.area;
    let frame = Frame::new(west, north, arguments.tile_metres);
    let mut tiles = kinds(&cover, &frame);
    let made = clean(&mut tiles, arguments.margin, &frame);
    println!("{}", made.report());
    println!("{}", land_extent(&tiles, &frame));
    let written = text(
        &tiles,
        &frame,
        &arguments.name,
        arguments.area,
        arguments.lgn.is_some(),
    );
    if let Some(parent) = arguments
        .out
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("cannot make {}: {error}", parent.display()))?;
    }
    std::fs::write(&arguments.out, written)
        .map_err(|error| format!("cannot write {}: {error}", arguments.out.display()))?;
    println!(
        "# wrote {} ({} tiles; box {west:.0},{south:.0},{east:.0},{north:.0})",
        arguments.out.display(),
        tiles.len()
    );
    Ok(())
}

/// The layers read and the property of each that says what a polygon is.
const LAYERS: [(&str, &str); 2] = [
    ("terrein_vlak", "typelandgebruik"),
    ("waterdeel_vlak", "typewater"),
];

/// Downloads every page of each layer for the box, `<layer>-<page>.json` into `folder`.
fn fetch(area: (f64, f64, f64, f64), folder: &Path) -> Result<(), String> {
    std::fs::create_dir_all(folder)
        .map_err(|error| format!("cannot make {}: {error}", folder.display()))?;
    let (west, south, east, north) = area;
    for (layer, _) in LAYERS {
        let mut url = Some(format!(
            "{API}/{layer}/items?f=json&limit=1000&crs={RD}&bbox-crs={RD}&bbox={west},{south},{east},{north}"
        ));
        let mut page = 0;
        while let Some(address) = url {
            if page == MOST_PAGES {
                return Err(format!(
                    "{layer}: more than {MOST_PAGES} pages, is --box right?"
                ));
            }
            let file = folder.join(format!("{layer}-{page}.json"));
            let status = Command::new("curl")
                .args([
                    "--silent",
                    "--show-error",
                    "--fail",
                    "--retry",
                    "3",
                    "--max-time",
                    "180",
                    "--globoff",
                ])
                .arg("--output")
                .arg(&file)
                .arg(&address)
                .status()
                .map_err(|error| format!("cannot run curl: {error}"))?;
            if !status.success() {
                return Err(format!("curl failed on {address}"));
            }
            let text = std::fs::read_to_string(&file)
                .map_err(|error| format!("cannot read {}: {error}", file.display()))?;
            let page_json: serde_json::Value = serde_json::from_str(&text)
                .map_err(|error| format!("{}: not JSON: {error}", file.display()))?;
            url = page_json
                .get("links")
                .and_then(serde_json::Value::as_array)
                .and_then(|links| {
                    links.iter().find(|link| {
                        link.get("rel").and_then(serde_json::Value::as_str) == Some("next")
                    })
                })
                .and_then(|link| link.get("href"))
                .and_then(serde_json::Value::as_str)
                .map(str::to_string);
            page += 1;
        }
        println!("# fetched {page} pages of {layer}");
    }
    Ok(())
}

/// What the ground of a cell is, by the data: the class table of the plan, in one place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    /// A polygon that says nothing about the ground (a paved area, a jetty, a railway, a rock revetment).
    Ignored,
    Grass,
    Crop,
    Orchard,
    Wood,
    Heath,
    Sand,
    /// Salt marsh: only LGN says so.
    Marsh,
    Sea,
    Lake,
}

impl Class {
    /// The classes a tile is chosen from, in the order a tie goes to the first.
    const COUNTED: [Class; 9] = [
        Class::Grass,
        Class::Crop,
        Class::Orchard,
        Class::Wood,
        Class::Heath,
        Class::Sand,
        Class::Marsh,
        Class::Lake,
        Class::Sea,
    ];

    fn kind(self) -> Option<TileKind> {
        match self {
            Class::Ignored => None,
            Class::Grass => Some(TileKind::Pasture),
            Class::Crop => Some(TileKind::Crop),
            Class::Orchard => Some(TileKind::Orchard),
            Class::Wood => Some(TileKind::Wood),
            Class::Heath => Some(TileKind::Heath),
            Class::Sand => Some(TileKind::Sand),
            Class::Marsh => Some(TileKind::Marsh),
            Class::Sea => Some(TileKind::Sea),
            Class::Lake => Some(TileKind::Lake),
        }
    }

    /// A ground polygon of `terrein_vlak`.
    fn of_ground(land_use: &str) -> Class {
        match land_use {
            "grasland" | "dodenakker" | "braakliggend" | "bebouwd gebied" => Class::Grass,
            "akkerland" => Class::Crop,
            "boomgaard" | "fruitkwekerij" | "boomkwekerij" => Class::Orchard,
            "populieren" | "griend" => Class::Wood,
            "heide" => Class::Heath,
            "duin" | "zand" => Class::Sand,
            wood if wood.starts_with("bos") => Class::Wood,
            _ => Class::Ignored,
        }
    }

    /// A water polygon of `waterdeel_vlak`; water that runs under something is not on the ground.
    fn of_water(water: &str, appearance: &str) -> Class {
        if appearance == "overkluisd" {
            return Class::Ignored;
        }
        match water {
            "zee" | "droogvallend" | "droogvallend (LAT)" => Class::Sea,
            "meer, plas" | "waterloop" => Class::Lake,
            _ => Class::Ignored,
        }
    }
}

/// What LGN's class says of a cell TOP10NL calls `before`, or `before` where LGN says nothing more:
/// a kwelder is salt marsh whatever TOP10NL calls it (grass), and what TOP10NL calls dune or sand is told apart
/// by LGN's dune classes, as the green and the sand of a map are.
fn refined(before: Class, lgn_class: u16) -> Class {
    match (before, lgn_class) {
        (Class::Grass | Class::Sand, 30) => Class::Marsh,
        (Class::Sand, 31 | 35) => Class::Sand,
        // dunes with low vegetation (marram, grass) and the grass of the coast
        (Class::Sand, 32 | 45 | 46 | 47 | 1 | 321..=323) => Class::Grass,
        // dunes with high vegetation (scrub) and the heaths
        (Class::Sand, 33 | 34 | 36..=38 | 331..=333) => Class::Heath,
        (Class::Sand, 11 | 12 | 20 | 22 | 40 | 43) => Class::Wood,
        _ => before,
    }
}

/// Every cell TOP10NL calls grass or sand, looked up in LGN at its centre; how many changed class.
fn refine(cover: &mut Raster<Class>, lgn: &mut Lgn) -> Result<usize, String> {
    let mut changed = 0;
    for row in 0..cover.rows {
        for column in 0..cover.columns {
            let before = cover.get(column, row);
            if !matches!(before, Class::Grass | Class::Sand) {
                continue;
            }
            let (east, north) = cover.centre(column, row);
            let after = refined(before, lgn.class_at(east, north)?);
            if after != before {
                cover.set(column, row, after);
                changed += 1;
            }
        }
    }
    Ok(changed)
}

/// The raster of the box, from its pages in `data`.
fn cover(area: (f64, f64, f64, f64), data: &Path) -> Result<Raster<Class>, String> {
    Ok(painted(
        area,
        &vector::read_layer(data, "terrein_vlak", "typelandgebruik")?,
        &vector::read_layer(data, "waterdeel_vlak", "typewater")?,
    ))
}

/// The ground first and the water over it. What no polygon covers is the sea where the data has any sea, and
/// otherwise the roads and houses, which TOP10NL keeps in layers of their own and cuts out of the ground.
fn painted(area: (f64, f64, f64, f64), ground: &[Feature], water: &[Feature]) -> Raster<Class> {
    let class_of = |feature: &Feature| Class::of_water(&feature.property, &feature.appearance);
    let has_sea = water.iter().any(|feature| class_of(feature) == Class::Sea);
    let uncovered = if has_sea { Class::Sea } else { Class::Ignored };
    let mut raster = Raster::new(area, CELL, uncovered);
    for feature in ground {
        raster.paint(&feature.rings, Class::of_ground(&feature.property));
    }
    for feature in water {
        let class = class_of(feature);
        if class != Class::Ignored {
            raster.paint(&feature.rings, class);
        }
    }
    raster
}

/// The kind of each tile the raster reaches: the class with the most cells in the tile's hexagon, a tile
/// of only ignored cells being pasture (a yard, a street, a village). With no sea a lake must have as many cells as the
/// ignored ones: a village tile with one cell of a pond in it was a lake, and with heights a pit in the village.
/// Texel's maps have such lakes too (3 tiles, 37 at 75 m), but there the rule also makes land in the sea.
fn kinds(cover: &Raster<Class>, frame: &Frame) -> HashMap<Place, TileKind> {
    let mut counts: HashMap<Place, [u32; 9]> = HashMap::new();
    let mut ignored: HashMap<Place, u32> = HashMap::new();
    for row in 0..cover.rows {
        for column in 0..cover.columns {
            let (east, north) = cover.centre(column, row);
            let place = frame.place_at(east, north);
            let not_counted = ignored.entry(place).or_default();
            let class = cover.get(column, row);
            if let Some(index) = Class::COUNTED.iter().position(|counted| *counted == class) {
                counts.entry(place).or_default()[index] += 1;
            } else {
                *not_counted += 1;
            }
        }
    }
    let sea = Class::COUNTED.iter().position(|class| *class == Class::Sea);
    let has_sea = sea.is_some_and(|sea| counts.values().any(|counts| counts[sea] > 0));
    ignored
        .into_iter()
        .map(|(place, ignored)| {
            let against_a_lake = if has_sea { 0 } else { ignored };
            (place, tile_kind(counts.get(&place), against_a_lake))
        })
        .collect()
}

/// The kind of a tile with these cell counts (in the order of `Class::COUNTED`) which is no lake
/// of fewer cells than `against_a_lake`.
fn tile_kind(counts: Option<&[u32; 9]>, against_a_lake: u32) -> TileKind {
    let mut best: Option<(u32, usize)> = None;
    for (index, count) in counts.into_iter().flatten().enumerate() {
        let outweighed = Class::COUNTED[index] == Class::Lake && *count < against_a_lake;
        if *count > 0 && !outweighed && best.is_none_or(|(most, _)| *count > most) {
            best = Some((*count, index));
        }
    }
    best.and_then(|(_, index)| Class::COUNTED[index].kind())
        .unwrap_or(TileKind::Pasture)
}

/// The six places that share an edge with `place` (odd rows sit half a tile to the east).
pub(super) fn neighbours(place: Place) -> [Place; 6] {
    let (row, column) = (place.row(), place.column());
    let (north_west, north_east, south_west, south_east) = if row & 1 == 0 {
        (column - 1, column, column - 1, column)
    } else {
        (column, column + 1, column, column + 1)
    };
    [
        Place::new(row, column - 1),
        Place::new(row, column + 1),
        Place::new(row - 1, north_west),
        Place::new(row - 1, north_east),
        Place::new(row + 1, south_west),
        Place::new(row + 1, south_east),
    ]
}

/// What `clean` did, for the report.
struct Made {
    land: usize,
    sea: usize,
    lakes: usize,
    /// Each piece of land left out: its tiles and the RD point of the first of them.
    left_out_land: Vec<(usize, (f64, f64))>,
    inland_sea: usize,
    far_sea: usize,
    counts: Vec<(TileKind, usize)>,
}

impl Made {
    /// The tiles as they are, with nothing left out.
    fn of(tiles: &HashMap<Place, TileKind>) -> Made {
        let mut counted: HashMap<TileKind, usize> = HashMap::new();
        for kind in tiles.values() {
            *counted.entry(*kind).or_default() += 1;
        }
        let mut counts: Vec<(TileKind, usize)> = counted.into_iter().collect();
        counts.sort_by_key(|(kind, count)| (std::cmp::Reverse(*count), kind.code()));
        Made {
            land: tiles.values().filter(|kind| !kind.is_water()).count(),
            sea: tiles.values().filter(|kind| kind.is_sea()).count(),
            lakes: tiles
                .values()
                .filter(|kind| kind.is_water() && !kind.is_sea())
                .count(),
            left_out_land: Vec::new(),
            inland_sea: 0,
            far_sea: 0,
            counts,
        }
    }

    fn report(&self) -> String {
        let kinds: Vec<String> = self
            .counts
            .iter()
            .map(|(kind, count)| format!("{} {count}", kind.code()))
            .collect();
        format!(
            "# {} land tiles, {} sea, {} lake; {}\n# left out: {} sea tiles far from land, {} sea tiles shut in by land made lakes, land pieces besides the island ({OTHER_LAND_FROM} tiles or more are not written): {:?}",
            self.land,
            self.sea,
            self.lakes,
            kinds.join(", "),
            self.far_sea,
            self.inland_sea,
            self.left_out_land
                .iter()
                .map(|(tiles, (east, north))| format!("{tiles} at {east:.0},{north:.0}"))
                .collect::<Vec<_>>()
        )
    }
}

/// The pieces of the places that `joined` says belong together, largest first.
fn pieces(places: &HashSet<Place>) -> Vec<Vec<Place>> {
    let mut seen: HashSet<Place> = HashSet::new();
    let mut pieces = Vec::new();
    let mut ordered: Vec<Place> = places.iter().copied().collect();
    ordered.sort();
    for start in ordered {
        if !seen.insert(start) {
            continue;
        }
        let mut piece = vec![start];
        let mut queue = VecDeque::from([start]);
        while let Some(place) = queue.pop_front() {
            for next in neighbours(place) {
                if places.contains(&next) && seen.insert(next) {
                    piece.push(next);
                    queue.push_back(next);
                }
            }
        }
        pieces.push(piece);
    }
    pieces.sort_by_key(|piece| std::cmp::Reverse(piece.len()));
    pieces
}

/// Keeps the largest piece of land (the rest is left out or sea, by `OTHER_LAND_FROM`), the one water of the box's edge as sea (the rest
/// of the sea is lake), and the sea within `margin` tiles of land (the rest is no tile). A map with no sea has no
/// island to cut out and is kept whole: land across a river is not another island.
fn clean(tiles: &mut HashMap<Place, TileKind>, margin: u32, frame: &Frame) -> Made {
    if !tiles.values().any(|kind| kind.is_sea()) {
        return Made::of(tiles);
    }
    let land: HashSet<Place> = tiles
        .iter()
        .filter(|(_, kind)| !kind.is_water())
        .map(|(place, _)| *place)
        .collect();
    let mut left_out_land = Vec::new();
    for (index, piece) in pieces(&land).into_iter().enumerate() {
        if index > 0 {
            left_out_land.push((piece.len(), frame.centre_of(piece[0])));
            for place in piece.iter() {
                // Another island or the mainland is no part of this map and its tiles are not written;
                // a sandbank is the sea over it, as the drying flats are.
                if piece.len() >= OTHER_LAND_FROM {
                    tiles.remove(place);
                } else {
                    tiles.insert(*place, TileKind::Sea);
                }
            }
        }
    }
    // The sea that reaches the edge of the data is the one sea; the box's edge is the tiles with a
    // neighbour outside the data.
    let sea: HashSet<Place> = tiles
        .iter()
        .filter(|(_, kind)| kind.is_sea())
        .map(|(place, _)| *place)
        .collect();
    let mut inland_sea = 0;
    for piece in pieces(&sea) {
        let at_edge = piece.iter().any(|place| {
            neighbours(*place)
                .iter()
                .any(|next| !tiles.contains_key(next))
        });
        if !at_edge {
            inland_sea += piece.len();
            for place in piece {
                tiles.insert(place, TileKind::Lake);
            }
        }
    }
    // The distance from land, in tiles, of every tile.
    let mut distance: HashMap<Place, u32> = HashMap::new();
    let mut queue: VecDeque<Place> = tiles
        .iter()
        .filter(|(_, kind)| !kind.is_water())
        .map(|(place, _)| *place)
        .collect();
    queue.make_contiguous().sort();
    for place in &queue {
        distance.insert(*place, 0);
    }
    while let Some(place) = queue.pop_front() {
        let reached = distance[&place];
        for next in neighbours(place) {
            if tiles.contains_key(&next) && !distance.contains_key(&next) {
                distance.insert(next, reached + 1);
                queue.push_back(next);
            }
        }
    }
    let before = tiles.len();
    tiles.retain(|place, _| {
        distance
            .get(place)
            .is_some_and(|reached| *reached <= margin)
    });
    let far_sea = before - tiles.len();
    Made {
        left_out_land,
        inland_sea,
        far_sea,
        ..Made::of(tiles)
    }
}

/// The box of RD metres the land lies in, for fetching the height sheets that cover it.
fn land_extent(tiles: &HashMap<Place, TileKind>, frame: &Frame) -> String {
    let (mut west, mut south, mut east, mut north) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for (place, _) in tiles.iter().filter(|(_, kind)| !kind.is_water()) {
        let (x, y) = frame.centre_of(*place);
        (west, south, east, north) = (west.min(x), south.min(y), east.max(x), north.max(y));
    }
    format!("# land lies in RD {west:.0},{south:.0},{east:.0},{north:.0}")
}

/// The map as text, its first tile at row 0 and column 0 (the layout's own form, which `TileMap::parse`
/// reads), and in the first comment line where that tile lies on the Dutch grid.
fn text(
    tiles: &HashMap<Place, TileKind>,
    frame: &Frame,
    name: &str,
    area: (f64, f64, f64, f64),
    with_lgn: bool,
) -> String {
    let rows = tiles.keys().map(|place| place.row());
    let (first_row, last_row) = (rows.clone().min().unwrap_or(0), rows.max().unwrap_or(0));
    let columns = tiles.keys().map(|place| place.column());
    let (first_column, last_column) = (
        columns.clone().min().unwrap_or(0),
        columns.max().unwrap_or(0),
    );
    // A shift by an even number of rows keeps which rows sit half a tile to the east.
    let first_row = first_row - first_row.rem_euclid(2);
    let (east, north) = frame.centre_of(Place::new(first_row, first_column));
    let sources = if with_lgn {
        "TOP10NL (Kadaster, CC-BY 4.0) and LGN (CC BY 4.0 Wageningen Environmental Research)"
    } else {
        "TOP10NL (Kadaster, CC-BY 4.0)"
    };
    let mut text = format!(
        "# {name}: one tile is {} m. Made by `atrium-cli tiles landuse` from {sources}, box {:.0},{:.0},{:.0},{:.0} (RD).\n{FRAME_COMMENT}{east:.0},{north:.0}. Villages and roads are pasture: there is no kind for them.\n",
        frame.tile_metres, area.0, area.1, area.2, area.3
    );
    for row in first_row..=last_row {
        let mut line = String::new();
        if row & 1 == 1 {
            line.push(' ');
        }
        for column in first_column..=last_column {
            if column > first_column {
                line.push(' ');
            }
            let code = tiles
                .get(&Place::new(row, column))
                .map_or("..", |kind| kind.code());
            line.push_str(code);
        }
        text.push_str(&line);
        text.push('\n');
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use atrium_tiles::TileMap;

    #[test]
    fn the_neighbours_of_a_place_are_the_six_tiles_one_spacing_away() {
        let frame = Frame::new(0.0, 0.0, 150.0);
        for (row, column) in [(4, 4), (5, 4), (0, 0), (7, 2)] {
            let place = Place::new(row, column);
            let (east, north) = frame.centre_of(place);
            for next in neighbours(place) {
                let (next_east, next_north) = frame.centre_of(next);
                let distance = (next_east - east).hypot(next_north - north);
                assert!(
                    (distance - 150.0).abs() < 1e-6,
                    "{place:?} to {next:?}: {distance}"
                );
            }
        }
    }

    #[test]
    fn a_tile_is_the_class_with_most_cells_and_a_tile_of_ignored_cells_is_pasture() {
        // The order of `Class::COUNTED`: grass, crop, orchard, wood, heath, sand, marsh, lake, sea.
        assert_eq!(
            tile_kind(Some(&[1, 0, 0, 5, 0, 4, 0, 0, 3]), 0),
            TileKind::Wood
        );
        assert_eq!(
            tile_kind(Some(&[0, 0, 0, 0, 0, 3, 0, 0, 3]), 0),
            TileKind::Sand
        );
        assert_eq!(tile_kind(Some(&[0; 9]), 0), TileKind::Pasture);
        assert_eq!(tile_kind(None, 5), TileKind::Pasture);
        assert_eq!(
            tile_kind(Some(&[2, 0, 0, 0, 0, 1, 3, 0, 0]), 0),
            TileKind::Marsh
        );
        // a village with a pond in it is no lake, and a pond among yards is one
        let pond = [0, 0, 0, 0, 0, 0, 0, 3, 0];
        assert_eq!(tile_kind(Some(&pond), 60), TileKind::Pasture);
        assert_eq!(tile_kind(Some(&pond), 3), TileKind::Lake);
        assert_eq!(
            tile_kind(Some(&[0, 0, 0, 2, 0, 0, 0, 3, 0]), 60),
            TileKind::Wood
        );
    }

    #[test]
    fn lgn_tells_salt_marsh_and_the_dunes_apart_and_changes_nothing_else() {
        // a kwelder is marsh whether TOP10NL calls it grass or sand
        assert_eq!(refined(Class::Grass, 30), Class::Marsh);
        assert_eq!(refined(Class::Sand, 30), Class::Marsh);
        // what TOP10NL calls dune: open sand stays sand, grassy dune is grass, scrub and heath are heath, wood is wood
        assert_eq!(refined(Class::Sand, 31), Class::Sand);
        assert_eq!(refined(Class::Sand, 32), Class::Grass);
        assert_eq!(refined(Class::Sand, 33), Class::Heath);
        assert_eq!(refined(Class::Sand, 34), Class::Heath);
        assert_eq!(refined(Class::Sand, 11), Class::Wood);
        // grass that is not a kwelder stays what TOP10NL says (a dune class under grass is a boundary pixel)
        assert_eq!(refined(Class::Grass, 32), Class::Grass);
        assert_eq!(refined(Class::Grass, 31), Class::Grass);
        // water, wood, heath and crop are TOP10NL's and are not looked up
        for class in [
            Class::Sea,
            Class::Lake,
            Class::Wood,
            Class::Heath,
            Class::Crop,
        ] {
            for lgn_class in [30, 31, 32, 17] {
                assert_eq!(refined(class, lgn_class), class);
            }
        }
        // a class that is not in LGN (0, outside the grid) changes nothing
        assert_eq!(refined(Class::Sand, 0), Class::Sand);
    }

    #[test]
    fn data_classes_become_the_classes_of_the_plan() {
        assert_eq!(Class::of_ground("bos: naaldbos"), Class::Wood);
        assert_eq!(Class::of_ground("duin"), Class::Sand);
        assert_eq!(Class::of_ground("zand"), Class::Sand);
        assert_eq!(Class::of_ground("overig"), Class::Ignored);
        assert_eq!(Class::of_ground("spoorbaanlichaam"), Class::Ignored);
        assert_eq!(Class::of_water("droogvallend (LAT)", ""), Class::Sea);
        assert_eq!(Class::of_water("meer, plas", ""), Class::Lake);
        assert_eq!(Class::of_water("meer, plas", "overkluisd"), Class::Ignored);
        for class in Class::COUNTED {
            assert!(class.kind().is_some(), "{class:?}");
        }
    }

    /// An island of land tiles in a sea, to clean.
    fn sea_with(land: &[(i32, i32)], size: i32) -> HashMap<Place, TileKind> {
        let mut tiles = HashMap::new();
        for row in 0..size {
            for column in 0..size {
                tiles.insert(Place::new(row, column), TileKind::Sea);
            }
        }
        for &(row, column) in land {
            tiles.insert(Place::new(row, column), TileKind::Pasture);
        }
        tiles
    }

    #[test]
    fn only_the_largest_land_is_kept_the_sea_shut_in_is_a_lake_and_far_sea_is_left_out() {
        // A ring of land round one sea tile, 3 tiles across, and a single tile of land apart.
        let ring = [
            (10, 10),
            (10, 11),
            (10, 12),
            (11, 10),
            (11, 12),
            (12, 10),
            (12, 11),
            (12, 12),
        ];
        let mut tiles = sea_with(&ring, 24);
        tiles.insert(Place::new(3, 20), TileKind::Pasture);
        let made = clean(&mut tiles, 2, &Frame::new(0.0, 0.0, 150.0));
        assert_eq!(made.left_out_land.len(), 1);
        assert_eq!(made.left_out_land[0].0, 1);
        assert_eq!(
            tiles.get(&Place::new(3, 20)),
            None,
            "its sea is far from the ring"
        );
        assert_eq!(made.land, 8);
        let shut_in = tiles
            .iter()
            .filter(|(_, kind)| **kind == TileKind::Lake)
            .count();
        assert_eq!(shut_in, 1);
        assert_eq!(made.inland_sea, 1);
        assert!(made.far_sea > 0);
        // Every tile kept is within 2 tiles of land.
        for place in tiles.keys() {
            assert!(
                (6..=16).contains(&place.row()) && (6..=16).contains(&place.column()),
                "{place:?}"
            );
        }
    }

    /// A square of ground or water, `side` metres from its south-west corner.
    fn square(property: &str, west: f64, south: f64, side: f64) -> Feature {
        let (east, north) = (west + side, south + side);
        Feature {
            rings: vec![vec![
                (west, south),
                (east, south),
                (east, north),
                (west, north),
                (west, south),
            ]],
            property: property.into(),
            appearance: String::new(),
        }
    }

    #[test]
    fn what_no_polygon_covers_is_the_sea_only_where_the_data_has_a_sea() {
        let area = (0.0, 0.0, 100.0, 100.0);
        let ground = [square("heide", 0.0, 0.0, 50.0)];
        let lake = square("meer, plas", 0.0, 50.0, 20.0);
        let sea = square("zee", 80.0, 80.0, 20.0);
        // the cell at 75 east, 25 north, which no polygon covers
        let inland = painted(area, &ground, std::slice::from_ref(&lake));
        assert_eq!(inland.get(7, 7), Class::Ignored);
        assert_eq!(inland.get(2, 7), Class::Heath);
        assert_eq!(inland.get(0, 3), Class::Lake);
        let coast = painted(area, &ground, &[lake, sea]);
        assert_eq!(coast.get(7, 7), Class::Sea);
        assert_eq!(coast.get(2, 7), Class::Heath);
    }

    #[test]
    fn a_map_with_no_sea_is_kept_whole_though_a_river_cuts_its_land() {
        let mut tiles = sea_with(&[], 24);
        for (place, kind) in &mut tiles {
            *kind = match place.column() {
                0..=1 => TileKind::Pasture,
                2..=11 => TileKind::Lake,
                _ => TileKind::Wood,
            };
        }
        let before = tiles.clone();
        let made = clean(&mut tiles, 2, &Frame::new(0.0, 0.0, 150.0));
        assert_eq!(tiles, before);
        assert_eq!((made.land, made.lakes, made.sea), (24 * 14, 24 * 10, 0));
        assert!(made.left_out_land.is_empty());
    }

    #[test]
    fn the_text_is_a_map_the_layout_reads_back_with_the_same_tiles() {
        let frame = Frame::new(1000.0, 5000.0, 150.0);
        let mut tiles = HashMap::new();
        for (row, column, kind) in [
            (3, 5, TileKind::Sea),
            (3, 6, TileKind::Sand),
            (4, 5, TileKind::Heath),
            (4, 6, TileKind::Lake),
            (5, 6, TileKind::Wood),
        ] {
            tiles.insert(Place::new(row, column), kind);
        }
        let written = text(&tiles, &frame, "a test", (0.0, 0.0, 1.0, 1.0), false);
        let map = TileMap::parse_where_written(&written).expect("the text is a map");
        let read: HashMap<(i32, i32), TileKind> = map
            .places()
            .map(|(place, kind)| ((place.row(), place.column()), kind))
            .collect();
        // Row 3 is odd, so the first row written is row 2, which is row 0 of the text.
        assert_eq!(read.len(), tiles.len());
        for (place, kind) in &tiles {
            assert_eq!(
                read.get(&(place.row() - 2, place.column() - 5)),
                Some(kind),
                "{place:?}"
            );
        }
        assert!(written.lines().next().unwrap().starts_with("# a test"));
    }

    /// The four maps in `art/map/tiles/`, as the command and `tiles heights` made them.
    const ISLANDS: [&str; 5] = [
        "vlieland",
        "terschelling",
        "ameland",
        "schiermonnikoog",
        "texel",
    ];
    /// Islands the AHN has no sheet of: kinds only, no `height` lines (75 m a tile).
    const SMALL_ISLANDS: [&str; 3] = ["griend", "rottumeroog", "rottumerplaat"];

    fn island(name: &str) -> (String, HashMap<Place, TileKind>) {
        let path = format!(
            "{}/../../art/map/tiles/{name}.map",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}"));
        let map =
            TileMap::parse_where_written(&text).unwrap_or_else(|error| panic!("{path}: {error}"));
        (text, map.places().collect())
    }

    #[test]
    fn each_island_is_one_land_in_one_sea_with_no_hole_and_nearly_every_tile_of_land_has_a_height()
    {
        for name in ISLANDS {
            let (text, tiles) = island(name);
            let land: HashSet<Place> = tiles
                .iter()
                .filter(|(_, kind)| !kind.is_water())
                .map(|(place, _)| *place)
                .collect();
            let sea: HashSet<Place> = tiles
                .iter()
                .filter(|(_, kind)| kind.is_sea())
                .map(|(place, _)| *place)
                .collect();
            assert!(land.len() > 1500, "{name}: {} land tiles", land.len());
            assert_eq!(pieces(&land).len(), 1, "{name}: one piece of land");
            assert_eq!(pieces(&sea).len(), 1, "{name}: one water of sea");
            for place in &land {
                for next in neighbours(*place) {
                    assert!(tiles.contains_key(&next), "{name}: a hole beside {place:?}");
                }
            }
            // A lake is water of the island: it touches land or lake only, never the sea's edge of the map.
            let heights = text
                .lines()
                .filter(|line| line.starts_with("height "))
                .count();
            assert!(
                heights * 100 >= land.len() * 98,
                "{name}: {heights} heights for {} land tiles",
                land.len()
            );
        }
    }

    #[test]
    fn the_posbank_maps_are_heath_and_wood_with_no_sea_and_every_tile_of_land_has_a_height() {
        // What water there is: the river and its lake in the lowest corner, and one pond.
        for (name, size, lakes, wood, heath) in [
            ("posbank", 1359, 22, 55, 20),
            ("posbank-heath", 5412, 2, 35, 50),
        ] {
            let (text, tiles) = island(name);
            assert_eq!(tiles.len(), size, "{name}");
            assert!(tiles.values().all(|kind| !kind.is_sea()), "{name}");
            let water = tiles.values().filter(|kind| kind.is_water()).count();
            assert_eq!(water, lakes, "{name}");
            let count = |kind: TileKind| tiles.values().filter(|found| **found == kind).count();
            assert!(count(TileKind::Wood) * 100 > size * wood, "{name}");
            assert!(count(TileKind::Heath) * 100 > size * heath, "{name}");
            // A tile with no height keeps the generator's, which is a pit in a hill.
            let heights: Vec<f64> = text
                .lines()
                .filter(|line| line.starts_with("height "))
                .map(|line| line.rsplit(' ').next().unwrap().parse().unwrap())
                .collect();
            assert_eq!(heights.len(), size - water, "{name}");
            // The base is the lowest tile's height down to a whole metre.
            assert!(
                heights.iter().copied().fold(f64::MAX, f64::min) < 1.0,
                "{name}"
            );
        }
    }

    #[test]
    fn no_island_has_pasture_crop_or_wood_in_the_sea_and_each_has_dunes_and_sea() {
        for name in ISLANDS {
            let (_, tiles) = island(name);
            let count = |kind: TileKind| tiles.values().filter(|found| **found == kind).count();
            assert!(
                count(TileKind::Sand) > 0 && count(TileKind::Sea) > 0,
                "{name}"
            );
            // A tile is one kind: a land kind has no sea neighbours only by its own cells, so what is checked
            // is that no tile of land is surrounded by the sea alone (it would be a rock in the sea).
            for (place, kind) in &tiles {
                if kind.is_water() {
                    continue;
                }
                let all_sea = neighbours(*place)
                    .iter()
                    .all(|next| tiles.get(next).is_some_and(|found| found.is_sea()));
                assert!(
                    !all_sea || *kind == TileKind::Sand,
                    "{name}: {kind:?} alone in the sea at {place:?}"
                );
            }
        }
    }

    #[test]
    fn the_small_islands_are_one_land_in_one_sea_with_no_hole_and_have_no_heights() {
        for name in SMALL_ISLANDS {
            let (text, tiles) = island(name);
            let land: HashSet<Place> = tiles
                .iter()
                .filter(|(_, kind)| !kind.is_water())
                .map(|(place, _)| *place)
                .collect();
            let sea: HashSet<Place> = tiles
                .iter()
                .filter(|(_, kind)| kind.is_sea())
                .map(|(place, _)| *place)
                .collect();
            assert!(land.len() > 100, "{name}: {} land tiles", land.len());
            assert_eq!(pieces(&land).len(), 1, "{name}: one piece of land");
            assert_eq!(pieces(&sea).len(), 1, "{name}: one water of sea");
            for place in &land {
                for next in neighbours(*place) {
                    assert!(tiles.contains_key(&next), "{name}: a hole beside {place:?}");
                }
            }
            assert!(
                !text.lines().any(|line| line.starts_with("height ")),
                "{name}: the AHN has no sheet of it, so a height line is made up"
            );
        }
    }
}
