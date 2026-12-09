//! The strip down the left of the window: what can be chosen and where each
//! row is. The strip is drawn from an SVG (`palette_svg.rs`); this file is the
//! arithmetic both the drawing and a click on it agree on.

use atrium_tiles::TileKind;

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
    Kind(TileKind),
}

const TOOLS: [Choice; 4] = [Choice::Raise, Choice::Lower, Choice::Level, Choice::Erase];

impl Choice {
    /// What the row says and the window's title says.
    pub fn label(self) -> &'static str {
        match self {
            Choice::Raise => "raise",
            Choice::Lower => "lower",
            Choice::Level => "level",
            Choice::Erase => "erase",
            Choice::Kind(kind) => kind.name(),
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
    fn the_strip_has_the_four_tools_then_every_kind() {
        let choices: Vec<Choice> = rows().iter().map(|row| row.choice).collect();
        assert_eq!(choices.len(), 4 + TileKind::ALL.len());
        assert_eq!(choices[..4], TOOLS);
        assert_eq!(choices[4], Choice::Kind(TileKind::ALL[0]));
    }

    #[test]
    fn a_point_on_a_row_is_that_row_and_a_point_in_a_gap_or_margin_is_none() {
        for row in rows() {
            assert_eq!(choice_at(row.top + 1.0), Some(row.choice));
            assert_eq!(choice_at(row.top + row.height - 0.5), Some(row.choice));
        }
        assert_eq!(choice_at(2.0), None);
        assert_eq!(choice_at(TOP_MARGIN + 4.0 * ROW_HEIGHT + 3.0), None);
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
        assert_eq!(Choice::from_label("water"), None);
        for row in rows() {
            assert_eq!(Choice::from_label(row.choice.label()), Some(row.choice));
        }
    }
}
