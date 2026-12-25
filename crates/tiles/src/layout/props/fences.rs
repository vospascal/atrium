//! Which lines are fenced. Where ditches and canals drain the land they are the fences, and timber stands
//! only where a grazed field meets a path or a dike with no water between. Elsewhere a fence runs along
//! every border of a grazed field that nothing else keeps (a hedge, water, the sea).

use super::runs::{self, Make, Rule};
use super::site::{grazed, Site};
use crate::kinds::{LineFamily, TileKind};
use crate::meet::Border;
use crate::point::Point;

/// How far beside a path's edge its fence stands, in metres.
const BESIDE_PATH: f64 = 1.0;

/// How far past the foot of a dike's slope its fence stands, in metres.
const BESIDE_FOOT: f64 = 0.6;

/// The line `offset` metres to the left of `line` (to the right for a negative offset).
fn beside(line: &[Point], offset: f64) -> Vec<Point> {
    (0..line.len())
        .map(|index| {
            let (before, after) = (
                line[index.saturating_sub(1)],
                line[(index + 1).min(line.len() - 1)],
            );
            let along = after - before;
            let length = along.length();
            if length == 0.0 {
                return line[index];
            }
            line[index] + Point::new(-along.y, along.x) * (offset / length)
        })
        .collect()
}

/// The line, closed on itself when it is a ring.
fn whole(line: &[Point], closed: bool) -> Vec<Point> {
    let mut whole = line.to_vec();
    if closed && line.len() > 2 {
        whole.push(line[0]);
    }
    whole
}

/// The borders of grazed fields, on land that no ditch drains.
fn field_borders(site: &Site, built: &mut runs::Built) {
    for chain in &site.layout.chains {
        let (left, right) = chain.grounds;
        if !matches!(chain.border, Some(Border::Fence | Border::Fade))
            || grazed(Some(left)) == grazed(Some(right))
        {
            continue;
        }
        let rule = Rule {
            make: Make::ByPath,
            set_back: true,
            keep: &|point| !site.ditched(point),
        };
        runs::run(site, &whole(&chain.line, chain.closed), &rule, built);
    }
}

/// Beside every path that runs along a grazed field in a polder, with the field on one side only.
fn path_sides(site: &Site, built: &mut runs::Built) {
    for path in &site.layout.paths {
        let offset = path.width() / 2.0 + BESIDE_PATH;
        for side in [offset, -offset] {
            let keep = |point: Point| {
                site.ditched(point)
                    && grazed(site.ground(point))
                    && site
                        .across_path(point, offset + 1.0)
                        .is_some_and(|other| !grazed(site.ground(other)) || site.wet(other))
            };
            let rule = Rule {
                make: Make::Rail,
                set_back: false,
                keep: &keep,
            };
            runs::run(site, &beside(&path.line, side), &rule, built);
        }
    }
}

/// Along the feet of the dikes where a grazed field comes to them: the dike lines of the tiles, both sides
/// of them, and the sea dikes on their land side.
fn dike_feet(site: &Site, built: &mut runs::Built) {
    let keep = |point: Point| grazed(site.ground(point));
    let rule = Rule {
        make: Make::Rail,
        set_back: false,
        keep: &keep,
    };
    for line in &site.layout.lines {
        let LineFamily::Raised(ridge) = line.family else {
            continue;
        };
        if line.kind != TileKind::Dike {
            continue;
        }
        let foot = line.width / 2.0 + ridge.slope_width() + BESIDE_FOOT;
        for side in [foot, -foot] {
            runs::run(
                site,
                &beside(&whole(&line.points, line.closed), side),
                &rule,
                built,
            );
        }
    }
    for chain in &site.layout.chains {
        let Some(bank) = chain.border.and_then(Border::embankment) else {
            continue;
        };
        let foot = bank.flat + bank.rise * bank.slope_run + BESIDE_FOOT;
        // `grounds` is the left side of the line and the right one
        let side = if grazed(Some(chain.grounds.0)) {
            foot
        } else {
            -foot
        };
        runs::run(
            site,
            &beside(&whole(&chain.line, chain.closed), side),
            &rule,
            built,
        );
    }
}

/// Posts and bays of every fence.
pub(super) fn build(site: &Site, built: &mut runs::Built) {
    field_borders(site, built);
    path_sides(site, built);
    dike_feet(site, built);
}
