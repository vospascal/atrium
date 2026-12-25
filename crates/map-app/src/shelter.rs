//! Where the sea's waves get to: for the wind of the world, how much of the open sea's wave height
//! reaches each place of the map's water, from none behind land to all of it in the open.
//!
//! A wave cannot come over land. A wind sea is not one direction but a spread of them round the
//! wind's (`waves::DIRECTION_SPREAD_S`, Mitsuyasu's cos^2s), so a place gets the part of the sea's
//! energy whose way to it from the open sea is water all the way: all of it in the open, none on a
//! shore that faces away from the wind, and a penumbra behind a headland that widens with the
//! distance as the spread's directions get round it. The height is the square root of the energy.
//!
//! The surf's height used to be made from the direction to the nearest shore at each point, which
//! jumps where the nearest shore changes: in the middle of a river's mouth the rows of one bank
//! stopped dead along a line, and the bank that faced away from the wind had none. What reaches a
//! place is a matter of what lies upwind of it, not of which shore is nearest.
//!
//! It is one small grid over the whole map, made without a GPU: every chunk gives its cells as it
//! arrives (`Cells::of`), and a sweep for each direction of the spread carries "open" downwind from
//! the map's edge and stops it at land. It is remade when the wind turns or a chunk changes, and
//! not when the wind's speed changes. In a window it is made off the frame's thread (`derived.rs`), a
//! new one asked for when the wind has turned by `TURN_SHOWS_DEGREES`, and the shown shelter is blended
//! into the new one over `BLEND`, so that nothing jumps. What is not in it: diffraction (a wave's bending into a
//! shadow, a few wavelengths), and the wind raising new waves in the lee over the fetch there is,
//! which over the few hundred metres of a map is a few centimetres.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use atrium_tiles::Piece;

use crate::derived::{Derived, Worker};
use crate::land::Land;
use crate::waves;

/// The side of the grid in cells: the size of the texture the shader reads.
pub const ACROSS: usize = 256;
/// The side of a cell at its smallest, in metres: a sixteenth of a chunk. A map wider than `ACROSS`
/// of these has cells of twice this, and so on.
const CELL_METRES: f64 = 8.0;
/// The cells a chunk gives a side, at the smallest cell.
const PIECE_CELLS: usize = (Piece::SIDE / CELL_METRES) as usize;
/// How far apart the directions of the spread are that are swept, in degrees, and how far from the
/// wind's the last is: at 78 degrees the spread has a five-thousandth of its peak.
const DIRECTION_STEP_DEGREES: f64 = 4.0;
const DIRECTION_REACH_DEGREES: f64 = 78.0;
/// How many cells into the land the water's share is carried, so that a shore that is sampled
/// between a wet cell and a dry one reads the water's share and not a mix with nothing.
const INTO_LAND_CELLS: usize = 2;
/// How far the wind turns before the worker is asked for a new shelter.
const TURN_SHOWS_DEGREES: f64 = 2.0;
/// How long the shown shelter takes to become the new one, and in how many steps: each step is a texture of 64 kB
/// sent again.
const BLEND: Duration = Duration::from_secs(1);
const BLEND_STEPS: u32 = 30;

/// What a cell of the map is to a wave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cell {
    /// The sea, which a wave crosses.
    Sea,
    /// Water that is not the sea (a river, a lake): a wave crosses it too, but none comes into it
    /// from outside the map, where it runs on as a river and not as the open sea.
    Fresh,
    /// Land of the map, which stops it.
    Land,
    /// Not the map's: past its rim, or a chunk that has not arrived. The sea runs on past the map,
    /// so a wave crosses it.
    Outside,
}

/// The cells of one chunk, row by row from the north, `PIECE_CELLS` a side.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Cells(Vec<Cell>);

