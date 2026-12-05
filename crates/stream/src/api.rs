//! What a receiver on the network is and what it can be sent.

use std::fmt;
use std::net::IpAddr;

use serde::Serialize;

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

/// A channel layout a receiver can be sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Layout {
    /// Left and right.
    Stereo,
    /// Front and rear pairs and a subwoofer.
    FourOne,
    /// Front pair, centre, rear pair and a subwoofer.
    FiveOne,
}

impl fmt::Display for Layout {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Layout::Stereo => "2.0",
            Layout::FourOne => "4.1",
            Layout::FiveOne => "5.1",
        })
    }
}

/// How a receiver takes sound, which decides the layouts it can be sent.
///
/// A music input (AirPlay audio, a Cast speaker or group) takes two
/// channels whatever is behind it. A video input (an Apple TV, a Cast device
/// with a picture) plays a Dolby Digital stream and hands its channels on
/// over HDMI, so it can be sent 4.1 or 5.1; whether what it is plugged into
/// plays them is learnt only by playing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Route {
    /// AirPlay's music input: two channels. AirPlay 2 receivers may ask the
    /// sender to pair first.
    #[serde(rename = "airplay_audio")]
    AirPlayAudio { asks_to_pair: bool },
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
    /// The layouts this route carries, the fullest first.
    pub fn layouts(self) -> &'static [Layout] {
        match self {
            Route::AirPlayVideo | Route::CastVideo => {
                &[Layout::FiveOne, Layout::FourOne, Layout::Stereo]
            }
            Route::AirPlayAudio { .. } | Route::CastAudio | Route::CastGroup => &[Layout::Stereo],
        }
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
    /// The layouts it can be sent, the fullest first.
    pub fn layouts(&self) -> &'static [Layout] {
        self.route.layouts()
    }

    /// The fullest layout it can be sent.
    pub fn best_layout(&self) -> Layout {
        self.layouts()[0]
    }
}
