//! The water on the ground of the map, place by place: a coarse map that remembers the rain. Every `CELL` metres hold
//! what `weather::GroundWater` says of them; the rain that falls there, what the soil takes and what sun and wind dry
//! change it as the day's clock goes on, a slice of the map in each frame. A map that is opened, or put at another
//! time, gets the ground the hours before that time made (`History`), so a picture is repeatable.
//!
//! No graphics type is here: the renderer uploads `Seen`, and the shaders read it (`wet.wgsl`).

use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;

use atrium_tiles::{Grounds, Piece, TileKind};

use crate::derived::Worker;
use crate::weather::{self, GroundWater, Showers, Weather};

/// A cell's side in metres: two to a tile (29 m), so that a pasture and the sand beside it dry apart, while the soft
/// step between cells is no wider than a bank; and eight to a piece, so that a piece owns its cells.
pub const CELL: f64 = 16.0;
/// Cells along a piece's side.
pub const ALONG: usize = (Piece::SIDE / CELL) as usize;
const IN_A_PIECE: usize = ALONG * ALONG;
/// The most cells a side the shaders hold (`WET_ACROSS` in `shower.wgsl`): 8 km of land.
pub const MOST_ALONG: u32 = 512;
/// How many pieces are taken on in one frame. The most a frame costs is this many times a piece's cells
/// (`a_slice_takes_...` measures it).
const SLICE: usize = 10;

/// How fast ground of a kind takes water, in mm an hour (the soils' steady infiltration in FAO, "Irrigation water
/// management: infiltration": under 30 for sand, 20 to 30 for sandy loam, 10 to 20 for loam, 5 to 10 for clay loam, 1
/// to 5 for clay). Which soil a kind of the map lies on is the map's own (a polder's clay, a wood's loam, the dunes);
/// dune sand itself takes any rain there is (its conductivity is metres a day); peat is full to its top.
fn drains(kind: TileKind) -> f32 {
    match kind {
        TileKind::Pasture | TileKind::Meadow | TileKind::Hay | TileKind::Dike => 7.0,
        TileKind::Damp => 2.0,
        TileKind::Crop | TileKind::Orchard => 10.0,
        TileKind::Wood | TileKind::Willows => 20.0,
        TileKind::Bulbs | TileKind::Heath | TileKind::Chalk => 28.0,
        TileKind::Sand => 300.0,
        TileKind::Carr => 3.0,
        TileKind::Bog | TileKind::Marsh => 1.0,
        TileKind::Slate => 0.0,
        TileKind::Lake
        | TileKind::Sea
        | TileKind::Pond
        | TileKind::Stream
        | TileKind::Ditch
        | TileKind::Canal => 7.0,
    }
}

/// How fast each cell of a piece takes water, row by row from the north west.
pub type Drains = Arc<[f32]>;

/// The drains of a piece on whose metre grid `grounds` says the kinds; a polder's clay where nothing says any.
pub fn drains_of(grounds: Option<&Grounds>) -> Drains {
    const LOOKED_AT: [usize; 4] = [2, 6, 10, 14];
    let cell = CELL as usize;
    (0..IN_A_PIECE)
        .map(|index| {
            let (column, row) = (index % ALONG * cell, index / ALONG * cell);
            let mut sum = 0.0;
            for down in LOOKED_AT {
                for right in LOOKED_AT {
                    let kind = grounds.and_then(|grounds| grounds.at(column + right, row + down));
                    sum += drains(kind.unwrap_or(TileKind::Pasture));
                }
            }
            sum / (LOOKED_AT.len() * LOOKED_AT.len()) as f32
        })
        .collect()
}

/// A stretch of time in which the weather is taken as one: how long, the rain and where it fell, and how fast it dried.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stretch {
    pub hours: f64,
    pub showers: Showers,
    pub dries: f64,
}

