//! What a receiver on the network is and what it can be sent.

use std::fmt;
use std::net::IpAddr;

use serde::Serialize;

pub use atrium_ac3::{Front, Layout, Surround};

/// The protocol a receiver is reached by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Protocol {
    #[serde(rename = "airplay")]
    AirPlay,
    Cast,
}

impl fmt::Display for Protocol {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Protocol::AirPlay => "AirPlay",
            Protocol::Cast => "Google Cast",
        })
    }
}

/// What a receiver shows while it plays a stream: on a Denon its screen and
/// the HEOS app. A receiver that shows nothing ignores it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct NowPlaying {
    /// The scene's title ("Meadow Birds").
    pub title: String,
    /// Who it is by: "Atrium".
    pub artist: String,
    /// A picture, as JPEG. Sent to a music input only: a live stream would
    /// carry it in every one-second segment.
    pub artwork: Option<Vec<u8>>,
}

/// Atrium's icon as a receiver shows it: 600 by 600, JPEG, made from
/// `assets/branding/atrium-open-summit-icon.png` (`sips -s format jpeg -Z 600`).
const ATRIUM_ARTWORK: &[u8] = include_bytes!("../../../assets/branding/atrium-now-playing.jpg");

impl NowPlaying {
    /// `title`, by Atrium, with Atrium's icon.
    pub fn by_atrium(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            artist: "Atrium".to_owned(),
            artwork: Some(ATRIUM_ARTWORK.to_vec()),
        }
    }
}

/// How a receiver takes sound, which decides the layouts it can be sent.
///
/// A music input (AirPlay audio, a Cast speaker or group) takes two
/// channels whatever is behind it. A video input (an Apple TV, a Cast device
/// with a picture) plays a Dolby Digital stream and hands its channels on
/// over HDMI, so it can be sent any layout AC-3 carries, mono to 5.1;
/// whether what it is plugged into plays them is learnt only by playing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Route {
    /// AirPlay's music input: two channels. One that `needs_pin` is paired
    /// once with a PIN ([`crate::Pairing`]) and plays with that pairing; the
    /// rest pair afresh for every stream, with nothing to type.
    #[serde(rename = "airplay_audio")]
    AirPlayAudio { needs_pin: bool },
    /// AirPlay's video input: a stream it fetches and plays, Dolby included.
    #[serde(rename = "airplay_video")]
    AirPlayVideo,
    /// A Cast speaker: two channels.
    CastAudio,
    /// A group of Cast speakers playing together: two channels.
    CastGroup,
    /// A Cast device with a picture: a stream it fetches, Dolby passed on.
    CastVideo,
}

impl Route {
    /// The layouts worth offering for this route, the fullest first: the
    /// usual speaker sets. It may carry more; [`Route::carries`] says.
    pub fn layouts(self) -> &'static [Layout] {
        match self {
            Route::AirPlayVideo | Route::CastVideo => {
                &[Layout::FIVE_ONE, Layout::FOUR_ONE, Layout::STEREO]
            }
            Route::AirPlayAudio { .. } | Route::CastAudio | Route::CastGroup => &[Layout::STEREO],
        }
    }

    /// Whether this route carries `layout`: a video input any AC-3 layout,
    /// a music input stereo alone.
    pub fn carries(self, layout: Layout) -> bool {
        match self {
            Route::AirPlayVideo | Route::CastVideo => layout.is_coded(),
            Route::AirPlayAudio { .. } | Route::CastAudio | Route::CastGroup => {
                layout == Layout::STEREO
            }
        }
    }

    /// Whether it is paired once with a PIN before it plays: an AirPlay
    /// video input always, a music input when its flags say so.
    pub fn pairs_with_pin(self) -> bool {
        matches!(
            self,
            Route::AirPlayVideo | Route::AirPlayAudio { needs_pin: true }
        )
    }

    /// In a few words, why it carries those.
    pub fn reason(self) -> &'static str {
        match self {
            Route::AirPlayAudio { .. } => "AirPlay music input, two channels",
            Route::AirPlayVideo => "AirPlay video input: a Dolby stream, passed on over HDMI",
            Route::CastAudio => "Cast speaker, two channels",
            Route::CastGroup => "Cast speaker group, two channels",
            Route::CastVideo => "Cast with a picture: a Dolby stream, passed on over HDMI",
        }
    }
}

/// A receiver found on the network.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Receiver {
    /// The name it gives itself ("Living Room").
    pub name: String,
    pub protocol: Protocol,
    pub route: Route,
    /// Its model as it announces it ("AVR-X2800H", "AppleTV11,1"), if it does.
    pub model: Option<String>,
    /// What it answers to: a MAC address for AirPlay, a UUID for Cast.
    pub id: String,
    /// Its host name on the local network ("Denon-AVR.local.").
    pub host: String,
    pub addresses: Vec<IpAddr>,
    /// The port its protocol listens on.
    pub port: u16,
}

impl Receiver {
    /// The layouts worth offering it, the fullest first.
    pub fn layouts(&self) -> &'static [Layout] {
        self.route.layouts()
    }

    /// The fullest layout it can be sent.
    pub fn best_layout(&self) -> Layout {
        self.layouts()[0]
    }
}
