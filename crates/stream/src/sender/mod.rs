//! Stereo to an AirPlay 2 receiver, as a "realtime" stream:
//!
//! 1. pairing on the receiver's port, which keys the connection: transient
//!    (`pairing`, nothing to type), or a pairing made once with a PIN and
//!    verified (`homekit`) for a receiver that asks for one; then
//!    everything on it encrypted (`secure`);
//! 2. SETUP of the session (our clock's port, NTP timing) and connecting to
//!    the receiver's event port;
//! 3. SETUP of the stream: Apple Lossless at 44.1 kHz, 352 frames a packet,
//!    and the key its packets are sealed with;
//! 4. what is playing (`now_playing`), as text and a picture the receiver
//!    may show;
//! 5. RECORD, then sealed packets over UDP, a sync packet a second on its
//!    control port, and answers to its timing requests;
//! 6. TEARDOWN on drop.
//!
//! The receiver's own volume is never set: it stays where its owner left it.
//! Found on a Denon AVR-X2800H (2026-12-05), which refuses AirPlay 1 (403),
//! refuses AirPlay 1's SETUP even after pairing (520), and plays plain PCM
//! as ticks; `README.md` has the steps that led here.

mod alac;
mod homekit;
pub(crate) mod info;
mod now_playing;
mod packets;
mod pairing;
mod plist;
mod rtsp;
mod secure;
mod session;
mod video;

pub use homekit::Credentials;
pub use video::PlaybackInfo;
pub(crate) use video::{PendingPairing, Playback};

use std::net::{SocketAddr, TcpStream, UdpSocket};
use std::time::{Duration, Instant, SystemTime};

use chacha20poly1305::ChaCha20Poly1305;
use packets::{FRAMES_PER_PACKET, SAMPLE_RATE};
use plist::Value;
use rtsp::Rtsp;
use session::{unspecified, Session};

pub(crate) use packets::SAMPLE_RATE as STREAM_SAMPLE_RATE;

/// How far ahead of real time packets may be sent (s).
const LEAD_SECONDS: f64 = 0.5;

/// RTP payload type of a realtime audio stream.
const REALTIME: i64 = 96;
/// The stream type of a remote control, on which a video input takes
/// play-queue commands.
const REMOTE_CONTROL: i64 = 130;
/// SETUP's codec type for Apple Lossless, and its format bit for 44.1 kHz
/// 16-bit stereo.
const APPLE_LOSSLESS: i64 = 2;
const APPLE_LOSSLESS_44100_16_2: i64 = 1 << 18;

/// The identity this sender gives: "ATRIUM" as a MAC address.
const DEVICE_ID: &str = "41:54:52:49:55:4D";

/// A stream to one receiver, open from `open` to drop.
pub(crate) struct Sender {
    rtsp: Rtsp,
    url: String,
    stream_connection: i64,
    /// The session: our clock's answers and the receiver's events.
    _session: Session,
    audio: UdpSocket,
    control: UdpSocket,
    cipher: ChaCha20Poly1305,
    source: u32,
    sequence: u16,
    first_timestamp: u32,
    timestamp: u32,
    /// Interleaved stereo waiting to fill a packet.
    pending: Vec<f32>,
    packet: Vec<u8>,
    started: Option<Instant>,
    packets_sent: u64,
    last_sync: Option<Instant>,
}

fn random<const N: usize>() -> Result<[u8; N], String> {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).map_err(|error| format!("no randomness: {error}"))?;
    Ok(bytes)
}

fn uuid() -> Result<String, String> {
    let bytes: [u8; 16] = random()?;
    let hex: String = bytes.iter().map(|byte| format!("{byte:02X}")).collect();
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    ))
}

fn port_of(value: Option<&Value>, what: &str) -> Result<u16, String> {
    value
        .and_then(Value::integer)
        .and_then(|port| u16::try_from(port).ok())
        .ok_or_else(|| format!("SETUP: the receiver gave no {what}"))
}

fn local_port(socket: &UdpSocket) -> Result<i64, String> {
    Ok(i64::from(
        socket
            .local_addr()
            .map_err(|error| error.to_string())?
            .port(),
    ))
}

const BINARY_PLIST: (&str, &str) = ("Content-Type", "application/x-apple-binary-plist");

