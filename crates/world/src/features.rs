//! The features of a scene: the trees, hedges, ponds and fields that sounds
//! can find, drawn on the ground and given heights.
//!
//! A feature is a shape (a point, a line or an area) with a height, a kind
//! and an optional name. In a scene file the `features:` section is a mapping
//! from id to feature, in file order like `sounds:`:
//!
//! ```yaml
//! features:
//!   oak:
//!     name: Oak
//!     kind: tree
//!     at: [9.0, 11.0]
//!     crown: 5.0
//!     height: 12.0
//!   west-hedge:
//!     kind: hedge
//!     line: [[-14.0, -4.0], [-11.0, 4.0], [-7.0, 9.0]]
//!     width: 1.5
//!     height: 2.5
//!   pond:
//!     kind: pond
//!     area: [[3.0, -12.0], [8.0, -12.0], [8.0, -8.0], [3.0, -9.0]]
//! ```
//!
//! Points are `[x, y]` in metres, in the frame a sound's `place` is written
//! in: x east, y north, from the listener's spot (heights are `z`, measured
//! from the ground, which is 0).
//!
//! The shape key must fit the kind and each kind has its own measures, each
//! with a range outside which a file is refused, naming the feature and the
//! field:
//!
//! | kind | shape | measures |
//! |---|---|---|
//! | `tree` | `at` | `crown` 0.5–20 m, `height` 0.5–40 m |
//! | `bush` | `at` | `crown` 0.3–4 m, `height` 0.3–5 m |
//! | `rock` | `at` | `size` (its radius) 0.2–5 m, `height` 0.1–5 m |
//! | `hedge` | `line` | `width` 0.3–10 m, `height` 0.5–40 m |
//! | `fence` | `line` | `height` 0.5–3 m, `width` 0.02–1 m (0.1 if left out) |
//! | `stream` | `line` | `width` 0.3–20 m |
//! | `path` | `line` | `width` 0.3–6 m (1.2 if left out) |
//! | `pond` | `area` | none |
//! | `reeds` | `area` | `height` 0.5–3 m |
//! | `field` | `area` | none |
//! | `wood` | `area` | `height` 5–40 m (the canopy top) |
//!
//! A pond or a stream may also say what its banks are made of:
//! `edge: [boulders, reeds]` takes stretches of the bank from the list in
//! turn, each a few metres long, chosen from the feature's id. The choices
//! are `boulders`, `grass`, `reeds` and `beach`; left out, the water is lined
//! with boulders. Only how the water is drawn follows from it.
//!
//! A field may say what grows on it: `cover: crop` is one of `meadow` (long
//! grass and wild flowers), `crop` (a sown field), `hay` (a cut hay meadow),
//! `pasture` (short grazed grass), `damp` (wet grassland with rushes),
//! `rough` (rough grassland with bare sand) and `heath` (rough grass with
//! drifts of heather); left out, it is a meadow. Only how the field is drawn follows from it.
//!
//! A fence may say how it is built: `style: wall` is one of `wire` (posts
//! and wire), `rails` (split rails on posts) and `wall` (dry stone); left
//! out, it is wire. `gates: [12.0]` puts a gate that many metres along its
//! line, each inside it. Only how the fence is drawn follows from them.
//!
//! A tree may say what shape it grows in: `form: pine` is one of
//! `broadleaf` (a round crown: oak, ash, lime), `pine` (a flat, open crown
//! in tufts on a bare trunk) and `birch` (a light, airy crown of drooping
//! twigs); left out, it is broadleaf. Only how the tree is drawn follows from
//! it.

use std::fmt;

use serde::de::{MapAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::{EntityId, WorldError};

/// What a feature is. The set is closed: each kind has its own measures and,
/// for some, its own way of offering perches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FeatureKind {
    /// A tree: one point, a crown radius and a top.
    Tree,
    /// A bush: a small tree.
    Bush,
    /// A rock: one point, a radius and a top.
    Rock,
    /// A hedge: a line with a width and a top.
    Hedge,
    /// A fence: a line with a top and a thin width.
    Fence,
    /// A stream: a line with a width, at the ground.
    Stream,
    /// A path: a line of trodden ground with a width.
    Path,
    /// A pond: an area of water.
    Pond,
    /// Reeds: an area of tall stems.
    Reeds,
    /// A field: an area of open ground.
    Field,
    /// A wood: an area under a canopy.
    Wood,
}

/// What a stretch of a pond's shore or a stream's bank is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Edge {
    /// Pale boulders, half in the water.
    Boulders,
    /// A grassy bank down to the water.
    Grass,
    /// Reeds standing in the shallows.
    Reeds,
    /// A sandy beach running into shallow water.
    Beach,
}

/// What grows on a field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Cover {
    /// Long grass and wild flowers.
    Meadow,
    /// A sown field in rows.
    Crop,
    /// A hay meadow, cut and lying in rows.
    Hay,
    /// Short grass, grazed.
    Pasture,
    /// Wet grassland with clumps of rushes.
    Damp,
    /// Rough grassland left to itself: mottled, tussocky, with bare sand.
    Rough,
    /// Heath: rough grass on sand with drifts of heather.
    Heath,
}

