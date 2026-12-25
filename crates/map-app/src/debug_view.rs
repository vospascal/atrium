//! The debug views of the water: the shader's drawing replaced by what it is given, in false colour,
//! so that a generator bug is not taken for a shader bug (twice it was: a river mouth with no depth looked
//! like a shader that could not draw one). One view at a time; it is a number in the view's uniform
//! (`water.wgsl`, `debug_colour`), so a change of view rebuilds nothing.
//!
//! This is the list of the views, their names and their legends, which the key, the `world` tool and
//! `--debug` all read; the colours are in the shader, where they are made from the same numbers as the
//! look is (the legend here says what they mean).

/// What the water's drawing shows. `Off` is the look itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DebugView {
    #[default]
    Off,
    Depth,
    Flow,
    Kind,
    Sea,
    Wetness,
    Filled,
    Shelter,
    Slope,
    Phase,
    Near,
    /// The smallest detail a shader draws in full at each place (`by_size.rs`, `detail_seen`).
    Detail,
    /// The circle of confusion of the depth of field (`passes.wgsl`), not the water's.
    Circle,
    /// The ambient occlusion's term alone (`passes.wgsl`).
    Occlusion,
    /// How near the swell is to breaking, and how much a current against it raises it (`wave_current.rs`).
    Breaking,
    /// What the ground's shader is given of a rock (`rock.rs`): turf, the brow's soil, the bare face, the cliff's
    /// foot, and the bands and joints it draws on the face.
    Rock,
    /// What the sea does at a steep shore and how far its white water reaches (`steep_shore.rs`).
    Shore,
    /// How much dew each place has (`dew.wgsl`), drawn by the pass over the frame.
    Dew,
    /// The optical depth of the fog and the haze to what is seen (`fog.wgsl`), not the water's.
    Fog,
    /// How hard it rains at each place and the gust ahead of it (`shower.wgsl`), drawn by the same pass.
    Rain,
    /// The water each place holds (`wet_ground.rs`), drawn by the same pass.
    Puddles,
}

impl DebugView {
    /// Every view, in the order the key goes through them.
    pub const ALL: [DebugView; 21] = [
        DebugView::Off,
        DebugView::Depth,
        DebugView::Flow,
        DebugView::Kind,
        DebugView::Sea,
        DebugView::Wetness,
        DebugView::Filled,
        DebugView::Shelter,
        DebugView::Slope,
        DebugView::Phase,
        DebugView::Near,
        DebugView::Detail,
        DebugView::Circle,
        DebugView::Occlusion,
        DebugView::Breaking,
        // the shore's is before the rock's: the water's shader knows its views by their numbers, and the rock's by
        // a constant written from this list (`DEBUG_ROCK`)
        DebugView::Shore,
        DebugView::Rock,
        DebugView::Dew,
        DebugView::Fog,
        DebugView::Rain,
        DebugView::Puddles,
    ];

