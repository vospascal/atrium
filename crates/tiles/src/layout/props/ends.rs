//! How the end of a fence comes to another one: carried on to a post the two share, closed on itself round a
//! field, or left where the ground lets no bay between them.

use super::built::{Built, ALONGSIDE};
use super::runs::{beside_paths, gentle, stretch_stands, string, COMES_BACK_AFTER};
use super::site::Site;
use crate::point::Point;

/// The end of a fence within this of another one, in metres, is carried on to it.
const MEETS_WITHIN: f64 = 4.0;

/// How many steps before its end a fence may begin to bend towards the one it meets.
const BENDS_BEFORE: usize = 4;

/// The cosine of the sharpest corner, 60 degrees, that the end of a fence turns to meet another.
const SHARPEST_TURN_COSINE: f64 = 0.5;

/// The cosine of the sharpest corner, 45 degrees, between two fences at the post they meet on.
const SHARPEST_MEETING_COSINE: f64 = 0.707;

/// The cosine of the corner a fence makes at `corner` between `from` and `to`: 1 where it goes back on itself.
fn cosine(from: Point, corner: Point, to: Point) -> f64 {
    let (back, on) = (from - corner, to - corner);
    let lengths = back.length() * on.length();
    if lengths > 0.0 {
        (on.x * back.x + on.y * back.y) / lengths
    } else {
        -1.0
    }
}

/// Whether a fence that comes from `from` turns at `corner` more sharply than a run of it may to go to `to`.
pub(super) fn turns_back(from: Point, corner: Point, to: Point) -> bool {
    cosine(from, corner, to) > SHARPEST_TURN_COSINE
}

/// Whether a fence can be carried on from its end at `from` to `post`, which holds another.
fn reaches(site: &Site, from: Point, post: Point, built: &Built) -> bool {
    gentle(site, from, post)
        && stretch_stands(site, from, post)
        && beside_paths(site, from, post, built)
        && !built
            .ways_from(post)
            .any(|on| cosine(from, post, on) > SHARPEST_MEETING_COSINE)
        && !built.crossed(from, post)
}

/// The end of `run`, its last point, carried on to a post of another fence that is close by: whether there
/// is one it can reach without turning back on itself. It bends towards the post from a little before, where
/// the ground lets it, so that two fences whose ends are a step aside of each other make no jog.
pub(super) fn meet(site: &Site, run: &mut Vec<Point>, built: &Built) -> bool {
    let last = run.len() - 1;
    let (end, before) = (run[last], run[last.saturating_sub(3)]);
    let Some(post) = built.meetings(end, MEETS_WITHIN).find(|post| {
        *post != end && !turns_back(before, end, *post) && reaches(site, end, *post, built)
    }) else {
        return false;
    };
    let bends = (1..=BENDS_BEFORE.min(last.saturating_sub(1)))
        .rev()
        .find(|steps| reaches(site, run[last - steps], post, built));
    run.truncate(run.len() - bends.unwrap_or(0));
    run.push(post);
    true
}

/// `run` closed on itself, if its two ends are at one place: a fence round a field comes back to where it
/// began. Where the field ends there in a point the fence cuts the point off.
pub(super) fn comes_round(site: &Site, run: &mut Vec<Point>) -> bool {
    let mut cut = 0;
    loop {
        let last = run.len() - 1 - cut;
        if last < cut + COMES_BACK_AFTER {
            return false;
        }
        let (start, end) = (run[cut], run[last]);
        let closes = start.distance(end) < MEETS_WITHIN;
        if !closes || (start.distance(end) > ALONGSIDE && cut > 0) {
            break;
        }
        if !turns_back(run[last - 3], end, start) && !turns_back(end, start, run[cut + 3]) {
            break;
        }
        cut += 1;
    }
    let (start, end) = (run[cut], run[run.len() - 1 - cut]);
    if start.distance(end) >= MEETS_WITHIN
        || !gentle(site, end, start)
        || !stretch_stands(site, end, start)
    {
        return false;
    }
    run.truncate(run.len() - cut);
    run.drain(..cut);
    run.push(start);
    true
}

/// Fences every gap that a line's own rules left for no reason of the ground's: between two fences that end
/// near each other, and beside a gate, which a person would walk round.
pub(super) fn close_gaps(site: &Site, built: &mut Built) {
    for (kind, from, to) in built.gaps(MEETS_WITHIN) {
        if reaches(site, from, to, built) {
            string(site, kind, from, to, built);
        }
    }
}
