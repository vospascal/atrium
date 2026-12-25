//! What must hold of the creatures that are heard, over many maps.

use std::collections::{HashMap, HashSet};

use atrium_tiles::{Coast, Place, Start, TileKind, TileMap};

use crate::choice::HOLD_DECIBELS;
use crate::earshot::LEAST_LEVEL_DECIBELS;
use crate::tests::{at, start_maps, wind, CALM, METRE_SEA};
use crate::voices::{
    seen_apart_degrees, voice, COVERED_DECIBELS, MOST_VOICES, ONE_VOICE_DEGREES, TWO_VOICES_DEGREES,
};
use crate::{Air, Bed, Caller, Earshot, Held, HeldVoices, Listener, Voice, VoiceKind};

const DAY: f64 = 40.0;
const NIGHT: f64 = -12.0;
const SONGBIRDS: [VoiceKind; 4] = [
    VoiceKind::Blackbird,
    VoiceKind::Robin,
    VoiceKind::BlueTit,
    VoiceKind::Dunnock,
];

fn plain(code: &str) -> TileMap {
    TileMap::parse(&vec![[code; 30].join(" "); 30].join("\n")).unwrap()
}

fn middle() -> Listener {
    let (east, north) = Place::new(15, 15).centre();
    at(east, north)
}

/// What is heard by one who was not there before.
fn first_heard(earshot: &Earshot, listener: Listener, air: Air, sun: f64) -> Vec<Voice> {
    let mut held = HeldVoices::default();
    earshot.voices(listener, air, sun, &[], &[], &mut held)
}

fn kinds(voices: &[Voice]) -> HashSet<VoiceKind> {
    voices.iter().map(|voice| voice.caller.kind).collect()
}

fn gull(name: u64, east: f64, north: f64, height: f64) -> Caller {
    Caller {
        kind: VoiceKind::Gull,
        name,
        east,
        north,
        height,
    }
}

#[test]
fn every_singer_of_every_start_map_has_its_ground_and_its_distance() {
    let mut counted: HashMap<(&str, VoiceKind), usize> = HashMap::new();
    for (name, map) in start_maps() {
        let tiles: HashMap<Place, TileKind> = map.places().collect();
        let earshot = Earshot::new(&map);
        let singers = &earshot.singers;
        for (index, singer) in singers.iter().enumerate() {
            let kind = tiles[&Place::at(singer.east, singer.north)];
            let right = match singer.kind {
                VoiceKind::Gull => false,
                VoiceKind::Frog => {
                    matches!(kind, TileKind::Pond | TileKind::Ditch | TileKind::Marsh)
                }
                VoiceKind::Cricket => matches!(kind, TileKind::Heath | TileKind::Hay),
                _ => matches!(
                    kind,
                    TileKind::Wood | TileKind::Carr | TileKind::Orchard | TileKind::Willows
                ),
            };
            assert!(right, "{name}: {singer:?} on {kind:?}");
            for other in &singers[index + 1..] {
                let apart = (other.east - singer.east).hypot(other.north - singer.north);
                assert!(
                    other.kind != singer.kind || apart >= 70.0,
                    "{name}: {apart}"
                );
            }
            let coast = name.split(' ').next().unwrap();
            let coast = Coast::from_name(coast).unwrap().name();
            *counted.entry((coast, singer.kind)).or_default() += 1;
        }
        let woods = tiles.values().any(|kind| *kind == TileKind::Wood);
        assert!(!woods || singers.iter().any(|one| one.kind == VoiceKind::Robin));
        // read again it is the same
        assert_eq!(singers, &Earshot::new(&map).singers);
    }
    println!("{counted:?}");
}

#[test]
fn a_painted_tile_moves_only_the_singers_round_it() {
    let start = Start::new(44, 36).unwrap().with_coast(Coast::Dutch);
    let map = TileMap::started(&start, 3);
    let painted = Place::new(18, 22);
    let text: Vec<(Place, TileKind)> = map.places().collect();
    let of = |painted_too: bool| {
        let tiles = text
            .iter()
            .map(|(place, kind)| {
                let wood = painted_too && *place == painted;
                (*place, if wood { TileKind::Wood } else { *kind })
            })
            .collect();
        crate::singers::find(&tiles)
    };
    let (before, after) = (of(false), of(true));
    let (east, north) = painted.centre();
    let mut changed = 0;
    for (one, others) in before
        .iter()
        .map(|one| (one, &after))
        .chain(after.iter().map(|one| (one, &before)))
    {
        if !others.contains(one) {
            changed += 1;
            let far = (one.east - east).hypot(one.north - north);
            assert!(far < 160.0, "{one:?} is {far} m off");
        }
    }
    assert!(changed > 0);
}

