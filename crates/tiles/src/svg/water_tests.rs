//! What a piece says of its water (`Pieces::water`).

use std::collections::BTreeSet;

use crate::fixtures::{laid_out, started_layouts};
use crate::flow::{flow_at, FADE};
use crate::heights::{grid_of, Heights};
use crate::kinds::{rules, Role, TileKind};
use crate::layout::{CrossingKind, Layout, Line, Origin};
use crate::piece::Piece;
use crate::point::Point;
use crate::water::{Water, WaterKind};
use crate::{Pieces, View};

use super::palette::{BRIDGE_FILL, CONTOUR_WATER, FLOW_ARROW, OUTLINE, REED_FILL, WATER_FILL};

/// A sea, a lake, a pond, a stream, a ditch, a canal and a marsh with its creeks, laid out at seed 3:
/// the stream runs into the lake, so that two waters overlap.
const MAP: &str = "se se ma ma ma pa\n se se ma ma ma pa\n la la pa pa po pa\n la la st st st pa\n pa di di di pa pa\n pa cn cn cn pa pa\n";

/// The point of the world a sample of a piece is over.
fn point_of(piece: Piece, column: usize, row: usize) -> Point {
    let (east, north) = piece.corner();
    Point::new(east + column as f64, north - row as f64)
}

/// Every sample of every piece that has a drawing: the piece, the sample, and the water there, if
/// the piece has any.
fn samples_of(pieces: &Pieces) -> Vec<(Piece, usize, usize, Option<&Water>)> {
    let mut samples = Vec::new();
    for (piece, _) in pieces.fingerprints() {
        let water = pieces.water(piece);
        for row in 0..Heights::ACROSS {
            for column in 0..Heights::ACROSS {
                samples.push((piece, column, row, water));
            }
        }
    }
    samples
}

/// What a sample holds, whether or not its piece has water.
fn held(water: Option<&Water>, column: usize, row: usize) -> (f32, (f32, f32), Option<WaterKind>) {
    water.map_or((0.0, (0.0, 0.0), None), |water| {
        (
            water.depth(column, row),
            water.flow(column, row),
            water.kind(column, row),
        )
    })
}

/// Whether the layout says the ground at `point` is open water, and which: the sea or a lake.
fn open_water_at(layout: &Layout, point: Point) -> Option<WaterKind> {
    match layout
        .surface
        .ground(point)
        .map(|ground| rules(ground).role)
    {
        Some(Role::OpenWater(bed)) if bed.sea => Some(WaterKind::Sea),
        Some(Role::OpenWater(_)) => Some(WaterKind::Lake),
        _ => None,
    }
}

fn is_in_a_pond(layout: &Layout, point: Point) -> bool {
    layout.ponds.iter().any(|pond| pond.contains(point))
}

/// The start map of 30 by 26 tiles at seed 1.
fn start() -> &'static Layout {
    &started_layouts()
        .iter()
        .find(|started| (started.columns, started.rows, started.seed) == (30, 26, 1))
        .expect("the start map of 30 by 26 at seed 1")
        .layout
}