impl Cells {
    /// What each cell of a chunk is, read at the cell's middle: the sea or other water where its
    /// field has some (the sea where it is more than half the sea's, in a mouth), land where it has
    /// ground and no water, and outside the map where it has no ground.
    fn of(land: &Land) -> Cells {
        let step = CELL_METRES as usize;
        let mut cells = Vec::with_capacity(PIECE_CELLS * PIECE_CELLS);
        for row in 0..PIECE_CELLS {
            for column in 0..PIECE_CELLS {
                let (east, south) = (column * step + step / 2, row * step + step / 2);
                let wetness = land
                    .water
                    .as_ref()
                    .map_or(0.0, |field| field.at(east, south)[3]);
                cells.push(if wetness > 1.5 {
                    Cell::Sea
                } else if wetness >= 1.0 {
                    Cell::Fresh
                } else if land.heights.at(east, south).is_some() {
                    Cell::Land
                } else {
                    Cell::Outside
                });
            }
        }
        Cells(cells)
    }
}

/// How much of the open sea's wave height reaches each cell of a grid over the map.
#[derive(Debug, Clone, PartialEq)]
pub struct Shelter {
    /// The grid's north west corner, in metres east and north, and the side of a cell.
    west: f64,
    north: f64,
    cell: f64,
    /// Row by row from the north, `ACROSS` a side: the share of the height, 255 for all of it.
    shares: Vec<u8>,
}

impl Shelter {
    /// Nothing shelters anything: what there is before a map has arrived.
    pub fn open() -> Shelter {
        Shelter {
            west: 0.0,
            north: 0.0,
            cell: CELL_METRES,
            shares: vec![255; ACROSS * ACROSS],
        }
    }

    /// This one and `other` of the same place, `share` 256ths of the way.
    fn mixed(&self, other: &Shelter, share: u32) -> Shelter {
        Shelter {
            shares: self
                .shares
                .iter()
                .zip(&other.shares)
                .map(|(one, next)| {
                    ((u32::from(*one) * (256 - share) + u32::from(*next) * share + 128) >> 8) as u8
                })
                .collect(),
            ..*self
        }
    }

    /// The shares as bytes for a texture of `ACROSS` squared, one channel.
    pub fn bytes(&self) -> &[u8] {
        &self.shares
    }

    /// Where the grid is, for the shader: its west and north sides in metres, and one over its
    /// width and its height.
    pub fn place(&self) -> [f32; 4] {
        let side = self.cell * ACROSS as f64;
        [
            self.west as f32,
            self.north as f32,
            (1.0 / side) as f32,
            (1.0 / side) as f32,
        ]
    }

    /// The share of the open sea's wave height that reaches a point, from 0 to 1, read as the
    /// shader reads it: between the middles of the four cells round the point.
    #[cfg(test)]
    fn share_at(&self, east: f64, north: f64) -> f64 {
        let across = ((east - self.west) / self.cell - 0.5).clamp(0.0, (ACROSS - 1) as f64);
        let down = ((self.north - north) / self.cell - 0.5).clamp(0.0, (ACROSS - 1) as f64);
        let (column, row) = (
            (across.floor() as usize).min(ACROSS - 2),
            (down.floor() as usize).min(ACROSS - 2),
        );
        let (along, over) = (across - column as f64, down - row as f64);
        let at = |column: usize, row: usize| f64::from(self.shares[row * ACROSS + column]) / 255.0;
        let upper = at(column, row) * (1.0 - along) + at(column + 1, row) * along;
        let lower = at(column, row + 1) * (1.0 - along) + at(column + 1, row + 1) * along;
        upper * (1.0 - over) + lower * over
    }

    /// The shelter of a grid of cells under a wind that goes `toward` (a unit vector, east and north).
    fn of(grid: &Grid, toward: [f64; 2]) -> Shelter {
        let mut energy = vec![0.0f32; ACROSS * ACROSS];
        let mut total = 0.0f32;
        let steps = (DIRECTION_REACH_DEGREES / DIRECTION_STEP_DEGREES) as i32;
        let mut open = vec![0.0f32; ACROSS * ACROSS];
        for step in -steps..=steps {
            let offset = (f64::from(step) * DIRECTION_STEP_DEGREES).to_radians();
            // the cos^2s spread about the wind's direction
            let weight = (offset / 2.0).cos().powf(2.0 * waves::DIRECTION_SPREAD_S) as f32;
            let (sine, cosine) = offset.sin_cos();
            // where this direction's waves come from: against the way they go
            let from = [
                -(toward[0] * cosine - toward[1] * sine),
                -(toward[0] * sine + toward[1] * cosine),
            ];
            swept(grid, from, &mut open);
            for (sum, open) in energy.iter_mut().zip(&open) {
                *sum += weight * open;
            }
            total += weight;
        }
        let mut shares: Vec<f32> = energy
            .iter()
            .map(|energy| (energy / total).clamp(0.0, 1.0).sqrt())
            .collect();
        carried_into_land(grid, &mut shares);
        Shelter {
            west: grid.west,
            north: grid.north,
            cell: grid.cell,
            shares: shares
                .iter()
                .map(|share| (share * 255.0).round() as u8)
                .collect(),
        }
    }
}