    pub fn name(self) -> &'static str {
        match self {
            DebugView::Off => "off",
            DebugView::Depth => "depth",
            DebugView::Flow => "flow",
            DebugView::Kind => "kind",
            DebugView::Sea => "sea",
            DebugView::Wetness => "wetness",
            DebugView::Filled => "filled",
            DebugView::Shelter => "shelter",
            DebugView::Slope => "slope",
            DebugView::Phase => "phase",
            DebugView::Near => "near",
            DebugView::Detail => "detail",
            DebugView::Circle => "circle",
            DebugView::Occlusion => "occlusion",
            DebugView::Breaking => "breaking",
            DebugView::Rock => "rock",
            DebugView::Shore => "shore",
            DebugView::Dew => "dew",
            DebugView::Fog => "fog",
            DebugView::Rain => "rain",
            DebugView::Puddles => "puddles",
        }
    }

    pub fn from_name(name: &str) -> Option<DebugView> {
        DebugView::ALL.into_iter().find(|view| view.name() == name)
    }

    /// The names, for a message that says what is allowed.
    pub fn names() -> String {
        DebugView::ALL.map(DebugView::name).join(", ")
    }

    /// Whether this view is a pass over the frame (`passes.wgsl`) and not a view of what the water is given: the
    /// water draws as it does with no view.
    pub fn is_pass_view(self) -> bool {
        matches!(
            self,
            DebugView::Circle
                | DebugView::Occlusion
                | DebugView::Dew
                | DebugView::Fog
                | DebugView::Rain
                | DebugView::Puddles
        )
    }

    /// The view the water's shader is given: the pass views are not its.
    pub fn for_water(self) -> DebugView {
        if self.is_pass_view() {
            DebugView::Off
        } else {
            self
        }
    }

    /// The number the shader switches on (`water.wgsl` reads it as `view.water.y`).
    pub fn index(self) -> u32 {
        DebugView::ALL
            .iter()
            .position(|view| *view == self)
            .expect("every view is in the list") as u32
    }

    /// The view after this one; the last goes back to `Off`.
    pub fn next(self) -> DebugView {
        DebugView::ALL[(self.index() as usize + 1) % DebugView::ALL.len()]
    }

    /// What the colours mean, in one line, for the title and for what is printed once when the view changes.
    pub fn legend(self) -> &'static str {
        match self {
            DebugView::Off => "the look",
            DebugView::Depth => {
                "depth: magenta = painted water with no depth (a bug), then yellow shallow to dark blue deep (the tables' deepest); grey = the drawing, no water"
            }
            DebugView::Flow => {
                "flow: hue is the way it goes (red east, green-yellow north, cyan west, violet south), strength is the speed (full at the river's), grey = still"
            }
            DebugView::Kind => {
                "kind: the tint the drawing gives the water, its differences stretched (the field has no kind channel: sea, lake and the small waters differ only by tint)"
            }
            DebugView::Sea => "sea: orange = fresh (a river, a lake), blue = the sea, between = a mouth",
            DebugView::Wetness => {
                "wetness: yellow = the field has water and the shader paints it, green = the field has water and nothing is painted, red = painted where the field has none"
            }
            DebugView::Filled => {
                "filled: orange = the field has water where the drawing has none (the gap fill and the shore's margin), pale blue = water in both"
            }
            DebugView::Shelter => {
                "shelter: how much of the open sea's wave height gets to each place past the land upwind, black for none through red and yellow to white for all of it; sea only"
            }
            DebugView::Slope => {
                "slope: the local slope of the bed over a few metres, black = flat to white = 1 in 20; sea only"
            }
            DebugView::Phase => {
                "phase: where in its cycle the wave is at time 0, black to white, the crest where white falls to black; blue = not a beach proper (the plane wave, a bed steeper than 1 in 33, or mostly fresh water); sea only"
            }
            DebugView::Near => {
                "near: white = a beach (rows of waves made from the depth), black = a floor (a plane wave); sea only"
            }
            DebugView::Detail => {
                "detail: the smallest detail a shader draws in full at each place (smaller ones go over into their average), white = 3 cm, orange = 1 m, dark blue = 30 m and more, a dark line at 10 cm, 1 m and 10 m; on the chunks that have water"
            }
            DebugView::Circle => {
                "circle: the depth of field's circle of confusion, black = sharp, orange = blurred in front of the focus, blue = behind it, full colour at the mode's widest blur (the mild mode's if the mode is off); the whole picture, no blur applied"
            }
            DebugView::Occlusion => {
                "occlusion: the ambient occlusion's term alone, white = open, black = closed in, at full strength; the whole picture"
            }
            DebugView::Breaking => {
                "breaking: the swell's mean wave over the height at which it breaks there at this tide, dark blue = far from it, green half way, white = it breaks; red over it as much as a current against the waves raises them (full at half as high again); sea only"
            }
            DebugView::Dew => {
                "dew: the drawing grey, and on grass and low plants the dew there, dark blue = little, white = 0.2 mm and more; the whole picture"
            }
            DebugView::Rain => {
                "rain: how hard it rains at each place, each doubling a step: dark blue = 0.5 mm an hour, green = 4, yellow = 32 and more, the drawing's grey = none; red over it = the gust ahead of a shower, full at 3 m/s; the whole picture"
            }
            DebugView::Puddles => {
                "puddles: the water each place holds, blue = its surface is wet, green = water stands on the soil, red = it stands where the ground is trodden, each full at the most there can be, the drawing's grey = dry or alike all over; the whole picture"
            }
            DebugView::Rock => {
                "rock: what the ground's shader is given of a rock, grey = none; on it green = turf, orange = the cliff's foot, brown = the brow's soil, white = the bare face (slate blue where the sea covers it at high tide), its bands blue and its joints red"
            }
            DebugView::Fog => {
                "the optical depth of the fog and haze to what is seen: black none, blue 0.1, green 0.3, yellow 1, red 3 and more"
            }
            DebugView::Shore => {
                "shore: what the sea's mean wave does at a steep shore (steeper than 1 in 4), green = it plunges, yellow = it collapses or surges up the face, red = it breaks against a wall, blue = a wall throws it back (it stands), grey = it spills; bright inside the band of white water, dark out to where the shore reaches (11 m), the grey darker where no steep shore is near enough to be looked for; sea only"
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_reads_back_as_its_view_and_a_wrong_one_is_none() {
        for view in DebugView::ALL {
            assert_eq!(DebugView::from_name(view.name()), Some(view));
        }
        assert_eq!(DebugView::from_name("Depth"), None);
        assert_eq!(DebugView::from_name("nonsense"), None);
    }

    #[test]
    fn the_indices_are_the_list_positions_with_off_the_zero_the_shader_tests_for() {
        assert_eq!(DebugView::default(), DebugView::Off);
        assert_eq!(DebugView::Off.index(), 0);
        let indices: Vec<u32> = DebugView::ALL.map(DebugView::index).to_vec();
        assert_eq!(
            indices,
            [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20]
        );
        // the water's shader draws the shore's view by its number
        assert_eq!(DebugView::Shore.index(), 15);
    }

    #[test]
    fn the_key_goes_through_every_view_and_back_to_off() {
        let mut view = DebugView::Off;
        let mut seen = Vec::new();
        for _ in 0..DebugView::ALL.len() {
            view = view.next();
            seen.push(view);
        }
        assert_eq!(seen.last(), Some(&DebugView::Off));
        assert_eq!(seen.len(), DebugView::ALL.len());
        assert_eq!(seen[0], DebugView::Depth);
    }

    #[test]
    fn the_pass_views_are_not_the_waters_and_the_water_draws_as_it_does_for_them() {
        assert!(DebugView::Circle.is_pass_view() && DebugView::Occlusion.is_pass_view());
        assert!(!DebugView::Near.is_pass_view() && !DebugView::Off.is_pass_view());
        assert_eq!(DebugView::Circle.for_water(), DebugView::Off);
        assert_eq!(DebugView::Phase.for_water(), DebugView::Phase);
    }

    #[test]
    fn every_view_has_a_legend() {
        for view in DebugView::ALL {
            assert!(!view.legend().is_empty());
        }
    }
}