/// The FNV-1a hash of every piece's text with its column and row, in order.
fn hash_of_texts(pieces: &Pieces) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for (piece, _) in pieces.fingerprints() {
        let text = pieces.svg(piece).expect("a listed piece has a text");
        let head = format!("{} {}\n", piece.column(), piece.row());
        for byte in head.bytes().chain(text.bytes()) {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    hash
}

#[test]
fn a_piece_has_water_where_a_shape_of_water_reaches_it_and_none_where_it_has_none() {
    let layout = laid_out(MAP, 3);
    let pieces = layout.pieces();
    assert!(pieces.water(Piece::new(1000, 1000)).is_none());
    let has_water = |point: Point| pieces.water(Piece::at(point.x, point.y)).is_some();
    // A lake, the sea, a pond, a stream, a ditch, a canal and a creek.
    for (hex, kind) in &layout.hexes {
        if matches!(kind, TileKind::Lake | TileKind::Sea) {
            assert!(has_water(hex.centre()), "{kind:?}");
        }
    }
    assert!(!layout.ponds.is_empty());
    for pond in &layout.ponds {
        assert!(has_water(pond.centre));
    }
    let mut kinds_of_lines = BTreeSet::new();
    for line in layout.lines.iter().filter(|line| line.family.is_water()) {
        kinds_of_lines.insert((line.origin == Origin::Creek, line.kind));
        for point in &line.points {
            assert!(has_water(*point), "{:?} at {point:?}", line.kind);
        }
    }
    assert!(kinds_of_lines.len() >= 4, "{kinds_of_lines:?}");

    // On the start map some pieces have no water, and those have no wet sample.
    let layout = start();
    let pieces = layout.pieces();
    let samples = &layout.relief().samples;
    let (mut with, mut without) = (0, 0);
    for (piece, _) in pieces.fingerprints() {
        match pieces.water(piece) {
            Some(water) => {
                with += 1;
                assert!(water.svg().contains("<path"), "{piece:?}");
            }
            None => {
                without += 1;
                let grid = grid_of(piece, samples);
                for row in 0..Heights::ACROSS {
                    for column in 0..Heights::ACROSS {
                        let wet = grid(column, row).is_some_and(|(across, up)| {
                            samples.is_inside(across, up) && samples.grown(across, up) < 0.0
                        });
                        assert!(!wet, "{piece:?} has no water and a wet sample");
                    }
                }
            }
        }
    }
    assert!(with > 5 && without > 5, "{with} with and {without} without");
}

#[test]
fn the_water_of_a_piece_is_water_and_none_of_the_symbols_on_or_beside_it() {
    let (mut sea_pieces, mut line_pieces, mut pond_pieces) = (0, 0, 0);
    for layout in [laid_out(MAP, 3), start()] {
        let pieces = layout.pieces();
        for (piece, _) in pieces.fingerprints() {
            let (Some(water), Some(main)) = (pieces.water(piece), pieces.svg(piece)) else {
                continue;
            };
            let text = water.svg();
            // The same square, the same frame, and no paper.
            assert_eq!(text.lines().next(), main.lines().next(), "{piece:?}");
            assert!(text.ends_with("</svg>\n") && !text.contains("NaN") && !text.contains("inf"));
            // No pattern, label, tree, reed, bridge, chevron, contour, outline or dashed line.
            for symbol in [
                "pattern",
                "<text",
                "<circle",
                "<rect",
                "<ellipse",
                "transform=\"translate",
                "stroke-dasharray",
                CONTOUR_WATER,
                FLOW_ARROW,
                OUTLINE,
            ] {
                assert!(!text.contains(symbol), "{piece:?} has {symbol}");
            }
            let lake = rules(TileKind::Lake).fill;
            let sea = rules(TileKind::Sea).fill;
            for element in text.lines().filter(|line| line.starts_with("<path")) {
                // A fill of water, or a stroke of it: nothing in the colours of the land or the symbols.
                let colour = |name: &str| {
                    element
                        .split(&format!(" {name}=\""))
                        .nth(1)
                        .and_then(|rest| rest.split('"').next())
                };
                let fill = colour("fill").expect("every path is filled or has no fill");
                let stroke = colour("stroke");
                let water_fills = ["none", WATER_FILL, lake, sea];
                let is_tint = element.contains("fill-opacity");
                let is_pond_or_pool = element.ends_with("/>") && stroke.is_none();
                assert!(
                    water_fills.contains(&fill) || is_tint || is_pond_or_pool,
                    "{piece:?} {element}"
                );
                if let Some(stroke) = stroke {
                    assert!(
                        stroke == WATER_FILL || stroke == fill,
                        "{piece:?} {stroke} {element}"
                    );
                }
            }
            // What it uses it defines, and it defines no more.
            for name in ["map-outline", "soften"] {
                assert_eq!(
                    text.contains(&format!("id=\"{name}\"")),
                    text.contains(&format!("url(#{name})")),
                    "{piece:?} {name}"
                );
            }
            sea_pieces += usize::from(main.contains("url(#pattern-sea"));
            line_pieces += usize::from(main.contains(&format!("stroke=\"{OUTLINE}\"")));
            pond_pieces += usize::from(text.contains("fill-opacity"));
        }
    }
    // The drawing has the sea's pattern and the casing of the lines, which the water does not.
    assert!(
        sea_pieces > 0 && line_pieces > 0 && pond_pieces > 0,
        "{sea_pieces} {line_pieces} {pond_pieces}"
    );
}

#[test]
fn the_drawing_of_a_piece_is_the_text_it_was_before_the_water_was_given() {
    // The hash of the text of every piece of the start map at seed 1, made before `Pieces::water`
    // (it was 0xc3ee_bc3b_36e0_7fe6). It was taken again once, when inland water was made to flow
    // to the sea: one ditch of this map, which crosses it from rim to rim, now runs to the end
    // nearer the sea, and the 22 chevrons along it point the other way. The whole drawing
    // has the same length and differs from before in those 22 lines and no other. And once more
    // when the bed of the river was made to run on through its mouth into the sea (it was
    // 0x1682_41cf_7487_5913, and the whole drawing was 4_283_454 bytes): the pale band the
    // depth made across the mouth is gone. The whole drawing differs in 11 of its 6246 lines: ten
    // paths of the depth tint and one depth contour, all of water. And once more when water that
    // meets water was given no bank (`layout/height/arrivals.rs`; it was 0x6a89_19fb_2d9f_aebf, and
    // the whole drawing 4_244_617 bytes): the bank stroke of a shore is cut out across the mouth of a
    // line that runs into the lake, the sea or a pond, the depth runs on through the mouth, and no
    // bank plant stands in it. The whole drawing differs in 14 of its 6247 lines, and has one line
    // more (a pond that a line runs into is drawn as a fill and an open stroke, not one ring): the
    // depth tint, five bank strokes, two depth contours, two reed strokes and the pond. And once
    // more when the sea got the bed of a sandy coast (`kinds/sea.rs`; it was 0xce21_147c_9e97_4c3b,
    // and the whole drawing 4_245_532 bytes, now 1_857 longer): the sea's depth tint and depth contours,
    // which are many more and farther apart over a long gentle bed. And once more when a wide mouth
    // got its sandbanks (`layout/bars`; it was 0xfad1_21a6_88a4_c4b0, and the whole drawing
    // 4_247_389 bytes, now 40_623 longer): this river's mouth is 143 m wide and has two, one behind the other, each drawn as
    // a fill and a beach edge, with the depth tint and the contours round it that the shallows make. The
    // map's drawing without its legend differs in 12 of its 6173 lines and has eight more. And once
    // more when the walking path was smoothed (`smoothing.rs`; it was 0x32ca_b678_f0d6_0702): the
    // path's line and casing, and the trees and reeds kept off it. And once more when the river's
    // mouth got the channels its water carves, and the sea's bed mixed into the river's for 150 m up
    // (`height/drainage.rs`, `height/bed.rs`; it was 0xac10_4c80_39bd_50f4): the depth tint and the
    // contours round them. And once more when the water shaped the river's bed in rounds, scouring
    // where it runs at low water and filling to flats where it stands (`height/scour.rs`; it was
    // 0x193a_7288_8790_fb7f): the depth tint and the contours. And once more when a channel's floor
    // was made to slope from one cell to the next, kept in cells of a metre (it was
    // 0x6424_2d5f_03ad_4373): the depth tint and the contours round the creek's groove. And once more
    // when a sandy beach got its bar, its trough and its muis (`height/beach.rs`; it was
    // 0x365a_b75d_8e97_2f15): the depth tint and the contours along the beach. And once more when
    // a beach's bar came in stretches with plain beach between, and not every place along it got an
    // open mui, some a filled one and some none (it was 0x7cf6_2dfb_bbbf_96bc): the depth tint and the
    // contours along the bar. And once more when a heath's heather was laid by the generator
    // (`layout/scatter/heather.rs`; it was 0x1684_5138_9e23_60d2): the start map's heaths have no grid
    // of dots and the drifts are two see-through mauve shapes; with them left out and the dots put
    // back, the pieces and the whole drawing were what they were. And once more when the dunes got their
    // drifts of marram (`layout/scatter/marram.rs`; it was 0x5b4a_9da6_335c_ff09): pale green shapes over
    // the sand; with the marram left out, the pieces and the whole drawing were what they were. And once
    // more when the marram grew thickest on the foredune and rarer behind it, and grey dune grass behind the
    // crest (`dune_grass.rs`; it was 0x2889_8642_ca85_c020); with every marram drift kept and no dune grass,
    // what it was. And once more when a bog's pools were lobed (`ponds::lobed`; it was 0xf90b_e6f3_cb8c_14e4): the
    // pools' outlines bulge and bay. And once more when their peat water was drawn lighter, #65594c for #3d3326
    // (it was 0x14cb_9fbf_4771_bdb6). And once more when the bulb fields got deeper colours and a purple bed
    // (`kinds/bulbs.rs`; it was 0x90e0_0d78_c5cf_c2a4): the pattern of the bulbs, four stripes for three. And
    // once more when a start map's bulbs were laid by whole parcels, a parcel being the strip between two
    // ditches (`start/dutch/polder.rs`, start version 5; it was 0xe05a_4c84_e204_4150): which tiles are bulbs. And
    // once more when each field of bulbs was drawn as the tiles lay it, its own beds along its own way on a
    // headland of soil, the rest of the region a pasture's grass, for a pattern one way over all of it
    // (`BulbFields::drawn`; it was 0x971a_b1a2_26b0_2bbd).
    // And once more with the coasts' rounds of 2026-12-19 and 20 (`height/tidal.rs`, `height/low_water.rs`,
    // `path/walking.rs`; it was 0xd0e6_5708_08a1_1fec; compared element by element with the drawing of the commit
    // before): the start map's marsh by the sea is salt meadow, in a pasture's fill with twelve shapes of sea
    // lavender and with neither the marsh's pattern nor its fill, 1,303 of its 1,366 clumps of reed stand, the depth
    // tint and the contours differ, the walking path's line and casing are 536 bytes longer each, and a dozen trees
    // moved. And once more when the bulb beds and their soil took the colours of the sketch "Bollenland"
    // (`kinds/bulbs.rs`; it was 0x5d57_a69e_5f6b_0f67): the fills of the beds and their headland, no byte more or less.
    // And once more when damp ground's pattern got small faint flecks for two dark marks (`kinds/damp.rs`;
    // it was 0x4109_bc98_550c_f3d2): the pattern's definition only. And once more when a meadow lost its pattern of
    // four flower dots, which showed as a lattice under the map app's flowers (`kinds/meadow.rs`; it was
    // 0x58cd_1fb6_6b11_fdef).
    let pieces = start().pieces();
    assert_eq!(hash_of_texts(&pieces), 0x1bea_1216_cd2c_5b77);
    // And the water leaves the whole drawing as it is: the map's frame, its legend and its bytes.
    let whole = start().svg(View::Top);
    // (4_288_012 bytes before the walking path was smoothed, its line written with a point a metre;
    // 4_295_914 before the water carved its channels through the river's mouth, 4_318_280 before it
    // shaped the river's bed in rounds, 4_308_193 before a channel's floor sloped, 4_308_646 before
    // the beach had its bar, whose contours and depth tint are the 59_984 more; 4_368_630 before its bar
    // came in stretches and not every place along it had an open mui; 4_362_983 before the heaths' drifts
    // of heather, 698_867 bytes of mauve shapes, 16 % of it: the start map has much heath; 5_061_850
    // before the dunes' drifts of marram, 477_584 bytes of pale green shapes, 9 % of it; 5_539_434 before
    // the marram thinned out behind the foredune and grey dune grass came behind it, 10_595 fewer; 5_528_839
    // before a bog's pools were lobed, their outlines' numbers 165 bytes longer; 5_529_004 before the bulb
    // fields' fourth bed, a rect of 57 bytes in their pattern; 5_529_061 before the bulbs were laid by whole
    // parcels, 7_907 fewer; 5_521_154 before each field of bulbs was drawn per field, its outline and its
    // beds, 12_929 more; 5_534_083 before the coasts' rounds, 12_097 more: the sea lavender's
    // shapes are 46_157, the depth tint and the contours 22_895 fewer. 5_546_180 before damp ground's faint
    // flecks, 64 more, and the meadow's lost pattern of dots, 24_909 fewer.)
    assert_eq!(whole.len(), 5_521_335);
}

#[test]
fn the_depth_is_nothing_on_land_and_outside_the_map_and_minus_the_height_in_the_water() {
    // The map with every water, the start map, and twelve small start maps: on none is a sample
    // under the water left without a depth, and so without a kind.
    let small = started_layouts()
        .iter()
        .filter(|started| started.columns == 20)
        .map(|started| &started.layout);
    let (mut lake, mut sea, mut land, mut outside) = (0, 0, 0, 0);
    for layout in [laid_out(MAP, 3), start()].into_iter().chain(small) {
        let pieces = layout.pieces();
        let samples = &layout.relief().samples;
        for (piece, column, row, water) in samples_of(&pieces) {
            let (depth, _, kind) = held(water, column, row);
            let inside = grid_of(piece, samples)(column, row)
                .filter(|(across, up)| samples.is_inside(*across, *up));
            let Some((across, up)) = inside else {
                assert_eq!((depth, kind), (0.0, None), "outside the map");
                outside += 1;
                continue;
            };
            let bed = samples.grown(across, up);
            if bed >= 0.0 {
                assert_eq!((depth, kind), (0.0, None), "land {piece:?} {column} {row}");
                land += 1;
                continue;
            }
            assert_eq!(depth, (-bed) as f32, "{piece:?} {column} {row}");
            assert!(depth > 0.0);
            match open_water_at(layout, point_of(piece, column, row)) {
                Some(WaterKind::Sea) => sea += 1,
                Some(_) => lake += 1,
                None => {}
            }
        }
    }
    assert!(
        land > 1000 && outside > 1000,
        "{land} on land, {outside} outside"
    );
    assert!(lake > 100 && sea > 100, "{lake} in lakes, {sea} in the sea");
}

#[test]
fn the_depth_of_a_piece_runs_on_through_the_mouth_of_the_river_and_is_no_bar() {
    // Within 10 m of the border between the river's lake and the sea, and 30 m or more from land
    // (the sandbanks of a wide mouth are land, and 30 m is as near as they come to the middle of it),
    // the water is at least 0.9 m deep: the sea's bed 30 m from land is 0.6 m (1 in 50), the lake's
    // is 1.5 m, and the two are mixed across 30 m. It was nothing on the border.
    let layout = start();
    let pieces = layout.pieces();
    let open = |ground: TileKind| matches!(rules(ground).role, Role::OpenWater(_));
    let mouth: Vec<_> = layout
        .chains
        .iter()
        .filter(|chain| open(chain.grounds.0) && open(chain.grounds.1))
        .collect();
    let land: Vec<_> = layout
        .chains
        .iter()
        .filter(|chain| open(chain.grounds.0) != open(chain.grounds.1))
        .collect();
    assert_eq!(mouth.len(), 1);
    let (mut counted, mut shallowest) = (0, f32::INFINITY);
    for (piece, column, row, water) in samples_of(&pieces) {
        let point = point_of(piece, column, row);
        let on_the_border = point.distance_to_line(&mouth[0].line, false) < 10.0;
        if !on_the_border
            || land
                .iter()
                .any(|chain| point.distance_to_line(&chain.line, chain.closed) < 30.0)
        {
            continue;
        }
        counted += 1;
        shallowest = shallowest.min(held(water, column, row).0);
    }
    assert!(counted > 500, "{counted}");
    assert!(
        shallowest > 0.9,
        "{shallowest} m at the shallowest of {counted}"
    );
}

#[test]
fn the_pieces_that_share_a_side_hold_the_same_depth_kind_and_flow_along_it() {
    let layout = laid_out(MAP, 3);
    let pieces = layout.pieces();
    let last = Heights::ACROSS - 1;
    let (mut compared, mut wet) = (0, 0);
    for (piece, _) in pieces.fingerprints() {
        let here = pieces.water(piece);
        let east = pieces.water(Piece::new(piece.column() + 1, piece.row()));
        let south = pieces.water(Piece::new(piece.column(), piece.row() + 1));
        for along in 0..Heights::ACROSS {
            assert_eq!(held(here, last, along), held(east, 0, along), "{piece:?}");
            assert_eq!(held(here, along, last), held(south, along, 0), "{piece:?}");
            compared += 2;
            wet += usize::from(held(here, last, along).0 > 0.0);
            wet += usize::from(held(here, along, last).0 > 0.0);
        }
    }
    assert!(compared > 500 && wet > 20, "{compared} compared, {wet} wet");
}

#[test]
fn outside_the_grid_there_is_no_water() {
    let pieces = laid_out(MAP, 3).pieces();
    let water = pieces
        .fingerprints()
        .find_map(|(piece, _)| pieces.water(piece))
        .expect("a piece with water");
    for (column, row) in [(Heights::ACROSS, 0), (0, Heights::ACROSS), (999, 999)] {
        assert_eq!(held(Some(water), column, row), (0.0, (0.0, 0.0), None));
    }
}

#[test]
fn every_kind_of_water_is_where_the_layout_says_it_is_and_has_a_depth_exactly_where_it_is() {
    let layout = laid_out(MAP, 3);
    let pieces = layout.pieces();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut overlapped = 0;
    for (piece, column, row, water) in samples_of(&pieces) {
        let (depth, _, kind) = held(water, column, row);
        assert_eq!(kind.is_some(), depth > 0.0, "{piece:?} {column} {row}");
        let Some(kind) = kind else { continue };
        seen.insert(format!("{kind:?}"));
        let point = point_of(piece, column, row);
        let in_pond = is_in_a_pond(layout, point);
        let open = open_water_at(layout, point);
        // The lines whose beds hold the point.
        let holding: Vec<&Line> = layout
            .lines
            .iter()
            .filter(|line| line.family.is_water())
            .filter(|line| {
                point.distance_to_line(&line.points, line.closed) <= line.width / 2.0 + FADE
            })
            .collect();
        match kind {
            WaterKind::Sea | WaterKind::Lake => assert_eq!(open, Some(kind), "{point:?}"),
            WaterKind::Pond => assert!(in_pond && open.is_none(), "{point:?}"),
            // the sea over a slufter's floor, a marsh's
            WaterKind::Slufter => {
                assert!(
                    open.is_none() && layout.surface.in_a_slufter(point),
                    "{point:?}"
                );
            }
            WaterKind::Stream | WaterKind::Ditch | WaterKind::Canal | WaterKind::Creek => {
                assert!(open.is_none() && !in_pond, "{point:?}");
                let wanted = match kind {
                    WaterKind::Stream => TileKind::Stream,
                    WaterKind::Ditch => TileKind::Ditch,
                    _ => TileKind::Canal,
                };
                assert!(
                    holding.iter().any(|line| (line.origin == Origin::Creek)
                        == (kind == WaterKind::Creek)
                        && (kind == WaterKind::Creek || line.kind == wanted)),
                    "{kind:?} at {point:?}"
                );
            }
        }
        // Where a water line runs under open water or a pond, the open water and the pond win.
        if !holding.is_empty() && matches!(kind, WaterKind::Sea | WaterKind::Lake | WaterKind::Pond)
        {
            overlapped += 1;
        }
    }
    let wanted: BTreeSet<String> = ["Sea", "Lake", "Pond", "Stream", "Ditch", "Canal", "Creek"]
        .iter()
        .map(|name| (*name).to_owned())
        .collect();
    assert_eq!(seen, wanted);
    assert!(overlapped > 10, "{overlapped} samples where waters overlap");
}

#[test]
fn a_stream_that_runs_into_a_lake_is_the_lake_where_it_runs_under_it() {
    let layout = laid_out("st st st la la\n", 2);
    let pieces = layout.pieces();
    let stream = layout
        .lines
        .iter()
        .find(|line| line.kind == TileKind::Stream)
        .expect("a stream");
    let (mut under, mut beside) = (0, 0);
    for (piece, column, row, water) in samples_of(&pieces) {
        let (_, _, kind) = held(water, column, row);
        let point = point_of(piece, column, row);
        let held_by_stream = point.distance_to_line(&stream.points, false) <= stream.width / 2.0;
        match (kind, open_water_at(layout, point)) {
            (Some(kind), Some(open)) if held_by_stream => {
                assert_eq!(kind, open);
                under += 1;
            }
            (Some(WaterKind::Stream), None) => beside += 1,
            (Some(WaterKind::Stream), Some(_)) => panic!("a stream under a lake at {point:?}"),
            _ => {}
        }
    }
    // The stream runs a few metres on under the lake: a few samples across its width.
    assert!(under >= 3 && beside > 50, "{under} under, {beside} beside");
}

#[test]
fn the_water_does_not_flow_in_a_pond_or_a_slufter_flows_in_the_sea_only_by_a_beach_and_along_a_line_and_in_a_lake_as_the_flow_does(
) {
    let mut sea_runs = 0;
    for layout in [laid_out(MAP, 3), start()] {
        let pieces = layout.pieces();
        let mut flowing = BTreeSet::new();
        for (piece, column, row, water) in samples_of(&pieces) {
            let (_, flow, kind) = held(water, column, row);
            let point = point_of(piece, column, row);
            match kind {
                // a slufter's water lies still too: it comes in and goes out with the tide
                None | Some(WaterKind::Pond | WaterKind::Slufter) => {
                    assert_eq!(flow, (0.0, 0.0), "{kind:?} at {point:?}");
                }
                Some(WaterKind::Sea) => {
                    // the sea runs only along a beach's trough to its muis and out through them
                    // (`height/beach.rs`), and there no faster than a rip
                    let [east, north] = layout.sea_flow(point);
                    assert_eq!(flow, (east as f32, north as f32), "{point:?}");
                    assert!(east.hypot(north) < 2.2, "{point:?}");
                    sea_runs += usize::from(flow != (0.0, 0.0));
                }
                Some(WaterKind::Lake) => {
                    // A lake has the flow of its field, whatever that is, where it carries water.
                    let [east, north] = layout.lakes.velocity(point);
                    assert_eq!(flow, (east as f32, north as f32), "{point:?}");
                }
                Some(line_kind) => {
                    let [east, north] =
                        flow_at(&layout.lines, &layout.surface, &layout.lakes, point);
                    assert_eq!(flow, (east as f32, north as f32), "{point:?}");
                    assert!(flow != (0.0, 0.0));
                    flowing.insert(format!("{line_kind:?}"));
                }
            }
        }
        assert!(flowing.len() >= 3, "{flowing:?}");
    }
    assert!(sea_runs > 1000, "{sea_runs} samples of the sea run");
}

#[test]
fn a_lake_that_carries_a_river_has_flow_on_its_samples_and_is_still_a_lake() {
    // The broad river of the start map runs from the east rim to the sea: its samples are lake
    // samples that move, the sea's samples stay still but along the beach's trough, its muis and their
    // plumes (`height/beach.rs`), and the river's flow is the lake's field.
    let layout = start();
    let pieces = layout.pieces();
    let (mut moving, mut standing, mut sea_still, mut sea) = (0, 0, 0, 0);
    let mut fastest = 0.0_f32;
    for (piece, column, row, water) in samples_of(&pieces) {
        let (_, (east, north), kind) = held(water, column, row);
        match kind {
            Some(WaterKind::Lake) if (east, north) != (0.0, 0.0) => {
                moving += 1;
                fastest = fastest.max(east.hypot(north));
                let [wanted_east, wanted_north] =
                    layout.lakes.velocity(point_of(piece, column, row));
                assert_eq!((east, north), (wanted_east as f32, wanted_north as f32));
            }
            Some(WaterKind::Lake) => standing += 1,
            Some(WaterKind::Sea) => {
                sea += 1;
                let point = point_of(piece, column, row);
                sea_still += usize::from(
                    (east, north) == (0.0, 0.0) || layout.sea_flow(point) != [0.0, 0.0],
                );
            }
            _ => {}
        }
    }
    // A river 50 m wide and 600 m long: many thousands of samples, and none faster than a river can
    // be in a place squeezed to a third of its width.
    assert!(moving > 20_000, "{moving} moving lake samples");
    assert!(fastest > 0.3 && fastest < 2.5, "{fastest}");
    // And the small lake of this map that no river reaches stands still, as a lake with no outlet does.
    assert!(standing > 500, "{standing} standing lake samples");
    assert!(
        sea > 1000 && sea_still == sea,
        "{sea_still} of {sea} sea samples are still"
    );
}

#[test]
fn along_a_stream_the_water_runs_the_way_the_layout_says_at_the_streams_speed() {
    let layout = laid_out("st st st st st st\n", 4);
    let stream = layout
        .lines
        .iter()
        .find(|line| line.kind == TileKind::Stream)
        .expect("a stream");
    let sign = stream.flow.expect("a stream has a flow").sign();
    let pieces = layout.pieces();
    let speed = 0.4;
    let (mut checked, mut fastest) = (0, 0.0_f32);
    for (piece, column, row, water) in samples_of(&pieces) {
        let (depth, (east, north), kind) = held(water, column, row);
        if kind != Some(WaterKind::Stream) {
            continue;
        }
        assert!(depth > 0.0);
        let point = point_of(piece, column, row);
        // The nearest stretch of the line, and the way it points, turned the way the water runs.
        let (_, direction) = stream
            .points
            .windows(2)
            .map(|step| {
                let (from, to) = (step[0], step[1]);
                let along = to - from;
                let share = (((point - from).x * along.x + (point - from).y * along.y)
                    / (along.length() * along.length()))
                .clamp(0.0, 1.0);
                (
                    point.distance(from + along * share),
                    along * (sign / along.length()),
                )
            })
            .min_by(|first, second| first.0.total_cmp(&second.0))
            .expect("a stream has stretches");
        let size = f64::from(east).hypot(f64::from(north));
        assert!(size > 0.0 && size <= speed + 1e-6, "{size} at {point:?}");
        let cosine = (f64::from(east) * direction.x + f64::from(north) * direction.y) / size;
        assert!(cosine > 0.999, "{cosine} at {point:?}");
        fastest = fastest.max(size as f32);
        checked += 1;
    }
    assert!(checked > 200, "{checked} samples of the stream");
    // In the middle of the line the water goes as fast as the stream does.
    assert!(
        (f64::from(fastest) - speed).abs() < 0.02,
        "the fastest is {fastest}"
    );
}

#[test]
fn two_calls_give_the_same_water_whatever_thread_cut_which() {
    for layout in [laid_out(MAP, 3), start()] {
        let (first, second) = (layout.pieces(), layout.pieces());
        let mut with_water = 0;
        for (piece, print) in first.fingerprints() {
            assert_eq!(first.water(piece), second.water(piece), "{piece:?}");
            with_water += usize::from(first.water(piece).is_some());
            assert_eq!(
                Some(print),
                second
                    .fingerprints()
                    .find(|(other, _)| *other == piece)
                    .map(|(_, print)| print)
            );
        }
        assert!(with_water > 0);
    }
}

#[test]
fn the_fingerprint_of_a_piece_covers_its_water() {
    let pieces = laid_out(MAP, 3).pieces();
    // A piece that is only water has the same drawing and heights as the same piece with
    // the water read differently: so the water is in the print.
    let mut checked = 0;
    for (piece, print) in pieces.fingerprints() {
        let Some(water) = pieces.water(piece) else {
            continue;
        };
        let without = pieces
            .fingerprints()
            .map(|(_, print)| print)
            .filter(|other| *other == print)
            .count();
        assert_eq!(without, 1, "{piece:?} shares a fingerprint");
        // The same drawing and heights, grounds, trees, reeds, path and water give the same print: rebuilt from the parts.
        let heights = pieces.heights(piece).unwrap();
        let grounds = pieces.grounds(piece).unwrap();
        let svg = pieces.svg(piece).unwrap();
        let base = svg.bytes().fold(0xcbf2_9ce4_8422_2325, |hash: u64, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
        });
        let with_trees = pieces.trees(piece).iter().fold(
            grounds.mixed_into(heights.mixed_into(base)),
            |hash, tree| tree.mixed_into(hash),
        );
        let with_trees = pieces
            .reeds(piece)
            .iter()
            .fold(with_trees, |hash, (east, north)| {
                super::pieces::mix_point(hash, *east, *north)
            });
        let with_trees = pieces
            .paths(piece)
            .iter()
            .fold(with_trees, |hash, stretch| stretch.mixed_into(hash));
        assert_eq!(print, water.mixed_into(with_trees), "{piece:?}");
        assert_ne!(print, with_trees);
        checked += 1;
    }
    assert!(checked > 0);
}