impl Stretch {
    /// `hours` round `hour` of the day in `weather`, whose clouds have drifted `drift`.
    pub fn of(hours: f64, weather: &Weather, hour: f64, drift: [f32; 4]) -> Stretch {
        Stretch {
            hours,
            showers: Showers::of(weather, drift),
            dries: weather::dries(weather, hour),
        }
    }
}

/// The stretches before a moment, the oldest first: the ground was dry before them.
pub type History = Vec<Stretch>;

/// The north west and the size of the cells' picture, the picture itself (four bytes a cell, `GroundWater::bytes`)
/// and which it is: another number, another picture.
#[derive(Debug, Clone, PartialEq)]
pub struct Seen {
    pub west: f64,
    pub north: f64,
    pub across: u32,
    pub down: u32,
    pub bytes: Arc<Vec<u8>>,
    pub number: u64,
    /// The rows that are not as in the picture before this one.
    pub rows: std::ops::Range<u32>,
}

impl Seen {
    /// Where it lies, for the shaders: its west and north, and how many metres it is across and down.
    pub fn placed(&self) -> [f32; 4] {
        let metres = |cells: u32| (f64::from(cells.min(MOST_ALONG)) * CELL) as f32;
        [
            self.west as f32,
            self.north as f32,
            metres(self.across),
            metres(self.down),
        ]
    }
}

#[derive(Debug, Clone)]
struct Held {
    drains: Drains,
    water: [GroundWater; IN_A_PIECE],
    /// The hours of the map's clock its water is of.
    at: f64,
    /// The hours before now have not been worked out for it.
    unsettled: bool,
}

type Settled = Vec<(Piece, [GroundWater; IN_A_PIECE])>;

#[derive(Debug, Default)]
pub struct WetGround {
    pieces: BTreeMap<Piece, Held>,
    /// The hours that have gone by for the map's ground.
    clock: f64,
    /// The piece the last slice stopped before.
    next: Option<Piece>,
    /// Whether any of the pieces has water on it.
    wet: bool,
    seen: Option<Seen>,
    /// The past that the worker is working out, and the clock it is for.
    settling: Option<(f64, Receiver<Settled>)>,
}

impl WetGround {
    pub fn insert(&mut self, piece: Piece, drains: Drains) {
        match self.pieces.get_mut(&piece) {
            // the same ground painted again: the water on it stays
            Some(held) => held.drains = drains,
            None => {
                self.pieces.insert(
                    piece,
                    Held {
                        drains,
                        water: [GroundWater::default(); IN_A_PIECE],
                        at: self.clock,
                        unsettled: true,
                    },
                );
                self.seen = None;
            }
        }
    }

    pub fn remove(&mut self, piece: Piece) {
        if self.pieces.remove(&piece).is_some() {
            self.seen = None;
        }
    }

    /// The ground is another time's: what the hours before it left is to be worked out again.
    pub fn unsettle(&mut self) {
        for held in self.pieces.values_mut() {
            held.unsettled = true;
        }
        self.settling = None;
    }

    pub fn is_unsettled(&self) -> bool {
        self.pieces.values().any(|held| held.unsettled)
    }

    /// Works the past out now for every piece that asks for it, and waits for it.
    pub fn settle(&mut self, history: &History) {
        self.settling = None;
        let settled = settled(&self.unsettled(), history);
        self.take(self.clock, settled);
    }

    fn unsettled(&self) -> Vec<(Piece, Drains)> {
        self.pieces
            .iter()
            .filter(|(_, held)| held.unsettled)
            .map(|(piece, held)| (*piece, held.drains.clone()))
            .collect()
    }

    fn take(&mut self, clock: f64, settled: Settled) {
        for (piece, water) in settled {
            if let Some(held) = self.pieces.get_mut(&piece) {
                held.water = water;
                held.at = clock;
                held.unsettled = false;
            }
        }
        self.wet = self.any_water();
        self.seen = None;
        self.draw_again();
    }

