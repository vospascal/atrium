//! A file's parts compared part by part: the tones against the tones, the
//! transients against the transients, the noise against the noise (`split`),
//! each analysed as a file of its own at the file's calibration. Where the
//! whole files' colour and loudness look alike and they are heard apart,
//! this says in which part and which band.
//!
//! Then how much of each critical band is tone: the tones' specific loudness
//! over the three parts' together. Loudness does not add (a part masked by
//! another is heard less than its own loudness says), so this is a rough
//! proxy for whether the tones stand out of the noise in that band or are
//! covered by it, an indication only.

use std::fmt::Write;

use super::comparison::{Comparison, Difference, Differences, HeardBand};
use super::summary::{header, heard_bands, row, write_heard, HEARD_SONE_PER_BARK};
use crate::parts::PartName;
use crate::summary::frequency_label;

/// The name in front of a summary group: as wide as the comparison's.
const GROUP: usize = 12;
/// The heard differences listed over the whole and every part, per file.
const SHOWN_ACROSS_PARTS: usize = 12;
/// The tone share's cells (characters).
const SHARE: usize = 6;

/// The parts' comparisons as one screen of text: per part its heard
/// differences and its colour centroid, then for each file the largest
/// heard band differences over the whole and the parts, then the tone share
/// per critical band. `whole` is the files' own comparison; each of `parts`
/// compares the same files' part.
pub fn parts_summary(whole: &Comparison, parts: &[(PartName, Comparison)]) -> String {
    let mut text = String::new();
    let others = &whole.others;
    let _ = writeln!(
        text,
        "== Parts: {} (the reference) against {}, part by part ==",
        whole.reference.name,
        others
            .iter()
            .map(|other| other.file.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    );
    let _ = writeln!(
        text,
        "{:<GROUP$}tones, transients and noise (Driedger, Mueller & Disch 2014), each analysed as a file",
        ""
    );
    let _ = writeln!(
        text,
        "{:<GROUP$}at the file's calibration; a difference is the file's part minus the reference's",
        ""
    );
    let _ = writeln!(text, "{}", header(others.len()));
    for (name, comparison) in parts {
        let _ = writeln!(text, "-- {} --", name.file_stem());
        write_heard(&mut text, &comparison.others);
        row(
            &mut text,
            "colour",
            "centroid (Hz)",
            &comparison.others,
            &|other: &Differences| {
                let centroid = other.colour.centroid_hertz;
                Some((Difference::of(centroid.reference, centroid.other), false))
            },
            0,
        );
    }

    for index in 0..others.len() {
        let largest = largest_across_parts(whole, parts, index);
        if largest.is_empty() {
            continue;
        }
        let _ = writeln!(
            text,
            "-- largest heard differences over the whole and its parts, {} --",
            index + 1
        );
        let rows: Vec<(&str, &HeardBand)> =
            largest.iter().map(|(part, band)| (*part, band)).collect();
        heard_bands(&mut text, &rows);
    }

    write_tone_shares(&mut text, parts, others.len());
    text
}

/// The `SHOWN_ACROSS_PARTS` critical bands whose specific loudness differs
/// most, over the whole file and each part, for the other file at
/// `other_index`, each with the part's name ("whole", "tones", …). Empty
/// when nothing has what is heard.
pub(super) fn largest_across_parts(
    whole: &Comparison,
    parts: &[(PartName, Comparison)],
    other_index: usize,
) -> Vec<(&'static str, HeardBand)> {
    let named = std::iter::once(("whole", whole))
        .chain(parts.iter().map(|(name, part)| (name.file_stem(), part)));
    let mut bands: Vec<(&'static str, HeardBand)> = named
        .filter_map(|(name, comparison)| {
            let heard = comparison.others.get(other_index)?.heard.as_ref()?;
            Some(heard.bands.iter().map(move |band| (name, *band)))
        })
        .flatten()
        .collect();
    bands.sort_by(|(_, one), (_, two)| {
        two.specific_loudness
            .difference
            .abs()
            .total_cmp(&one.specific_loudness.difference.abs())
    });
    bands.truncate(SHOWN_ACROSS_PARTS);
    bands
}

/// Whose values a tone share is taken of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Side {
    Reference,
    Other(usize),
}

/// Per critical band, the tones' specific loudness over the sum of the
/// tones', the transients' and the noise's (0 to 1); None in a band where
/// the three together are not heard. None as a whole unless all three parts
/// were compared with what is heard.
pub(super) fn tone_shares(
    parts: &[(PartName, Comparison)],
    side: Side,
) -> Option<Vec<Option<f64>>> {
    let bands = |wanted: PartName| -> Option<Vec<f64>> {
        let (_, comparison) = parts.iter().find(|(name, _)| *name == wanted)?;
        let (index, pick): (usize, fn(&Difference) -> f64) = match side {
            Side::Reference => (0, |difference| difference.reference),
            Side::Other(index) => (index, |difference| difference.other),
        };
        let heard = comparison.others.get(index)?.heard.as_ref()?;
        Some(
            heard
                .bands
                .iter()
                .map(|band| pick(&band.specific_loudness))
                .collect(),
        )
    };
    let tones = bands(PartName::Tones)?;
    let transients = bands(PartName::Transients)?;
    let noise = bands(PartName::Noise)?;
    Some(
        tones
            .iter()
            .zip(&transients)
            .zip(&noise)
            .map(|((tone, transient), noise)| {
                let sum = tone + transient + noise;
                (sum >= HEARD_SONE_PER_BARK).then(|| tone / sum)
            })
            .collect(),
    )
}

/// The tone share per critical band, the reference's and each file's.
fn write_tone_shares(text: &mut String, parts: &[(PartName, Comparison)], others: usize) {
    let Some(reference) = tone_shares(parts, Side::Reference) else {
        return;
    };
    // The band edges, from any comparison that has them.
    let Some(bands) = parts.iter().find_map(|(_, comparison)| {
        comparison
            .others
            .iter()
            .find_map(|other| other.heard.as_ref())
            .map(|heard| heard.bands.clone())
    }) else {
        return;
    };
    let _ = writeln!(
        text,
        "-- tone share: tones' specific loudness / (tones + transients + noise), per critical band (%) --"
    );
    let _ = writeln!(
        text,
        "{:<GROUP$}loudness does not add (a part masked by another is heard less than its own loudness),",
        ""
    );
    let _ = writeln!(
        text,
        "{:<GROUP$}so this is an indication only of how much of a band is tone; - = not heard",
        ""
    );
    let rows: Vec<(String, Vec<Option<f64>>)> = std::iter::once(("ref".to_owned(), reference))
        .chain((0..others).filter_map(|index| {
            tone_shares(parts, Side::Other(index)).map(|shares| ((index + 1).to_string(), shares))
        }))
        .collect();
    for (chunk_index, chunk) in bands.chunks(12).enumerate() {
        let mut line = format!("{:>GROUP$}", "band from Hz");
        for band in chunk {
            let _ = write!(line, "{:>SHARE$}", frequency_label(band.low_hertz));
        }
        let _ = writeln!(text, "{line}");
        for (name, shares) in &rows {
            let mut line = format!("{name:>GROUP$}");
            for share in shares.iter().skip(chunk_index * 12).take(chunk.len()) {
                match share {
                    Some(share) => {
                        let _ = write!(line, "{:>SHARE$.0}", 100.0 * share);
                    }
                    None => {
                        let _ = write!(line, "{:>SHARE$}", "-");
                    }
                }
            }
            let _ = writeln!(text, "{line}");
        }
    }
}