/// The elements the hex grid is drawn with.
const HEX_GRID: &str = "stroke-dasharray=\"1 1\" opacity=\"0.3\"";

/// Whether the lines of `part` are among the lines of `whole`, in the same order.
fn is_in_order_among(part: &str, whole: &str) -> bool {
    let mut lines = whole.lines();
    part.lines().all(|line| lines.any(|other| other == line))
}

#[test]
fn what_the_drawing_draws_over_the_water_is_in_the_piece_as_the_drawing_has_it() {
    let layout = start();
    let pieces = layout.pieces();
    let (mut bridges, mut reeds) = (0, 0);
    for (piece, _) in pieces.fingerprints() {
        let (Some(water), Some(main)) = (pieces.water(piece), pieces.svg(piece)) else {
            continue;
        };
        let over = water.over_svg();
        // The same square and frame, and a document that stands alone: what it uses it defines.
        assert_eq!(over.lines().next(), main.lines().next(), "{piece:?}");
        assert!(
            over.ends_with("</svg>\n") && !over.contains("NaN"),
            "{piece:?}"
        );
        for name in ["map-outline", "soften"] {
            assert_eq!(
                over.contains(&format!("id=\"{name}\"")),
                over.contains(&format!("url(#{name})")),
                "{piece:?} {name}"
            );
        }
        // Every line of it is a line of the piece's own drawing, in its order: the same text, the
        // same colours, the same cutting and the same definitions, written once.
        assert!(is_in_order_among(over, main), "{piece:?}");
        // The signs on the water, which the moving water replaces, are not in it.
        for sign in [
            "pattern",
            HEX_GRID,
            CONTOUR_WATER,
            FLOW_ARROW,
            "<filter",
            "fill-opacity",
        ] {
            assert!(!over.contains(sign), "{piece:?} has {sign}");
        }
        // And nothing of the water itself: no fill of water and no tint.
        assert!(
            !over.contains(&format!("fill=\"{WATER_FILL}\"")),
            "{piece:?}"
        );
        // The things are: a bridge, a clump of reeds.
        let (east, north) = piece.corner();
        let on_it = |point: Point| {
            (east..east + Piece::SIDE).contains(&point.x)
                && (north - Piece::SIDE..north).contains(&point.y)
        };
        if let Some(path) = layout.paths.first() {
            for crossing in path
                .crossings
                .iter()
                .filter(|crossing| on_it(crossing.point))
            {
                if let CrossingKind::Bridge { .. } = crossing.kind {
                    assert!(
                        over.contains(&format!("fill=\"{BRIDGE_FILL}\"")),
                        "{piece:?}"
                    );
                    bridges += 1;
                }
            }
        }
        if layout.reeds.iter().any(|reed| on_it(*reed)) {
            assert!(over.contains(&format!("fill=\"{REED_FILL}\"")), "{piece:?}");
            reeds += 1;
        }
    }
    assert!(
        bridges > 0 && reeds > 0,
        "{bridges} bridges, {reeds} pieces with reeds"
    );
}

