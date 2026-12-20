//! The stream of the sand country: a chain of tiles from the rim down to the
//! river, winding by turning between the two directions that lead toward it.
//! Beside it lie carr and meadow (`paint`), the valley it makes. It ends at the
//! first tile that touches the water of the river, and a candidate that leaves
//! the sand country or is too short is not taken. A stream is on the north or
//! the south bank by the seed.

use crate::hex::Hex;
use crate::kinds::{rules, Role, TileKind};

use super::super::canvas::Canvas;
use super::super::frame::{Frame, Side};
use super::super::noise::{field, Dice};
use super::belts::Belts;
use super::river::River;

const SALT_STREAM: u64 = 0x5354524D;
const SALT_VALLEY: u64 = 0x56414C59;

const MIN_TILES: usize = 5;
/// The chance that a stream keeps the direction it went last.
const KEEP_HEADING: f64 = 0.6;
/// How far the stream keeps from the polders and from the east rim, in tile units.
const WEST_CLEARANCE: f64 = 1.0;
const EAST_CLEARANCE: f64 = 1.5;

#[derive(Clone, Debug)]
pub(super) struct Stream {
    pub(super) tiles: Vec<Hex>,
}

pub(super) fn plan(frame: &Frame, belts: &Belts, river: &River, seed: u64) -> Option<Stream> {
    let mut dice = Dice::new(seed, SALT_STREAM);
    let side = if dice.flip() {
        Side::North
    } else {
        Side::South
    };
    let row = frame.rim_row(side);
    let mut columns: Vec<i32> = (0..frame.columns()).collect();
    dice.shuffle(&mut columns);
    columns.into_iter().find_map(|column| {
        walk(
            frame,
            belts,
            river,
            frame.cell(column, row),
            frame.toward_river(side),
            &mut dice,
        )
        .map(|tiles| Stream { tiles })
    })
}

fn walk(
    frame: &Frame,
    belts: &Belts,
    river: &River,
    start: Hex,
    directions: [usize; 2],
    dice: &mut Dice,
) -> Option<Vec<Hex>> {
    let inside = |hex: Hex| {
        let site = frame.site(hex);
        frame.contains(hex)
            && !river.is_water(site)
            && site.x >= belts.sand_start + WEST_CLEARANCE
            && site.x <= frame.extent_x() - EAST_CLEARANCE
    };
    if !inside(start) {
        return None;
    }
    let mut tiles = vec![start];
    let mut heading = dice.below(2);
    loop {
        let last = *tiles.last().expect("the stream has its start");
        if last
            .neighbours()
            .iter()
            .any(|neighbour| frame.contains(*neighbour) && river.is_water(frame.site(*neighbour)))
        {
            return (tiles.len() >= MIN_TILES).then_some(tiles);
        }
        if !dice.chance(KEEP_HEADING) {
            heading = 1 - heading;
        }
        let next = [heading, 1 - heading]
            .into_iter()
            .map(|choice| last.neighbour(directions[choice]))
            .find(|hex| inside(*hex))?;
        heading = directions
            .iter()
            .position(|direction| last.neighbour(*direction) == next)
            .unwrap_or(heading);
        tiles.push(next);
    }
}

/// The stream, and carr and meadow on the free land beside it.
pub(super) fn paint(canvas: &mut Canvas, stream: &Stream, seed: u64) {
    let frame = *canvas.frame();
    for hex in &stream.tiles {
        canvas.claim(*hex, TileKind::Stream);
    }
    for hex in &stream.tiles {
        for neighbour in hex.neighbours() {
            let is_land = canvas
                .kind(neighbour)
                .is_some_and(|kind| matches!(rules(kind).role, Role::Ground(_)));
            if is_land && !canvas.is_claimed(neighbour) {
                let wet = field(seed, SALT_VALLEY, 4.0, frame.site(neighbour)) > 0.5;
                canvas.claim(
                    neighbour,
                    if wet {
                        TileKind::Carr
                    } else {
                        TileKind::Meadow
                    },
                );
            }
        }
    }
}