/// How a fence is built.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FenceStyle {
    /// Posts with wire strung between them.
    Wire,
    /// Split rails on posts.
    Rails,
    /// A dry stone wall.
    Wall,
}

/// What shape a tree grows in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TreeForm {
    /// A round, full crown: oak, ash, lime.
    Broadleaf,
    /// A flat, open crown in tufts of needles on a bare trunk.
    Pine,
    /// A light, airy crown of drooping twigs.
    Birch,
}

/// Which key of a scene file gives a kind its shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShapeKey {
    At,
    Line,
    Area,
}

impl ShapeKey {
    fn name(self) -> &'static str {
        match self {
            Self::At => "at",
            Self::Line => "line",
            Self::Area => "area",
        }
    }
}

/// One measure of a kind: the key it is written under, the range it must lie
/// in, and what it is when left out (`None`: it must be written).
struct Measure {
    field: &'static str,
    range: (f32, f32),
    default: Option<f32>,
}

impl Measure {
    const fn required(field: &'static str, low: f32, high: f32) -> Self {
        Self {
            field,
            range: (low, high),
            default: None,
        }
    }
}

impl FeatureKind {
    /// How wide a fence is when its file does not say (m).
    pub const FENCE_WIDTH: f32 = 0.1;
    /// How wide a path is when its file does not say (m): a field path.
    pub const PATH_WIDTH: f32 = 1.2;

    fn shape_key(self) -> ShapeKey {
        match self {
            Self::Tree | Self::Bush | Self::Rock => ShapeKey::At,
            Self::Hedge | Self::Fence | Self::Stream | Self::Path => ShapeKey::Line,
            Self::Pond | Self::Reeds | Self::Field | Self::Wood => ShapeKey::Area,
        }
    }

    /// The measure that is its `size` (crown, radius or width), if it has one.
    fn size_measure(self) -> Option<Measure> {
        Some(match self {
            Self::Tree => Measure::required("crown", 0.5, 20.0),
            Self::Bush => Measure::required("crown", 0.3, 4.0),
            Self::Rock => Measure::required("size", 0.2, 5.0),
            Self::Hedge => Measure::required("width", 0.3, 10.0),
            Self::Fence => Measure {
                field: "width",
                range: (0.02, 1.0),
                default: Some(Self::FENCE_WIDTH),
            },
            Self::Stream => Measure::required("width", 0.3, 20.0),
            Self::Path => Measure {
                field: "width",
                range: (0.3, 6.0),
                default: Some(Self::PATH_WIDTH),
            },
            Self::Pond | Self::Reeds | Self::Field | Self::Wood => return None,
        })
    }

    /// The measure that is its `height`, if it has one.
    fn height_measure(self) -> Option<Measure> {
        Some(match self {
            Self::Tree => Measure::required("height", 0.5, 40.0),
            Self::Bush => Measure::required("height", 0.3, 5.0),
            Self::Rock => Measure::required("height", 0.1, 5.0),
            Self::Hedge => Measure::required("height", 0.5, 40.0),
            Self::Fence => Measure::required("height", 0.5, 3.0),
            Self::Reeds => Measure::required("height", 0.5, 3.0),
            Self::Wood => Measure::required("height", 5.0, 40.0),
            Self::Stream | Self::Path | Self::Pond | Self::Field => return None,
        })
    }

    /// Whether a bird can sit on it: ponds, streams, paths and fields are
    /// drawn only.
    pub fn offers_perches(self) -> bool {
        !matches!(self, Self::Stream | Self::Path | Self::Pond | Self::Field)
    }
}

impl fmt::Display for FeatureKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Tree => "tree",
            Self::Bush => "bush",
            Self::Rock => "rock",
            Self::Hedge => "hedge",
            Self::Fence => "fence",
            Self::Stream => "stream",
            Self::Path => "path",
            Self::Pond => "pond",
            Self::Reeds => "reeds",
            Self::Field => "field",
            Self::Wood => "wood",
        })
    }
}

/// One feature, valid: its measures lie in their ranges and its shape fits
/// its kind. Only reading a scene file makes one, which is how a feature
/// that breaks a rule cannot exist.
#[derive(Debug, Clone, PartialEq)]
pub struct Feature {
    name: Option<String>,
    kind: FeatureKind,
    /// A point's one point, a line's points in order, an area's outline.
    points: Vec<[f32; 2]>,
    /// A tree's or bush's crown radius, a rock's radius, a hedge's, fence's
    /// or stream's width (m); 0 for an area.
    size: f32,
    /// Its top above the ground (m); 0 for a feature with none.
    height: f32,
    /// What a pond's shore or a stream's banks are made of, the stretches
    /// taking these in turn; empty for every other kind.
    edge: Vec<Edge>,
    /// What grows on a field; `None` for every other kind.
    cover: Option<Cover>,
    /// How a fence is built; `None` for every other kind.
    style: Option<FenceStyle>,
    /// Metres along a fence's line where a gate stands; empty for every
    /// other kind.
    gates: Vec<f32>,
    /// What shape a tree grows in; `None` for every other kind.
    form: Option<TreeForm>,
}