#[test]
fn the_signs_the_over_drawing_leaves_out_are_in_the_pieces_own_drawing() {
    // The test above is only worth something if the drawing has them.
    let pieces = start().pieces();
    let mut seen = BTreeSet::new();
    for (piece, _) in pieces.fingerprints() {
        if pieces.water(piece).is_none() {
            continue;
        }
        let main = pieces.svg(piece).unwrap();
        for (name, sign) in [
            ("pattern", "url(#pattern-sea"),
            ("hex grid", HEX_GRID),
            ("contour", CONTOUR_WATER),
            ("chevron", FLOW_ARROW),
        ] {
            if main.contains(sign) {
                seen.insert(name);
            }
        }
    }
    assert_eq!(seen.len(), 4, "{seen:?}");
}

#[test]
fn a_piece_with_no_water_has_no_over_drawing() {
    let pieces = start().pieces();
    let without: Vec<Piece> = pieces
        .fingerprints()
        .map(|(piece, _)| piece)
        .filter(|piece| pieces.water(*piece).is_none())
        .collect();
    assert!(!without.is_empty());
}

#[test]
fn the_over_drawing_of_a_piece_with_a_bridge_over_a_ditch_holds_the_bridge() {
    let text = "pa pa di pa pa\n pa pa di pa pa\npa pa di pa pa\n pa pa di pa pa\n";
    let mut checked = 0;
    for seed in 1..=10 {
        let layout = Layout::new(&crate::TileMap::parse(text).unwrap(), seed);
        let Some(path) = layout.paths.first() else {
            continue;
        };
        let pieces = layout.pieces();
        for crossing in &path.crossings {
            if !matches!(crossing.kind, CrossingKind::Bridge { .. }) {
                continue;
            }
            let piece = Piece::at(crossing.point.x, crossing.point.y);
            let water = pieces
                .water(piece)
                .expect("the piece of a bridge has water");
            assert!(water
                .over_svg()
                .contains(&format!("fill=\"{BRIDGE_FILL}\"")));
            // The bridge is not water and the ditch under it is not in the drawing over it.
            assert!(!water.svg().contains(BRIDGE_FILL));
            let has_ditch = (0..Heights::ACROSS).any(|row| {
                (0..Heights::ACROSS).any(|column| water.kind(column, row) == Some(WaterKind::Ditch))
            });
            assert!(has_ditch);
            checked += 1;
        }
    }
    assert!(checked > 0, "no bridge over a ditch in ten seeds");
}

