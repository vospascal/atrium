//! That the animals' shadows on the ground fall on no animal, drawn with a GPU: each scene with them and without them.

use std::sync::Arc;

use super::species::{Clip, ALL};
use super::Placed;
use crate::bench::show::Show;
use crate::bench::{headless_or_loud_skip, scenario, scenarios_directory};
use crate::image::Image;
use crate::offscreen::draw_to_image;
use crate::scene::{Draw, Pictured};
use crate::skeleton::Rigged;

const SIZE: (u32, u32) = (1000, 640);
/// How far a pixel's grey is from what lies behind the animal for it to be the animal's, and how much darker it must be to
/// be shaded.
const OF_THE_BODY: i32 = 12;
const SHADED: i32 = 2;

/// How many of an animal's `whole` pixels may be dark: lone ones on the line between two parts of its body. When only the
/// nearest of a pixel's samples was asked they were a line round every leg, 3 in 1000.
fn lone(whole: usize) -> usize {
    4 + whole / 1000
}

fn grey(image: &Image, x: u32, y: u32) -> i32 {
    let at = ((y * image.width + x) * 4) as usize;
    let [red, green, blue] = [0, 1, 2].map(|channel| i32::from(image.pixels[at + channel]));
    (299 * red + 587 * green + 114 * blue) / 1000
}

/// How many pixels are wholly an animal's in the frame `show` is at, and how many of them the animals' shadows darken.
/// `birds`: also those in the air, which are drawn as birds are.
fn shaded(show: &mut Show, birds: bool) -> (usize, usize) {
    let draws = show.draws();
    let altered = |change: &dyn Fn(&Draw) -> Option<Draw>| -> Vec<Draw> {
        draws.iter().filter_map(change).collect()
    };
    let unshaded = altered(&|draw| {
        Some(match draw {
            Draw::Animals(animals) => {
                let mut animals = (**animals).clone();
                animals.shadows.clear();
                Draw::Animals(Arc::new(animals))
            }
            other => other.clone(),
        })
    });
    let nobody = altered(&|draw| match draw {
        Draw::Animals(_) => None,
        Draw::Modelled(Pictured::Bird(_), _) if birds => None,
        other => Some(other.clone()),
    });
    let (width, height) = SIZE;
    let [with, without, land] = [&draws, &unshaded, &nobody]
        .map(|draws| draw_to_image(&mut show.renderer, width, height, draws).unwrap());
    let body = |x: u32, y: u32| (grey(&without, x, y) - grey(&land, x, y)).abs() > OF_THE_BODY;
    let (mut whole, mut dark) = (0, 0);
    for y in 1..height - 1 {
        for x in 1..width - 1 {
            // a pixel at the edge is part ground
            if !(y - 1..=y + 1).all(|y| (x - 1..=x + 1).all(|x| body(x, y))) {
                continue;
            }
            whole += 1;
            dark += usize::from(grey(&with, x, y) < grey(&without, x, y) - SHADED);
        }
    }
    (whole, dark)
}

fn scenario_named(name: &str) -> scenario::Scenario {
    scenario::load_all(&scenarios_directory())
        .unwrap()
        .into_iter()
        .find(|scenario| scenario.name == name)
        .unwrap_or_else(|| panic!("no scenario {name}"))
}

/// Every species, near and far, standing, lying and lying close by a standing cow, in the morning and in the afternoon.
#[test]
#[ignore = "needs a GPU adapter: cargo test -p atrium-map -- --ignored shadow_tests"]
fn no_animal_is_in_a_shadow_that_is_the_ground_s() {
    let Some(mut show) = headless_or_loud_skip(SIZE) else {
        return;
    };
    assert!(!show.plants_toggled(), "the grass is off");
    let sand = scenario_named("animals-lying-down-on-sand-tiles");
    let mut wrong = Vec::new();
    for species in ALL {
        let lies = Rigged::read(species.near).unwrap();
        let low = lies.clip(Clip::Lie.name()).map_or("stand", |_| "lie");
        let name = species.name;
        let placed = [
            format!("{name} at=44,-40 heading=60 doing=stand"),
            format!("{name} at=46.6,-40 heading=60 doing={low}"),
            "cow at=49.2,-40 heading=0".to_string(),
            format!("{name} at=50.2,-40 heading=0 doing={low}"),
            format!("{name} at=48.2,-40 heading=0 doing={low}"),
        ];
        for (hour, across) in [(9.0, 10.0), (15.0, 10.0), (15.0, 40.0)] {
            let mut scenario = sand.clone();
            scenario.placed_animals = placed
                .iter()
                .map(|line| Placed::parse(line).unwrap())
                .collect();
            scenario.hour = Some(hour);
            (scenario.camera.east, scenario.camera.north) = (47.2, -38.6);
            scenario.camera.metres_across = across;
            show.load(&scenario).unwrap();
            show.set_clock(scenario.times[0], scenario.wind);
            let (whole, dark) = shaded(&mut show, false);
            println!("{name} at {hour}:00, {across} m: {dark} of {whole}");
            assert!(whole > 100, "{name} is seen: {whole}");
            if dark > lone(whole) {
                wrong.push(format!(
                    "{name} at {hour}:00, {across} m across: {dark} of {whole} pixels"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The same of the storks that run, take off and come down, which are drawn as the birds of the sky are.
#[test]
#[ignore = "needs a GPU adapter: cargo test -p atrium-map -- --ignored shadow_tests"]
fn no_bird_taking_off_is_in_a_shadow_that_is_the_ground_s() {
    let Some(mut show) = headless_or_loud_skip(SIZE) else {
        return;
    };
    assert!(!show.plants_toggled(), "the grass is off");
    let scenario = scenario_named("animals-storks-take-wing-tiles");
    show.load(&scenario).unwrap();
    let mut wrong = Vec::new();
    for seconds in &scenario.times {
        show.set_clock(*seconds, scenario.wind);
        let (whole, dark) = shaded(&mut show, true);
        println!("{seconds} s: {dark} of {whole}");
        if dark > lone(whole) {
            wrong.push(format!("at {seconds} s: {dark} of {whole} pixels"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
