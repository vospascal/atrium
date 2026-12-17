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
use crate::parallel::in_parallel;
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

/// How much of the warp the fence round a lone field of one or two tiles
/// takes. The warp moves a point by up to 3 m with a wavelength of 12 m, which
/// is the wobble of a shore or the edge of a wood; on a ring of 100 to 150 m
/// it is a corner every few metres (the sharpest turn over 6 m of twelve such
/// rings was 14 degrees before the warp and 31 to 57 after it), and a field
/// somebody fenced is rounder than that.
pub(super) const FIELD_WOBBLE: f64 = 0.35;

/// A grown chain, smoothed as far as it may be.
#[derive(Debug)]
pub(super) struct Grown {
    closed: bool,
    /// How much of the warp the chain takes, 0 to 1. Only a closed chain may
    /// take less than all of it: the ends of an open one are nodes that other
    /// chains share, and those are where the whole warp puts them.
    wobble: f64,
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
    /// something else ends on them. `wobble` is how much of the warp it takes.
    pub(super) fn new(
        control: &[Point],
        closed: bool,
        pinned: &[Point],
        warp: &Warp,
        wobble: f64,
    ) -> Grown {
        debug_assert!(
            closed || wobble == 1.0,
            "an open chain takes the whole warp"
        );
        let sampled = curve::sample(control, closed);
        let baseline: Vec<Point> = sampled
            .points
            .iter()
            .map(|point| warped(warp, *point, wobble))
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
            wobble,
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
            .map(|point| warped(warp, point, self.wobble))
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

/// `point` moved by `wobble` of what the warp moves it by.
fn warped(warp: &Warp, point: Point, wobble: f64) -> Point {
    let moved = warp.apply(point);
    if wobble == 1.0 {
        moved
    } else {
        point + (moved - point) * wobble
    }
}

/// Smooths `grown` as far as the rule allows. `kept` is what the chains must
/// keep clear of besides each other: the lines, the ponds, the rim and the
/// laid-out borders.
pub(super) fn settle(grown: &mut [Grown], kept: &[Obstacle], bounds: (Point, Point), warp: &Warp) {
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
    let mut obstacles = Obstacles::new(bounds, &set);
    drop(set);
    // The chains that have been reshaped in any round so far: the only ones
    // whose line is not the one `obstacles` was made from.
    let mut reshaped = vec![false; grown.len()];
    let mut reshaped_last_round = vec![true; grown.len()];
    for round in 0..EASED_ROUNDS + 3 {
        // Every chain is judged against the chains as the round began, so the
        // judgements do not depend on each other and run on every core. A chain
        // that was not reshaped in the round before was found not to break the
        // rule (one that did is reshaped), and nothing it is judged against has
        // got nearer but the chains that were reshaped: it is judged against
        // those only.
        let numbers: Vec<usize> = (0..grown.len()).collect();
        let judged = in_parallel(&numbers, |number| {
            let chain = &grown[*number];
            if chain.strength.iter().all(|strength| *strength == 0.0) {
                return Vec::new();
            }
            let own = Some(kept.len() + number);
            if !reshaped_last_round[*number] {
                return obstacles.breaks_among_replacements(
                    &chain.line,
                    chain.closed,
                    &chain.baseline,
                    own,
                );
            }
            let mut broken = obstacles.breaks(&chain.line, chain.closed, &chain.baseline, own);
            broken.extend(crossings_with_itself(&chain.line, chain.closed));
            broken
        });
        let breaking: Vec<(usize, Vec<usize>)> = judged
            .into_iter()
            .enumerate()
            .filter(|(_, broken)| !broken.is_empty())
            .collect();
        if breaking.is_empty() {
            return;
        }
        reshaped_last_round.fill(false);
        for (number, broken) in breaking {
            reshaped_last_round[number] = true;
            let chain = &mut grown[number];
            if round < EASED_ROUNDS {
                chain.ease(&broken);
            } else {
                chain.release();
            }
            chain.reshape(warp);
            reshaped[number] = true;
        }
        let moved: Vec<(usize, Obstacle)> = grown
            .iter()
            .enumerate()
            .filter(|(number, _)| reshaped[*number])
            .map(|(number, chain)| {
                (
                    kept.len() + number,
                    Obstacle {
                        points: &chain.line,
                        closed: chain.closed,
                        clearance: CHAIN_CLEARANCE,
                    },
                )
            })
            .collect();
        obstacles.replace(&moved);
    }
}