#[test]
fn the_water_a_groove_a_trough_and_a_mui_keep_when_the_tide_is_out_is_the_seas_and_shallow() {
    // At low water the tide's range is gone from the sea, but some of its water stays: the marsh
    // creek's own water runs down the groove it carved over the sand, and the river's down its channel
    // (`height/drainage.rs`); a sandy beach's trough keeps a pool up to the sill of its muis, and a mui
    // a stream out through the bar (`height/beach.rs`). There the water falls less than the range.
    // And up a stream or a marsh's creek from where it ends in tidal water its water falls to a trickle
    // over the floor of its channel (`height/tidal.rs`). Everywhere else it falls the whole range.
    let pieces = start().pieces();
    let range = crate::TIDE_RANGE_METRES as f32;
    let (mut holding, mut most, mut up_a_line) = (0, 0.0_f32, 0);
    for (_, column, row, water) in samples_of(&pieces) {
        let Some(water) = water else { continue };
        let fall = water.fall_at_most(column, row);
        let (depth, _, kind) = held(Some(water), column, row);
        if fall >= range {
            continue;
        }
        if matches!(kind, Some(WaterKind::Stream | WaterKind::Creek)) {
            assert!(
                water.tide(column, row) > 0.0,
                "a line's water falls short only where the tide runs up it"
            );
            up_a_line += 1;
            continue;
        }
        assert_eq!(
            kind,
            Some(WaterKind::Sea),
            "only the sea's sand keeps water, and a line the tide runs up"
        );
        // above low water, where the bed is under the level it is kept at
        if depth < range && depth > fall {
            holding += 1;
            most = most.max(depth - fall);
        }
    }
    // measured: 8541 samples (513 before the beach had its trough and muis), at most 0.84 m deep:
    // the river's channel where it shoals onto the sand
    assert!(
        holding > 6000,
        "{holding} samples above low water hold water"
    );
    assert!(
        most < 1.0,
        "the water kept is as deep as a channel carries: {most} m at the most"
    );
    // measured: 695 samples of the marsh's creeks and streams near where they run out into tidal water
    assert!(
        up_a_line > 500,
        "{up_a_line} samples of a line the tide runs up"
    );
}