#[test]
fn a_call_falls_six_decibels_a_doubling_with_the_air_on_top_and_more_against_the_wind() {
    let earshot = Earshot::new(&plain("sa"));
    let here = middle();
    let level = |metres: f64, air: Air| {
        let gulls = [gull(1, here.east, here.north + metres, here.height)];
        let mut held = HeldVoices::default();
        let heard = earshot.voices(here, air, DAY, &gulls, &[], &mut held);
        heard.first().map(|voice| voice.level_db_spl)
    };
    let near = |metres: f64, expected: f64| {
        let level = level(metres, CALM).unwrap();
        assert!((level - expected).abs() < 0.01, "{metres} m: {level}");
    };
    near(1.0, 70.6);
    near(10.0, 50.6 - 0.05);
    near(100.0, 30.6 - 0.46);
    assert_eq!(level(400.0, CALM), None, "under 20 dB(A)");
    // the gull is to the north: a wind from the south carries its call away
    let with = level(100.0, wind(6.0, 0.0)).unwrap();
    let against = level(100.0, wind(6.0, 180.0)).unwrap();
    assert!((with - 30.14).abs() < 0.01 && against < with - 1.0);
}

#[test]
fn nobody_sings_in_heavy_rain_or_a_gale_and_each_has_its_hours() {
    let start = Start::new(44, 36).unwrap().with_coast(Coast::Dutch);
    let earshot = Earshot::new(&TileMap::started(&start, 1));
    // whoever is heard somewhere on the map
    let everywhere = |air: Air, sun: f64| {
        let mut all = HashSet::new();
        for singer in &earshot.singers {
            all.extend(kinds(&first_heard(
                &earshot,
                at(singer.east + 5.0, singer.north),
                air,
                sun,
            )));
        }
        all
    };
    let songbirds: HashSet<VoiceKind> = SONGBIRDS.into_iter().collect();
    let day = everywhere(wind(4.0, 225.0), DAY);
    assert!(day.is_superset(&songbirds), "{day:?}");
    assert!(!day.contains(&VoiceKind::Cricket));
    let night = everywhere(wind(4.0, 225.0), NIGHT);
    assert!(night.is_disjoint(&songbirds), "{night:?}");
    // the robin and the blackbird before the blue tit
    let dawn = everywhere(wind(4.0, 225.0), -5.0);
    assert!(dawn.contains(&VoiceKind::Robin) && !dawn.contains(&VoiceKind::BlueTit));
    assert!(everywhere(wind(17.5, 225.0), DAY).is_empty(), "a gale");
    let downpour = Air {
        rain: 10.0,
        ..wind(4.0, 225.0)
    };
    assert!(everywhere(downpour, DAY).is_empty() && everywhere(downpour, NIGHT).is_empty());
}

#[test]
fn a_wind_about_the_limit_does_not_turn_the_song_on_and_off() {
    let earshot = Earshot::new(&plain("wo"));
    let mut held = HeldVoices::default();
    let mut turns = 0;
    let mut sang = true;
    for step in 0..2000 {
        let speed = 11.0 + 0.8 * (f64::from(step) / 20.0).sin();
        let voices = earshot.voices(middle(), wind(speed, 225.0), DAY, &[], &[], &mut held);
        turns += u32::from(voices.is_empty() == sang);
        sang = !voices.is_empty();
    }
    assert_eq!(turns, 1, "it stops once and waits for less wind");
}

/// Whether what was chosen is the loudest there is: whoever is left out is under what the beds leave to be heard, or
/// one with a louder of its kind, or no louder than the softest chosen, each within the hold.
fn check_the_loudest(all: &[Voice], chosen: &[Voice], beds: &[Bed], what: &str) {
    let beds: f64 = beds
        .iter()
        .map(|bed| 10f64.powf(bed.level_db_spl / 10.0))
        .sum();
    let least = LEAST_LEVEL_DECIBELS.max(10.0 * beds.log10() - COVERED_DECIBELS);
    assert!(chosen.len() <= MOST_VOICES);
    let softest = chosen
        .iter()
        .map(|voice| voice.level_db_spl)
        .fold(f64::INFINITY, f64::min);
    assert!(chosen.is_empty() || softest >= least - HOLD_DECIBELS);
    for voice in all.iter().filter(|voice| voice.level_db_spl >= least) {
        if chosen.iter().any(|one| one.caller == voice.caller) {
            continue;
        }
        let full = chosen.len() == MOST_VOICES && voice.level_db_spl <= softest + HOLD_DECIBELS;
        let one_with_another = chosen.iter().any(|one| {
            one.caller.kind == voice.caller.kind
                && one.level_db_spl >= voice.level_db_spl - HOLD_DECIBELS
                && seen_apart_degrees(one, voice) < TWO_VOICES_DEGREES
        });
        assert!(full || one_with_another, "{what}: {voice:?} is left out");
    }
    for (index, one) in chosen.iter().enumerate() {
        for other in &chosen[index + 1..] {
            assert!(
                one.caller.kind != other.caller.kind
                    || seen_apart_degrees(one, other) >= ONE_VOICE_DEGREES,
                "{what}: {one:?} and {other:?} are one"
            );
        }
    }
}