/// The cells of the whole map on one grid, `ACROSS` a side.
struct Grid {
    west: f64,
    north: f64,
    cell: f64,
    cells: Vec<Cell>,
}

impl Grid {
    /// The grid over the chunks that have arrived: its corner is the north west corner of their
    /// box, and its cell the smallest that makes the box fit.
    fn of(chunks: &BTreeMap<Piece, Arc<Cells>>) -> Option<Grid> {
        let first_column = chunks.keys().map(|piece| piece.column()).min()?;
        let last_column = chunks.keys().map(|piece| piece.column()).max()?;
        let first_row = chunks.keys().map(|piece| piece.row()).min()?;
        let last_row = chunks.keys().map(|piece| piece.row()).max()?;
        let pieces = (last_column - first_column).max(last_row - first_row) as usize + 1;
        // how many of a chunk's cells make one of the grid's, a side
        let mut coarser = 1;
        while pieces * PIECE_CELLS / coarser > ACROSS {
            coarser *= 2;
        }
        let per_piece = PIECE_CELLS / coarser.min(PIECE_CELLS);
        let coarser = PIECE_CELLS / per_piece;
        let (west, north) = Piece::new(first_column, first_row).corner();
        let mut cells = vec![Cell::Outside; ACROSS * ACROSS];
        for (piece, held) in chunks {
            let column = (piece.column() - first_column) as usize * per_piece;
            let row = (piece.row() - first_row) as usize * per_piece;
            for down in 0..per_piece {
                for along in 0..per_piece {
                    if column + along < ACROSS && row + down < ACROSS {
                        cells[(row + down) * ACROSS + column + along] =
                            held.0[down * coarser * PIECE_CELLS + along * coarser];
                    }
                }
            }
        }
        Some(Grid {
            west,
            north,
            cell: CELL_METRES * coarser as f64,
            cells,
        })
    }
}

/// For one direction the waves come `from` (a unit vector, east and north): for each cell, how much
/// of the open sea is seen from it that way, into `open`. A cell of water or of outside the map has
/// what the place one line of cells upwind has, read between that line's two cells the way goes
/// between, and a cell of land has none; past the grid and outside the map everything is open, but
/// not to water that is not the sea. The lines are done from the upwind side, so each reads a line
/// that is finished.
fn swept(grid: &Grid, from: [f64; 2], open: &mut [f32]) {
    // in the grid's columns and rows (rows go south), a whole line along the axis it is most along
    let (across, down) = (from[0], -from[1]);
    let along_columns = across.abs() >= down.abs();
    let longest = across.abs().max(down.abs());
    let (across, down) = (across / longest, down / longest);
    let read = |open: &[f32], into: Cell, column: isize, row: isize| -> f32 {
        let inside = column >= 0 && row >= 0 && column < ACROSS as isize && row < ACROSS as isize;
        let from_outside =
            !inside || grid.cells[row as usize * ACROSS + column as usize] == Cell::Outside;
        if from_outside && into == Cell::Fresh {
            0.0
        } else if inside {
            open[row as usize * ACROSS + column as usize]
        } else {
            1.0
        }
    };
    for line in 0..ACROSS {
        for place in 0..ACROSS {
            // the line's cells in the order that has the upwind line done first
            let (column, row) = if along_columns {
                (
                    if across > 0.0 {
                        ACROSS - 1 - line
                    } else {
                        line
                    },
                    place,
                )
            } else {
                (place, if down > 0.0 { ACROSS - 1 - line } else { line })
            };
            let index = row * ACROSS + column;
            let cell = grid.cells[index];
            if cell == Cell::Land {
                open[index] = 0.0;
                continue;
            }
            let (column, row) = (column as isize, row as isize);
            open[index] = if along_columns {
                let upwind = column + across.signum() as isize;
                let at = row as f64 + down;
                let first = at.floor();
                let share = (at - first) as f32;
                read(open, cell, upwind, first as isize) * (1.0 - share)
                    + read(open, cell, upwind, first as isize + 1) * share
            } else {
                let upwind = row + down.signum() as isize;
                let at = column as f64 + across;
                let first = at.floor();
                let share = (at - first) as f32;
                read(open, cell, first as isize, upwind) * (1.0 - share)
                    + read(open, cell, first as isize + 1, upwind) * share
            };
        }
    }
}