    /// `now` is how the weather is, and its hours have gone by since the last frame: the next slice of the map is
    /// brought up to now. Pieces with no past yet have it worked out by `worker` from what `history` gives, or here
    /// where there is none.
    pub fn step(
        &mut self,
        now: &Stretch,
        worker: Option<&Worker>,
        history: impl FnOnce() -> History + Send + 'static,
    ) {
        self.clock += now.hours;
        match &self.settling {
            Some((clock, settling)) => match settling.try_recv() {
                Ok(settled) => {
                    let clock = *clock;
                    self.settling = None;
                    self.take(clock, settled);
                }
                Err(TryRecvError::Disconnected) => self.settling = None,
                Err(TryRecvError::Empty) => {}
            },
            None if self.is_unsettled() => {
                let asked = self.unsettled();
                match worker {
                    Some(worker) => {
                        let settling = worker.run(move || settled(&asked, &history()));
                        self.settling = Some((self.clock, settling));
                    }
                    None => self.take(self.clock, settled(&asked, &history())),
                }
            }
            None => {}
        }
        if !now.showers.any() && !self.wet {
            // a dry day: nothing to do, and nothing is behind
            for held in self.pieces.values_mut().filter(|_| now.hours > 0.0) {
                held.at = self.clock;
            }
            return;
        }
        let mut slice: Vec<Piece> = self
            .next
            .map(|from| self.pieces.range(from..))
            .unwrap_or_else(|| self.pieces.range(..))
            .take(SLICE + 1)
            .map(|(piece, _)| *piece)
            .collect();
        // the end of a round of the map: is it still wet anywhere
        self.next = (slice.len() > SLICE).then(|| slice[SLICE]);
        slice.truncate(SLICE);
        for piece in &slice {
            let held = self.pieces.get_mut(piece).expect("it was just listed");
            let passed = Stretch {
                hours: self.clock - held.at,
                ..*now
            };
            held.at = self.clock;
            for (index, water) in held.water.iter_mut().enumerate() {
                *water = later(*water, middle(*piece, index), held.drains[index], &passed);
            }
        }
        self.wet |= now.showers.any();
        self.show(&slice);
        self.draw_again();
        if self.next.is_none() {
            self.wet = now.showers.any() || self.any_water();
        }
    }

    fn any_water(&self) -> bool {
        self.pieces
            .values()
            .any(|held| held.water.iter().any(|water| !water.is_dry()))
    }

    /// The rest of the map is brought up to now too: for a picture, which is not drawn again.
    pub fn catch_up(&mut self, now: &Stretch) {
        while self.next.is_some() {
            self.step(&Stretch { hours: 0.0, ..*now }, None, Vec::new);
        }
    }

    /// Writes the cells of `changed` into the picture.
    fn show(&mut self, changed: &[Piece]) {
        let Some(seen) = &mut self.seen else {
            return;
        };
        let first_row = |piece: &Piece| ((seen.north - piece.corner().1) / CELL).round() as u32;
        let rows = changed.iter().map(first_row);
        let (Some(first), Some(last)) = (rows.clone().min(), rows.max()) else {
            return;
        };
        let bytes = Arc::make_mut(&mut seen.bytes);
        for piece in changed {
            if let Some(held) = self.pieces.get(piece) {
                write(bytes, (seen.west, seen.north, seen.across), *piece, held);
            }
        }
        seen.rows = first..last + ALONG as u32;
        seen.number += 1;
    }

    /// The picture of the water, or none where the ground is dry all over.
    pub fn seen(&self) -> Option<&Seen> {
        self.seen.as_ref().filter(|_| self.wet)
    }

