//! The strip down the left of the window: what can be chosen and where each
//! row is. The strip is drawn from an SVG (`palette_svg.rs`); this file is the
//! arithmetic both the drawing and a click on it agree on.

use atrium_tiles::{TileKind, WayKind};

/// The strip's width in logical pixels, whatever the screen's scale.
pub const WIDTH: f64 = 220.0;

const ROW_HEIGHT: f64 = 26.0;
const TOP_MARGIN: f64 = 10.0;
/// Space between the tools and the kinds.
const GROUP_GAP: f64 = 14.0;

/// What a click on a row chooses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Raise,
    Lower,
    Level,
    Erase,
    /// Draws a footpath (`WayKind::Footpath`) over the map.
    Footpath,
    /// Draws a farm track (`WayKind::Track`) over the map.
    Track,
    /// Erases the paths drawn over the map, and the generated one.
    ErasePath,
    Kind(TileKind),
}

const TOOLS: [Choice; 7] = [
    Choice::Raise,
    Choice::Lower,
    Choice::Level,
    Choice::Erase,
    Choice::Footpath,
    Choice::Track,
    Choice::ErasePath,
];

impl Choice {
    /// What the row says and the window's title says.
    pub fn label(self) -> &'static str {
        match self {
            Choice::Raise => "raise",
            Choice::Lower => "lower",
            Choice::Level => "level",
            Choice::Erase => "erase",
            Choice::Footpath => "footpath",
            Choice::Track => "track",
            Choice::ErasePath => "erase path",
            Choice::Kind(kind) => kind.name(),
        }
    }

    /// Whether a left drag over the map draws with the choice (a path tool) and does not turn the camera.
    pub fn draws_paths(self) -> bool {
        matches!(self, Choice::Footpath | Choice::Track | Choice::ErasePath)
    }

    /// The kind of way the choice draws, if it draws one.
    pub fn way_kind(self) -> Option<WayKind> {
        match self {
            Choice::Footpath => Some(WayKind::Footpath),
            Choice::Track => Some(WayKind::Track),
            _ => None,
        }
    }

    /// The choice a name stands for, as a command line spells it.
    pub fn from_label(name: &str) -> Option<Choice> {
        TOOLS
            .into_iter()
            .find(|tool| tool.label() == name)
            .or_else(|| TileKind::from_name(name).map(Choice::Kind))
    }
}

/// One row of the strip: where it is, in logical pixels from the strip's top.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Row {
    pub choice: Choice,
    pub top: f64,
    pub height: f64,
}

/// Every row, top to bottom.
pub fn rows() -> Vec<Row> {
    let mut rows = Vec::new();
    let mut top = TOP_MARGIN;
    for choice in TOOLS {
        rows.push(Row {
            choice,
            top,
            height: ROW_HEIGHT,
        });
        top += ROW_HEIGHT;
    }
    top += GROUP_GAP;
    for kind in TileKind::ALL {
        rows.push(Row {
            choice: Choice::Kind(kind),
            top,
            height: ROW_HEIGHT,
        });
        top += ROW_HEIGHT;
    }
    rows
}

/// How tall the strip's drawing is, in logical pixels.
pub fn height() -> f64 {
    let last = rows().pop().expect("the strip has rows");
    last.top + last.height + TOP_MARGIN
}

/// The row at `y` logical pixels from the strip's top, if there is one.
pub fn choice_at(y: f64) -> Option<Choice> {
    rows()
        .into_iter()
        .find(|row| y >= row.top && y < row.top + row.height)
        .map(|row| row.choice)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_strip_has_the_seven_tools_then_every_kind() {
        let choices: Vec<Choice> = rows().iter().map(|row| row.choice).collect();
        assert_eq!(choices.len(), TOOLS.len() + TileKind::ALL.len());
        assert_eq!(choices[..TOOLS.len()], TOOLS);
        assert_eq!(choices[TOOLS.len()], Choice::Kind(TileKind::ALL[0]));
    }

    #[test]
    fn a_point_on_a_row_is_that_row_and_a_point_in_a_gap_or_margin_is_none() {
        for row in rows() {
            assert_eq!(choice_at(row.top + 1.0), Some(row.choice));
            assert_eq!(choice_at(row.top + row.height - 0.5), Some(row.choice));
        }
        assert_eq!(choice_at(2.0), None);
        assert_eq!(
            choice_at(TOP_MARGIN + TOOLS.len() as f64 * ROW_HEIGHT + 3.0),
            None
        );
        assert_eq!(choice_at(height() + 5.0), None);
        assert_eq!(choice_at(-1.0), None);
    }

    #[test]
    fn rows_do_not_overlap_and_end_above_the_strips_height() {
        let rows = rows();
        for pair in rows.windows(2) {
            assert!(pair[0].top + pair[0].height <= pair[1].top);
        }
        let last = rows.last().unwrap();
        assert!(last.top + last.height < height());
    }

    #[test]
    fn a_name_is_a_tool_or_a_kind() {
        assert_eq!(Choice::from_label("erase"), Some(Choice::Erase));
        assert_eq!(
            Choice::from_label("wood"),
            Some(Choice::Kind(TileKind::Wood))
        );
        assert_eq!(Choice::from_label("footpath"), Some(Choice::Footpath));
        assert_eq!(Choice::from_label("track"), Some(Choice::Track));
        assert_eq!(Choice::from_label("erase path"), Some(Choice::ErasePath));
        assert_eq!(Choice::from_label("water"), None);
        for row in rows() {
            assert_eq!(Choice::from_label(row.choice.label()), Some(row.choice));
        }
    }

    #[test]
    fn the_path_tools_draw_and_only_the_two_that_draw_have_a_kind_of_way() {
        let drawing: Vec<Choice> = rows()
            .iter()
            .map(|row| row.choice)
            .filter(|choice| choice.draws_paths())
            .collect();
        assert_eq!(
            drawing,
            [Choice::Footpath, Choice::Track, Choice::ErasePath]
        );
        assert_eq!(Choice::Footpath.way_kind(), Some(WayKind::Footpath));
        assert_eq!(Choice::Track.way_kind(), Some(WayKind::Track));
        assert_eq!(Choice::ErasePath.way_kind(), None);
        assert_eq!(Choice::Erase.way_kind(), None);
    }
}