/// A walk of 200 s across every start map, by day and by night, a few gulls circling over it: the chosen are the
/// loudest at every step, and none comes and goes in a moment.
#[test]
fn over_every_start_map_a_walker_hears_the_loudest_and_nothing_flickers() {
    const TICKS: usize = 400;
    const TICK_SECONDS: f64 = 0.5;
    #[derive(Default, Debug)]
    struct Walked {
        walks: usize,
        most: usize,
        full: usize,
        ticks: usize,
        heard: usize,
        comes_and_goes: usize,
        shortest_stay: Option<usize>,
        shortest_away: Option<usize>,
    }
    let walk = |name: &str, map: &TileMap, walked: &mut Walked| {
        let earshot = Earshot::new(map);
        let centres: Vec<(f64, f64)> = map.places().map(|(place, _)| place.centre()).collect();
        let (first, last) = (centres[0], centres[centres.len() - 1]);
        let middle = ((first.0 + last.0) / 2.0, (first.1 + last.1) / 2.0);
        let length = (last.0 - first.0).hypot(last.1 - first.1);
        let share = (1.4 * TICK_SECONDS * TICKS as f64 / length).min(1.0);
        for (sun, speed) in [(DAY, 2.0), (NIGHT, 0.0)] {
            walked.walks += 1;
            let (mut beds_held, mut held) = (Held::default(), HeldVoices::default());
            let mut stays: HashMap<(VoiceKind, u64), Vec<bool>> = HashMap::new();
            for tick in 0..TICKS {
                let along = (tick as f64 / TICKS as f64 - 0.5) * share;
                let listener = at(
                    middle.0 + (last.0 - first.0) * along,
                    middle.1 + (last.1 - first.1) * along,
                );
                // five gulls, each round a place of its own at 8 m/s on a circle of 18 m
                let gulls: Vec<Caller> = (0..5)
                    .map(|bird| {
                        let turned = tick as f64 * TICK_SECONDS * 8.0 / 18.0 + bird as f64;
                        gull(
                            bird,
                            middle.0 + 60.0 * bird as f64 - 100.0 + 18.0 * turned.cos(),
                            middle.1 + 40.0 * bird as f64 - 60.0 + 18.0 * turned.sin(),
                            25.0,
                        )
                    })
                    .collect();
                let air = wind(speed, 225.0);
                let beds = earshot.follow(listener, air, METRE_SEA, &mut beds_held);
                let chosen = earshot.voices(listener, air, sun, &gulls, &beds, &mut held);
                if tick % 10 == 0 {
                    let awake: HashSet<VoiceKind> = if sun == DAY {
                        [&SONGBIRDS[..], &[VoiceKind::Gull, VoiceKind::Frog]]
                            .concat()
                            .into_iter()
                            .collect()
                    } else {
                        [VoiceKind::Gull, VoiceKind::Frog, VoiceKind::Cricket].into()
                    };
                    let all: Vec<Voice> = earshot
                        .singers
                        .iter()
                        .chain(&gulls)
                        .filter(|caller| awake.contains(&caller.kind))
                        .map(|caller| voice(*caller, listener, air))
                        .collect();
                    check_the_loudest(&all, &chosen, &beds, name);
                }
                walked.ticks += 1;
                walked.heard += chosen.len();
                walked.most = walked.most.max(chosen.len());
                walked.full += usize::from(chosen.len() == MOST_VOICES);
                for voice in &chosen {
                    let own = (voice.caller.kind, voice.caller.name);
                    stays.entry(own).or_insert_with(|| vec![false; TICKS])[tick] = true;
                }
            }
            for line in stays.values() {
                let runs: Vec<&[bool]> = line.chunk_by(|one, other| one == other).collect();
                for run in runs.iter().skip(1).rev().skip(1) {
                    walked.comes_and_goes += 1;
                    let shortest = if run[0] {
                        &mut walked.shortest_stay
                    } else {
                        &mut walked.shortest_away
                    };
                    *shortest = Some(shortest.map_or(run.len(), |least| least.min(run.len())));
                }
            }
        }
    };
    let maps: Vec<(String, TileMap)> = start_maps().collect();
    let mut all = Walked::default();
    std::thread::scope(|scope| {
        let parts: Vec<_> = (0..6)
            .map(|first| maps.iter().skip(first).step_by(6))
            .map(|part| {
                scope.spawn(move || {
                    let mut walked = Walked::default();
                    for (name, map) in part {
                        walk(name, map, &mut walked);
                    }
                    walked
                })
            })
            .collect();
        for part in parts {
            let part = part.join().unwrap();
            let least = |one: Option<usize>, other: Option<usize>| match (one, other) {
                (Some(one), Some(other)) => Some(one.min(other)),
                (one, other) => one.or(other),
            };
            all.walks += part.walks;
            all.most = all.most.max(part.most);
            all.full += part.full;
            all.ticks += part.ticks;
            all.heard += part.heard;
            all.comes_and_goes += part.comes_and_goes;
            all.shortest_stay = least(all.shortest_stay, part.shortest_stay);
            all.shortest_away = least(all.shortest_away, part.shortest_away);
        }
    });
    println!("{all:?}");
    // two seconds: twice as long as a voice takes to fade
    for shortest in [all.shortest_stay, all.shortest_away].into_iter().flatten() {
        assert!(shortest as f64 * TICK_SECONDS >= 2.0, "{all:?}");
    }
}
