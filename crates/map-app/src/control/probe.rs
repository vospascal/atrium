//! What is at a point of the ground: the tile, the height of the ground and, for water, what the
//! shader is given there. Pure over the map and the generator's pieces, so it is tested without a
//! window or a GPU, and it is what `probe` and `pointer` answer with.

use atrium_tiles::{Heights, Lift, Piece, Pieces, Place, TileMap, WaterKind};
use serde::Serialize;

use crate::land::Land;
use crate::terrain::Terrain;
use crate::water_field::WaterField;

/// The name of a water kind, as the tools say it.
pub fn water_kind_name(kind: WaterKind) -> &'static str {
    match kind {
        WaterKind::Sea => "sea",
        WaterKind::Lake => "lake",
        WaterKind::Pond => "pond",
        WaterKind::Stream => "stream",
        WaterKind::Ditch => "ditch",
        WaterKind::Canal => "canal",
        WaterKind::Creek => "creek",
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TileProbe {
    pub row: i32,
    pub column: i32,
    pub kind: &'static str,
    /// `"raised"`, `"lowered"`, or none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lift: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Flow {
    pub east: f64,
    pub north: f64,
    pub speed: f64,
}

/// The water at a point as the shader is given it: the field's sample nearest the point (depth, flow,
/// wetness and the share of the sea), and the kind the generator gives that sample.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WaterProbe {
    /// The generator's kind at the sample; none for a bank sample the field fills in from its neighbours
    /// (`water_field::FILL_METRES`), which has water painted over it and no depth.
    pub kind: Option<&'static str>,
    pub filled_from_neighbours: bool,
    /// Metres below the surface; 0 at the bank.
    pub depth: f64,
    pub flow: Flow,
    /// The field's fourth channel: 0 dry, otherwise 1 and the share of the sea.
    pub wetness: f64,
    /// 0 for fresh water, 1 for the sea, between across a mouth.
    pub sea_share: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct PieceAt {
    pub column: i32,
    pub row: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Probe {
    pub east: f64,
    pub north: f64,
    /// The place of the grid under the point, with or without a tile.
    pub place: PlaceAt,
    /// The tile there, none where the map has none.
    pub tile: Option<TileProbe>,
    /// The height of the ground over the water level, in metres, as the app draws it.
    pub ground_height: Option<f64>,
    pub water: Option<WaterProbe>,
    /// The chunk (a piece of 128 m) the point is in.
    pub chunk: PieceAt,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct PlaceAt {
    pub row: i32,
    pub column: i32,
}

/// What is at `east`, `north` of `map`, whose layout is `pieces`.
pub fn probe(map: &TileMap, pieces: &Pieces, east: f64, north: f64) -> Probe {
    let place = Place::at(east, north);
    let tile = map.kind(place).map(|kind| TileProbe {
        row: place.row(),
        column: place.column(),
        kind: kind.name(),
        lift: map.lift(place).map(|lift| match lift {
            Lift::Raised => "raised",
            Lift::Lowered => "lowered",
        }),
    });
    let piece = Piece::at(east, north);
    Probe {
        east,
        north,
        place: PlaceAt {
            row: place.row(),
            column: place.column(),
        },
        tile,
        ground_height: ground_height(pieces, piece, east, north),
        water: water_at(pieces, piece, east, north),
        chunk: PieceAt {
            column: piece.column(),
            row: piece.row(),
        },
    }
}

/// The height of the surface at a point, as the terrain says it (the triangles of the ground's mesh),
/// from the chunk the point is in and the one across a side it lies on.
fn ground_height(pieces: &Pieces, piece: Piece, east: f64, north: f64) -> Option<f64> {
    let mut terrain = Terrain::new();
    let other = Piece::at(east - 1e-7, north + 1e-7);
    for held in [piece, other] {
        if let Some(land) = Land::of(pieces, held) {
            terrain.insert(held, &land);
        }
    }
    terrain.height(east, north)
}

fn water_at(pieces: &Pieces, piece: Piece, east: f64, north: f64) -> Option<WaterProbe> {
    let water = pieces.water(piece)?;
    let field = WaterField::of(pieces, piece)?;
    let (corner_east, corner_north) = piece.corner();
    let last = Heights::ACROSS - 1;
    let column = ((east - corner_east) / Heights::STEP)
        .round()
        .clamp(0.0, last as f64) as usize;
    let row = ((corner_north - north) / Heights::STEP)
        .round()
        .clamp(0.0, last as f64) as usize;
    let [depth, flow_east, flow_north, wetness] = field.at(column, row);
    if wetness < 1.0 {
        return None;
    }
    let kind = water.kind(column, row);
    Some(WaterProbe {
        kind: kind.map(water_kind_name),
        filled_from_neighbours: kind.is_none(),
        depth: f64::from(depth),
        flow: Flow {
            east: f64::from(flow_east),
            north: f64::from(flow_north),
            speed: f64::from(flow_east.hypot(flow_north)),
        },
        wetness: f64::from(wetness),
        sea_share: f64::from((wetness - 1.0).clamp(0.0, 1.0)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::large_pieces;
    use atrium_tiles::{Start, TileMap};

    fn start_map() -> TileMap {
        TileMap::started(&Start::new(30, 26).unwrap(), 1)
    }

    #[test]
    fn a_dry_point_has_a_tile_and_a_ground_and_no_water() {
        let map = start_map();
        // the middle of a pasture tile: the probe says its row and column, its kind and no water
        let found = crate::extent::tiles(&map)
            .into_iter()
            .find(|place| map.kind(*place) == Some(atrium_tiles::TileKind::Pasture))
            .unwrap();
        let (east, north) = found.centre();
        let probe = probe(&map, large_pieces(), east, north);
        let tile = probe.tile.unwrap();
        assert_eq!(
            (tile.row, tile.column, tile.kind),
            (found.row(), found.column(), "pasture")
        );
        assert!(probe.ground_height.unwrap() >= 0.0);
        assert!(probe.water.is_none(), "{:?}", probe.water);
        assert_eq!(probe.chunk, PieceAt::of(east, north));
    }

    impl PieceAt {
        fn of(east: f64, north: f64) -> PieceAt {
            let piece = Piece::at(east, north);
            PieceAt {
                column: piece.column(),
                row: piece.row(),
            }
        }
    }

    #[test]
    fn a_point_off_the_map_has_no_tile() {
        let map = start_map();
        let probe = probe(&map, large_pieces(), -5000.0, 5000.0);
        assert!(probe.tile.is_none() && probe.water.is_none());
    }
}