impl Feature {
    /// The name a list shows. Without one, the id is shown.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    pub fn kind(&self) -> FeatureKind {
        self.kind
    }

    /// Where it is, in metres in the frame a sound's `place` is written in:
    /// a point feature's one point, a line's points in order, an area's
    /// outline.
    pub fn points(&self) -> &[[f32; 2]] {
        &self.points
    }

    /// A tree's or bush's crown radius, a rock's radius, a hedge's, fence's
    /// or stream's width (m); 0 for an area.
    pub fn size(&self) -> f32 {
        self.size
    }

    /// Its top above the ground (m); 0 for a feature with none.
    pub fn height(&self) -> f32 {
        self.height
    }

    /// What a pond's shore or a stream's banks are made of, the stretches
    /// taking these in turn (boulders when its file does not say); empty for
    /// every other kind.
    pub fn edge(&self) -> &[Edge] {
        &self.edge
    }

    /// What grows on a field (a meadow when its file does not say); `None`
    /// for every other kind.
    pub fn cover(&self) -> Option<Cover> {
        self.cover
    }

    /// How a fence is built (wire when its file does not say); `None` for
    /// every other kind.
    pub fn style(&self) -> Option<FenceStyle> {
        self.style
    }

    /// Metres along a fence's line where a gate stands, each inside the
    /// line; empty for every other kind.
    pub fn gates(&self) -> &[f32] {
        &self.gates
    }

    /// What shape a tree grows in (broadleaf when its file does not say);
    /// `None` for every other kind.
    pub fn form(&self) -> Option<TreeForm> {
        self.form
    }
}

/// The features of a scene, each under its own id, in the order its file
/// lists them.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Features {
    entries: Vec<(EntityId, Feature)>,
}

impl Features {
    /// How many features the scene holds.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the scene holds none.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Every feature with its id, in file order.
    pub fn iter(&self) -> impl Iterator<Item = (&EntityId, &Feature)> {
        self.entries.iter().map(|(id, feature)| (id, feature))
    }

    /// The feature with `id`.
    pub fn get(&self, id: &EntityId) -> Option<&Feature> {
        self.entries
            .iter()
            .find(|(own, _)| own == id)
            .map(|(_, feature)| feature)
    }

    /// Check what a file wrote, feature by feature, in order.
    fn from_written(written: Vec<(EntityId, FeatureInFile)>) -> Result<Self, WorldError> {
        let mut entries: Vec<(EntityId, Feature)> = Vec::with_capacity(written.len());
        for (id, fields) in written {
            if entries.iter().any(|(earlier, _)| *earlier == id) {
                return Err(WorldError::DuplicateFeature(id));
            }
            let feature = fields.checked(&id)?;
            entries.push((id, feature));
        }
        Ok(Self { entries })
    }
}

/// A feature as a scene file writes it: every key optional but the kind, and
/// which ones belong is decided by the kind when it is checked.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FeatureInFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    kind: FeatureKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    at: Option<[f32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    line: Option<Vec<[f32; 2]>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    area: Option<Vec<[f32; 2]>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    crown: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    size: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    width: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    height: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    edge: Option<Vec<Edge>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cover: Option<Cover>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    style: Option<FenceStyle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    gates: Option<Vec<f32>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    form: Option<TreeForm>,
}

impl FeatureInFile {
    /// The feature this describes, or why the file is refused, naming the
    /// feature `id` and the field.
    fn checked(self, id: &EntityId) -> Result<Feature, WorldError> {
        let kind = self.kind;
        let refuse = |field: &'static str, reason: String| WorldError::InvalidFeature {
            feature: id.clone(),
            field,
            reason,
        };

        // The shape: the key that fits the kind, and none of the others.
        let shape_key = kind.shape_key();
        let given = [
            (ShapeKey::At, self.at.is_some()),
            (ShapeKey::Line, self.line.is_some()),
            (ShapeKey::Area, self.area.is_some()),
        ];
        if let Some((wrong, _)) = given
            .iter()
            .find(|(key, present)| *present && *key != shape_key)
        {
            return Err(refuse(
                wrong.name(),
                format!(
                    "does not belong to a {kind}: it is given by `{}`",
                    shape_key.name()
                ),
            ));
        }
        let points = match (shape_key, self.at, self.line, self.area) {
            (ShapeKey::At, Some(point), _, _) => vec![point],
            (ShapeKey::Line, _, Some(points), _) => {
                if points.len() < 2 {
                    return Err(refuse(
                        "line",
                        format!("needs at least 2 points, not {}", points.len()),
                    ));
                }
                points
            }
            (ShapeKey::Area, _, _, Some(points)) => {
                if points.len() < 3 {
                    return Err(refuse(
                        "area",
                        format!("needs at least 3 points, not {}", points.len()),
                    ));
                }
                points
            }
            _ => {
                return Err(refuse(
                    shape_key.name(),
                    format!("is needed: a {kind} is given by `{}`", shape_key.name()),
                ))
            }
        };
        if points
            .iter()
            .any(|point| !point[0].is_finite() || !point[1].is_finite())
        {
            return Err(refuse(
                shape_key.name(),
                "must be numbers in metres".to_string(),
            ));
        }
        match shape_key {
            ShapeKey::At => {}
            ShapeKey::Line if line_length(&points) <= 0.01 => {
                return Err(refuse("line", "must have some length".to_string()))
            }
            ShapeKey::Area if polygon_area(&points) < 0.01 => {
                return Err(refuse("area", "must enclose some ground".to_string()))
            }
            _ => {}
        }

