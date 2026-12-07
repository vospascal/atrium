//! The sounds of a scene as entities.
//!
//! An [`Entity`] is one sound: an identity and the parts that describe it
//! ([`Sound`] and its [`Layer`]s, [`Shape`], [`Place`], [`Moves`]). [`Entities`] is the set a
//! scene holds, keyed by [`EntityId`], and is what a scene file's `sounds:`
//! section reads into and writes from. A scene's [`Features`] (trees, hedges,
//! ponds, fields) are the places those sounds can find; a [`Feature`] offers
//! perches ([`Feature::perches`]) that a sound with [`Moves::Perches`] hops
//! between.
//!
//! This crate describes; it does not play. It opens no file, decodes no audio
//! and knows nothing about voices or speakers. The engine turns each entity
//! into a playing sound.

mod api;
mod changes;
mod entities;
mod features;
mod id;
mod perches;

pub use api::{Entity, Follow, Layer, Moves, Place, Shape, Sound, When};
pub use changes::{changes, Change};
pub use entities::Entities;
pub use features::{Cover, Edge, Feature, FeatureKind, Features, FenceStyle, TreeForm};
pub use id::EntityId;

/// Why a set of entities was refused.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum WorldError {
    /// The id is empty, too long, or has a character other than `a-z`, `0-9`
    /// and `-`.
    InvalidId(String),
    /// Two entities share this id.
    DuplicateId(EntityId),
    /// The entity names neither a preset nor a recording, so nothing says
    /// what it sounds like.
    NothingToPlay(EntityId),
    /// Two features share this id.
    DuplicateFeature(EntityId),
    /// A feature breaks a rule of its kind: a key that does not fit it, a
    /// measure out of range, a shape with too few points.
    InvalidFeature {
        feature: EntityId,
        /// The key of the scene file it is about.
        field: &'static str,
        reason: String,
    },
}

impl std::fmt::Display for WorldError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidId(id) => write!(
                formatter,
                "`{id}` is not a usable id: use 1 to {} of a-z, 0-9 and -",
                EntityId::MAX_LENGTH
            ),
            Self::DuplicateId(id) => write!(formatter, "two sounds are called `{id}`"),
            Self::DuplicateFeature(id) => write!(formatter, "two features are called `{id}`"),
            Self::InvalidFeature {
                feature,
                field,
                reason,
            } => write!(formatter, "feature `{feature}`: `{field}` {reason}"),
            Self::NothingToPlay(id) => write!(
                formatter,
                "sound `{id}` needs a `preset` or an `audio` file under `sound`"
            ),
        }
    }
}

impl std::error::Error for WorldError {}