    /// Makes the picture where a piece came or went, or another past.
    fn draw_again(&mut self) {
        if self.seen.is_none() && self.wet && !self.pieces.is_empty() {
            let corners = || self.pieces.keys().map(|piece| piece.corner());
            let west = corners().map(|at| at.0).fold(f64::MAX, f64::min);
            let east = corners().map(|at| at.0).fold(f64::MIN, f64::max) + Piece::SIDE;
            let north = corners().map(|at| at.1).fold(f64::MIN, f64::max);
            let south = corners().map(|at| at.1).fold(f64::MAX, f64::min) - Piece::SIDE;
            let (across, down) = (
                ((east - west) / CELL).round() as u32,
                ((north - south) / CELL).round() as u32,
            );
            let mut bytes = vec![0; (4 * across * down) as usize];
            for (piece, held) in &self.pieces {
                write(&mut bytes, (west, north, across), *piece, held);
            }
            // a number no picture before this one had
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
            self.seen = Some(Seen {
                west,
                north,
                across,
                down,
                bytes: Arc::new(bytes),
                number: NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed) << 32,
                rows: 0..down,
            });
        }
    }

    /// The water at a place of the map, if there is ground.
    pub fn at(&self, east: f64, north: f64) -> Option<GroundWater> {
        let piece = Piece::at(east, north);
        let held = self.pieces.get(&piece)?;
        let (west, top) = piece.corner();
        let along = |metres: f64| ((metres / CELL).max(0.0) as usize).min(ALONG - 1);
        Some(held.water[along(top - north) * ALONG + along(east - west)])
    }
}

/// The middle of a cell of a piece, in metres east and north.
fn middle(piece: Piece, index: usize) -> [f64; 2] {
    let (west, north) = piece.corner();
    [
        west + ((index % ALONG) as f64 + 0.5) * CELL,
        north - ((index / ALONG) as f64 + 0.5) * CELL,
    ]
}

fn later(water: GroundWater, [east, north]: [f64; 2], drains: f32, over: &Stretch) -> GroundWater {
    let rain = over.showers.rain_at([east, north, 0.0]);
    if rain == 0.0 && water.is_dry() {
        return water;
    }
    water.after(over.hours, rain, f64::from(drains), over.dries)
}

fn write(bytes: &mut [u8], (west, north, across): (f64, f64, u32), piece: Piece, held: &Held) {
    let corner = piece.corner();
    let column = ((corner.0 - west) / CELL).round() as usize;
    let row = ((north - corner.1) / CELL).round() as usize;
    for (index, water) in held.water.iter().enumerate() {
        let at = 4 * ((row + index / ALONG) * across as usize + column + index % ALONG);
        bytes[at..at + 4].copy_from_slice(&water.bytes());
    }
}

