use atrium_tiles::{Coast, Layout, PropKind, Start, TileMap};

use super::*;

/// The props of a 30x26 start map at seed 1, by the chunk they are of.
fn started(coast: Coast) -> Vec<Vec<Prop>> {
    let start = Start::new(30, 26)
        .expect("a size the start allows")
        .with_coast(coast);
    let pieces = Layout::new(&TileMap::started(&start, 1), 1).pieces();
    pieces
        .fingerprints()
        .map(|(piece, _)| pieces.props(piece).to_vec())
        .collect()
}

#[test]
fn every_part_is_a_light_model_painted_from_the_atlas() {
    for part in Part::ALL {
        let vertices = part.vertices();
        assert!(
            !vertices.is_empty() && vertices.len() <= 3 * 280,
            "{part:?}: {} triangles",
            vertices.len() / 3
        );
        for vertex in vertices {
            assert!(
                vertex.uv.iter().all(|at| (0.0..=1.0).contains(at)),
                "{part:?}: {:?} is off the atlas",
                vertex.uv
            );
        }
    }
    // a bay's model runs from one post to the next
    for part in [Part::RailBay, Part::WireBay, Part::HandrailBay] {
        let along = part.vertices().iter().map(|vertex| vertex.position[0]);
        let (least, most) = along.fold((f32::MAX, f32::MIN), |(least, most), x| {
            (least.min(x), most.max(x))
        });
        assert!(
            least > -0.05 && most < 1.05,
            "{part:?}: from {least} to {most}"
        );
    }
    assert!(atlas().width <= 1024 && atlas().height <= 1024);
}

#[test]
#[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
fn every_prop_of_the_start_maps_is_placed_on_the_ground() {
    // ground that slopes, so that a bay has to follow it
    let ground = |east: f64, north: f64| 1.0 + east * 0.01 - north * 0.02;
    for coast in Coast::ALL {
        for props in started(coast) {
            let placed = ChunkProps::of(&props, ground);
            assert_eq!(placed.instances.is_empty(), props.is_empty());
            let counted: u32 = placed
                .parts
                .iter()
                .map(|(_, range)| range.len() as u32)
                .sum();
            assert_eq!(counted as usize, placed.instances.len());
            for (part, range) in &placed.parts {
                for instance in &placed.instances[range.start as usize..range.end as usize] {
                    let [east, north, up] = instance.origin.map(f64::from);
                    assert!(instance.along.iter().all(|value| value.is_finite()));
                    if matches!(part, Part::Post | Part::Stile) {
                        assert!(
                            (up - ground(east, north)).abs() < 0.01,
                            "{part:?} at {east}, {north} stands at {up}"
                        );
                    }
                    if matches!(part, Part::RailBay | Part::WireBay) {
                        let end = [east, north].map(f64::from);
                        let [along_east, along_north, along_up] = instance.along.map(f64::from);
                        let far = ground(end[0] + along_east, end[1] + along_north);
                        assert!(
                            (up + along_up - far).abs() < 0.01,
                            "{part:?} does not reach the ground at its far end"
                        );
                    }
                }
            }
        }
    }
}

#[test]
#[ignore = "lays a map out with the generator, seconds each: cargo test -p atrium-map -- --ignored"]
fn a_bridge_has_its_deck_from_bank_to_bank_and_handrails_over_wide_water_only() {
    let mut bridges = 0;
    for coast in Coast::ALL {
        for prop in started(coast).into_iter().flatten() {
            if !matches!(prop.kind(), PropKind::Bridge | PropKind::PlankBridge) {
                continue;
            }
            bridges += 1;
            let placed = ChunkProps::of(std::slice::from_ref(&prop), |_, _| 0.4);
            let of = |wanted: Part| {
                placed
                    .parts
                    .iter()
                    .find(|(part, _)| *part == wanted)
                    .map_or(&[][..], |(_, range)| {
                        &placed.instances[range.start as usize..range.end as usize]
                    })
            };
            let (from, to) = (prop.from(), prop.to());
            let length = (to.0 - from.0).hypot(to.1 - from.1);
            let deck: f64 = of(Part::BridgeDeck)
                .iter()
                .map(|module| f64::from(module.along[0].hypot(module.along[1])) * 1.2)
                .sum();
            assert!(
                (deck - length).abs() < 0.01,
                "a deck of {deck} over {length}"
            );
            assert_eq!(of(Part::BridgeEnd).len(), 2);
            let handrails = prop.kind() == PropKind::Bridge;
            assert_eq!(!of(Part::HandrailBay).is_empty(), handrails);
            assert_eq!(!of(Part::BridgePost).is_empty(), handrails);
            assert_eq!(!of(Part::BridgePile).is_empty(), !handrails);
        }
    }
    assert!(bridges > 0);
}

#[test]
fn a_part_too_small_to_see_is_left_out_and_a_bridge_never_is() {
    let gone = 1.0 / 1.25;
    assert!(seen(Part::Post, 0.05, gone));
    assert!(!seen(Part::Post, 0.15, gone));
    assert!(!seen(Part::WireBay, 0.03, gone));
    assert!(seen(Part::BridgeDeck, 50.0, gone));
}

#[test]
fn a_change_of_ground_places_that_chunk_and_its_neighbours_again() {
    let terrain = Terrain::new();
    let mut placed = Placed::default();
    let pieces = [Piece::new(0, 0), Piece::new(1, 1), Piece::new(2, 0)];
    let before = pieces.map(|piece| placed.of(&terrain, piece));
    placed.changed(pieces[0]);
    let after = pieces.map(|piece| placed.of(&terrain, piece));
    assert!(!Arc::ptr_eq(&before[0], &after[0]));
    assert!(!Arc::ptr_eq(&before[1], &after[1]));
    assert!(Arc::ptr_eq(&before[2], &after[2]));
}
