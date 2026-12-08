//! Letting grown borders go where they want, as far as they may.
//!
//! A smoothed chain (see `smooth`) goes to where its smoothing takes it, and
//! then is held to the rule of `obstacles`: no crossing a line, a pond, the rim
//! or another chain, and not coming nearer to them than they ask unless the
//! chain was that near before. Where it breaks the rule it is smoothed less
//! there: the strength of the smoothing at the points round the break is
//! multiplied by a bump, and the chain made again from the weaker smoothing,
//! over and over. After `EASED_ROUNDS` rounds a chain that still breaks the
//! rule is not smoothed at all, which is the chain as it always was and does
//! not break the rule. Nothing here chooses by luck: the same map and seed give
//! the same chains.

use crate::layout::chains::obstacles::{crossings_with_itself, Obstacle, Obstacles};
use crate::layout::chains::smooth::{smooth, STEP};
use crate::layout::curve;
use crate::layout::warp::Warp;
use crate::point::Point;

/// How near another chain may come, in metres.
pub(super) const CHAIN_CLEARANCE: f64 = 2.0;

/// How many times a break makes the smoothing weaker before the chain is let
/// go back to what it was.
const EASED_ROUNDS: usize = 10;

/// How far along a chain a break weakens the smoothing, in metres; at the
/// break it is multiplied by `EASE`, falling off to nothing this far away.
const EASE_REACH: f64 = 30.0;
const EASE: f64 = 0.4;

/// A grown chain, smoothed as far as it may be.
#[derive(Debug)]
pub(super) struct Grown {
    closed: bool,
    /// The points of the chain, evenly spaced, before the smoothing.
    points: Vec<Point>,
    /// Where the smoothing takes each point, at full strength.
    moves: Vec<Point>,
    /// How much of its move each point makes, 0 to 1.
    strength: Vec<f64>,
    /// The chain as it was before it was smoothed, warped.
    pub(super) baseline: Vec<Point>,
    /// The chain now, warped.
    pub(super) line: Vec<Point>,
    /// Where each point is among the samples of `line`.
    at_point: Vec<usize>,
}

impl Grown {
    /// The chain through `control`, a free chain's end nodes and doors, as it
    /// always was and as it is smoothed. The doors in `pinned` do not move:
    /// something else ends on them.
    pub(super) fn new(control: &[Point], closed: bool, pinned: &[Point], warp: &Warp) -> Grown {
        let sampled = curve::sample(control, closed);
        let baseline: Vec<Point> = sampled
            .points
            .iter()
            .map(|point| warp.apply(*point))
            .collect();
        let mut along = vec![0.0];
        for pair in sampled.points.windows(2) {
            along.push(along[along.len() - 1] + pair[0].distance(pair[1]));
        }
        let pins: Vec<f64> = control
            .iter()
            .zip(&sampled.at_control)
            .filter(|(door, _)| pinned.contains(door))
            .map(|(_, at)| along[*at])
            .collect();
        let smoothed = smooth(&sampled.points, closed, &pins);
        let strength = vec![1.0; smoothed.points.len()];
        let mut grown = Grown {
            closed,
            points: smoothed.points,
            moves: smoothed.moves,
            strength,
            line: Vec::new(),
            baseline,
            at_point: Vec::new(),
        };
        grown.reshape(warp);
        grown
    }

    /// Makes `line` from the strengths.
    fn reshape(&mut self, warp: &Warp) {
        if self.strength.iter().all(|strength| *strength == 0.0) {
            self.line = self.baseline.clone();
            self.at_point.clear();
            return;
        }
        let control: Vec<Point> = self
            .points
            .iter()
            .zip(&self.moves)
            .zip(&self.strength)
            .map(|((point, movement), strength)| *point + *movement * *strength)
            .collect();
        let sampled = curve::sample(&control, self.closed);
        self.line = sampled
            .points
            .into_iter()
            .map(|point| warp.apply(point))
            .collect();
        self.at_point = sampled.at_control;
    }

    /// Weakens the smoothing round `segments` of the line, once however many
    /// of them are side by side.
    fn ease(&mut self, segments: &[usize]) {
        let count = self.points.len();
        let mut bump = vec![0.0f64; count];
        for segment in segments {
            let at = self
                .at_point
                .partition_point(|sample| *sample <= *segment)
                .saturating_sub(1)
                .min(count - 1);
            for (index, nearness) in bump.iter_mut().enumerate() {
                let apart = if self.closed {
                    let gap = index.abs_diff(at);
                    gap.min(count - gap)
                } else {
                    index.abs_diff(at)
                };
                *nearness = nearness.max((1.0 - apart as f64 * STEP / EASE_REACH).max(0.0));
            }
        }
        for (strength, nearness) in self.strength.iter_mut().zip(bump) {
            *strength *= 1.0 - (1.0 - EASE) * nearness;
        }
    }

    /// Lets the chain go back to what it was.
    fn release(&mut self) {
        self.strength
            .iter_mut()
            .for_each(|strength| *strength = 0.0);
    }
}

/// Smooths `grown` as far as the rule allows. `kept` is what the chains must
/// keep clear of besides each other: the lines, the ponds, the rim and the
/// laid-out borders.
pub(super) fn settle(grown: &mut [Grown], kept: &[Obstacle], bounds: (Point, Point), warp: &Warp) {
    for round in 0..EASED_ROUNDS + 3 {
        let mut set: Vec<Obstacle> = kept
            .iter()
            .map(|obstacle| Obstacle {
                points: obstacle.points,
                closed: obstacle.closed,
                clearance: obstacle.clearance,
            })
            .collect();
        for chain in grown.iter() {
            set.push(Obstacle {
                points: &chain.line,
                closed: chain.closed,
                clearance: CHAIN_CLEARANCE,
            });
        }
        let obstacles = Obstacles::new(bounds, &set);
        let mut breaking: Vec<(usize, Vec<usize>)> = Vec::new();
        for (number, chain) in grown.iter().enumerate() {
            if chain.strength.iter().all(|strength| *strength == 0.0) {
                continue;
            }
            let mut broken = obstacles.breaks(
                &chain.line,
                chain.closed,
                &chain.baseline,
                Some(kept.len() + number),
            );
            broken.extend(crossings_with_itself(&chain.line, chain.closed));
            if !broken.is_empty() {
                breaking.push((number, broken));
            }
        }
        if breaking.is_empty() {
            return;
        }
        for (number, broken) in breaking {
            let chain = &mut grown[number];
            if round < EASED_ROUNDS {
                chain.ease(&broken);
            } else {
                chain.release();
            }
            chain.reshape(warp);
        }
    }
}
