//! An AirPlay video input (an Apple TV): paired once with the PIN on its
//! screen (as a music input that asks for a PIN is, `verify` serving both), then told to play a URL, which it fetches itself. A Dolby
//! Digital stream is handed on over HDMI as it is, so the receiver behind
//! the Apple TV decodes the channels.
//!
//! The playback requests (`/play`, `/playback-info`, `/stop`) are HTTP on
//! the paired, encrypted connection, as AirPlay's video protocol has them.

use std::net::{IpAddr, SocketAddr, TcpStream};
use std::time::Duration;

use super::homekit::{self, Credentials};
use super::pairing;
use super::plist::{self, Value};
use super::rtsp::Rtsp;
use super::session::Session;
use super::{random, uuid, BINARY_PLIST, REMOTE_CONTROL};

/// A connection to `address`, and our own address on it.
fn connect(address: SocketAddr) -> Result<(Rtsp, IpAddr), String> {
    let tcp = TcpStream::connect_timeout(&address, Duration::from_secs(5))
        .map_err(|error| format!("could not reach {address}: {error}"))?;
    tcp.set_read_timeout(Some(Duration::from_secs(10)))
        .map_err(|error| error.to_string())?;
    let local = tcp.local_addr().map_err(|error| error.to_string())?.ip();
    Ok((Rtsp::new(tcp), local))
}

