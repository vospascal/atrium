//! The document: its parts, their order, and what it says of the kinds on the map.

use super::palette::{
    LANE_FILL, ROW_TREE_EDGE, ROW_TREE_FILL, SHADE_DARK, SHADE_LIGHT, SHADOW, SOIL, SOIL_DEEP,
    TREE_CORE_EDGE, TREE_CORE_FILL, TREE_FILL, WATER_TINT,
};
use crate::kinds::{rules, TileKind};
use crate::parallel::in_parallel;
use crate::{Layout, TileMap, View};

pub(super) fn mixed_map() -> TileMap {
    TileMap::arranged(
        &crate::Picks::new(&[
            (TileKind::Lake, 4),
            (TileKind::Wood, 5),
            (TileKind::Pasture, 6),
            (TileKind::Heath, 2),
            (TileKind::Crop, 2),
        ]),
        3,
    )
    .unwrap()
}

/// A map with the patterned kinds, the water and the lines in it, laid out for one seed.
pub(super) fn full_map() -> TileMap {
    TileMap::arranged(
        &crate::Picks::new(&[
            (TileKind::Pasture, 6),
            (TileKind::Meadow, 2),
            (TileKind::Hay, 2),
            (TileKind::Damp, 2),
            (TileKind::Crop, 2),
            (TileKind::Bulbs, 2),
            (TileKind::Wood, 3),
            (TileKind::Carr, 2),
            (TileKind::Heath, 2),
            (TileKind::Bog, 2),
            (TileKind::Sand, 2),
            (TileKind::Marsh, 2),
            (TileKind::Lake, 2),
            (TileKind::Sea, 3),
            (TileKind::Pond, 1),
            (TileKind::Stream, 2),
            (TileKind::Ditch, 2),
            (TileKind::Canal, 2),
            (TileKind::Dike, 2),
            (TileKind::Willows, 2),
        ]),
        4,
    )
    .unwrap()
}

#[test]
fn the_same_map_and_seed_give_the_same_bytes_and_another_seed_does_not() {
    for map in [mixed_map(), full_map()] {
        let first = Layout::new(&map, 7).svg(View::Top);
        assert_eq!(first, Layout::new(&map, 7).svg(View::Top));
        assert_ne!(first, Layout::new(&map, 8).svg(View::Top));
    }
}

#[test]
fn the_document_has_its_parts_in_order() {
    let svg = Layout::new(&mixed_map(), 7).svg(View::Top);
    assert!(svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\""));
    assert!(svg.ends_with("</svg>\n"));
    let position = |needle: &str| svg.find(needle).unwrap_or_else(|| panic!("no {needle}"));
    assert!(position("<rect") < position("scale(1,-1)"));
    assert!(position("scale(1,-1)") < position("fill-rule=\"evenodd\""));
    assert!(
        position("fill-rule=\"evenodd\"") < position("stroke-dasharray=\"1 1\" opacity=\"0.3\"")
    );
    // The legend is after the flipped group, so its text is not mirrored.
    assert!(position("</g>") < position("font-family=\"sans-serif\""));
    assert!(svg.contains(">30 m</text>"));
    assert_eq!(svg.matches("<svg").count(), 1);
}

#[test]
fn a_pattern_is_defined_for_exactly_the_patterned_kinds_on_the_map() {
    for (map, seed) in [(mixed_map(), 7), (full_map(), 3)] {
        let svg = Layout::new(&map, seed).svg(View::Top);
        let present: Vec<TileKind> = TileKind::ALL
            .into_iter()
            .filter(|kind| map.hexes().any(|(_, found)| found == *kind))
            .collect();
        let patterned: Vec<&str> = present
            .iter()
            .filter(|kind| rules(**kind).pattern.is_some())
            .map(|kind| kind.name())
            .collect();
        assert_eq!(svg.matches("<pattern id=").count(), patterned.len());
        for kind in TileKind::ALL {
            let defined = svg.contains(&format!("<pattern id=\"pattern-{}\"", kind.name()));
            let used = svg.contains(&format!("fill=\"url(#pattern-{})\"", kind.name()));
            assert_eq!(defined, patterned.contains(&kind.name()), "{}", kind.name());
            assert_eq!(used, defined, "{}", kind.name());
        }
    }
    // A map with nothing patterned has no definitions at all.
    let svg = Layout::new(&TileMap::parse("pa pa\n").unwrap(), 1).svg(View::Top);
    assert!(!svg.contains("<pattern"));
    // Its path is a line that ends at the rim, so the clip is the one definition.
    let defs = svg
        .split("<defs>\n")
        .nth(1)
        .unwrap()
        .split("</defs>")
        .next()
        .unwrap();
    assert!(defs.starts_with("<clipPath id=\"map-outline\">"), "{defs}");
    assert_eq!(defs.lines().count(), 1, "{defs}");
}

