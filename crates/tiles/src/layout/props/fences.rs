//! Which lines are fenced. Where ditches and canals drain the land they are the fences, and timber stands
//! only where a grazed field meets a path or a dike with no water between. Elsewhere a fence runs along
//! every border of a grazed field that nothing else keeps (a hedge, water, the sea).

use super::built::Built;
use super::line::beside;
use super::runs::{self, Make, Rule};
use super::site::{grazed, whole, Site};
use crate::meet::Border;
use crate::point::Point;

/// How far beside a path's edge its fence stands, in metres.
const BESIDE_PATH: f64 = 1.0;

/// A line set off by a distance is as near as this to being that far off, in metres, where it runs true.
const ROUNDING: f64 = 0.1;

/// How far past the foot of a dike's slope its fence stands, in metres.
const BESIDE_FOOT: f64 = 0.6;

/// The borders of grazed fields, on land that no ditch drains.
fn field_borders(site: &Site, built: &mut Built) {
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
fn path_sides(site: &Site, built: &mut Built) {
    for (owner, path) in site.layout.paths.iter().enumerate() {
        let offset = path.width() / 2.0 + BESIDE_PATH;
        let clear = |point: Point| site.off_path(owner, point, offset - ROUNDING);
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
            for part in beside(&path.line, side, clear) {
                runs::run(site, &part, &rule, built);
            }
        }
    }
}

/// Along the feet of the dikes where a grazed field comes to them: the dike lines of the tiles, both sides
/// of them, and the sea dikes on their land side.
fn dike_feet(site: &Site, built: &mut Built) {
    let keep = |point: Point| grazed(site.ground(point));
    let rule = Rule {
        make: Make::Rail,
        set_back: false,
        keep: &keep,
    };
    // where dikes meet or bend, the foot of the one is under the other
    let clear = |point: Point| site.off_dikes(point, BESIDE_FOOT - ROUNDING);
    for dike in &site.dikes {
        let foot = dike.foot + BESIDE_FOOT;
        let sides = match dike.land_side {
            None => vec![foot, -foot],
            Some(side) => vec![foot * side],
        };
        for side in sides {
            for part in beside(&dike.line, side, clear) {
                runs::run(site, &part, &rule, built);
            }
        }
    }
}

/// Posts and bays of every fence.
pub(super) fn build(site: &Site, built: &mut Built) {
    field_borders(site, built);
    path_sides(site, built);
    dike_feet(site, built);
}
