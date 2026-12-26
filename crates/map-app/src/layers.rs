//! The layers: what the map shows, picked from a button in the bottom left corner of the map, as a map
//! app's layers are (Pascal, 2026-12-13). The look is everything; the ground is the look's ground without what
//! stands on it; the drawing is the generator's blueprint as it is, with nothing painted over it (Pascal,
//! 2026-12-26: "we still need the old one as well"); and each debug view (`debug_view.rs`) is a layer too, so
//! that what a shader is given is a click away. Pure: which layer the world shows, what choosing one
//! changes, and where each button is, which the picture (`layers_svg.rs`) and a click agree on. Sizes
//! are logical pixels.
//!
//! A layer is a set of the switches the `world` tool and the keys already have, not a mode of its
//! own: choosing one is the tool's change (`Layer::change`), and which one is shown is read back from
//! the switches (`Layer::of`), so a key that turns the grass off is seen in the button too.

use crate::control::world::StateChange;
use crate::debug_view::DebugView;

/// The switches a layer is read back from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Switches {
    pub debug: DebugView,
    pub ground_paint: bool,
    pub living_water: bool,
    pub plants: bool,
    pub occlusion: bool,
    pub trees: bool,
}

/// What the map shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    /// Everything: the living water, the grass, the trees, the occlusion.
    Look,
    /// The painted ground alone: the look without the living water, what stands on the ground or the occlusion.
    Ground,
    /// The generator's drawing alone, laid on the relief: its flat colours, its water, its contour lines and their
    /// heights, by its own light.
    Drawing,
    /// A debug view in place of the water's look, or a pass's (never `DebugView::Off`).
    Debug(DebugView),
}

/// The layers that are a map, each a tile in the panel.
pub const MAPS: [Layer; 3] = [Layer::Look, Layer::Ground, Layer::Drawing];

impl Layer {
    /// Every layer, in the order the panel shows them: the maps, then the debug views.
    pub fn all() -> impl Iterator<Item = Layer> {
        MAPS.into_iter().chain(
            DebugView::ALL
                .into_iter()
                .filter(|view| *view != DebugView::Off)
                .map(Layer::Debug),
        )
    }

    /// The layer the switches show: a debug view if one is on; with the grass, the occlusion and the trees off the
    /// drawing if the ground is not painted (no living water is drawn over it then, whether it is on or not), and the
    /// ground if it is and the living water is off; and otherwise the look.
    pub fn of(switches: &Switches) -> Layer {
        let bare = !switches.plants && !switches.occlusion && !switches.trees;
        if switches.debug != DebugView::Off {
            Layer::Debug(switches.debug)
        } else if bare && !switches.ground_paint {
            Layer::Drawing
        } else if bare && !switches.living_water {
            Layer::Ground
        } else {
            Layer::Look
        }
    }

    /// What choosing it changes. A debug view changes only the view: the water's shader draws it
    /// whether the water lives or not.
    pub fn change(self) -> StateChange {
        let map = |ground_paint: bool, on: bool| StateChange {
            ground_paint: Some(ground_paint),
            living_water: Some(on),
            plants: Some(on),
            ao: Some(on),
            trees: Some(on),
            timber: Some(on),
            birds: Some(on),
            animals: Some(on),
            debug: Some(DebugView::Off),
            ..StateChange::default()
        };
        match self {
            Layer::Look => map(true, true),
            Layer::Ground => map(true, false),
            Layer::Drawing => map(false, false),
            Layer::Debug(view) => StateChange {
                debug: Some(view),
                ..StateChange::default()
            },
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Layer::Look => "look",
            Layer::Ground => "ground",
            Layer::Drawing => "drawing",
            Layer::Debug(view) => view.name(),
        }
    }

    pub fn from_name(name: &str) -> Option<Layer> {
        Layer::all().find(|layer| layer.name() == name)
    }

    /// The names, for a message that refuses another.
    pub fn names() -> String {
        Layer::all().map(Layer::name).collect::<Vec<_>>().join(", ")
    }

    /// What its button says.
    pub fn label(self) -> String {
        let name = self.name();
        let mut letters = name.chars();
        letters.next().map_or_else(String::new, |first| {
            first.to_uppercase().chain(letters).collect()
        })
    }
}

