//! The AirPlay and Google Cast receivers on the local network, for a UI to
//! list: what `atrium_stream` finds, in records Kotlin can hold.

use std::sync::Mutex;
use std::time::Duration;

use atrium::config::SceneConfig;

/// What the last search found, as the stream crate gives it: what
/// `output.listen`'s receiver is chosen from.
static FOUND: Mutex<Vec<atrium_stream::Receiver>> = Mutex::new(Vec::new());

/// The receivers asked for by address ([`receiver_at_address`]): every
/// search lists them too, as the network does not announce them.
static ASKED: Mutex<Vec<atrium_stream::Receiver>> = Mutex::new(Vec::new());

/// The receiver `wanted` names, by its address as [`NetworkReceiver::address`]
/// gives it or by part of its name (any case), from the last search; with
/// none yet, or none of that name, it searches for three seconds first. A
/// `wanted` that is an address and not heard is asked directly.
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
    if let Some(receiver) = receiver {
        return Ok(receiver);
    }
    // Not heard, but given as an address: ask it directly.
    match socket_address(wanted) {
        Some(address) => Ok(remember(atrium_stream::receiver_at(address)?)),
        None => Err(format!("no receiver named like `{wanted}` answered")),
    }
}

/// `text` as an address to ask: "192.168.1.3:7000", or an IP address alone
/// for AirPlay's own port 7000.
fn socket_address(text: &str) -> Option<std::net::SocketAddr> {
    let text = text.trim();
    text.parse().ok().or_else(|| {
        text.parse::<std::net::IpAddr>()
            .ok()
            .map(|address| std::net::SocketAddr::new(address, 7000))
    })
}

/// Keep `receiver`, asked for by address, with the last search and with
/// every later one (in place of one at the same address), so it is chosen
/// by its address from then on.
fn remember(receiver: atrium_stream::Receiver) -> atrium_stream::Receiver {
    for kept in [&FOUND, &ASKED] {
        let mut kept = kept.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        kept.retain(|other| !same_place(other, &receiver));
        kept.push(receiver.clone());
    }
    receiver
}

/// Whether `first` and `second` are reached at the same addresses and port.
fn same_place(first: &atrium_stream::Receiver, second: &atrium_stream::Receiver) -> bool {
    first.port == second.port
        && first
            .addresses
            .iter()
            .any(|address| second.addresses.contains(address))
}

/// The AirPlay receiver at `address` ("192.168.1.3", or with a port), asked
/// directly instead of heard on the network: for a network where receivers
/// do not announce themselves. It is remembered with the last search, so
/// Play on can choose it by its address. It talks to the receiver (a few
/// seconds at most): call it off the UI thread.
#[uniffi::export]
pub fn receiver_at_address(address: String) -> Result<NetworkReceiver, ReceiversError> {
    let socket = socket_address(&address).ok_or_else(|| {
        ReceiversError::Network(format!(
            "`{address}` is not an address: type one like 192.168.1.3"
        ))
    })?;
    let receiver = atrium_stream::receiver_at(socket).map_err(ReceiversError::Network)?;
    Ok(NetworkReceiver::from(remember(receiver)))
}

/// Whether `receiver` can be sent `output_mode` as it is: a video input
/// (an Apple TV) takes any layout as AC-3; a music input takes two channels,
/// so a larger speaker layout would be narrowed to its stereo pair, which
/// the app asks about first. The scene's own is narrowed without asking, as
/// the scene names it. A Cast receiver is not played on yet.
#[uniffi::export]
pub fn receiver_carries(receiver: &NetworkReceiver, output_mode: crate::OutputMode) -> bool {
    use crate::OutputMode;
    match receiver.protocol {
        ReceiverProtocol::Cast => false,
        // A video input: AC-3 carries every speaker layout.
        ReceiverProtocol::AirPlay if receiver.layouts.contains(&ReceiverLayout::FiveOne) => true,
        ReceiverProtocol::AirPlay => matches!(
            output_mode,
            OutputMode::Headphones | OutputMode::Stereo | OutputMode::ScenesOwn
        ),
    }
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
        "2.1" => atrium_stream::Layout::new(
            atrium_stream::Front::Pair,
            atrium_stream::Surround::None,
            true,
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
    /// Whether it is paired once with a PIN before it can be played on (an
    /// Apple TV, or a speaker that asks for one): `pair_receiver_start`.
    pub pairs_with_pin: bool,
    /// Whether that pairing is made and kept.
    pub paired: bool,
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
        let pairs_with_pin = receiver.route.pairs_with_pin();
        let paired = pairs_with_pin
            && atrium_stream::Pairings::standard()
                .and_then(|pairings| pairings.get(&receiver))
                .is_ok_and(|kept| kept.is_some());
        Self {
            pairs_with_pin,
            paired,
            protocol: match receiver.protocol {
                atrium_stream::Protocol::AirPlay => ReceiverProtocol::AirPlay,
                atrium_stream::Protocol::Cast => ReceiverProtocol::Cast,
            },
            reason: receiver.route.reason().to_owned(),
            layouts,
            address,
            name: receiver.name,
            model: receiver.model,
        }
    }
}

