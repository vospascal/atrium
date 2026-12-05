//! The AirPlay and Google Cast receivers on the local network, for a UI to
//! list: what `atrium_stream` finds, in records Kotlin can hold.

use std::sync::Mutex;
use std::time::Duration;

use atrium::config::SceneConfig;

/// What the last search found, as the stream crate gives it: what
/// `output.receiver` chooses from.
static FOUND: Mutex<Vec<atrium_stream::Receiver>> = Mutex::new(Vec::new());

/// The receiver `wanted` names, by its address as [`NetworkReceiver::address`]
/// gives it or by part of its name (any case), from the last search; with
/// none yet, or none of that name, it searches for three seconds first.
pub(crate) fn find(wanted: &str) -> Result<atrium_stream::Receiver, String> {
    let named = |found: &[atrium_stream::Receiver]| {
        let lower = wanted.to_lowercase();
        found
            .iter()
            .find(|receiver| NetworkReceiver::from((*receiver).clone()).address == wanted)
            .or_else(|| {
                found
                    .iter()
                    .find(|receiver| receiver.name.to_lowercase().contains(&lower))
            })
            .cloned()
    };
    if let Some(receiver) = named(
        &FOUND
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()),
    ) {
        return Ok(receiver);
    }
    let found =
        atrium_stream::receivers(Duration::from_secs(3)).map_err(|error| error.to_string())?;
    let receiver = named(&found);
    *FOUND
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = found;
    receiver.ok_or_else(|| format!("no receiver named like `{wanted}` answered"))
}

/// `config` drawn on two channels, as a network receiver's music input
/// takes: headphones and stereo as they are, any other layout as a stereo
/// pair, by a render mode that works on two (VBAP and ambisonics need more
/// speakers, so they become DBAP).
pub fn fit_to_stereo(config: &mut SceneConfig) {
    if matches!(config.speakers.layout.as_str(), "headphones" | "stereo") {
        return;
    }
    config.speakers.layout = "stereo".into();
    if !matches!(
        config.speakers.render_mode.as_str(),
        "world_locked" | "dbap"
    ) {
        config.speakers.render_mode = "dbap".into();
    }
}

/// The layout a video input (it takes any AC-3 layout) is sent for
/// `config`: the scene's own speakers. 5.1 as it is, quad as 4.0, stereo
/// and headphones as 2.0.
pub fn surround_layout(config: &SceneConfig) -> atrium_stream::Layout {
    match config.speakers.layout.as_str() {
        "5.1" => atrium_stream::Layout::FIVE_ONE,
        "quad" => atrium_stream::Layout::new(
            atrium_stream::Front::Pair,
            atrium_stream::Surround::Pair,
            false,
        ),
        _ => atrium_stream::Layout::STEREO,
    }
}

/// For each channel `layout` carries, in its order, the engine output
/// channel it comes from: the engine's channels are in 5.1's order (L, R,
/// C, LFE, Ls, Rs; stereo the first two, quad the 5.1 slots with C and LFE
/// silent). `None` for a layout the engine does not render: one rear
/// speaker.
pub fn engine_channels(layout: atrium_stream::Layout) -> Option<Vec<usize>> {
    use atrium_stream::{Front, Surround};
    let mut channels = Vec::with_capacity(layout.channels());
    if layout.front != Front::Centre {
        channels.extend([0, 1]);
    }
    if layout.front != Front::Pair {
        channels.push(2);
    }
    if layout.lfe {
        channels.push(3);
    }
    match layout.surround {
        Surround::None => {}
        Surround::Pair => channels.extend([4, 5]),
        Surround::Single => return None,
    }
    Some(channels)
}

/// The protocol a receiver is reached by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ReceiverProtocol {
    AirPlay,
    Cast,
}

/// A channel layout a receiver can be sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ReceiverLayout {
    /// 2.0: left and right.
    Stereo,
    /// 4.1: front and rear pairs and a subwoofer.
    FourOne,
    /// 5.1: front pair, centre, rear pair and a subwoofer.
    FiveOne,
}

/// A receiver on the local network.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct NetworkReceiver {
    /// The name it gives itself ("Living Room").
    pub name: String,
    pub protocol: ReceiverProtocol,
    /// Its model as it announces it, if it does.
    pub model: Option<String>,
    /// The layouts it can be sent, the fullest first.
    pub layouts: Vec<ReceiverLayout>,
    /// In a few words, why those: a music input or a video input.
    pub reason: String,
    /// Whether it asks the sender to pair first (AirPlay 2).
    pub asks_to_pair: bool,
    /// Where it is: its first address and port, such as "192.168.1.3:7000".
    pub address: String,
}

/// Why the network could not be listened to.
#[derive(Debug, uniffi::Error)]
#[uniffi(flat_error)]
pub enum ReceiversError {
    Network(String),
}

impl std::fmt::Display for ReceiversError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Network(reason) => formatter.write_str(reason),
        }
    }
}

impl std::error::Error for ReceiversError {}