/// Transient pairing: pair-setup with the PIN every sender uses, leaving
/// nothing on the receiver. The secret it gives keys the connection.
fn transient_pairing(rtsp: &mut Rtsp) -> Result<Vec<u8>, String> {
    let headers = [
        ("Content-Type", "application/octet-stream".to_owned()),
        ("X-Apple-HKP", "4".to_owned()),
    ];
    let second = rtsp
        .request("POST", "/pair-setup", &headers, &pairing::first_message())?
        .body;
    let client = pairing::Client::answer(&second, &random()?, pairing::TRANSIENT_PIN)?;
    let fourth = rtsp
        .request("POST", "/pair-setup", &headers, &client.message)?
        .body;
    client.finish(&fourth)
}

impl Sender {
    /// Pair with the receiver at `address` (with `pairing` if it was paired
    /// with a PIN, else transiently), set a stream up and show `now_playing`.
    pub(crate) fn open(
        address: SocketAddr,
        now_playing: &crate::api::NowPlaying,
        pairing: Option<&Credentials>,
    ) -> Result<Self, String> {
        let tcp = TcpStream::connect_timeout(&address, Duration::from_secs(5))
            .map_err(|error| format!("could not reach {address}: {error}"))?;
        tcp.set_read_timeout(Some(Duration::from_secs(5)))
            .map_err(|error| error.to_string())?;
        let local = tcp.local_addr().map_err(|error| error.to_string())?.ip();
        let remote = address.ip();
        let mut rtsp = Rtsp::new(tcp);

        let secret = match pairing {
            Some(credentials) => video::verify(&mut rtsp, credentials)?,
            None => transient_pairing(&mut rtsp)?,
        };
        rtsp.encrypt(secure::control_keys(&secret));

        let bound = |purpose: &str| {
            UdpSocket::bind(SocketAddr::new(unspecified(local), 0))
                .map_err(|error| format!("no {purpose} port: {error}"))
        };
        let control = bound("control")?;
        let session = Session::set_up(&mut rtsp, &secret, local, remote)?;
        let (url, session_number) = (session.url.clone(), session.number);
        let plist_header = [(BINARY_PLIST.0, BINARY_PLIST.1.to_owned())];

        let key: [u8; 32] = random()?;
        let stream_connection = i64::from(u32::from_be_bytes(random()?));
        let stream = plist::dictionary([(
            "streams",
            Value::Array(vec![plist::dictionary([
                ("type", Value::Integer(REALTIME)),
                ("ct", Value::Integer(APPLE_LOSSLESS)),
                ("audioFormat", Value::Integer(APPLE_LOSSLESS_44100_16_2)),
                ("spf", Value::Integer(FRAMES_PER_PACKET as i64)),
                ("sr", Value::Integer(i64::from(SAMPLE_RATE))),
                ("controlPort", Value::Integer(local_port(&control)?)),
                ("shk", Value::Data(key.to_vec())),
                (
                    "latencyMin",
                    Value::Integer(i64::from(packets::LATENCY_FRAMES)),
                ),
                ("latencyMax", Value::Integer(88_200)),
                ("audioMode", Value::String("default".into())),
                ("isMedia", Value::Boolean(true)),
                ("supportsDynamicStreamID", Value::Boolean(false)),
                ("streamConnectionID", Value::Integer(stream_connection)),
            ])]),
        )]);
        let reply = rtsp.request("SETUP", &url, &plist_header, &plist::encode(&stream))?;
        let reply = plist::decode(&reply.body).ok_or("SETUP: the reply could not be read")?;
        let answered = reply
            .get("streams")
            .and_then(Value::array)
            .and_then(<[Value]>::first)
            .ok_or("SETUP: the receiver set no stream up")?;
        let audio = bound("audio")?;
        audio
            .connect(SocketAddr::new(
                remote,
                port_of(answered.get("dataPort"), "data port")?,
            ))
            .map_err(|error| error.to_string())?;
        control
            .connect(SocketAddr::new(
                remote,
                port_of(answered.get("controlPort"), "control port")?,
            ))
            .map_err(|error| error.to_string())?;

        let first_timestamp = session_number.rotate_left(13);
        let sequence = (session_number & 0xFFFF) as u16;
        // A receiver that shows nothing may refuse it; the stream matters,
        // the title does not, so a refusal is let go.
        let _ = rtsp.request(
            "SET_PARAMETER",
            &url,
            &[
                ("Content-Type", now_playing::CONTENT_TYPE.to_owned()),
                (
                    "RTP-Info",
                    format!("seq={sequence};rtptime={first_timestamp}"),
                ),
            ],
            &now_playing::dmap(now_playing),
        );
        if let Some(artwork) = &now_playing.artwork {
            let _ = rtsp.request(
                "SET_PARAMETER",
                &url,
                &[
                    ("Content-Type", now_playing::ARTWORK_TYPE.to_owned()),
                    (
                        "RTP-Info",
                        format!("seq={sequence};rtptime={first_timestamp}"),
                    ),
                ],
                artwork,
            );
        }
        rtsp.request("RECORD", &url, &[], &[])?;
        Ok(Self {
            rtsp,
            url,
            stream_connection,
            _session: session,
            audio,
            control,
            cipher: secure::audio_cipher(&key),
            source: session_number.rotate_right(7),
            sequence,
            first_timestamp,
            timestamp: first_timestamp,
            pending: Vec::with_capacity(FRAMES_PER_PACKET * 4),
            packet: Vec::with_capacity(12 + alac::frame_length(FRAMES_PER_PACKET) + 24),
            started: None,
            packets_sent: 0,
            last_sync: None,
        })
    }

