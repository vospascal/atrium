//! An AirPlay 2 session, as audio and video both open one after pairing:
//! SETUP with our clock's port (NTP timing, answered from a thread of our
//! own), then a connection to the receiver's event port, encrypted with
//! keys of its own, on which the receiver sends requests and we answer each
//! (an unanswered receiver may wait on us).

use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime};

use super::plist::{self, Value};
use super::rtsp::{take_message, Rtsp};
use super::secure::{event_keys, Direction};
use super::{local_port, packets, port_of, random, uuid, BINARY_PLIST, DEVICE_ID};

/// A session set up on a paired connection; dropping it stops answering
/// the receiver's clock and its events.
pub(crate) struct Session {
    /// The session's RTSP URL.
    pub(crate) url: String,
    /// Its random number, from which stream numbers are drawn.
    pub(crate) number: u32,
    running: Arc<AtomicBool>,
    timing: Option<JoinHandle<()>>,
    events: Option<JoinHandle<()>>,
    pushed: Arc<Mutex<Pushed>>,
}

/// What the receiver last told us on the event connection about a queued
/// item's playback.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Pushed {
    /// Its last `playbackState`: `loading`, `playing`, `paused` or `stopped`.
    pub(crate) state: Option<String>,
    /// The error it reported, if it gave up.
    pub(crate) error: Option<String>,
}

impl Session {
    /// SETUP a session on `rtsp` (paired with `secret` and encrypted), from
    /// `local` to the receiver at `remote`.
    pub(crate) fn set_up(
        rtsp: &mut Rtsp,
        secret: &[u8],
        local: IpAddr,
        remote: IpAddr,
    ) -> Result<Self, String> {
        let timing_socket = UdpSocket::bind(SocketAddr::new(unspecified(local), 0))
            .map_err(|error| format!("no timing port: {error}"))?;
        let timing_port = local_port(&timing_socket)?;
        let running = Arc::new(AtomicBool::new(true));
        let timing = Some(answer_timing(timing_socket, running.clone()));

        let number = u32::from_be_bytes(random()?);
        let url = format!("rtsp://{local}/{number}");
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
        let header = [(BINARY_PLIST.0, BINARY_PLIST.1.to_owned())];
        let reply = rtsp.request("SETUP", &url, &header, &plist::encode(&session))?;
        let reply = plist::decode(&reply.body).ok_or("SETUP: the reply could not be read")?;
        let event_port = port_of(reply.get("eventPort"), "event port")?;
        let events = TcpStream::connect_timeout(
            &SocketAddr::new(remote, event_port),
            Duration::from_secs(5),
        )
        .map_err(|error| format!("could not reach the event port: {error}"))?;
        let pushed = Arc::new(Mutex::new(Pushed::default()));
        let events = Some(answer_events(
            events,
            event_keys(secret),
            running.clone(),
            pushed.clone(),
        ));
        Ok(Self {
            url,
            number,
            running,
            timing,
            events,
            pushed,
        })
    }

    /// What the receiver last pushed about playback.
    pub(crate) fn pushed(&self) -> Pushed {
        self.pushed
            .lock()
            .map(|pushed| pushed.clone())
            .unwrap_or_default()
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
        for thread in [self.timing.take(), self.events.take()]
            .into_iter()
            .flatten()
        {
            let _ = thread.join();
        }
    }
}

/// The any-address of `local`'s family.
pub(crate) fn unspecified(local: IpAddr) -> IpAddr {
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

/// Answer every request the receiver sends on `events` with 200, keeping
/// what it says about playback in `pushed`, until `running` is cleared or
/// it hangs up. `ATRIUM_AIRPLAY_DEBUG` prints them.
fn answer_events(
    mut events: TcpStream,
    (mut ours, mut theirs): (Direction, Direction),
    running: Arc<AtomicBool>,
    pushed: Arc<Mutex<Pushed>>,
) -> JoinHandle<()> {
    std::thread::spawn(move || {
        let debug = std::env::var_os("ATRIUM_AIRPLAY_DEBUG").is_some();
        let _ = events.set_read_timeout(Some(Duration::from_millis(200)));
        let (mut sealed, mut plain) = (Vec::new(), Vec::new());
        let mut buffer = [0u8; 4096];
        while running.load(Ordering::Relaxed) {
            match events.read(&mut buffer) {
                Ok(0) => return,
                Ok(length) => sealed.extend_from_slice(&buffer[..length]),
                Err(error)
                    if matches!(
                        error.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    continue
                }
                Err(_) => return,
            }
            if theirs.open(&mut sealed, &mut plain).is_err() {
                return;
            }
            while let Some((first, headers, body)) = take_message(&mut plain) {
                let event = nested(&body);
                if debug {
                    match &event {
                        Some(event) => eprintln!("event: {first} {event:?}"),
                        None => eprintln!("event: {first} ({} bytes)", body.len()),
                    }
                }
                if let (Some(event), Ok(mut pushed)) = (event, pushed.lock()) {
                    remember(&event, &mut pushed);
                }
                let reply = event_reply(&first, headers.get("cseq").map(String::as_str));
                if events.write_all(&ours.seal(reply.as_bytes())).is_err() {
                    return;
                }
            }
        }
    })
}

/// The command a receiver's event carries, nested as a plist in
/// `params.data`; notices such as `updateInfo` carry none.
fn nested(body: &[u8]) -> Option<Value> {
    match plist::decode(body)?.get("params")?.get("data")? {
        Value::Data(data) => plist::decode(data),
        _ => None,
    }
}

/// Keep what `event` says about playback in `pushed`.
fn remember(event: &Value, pushed: &mut Pushed) {
    let text = |key: &str| match event.get(key) {
        Some(Value::String(text)) => Some(text.clone()),
        _ => None,
    };
    match text("type").as_deref() {
        Some("playbackState") => pushed.state = text("name"),
        Some("error") => pushed.error = Some(format!("{:?}", event.get("error"))),
        _ => {}
    }
}

/// 200 to a receiver's request whose first line is `first`, in its own
/// protocol and with its sequence number.
fn event_reply(first: &str, sequence: Option<&str>) -> String {
    let protocol = first.rsplit(' ').next().unwrap_or("RTSP/1.0");
    let mut reply = format!("{protocol} 200 OK\r\nContent-Length: 0\r\n");
    if let Some(sequence) = sequence {
        reply.push_str(&format!("CSeq: {sequence}\r\n"));
    }
    reply.push_str("\r\n");
    reply
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A state push comes as a plist inside the event's `params.data`.
    #[test]
    fn a_pushed_playback_state_is_kept() {
        let inner = plist::dictionary([
            ("type", Value::String("playbackState".into())),
            ("name", Value::String("playing".into())),
        ]);
        let body = plist::encode(&plist::dictionary([(
            "params",
            plist::dictionary([("data", Value::Data(plist::encode(&inner)))]),
        )]));
        let mut pushed = Pushed::default();
        remember(&nested(&body).expect("nested"), &mut pushed);
        assert_eq!(pushed.state.as_deref(), Some("playing"));
        let notice = plist::encode(&plist::dictionary([(
            "type",
            Value::String("updateInfo".into()),
        )]));
        assert_eq!(nested(&notice), None);
    }

    #[test]
    fn an_event_is_answered_in_its_own_protocol_and_sequence() {
        assert_eq!(
            event_reply("POST /command RTSP/1.0", Some("7")),
            "RTSP/1.0 200 OK\r\nContent-Length: 0\r\nCSeq: 7\r\n\r\n"
        );
        assert_eq!(
            event_reply("POST /event HTTP/1.1", None),
            "HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n"
        );
    }
}