impl From<atrium_stream::Receiver> for NetworkReceiver {
    fn from(receiver: atrium_stream::Receiver) -> Self {
        let layouts = receiver
            .layouts()
            .iter()
            .filter_map(|&layout| match layout {
                atrium_stream::Layout::STEREO => Some(ReceiverLayout::Stereo),
                atrium_stream::Layout::FOUR_ONE => Some(ReceiverLayout::FourOne),
                atrium_stream::Layout::FIVE_ONE => Some(ReceiverLayout::FiveOne),
                _ => None,
            })
            .collect();
        let address = receiver
            .addresses
            .iter()
            .find(|address| address.is_ipv4())
            .or(receiver.addresses.first())
            .map_or_else(
                || format!("{}:{}", receiver.host, receiver.port),
                |address| format!("{address}:{}", receiver.port),
            );
        Self {
            protocol: match receiver.protocol {
                atrium_stream::Protocol::AirPlay => ReceiverProtocol::AirPlay,
                atrium_stream::Protocol::Cast => ReceiverProtocol::Cast,
            },
            asks_to_pair: matches!(
                receiver.route,
                atrium_stream::Route::AirPlayAudio { asks_to_pair: true }
            ),
            reason: receiver.route.reason().to_owned(),
            layouts,
            address,
            name: receiver.name,
            model: receiver.model,
        }
    }
}

/// Every receiver that announces itself within `listening_seconds`, AirPlay
/// before Cast, each by name. It blocks for that long: call it off the UI
/// thread. `Command::OutputReceiver` plays on one of them.
#[uniffi::export]
pub fn network_receivers(listening_seconds: f64) -> Result<Vec<NetworkReceiver>, ReceiversError> {
    let seconds = if listening_seconds.is_finite() {
        listening_seconds.clamp(0.1, 30.0)
    } else {
        3.0
    };
    let found = atrium_stream::receivers(Duration::from_secs_f64(seconds))
        .map_err(|error| ReceiversError::Network(error.to_string()))?;
    *FOUND
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = found.clone();
    Ok(found.into_iter().map(NetworkReceiver::from).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Denon on the first network, as the crate found it: stereo, asks
    /// to pair, and its IPv4 address shown before its IPv6 one.
    #[test]
    fn a_receiver_is_handed_on_with_its_ipv4_address() {
        let found = atrium_stream::Receiver {
            name: "Denon AVR-X2800H".into(),
            protocol: atrium_stream::Protocol::AirPlay,
            route: atrium_stream::Route::AirPlayAudio { asks_to_pair: true },
            model: Some("Denon AVR-X2800H".into()),
            id: "8CA96F35F03B".into(),
            host: "Denon-AVR-X2800H.local.".into(),
            addresses: vec![
                "fe80::4b59:d9d8:9d78:a66d".parse().expect("an address"),
                "192.168.1.3".parse().expect("an address"),
            ],
            port: 7000,
        };
        let receiver = NetworkReceiver::from(found);
        assert_eq!(receiver.layouts, [ReceiverLayout::Stereo]);
        assert!(receiver.asks_to_pair);
        assert_eq!(receiver.address, "192.168.1.3:7000");
        assert_eq!(receiver.reason, "AirPlay music input, two channels");
    }

    /// A 5.1 room becomes a stereo pair drawn by DBAP; headphones stay.
    #[test]
    fn a_receiver_is_sent_two_channels() {
        let mut room = SceneConfig::empty(atrium::config::SceneKind::Nature);
        room.speakers.layout = "5.1".into();
        room.speakers.render_mode = "vbap".into();
        fit_to_stereo(&mut room);
        assert_eq!(
            (
                room.speakers.layout.as_str(),
                room.speakers.render_mode.as_str()
            ),
            ("stereo", "dbap")
        );
        let mut headphones = SceneConfig::empty(atrium::config::SceneKind::Nature);
        headphones.speakers.layout = "headphones".into();
        headphones.speakers.render_mode = "hrtf".into();
        fit_to_stereo(&mut headphones);
        assert_eq!(headphones.speakers.render_mode, "hrtf");
    }

    #[test]
    fn a_scene_is_sent_in_its_own_layout_from_its_own_channels() {
        let mut config = SceneConfig::empty(atrium::config::SceneKind::Nature);
        config.speakers.layout = "5.1".into();
        assert_eq!(surround_layout(&config), atrium_stream::Layout::FIVE_ONE);
        assert_eq!(
            engine_channels(atrium_stream::Layout::FIVE_ONE),
            Some(vec![0, 1, 2, 3, 4, 5])
        );
        config.speakers.layout = "quad".into();
        let quad = surround_layout(&config);
        assert_eq!(quad.to_string(), "4.0");
        assert_eq!(engine_channels(quad), Some(vec![0, 1, 4, 5]));
        config.speakers.layout = "headphones".into();
        assert_eq!(engine_channels(surround_layout(&config)), Some(vec![0, 1]));
        assert_eq!(engine_channels("2/1".parse().unwrap()), None);
    }
}
