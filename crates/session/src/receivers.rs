//! The AirPlay and Google Cast receivers on the local network, for a UI to
//! list: what `atrium_stream` finds, in records Kotlin can hold.

use std::time::Duration;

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
            .map(|layout| match layout {
                atrium_stream::Layout::Stereo => ReceiverLayout::Stereo,
                atrium_stream::Layout::FourOne => ReceiverLayout::FourOne,
                atrium_stream::Layout::FiveOne => ReceiverLayout::FiveOne,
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
/// thread. Nothing is sent to them.
#[uniffi::export]
pub fn network_receivers(listening_seconds: f64) -> Result<Vec<NetworkReceiver>, ReceiversError> {
    let seconds = if listening_seconds.is_finite() {
        listening_seconds.clamp(0.1, 30.0)
    } else {
        3.0
    };
    atrium_stream::receivers(Duration::from_secs_f64(seconds))
        .map(|found| found.into_iter().map(NetworkReceiver::from).collect())
        .map_err(|error| ReceiversError::Network(error.to_string()))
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
}