/// Every receiver that announces itself within `listening_seconds`, AirPlay
/// before Cast, each by name, then those asked for by address
/// ([`receiver_at_address`]) that did not announce themselves. It blocks for
/// that long: call it off the UI thread. A listening setup plays on one of
/// them (`Command::OutputListen`).
#[uniffi::export]
pub fn network_receivers(listening_seconds: f64) -> Result<Vec<NetworkReceiver>, ReceiversError> {
    let seconds = if listening_seconds.is_finite() {
        listening_seconds.clamp(0.1, 30.0)
    } else {
        3.0
    };
    let mut found = atrium_stream::receivers(Duration::from_secs_f64(seconds))
        .map_err(|error| ReceiversError::Network(error.to_string()))?;
    for asked in ASKED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .iter()
    {
        if !found.iter().any(|heard| same_place(heard, asked)) {
            found.push(asked.clone());
        }
    }
    *FOUND
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = found.clone();
    Ok(found.into_iter().map(NetworkReceiver::from).collect())
}

/// A pairing begun: the receiver shows its PIN until it is finished.
static PAIRING: Mutex<Option<(String, atrium_stream::Pairing)>> = Mutex::new(None);

/// Begin pairing with the receiver at `address` that asks for a PIN (an
/// Apple TV, or a speaker whose flags say so; (as
/// [`NetworkReceiver::address`] gives it): it shows a PIN on its screen (a
/// speaker without one has its PIN set in its own app),
/// which [`pair_receiver_finish`] takes. It talks to the receiver: call it
/// off the UI thread.
#[uniffi::export]
pub fn pair_receiver_start(address: String) -> Result<(), ReceiversError> {
    let receiver = find(&address).map_err(ReceiversError::Network)?;
    if !receiver.route.pairs_with_pin() {
        return Err(ReceiversError::Network(format!(
            "{} needs no pairing",
            receiver.name
        )));
    }
    let pairing = atrium_stream::Pairing::start(&receiver).map_err(ReceiversError::Network)?;
    *PAIRING
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some((address, pairing));
    Ok(())
}

/// Finish the pairing begun with the receiver at `address` with the `pin`
/// it shows, and keep it for this user (`Pairings::standard`, owner-only),
/// so it plays without asking again.
#[uniffi::export]
pub fn pair_receiver_finish(address: String, pin: String) -> Result<(), ReceiversError> {
    let begun = PAIRING
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .take();
    let Some((begun_with, pairing)) = begun.filter(|(begun_with, _)| *begun_with == address) else {
        return Err(ReceiversError::Network(
            "no pairing with that receiver was begun".into(),
        ));
    };
    let receiver = find(&begun_with).map_err(ReceiversError::Network)?;
    let credentials = pairing.finish(&pin).map_err(ReceiversError::Network)?;
    atrium_stream::Pairings::standard()
        .and_then(|pairings| pairings.keep(&receiver, &credentials))
        .map_err(ReceiversError::Network)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Denon on the first network, as the crate found it: stereo, no
    /// PIN, and its IPv4 address shown before its IPv6 one.
    #[test]
    fn a_receiver_is_handed_on_with_its_ipv4_address() {
        let found = atrium_stream::Receiver {
            name: "Denon AVR-X2800H".into(),
            protocol: atrium_stream::Protocol::AirPlay,
            route: atrium_stream::Route::AirPlayAudio { needs_pin: false },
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
        assert!(!receiver.pairs_with_pin && !receiver.paired);
        assert_eq!(receiver.address, "192.168.1.3:7000");
        assert_eq!(receiver.reason, "AirPlay music input, two channels");
    }

    /// A music input carries two channels, a video input any layout, Cast
    /// nothing yet.
    #[test]
    fn what_each_receiver_carries() {
        use crate::OutputMode;
        let denon = NetworkReceiver {
            name: "Denon AVR-X2800H".into(),
            protocol: ReceiverProtocol::AirPlay,
            model: None,
            layouts: vec![ReceiverLayout::Stereo],
            reason: String::new(),
            pairs_with_pin: false,
            paired: false,
            address: "192.168.1.3:7000".into(),
        };
        let apple_tv = NetworkReceiver {
            pairs_with_pin: true,
            layouts: vec![ReceiverLayout::FiveOne, ReceiverLayout::Stereo],
            ..denon.clone()
        };
        let cast = NetworkReceiver {
            protocol: ReceiverProtocol::Cast,
            ..denon.clone()
        };
        // A speaker that asks for a PIN still takes two channels.
        let speaker_with_pin = NetworkReceiver {
            pairs_with_pin: true,
            ..denon.clone()
        };
        for mode in [
            OutputMode::Headphones,
            OutputMode::Stereo,
            OutputMode::ScenesOwn,
        ] {
            assert!(receiver_carries(&denon, mode), "{mode:?}");
        }
        for mode in [
            OutputMode::Stereo21,
            OutputMode::Quad,
            OutputMode::Surround51,
        ] {
            assert!(!receiver_carries(&denon, mode), "{mode:?}");
            assert!(!receiver_carries(&speaker_with_pin, mode), "{mode:?}");
            assert!(receiver_carries(&apple_tv, mode), "{mode:?}");
        }
        assert!(!receiver_carries(&cast, OutputMode::Stereo));
    }

    #[test]
    fn an_address_is_read_with_or_without_its_port() {
        assert_eq!(
            socket_address("192.168.1.3"),
            Some("192.168.1.3:7000".parse().unwrap())
        );
        assert_eq!(
            socket_address(" 192.168.1.3:7100 "),
            Some("192.168.1.3:7100".parse().unwrap())
        );
        assert_eq!(socket_address("Denon"), None);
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
        config.speakers.layout = "2.1".into();
        let two_one = surround_layout(&config);
        assert_eq!(two_one.to_string(), "2.1");
        assert_eq!(engine_channels(two_one), Some(vec![0, 1, 3]));
        config.speakers.layout = "headphones".into();
        assert_eq!(engine_channels(surround_layout(&config)), Some(vec![0, 1]));
        assert_eq!(engine_channels("2/1".parse().unwrap()), None);
    }
}
