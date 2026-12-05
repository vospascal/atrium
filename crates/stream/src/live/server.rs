//! The live stream served over HTTP on the local network: the playlist at
//! [`PLAYLIST_PATH`] and each segment beside it. A connection is kept open
//! for as many requests as the player sends; byte ranges are answered,
//! since Apple's player asks for them.

use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use super::segments::{sequence_of, Segments};

/// Where the playlist is served.
pub(crate) const PLAYLIST_PATH: &str = "/live.m3u8";
/// The longest request head read; anything longer is not a player's.
const MOST_HEAD_BYTES: usize = 16 * 1024;

/// Serving until dropped.
pub(crate) struct Server {
    address: SocketAddr,
    running: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Server {
    /// Serve `segments` on `local`, at a port the system picks.
    pub(crate) fn start(local: IpAddr, segments: Arc<Mutex<Segments>>) -> Result<Self, String> {
        let listener = TcpListener::bind(SocketAddr::new(local, 0))
            .map_err(|error| format!("could not serve the stream: {error}"))?;
        let address = listener.local_addr().map_err(|error| error.to_string())?;
        listener
            .set_nonblocking(true)
            .map_err(|error| error.to_string())?;
        let running = Arc::new(AtomicBool::new(true));
        let thread = {
            let running = running.clone();
            std::thread::Builder::new()
                .name("atrium-live-server".into())
                .spawn(move || {
                    while running.load(Ordering::Relaxed) {
                        match listener.accept() {
                            Ok((connection, _)) => {
                                let (segments, running) = (segments.clone(), running.clone());
                                std::thread::spawn(move || serve(connection, &segments, &running));
                            }
                            Err(_) => std::thread::sleep(Duration::from_millis(20)),
                        }
                    }
                })
                .map_err(|error| error.to_string())?
        };
        Ok(Self {
            address,
            running,
            thread: Some(thread),
        })
    }

    /// The playlist's URL.
    pub(crate) fn url(&self) -> String {
        format!("http://{}{PLAYLIST_PATH}", self.address)
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// A request's method, path and byte range.
#[derive(Debug, PartialEq)]
struct Request {
    method: String,
    path: String,
    range: Option<(u64, Option<u64>)>,
}

/// Answer requests on `connection` until the player hangs up, goes quiet,
/// or the server stops.
fn serve(mut connection: TcpStream, segments: &Mutex<Segments>, running: &AtomicBool) {
    let _ = connection.set_read_timeout(Some(Duration::from_secs(10)));
    let mut received = Vec::new();
    let mut buffer = [0u8; 4096];
    while running.load(Ordering::Relaxed) {
        while let Some((request, used)) = take_request(&received) {
            received.drain(..used);
            if std::env::var_os("ATRIUM_AIRPLAY_DEBUG").is_some() {
                eprintln!(
                    "served: {} {} {:?}",
                    request.method, request.path, request.range
                );
            }
            if connection.write_all(&answer(&request, segments)).is_err() {
                return;
            }
        }
        if received.len() > MOST_HEAD_BYTES {
            return;
        }
        match connection.read(&mut buffer) {
            Ok(0) | Err(_) => return,
            Ok(length) => received.extend_from_slice(&buffer[..length]),
        }
    }
}

/// A whole request head off the front of `received`, and its length.
fn take_request(received: &[u8]) -> Option<(Request, usize)> {
    let end = received
        .windows(4)
        .position(|window| window == b"\r\n\r\n")?;
    let head = String::from_utf8_lossy(&received[..end]);
    let mut lines = head.split("\r\n");
    let mut first = lines.next()?.split_whitespace();
    let (method, target) = (first.next()?.to_owned(), first.next()?);
    let path = target.split('?').next().unwrap_or(target).to_owned();
    let range = lines
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.trim().eq_ignore_ascii_case("range"))
        .and_then(|(_, value)| parse_range(value.trim()));
    Some((
        Request {
            method,
            path,
            range,
        },
        end + 4,
    ))
}

/// `bytes=first-last` (last optional).
fn parse_range(value: &str) -> Option<(u64, Option<u64>)> {
    let (first, last) = value.strip_prefix("bytes=")?.split_once('-')?;
    Some((first.parse().ok()?, last.parse().ok()))
}

/// The reply to `request`, whole.
fn answer(request: &Request, segments: &Mutex<Segments>) -> Vec<u8> {
    let body = {
        let Ok(segments) = segments.lock() else {
            return status_only(500, "Internal Server Error");
        };
        if request.path == PLAYLIST_PATH {
            Some((
                "application/vnd.apple.mpegurl",
                Arc::new(segments.playlist().into_bytes()),
            ))
        } else {
            sequence_of(&request.path)
                .and_then(|sequence| segments.segment(sequence))
                .map(|segment| ("audio/ac3", segment))
        }
    };
    let Some((content_type, body)) = body else {
        return status_only(404, "Not Found");
    };
    let length = body.len() as u64;
    let (status, first, last) = match request.range {
        Some((first, last)) if first < length => (
            "206 Partial Content",
            first,
            last.unwrap_or(length - 1).min(length - 1),
        ),
        Some(_) => return status_only(416, "Range Not Satisfiable"),
        None => ("200 OK", 0, length.saturating_sub(1)),
    };
    let sent = if length == 0 { 0 } else { last - first + 1 };
    let mut reply = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {sent}\r\n\
         Accept-Ranges: bytes\r\nCache-Control: no-cache\r\n"
    );
    if request.range.is_some() {
        reply.push_str(&format!("Content-Range: bytes {first}-{last}/{length}\r\n"));
    }
    reply.push_str("\r\n");
    let mut reply = reply.into_bytes();
    if request.method != "HEAD" && sent > 0 {
        reply.extend_from_slice(&body[first as usize..=last as usize]);
    }
    reply
}

fn status_only(code: u16, reason: &str) -> Vec<u8> {
    format!("HTTP/1.1 {code} {reason}\r\nContent-Length: 0\r\n\r\n").into_bytes()
}

#[cfg(test)]
mod tests {
    use super::super::segments::FRAMES_PER_SEGMENT;
    use super::*;

