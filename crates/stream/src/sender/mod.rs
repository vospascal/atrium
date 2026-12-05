//! Stereo to an AirPlay 2 receiver, as a "realtime" stream:
//!
//! 1. transient pairing on the receiver's port, which keys the connection
//!    (`pairing`), then everything on it encrypted (`secure`);
//! 2. SETUP of the session (our clock's port, NTP timing) and connecting to
//!    the receiver's event port;
//! 3. SETUP of the stream: Apple Lossless at 44.1 kHz, 352 frames a packet,
//!    and the key its packets are sealed with;
//! 4. RECORD, then sealed packets over UDP, a sync packet a second on its
//!    control port, and answers to its timing requests;
//! 5. TEARDOWN on drop.
//!
//! The receiver's own volume is never set: it stays where its owner left it.
//! Found on a Denon AVR-X2800H (2026-12-05), which refuses AirPlay 1 (403),
//! refuses AirPlay 1's SETUP even after pairing (520), and plays plain PCM
//! as ticks; `README.md` has the steps that led here.

mod alac;
mod packets;
mod pairing;
mod plist;
mod rtsp;
mod secure;

use std::net::{IpAddr, SocketAddr, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

use chacha20poly1305::ChaCha20Poly1305;
use packets::{FRAMES_PER_PACKET, SAMPLE_RATE};
use plist::Value;
use rtsp::Rtsp;

pub(crate) use packets::SAMPLE_RATE as STREAM_SAMPLE_RATE;

/// How far ahead of real time packets may be sent (s).
const LEAD_SECONDS: f64 = 0.5;

/// RTP payload type of a realtime audio stream.
const REALTIME: i64 = 96;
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
    /// Held open for the stream's life: the receiver's events come on it.
    _events: TcpStream,
    audio: UdpSocket,
    control: UdpSocket,
    cipher: ChaCha20Poly1305,
    timing_running: Arc<AtomicBool>,
    timing: Option<JoinHandle<()>>,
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

impl Sender {
    /// Pair with the receiver at `address` and set a stream up.
    pub(crate) fn open(address: SocketAddr) -> Result<Self, String> {
        let tcp = TcpStream::connect_timeout(&address, Duration::from_secs(5))
            .map_err(|error| format!("could not reach {address}: {error}"))?;
        tcp.set_read_timeout(Some(Duration::from_secs(5)))
            .map_err(|error| error.to_string())?;
        let local = tcp.local_addr().map_err(|error| error.to_string())?.ip();
        let remote = address.ip();
        let mut rtsp = Rtsp::new(tcp);

        let pairing_headers = [
            ("Content-Type", "application/octet-stream".to_owned()),
            ("X-Apple-HKP", "4".to_owned()),
        ];
        let second = rtsp
            .request(
                "POST",
                "/pair-setup",
                &pairing_headers,
                &pairing::first_message(),
            )?
            .body;
        let client = pairing::Client::answer(&second, &random()?)?;
        let fourth = rtsp
            .request("POST", "/pair-setup", &pairing_headers, &client.message)?
            .body;
        let secret = client.finish(&fourth)?;
        rtsp.encrypt(secure::control_keys(&secret));

        let bound = |purpose: &str| {
            UdpSocket::bind(SocketAddr::new(unspecified(local), 0))
                .map_err(|error| format!("no {purpose} port: {error}"))
        };
        let timing_socket = bound("timing")?;
        let timing_port = local_port(&timing_socket)?;
        let timing_running = Arc::new(AtomicBool::new(true));
        let timing = Some(answer_timing(timing_socket, timing_running.clone()));
        let control = bound("control")?;

        let session_number = u32::from_be_bytes(random()?);
        let url = format!("rtsp://{local}/{session_number}");
        let plist_header = [(BINARY_PLIST.0, BINARY_PLIST.1.to_owned())];
        let session = plist::dictionary([
            ("deviceID", Value::String(DEVICE_ID.into())),
            ("macAddress", Value::String(DEVICE_ID.into())),
            ("sessionUUID", Value::String(uuid()?)),
            ("groupUUID", Value::String(uuid()?)),
            ("timingProtocol", Value::String("NTP".into())),
            ("timingPort", Value::Integer(timing_port)),
            ("model", Value::String("Atrium".into())),
            ("name", Value::String("Atrium".into())),
            ("sourceVersion", Value::String("381.13".into())),
            ("isMultiSelectAirPlay", Value::Boolean(true)),
            ("groupContainsGroupLeader", Value::Boolean(false)),
            ("et", Value::Integer(0)),
            // Sent as the set-up the Denon accepted sent them: unused with `et` 0.
            ("ekey", Value::Data(random::<72>()?.to_vec())),
            ("eiv", Value::Data(random::<16>()?.to_vec())),
        ]);
        let reply = rtsp.request("SETUP", &url, &plist_header, &plist::encode(&session))?;
        let reply = plist::decode(&reply.body).ok_or("SETUP: the reply could not be read")?;
        let event_port = port_of(reply.get("eventPort"), "event port")?;
        let events = TcpStream::connect_timeout(
            &SocketAddr::new(remote, event_port),
            Duration::from_secs(5),
        )
        .map_err(|error| format!("could not reach the event port: {error}"))?;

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

        rtsp.request("RECORD", &url, &[], &[])?;
        let first_timestamp = session_number.rotate_left(13);
        Ok(Self {
            rtsp,
            url,
            stream_connection,
            _events: events,
            audio,
            control,
            cipher: secure::audio_cipher(&key),
            timing_running,
            timing,
            source: session_number.rotate_right(7),
            sequence: (session_number & 0xFFFF) as u16,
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
        self.timing_running.store(false, Ordering::Relaxed);
        if let Some(timing) = self.timing.take() {
            let _ = timing.join();
        }
    }
}

/// The any-address of `local`'s family.
fn unspecified(local: IpAddr) -> IpAddr {
    match local {
        IpAddr::V4(_) => IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED),
        IpAddr::V6(_) => IpAddr::V6(std::net::Ipv6Addr::UNSPECIFIED),
    }
}

/// Answer the receiver's timing requests on `socket` until `running` is
/// cleared: it measures our clock against its own with them.
fn answer_timing(socket: UdpSocket, running: Arc<AtomicBool>) -> JoinHandle<()> {
    std::thread::spawn(move || {
        let _ = socket.set_read_timeout(Some(Duration::from_millis(200)));
        let mut request = [0u8; 128];
        while running.load(Ordering::Relaxed) {
            if let Ok((length, from)) = socket.recv_from(&mut request) {
                let received = packets::ntp(SystemTime::now());
                if let Some(reply) = packets::timing_reply(
                    &request[..length],
                    received,
                    packets::ntp(SystemTime::now()),
                ) {
                    let _ = socket.send_to(&reply, from);
                }
            }
        }
    })
}