        // The measures: the ones the kind has, in range, and none other.
        let size_measure = kind.size_measure();
        let height_measure = kind.height_measure();
        let measured = [
            ("crown", self.crown),
            ("size", self.size),
            ("width", self.width),
            ("height", self.height),
        ];
        for (field, value) in measured {
            let belongs = [&size_measure, &height_measure]
                .into_iter()
                .flatten()
                .any(|measure| measure.field == field);
            if value.is_some() && !belongs {
                return Err(refuse(field, format!("does not belong to a {kind}")));
            }
        }
        let measure = |measure: &Option<Measure>| -> Result<f32, WorldError> {
            let Some(measure) = measure else {
                return Ok(0.0);
            };
            let value = match measure.field {
                "crown" => self.crown,
                "size" => self.size,
                "width" => self.width,
                _ => self.height,
            };
            let value = match (value, measure.default) {
                (Some(value), _) => value,
                (None, Some(default)) => default,
                (None, None) => {
                    return Err(refuse(measure.field, format!("is needed for a {kind}")))
                }
            };
            let (low, high) = measure.range;
            if !(value.is_finite() && (low..=high).contains(&value)) {
                return Err(refuse(
                    measure.field,
                    format!("must be from {low} to {high} m, not {value}"),
                ));
            }
            Ok(value)
        };
        let size = measure(&size_measure)?;
        let height = measure(&height_measure)?;
        let water = matches!(kind, FeatureKind::Pond | FeatureKind::Stream);
        let edge = match (water, self.edge) {
            (true, None) => vec![Edge::Boulders],
            (true, Some(edge)) if edge.is_empty() => {
                return Err(refuse(
                    "edge",
                    "needs at least one of boulders, grass, reeds, beach".to_string(),
                ))
            }
            (true, Some(edge)) => edge,
            (false, None) => Vec::new(),
            (false, Some(_)) => return Err(refuse("edge", format!("does not belong to a {kind}"))),
        };
        let cover = match (kind, self.cover) {
            (FeatureKind::Field, cover) => Some(cover.unwrap_or(Cover::Meadow)),
            (_, None) => None,
            (_, Some(_)) => return Err(refuse("cover", format!("does not belong to a {kind}"))),
        };
        let fence = kind == FeatureKind::Fence;
        let style = match (fence, self.style) {
            (true, style) => Some(style.unwrap_or(FenceStyle::Wire)),
            (false, None) => None,
            (false, Some(_)) => {
                return Err(refuse("style", format!("does not belong to a {kind}")))
            }
        };
        let gates = match (fence, self.gates) {
            (_, None) => Vec::new(),
            (false, Some(_)) => {
                return Err(refuse("gates", format!("does not belong to a {kind}")))
            }
            (true, Some(gates)) => {
                let length: f32 = points
                    .windows(2)
                    .map(|pair| (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]))
                    .sum();
                if let Some(outside) = gates
                    .iter()
                    .find(|gate| !(gate.is_finite() && (0.0..=length).contains(*gate)))
                {
                    return Err(refuse(
                        "gates",
                        format!("must each be from 0 to {length} m along the line, not {outside}"),
                    ));
                }
                gates
            }
        };

        let form = match (kind, self.form) {
            (FeatureKind::Tree, form) => Some(form.unwrap_or(TreeForm::Broadleaf)),
            (_, None) => None,
            (_, Some(_)) => return Err(refuse("form", format!("does not belong to a {kind}"))),
        };

        Ok(Feature {
            name: self.name,
            kind,
            points,
            size,
            height,
            edge,
            cover,
            style,
            gates,
            form,
        })
    }
}

impl From<&Feature> for FeatureInFile {
    fn from(feature: &Feature) -> Self {
        let kind = feature.kind;
        let mut written = Self {
            name: feature.name.clone(),
            kind,
            at: None,
            line: None,
            area: None,
            crown: None,
            size: None,
            width: None,
            height: None,
            // Water lined with boulders is what a file gets when it says
            // nothing, so it says nothing again.
            edge: (feature.edge.as_slice() != [Edge::Boulders] && !feature.edge.is_empty())
                .then(|| feature.edge.clone()),
            // A meadow is what a field is when its file says nothing.
            cover: feature.cover.filter(|cover| *cover != Cover::Meadow),
            // Wire is what a fence is when its file says nothing.
            style: feature.style.filter(|style| *style != FenceStyle::Wire),
            gates: (!feature.gates.is_empty()).then(|| feature.gates.clone()),
            // A broadleaf is what a tree is when its file says nothing.
            form: feature.form.filter(|form| *form != TreeForm::Broadleaf),
        };
        match kind.shape_key() {
            ShapeKey::At => written.at = Some(feature.points[0]),
            ShapeKey::Line => written.line = Some(feature.points.clone()),
            ShapeKey::Area => written.area = Some(feature.points.clone()),
        }
        if let Some(measure) = kind.size_measure() {
            // A measure that is what a file gets when it leaves it out is
            // left out again, so a scene written back stays as short.
            let value = (measure.default != Some(feature.size)).then_some(feature.size);
            match measure.field {
                "crown" => written.crown = value,
                "size" => written.size = value,
                _ => written.width = value,
            }
        }
        if kind.height_measure().is_some() {
            written.height = Some(feature.height);
        }
        written
    }
}