/// What a click on the control does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    /// The button: the panel opens or closes.
    Toggle,
    Choose(Layer),
}

/// Space between the control and the map area's left and bottom edges, as the scale's.
const MARGIN: f64 = 14.0;

/// The side of the button.
pub const BUTTON: f64 = 64.0;

/// Space between the panel and the button.
const GAP: f64 = 8.0;

/// Space round what is inside the panel.
pub const PADDING: f64 = 10.0;

/// A map's tile in the panel, and the line under it that says its name.
pub const TILE_WIDTH: f64 = 64.0;
pub const TILE_HEIGHT: f64 = 44.0;
pub const TILE_LABEL: f64 = 16.0;
const TILE_GAP: f64 = 12.0;

/// A debug view's button in the panel, in rows of `COLUMNS`.
pub const CHIP_WIDTH: f64 = 92.0;
pub const CHIP_HEIGHT: f64 = 24.0;
const CHIP_GAP: f64 = 6.0;
const COLUMNS: usize = 3;

/// Space between the maps and the debug views.
const SECTION_GAP: f64 = 12.0;

/// Where the debug views begin, from the panel's top.
const CHIPS_TOP: f64 = PADDING + TILE_HEIGHT + TILE_LABEL + SECTION_GAP;

fn rows() -> usize {
    (Layer::all().count() - MAPS.len()).div_ceil(COLUMNS)
}

/// How wide and tall the panel is.
pub fn panel_size() -> (f64, f64) {
    let rows = rows() as f64;
    (
        2.0 * PADDING + COLUMNS as f64 * CHIP_WIDTH + (COLUMNS - 1) as f64 * CHIP_GAP,
        CHIPS_TOP + rows * CHIP_HEIGHT + (rows - 1.0).max(0.0) * CHIP_GAP + PADDING,
    )
}

/// How wide and tall the control's picture is: the button, and with the panel open the panel above it.
pub fn size(open: bool) -> (f64, f64) {
    if open {
        let (width, height) = panel_size();
        (width.max(BUTTON), height + GAP + BUTTON)
    } else {
        (BUTTON, BUTTON)
    }
}

/// Where the picture's top left corner is, in a window whose map area begins `map_left` from its left
/// and is `window_height` tall.
pub fn corner(map_left: f64, window_height: f64, open: bool) -> (f64, f64) {
    let (_, height) = size(open);
    (map_left + MARGIN, window_height - MARGIN - height)
}

/// Where the button is in the picture: left, top, width, height.
pub fn button(open: bool) -> [f64; 4] {
    let (_, height) = size(open);
    [0.0, height - BUTTON, BUTTON, BUTTON]
}

/// Where each layer's button is in the open panel, from the picture's top left: the maps' tiles (their
/// names under them are not in the rectangle) and the debug views' chips.
pub fn places() -> Vec<(Layer, [f64; 4])> {
    Layer::all()
        .enumerate()
        .map(|(index, layer)| {
            let place = if index < MAPS.len() {
                [
                    PADDING + index as f64 * (TILE_WIDTH + TILE_GAP),
                    PADDING,
                    TILE_WIDTH,
                    TILE_HEIGHT,
                ]
            } else {
                let chip = index - MAPS.len();
                let (row, column) = (chip / COLUMNS, chip % COLUMNS);
                [
                    PADDING + column as f64 * (CHIP_WIDTH + CHIP_GAP),
                    CHIPS_TOP + row as f64 * (CHIP_HEIGHT + CHIP_GAP),
                    CHIP_WIDTH,
                    CHIP_HEIGHT,
                ]
            };
            (layer, place)
        })
        .collect()
}

