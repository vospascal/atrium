//! Atrium's sound to receivers on the network: AirPlay and Google Cast,
//! whichever device is behind them.
//!
//! So far: which receivers are on the local network, and which channel
//! layouts each can be sent, decided from what they announce (no model
//! list); a stereo [`Stream`] to an AirPlay receiver; a [`LiveStream`] of
//! Dolby Digital served as HLS to whatever fetches it; and a
//! [`SurroundStream`], a live stream an Apple TV plays and hands on over
//! HDMI. A receiver the network does not announce can be asked directly
//! ([`receiver_at`]). `README.md` has the plan and what is known.

mod airplay;
mod announcement;
mod api;
mod browse;
mod cast;
mod live;
mod pairings;
mod sender;

use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

pub use api::{Front, Layout, NowPlaying, Protocol, Receiver, Route, Surround};
pub use browse::BrowseError;
pub use pairings::Pairings;
pub use sender::{Credentials, PlaybackInfo};

/// A stereo stream to a receiver, open until dropped. The receiver's own
/// volume is left where it is.
pub struct Stream {
    sender: sender::Sender,
}

impl Stream {
    /// The rate the stream takes (Hz): 44 100, AirPlay's own.
    pub const SAMPLE_RATE: u32 = sender::STREAM_SAMPLE_RATE;

    /// Pair with `receiver` and start a stereo stream to it, showing
    /// `now_playing` where the receiver can. A receiver that
    /// [needs a PIN](Route::pairs_with_pin) plays with the `pairing` made
    /// once with it ([`Pairing`]); the rest pair afresh and take `None`. So
    /// far AirPlay 2 only; a receiver that refuses says why in the error.
    pub fn open(
        receiver: &Receiver,
        now_playing: &NowPlaying,
        pairing: Option<&Credentials>,
    ) -> Result<Self, String> {
        if receiver.protocol != Protocol::AirPlay {
            return Err(format!(
                "{}: sending to Google Cast is not built yet",
                receiver.name
            ));
        }
        if receiver.route.pairs_with_pin() && pairing.is_none() {
            return Err(format!(
                "{} asks for a PIN: pair it once first",
                receiver.name
            ));
        }
        let sender = sender::Sender::open(address_of(receiver)?, now_playing, pairing)
            .map_err(|error| format!("{}: {error}", receiver.name))?;
        Ok(Self { sender })
    }

    /// Send interleaved stereo at [`Stream::SAMPLE_RATE`]; it waits as real time asks.
    pub fn write(&mut self, interleaved: &[f32]) -> Result<(), String> {
        self.sender.write(interleaved)
    }
}

/// Where to reach `receiver`: its IPv4 address if it has one.
fn address_of(receiver: &Receiver) -> Result<std::net::SocketAddr, String> {
    let address = receiver
        .addresses
        .iter()
        .find(|address| address.is_ipv4())
        .or(receiver.addresses.first())
        .ok_or_else(|| format!("{}: no address", receiver.name))?;
    Ok(std::net::SocketAddr::new(*address, receiver.port))
}

/// A lasting pairing with an AirPlay receiver that asks for a PIN (an Apple
/// TV, or a speaker whose flags say so), begun: it shows a PIN (on its
/// screen, or the one set in its own app is meant) until
/// [`Pairing::finish`] is given it.
pub struct Pairing {
    pending: sender::PendingPairing,
    name: String,
}

impl Pairing {
    /// Ask `receiver` to show a PIN.
    pub fn start(receiver: &Receiver) -> Result<Self, String> {
        let pending = sender::PendingPairing::start(address_of(receiver)?)
            .map_err(|error| format!("{}: {error}", receiver.name))?;
        Ok(Self {
            pending,
            name: receiver.name.clone(),
        })
    }

    /// The pairing, proven with the PIN the receiver showed; keep it for
    /// every later [`Playback`].
    pub fn finish(self, pin: &str) -> Result<Credentials, String> {
        let name = self.name;
        self.pending
            .finish(pin)
            .map_err(|error| format!("{name}: {error}"))
    }
}

