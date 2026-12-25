//! `cargo run -p atrium-earshot --example heard -- --coast dutch --size 30x26 --seed 1 --wind 6,225 --waves 1.0 --rain 3
//! --sun 50` prints the start map as text with a few listener places marked, and under it what is heard at each.

use std::collections::HashMap;
use std::time::Instant;

use atrium_earshot::{Air, Bed, BedKind, Earshot, HeldVoices, Listener, Sea};
use atrium_tiles::{Coast, Place, Start, TileKind, TileMap};

const EYE_HEIGHT_METRES: f64 = 1.7;

fn option(name: &str, fallback: &str) -> String {
    let arguments: Vec<String> = std::env::args().collect();
    arguments
        .iter()
        .position(|argument| argument == name)
        .and_then(|at| arguments.get(at + 1))
        .cloned()
        .unwrap_or_else(|| fallback.to_owned())
}

/// The first place of the map that `wanted` accepts, going by how close it is to `preferred`.
fn closest(
    tiles: &HashMap<Place, TileKind>,
    preferred: (f64, f64),
    wanted: impl Fn(Place, TileKind) -> bool,
) -> Option<Place> {
    tiles
        .iter()
        .filter(|(place, kind)| wanted(**place, **kind))
        .map(|(place, _)| *place)
        .min_by(|first, second| {
            let distance = |place: &Place| {
                let (east, north) = place.centre();
                (east - preferred.0).hypot(north - preferred.1)
            };
            distance(first)
                .total_cmp(&distance(second))
                .then(first.cmp(second))
        })
}

fn beside_the_sea(tiles: &HashMap<Place, TileKind>, place: Place) -> bool {
    let centre = place.centre();
    let corners = place.corners();
    (0..6).any(|side| {
        let middle = (
            (corners[side].0 + corners[(side + 1) % 6].0) / 2.0,
            (corners[side].1 + corners[(side + 1) % 6].1) / 2.0,
        );
        let across = Place::at(2.0 * middle.0 - centre.0, 2.0 * middle.1 - centre.1);
        tiles.get(&across).is_some_and(|kind| kind.is_sea())
    })
}

fn level_text(bed: Option<Bed>) -> String {
    bed.map_or("-".to_owned(), |bed| format!("{:.0}", bed.level_db_spl))
}