/// What `history` leaves on dry ground of these pieces, worked out by all the cores.
fn settled(pieces: &[(Piece, Drains)], history: &History) -> Settled {
    let mut done = Vec::with_capacity(pieces.len());
    crate::parallel::in_finishing_order(
        pieces,
        crate::parallel::default_threads(),
        &std::sync::atomic::AtomicBool::new(false),
        |(piece, drains)| {
            std::array::from_fn(|index| {
                let place = middle(*piece, index);
                history
                    .iter()
                    .fold(GroundWater::default(), |water, stretch| {
                        later(water, place, drains[index], stretch)
                    })
            })
        },
        |(piece, _), water| done.push((*piece, water)),
    );
    done
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weather::{Moment, Pins, Running};
    use std::time::Instant;

    /// A map of `side` pieces a side, of clay but for a strip of sand along its west.
    fn ground(side: i32) -> WetGround {
        let mut ground = WetGround::default();
        for piece in (0..side * side).map(|at| Piece::new(at % side, at / side)) {
            let takes = if piece.column() == 0 { 300.0 } else { 7.0 };
            ground.insert(piece, vec![takes; IN_A_PIECE].into());
        }
        ground
    }

    fn showery() -> Weather {
        Pins::parse("rain=8,showery=1,wind_speed=8,wind_from=250,temperature=14,humidity=0.8")
            .unwrap()
            .still()
    }

    fn stretch(weather: &Weather, hours: f64, gone: f64) -> Stretch {
        let gone = (12.0 * 3600.0 * gone) as f32;
        Stretch::of(hours, weather, 13.0, [gone, 0.0, gone, 0.1 * gone])
    }

    #[test]
    fn a_slice_takes_no_more_than_its_pieces_and_little_time_on_a_large_map() {
        // 100 by 100 tiles are some 23 pieces a side
        let mut ground = ground(23);
        ground.settle(&Vec::new());
        let weather = showery();
        let mut longest = 0.0_f64;
        let mut sum = 0.0;
        for frame in 0..300 {
            let before: Vec<f64> = ground.pieces.values().map(|held| held.at).collect();
            let now = stretch(&weather, 1.0 / 60.0, f64::from(frame) / 60.0);
            let began = Instant::now();
            ground.step(&now, None, Vec::new);
            let took = began.elapsed().as_secs_f64() * 1000.0;
            sum += took;
            if frame > 0 {
                longest = longest.max(took);
            }
            let changed = ground
                .pieces
                .values()
                .zip(before)
                .filter(|(held, before)| held.at != *before)
                .count();
            assert!(changed <= SLICE, "{changed}");
        }
        println!("a step takes {:.3} ms, at most {longest:.3}", sum / 300.0);
    }

    #[test]
    fn a_dry_day_leaves_nothing_to_draw_and_a_shower_leaves_some_wet_and_some_dry() {
        let mut ground = ground(30);
        ground.settle(&vec![stretch(&Weather::default(), 1.0, 0.0)]);
        assert!(ground.seen().is_none());
        let weather = showery();
        // six minutes of rain, at a dozen times
        let (mut wet, mut all) = (0, 0);
        for time in 0..12 {
            ground.unsettle();
            ground.settle(&vec![stretch(&weather, 0.1, f64::from(time))]);
            let water = || ground.pieces.values().flat_map(|held| held.water);
            wet += water().filter(|water| !water.is_dry()).count();
            all += water().count();
        }
        // (a cell is on 0.35 of the land)
        assert!(wet * 5 > all && wet * 2 < all, "{wet} of {all}");
        // none stands on sand
        for (piece, held) in &ground.pieces {
            if piece.column() == 0 {
                assert!(held.water.iter().all(|water| water.standing == 0.0));
            }
        }
        assert!(ground.seen().is_some());
    }

    #[test]
    fn lived_in_frames_or_worked_out_at_once_the_ground_is_the_same() {
        let weather = showery();
        let (mut lived, mut at_once) = (ground(3), ground(3));
        lived.settle(&Vec::new());
        // nine pieces are one slice, so every frame brings all of them on
        let past: History = (0..200)
            .map(|frame| stretch(&weather, 1.0 / 200.0, f64::from(frame) / 200.0))
            .collect();
        for now in &past {
            lived.step(now, None, Vec::new);
        }
        at_once.settle(&past);
        for (piece, held) in &lived.pieces {
            assert_eq!(held.water, at_once.pieces[piece].water);
        }
    }

    #[test]
    fn the_past_of_a_day_with_showers_wets_the_ground_and_the_thread_brings_it() {
        // the first day of the seed with rain about noon
        let running = (0..60)
            .map(|day| {
                let moment = Moment {
                    seed: 3,
                    day,
                    hour: 13.0,
                };
                Running::from(moment, Pins::default())
            })
            .find(|running| running.now().rain() > 1.0)
            .expect("it rains some day");
        let past = |running: &Running| running.past([0.0; 4]);
        let mut now = ground(4);
        let mut waited = ground(4);
        waited.settle(&past(&running));
        assert!(waited.seen().is_some());
        let still = Stretch::of(0.0, running.now(), 13.0, [0.0; 4]);
        let worker = Worker::spawn(|| {});
        while now.is_unsettled() {
            let running = running.clone();
            now.step(&still, Some(&worker), move || past(&running));
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        for (piece, held) in &now.pieces {
            assert_eq!(held.water, waited.pieces[piece].water);
        }
    }
}