/// A lasting pairing's headers: `X-Apple-HKP: 3` (a transient one's is 4).
fn lasting_headers() -> [(&'static str, String); 2] {
    [
        ("Content-Type", "application/octet-stream".to_owned()),
        ("X-Apple-HKP", "3".to_owned()),
    ]
}

/// Prove the pairing `credentials` to the receiver on `rtsp` (pair-verify),
/// and the shared secret that keys the connection from then on.
pub(super) fn verify(rtsp: &mut Rtsp, credentials: &Credentials) -> Result<Vec<u8>, String> {
    let headers = lasting_headers();
    let verify = homekit::Verify::new(random()?);
    let second = rtsp
        .http("POST", "/pair-verify", &headers, &verify.first_message())?
        .body;
    let (third, shared) = verify.answer(credentials, &second)?;
    let fourth = rtsp.http("POST", "/pair-verify", &headers, &third)?.body;
    homekit::verified(&fourth)?;
    Ok(shared)
}

/// A pairing begun: the receiver is showing its PIN.
pub(crate) struct PendingPairing {
    rtsp: Rtsp,
}

impl PendingPairing {
    /// Ask the receiver at `address` to show a PIN.
    pub(crate) fn start(address: SocketAddr) -> Result<Self, String> {
        let (mut rtsp, _) = connect(address)?;
        rtsp.http("POST", "/pair-pin-start", &[], &[])?;
        Ok(Self { rtsp })
    }

    /// Prove `pin` and swap long-term keys.
    pub(crate) fn finish(mut self, pin: &str) -> Result<Credentials, String> {
        let headers = lasting_headers();
        let second = self
            .rtsp
            .http(
                "POST",
                "/pair-setup",
                &headers,
                &pairing::first_lasting_message(),
            )?
            .body;
        let client = pairing::Client::answer(&second, &random()?, pin.trim().as_bytes())?;
        let fourth = self
            .rtsp
            .http("POST", "/pair-setup", &headers, &client.message)?
            .body;
        let secret = client
            .finish(&fourth)
            .map_err(|error| format!("{error} (was the PIN right?)"))?;
        let identifier = uuid()?;
        let seed: [u8; 32] = random()?;
        let sixth = self
            .rtsp
            .http(
                "POST",
                "/pair-setup",
                &headers,
                &homekit::fifth_message(&secret, &identifier, &seed),
            )?
            .body;
        homekit::finish_setup(&secret, &sixth, &identifier, seed)
    }
}

/// A URL playing on a video input, stopped when dropped.
pub(crate) struct Playback {
    rtsp: Rtsp,
    /// Every command names the session and the remote-control stream.
    session: String,
    stream: String,
    /// The AirPlay session the playback runs in; its events say how the
    /// playback goes.
    airplay: Session,
}

/// What the video input says it is doing.
#[derive(Clone, Debug, PartialEq)]
pub struct PlaybackInfo {
    /// Its last pushed state: `loading` until it has fetched enough, then
    /// `playing`, `paused` or `stopped`.
    pub state: String,
}

/// The remote-control client type an AirPlay sender's play queue uses.
const REMOTE_CONTROL_CLIENT: &str = "A6B27562-B43A-4F2D-B75F-82391E250194";

impl Playback {
    /// Verify the pairing with the receiver at `address` and queue `url` to
    /// play from the start.
    ///
    /// tvOS 18 and later accept the older `POST /play` with a 200 and then
    /// do nothing (`/playback-info` answers 500; seen on tvOS 26.6,
    /// 2026-12-05). A URL is queued instead, by `/command`s on a
    /// remote-control stream, and the receiver pushes its state on the
    /// event connection.
    pub(crate) fn start(
        address: SocketAddr,
        credentials: &Credentials,
        url: &str,
    ) -> Result<Self, String> {
        let (mut rtsp, local) = connect(address)?;
        let shared = verify(&mut rtsp, credentials)?;
        rtsp.encrypt(super::secure::control_keys(&shared));
        let airplay = Session::set_up(&mut rtsp, &shared, local, address.ip())?;
        rtsp.request("POST", "/feedback", &[], &[])?;
        rtsp.request("RECORD", &airplay.url, &[], &[])?;

        let remote_control = plist::dictionary([(
            "streams",
            Value::Array(vec![plist::dictionary([
                ("type", Value::Integer(REMOTE_CONTROL)),
                ("controlType", Value::Integer(1)),
                ("channelID", Value::String(uuid()?)),
                ("clientUUID", Value::String(uuid()?)),
                (
                    "clientTypeUUID",
                    Value::String(REMOTE_CONTROL_CLIENT.into()),
                ),
            ])]),
        )]);
        let reply = rtsp.request(
            "SETUP",
            &airplay.url,
            &[(BINARY_PLIST.0, BINARY_PLIST.1.to_owned())],
            &plist::encode(&remote_control),
        )?;
        let stream = plist::decode(&reply.body)
            .and_then(
                |reply| match reply.get("streams")?.array()?.first()?.get("streamID")? {
                    Value::Integer(number) => Some(number.to_string()),
                    Value::String(text) => Some(text.clone()),
                    _ => None,
                },
            )
            .ok_or("SETUP of the remote control gave no stream")?;

        let mut playback = Self {
            rtsp,
            session: uuid()?,
            stream,
            airplay,
        };
        playback.command(plist::dictionary([
            ("type", Value::String("insertPlayQueueItem".into())),
            (
                "item",
                plist::dictionary([
                    ("uuid", Value::String(uuid()?)),
                    ("mediaType", Value::String("file".into())),
                    ("Content-Location", Value::String(url.to_owned())),
                ]),
            ),
        ]))?;
        // At the end of the item, stop rather than wait.
        playback.command(plist::dictionary([
            ("type", Value::String("setProperty".into())),
            ("property", Value::String("actionAtItemEnd".into())),
            ("value", Value::Integer(1)),
        ]))?;
        playback.resume()?;
        Ok(playback)
    }

    /// Ask it to play: without a rate it waits, paused, and a receiver that
    /// was asleep when the item was queued pauses as it wakes (2026-12-05).
    pub(crate) fn resume(&mut self) -> Result<(), String> {
        self.command(plist::dictionary([
            ("type", Value::String("setRate".into())),
            ("rate", Value::Real(1.0)),
        ]))
    }

    /// Send a remote-control command: its plist goes nested as `params.data`.
    fn command(&mut self, command: Value) -> Result<(), String> {
        let body = plist::dictionary([(
            "params",
            plist::dictionary([("data", Value::Data(plist::encode(&command)))]),
        )]);
        self.rtsp.http(
            "POST",
            "/command",
            &[
                (BINARY_PLIST.0, BINARY_PLIST.1.to_owned()),
                ("X-Apple-ProtocolVersion", "1".to_owned()),
                ("X-Apple-Session-ID", self.session.clone()),
                ("X-Apple-StreamID", self.stream.clone()),
            ],
            &plist::encode(&body),
        )?;
        Ok(())
    }

    /// What it last said it is doing; asking also tells it we are still
    /// here (it gives up on a sender it stops hearing from).
    pub(crate) fn info(&mut self) -> Result<PlaybackInfo, String> {
        self.rtsp.request("POST", "/feedback", &[], &[])?;
        let pushed = self.airplay.pushed();
        if let Some(error) = pushed.error {
            return Err(format!("the receiver could not play it: {error}"));
        }
        Ok(PlaybackInfo {
            state: pushed.state.unwrap_or_else(|| "loading".to_owned()),
        })
    }
}

impl Drop for Playback {
    fn drop(&mut self) {
        let _ = self.command(plist::dictionary([("type", Value::String("stop".into()))]));
        let _ = self.rtsp.request("TEARDOWN", &self.airplay.url, &[], &[]);
    }
}
