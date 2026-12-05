//! Steady noises under the piece: each a band of noise of one colour at one
//! level, sounding from the first sample to the end, a layer of its own.
//! After the hum of "it wasn't always empty" (crates/recipe/README.md, round
//! 3): a hump of noise near 190 Hz, steady (its level per 2 s varies as
//! stationary noise's does), not following the pad; and its air, flat in
//! third octaves from 1.5 to 8 kHz and falling away above 9 kHz.
//!
//! ```yaml
//! noise:
//!   - { name: hum, band: 150..260 Hz, colour: white, level: -30 }
//!   - { name: air, band: 1500..9000 Hz, colour: pink, level: -40 }
//! ```
//!
//! No events and no wander: the measured hum is stationary. The colour type
//! is shared with the swoosh's.

use serde::Deserialize;

use crate::api::{refuse_unknown, Unknown};
use crate::events::level;
use crate::span::SpanDef;
use crate::RecipeError;

/// The keys of the layers every recipe may have, in their order: a noise
/// may not take one as its name.
pub(crate) const BUILT_IN_LAYERS: [&str; 5] = ["chords", "colour", "pedal", "pings", "swoosh"];

/// The narrowest band a noise may have, as its high edge over its low:
/// half an octave. Narrower, the two skirts overlap: at a third of an octave
/// the noise's RMS is 0.9 dB over its `level`, at a tenth of one 2.8 dB.
const NARROWEST_BAND: f64 = std::f64::consts::SQRT_2;

/// A noise's level when it does not say one: as loud as one chord note at
/// full, as a pedal's is.
const DEFAULT_NOISE_LEVEL_DB: f64 = 0.0;

/// The colour of a noise within its band: a swoosh's or a noise layer's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NoiseColour {
    /// Flat: as much power in every hertz of the band.
    #[default]
    White,
    /// Falling 3 dB an octave (power per hertz as 1/f): as much power in
    /// every third octave of the band.
    Pink,
    /// Falling 6 dB an octave (power per hertz as 1/f²) across the band.
    Brown,
}

impl NoiseColour {
    /// The colour as written at `field`: `white`, `pink` or `brown`; white
    /// when left out.
    pub(crate) fn read(written: Option<&str>, field: &str) -> Result<Self, RecipeError> {
        match written.map(str::trim) {
            None | Some("white") => Ok(NoiseColour::White),
            Some("pink") => Ok(NoiseColour::Pink),
            Some("brown") => Ok(NoiseColour::Brown),
            Some(other) => Err(RecipeError::new(
                field,
                format!("`{other}` is not `white`, `pink` or `brown`"),
            )),
        }
    }
}

/// `{ name: hum, band: 150..260 Hz, colour: white, level: -30 }`.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub(crate) struct NoiseDef {
    /// Its layer's key, as a scene names it (`sound.layers.hum`).
    #[serde(default)]
    name: Option<String>,
    /// From a high-pass at its low edge to a low-pass at its high edge.
    #[serde(default)]
    band: Option<SpanDef>,
    #[serde(default)]
    colour: Option<String>,
    /// Its RMS against one chord note at full (dB); see [`Noise::level_db`].
    #[serde(default)]
    level: Option<f64>,
    #[serde(flatten)]
    unknown: Unknown,
}

/// A steady noise in a band, ready to play.
#[derive(Clone, Debug, PartialEq)]
pub struct Noise {
    name: String,
    low_hertz: f64,
    high_hertz: f64,
    colour: NoiseColour,
    level_db: f64,
}

impl Noise {
    /// Its layer's key: lowercase letters, digits and hyphens, unique in the
    /// recipe and none of the built-in layers' keys.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The band's low edge (Hz): the corner of a fourth-order Butterworth
    /// high-pass, 3 dB down there and 24 dB an octave below.
    pub fn low_hertz(&self) -> f64 {
        self.low_hertz
    }

    /// The band's high edge (Hz): the corner of a fourth-order Butterworth
    /// low-pass, 3 dB down there and 24 dB an octave above. At least half an
    /// octave over the low edge.
    pub fn high_hertz(&self) -> f64 {
        self.high_hertz
    }

    pub fn colour(&self) -> NoiseColour {
        self.colour
    }

    /// Its RMS against one chord note at full (dB), as a swoosh's at its
    /// peak: the colour's RMS between the band's edges is a chord note's
    /// peak amplitude at full times 10^(level/20), whatever the band and the
    /// colour. A chord note at full is one at the top of its swell, its
    /// level wander at its middle, its voices sharing that amplitude evenly,
    /// before the chords' cutoff and its colour level. The skirts take some
    /// power from inside the edges (0.4 to 1.6 dB, the most for the
    /// narrowest band) and give about as much back outside them, so the
    /// layer's own RMS is the level within −0.1 to +0.3 dB (white over two
    /// octaves +0.11 dB, pink −0.02).
    pub fn level_db(&self) -> f64 {
        self.level_db
    }
}

/// Whether `name` is a plain key: lowercase letters, digits and hyphens.
pub(crate) fn is_plain_key(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '-')
}

