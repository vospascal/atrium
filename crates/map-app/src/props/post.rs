//! A post: upright but not quite, each a little turned and a little higher or lower than the next.

use super::{Part, Scene};

pub(super) fn place(at: (f64, f64), scene: &mut Scene) {
    // square to the fence that meets it, and any way round where none does
    let way = scene
        .way_at(at)
        .unwrap_or_else(|| scene.chance(at, 1) * std::f64::consts::TAU);
    let turn = way + (scene.chance(at, 2) - 0.5) * 0.14;
    standing(at, turn, 1.0, 0.96 + scene.chance(at, 3) * 0.07, scene);
}

/// A post at `at` turned `turn` from east, `across` times as thick and `tall` times as high as the model.
pub(super) fn standing(at: (f64, f64), turn: f64, across: f64, tall: f64, scene: &mut Scene) {
    // a lean of up to a degree and a half, any way
    let lean = scene.chance(at, 4) * 0.026;
    let toward = scene.chance(at, 5) * std::f64::consts::TAU;
    let foot = [at.0, at.1, scene.ground(at)];
    let (sin, cos) = turn.sin_cos();
    let tone = scene.tone(at);
    scene.add(
        Part::Post,
        foot,
        [cos * across, sin * across, 0.0],
        [toward.cos() * lean * tall, toward.sin() * lean * tall, tall],
        across,
        tone,
    );
}
