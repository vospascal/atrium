//! How the bar and the muis of a sandy beach stand, as the days since a storm have left them (`TileMap::
//! days_since_storm`, Pascal 2026-12-18: "just after a storm the bar lies further out with few, wide muis; some
//! days later it is cut by many; after weeks of calm most fill in and the bar joins the beach").
//!
//! This is the beach states of Wright and Short, *Morphodynamics of the surf zone and beach states* (Marine
//! Geology 56, 1984), read as a clock. A storm drives the beach towards the dissipative end: the bar is pushed
//! out and flattened and the surf zone is wide, and its rips, where there are any, are few and far apart. The
//! calm that follows rebuilds it through the intermediate states, the bar coming back inshore and being cut by
//! rips (rhythmic bar and beach, transverse bar and rip), and goes on to the reflective end, where the bar has
//! welded onto the beach and the rips are filled. Erosion takes hours and the way back takes "weeks or months"
//! (Bosboom and Stive, *Coastal Dynamics*, on the progression from alongshore-uniform morphology to reflective).
//! Of the bars of the Dutch coast: intertidal bars move onshore and weld to the beach over weeks, a summary of a TU
//! Delft study ("Beach growth driven by intertidal sandbar welding") gives six weeks for two bars and a beach wider
//! by up to 20 m; I could not open the paper itself. Rip spacing goes with the width of the surf zone, 2 to 4 times
//! it (Hino 1974, Falqués et al. 1999 and 2000), and a bar further out has a wider one; Holman et al. (2006)
//! found at one embayed beach that the spacing after a storm's reset did not follow the bar's distance, so that
//! is a trend and not a law. And at Noordwijk the number of open intertidal rips went up with the wave heights of
//! the days before, weakly (r = 0.26), and rips that had filled in lay further up the beach (Quartel 2009,
//! Earth Surface Processes and Landforms 34).
//!
//! No study gives the figures of the stages as functions of days, so every number here is by eye, kept to those
//! sources' directions and timescales: a stage of two days after a storm, a usual stage from five to fourteen days
//! (the beach as the generator always made it, from the Argus studies' spacings), and a calm stage from six weeks.
//! Between them the state goes by a smoothstep, so a day more or less never makes a jump in the beach.

use crate::point::smoothstep;

/// How the bar and the muis stand, relative to the usual state (`BarState::USUAL`), whatever the days since
/// a storm are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct BarState {
    /// How far the bar and its trough lie seaward of their usual place, as a share of the way from the
    /// high-water line to the low-water line; negative, landward.
    pub(super) shift: f64,
    /// How much of its usual relief the bar has: the crest's height over the trough's bottom.
    pub(super) relief: f64,
    /// How many times its usual gap two places for a mui are apart, one or more: a place is drawn at the usual
    /// gaps and moved out along its stretch (`beach::placed`).
    pub(super) spacing: f64,
    /// How many times its usual width a mui's channel is.
    pub(super) width: f64,
    /// Of the places a mui may be, the share with an open mui and the share with one filled in. The rest
    /// have none, and the bar runs on whole. The usual: by eye, no study gives a share; at Noordwijk most rips
    /// stayed open and some filled in as the tide fell, filled ones lying further up the beach (Quartel 2009).
    pub(super) chances: (f64, f64),
    /// Of the muis beside the groynes, the share that is open (`beach::Beach::new`); the rest are filled in.
    /// A groyne's rip is held where it is by the structure and so outlasts a free one (the permanent,
    /// structure-held rips of Short, *Handbook of Beach and Shoreface Morphodynamics*, 1999), but it too
    /// fills as the waves stay low. By eye.
    pub(super) held_open: f64,
}

/// A smoothstep from one state to the next, `share` of the way.
fn between(from: BarState, to: BarState, share: f64) -> BarState {
    let mix = |from: f64, to: f64| from + (to - from) * share;
    BarState {
        shift: mix(from.shift, to.shift),
        relief: mix(from.relief, to.relief),
        spacing: mix(from.spacing, to.spacing),
        width: mix(from.width, to.width),
        chances: (
            mix(from.chances.0, to.chances.0),
            mix(from.chances.1, to.chances.1),
        ),
        held_open: mix(from.held_open, to.held_open),
    }
}

impl BarState {
    /// The beach as the generator made it before it knew of storms, and what a map that does not say gets:
    /// the stage of five to fourteen days after a storm, with the Argus studies' rips (`beach.rs`).
    pub(super) const USUAL: BarState = BarState {
        shift: 0.0,
        relief: 1.0,
        spacing: 1.0,
        width: 1.0,
        chances: (0.7, 0.15),
        held_open: 1.0,
    };