#[test]
fn the_legend_lists_each_kind_on_the_map_as_its_code_then_its_name() {
    let map = full_map();
    let svg = Layout::new(&map, 3).svg(View::Top);
    for kind in TileKind::ALL {
        let present = map.hexes().any(|(_, found)| found == kind);
        let entry = format!(">{} {}</text>", rules(kind).code, kind.name());
        assert_eq!(svg.contains(&entry), present, "{}", kind.name());
    }
    let svg = Layout::new(&mixed_map(), 7).svg(View::Top);
    assert!(svg.contains(">pa pasture</text>"));
    assert!(!svg.contains(">sa sand</text>"));
}

#[test]
fn open_water_is_drawn_after_the_water_lines_and_before_the_borders() {
    let map = TileMap::parse(
        "pa pa pa pa pa\n pa di di se se\npa pa pa pa se\n pa pa cn pa se\npa pa pa pa pa\n",
    )
    .unwrap();
    let svg = Layout::new(&map, 2).svg(View::Top);
    // Water lines are stroked in the water colour; the sea is a region filled with its own.
    let last_line = svg.rfind("stroke=\"#8fb0ad\"").expect("a water line");
    let first_sea = svg.find("fill=\"#7fa6a8\"").expect("the sea");
    assert!(
        last_line < first_sea,
        "the sea covers the ends of the lines"
    );
    let first_border = svg
        .find("stroke-width=\"0.35\" stroke-linecap=\"round\" stroke-linejoin=\"round\"")
        .unwrap();
    assert!(first_sea < first_border);
}

#[test]
fn dikes_are_drawn_under_the_water_lines_with_a_crest() {
    let map = TileMap::parse("pa dk dk pa\n pa pa di pa\n").unwrap();
    let svg = Layout::new(&map, 2).svg(View::Top);
    let body = svg
        .find("stroke=\"#8f9a4c\" stroke-width=\"4.00\"")
        .expect("a dike body");
    let crest = svg
        .find("stroke=\"#c3c670\" stroke-width=\"2.00\"")
        .expect("a dike crest");
    let water = svg.find("stroke=\"#8fb0ad\"").expect("a ditch");
    assert!(body < crest && crest < water);
}