/// A URL playing on an AirPlay video input, which fetches it itself;
/// stopped when dropped.
pub struct Playback {
    playback: sender::Playback,
}

impl Playback {
    /// Ask `receiver`, paired as `credentials`, to play `url`.
    pub fn start(
        receiver: &Receiver,
        credentials: &Credentials,
        url: &str,
    ) -> Result<Self, String> {
        let playback = sender::Playback::start(address_of(receiver)?, credentials, url)
            .map_err(|error| format!("{}: {error}", receiver.name))?;
        Ok(Self { playback })
    }

    /// What it says it is doing; asking also keeps the playback alive.
    pub fn info(&mut self) -> Result<PlaybackInfo, String> {
        self.playback.info()
    }
}

/// Dolby Digital, live, served as HLS on the local network until dropped:
/// write the sound, give [`LiveStream::url`] to a player. It plays about
/// four seconds behind what is written (HLS's own way: a player starts
/// three one-second segments from the newest).
pub struct LiveStream {
    live: live::Live,
}

impl LiveStream {
    /// The rate it takes (Hz).
    pub const SAMPLE_RATE: u32 = atrium_ac3::SAMPLE_RATE;

    /// Serve `layout` (any [`Layout`] AC-3 carries), on the local address
    /// that reaches `player`, saying it is `now_playing` (ID3 title and
    /// artist in every segment, for a player that shows them).
    pub fn start(layout: Layout, player: IpAddr, now_playing: &NowPlaying) -> Result<Self, String> {
        let live = live::Live::start(
            layout,
            bit_rate(layout),
            local_address_toward(player)?,
            now_playing,
        )?;
        Ok(Self { live })
    }

    /// The playlist's URL.
    pub fn url(&self) -> String {
        self.live.url()
    }

    /// Whether a player pointed at it now would start at once.
    pub fn ready(&self) -> bool {
        self.live.segments_finished() >= live::SEGMENTS_BEFORE_PLAYING
    }

    /// Send interleaved audio in the layout's order (L, R, C, LFE, then
    /// the surround or surrounds, with what the layout lacks left out) at
    /// [`LiveStream::SAMPLE_RATE`];
    /// it waits as real time asks, once the first seconds are made.
    pub fn write(&mut self, interleaved: &[f32]) {
        self.live.write(interleaved);
    }
}

/// The bit rate a layout is sent at (kbps): 80 a channel at an AC-3 rate
/// (5.1 at 448, as on DVD), plenty for transparent sound and far under
/// what a network carries.
fn bit_rate(layout: Layout) -> u32 {
    [96, 192, 256, 320, 384, 448][layout.channels() - 1]
}

/// The local address the system would reach `remote` from. Nothing is sent.
fn local_address_toward(remote: IpAddr) -> Result<IpAddr, String> {
    let any = match remote {
        IpAddr::V4(_) => IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED),
        IpAddr::V6(_) => IpAddr::V6(std::net::Ipv6Addr::UNSPECIFIED),
    };
    let socket = UdpSocket::bind(SocketAddr::new(any, 0)).map_err(|error| error.to_string())?;
    socket
        .connect(SocketAddr::new(remote, 9))
        .map_err(|error| format!("{remote} cannot be reached: {error}"))?;
    Ok(socket.local_addr().map_err(|error| error.to_string())?.ip())
}

/// Surround on an AirPlay video input (an Apple TV), until dropped: a
/// [`LiveStream`] it is told to play once the first seconds are made, and
/// passes on over HDMI to what decodes the channels.
pub struct SurroundStream {
    live: LiveStream,
    address: SocketAddr,
    name: String,
    credentials: Credentials,
    playback: Option<sender::Playback>,
    /// When the receiver was last told we are still here.
    told: Instant,
    state: Option<String>,
}

impl SurroundStream {
    /// The rate it takes (Hz).
    pub const SAMPLE_RATE: u32 = LiveStream::SAMPLE_RATE;
    /// How often the receiver is told we are still here.
    const FEEDBACK: Duration = Duration::from_secs(2);