/// Gives the cells of land next to water the mean share of the cells of water (or of land filled
/// before them) round them, `INTO_LAND_CELLS` cells deep.
fn carried_into_land(grid: &Grid, shares: &mut [f32]) {
    let mut known: Vec<bool> = grid.cells.iter().map(|cell| *cell != Cell::Land).collect();
    for _ in 0..INTO_LAND_CELLS {
        let mut filled = Vec::new();
        for row in 0..ACROSS {
            for column in 0..ACROSS {
                if known[row * ACROSS + column] {
                    continue;
                }
                let (mut sum, mut count) = (0.0f32, 0u32);
                for other_row in row.saturating_sub(1)..=(row + 1).min(ACROSS - 1) {
                    for other_column in column.saturating_sub(1)..=(column + 1).min(ACROSS - 1) {
                        let other = other_row * ACROSS + other_column;
                        if known[other] {
                            sum += shares[other];
                            count += 1;
                        }
                    }
                }
                if count > 0 {
                    filled.push((row * ACROSS + column, sum / count as f32));
                }
            }
        }
        for (index, share) in filled {
            shares[index] = share;
            known[index] = true;
        }
    }
}

/// What a shelter is of: the revision of the chunks, and the way the wind goes.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Of {
    content: u64,
    toward: [f64; 2],
}

impl Of {
    fn shows(&self, now: &Of) -> bool {
        let dot = self.toward[0] * now.toward[0] + self.toward[1] * now.toward[1];
        self.content != now.content
            || dot.clamp(-1.0, 1.0).acos().to_degrees() >= TURN_SHOWS_DEGREES
    }
}

/// One shelter becoming another.
#[derive(Debug)]
struct Blend {
    from: Arc<Shelter>,
    to: Arc<Shelter>,
    since: Instant,
    step: u32,
    shown: Arc<Shelter>,
}

impl Blend {
    fn new(shelter: Arc<Shelter>) -> Blend {
        Blend {
            from: Arc::clone(&shelter),
            to: Arc::clone(&shelter),
            since: Instant::now(),
            step: BLEND_STEPS,
            shown: shelter,
        }
    }

    /// What is shown `now` on the way to `to`: from what was shown when `to` came, a step at a time. A grid that
    /// lies elsewhere cannot be mixed with, and is shown at once.
    fn toward(&mut self, to: Arc<Shelter>, now: Instant) -> Arc<Shelter> {
        if !Arc::ptr_eq(&to, &self.to) {
            if to.place() != self.shown.place() {
                *self = Blend::new(to);
                return Arc::clone(&self.shown);
            }
            self.from = Arc::clone(&self.shown);
            self.to = to;
            self.since = now;
            self.step = 0;
        }
        let passed = now.saturating_duration_since(self.since).as_secs_f64() / BLEND.as_secs_f64();
        let step = ((passed * f64::from(BLEND_STEPS)) as u32).min(BLEND_STEPS);
        if step != self.step {
            self.step = step;
            self.shown = if step == BLEND_STEPS {
                Arc::clone(&self.to)
            } else {
                Arc::new(self.from.mixed(&self.to, step * 256 / BLEND_STEPS))
            };
        }
        Arc::clone(&self.shown)
    }

    fn going(&self) -> bool {
        self.step < BLEND_STEPS
    }
}