    /// The first stage, up to two days after a storm: the bar pushed out to the low-water line's edge and
    /// flattened to 0.6 of its relief, the rips twice as far apart (a bar a good deal further out has a surf
    /// zone twice as wide) and half as wide again, nearly all of them open. By eye.
    const JUST_AFTER: BarState = BarState {
        shift: 0.06,
        relief: 0.6,
        spacing: 2.0,
        width: 1.5,
        chances: (0.8, 0.05),
        held_open: 1.0,
    };

    /// The last stage, from six weeks of calm: the bar welded on, its crest a third as high over a trough
    /// the sand has half filled and moved up the beach by 0.08 of its way, most places a mui may be with
    /// one filled in and hardly one open, and two in five of the groynes' muis still open. By eye.
    const WELDED: BarState = BarState {
        shift: -0.08,
        relief: 0.35,
        spacing: 1.0,
        width: 1.0,
        chances: (0.1, 0.6),
        held_open: 0.4,
    };

    /// The days after a storm the first stage lasts to, and the usual one from to, in days. By eye, from the
    /// hours a storm takes to erode and the days the first rips take to cut the bar again.
    const STORM_STAGE: (f64, f64) = (2.0, 5.0);

    /// The days the usual stage lasts to, and the welded one from, in days: weeks, the bar's welding six
    /// weeks for the Delft study.
    const CALM_STAGE: (f64, f64) = (14.0, 42.0);

    /// How the bar and the muis stand `days` after a storm; `None`, a map that does not say, is
    /// `USUAL`.
    pub(super) fn after(days: Option<u32>) -> BarState {
        let Some(days) = days else {
            return BarState::USUAL;
        };
        let days = f64::from(days);
        if days < BarState::STORM_STAGE.0 {
            BarState::JUST_AFTER
        } else if days < BarState::STORM_STAGE.1 {
            let share = smoothstep(BarState::STORM_STAGE.0, BarState::STORM_STAGE.1, days);
            between(BarState::JUST_AFTER, BarState::USUAL, share)
        } else if days <= BarState::CALM_STAGE.0 {
            BarState::USUAL
        } else if days < BarState::CALM_STAGE.1 {
            let share = smoothstep(BarState::CALM_STAGE.0, BarState::CALM_STAGE.1, days);
            between(BarState::USUAL, BarState::WELDED, share)
        } else {
            BarState::WELDED
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_map_that_says_nothing_and_one_in_the_usual_stage_have_the_usual_beach() {
        assert_eq!(BarState::after(None), BarState::USUAL);
        for days in 5..=14 {
            assert_eq!(BarState::after(Some(days)), BarState::USUAL, "{days}");
        }
    }

    #[test]
    fn the_stages_run_from_a_storm_through_the_usual_beach_to_a_welded_bar() {
        let (storm, usual, welded) = (
            BarState::after(Some(0)),
            BarState::after(Some(8)),
            BarState::after(Some(60)),
        );
        // just after: further out, lower, fewer and wider, mostly open
        assert!(storm.shift > usual.shift && storm.relief < usual.relief);
        assert!(storm.spacing > usual.spacing && storm.width > usual.width);
        assert!(storm.chances.0 > usual.chances.0);
        assert_eq!(storm.held_open, usual.held_open);
        // after weeks: inshore, lower, most filled
        assert!(welded.shift < usual.shift && welded.relief < usual.relief);
        assert!(welded.chances.1 > welded.chances.0 && welded.chances.0 < usual.chances.0);
        assert!(welded.held_open < usual.held_open && welded.held_open > welded.chances.0);
        // and the welded stage goes on
        assert_eq!(BarState::after(Some(42)), welded);
        assert_eq!(BarState::after(Some(4000)), welded);
    }

    #[test]
    fn the_stages_run_into_each_other_smoothly_with_no_day_that_undoes_the_one_before() {
        let state = |days: u32| BarState::after(Some(days));
        // from the storm to the usual beach the relief only rises and the gap between places only falls
        for days in 0..8 {
            assert!(state(days + 1).relief >= state(days).relief, "{days}");
            assert!(state(days + 1).spacing <= state(days).spacing, "{days}");
        }
        // and from it to the welded bar the relief only falls and the filled muis only grow
        for days in 8..60 {
            assert!(state(days + 1).relief <= state(days).relief, "{days}");
            assert!(state(days + 1).chances.1 >= state(days).chances.1, "{days}");
        }
        // none of them a jump in the weeks of calm
        for days in 14..42 {
            assert!(
                (state(days + 1).relief - state(days).relief).abs() < 0.05,
                "{days}"
            );
        }
    }
}
