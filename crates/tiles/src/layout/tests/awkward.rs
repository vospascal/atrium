//! Odd maps lay out without a panic, keep their area and give finite points.

use super::*;
use crate::hex::RADIUS;
use crate::parallel::in_parallel;

#[test]
fn every_kind_of_odd_map_lays_out_and_keeps_its_area() {
    let hex_area = 3.0 * 3f64.sqrt() / 2.0 * RADIUS * RADIUS;
    let mut maps: Vec<TileMap> = [
        "la\n",
        "po\n",
        "st\n",
        "dk\n",
        "pa .. pa\n",
        "la la la\n",
        "la la\n la\n",
        "la wo\n la cr\n",
        "pa pa pa pa pa pa pa\n se se se se se se se\n he he he he he he he\n",
        "la .. la\n .. la ..\nla .. la\n",
        "# two islands\nwo wo .. cr cr\n wo wo .. cr cr\n",
        "di di di\n di di\ndi di di\n",
        "cn st di\n dk po la\n",
    ]
    .iter()
    .map(|text| TileMap::parse(text).unwrap())
    .collect();
    for seed in 1..=40 {
        let picks: Vec<(TileKind, usize)> = TileKind::ALL
            .into_iter()
            .map(|kind| (kind, (seed as usize * 7 + kind as usize * 3) % 4))
            .collect();
        if picks.iter().any(|(_, count)| *count > 0) {
            maps.push(TileMap::arranged(&crate::Picks::new(&picks), seed).unwrap());
        }
    }
    // Each map is laid out and drawn on a thread of its own: it is the time the layouts take that
    // this test is.
    let numbered: Vec<(usize, &TileMap)> = maps.iter().enumerate().collect();
    in_parallel(&numbered, |(index, map)| {
        let (index, map) = (*index, *map);
        let layout = Layout::new(map, index as u64);
        let total: f64 = layout.regions.iter().map(region_area).sum();
        let wanted = map.hexes().count() as f64 * hex_area;
        assert!(
            (total - wanted).abs() / wanted < 0.001,
            "map {index}:\n{map}{total} against {wanted}"
        );
        let finite = |point: &Point| point.x.is_finite() && point.y.is_finite();
        assert!(layout
            .regions
            .iter()
            .flat_map(|region| region.rings.iter().flatten())
            .all(finite));
        assert!(layout
            .lines
            .iter()
            .flat_map(|line| line.points.iter())
            .all(finite));
        assert!(layout
            .chains
            .iter()
            .flat_map(|chain| chain.line.iter())
            .all(finite));
        assert!(
            !layout.svg(View::Top).contains("NaN"),
            "map {index}:\n{map}"
        );
        if let Some(path) = layout.paths.first() {
            assert!(path.line.iter().all(finite));
        }
    });
}