/// The shelter of the chunks that are shown, made again when the wind turns or a chunk changes.
#[derive(Debug)]
pub struct Sheltered {
    chunks: Arc<BTreeMap<Piece, Arc<Cells>>>,
    content: u64,
    made: RefCell<Derived<Of, Arc<Shelter>>>,
    /// What there is before a shelter is made, the same one each time so that it is sent once.
    open: Arc<Shelter>,
    blend: RefCell<Option<Blend>>,
}

impl Default for Sheltered {
    fn default() -> Sheltered {
        Sheltered {
            chunks: Arc::default(),
            content: 0,
            made: RefCell::default(),
            open: Arc::new(Shelter::open()),
            blend: RefCell::default(),
        }
    }
}

impl Sheltered {
    /// A chunk arrived or changed.
    pub fn insert(&mut self, piece: Piece, land: &Land) {
        let cells = Cells::of(land);
        if self.chunks.get(&piece).is_none_or(|held| **held != cells) {
            Arc::make_mut(&mut self.chunks).insert(piece, Arc::new(cells));
            self.content += 1;
        }
    }

    /// A chunk is no longer on the page.
    pub fn remove(&mut self, piece: Piece) {
        if self.chunks.contains_key(&piece) {
            Arc::make_mut(&mut self.chunks).remove(&piece);
            self.content += 1;
        }
    }

    /// The shelter to draw under a wind that goes `toward` (a unit vector, east and north): with a `worker` the one
    /// made last, blended into the newest, and without one made here for exactly this wind.
    pub fn under(&self, toward: [f64; 2], worker: Option<&Worker>) -> Arc<Shelter> {
        let now = Of {
            content: self.content,
            toward,
        };
        let mut made = self.made.borrow_mut();
        let held = made.current(now, worker, Of::shows, |_| {
            let chunks = Arc::clone(&self.chunks);
            move || {
                Arc::new(match Grid::of(&chunks) {
                    Some(grid) => Shelter::of(&grid, toward),
                    None => Shelter::open(),
                })
            }
        });
        let newest = held.map_or_else(
            || Arc::clone(&self.open),
            |(_, shelter)| Arc::clone(shelter),
        );
        let mut blend = self.blend.borrow_mut();
        if worker.is_none() {
            *blend = None;
            return newest;
        }
        blend
            .get_or_insert_with(|| Blend::new(Arc::clone(&newest)))
            .toward(newest, Instant::now())
    }