    /// Get ready to send `layout` to `receiver`, paired as `credentials`,
    /// saying it is `now_playing` where the receiver shows it.
    pub fn open(
        receiver: &Receiver,
        credentials: &Credentials,
        layout: Layout,
        now_playing: &NowPlaying,
    ) -> Result<Self, String> {
        if !receiver.route.carries(layout) {
            return Err(format!("{} cannot be sent {layout}", receiver.name));
        }
        if receiver.route != Route::AirPlayVideo {
            return Err(format!(
                "{}: only an AirPlay video input plays a surround stream so far",
                receiver.name
            ));
        }
        let address = address_of(receiver)?;
        Ok(Self {
            live: LiveStream::start(layout, address.ip(), now_playing)?,
            address,
            name: receiver.name.clone(),
            credentials: credentials.clone(),
            playback: None,
            told: Instant::now(),
            state: None,
        })
    }

    /// Send interleaved audio as [`LiveStream::write`] takes it; the
    /// receiver is told to play once there is enough.
    pub fn write(&mut self, interleaved: &[f32]) -> Result<(), String> {
        self.live.write(interleaved);
        match &mut self.playback {
            None if self.live.ready() => {
                let playback =
                    sender::Playback::start(self.address, &self.credentials, &self.live.url())
                        .map_err(|error| format!("{}: {error}", self.name))?;
                self.playback = Some(playback);
                self.told = Instant::now();
            }
            Some(playback) if self.told.elapsed() >= Self::FEEDBACK => {
                let info = playback
                    .info()
                    .map_err(|error| format!("{}: {error}", self.name))?;
                // Nothing here pauses it, so a pause is the receiver's own
                // (it pauses as it wakes): ask it to play again.
                if info.state == "paused" {
                    playback
                        .resume()
                        .map_err(|error| format!("{}: {error}", self.name))?;
                }
                self.state = Some(info.state);
                self.told = Instant::now();
            }
            _ => {}
        }
        Ok(())
    }

    /// What the receiver last said it is doing (`loading`, `playing`,
    /// `paused`, `stopped`), once it has been told to play.
    pub fn state(&self) -> Option<&str> {
        self.state.as_deref()
    }
}

/// The AirPlay receiver at `address`, asked directly (`GET /info`) instead
/// of heard on the network: for a network where announcements do not arrive.
/// It is judged as a receiver found by [`receivers`] would be.
pub fn receiver_at(address: SocketAddr) -> Result<Receiver, String> {
    let announced = sender::info::ask(address)?;
    airplay::receivers(&[announced])
        .into_iter()
        .next()
        .ok_or_else(|| format!("{address} answered, but not as an AirPlay receiver does"))
}

/// Every receiver that announces itself within `listening`, AirPlay before
/// Cast, each by name.
pub fn receivers(listening: Duration) -> Result<Vec<Receiver>, BrowseError> {
    Ok(receivers_in(&browse::announcements(listening)?))
}

/// The receivers `announcements` describe, AirPlay before Cast, each by name.
fn receivers_in(announcements: &[announcement::Announcement]) -> Vec<Receiver> {
    let mut found = airplay::receivers(announcements);
    found.extend(cast::receivers(announcements));
    found.sort_by(|first, second| {
        (first.protocol, first.name.to_lowercase())
            .cmp(&(second.protocol, second.name.to_lowercase()))
    });
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use announcement::{Announcement, AIRPLAY, CAST};

    #[test]
    fn airplay_comes_before_cast_and_names_are_in_order() {
        let announced = |service: &str, instance: &str, port: u16| Announcement {
            service: service.to_owned(),
            instance: instance.to_owned(),
            port,
            ..Announcement::default()
        };
        let names: Vec<_> = receivers_in(&[
            announced(CAST, "kitchen", 8009),
            announced(AIRPLAY, "Living Room", 7000),
            announced(AIRPLAY, "bedroom", 7000),
        ])
        .into_iter()
        .map(|receiver| (receiver.protocol, receiver.name))
        .collect();
        assert_eq!(
            names,
            [
                (Protocol::AirPlay, "bedroom".to_owned()),
                (Protocol::AirPlay, "Living Room".to_owned()),
                (Protocol::Cast, "kitchen".to_owned()),
            ]
        );
    }
}