    fn stream_with_one_segment() -> Mutex<Segments> {
        let mut segments = Segments::default();
        for _ in 0..FRAMES_PER_SEGMENT {
            segments.push(&[0x0B, 0x77, 1, 2]);
        }
        Mutex::new(segments)
    }

    fn get(path: &str, range: Option<&str>) -> Request {
        let range_line = range.map_or(String::new(), |range| format!("Range: {range}\r\n"));
        let head = format!("GET {path} HTTP/1.1\r\nHost: x\r\n{range_line}\r\n");
        take_request(head.as_bytes()).expect("whole").0
    }

    #[test]
    fn the_playlist_is_served() {
        let reply = String::from_utf8(answer(
            &get(PLAYLIST_PATH, None),
            &stream_with_one_segment(),
        ))
        .unwrap();
        assert!(reply.starts_with("HTTP/1.1 200 OK\r\n"), "{reply}");
        assert!(reply.contains("application/vnd.apple.mpegurl"));
        assert!(reply.ends_with("segment-0.ac3\n"));
    }

    #[test]
    fn a_range_of_a_segment_is_served() {
        let reply = answer(
            &get("/segment-0.ac3", Some("bytes=0-1")),
            &stream_with_one_segment(),
        );
        let text = String::from_utf8_lossy(&reply);
        assert!(
            text.starts_with("HTTP/1.1 206 Partial Content\r\n"),
            "{text}"
        );
        assert!(text.contains("Content-Length: 2\r\n"));
        assert!(reply.ends_with(b"ID"));
    }

    #[test]
    fn what_is_not_there_is_not_found() {
        let reply = answer(&get("/segment-9.ac3", None), &stream_with_one_segment());
        assert!(reply.starts_with(b"HTTP/1.1 404"));
    }

    #[test]
    fn requests_on_one_connection_are_read_one_at_a_time() {
        let both = b"GET /a HTTP/1.1\r\n\r\nGET /b HTTP/1.1\r\n\r\n";
        let (first, used) = take_request(both).unwrap();
        assert_eq!(first.path, "/a");
        assert_eq!(take_request(&both[used..]).unwrap().0.path, "/b");
        assert_eq!(take_request(b"GET /a HTTP/1.1\r\n"), None);
    }
}