/// What a click `x`, `y` from the picture's top left hits, if anything.
pub fn hit(x: f64, y: f64, open: bool) -> Option<Hit> {
    let inside = |[left, top, width, height]: [f64; 4]| {
        x >= left && x < left + width && y >= top && y < top + height
    };
    if inside(button(open)) {
        return Some(Hit::Toggle);
    }
    if !open {
        return None;
    }
    places()
        .into_iter()
        .find(|(_, place)| inside(*place))
        .map(|(layer, _)| Hit::Choose(layer))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_layers_are_the_maps_and_every_debug_view_once_by_name() {
        let names: Vec<_> = Layer::all().map(Layer::name).collect();
        assert_eq!(names[..3], ["look", "ground", "drawing"]);
        assert_eq!(names.len(), DebugView::ALL.len() + 2, "every view but off");
        for layer in Layer::all() {
            assert_eq!(Layer::from_name(layer.name()), Some(layer));
        }
        assert_eq!(Layer::from_name("off"), None);
        assert_eq!(Layer::Debug(DebugView::Flow).label(), "Flow");
    }

    #[test]
    fn a_chosen_layer_is_the_layer_its_switches_read_back_as() {
        for layer in Layer::all() {
            // from a world with everything on, and from one with everything off
            for start in [true, false] {
                let change = layer.change();
                let switches = Switches {
                    debug: change.debug.unwrap_or(DebugView::Off),
                    ground_paint: change.ground_paint.unwrap_or(start),
                    living_water: change.living_water.unwrap_or(start),
                    plants: change.plants.unwrap_or(start),
                    occlusion: change.ao.unwrap_or(start),
                    trees: change.trees.unwrap_or(start),
                };
                assert_eq!(Layer::of(&switches), layer, "{layer:?} from {start}");
            }
        }
    }

    #[test]
    fn one_switch_by_hand_goes_from_a_map_to_the_one_it_then_is() {
        let look = Switches {
            debug: DebugView::Off,
            ground_paint: true,
            living_water: true,
            plants: true,
            occlusion: true,
            trees: true,
        };
        // the grass off alone is still the look, and so are the trees off alone and the bare drawing under trees
        for by_hand in [
            Switches {
                plants: false,
                ..look
            },
            Switches {
                trees: false,
                ..look
            },
            Switches {
                ground_paint: false,
                ..look
            },
        ] {
            assert_eq!(Layer::of(&by_hand), Layer::Look);
        }
        let ground = Switches {
            living_water: false,
            plants: false,
            occlusion: false,
            trees: false,
            ..look
        };
        assert_eq!(Layer::of(&ground), Layer::Ground);
        let drawing = Switches {
            ground_paint: false,
            ..ground
        };
        assert_eq!(Layer::of(&drawing), Layer::Drawing);
        // no living water is drawn over the bare drawing
        assert_eq!(
            Layer::of(&Switches {
                living_water: true,
                ..drawing
            }),
            Layer::Drawing
        );
    }

    #[test]
    fn the_button_toggles_and_each_layer_is_hit_where_it_is_drawn_and_nowhere_when_closed() {
        for open in [false, true] {
            let [left, top, width, height] = button(open);
            assert_eq!(
                hit(left + width / 2.0, top + height / 2.0, open),
                Some(Hit::Toggle)
            );
            let (picture_width, picture_height) = size(open);
            assert!(left + width <= picture_width && top + height <= picture_height);
        }
        let (panel_width, panel_height) = panel_size();
        let places = places();
        assert_eq!(places.len(), Layer::all().count());
        for (index, (layer, [left, top, width, height])) in places.iter().enumerate() {
            assert!(
                left + width <= panel_width && top + height <= panel_height,
                "{layer:?} in the panel"
            );
            assert_eq!(
                hit(left + width / 2.0, top + height / 2.0, true),
                Some(Hit::Choose(*layer))
            );
            assert_ne!(
                hit(left + width / 2.0, top + height / 2.0, false),
                Some(Hit::Choose(*layer)),
                "no layer is chosen while closed"
            );
            // no two overlap
            for (other, [other_left, other_top, other_width, other_height]) in &places[index + 1..]
            {
                let apart = left + width <= *other_left
                    || other_left + other_width <= *left
                    || top + height <= *other_top
                    || other_top + other_height <= *top;
                assert!(apart, "{layer:?} and {other:?}");
            }
        }
        // the panel's padding hits nothing
        assert_eq!(hit(1.0, 1.0, true), None);
    }

    #[test]
    fn the_control_stands_in_the_bottom_left_of_the_map_area() {
        for open in [false, true] {
            let (left, top) = corner(220.0, 900.0, open);
            let (_, height) = size(open);
            assert_eq!(left, 220.0 + MARGIN);
            assert_eq!(top + height, 900.0 - MARGIN);
        }
    }
}