#[test]
fn the_size_is_six_pixels_to_the_metre_and_numbers_have_two_decimals() {
    let svg = Layout::new(&TileMap::parse("pa\n").unwrap(), 1).svg(View::Top);
    let header = svg.lines().next().unwrap();
    let attribute = |name: &str| -> f64 {
        let start = header.find(&format!("{name}=\"")).unwrap() + name.len() + 2;
        header[start..start + header[start..].find('"').unwrap()]
            .split(' ')
            .next_back()
            .unwrap()
            .parse()
            .unwrap()
    };
    let view_box = header
        .split("viewBox=\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap();
    let parts: Vec<f64> = view_box
        .split(' ')
        .map(|part| part.parse().unwrap())
        .collect();
    assert!((attribute("width") - parts[2] * 6.0).abs() < 0.05);
    assert!((attribute("height") - parts[3] * 6.0).abs() < 0.05);
    // One hex is 29.44 m across the flats and 34 m across the corners, the
    // margin is 6 m on each side and the legend's column is 48 m.
    assert!((parts[2] - (29.44 + 12.0 + 48.0)).abs() < 0.01);
    assert!(!svg.contains("-0.00"));
}

#[test]
fn a_map_of_one_kind_has_no_borders_in_its_legend() {
    let svg = Layout::new(&TileMap::parse("pa pa\n").unwrap(), 1).svg(View::Top);
    assert!(svg.contains(">pa pasture</text>"));
    for border in [
        "fence", "hedge", "verge", "scrub", "reeds", "alders", "peat", "beach", "mud", "dike",
    ] {
        assert!(!svg.contains(&format!(">{border}</text>")), "{border}");
    }
}

#[test]
fn a_bridge_is_as_long_as_the_water_it_spans_and_two_and_a_half_metres_more() {
    let map = TileMap::parse("pa pa cn pa pa\n pa pa cn pa pa\npa pa cn pa pa\n pa pa cn pa pa\n")
        .unwrap();
    let svg = Layout::new(&map, 3).svg(View::Top);
    assert!(
        svg.contains("width=\"10.50\" height=\"2.20\""),
        "a bridge over 8 m of canal"
    );
}

#[test]
fn a_lane_is_a_pale_track_under_the_water_lines_and_its_willows_are_grey_green_crowns() {
    let map = TileMap::parse("pa wi wi wi wi pa\n pa pa pa di di pa\n").unwrap();
    let svg = Layout::new(&map, 2).svg(View::Top);
    let lane = svg
        .find(&format!("stroke=\"{LANE_FILL}\" stroke-width=\"2.50\""))
        .expect("a lane");
    let water = svg.find("stroke=\"#8fb0ad\"").expect("a ditch");
    assert!(lane < water);
    let crown = format!(
        "r=\"5.00\" fill=\"{ROW_TREE_FILL}\" fill-opacity=\"0.85\" stroke=\"{ROW_TREE_EDGE}\""
    );
    assert!(svg.matches(&crown).count() >= 6, "willows beside the lane");
    // The legend lists the kind like the others.
    assert!(svg.contains(">wi willows</text>"));
    // Grey-green, not the green of a wood's trees.
    assert_ne!(ROW_TREE_FILL, TREE_FILL);
}

/// How bright a colour is, 0 to 255, from its `#rrggbb` form.
fn brightness(colour: &str) -> f64 {
    let channel = |from: usize| f64::from(u8::from_str_radix(&colour[from..from + 2], 16).unwrap());
    0.299 * channel(1) + 0.587 * channel(3) + 0.114 * channel(5)
}

#[test]
fn the_core_trees_of_a_wood_are_clearly_darker_than_plain_ones_with_an_outline_darker_still() {
    // Dark enough to tell a core from the rest, light enough that a crown
    // is still told from the next by its outline.
    let plain = brightness(TREE_FILL);
    let core = brightness(TREE_CORE_FILL);
    let outline = brightness(TREE_CORE_EDGE);
    assert!(plain - core > 15.0, "plain {plain}, core {core}");
    assert!(core > 70.0, "core {core}");
    assert!(core - outline > 30.0, "core {core}, outline {outline}");
    // A wood of nineteen hexes has a core, and it is drawn so.
    let map = TileMap::parse(
        "wo wo wo wo wo\n wo wo wo wo wo\nwo wo wo wo wo\n wo wo wo wo wo\nwo wo wo wo wo\n",
    )
    .unwrap();
    let svg = Layout::new(&map, 1).svg(View::Top);
    let core_crown =
        format!("fill=\"{TREE_CORE_FILL}\" fill-opacity=\"0.85\" stroke=\"{TREE_CORE_EDGE}\"");
    assert!(svg.matches(&core_crown).count() > 20);
}

/// The 61 hexes of the biggest map the demos draw: every ground, the water and
/// the lines. It was arranged from one seed (`pasture=8,crop=5,wood=7,heath=6,
/// sand=5,bog=4,marsh=5,lake=4,sea=5,stream=3,ditch=3,dike=3,pond=1,orchard=2`,
/// seed 5) by the arranging that grew every kind one hex at a time, and is kept as
/// text so that no change to the arranging moves what the drawing tests hold.
pub(super) fn the_big_pick() -> TileMap {
    TileMap::parse(
        ".. .. pa wo wo wo wo .. ..\n .. pa cr wo di he he .. ..\n.. pa pa cr di po dk dk ..\n cr pa sa di la la pa dk ..\ncr sa sa sa la la he he he\n cr sa bo bo se se he st ..\n.. or bo bo ma se se st ..\n .. or pa ma ma se st .. ..\n.. .. pa ma ma wo wo .. ..\n",
    )
    .unwrap()
}

/// The shading paths of a document: the d of every path filled with an overlay.
fn shading_paths(svg: &str) -> Vec<&str> {
    let overlays = [SHADE_LIGHT, SHADE_DARK, WATER_TINT];
    svg.lines()
        .filter(|line| {
            overlays
                .iter()
                .any(|fill| line.contains(&format!("fill=\"{fill}\" fill-opacity=")))
        })
        .collect()
}

#[test]
fn a_flat_map_has_no_shading_element_and_the_big_pick_has_a_few_paths_of_a_few_thousand_strips() {
    let flat = Layout::new(
        &TileMap::parse("pa pa pa\n pa pa pa\npa pa pa\n").unwrap(),
        1,
    );
    assert!(shading_paths(&flat.svg(View::Top)).is_empty());
    let svg = Layout::new(&the_big_pick(), 5).svg(View::Top);
    let paths = shading_paths(&svg);
    // At most twelve steps of two tones on land, five of water in two layers.
    assert!((10..=40).contains(&paths.len()), "{}", paths.len());
    // Measured: 5 981 strips in 28 paths and 528 107 bytes for the whole drawing,
    // of which the shading is 195 000. Before the finer steps and the smoothed
    // slope it was 5 058 strips in 20 paths and 488 262 bytes (164 000). The
    // bounds leave a tenth for what a change of seed does.
    let strips: usize = paths.iter().map(|line| line.matches('M').count()).sum();
    assert!((4000..6600).contains(&strips), "{strips} strips");
    assert!(svg.len() < 580_000, "{} bytes", svg.len());
}

#[test]
fn shading_lies_over_the_regions_and_under_the_contours_and_the_water_tint_over_the_open_water() {
    // A dike and a lake: the land is shaded on the dike's slopes and the lake is tinted.
    let map = TileMap::parse(
        "pa pa pa pa pa\n pa dk dk dk pa\npa pa la la pa\n pa pa la la pa\npa pa pa pa pa\n",
    )
    .unwrap();
    let svg = Layout::new(&map, 3).svg(View::Top);
    let position = |needle: &str| svg.find(needle).unwrap_or_else(|| panic!("no {needle}"));
    let land = position("fill-rule=\"evenodd\"");
    let light = position(&format!("fill=\"{SHADE_LIGHT}\" fill-opacity="));
    let dark = position(&format!("fill=\"{SHADE_DARK}\" fill-opacity="));
    let land_contours = position("stroke=\"#7a5a3a\" stroke-width=\"0.12\"");
    assert!(land < light && land < dark);
    assert!(light < land_contours && dark < land_contours);
    // The tint is after the lake's region, which is filled with the lake's colour
    // and drawn after the land, and before the contours below the water.
    let lake = position("fill=\"#8fb0ad\" fill-rule=\"evenodd\"");
    let tint = position(&format!("fill=\"{WATER_TINT}\" fill-opacity="));
    let below_water = position("stroke=\"#e4f0ef\"");
    assert!(lake < tint && tint < below_water);
    // No overlay of land is more opaque than the cap, 0.30, and the dike's dark
    // bank is well into the range (it is not the last step: a dune's lee is).
    assert!(!svg.contains("fill-opacity=\"0.33\"") && !svg.contains("fill-opacity=\"0.35\""));
    assert!(svg.contains(&format!("fill=\"{SHADE_DARK}\" fill-opacity=\"0.2")));
    // Shading has no entry in the legend.
    assert!(!svg.to_lowercase().contains("shad"));
}

#[test]
fn a_short_beach_where_a_canal_runs_into_the_sea_is_a_ribbon_with_no_square_end() {
    let map = TileMap::parse(
        "sa sa sa sa sa sa\n sa sa sa cn cn se\npa pa pa pa pa se\n pa pa pa pa se se\n",
    )
    .unwrap();
    let svg = Layout::new(&map, 1).svg(View::Top);
    // The beach and the sea dike are filled outlines that come to a point, and the
    // only stroke of a beach is the little sample in the legend.
    assert!(svg.contains("fill=\"#f3ead0\"/>"));
    assert!(svg.contains("fill=\"#8f9a4c\"/>"));
    assert!(!svg.contains("stroke=\"#f3ead0\" stroke-width=\"3.00\""));
    assert!(!svg.contains("stroke=\"#8f9a4c\" stroke-width=\"5.00\""));
    assert!(svg.contains("stroke=\"#f3ead0\" stroke-width=\"1.60\""));
}

/// FNV-1a over the bytes of a drawing: a fingerprint that tells a changed byte.
fn fingerprint(svg: &str) -> u64 {
    svg.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// The demo maps that the top view must keep drawing byte for byte: the two
/// maps of `art/map/tiles` (seed 1, the command's default) and the big pick.
fn the_demo_maps() -> [(&'static str, TileMap, u64); 3] {
    let ditch = TileMap::parse(
        "pa pa pa pa pa wo wo\n pa pa pa pa pa la wo\ndi di di di di la la\n cr cr cr cr cr la he\ncr cr cr cr cr he he\n",
    )
    .unwrap();
    let lake = TileMap::parse(
        "wo wo wo wo wo\n wo wo la pa pa\npa st la la cr\n he he pa cr cr\nhe he he cr cr\n",
    )
    .unwrap();
    [
        ("ditch between fields", ditch, 1),
        ("lake, wood and heath", lake, 1),
        ("the big pick", the_big_pick(), 5),
    ]
}

#[test]
fn the_top_view_of_the_three_demo_maps_is_what_the_shaded_drawing_was_byte_for_byte() {
    // Fingerprints of the drawings as the drawing of height left them. They
    // were taken again, once and on purpose, when height was drawn properly:
    // the contour interval follows the map, the index lines are heavy and
    // numbered, the innermost rings have ticks and the tops of hills spot
    // heights, the shading reads the slope of nine cells in twelve steps with
    // a blur of half a metre, and the legend says what the contours are; and
    // once more when low rises and dips were made to show: half-way lines on
    // gentle ground, ticks on lines the rim cuts and none on a bank or a
    // shore, spot heights that stand out of their surroundings, numbers that
    // keep clear of the path and of crowns, and an index line that is
    // `i % 4 == 0 && i != 0` (the ditch map lost its "2.3" spot height; the
    // lake map lost the ticks round its shore). Before that they were the drawings of milestone 1 (shading and water
    // depth), and the big pick's was taken again when the pools of a bog moved
    // to the middle of it and had to lie level. They were taken again once more
    // when the flow of the water was drawn: the chevrons along every water line
    // and one legend line for them (the scale bar under it moves down a line),
    // and nothing else changed: the ditch map's old drawing, less the chevrons
    // and the legend line, is the new one but for that move. The big pick's was
    // taken once more when lines of tiles were made the same along every axis of
    // the grid: its ditch and its dike run door to door where they cross a hex
    // between doors 120 degrees apart, and a line's last hex goes on straight
    // along the doors before it, so they are straighter (the two other maps
    // have lines along a row only and did not move). All three were taken
    // once more when borders were made smooth or straight: the shores and
    // banks of water and the edges of woods and heaths that grow are smoothed
    // over a few tiles, and a fence, a hedge or a verge between fields runs in
    // straight stretches, but a verge along open water is a bank and grows (the
    // pictures were looked at before the values were taken). And once more
    // straight after, when the edge of a wood, a heath or a bog was made to
    // grow as well: only a border between two fields is laid out, because a
    // hedge along a wood drawn in straight stretches followed the steps of the
    // tiles as a row of saw teeth (the three pictures were looked at again).
    // And once more when trees were kept off water (a crown no longer reaches
    // over a pond, a stream or a shore), a fence and a hedge ran through the
    // nodes they end on (no short step onto the stretch), and what a line
    // draws was clipped to the map, so that a ditch, a stream, a path and the
    // flow's chevrons end flat at the rim (the three pictures were looked at
    // again: the same maps, the trees a little farther from the water, the
    // ends of the ditch and the stream cut square on the rim). In the same
    // round the big pick's marsh got one winding creek from one mouth where it
    // had two parallel stubs (creeks grow as a few branching trees).
    // Then the creek was laid off the hex lattice (joints off the centres, doors
    // crossed along them, swings in straight runs) and the big pick's one
    // creek is a gently winding one (the picture was looked at; the two
    // other maps have no marsh and did not move). And in that same round a
    // fence that comes to a ditch or a pond keeps straight through its end
    // nodes (the big pick's crop field had a west fence that was a spike
    // through the doors, 12 m off the line, and is the straight line now; the
    // picture was looked at before and after).
    // Then inland water was made to flow to the sea (`layout/flow`): the big pick has a sea,
    // and one of its lines now runs to the end nearer the sea, which turns its chevrons round
    // (the same length, the same drawing but for the signs of that one line; the other two
    // maps have no sea and did not move).
    // Then the bed of a river was made to run on through its mouth (`layout/height/bed.rs`): the
    // big pick has a lake that meets its sea, and the depth there no longer falls to nothing
    // on the border between them, so the depth tint and a depth contour of the water changed
    // (the picture was looked at before and after: the pale band across the mouth is gone). It
    // is 9 bytes longer; the two other maps have no sea and did not move.
    // Then water that meets water was given no bank (`layout/height/arrivals.rs`): a line that runs
    // into open water or a pond has the bank stroke of the shore cut out across its mouth, the
    // depth runs on through the mouth, and no bank plant stands in it. All three maps have such a
    // join (the ditch and the stream of the first two run into a lake, the big pick has a canal,
    // a stream and a marsh that do), so all three moved: the first has 5 lines of 366 changed
    // (two paths of the depth tint, two bank strokes and a fill beside them; the same length),
    // the second 1 line (a bank stroke; the same length), and the big pick is 229
    // bytes longer. The pictures were looked at before and after: the dark bank no longer
    // crosses the mouth, nor the pale band of shallows.
    // Then the sea got the bed of a sandy coast (`kinds/sea.rs`: 1 in 50 to 1.5 m, then 1 in 100 to
    // 2.5 m, 175 m out, and not 1 in 12.5 to 2.5 m, 31 m out): the big pick, which alone has a sea,
    // is 18,693 bytes shorter and has 809 lines, not 812: about 30 lines differ, the depth tint of
    // the sea, its light and dark shading and its depth contours (two lines of brown stroke and two
    // without a fill or a stroke of their own moved as well).
    // The two other maps have no sea and did not move.
    // Then a bog's trees were made the sketches' birches (`kinds/bog.rs`: a crown of 1.3 to 1.8 m
    // and not 1.5 to 2.2 m, 6 to 9 m tall): the big pick, which alone has a bog with a tree, has
    // that one tree's disc smaller (1.49 m and not 1.76 m), its one line that differs, the same
    // length; the two other maps did not move.
    // Then the walking path was smoothed as a drawn path is (`smoothing.rs`, a bell curve 3 m wide,
    // held at its bridges and gates and along a dike; Pascal pointed at its kinks where it turns at a
    // hex): all three maps have the path, its line and its casing are written with a point every
    // metre along the smoothed curve, and the trees and reeds kept off it moved with it. They are
    // 2,662, 2,507 and 3,240 bytes longer.
    // Then the water carved its channels through a river's mouth (`height/drainage.rs`: the river's,
    // the streams' and the ebbing tide's water run down the bed to the sea, each channel as big as
    // what it carries; Pascal: the river stopped dead on the sand at low tide), and the sea's bed is
    // mixed into the river's for 150 m up (`height/bed.rs`): the big pick, which alone has a mouth,
    // has its depth tint and contours round them (it was 0x21a3_424d_f929_4253, 7,962 bytes shorter);
    // the two other maps did not move.
    // Then a heath's heather was laid by the generator (`layout/scatter/heather.rs`): a heath has no grid
    // of mauve dots now, and the drifts of heather are two see-through mauve shapes, every drift's
    // outline of 16 points in relative data in each. All three maps have a heath; with the shapes
    // left out and the dots put back, all three were what they were (0x9a22_2a5d_8e80_51c0,
    // 0x7019_cbeb_a5c8_aeeb, 0x4d23_3332_b373_ad29). They are 15,544, 38,149 and 50,191 bytes longer
    // (with a shape for each drift, in absolute data, they were 26,985, 62,230 and 89,013 longer).
    // Then the dunes got their drifts of marram (`layout/scatter/marram.rs`): the big pick, which alone
    // has dunes, has two pale green shapes over its sand and is 29,978 bytes longer (it was
    // 0xc245_970f_cf1f_04f8); with the marram left out it was what it was. The two other maps did not move.
    // Then the marram was made thickest on the foredune and rarer behind it, and grey dune grass laid behind
    // the crest (`marram.rs`, `dune_grass.rs`): the big pick has fewer marram drifts and a third, greyer
    // shape, 14,983 bytes shorter (it was 0x27d1_ab8e_8db6_e446); with every marram drift kept and no dune
    // grass it was what it was.
    // Then the coasts' rounds of 2026-12-19 and 20 (the sea's salt in `height/tidal.rs`, the low-water channel in
    // `height/low_water.rs`, the walking path's slopes in `path/walking.rs`; compared element by element with the
    // drawing of the commit before). The big pick, which alone has a sea: its marsh by the sea is salt meadow, drawn
    // in a pasture's fill with twelve shapes of sea lavender and with neither the marsh's pattern nor its border of
    // alders, 63 of its 128 clumps of reed stand, the depth tint and the contours differ, and six trees went and
    // eleven came; 1,250 bytes shorter (it was 0x4a20_eab8_d48a_ad35, 552,422 bytes). The lake, wood and heath: the
    // path runs another way, its line and casing 676 bytes shorter each, its two gates and its label moved, and 32
    // trees stand where it ran; 2,261 bytes longer (it was 0x8fd5_05f5_94ff_e010, 182,066 bytes). The ditch between
    // fields did not move.
    let drawn = [
        (0xc5b4_57f6_b15f_a96d, 152_479),
        (0xa6cc_4a0b_108a_92da, 184_327),
        // the big pick's bog pools lobed (`ponds::lobed`; it was 0x2a7c_6218_c3ae_1593, the same length), then their
        // peat water lighter, #65594c for #3d3326 (it was 0xd18b_0d16_937a_9032, the same length)
        (0xbee0_70d5_8c84_fa70, 551_172),
    ];
    for ((name, map, seed), (expected, length)) in the_demo_maps().into_iter().zip(drawn) {
        let svg = Layout::new(&map, seed).svg(View::Top);
        assert_eq!((fingerprint(&svg), svg.len()), (expected, length), "{name}");
    }
}

// The tilted view.

/// The paths that are the cut faces: they alone have this thin edge.
fn cut_face_paths(svg: &str) -> Vec<&str> {
    svg.lines()
        .filter(|line| line.contains("stroke-width=\"0.10\" stroke-linejoin=\"round\""))
        .collect()
}

fn paths_filled(svg: &str, colour: &str) -> usize {
    cut_face_paths(svg)
        .into_iter()
        .filter(|line| line.contains(&format!("fill=\"{colour}\"")))
        .count()
}

/// The view box as `[left, top, width, height]`.
fn view_box(svg: &str) -> [f64; 4] {
    let parts: Vec<f64> = svg
        .split("viewBox=\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap()
        .split(' ')
        .map(|part| part.parse().unwrap())
        .collect();
    [parts[0], parts[1], parts[2], parts[3]]
}

/// How many rim edges of the layout look south and how many look north.
fn rim_edges_facing(layout: &Layout) -> (usize, usize) {
    let present: Vec<_> = layout.hexes.iter().map(|(hex, _)| *hex).collect();
    let (mut south, mut north) = (0, 0);
    for hex in &present {
        let corners = hex.corner_points();
        for direction in 0..6 {
            if present.contains(&hex.neighbour(direction)) {
                continue;
            }
            let outward = (corners[direction] + corners[(direction + 1) % 6]) * 0.5 - hex.centre();
            if outward.y < -1e-9 {
                south += 1;
            } else if outward.y > 1e-9 {
                north += 1;
            }
        }
    }
    (south, north)
}

#[test]
fn the_cut_faces_are_on_the_south_facing_rim_edges_only_and_the_top_view_has_none() {
    for (map, seed) in [(the_big_pick(), 5), (mixed_map(), 7), (full_map(), 3)] {
        let layout = Layout::new(&map, seed);
        let (south, north) = rim_edges_facing(&layout);
        assert!(south > 0 && north > 0, "a rim looks both ways");
        let tilted = layout.svg(View::Tilted);
        // Each south-facing edge has its soil and its darker lowest part, and a
        // north-facing one has nothing: the count would be higher.
        assert_eq!(paths_filled(&tilted, SOIL), south);
        assert_eq!(paths_filled(&tilted, SOIL_DEEP), south);
        assert!(cut_face_paths(&layout.svg(View::Top)).is_empty());
        // They are the first things drawn in the flipped group, before any ground.
        let group = tilted.find("scale(1,-1)").unwrap();
        let last_face = tilted.rfind("stroke-width=\"0.10\"").unwrap();
        let first_ground = tilted.find("fill-rule=\"evenodd\"").unwrap();
        assert!(group < last_face && last_face < first_ground);
    }
}

#[test]
fn the_face_under_a_lake_at_the_rim_has_a_water_part_and_a_soil_part() {
    let lake = rules(TileKind::Lake).fill;
    let found = (0..40).any(|seed| {
        let map = TileMap::arranged(
            &crate::Picks::new(&[(TileKind::Lake, 3), (TileKind::Pasture, 4)]),
            seed,
        )
        .unwrap();
        let svg = Layout::new(&map, 1).svg(View::Tilted);
        paths_filled(&svg, lake) > 0 && paths_filled(&svg, SOIL) > 0
    });
    assert!(found, "no arrangement had a lake on the southern rim");
    // Where there is a lake on the rim the water is drawn over the soil, so the
    // water's path comes after the soil's, in the same face.
    let map = TileMap::arranged(
        &crate::Picks::new(&[(TileKind::Lake, 3), (TileKind::Pasture, 4)]),
        0,
    )
    .unwrap();
    let svg = Layout::new(&map, 1).svg(View::Tilted);
    let faces = cut_face_paths(&svg);
    if let Some(water) = faces.iter().position(|line| line.contains(lake)) {
        assert!(faces[..water].iter().any(|line| line.contains(SOIL)));
    }
}

#[test]
fn a_tilted_view_is_deterministic_differs_from_the_top_and_has_no_nan() {
    // The three maps are laid out and drawn at the same time.
    let maps = [(mixed_map(), 7), (full_map(), 4), (the_big_pick(), 5)];
    in_parallel(&maps, |(map, seed)| {
        let seed = *seed;
        let first = Layout::new(map, seed).svg(View::Tilted);
        assert_eq!(first, Layout::new(map, seed).svg(View::Tilted));
        assert_ne!(first, Layout::new(map, seed).svg(View::Top));
        assert_ne!(first, Layout::new(map, seed + 1).svg(View::Tilted));
        assert!(!first.contains("NaN") && !first.contains("inf") && !first.contains("-0.00"));
    });
}

#[test]
fn tilted_trees_come_north_to_south_each_with_its_shadow_where_its_ground_puts_it() {
    let layout = Layout::new(&the_big_pick(), 5);
    let svg = layout.svg(View::Tilted);
    let shadows: Vec<(f64, f64)> = svg
        .lines()
        .filter(|line| line.starts_with("<ellipse") && line.contains(&format!("fill=\"{SHADOW}\"")))
        .map(|line| {
            let value = |name: &str| -> f64 {
                let start = line.find(&format!(" {name}=\"")).unwrap() + name.len() + 3;
                line[start..start + line[start..].find('"').unwrap()]
                    .parse()
                    .unwrap()
            };
            (value("cx"), value("cy"))
        })
        .collect();
    assert!(shadows.len() > 100);
    let drawing = super::drawing::Drawing::new(&layout, View::Tilted);
    let mut trees: Vec<_> = layout.trees.iter().collect();
    trees.sort_by(|first, second| {
        second
            .point
            .y
            .total_cmp(&first.point.y)
            .then(first.point.x.total_cmp(&second.point.x))
    });
    // A tree whose shadow's middle is off the map has none; see `height_tests`.
    let trees: Vec<_> = trees
        .into_iter()
        .filter(|tree| {
            let middle = tree.point + crate::point::Point::new(1.0, -1.0) * (0.35 * tree.radius);
            layout.surface.ground(middle).is_some()
        })
        .collect();
    assert_eq!(shadows.len(), trees.len());
    for (tree, (x, y)) in trees.iter().zip(&shadows) {
        let expected = drawing
            .on_ground(tree.point + crate::point::Point::new(1.0, -1.0) * (0.35 * tree.radius));
        assert!((expected.x - x).abs() < 0.006 && (expected.y - y).abs() < 0.006);
    }
}

#[test]
fn the_view_box_holds_the_tallest_tree_and_the_bottom_of_the_cut_faces() {
    for (map, seed) in [(the_big_pick(), 5), (full_map(), 4), (mixed_map(), 7)] {
        let layout = Layout::new(&map, seed);
        let svg = layout.svg(View::Tilted);
        let [_, top, _, height] = view_box(&svg);
        // The group is flipped: the page's y is the north-up y negated.
        let (north, south) = (-top, -(top + height));
        let drawing = super::drawing::Drawing::new(&layout, View::Tilted);
        let tallest = layout
            .trees
            .iter()
            .map(|tree| {
                let ground = drawing.ground_height(tree.point);
                drawing.at(tree.point, ground + tree.height - tree.radius).y + tree.radius
            })
            .fold(f64::NEG_INFINITY, f64::max);
        assert!(tallest <= north, "{tallest} is above {north}");
        let base = layout.relief().lowest - 1.5;
        let (low, _) = layout.bounds;
        let bottom = View::Tilted.project(low, base).y;
        assert!(bottom >= south, "{bottom} is under {south}");
    }
}

#[test]
fn a_hedge_is_drawn_twice_or_more_tilted_the_ground_and_the_lifted_one_and_once_from_above() {
    let hedge = "stroke-width=\"2.20\"";
    let found = (0..30).find_map(|seed| {
        let map = TileMap::arranged(
            &crate::Picks::new(&[(TileKind::Pasture, 4), (TileKind::Wood, 4)]),
            seed,
        )
        .unwrap();
        let layout = Layout::new(&map, 1);
        let top = layout.svg(View::Top).matches(hedge).count();
        (top > 0).then(|| (top, layout.svg(View::Tilted).matches(hedge).count()))
    });
    let (top, tilted) = found.expect("no arrangement had a hedge");
    assert!(tilted >= 2 * top, "{top} from above, {tilted} tilted");
}

#[test]
fn the_scale_bar_says_east_west_only_when_tilted_and_a_long_label_goes_under_the_bar() {
    let map = mixed_map();
    let layout = Layout::new(&map, 7);
    let top = layout.svg(View::Top);
    let tilted = layout.svg(View::Tilted);
    assert!(top.contains(">30 m</text>") && !top.contains("east–west"));
    assert!(tilted.contains(">30 m east–west</text>"));
    // Under the bar, at the bar's own left, not beside it.
    let text_x = |svg: &str, label: &str| -> f64 {
        let line = svg.lines().find(|line| line.contains(label)).unwrap();
        let start = line.find("x=\"").unwrap() + 3;
        line[start..start + line[start..].find('"').unwrap()]
            .parse()
            .unwrap()
    };
    let left = view_box(&tilted)[0];
    assert!((text_x(&tilted, "east–west") - (left + 6.0)).abs() < 0.01);
    assert!((text_x(&top, ">30 m<") - (view_box(&top)[0] + 6.0 + 31.5)).abs() < 0.01);
}