    /// Send interleaved stereo at 44.1 kHz. It waits as real time asks, so
    /// a caller that renders as fast as it can is held to the receiver's pace.
    pub(crate) fn write(&mut self, interleaved: &[f32]) -> Result<(), String> {
        self.pending.extend_from_slice(interleaved);
        let packet_samples = FRAMES_PER_PACKET * 2;
        while self.pending.len() >= packet_samples {
            let started = *self.started.get_or_insert_with(Instant::now);
            let due = (self.packets_sent * FRAMES_PER_PACKET as u64) as f64
                / f64::from(SAMPLE_RATE)
                - LEAD_SECONDS;
            let elapsed = started.elapsed().as_secs_f64();
            if due > elapsed {
                std::thread::sleep(Duration::from_secs_f64(due - elapsed));
            }
            self.sync_if_due(started)?;
            packets::audio_header(
                self.packets_sent == 0,
                self.sequence,
                self.timestamp,
                self.source,
                &mut self.packet,
            );
            alac::uncompressed_frame(&self.pending[..packet_samples], &mut self.packet);
            secure::seal_audio(&self.cipher, self.packets_sent, &mut self.packet);
            self.audio
                .send(&self.packet)
                .map_err(|error| format!("audio could not be sent: {error}"))?;
            self.pending.drain(..packet_samples);
            self.sequence = self.sequence.wrapping_add(1);
            self.timestamp = self.timestamp.wrapping_add(FRAMES_PER_PACKET as u32);
            self.packets_sent += 1;
        }
        Ok(())
    }

    /// A sync packet at the start and once a second: the RTP time that real
    /// time has reached, at NTP time now.
    fn sync_if_due(&mut self, started: Instant) -> Result<(), String> {
        if self
            .last_sync
            .is_some_and(|last| last.elapsed() < Duration::from_secs(1))
        {
            return Ok(());
        }
        let first = self.last_sync.is_none();
        let reached = (started.elapsed().as_secs_f64() * f64::from(SAMPLE_RATE)) as u32;
        let packet = packets::sync_packet(
            first,
            self.first_timestamp.wrapping_add(reached),
            packets::ntp(SystemTime::now()),
        );
        self.control
            .send(&packet)
            .map_err(|error| format!("sync could not be sent: {error}"))?;
        self.last_sync = Some(Instant::now());
        Ok(())
    }
}

impl Drop for Sender {
    fn drop(&mut self) {
        let stream = plist::dictionary([(
            "streams",
            Value::Array(vec![plist::dictionary([
                ("type", Value::Integer(REALTIME)),
                ("streamConnectionID", Value::Integer(self.stream_connection)),
            ])]),
        )]);
        let _ = self.rtsp.request(
            "TEARDOWN",
            &self.url,
            &[(BINARY_PLIST.0, BINARY_PLIST.1.to_owned())],
            &plist::encode(&stream),
        );
        let _ = self.rtsp.request("TEARDOWN", &self.url, &[], &[]);
    }
}