impl NoiseDef {
    /// The `index`th of the recipe's noises; `earlier` the ones before it,
    /// whose names it may not take.
    pub(crate) fn resolve(&self, index: usize, earlier: &[Noise]) -> Result<Noise, RecipeError> {
        let place = format!("noise[{index}]");
        let field = |name: &str| format!("{place}.{name}");
        refuse_unknown(&self.unknown, &place)?;
        let name = self
            .name
            .as_deref()
            .ok_or_else(|| RecipeError::new(field("name"), "is needed: the layer's key"))?;
        if !is_plain_key(name) {
            return Err(RecipeError::new(
                field("name"),
                format!("`{name}` is not a plain key: lowercase letters, digits and hyphens"),
            ));
        }
        if BUILT_IN_LAYERS.contains(&name) {
            return Err(RecipeError::new(
                field("name"),
                format!("`{name}` is a built-in layer's key"),
            ));
        }
        if earlier.iter().any(|noise| noise.name == name) {
            return Err(RecipeError::new(
                field("name"),
                format!("`{name}` is named twice"),
            ));
        }
        let band = self
            .band
            .as_ref()
            .ok_or_else(|| RecipeError::new(field("band"), "is needed, such as `150..260 Hz`"))?
            .resolve(&field("band"), "Hz", 0.0)?;
        if band.low < 20.0 || band.high < NARROWEST_BAND * band.low {
            return Err(RecipeError::new(
                field("band"),
                "runs from at least 20 Hz to at least half an octave higher, such as `150..260 Hz`",
            ));
        }
        Ok(Noise {
            name: name.to_owned(),
            low_hertz: band.low,
            high_hertz: band.high,
            colour: NoiseColour::read(self.colour.as_deref(), &field("colour"))?,
            level_db: level(self.level, &field("level"), DEFAULT_NOISE_LEVEL_DB)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noise(yaml: &str) -> Result<Noise, RecipeError> {
        serde_yaml::from_str::<NoiseDef>(yaml)
            .expect("parses")
            .resolve(0, &[])
    }

    /// `{ name: hum, band: 150..260 Hz, colour: white, level: -30 }` read as
    /// written; the colour white and the level 0 dB when left out.
    #[test]
    fn a_noise_is_read_as_written_and_defaults_fill_the_rest() {
        let hum = noise("{ name: hum, band: 150..260 Hz, colour: white, level: -30 }").unwrap();
        assert_eq!(hum.name(), "hum");
        assert_eq!((hum.low_hertz(), hum.high_hertz()), (150.0, 260.0));
        assert_eq!((hum.colour(), hum.level_db()), (NoiseColour::White, -30.0));
        let air = noise("{ name: air-2, band: 1500..9000 Hz, colour: pink }").unwrap();
        assert_eq!((air.colour(), air.level_db()), (NoiseColour::Pink, 0.0));
        let plain = noise("{ name: low, band: 40..80 }").unwrap();
        assert_eq!(plain.colour(), NoiseColour::White);
        assert_eq!(
            noise("{ name: deep, band: 30..120 Hz, colour: brown }")
                .unwrap()
                .colour(),
            NoiseColour::Brown
        );
    }

    #[test]
    fn a_malformed_noise_is_refused_by_field() {
        let field = |yaml: &str| noise(yaml).unwrap_err().field;
        assert_eq!(field("{ band: 150..260 Hz }"), "noise[0].name");
        assert_eq!(field("{ name: Hum, band: 150..260 Hz }"), "noise[0].name");
        assert_eq!(field("{ name: '', band: 150..260 Hz }"), "noise[0].name");
        assert_eq!(
            field("{ name: the hum, band: 150..260 Hz }"),
            "noise[0].name"
        );
        assert_eq!(field("{ name: hum }"), "noise[0].band");
        assert_eq!(field("{ name: hum, band: 260..150 Hz }"), "noise[0].band");
        assert_eq!(field("{ name: hum, band: 10..60 Hz }"), "noise[0].band");
        assert_eq!(field("{ name: hum, band: 150..200 Hz }"), "noise[0].band");
        assert_eq!(field("{ name: hum, band: 150..260 dB }"), "noise[0].band");
        assert_eq!(
            field("{ name: hum, band: 150..260 Hz, colour: blue }"),
            "noise[0].colour"
        );
        assert_eq!(
            field("{ name: hum, band: 150..260 Hz, level: 13 }"),
            "noise[0].level"
        );
        assert_eq!(
            field("{ name: hum, band: 150..260 Hz, wander: 2 }"),
            "noise[0].wander"
        );
    }

    /// Each built-in layer's key is refused as a name, and so is a name
    /// already taken by an earlier noise, naming the later one.
    #[test]
    fn a_name_may_be_neither_built_in_nor_taken() {
        for built_in in BUILT_IN_LAYERS {
            let error = noise(&format!("{{ name: {built_in}, band: 150..260 Hz }}")).unwrap_err();
            assert_eq!(error.field, "noise[0].name", "{built_in}");
        }
        let hum = noise("{ name: hum, band: 150..260 Hz }").unwrap();
        let error = serde_yaml::from_str::<NoiseDef>("{ name: hum, band: 1500..9000 Hz }")
            .unwrap()
            .resolve(1, &[hum])
            .unwrap_err();
        assert_eq!(error.field, "noise[1].name");
    }
}