    /// Whether the shown shelter is still changing, or a new one is on its way.
    pub fn changing(&self) -> bool {
        self.made.borrow().being_made() || self.blend.borrow().as_ref().is_some_and(Blend::going)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A grid of cells of 8 m that is the open sea but for the cells `land` says are land, by
    /// column and row.
    fn grid(land: impl Fn(usize, usize) -> bool) -> Grid {
        let mut cells = vec![Cell::Sea; ACROSS * ACROSS];
        for row in 0..ACROSS {
            for column in 0..ACROSS {
                if land(column, row) {
                    cells[row * ACROSS + column] = Cell::Land;
                }
            }
        }
        Grid {
            west: 0.0,
            north: 0.0,
            cell: CELL_METRES,
            cells,
        }
    }

    /// The share at the middle of a cell.
    fn share(shelter: &Shelter, column: usize, row: usize) -> f64 {
        shelter.share_at(
            (column as f64 + 0.5) * CELL_METRES,
            -(row as f64 + 0.5) * CELL_METRES,
        )
    }

    const EAST: [f64; 2] = [1.0, 0.0];

    #[test]
    fn the_open_sea_has_all_of_its_waves_everywhere() {
        let shelter = Shelter::of(&grid(|_, _| false), EAST);
        assert!(shelter.bytes().iter().all(|share| *share == 255));
        assert_eq!(Shelter::open().bytes().len(), ACROSS * ACROSS);
        assert_eq!(share(&Shelter::open(), 3, 200), 1.0);
    }

    #[test]
    fn a_coast_that_faces_the_wind_has_them_all_and_one_that_faces_away_has_none() {
        // an island from column 100 to 150 over the whole height, the wind going east
        let shelter = Shelter::of(&grid(|column, _| (100..150).contains(&column)), EAST);
        // the water west of it, up to the shore
        assert!(share(&shelter, 40, 128) > 0.99);
        assert!(share(&shelter, 97, 128) > 0.99);
        // and east of it, in its lee (far behind it the spread's widest directions come in round
        // the grid's own ends, past which everything is open)
        assert!(share(&shelter, 152, 128) < 0.01);
        assert!(share(&shelter, 170, 128) < 0.01);
    }

    #[test]
    fn the_lee_of_a_headland_fills_in_with_the_distance_behind_it() {
        // a wall across the wind from the top to row 128, at columns 100 to 102: the water below row 128 is open
        let shelter = Shelter::of(
            &grid(|column, row| (100..103).contains(&column) && row < 128),
            EAST,
        );
        // behind the wall and 20 rows inside its shadow: dark near it, lighter far behind it
        let near = share(&shelter, 110, 108);
        let far = share(&shelter, 240, 108);
        assert!(near < 0.25, "{near}");
        assert!(far > near + 0.2, "{near} {far}");
        // on the shadow's edge half of the spread gets round the wall: about 0.7 of the height
        let edge = share(&shelter, 180, 128);
        assert!((0.6..0.85).contains(&edge), "{edge}");
        // and well outside it nothing is lost
        assert!(share(&shelter, 180, 250) > 0.97);
    }

    #[test]
    fn the_share_changes_smoothly_across_the_edge_of_a_shadow() {
        let shelter = Shelter::of(
            &grid(|column, row| (100..103).contains(&column) && row < 128),
            EAST,
        );
        // down a column 80 cells behind the wall: no cell differs from the next by a quarter
        let mut largest = 0.0f64;
        for row in 20..236 {
            largest =
                largest.max((share(&shelter, 183, row + 1) - share(&shelter, 183, row)).abs());
        }
        assert!(largest < 0.08, "{largest}");
    }

    #[test]
    fn turning_the_wind_turns_the_shadow() {
        let island = grid(|column, row| (120..136).contains(&column) && (120..136).contains(&row));
        let east = Shelter::of(&island, EAST);
        let north = Shelter::of(&island, [0.0, 1.0]);
        // east of the island is its lee when the wind goes east, north of it when it goes north
        assert!(share(&east, 137, 128) < 0.05);
        assert!(share(&east, 128, 110) > 0.7);
        assert!(share(&north, 128, 118) < 0.05);
        assert!(share(&north, 146, 128) > 0.7);
    }

    #[test]
    fn a_shore_reads_the_waters_share_and_not_a_mix_with_the_land() {
        // land from column 100 on, the wind going east: the water has all, and so has the first of the land
        let shelter = Shelter::of(&grid(|column, _| column >= 100), EAST);
        assert!(share(&shelter, 99, 128) > 0.99);
        assert!(share(&shelter, 100, 128) > 0.99);
        assert!(shelter.share_at(100.0 * CELL_METRES, -1000.0) > 0.99);
    }

    #[test]
    fn what_is_outside_the_map_does_not_stop_a_wave_and_land_of_the_map_does() {
        let mut open_rim = grid(|_, _| false);
        let mut land_rim = grid(|_, _| false);
        for row in 0..ACROSS {
            for column in 0..20 {
                open_rim.cells[row * ACROSS + column] = Cell::Outside;
                land_rim.cells[row * ACROSS + column] = Cell::Land;
            }
        }
        assert!(share(&Shelter::of(&open_rim, EAST), 24, 128) > 0.99);
        assert!(share(&Shelter::of(&land_rim, EAST), 24, 128) < 0.01);
    }

    #[test]
    fn a_river_that_leaves_the_map_brings_no_waves_in_and_the_sea_sends_them_up_it() {
        // a river along row 128 from the west side of the grid to the east side, through land
        let mut river = grid(|_, row| row != 128);
        for column in 0..ACROSS {
            river.cells[128 * ACROSS + column] = Cell::Fresh;
        }
        assert!(share(&Shelter::of(&river, EAST), 60, 128) < 0.01);
        // the same with the sea at its west end: the wind going east sends the sea's waves up it
        for column in 0..40 {
            for row in 0..ACROSS {
                river.cells[row * ACROSS + column] = Cell::Sea;
            }
        }
        let shelter = Shelter::of(&river, EAST);
        assert!(share(&shelter, 20, 128) > 0.99);
        let up_river = share(&shelter, 60, 128);
        assert!((0.1..0.6).contains(&up_river), "{up_river}");
        // and a wind going west sends none down it from its east end
        assert!(share(&Shelter::of(&river, [-1.0, 0.0]), 60, 128) < 0.01);
    }

    #[test]
    fn a_new_shelter_is_blended_in_over_its_time_and_a_grid_elsewhere_is_shown_at_once() {
        let flat = |share: u8| {
            Arc::new(Shelter {
                shares: vec![share; ACROSS * ACROSS],
                ..Shelter::open()
            })
        };
        let (from, to) = (flat(0), flat(200));
        let mut blend = Blend::new(Arc::clone(&from));
        let start = Instant::now();
        assert_eq!(blend.toward(Arc::clone(&to), start).shares[0], 0);
        assert!(blend.going());
        let half = blend.toward(Arc::clone(&to), start + BLEND / 2);
        assert!((95..=105).contains(&half.shares[0]), "{}", half.shares[0]);
        assert!(Arc::ptr_eq(
            &blend.toward(Arc::clone(&to), start + BLEND),
            &to
        ));
        assert!(!blend.going());
        let elsewhere = Arc::new(Shelter {
            west: 100.0,
            ..Shelter::open()
        });
        assert!(Arc::ptr_eq(
            &blend.toward(Arc::clone(&elsewhere), start + BLEND),
            &elsewhere
        ));
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn the_shelter_is_made_again_only_when_a_chunk_or_the_winds_direction_changes() {
        let survey = crate::fixtures::large_survey();
        let mut sheltered = Sheltered::default();
        assert_eq!(*sheltered.under(EAST, None), Shelter::open());
        let mut held = Vec::new();
        for (piece, _) in survey.pieces().fingerprints() {
            if let Some(land) = survey.land(piece) {
                sheltered.insert(piece, &land);
                held.push((piece, land));
            }
        }
        let first = sheltered.under(EAST, None);
        assert!(Arc::ptr_eq(&first, &sheltered.under(EAST, None)));
        // the same chunk again is no change
        sheltered.insert(held[0].0, &held[0].1);
        assert!(Arc::ptr_eq(&first, &sheltered.under(EAST, None)));
        // another direction is another shelter, and a chunk that goes is too
        let turned = sheltered.under([0.0, 1.0], None);
        assert!(!Arc::ptr_eq(&first, &turned));
        sheltered.remove(held[0].0);
        assert!(!Arc::ptr_eq(&turned, &sheltered.under([0.0, 1.0], None)));
    }

    #[test]
    #[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
    fn the_start_maps_sea_has_its_waves_under_a_west_wind_and_none_under_an_east_wind() {
        let survey = crate::fixtures::large_survey();
        let mut sheltered = Sheltered::default();
        for (piece, _) in survey.pieces().fingerprints() {
            if let Some(land) = survey.land(piece) {
                sheltered.insert(piece, &land);
            }
        }
        // a point of the sea off the river's mouth, 85 m from the south bank
        let (east, north) = (126.0, -450.0);
        let south_west = crate::wind::Wind::new(8.0, 225.0).unwrap().towards();
        assert!(sheltered.under(south_west, None).share_at(east, north) > 0.8);
        // under an east wind the land is upwind of it, and the river brings nothing from the map's east side
        assert!(sheltered.under([-1.0, 0.0], None).share_at(east, north) < 0.2);
        // across the mouth, from the middle of the channel to either bank, the share has no jump:
        // this is where the rows of the surf used to stop along a line
        let shelter = sheltered.under(south_west, None);
        let mut largest = 0.0f64;
        for step in 0..120 {
            let north = -380.0 - f64::from(step);
            largest = largest
                .max((shelter.share_at(east, north - 1.0) - shelter.share_at(east, north)).abs());
        }
        assert!(largest < 0.03, "{largest}");
    }
}
