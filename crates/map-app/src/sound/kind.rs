//! The kinds of sound there are on the map, by the names the tools call them.

use atrium_earshot::{BedKind, VoiceKind};

/// A bed or a voice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Bed(BedKind),
    Voice(VoiceKind),
}

const NAMED: [(&str, Kind); 13] = [
    ("surf", Kind::Bed(BedKind::Surf)),
    ("wind", Kind::Bed(BedKind::Wind)),
    ("rain", Kind::Bed(BedKind::Rain)),
    ("wood", Kind::Bed(BedKind::Wood)),
    ("reeds", Kind::Bed(BedKind::Reeds)),
    ("stream", Kind::Bed(BedKind::Stream)),
    ("gull", Kind::Voice(VoiceKind::Gull)),
    ("blackbird", Kind::Voice(VoiceKind::Blackbird)),
    ("robin", Kind::Voice(VoiceKind::Robin)),
    ("blue-tit", Kind::Voice(VoiceKind::BlueTit)),
    ("dunnock", Kind::Voice(VoiceKind::Dunnock)),
    ("frog", Kind::Voice(VoiceKind::Frog)),
    ("crickets", Kind::Voice(VoiceKind::Cricket)),
];

impl Kind {
    pub(crate) fn names() -> [&'static str; NAMED.len()] {
        NAMED.map(|(name, _)| name)
    }

    pub(crate) fn named(name: &str) -> Option<Kind> {
        NAMED
            .into_iter()
            .find(|(own, _)| *own == name)
            .map(|(_, kind)| kind)
    }

    pub(crate) fn name(self) -> &'static str {
        NAMED
            .into_iter()
            .find(|(_, kind)| *kind == self)
            .map_or("", |(name, _)| name)
    }
}