impl Serialize for Feature {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        FeatureInFile::from(self).serialize(serializer)
    }
}

impl Serialize for Features {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.entries.len()))?;
        for (id, feature) in &self.entries {
            map.serialize_entry(id, feature)?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for Features {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct InFileOrder;

        impl<'de> Visitor<'de> for InFileOrder {
            type Value = Features;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a mapping from feature id to feature")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut written = Vec::with_capacity(map.size_hint().unwrap_or(0));
                while let Some(entry) = map.next_entry::<EntityId, FeatureInFile>()? {
                    written.push(entry);
                }
                Features::from_written(written).map_err(serde::de::Error::custom)
            }
        }

        deserializer.deserialize_map(InFileOrder)
    }
}

/// The length of a line through `points` (m).
pub(crate) fn line_length(points: &[[f32; 2]]) -> f32 {
    points
        .windows(2)
        .map(|pair| (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]))
        .sum()
}

/// The ground an outline encloses (m²), by the shoelace formula.
pub(crate) fn polygon_area(points: &[[f32; 2]]) -> f32 {
    let doubled: f32 = points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .map(|(from, to)| from[0] * to[1] - to[0] * from[1])
        .sum();
    doubled.abs() / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;

    const MEADOW: &str = "\
oak:
  name: Oak
  kind: tree
  at: [9.0, 11.0]
  crown: 5.0
  height: 12.0
shrub:
  kind: bush
  at: [-3.0, 5.0]
  crown: 1.2
  height: 1.6
boulder:
  kind: rock
  at: [4.0, 2.0]
  size: 0.9
  height: 0.7
west-hedge:
  kind: hedge
  line: [[-14.0, -4.0], [-11.0, 4.0], [-7.0, 9.0]]
  width: 1.5
  height: 2.5
rails:
  kind: fence
  line: [[-20.0, -15.0], [20.0, -15.0]]
  height: 1.2
brook:
  kind: stream
  line: [[0.0, -20.0], [4.0, -14.0], [3.0, -10.0]]
  width: 2.0
pond:
  kind: pond
  area: [[3.0, -12.0], [8.0, -12.0], [8.0, -8.0], [3.0, -9.0]]
rushes:
  kind: reeds
  area: [[2.0, -10.0], [4.0, -10.0], [4.0, -8.0], [2.0, -8.0]]
  height: 1.8
meadow:
  kind: field
  area: [[-8.0, 12.0], [8.0, 12.0], [8.0, 20.0], [-8.0, 20.0]]
copse:
  kind: wood
  area: [[20.0, 20.0], [32.0, 20.0], [32.0, 34.0], [20.0, 34.0]]
  height: 18.0
";

    fn read(yaml: &str) -> Result<Features, String> {
        serde_yaml::from_str(yaml).map_err(|error| error.to_string())
    }

    fn id(text: &str) -> EntityId {
        EntityId::new(text).expect("usable")
    }

    #[test]
    fn every_kind_reads_in_file_order_with_its_measures() {
        let features = read(MEADOW).expect("the meadow reads");
        let ids: Vec<&str> = features.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "oak",
                "shrub",
                "boulder",
                "west-hedge",
                "rails",
                "brook",
                "pond",
                "rushes",
                "meadow",
                "copse"
            ]
        );
        let oak = features.get(&id("oak")).expect("oak");
        assert_eq!(oak.name(), Some("Oak"));
        assert_eq!(oak.kind(), FeatureKind::Tree);
        assert_eq!(oak.points(), &[[9.0, 11.0]]);
        assert_eq!((oak.size(), oak.height()), (5.0, 12.0));

        let boulder = features.get(&id("boulder")).expect("boulder");
        assert_eq!(
            (boulder.size(), boulder.height()),
            (0.9, 0.7),
            "size is its radius"
        );
        let hedge = features.get(&id("west-hedge")).expect("hedge");
        assert_eq!(hedge.points().len(), 3);
        assert_eq!((hedge.size(), hedge.height()), (1.5, 2.5));
        let rails = features.get(&id("rails")).expect("rails");
        assert_eq!(
            rails.size(),
            FeatureKind::FENCE_WIDTH,
            "a fence is thin unless said"
        );
        let brook = features.get(&id("brook")).expect("brook");
        assert_eq!(
            (brook.size(), brook.height()),
            (2.0, 0.0),
            "water has no top"
        );
        let pond = features.get(&id("pond")).expect("pond");
        assert_eq!(
            (pond.points().len(), pond.size(), pond.height()),
            (4, 0.0, 0.0)
        );
        let copse = features.get(&id("copse")).expect("copse");
        assert_eq!(copse.height(), 18.0, "the canopy top");
    }

    /// What is written is what was read: the same ids in the same order,
    /// nothing added, and a fence's default width not written out.
    #[test]
    fn writing_gives_back_what_was_read() {
        let features = read(MEADOW).expect("the meadow reads");
        let written = serde_yaml::to_string(&features).expect("the meadow writes");
        assert_eq!(read(&written).expect("it reads again"), features);
        assert!(
            !written.contains("width: 0.1\n"),
            "a default stays unwritten:\n{written}"
        );
        assert!(!written.contains('!'), "no YAML tags:\n{written}");
        assert!(
            written.find("oak:") < written.find("copse:"),
            "file order is kept:\n{written}"
        );
    }

    /// A path is a line a metre or so wide when it says nothing, has no top,
    /// and gives a bird nowhere to sit.
    #[test]
    fn a_path_is_a_line_of_trodden_ground() {
        let features = read("track:\n  kind: path\n  line: [[0.0, -20.0], [5.0, 20.0]]\n")
            .expect("a path reads");
        let path = features.get(&id("track")).expect("track");
        assert_eq!(path.kind(), FeatureKind::Path);
        assert_eq!(path.size(), FeatureKind::PATH_WIDTH);
        assert_eq!(path.height(), 0.0);
        assert!(!path.kind().offers_perches());
        let tall =
            read("track:\n  kind: path\n  line: [[0.0, -20.0], [5.0, 20.0]]\n  height: 1.0\n")
                .expect_err("a path with a height is refused");
        assert!(
            tall.contains("height") && tall.contains("does not belong to a path"),
            "{tall}"
        );
    }

    /// A tree grows in a form, broadleaf when its file says nothing and
    /// written back only when it says something else; only a tree has one.
    #[test]
    fn a_tree_has_a_form() {
        let oak = read("oak:\n  kind: tree\n  at: [0.0, 0.0]\n  crown: 3.0\n  height: 9.0\n")
            .expect("a tree reads");
        assert_eq!(
            oak.get(&id("oak")).expect("oak").form(),
            Some(TreeForm::Broadleaf)
        );
        let pine = read(
            "pine:\n  kind: tree\n  at: [0.0, 0.0]\n  crown: 3.0\n  height: 12.0\n  form: pine\n",
        )
        .expect("a pine reads");
        assert_eq!(
            pine.get(&id("pine")).expect("pine").form(),
            Some(TreeForm::Pine)
        );
        assert!(
            serde_yaml::to_string(&pine)
                .expect("it writes")
                .contains("form: pine"),
            "a pine is written back"
        );
        assert!(
            !serde_yaml::to_string(&oak)
                .expect("it writes")
                .contains("form:"),
            "a broadleaf, the default, is not written back"
        );
        let refused = read(
            "gorse:\n  kind: bush\n  at: [0.0, 0.0]\n  crown: 1.0\n  height: 1.5\n  form: birch\n",
        )
        .expect_err("a bush with a form is refused");
        assert!(
            refused.contains("form") && refused.contains("does not belong to a bush"),
            "{refused}"
        );
    }

    /// A fence says how it is built, wire when it says nothing, and where
    /// its gates stand, each inside its line; only a fence has either.
    #[test]
    fn a_fence_has_a_style_and_gates() {
        let read_one = |text: &str| {
            read(text).map(|features| features.get(&id("fence")).expect("fence").clone())
        };
        let plain =
            read_one("fence:\n  kind: fence\n  line: [[0.0, 0.0], [20.0, 0.0]]\n  height: 1.2\n")
                .expect("a plain fence reads");
        assert_eq!(plain.style(), Some(FenceStyle::Wire));
        assert!(plain.gates().is_empty());
        let wall = read_one("fence:\n  kind: fence\n  line: [[0.0, 0.0], [20.0, 0.0]]\n  height: 1.2\n  style: wall\n  gates: [12.0]\n")
            .expect("a wall with a gate reads");
        assert_eq!(wall.style(), Some(FenceStyle::Wall));
        assert_eq!(wall.gates(), [12.0]);
        let outside =
            read_one("fence:\n  kind: fence\n  line: [[0.0, 0.0], [20.0, 0.0]]\n  height: 1.2\n  gates: [25.0]\n")
                .expect_err("a gate past the end is refused")
                .to_string();
        assert!(
            outside.contains("gates") && outside.contains("from 0 to 20"),
            "{outside}"
        );
        let tree = read(
            "oak:\n  kind: tree\n  at: [0.0, 0.0]\n  crown: 3.0\n  height: 9.0\n  style: wall\n",
        )
        .expect_err("a tree with a style is refused")
        .to_string();
        assert!(
            tree.contains("style") && tree.contains("does not belong to a tree"),
            "{tree}"
        );
    }

    /// A field says what grows on it, a meadow when it says nothing; the
    /// choice is written back, the default is not, and only a field has one.
    #[test]
    fn a_field_has_a_cover() {
        let features = read(MEADOW).expect("the meadow reads");
        assert_eq!(
            features.get(&id("meadow")).expect("meadow").cover(),
            Some(Cover::Meadow)
        );
        assert_eq!(features.get(&id("oak")).expect("oak").cover(), None);
        let crop = read(
            "barley:\n  kind: field\n  area: [[0.0, 0.0], [40.0, 0.0], [40.0, 30.0]]\n  cover: crop\n",
        )
        .expect("a field with a cover reads");
        assert_eq!(
            crop.get(&id("barley")).expect("barley").cover(),
            Some(Cover::Crop)
        );
        assert!(
            serde_yaml::to_string(&crop)
                .expect("it writes")
                .contains("cover: crop"),
            "a crop is written back"
        );
        assert!(
            !serde_yaml::to_string(&features)
                .expect("it writes")
                .contains("cover:"),
            "a meadow, the default, is not written back"
        );
        let refused = read(
            "oak:\n  kind: tree\n  at: [0.0, 0.0]\n  crown: 3.0\n  height: 9.0\n  cover: hay\n",
        )
        .expect_err("a tree with a cover is refused");
        assert!(
            refused.contains("cover") && refused.contains("does not belong to a tree"),
            "{refused}"
        );
    }

    /// A pond or a stream says what its banks are made of, boulders when it
    /// says nothing; the choice is written back, the default is not, and only
    /// water has one.
    #[test]
    fn a_pond_has_an_edge() {
        let features = read(MEADOW).expect("the meadow reads");
        assert_eq!(
            features.get(&id("pond")).expect("pond").edge(),
            &[Edge::Boulders]
        );
        assert_eq!(
            features.get(&id("brook")).expect("brook").edge(),
            &[Edge::Boulders]
        );
        assert!(features.get(&id("oak")).expect("oak").edge().is_empty());
        let mixed = read(
            "pool:\n  kind: pond\n  area: [[0.0, 0.0], [4.0, 0.0], [2.0, 3.0]]\n  edge: [reeds, beach]\n",
        )
        .expect("a pond with an edge reads");
        assert_eq!(
            mixed.get(&id("pool")).expect("pool").edge(),
            &[Edge::Reeds, Edge::Beach]
        );
        let written = serde_yaml::to_string(&mixed).expect("it writes");
        assert!(
            written.contains("edge:"),
            "the choice is written:\n{written}"
        );
        assert_eq!(read(&written).expect("it reads again"), mixed);
        let plain = serde_yaml::to_string(&features).expect("the meadow writes");
        assert!(
            !plain.contains("\n  edge:"),
            "the default stays unwritten:\n{plain}"
        );
        let empty = refused(
            "pool:\n  kind: pond\n  area: [[0.0, 0.0], [4.0, 0.0], [2.0, 3.0]]\n  edge: []\n",
        );
        assert!(
            empty.contains("`pool`") && empty.contains("edge"),
            "{empty}"
        );
        let tree = refused(
            "oak:\n  kind: tree\n  at: [0.0, 0.0]\n  crown: 3.0\n  height: 9.0\n  edge: [grass]\n",
        );
        assert!(
            tree.contains("edge") && tree.contains("does not belong to a tree"),
            "{tree}"
        );
    }

    /// Every refusal names the feature and the field it is about.
    fn refused(yaml: &str) -> String {
        read(yaml).expect_err("this must be refused")
    }

    #[test]
    fn a_refusal_names_the_feature_and_the_field() {
        for (yaml, feature, field) in [
            ("oak: { kind: tree, crown: 5, height: 12 }", "oak", "at"),
            (
                "oak: { kind: tree, at: [0, 0], height: 12 }",
                "oak",
                "crown",
            ),
            ("oak: { kind: tree, at: [0, 0], crown: 5 }", "oak", "height"),
            (
                "oak: { kind: tree, at: [0, 0], crown: 25, height: 12 }",
                "oak",
                "crown",
            ),
            (
                "oak: { kind: tree, at: [0, 0], crown: 0.4, height: 12 }",
                "oak",
                "crown",
            ),
            (
                "oak: { kind: tree, at: [0, 0], crown: 5, height: 41 }",
                "oak",
                "height",
            ),
            (
                "oak: { kind: tree, at: [0, 0], crown: 5, height: 0.2 }",
                "oak",
                "height",
            ),
            (
                "oak: { kind: tree, at: [0, 0], crown: 5, height: 12, width: 2 }",
                "oak",
                "width",
            ),
            (
                "oak: { kind: tree, line: [[0, 0], [1, 1]], crown: 5, height: 12 }",
                "oak",
                "line",
            ),
            (
                "oak: { kind: tree, at: [0, .nan], crown: 5, height: 12 }",
                "oak",
                "at",
            ),
            (
                "bush: { kind: bush, at: [0, 0], crown: 5, height: 1 }",
                "bush",
                "crown",
            ),
            (
                "bush: { kind: bush, at: [0, 0], crown: 1, height: 6 }",
                "bush",
                "height",
            ),
            (
                "stone: { kind: rock, at: [0, 0], size: 6, height: 1 }",
                "stone",
                "size",
            ),
            (
                "stone: { kind: rock, at: [0, 0], crown: 1, height: 1 }",
                "stone",
                "crown",
            ),
            (
                "stone: { kind: rock, at: [0, 0], size: 1, height: 0.05 }",
                "stone",
                "height",
            ),
            (
                "hedge: { kind: hedge, line: [[0, 0]], width: 1, height: 2 }",
                "hedge",
                "line",
            ),
            (
                "hedge: { kind: hedge, line: [[0, 0], [0, 0]], width: 1, height: 2 }",
                "hedge",
                "line",
            ),
            (
                "hedge: { kind: hedge, line: [[0, 0], [5, 0]], width: 0.2, height: 2 }",
                "hedge",
                "width",
            ),
            (
                "hedge: { kind: hedge, line: [[0, 0], [5, 0]], width: 11, height: 2 }",
                "hedge",
                "width",
            ),
            (
                "hedge: { kind: hedge, line: [[0, 0], [5, 0]], height: 2 }",
                "hedge",
                "width",
            ),
            (
                "hedge: { kind: hedge, area: [[0, 0], [5, 0], [5, 5]], width: 1, height: 2 }",
                "hedge",
                "area",
            ),
            (
                "rails: { kind: fence, line: [[0, 0], [5, 0]], height: 4 }",
                "rails",
                "height",
            ),
            (
                "rails: { kind: fence, line: [[0, 0], [5, 0]], height: 1, width: 2 }",
                "rails",
                "width",
            ),
            (
                "brook: { kind: stream, line: [[0, 0], [5, 0]], width: 21 }",
                "brook",
                "width",
            ),
            (
                "brook: { kind: stream, line: [[0, 0], [5, 0]], width: 2, height: 1 }",
                "brook",
                "height",
            ),
            (
                "pond: { kind: pond, area: [[0, 0], [5, 0]] }",
                "pond",
                "area",
            ),
            (
                "pond: { kind: pond, area: [[0, 0], [5, 0], [10, 0]] }",
                "pond",
                "area",
            ),
            ("pond: { kind: pond, at: [0, 0] }", "pond", "at"),
            ("pond: { kind: pond }", "pond", "area"),
            (
                "pond: { kind: pond, area: [[0, 0], [5, 0], [5, 5]], height: 1 }",
                "pond",
                "height",
            ),
            (
                "rushes: { kind: reeds, area: [[0, 0], [5, 0], [5, 5]], height: 3.5 }",
                "rushes",
                "height",
            ),
            (
                "rushes: { kind: reeds, area: [[0, 0], [5, 0], [5, 5]] }",
                "rushes",
                "height",
            ),
            (
                "grass: { kind: field, area: [[0, 0], [5, 0], [5, 5]], height: 1 }",
                "grass",
                "height",
            ),
            (
                "copse: { kind: wood, area: [[0, 0], [5, 0], [5, 5]], height: 4 }",
                "copse",
                "height",
            ),
            (
                "copse: { kind: wood, area: [[0, 0], [5, 0], [5, 5]], height: 41 }",
                "copse",
                "height",
            ),
        ] {
            let message = refused(yaml);
            assert!(
                message.contains(&format!("feature `{feature}`"))
                    && message.contains(&format!("`{field}`")),
                "`{yaml}` was refused as `{message}`; it should name feature `{feature}` and field `{field}`"
            );
        }
    }

    #[test]
    fn an_unknown_kind_or_key_is_refused() {
        assert!(refused("oak: { kind: cathedral, at: [0, 0] }").contains("kind"));
        assert!(
            refused("oak: { kind: tree, at: [0, 0], crown: 5, height: 12, leaves: 9 }")
                .contains("leaves")
        );
        assert!(refused("oak: { at: [0, 0], crown: 5, height: 12 }").contains("kind"));
    }

    /// Ids are the same words a sound's id is, and unique.
    #[test]
    fn ids_must_be_usable_and_unique() {
        let tree = "kind: tree, at: [0, 0], crown: 5, height: 12";
        assert!(refused(&format!("Oak: {{ {tree} }}")).contains("not a usable id"));
        assert!(refused(&format!("oak_tree: {{ {tree} }}")).contains("not a usable id"));
        assert!(refused(&format!(
            "oak: {{ {tree} }}\nash: {{ {tree} }}\noak: {{ {tree} }}"
        ))
        .to_lowercase()
        .contains("oak"));
        // The scene file mapping itself refuses a repeated key too; the same
        // check holds when the entries reach `Features` by another way.
        let written = vec![
            (
                id("oak"),
                serde_yaml::from_str::<FeatureInFile>(&format!("{{ {tree} }}")).expect("a tree"),
            ),
            (
                id("oak"),
                serde_yaml::from_str::<FeatureInFile>(&format!("{{ {tree} }}")).expect("a tree"),
            ),
        ];
        assert_eq!(
            Features::from_written(written),
            Err(WorldError::DuplicateFeature(id("oak")))
        );
    }

    #[test]
    fn an_area_has_a_size_in_square_metres() {
        let square = [[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]];
        assert!((polygon_area(&square) - 12.0).abs() < 1e-5);
        assert!((line_length(&[[0.0, 0.0], [3.0, 4.0], [3.0, 10.0]]) - 11.0).abs() < 1e-5);
    }
}