fn main() {
    let coast = Coast::from_name(&option("--coast", "dutch")).expect("--coast dutch|chalk|cornish");
    let size = option("--size", "30x26");
    let (columns, rows) = size.split_once('x').expect("--size <columns>x<rows>");
    let seed: u64 = option("--seed", "1").parse().expect("--seed <number>");
    let wind = option("--wind", "6,225");
    let (speed, from) = wind
        .split_once(',')
        .expect("--wind <metres per second>,<degrees>");
    let air = Air {
        rain: option("--rain", "0").parse().expect("--rain <mm an hour>"),
        ..Air::steady(
            speed.parse().expect("a wind speed"),
            from.parse().expect("a bearing"),
        )
    };
    let sea = Sea {
        significant_wave_height: option("--waves", "1.0").parse().expect("--waves <metres>"),
    };
    let sun: f64 = option("--sun", "50").parse().expect("--sun <degrees>");
    let start = Start::new(
        columns.parse().expect("columns"),
        rows.parse().expect("rows"),
    )
    .expect("a start map")
    .with_coast(coast);
    let map = TileMap::started(&start, seed);
    let began = Instant::now();
    let earshot = Earshot::new(&map);
    let reading = began.elapsed();

    let tiles: HashMap<Place, TileKind> = map.places().collect();
    let count = tiles.len() as f64;
    let middle = tiles.keys().fold((0.0, 0.0), |sum, place| {
        let (east, north) = place.centre();
        (sum.0 + east / count, sum.1 + north / count)
    });
    // A on the beach, B, C and D walking straight away from the sea, E the furthest tile, F in a wood.
    let mut places: Vec<(&str, Place)> = Vec::new();
    let beach = closest(&tiles, middle, |place, kind| {
        matches!(kind, TileKind::Sand | TileKind::Chalk | TileKind::Slate)
            && beside_the_sea(&tiles, place)
    });
    if let Some(beach) = beach {
        places.push(("A shore", beach));
        let (east, north) = beach.centre();
        let listener = Listener {
            east,
            north,
            height: EYE_HEIGHT_METRES,
        };
        let surf = earshot
            .heard(listener, air, sea)
            .into_iter()
            .find(|bed| bed.kind == BedKind::Surf);
        if let Some(surf) = surf {
            let (sine, cosine) = surf.bearing_degrees.to_radians().sin_cos();
            for (name, metres) in [
                ("B +100 m", 100.0),
                ("C +250 m", 250.0),
                ("D +500 m", 500.0),
            ] {
                let place = Place::at(east - sine * metres, north - cosine * metres);
                if tiles.contains_key(&place) {
                    places.push((name, place));
                }
            }
        }
        let furthest = tiles
            .keys()
            .filter(|place| !tiles[place].is_water())
            .max_by(|first, second| {
                let distance = |place: &Place| {
                    let (other_east, other_north) = place.centre();
                    (other_east - east).hypot(other_north - north)
                };
                distance(first)
                    .total_cmp(&distance(second))
                    .then(first.cmp(second))
            });
        if let Some(furthest) = furthest {
            places.push(("E far end", *furthest));
        }
    }
    if let Some(wood) = closest(&tiles, middle, |_, kind| kind == TileKind::Wood) {
        places.push(("F wood", wood));
    }

    // The map in its text form, each listener's letter over its tile's code.
    for (row, line) in (0..).zip(map.to_string().lines()) {
        let indent = line.len() - line.trim_start().len();
        let mut tokens: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
        for (name, place) in &places {
            if place.row() == row {
                if let Some(token) = tokens.get_mut(place.column() as usize) {
                    *token = format!("{}{}", &name[..1], &name[..1]);
                }
            }
        }
        println!("{}{}", &line[..indent], tokens.join(" "));
    }

    println!(
        "\n{} {size} seed {seed}, wind {speed} m/s from {from}, waves {} m; map read in {reading:?}",
        coast.name(),
        sea.significant_wave_height
    );
    println!("place      tile      shore m  surf from  width  surf dB(A)  wind dB(A)  rain dB(A)  near: from, width, dB(A)");
    for (name, place) in places {
        let (east, north) = place.centre();
        let listener = Listener {
            east,
            north,
            height: EYE_HEIGHT_METRES,
        };
        let beds = earshot.heard(listener, air, sea);
        let calling: Vec<String> = earshot
            .voices(listener, air, sun, &[], &beds, &mut HeldVoices::default())
            .iter()
            .map(|voice| {
                format!(
                    "{:?} {:.0}, {:.0} m, {:.0}",
                    voice.caller.kind,
                    voice.bearing_degrees,
                    voice.distance_metres,
                    voice.level_db_spl
                )
            })
            .collect();
        let surf = beds.iter().copied().find(|bed| bed.kind == BedKind::Surf);
        let wind = beds.iter().copied().find(|bed| bed.kind == BedKind::Wind);
        let rain = beds.iter().copied().find(|bed| bed.kind == BedKind::Rain);
        let (distance, bearing, width) =
            surf.map_or(("-".to_owned(), "-".to_owned(), "-".to_owned()), |bed| {
                (
                    format!("{:.0}", bed.distance_metres),
                    format!("{:.0}", bed.bearing_degrees),
                    format!("{:.0}", bed.width_degrees),
                )
            });
        let near: Vec<String> = beds
            .iter()
            .filter(|bed| !matches!(bed.kind, BedKind::Surf | BedKind::Wind | BedKind::Rain))
            .map(|bed| {
                format!(
                    "{:?} {:.0}, {:.0}, {:.0}",
                    bed.kind, bed.bearing_degrees, bed.width_degrees, bed.level_db_spl
                )
            })
            .collect();
        println!(
            "{name:<10} {:<9} {distance:>7}  {bearing:>9}  {width:>5}  {:>10}  {:>10}  {:>10}  {}",
            tiles[&place].name(),
            level_text(surf),
            level_text(wind),
            level_text(rain),
            near.join("; "),
        );
        if !calling.is_empty() {
            println!(
                "           calling, from, distance, dB(A): {}",
                calling.join("; ")
            );
        }
    }
}
