//! A small RTSP client: a request and its reply on one TCP connection,
//! encrypted once pairing has keyed it.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpStream;

use super::secure::Direction;

/// A reply: its status code, headers (names in lower case) and body.
#[derive(Debug, PartialEq)]
pub(crate) struct Reply {
    pub(crate) status: u16,
    pub(crate) headers: BTreeMap<String, String>,
    pub(crate) body: Vec<u8>,
}

/// The sender's identity on every request. The user agent is an AirPlay
/// sender's: the Denon set up streams for it (2026-12-05), and receivers
/// may judge a sender by it.
const IDENTITY: &str = "User-Agent: AirPlay/381.13\r\nDACP-ID: 41545249554D0001\r\n\
                        Active-Remote: 1986535575\r\n";

/// The request's bytes: method, URL, the sequence number, the sender's
/// identity, `headers`, and `body` with its length.
pub(crate) fn request_bytes(
    protocol: &str,
    method: &str,
    url: &str,
    sequence: u32,
    headers: &[(&str, String)],
    body: &[u8],
) -> Vec<u8> {
    let mut text = format!("{method} {url} {protocol}\r\nCSeq: {sequence}\r\n");
    if headers
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case("User-Agent"))
    {
        text.extend(
            IDENTITY
                .split_inclusive("\r\n")
                .filter(|line| !line.starts_with("User-Agent")),
        );
    } else {
        text.push_str(IDENTITY);
    }
    for (name, value) in headers {
        text.push_str(&format!("{name}: {value}\r\n"));
    }
    text.push_str(&format!("Content-Length: {}\r\n\r\n", body.len()));
    let mut bytes = text.into_bytes();
    bytes.extend_from_slice(body);
    bytes
}

/// A request or reply off the front of `plain`, or `None` until it has
/// arrived whole: its first line, headers (names in lower case) and body.
pub(crate) fn take_message(
    plain: &mut Vec<u8>,
) -> Option<(String, BTreeMap<String, String>, Vec<u8>)> {
    let end = plain.windows(4).position(|window| window == b"\r\n\r\n")?;
    let head = String::from_utf8_lossy(&plain[..end]).into_owned();
    let mut lines = head.split("\r\n");
    let first = lines.next()?.to_owned();
    let headers: BTreeMap<String, String> = lines
        .filter_map(|line| {
            let (name, value) = line.split_once(':')?;
            Some((name.trim().to_ascii_lowercase(), value.trim().to_owned()))
        })
        .collect();
    let length = headers
        .get("content-length")
        .and_then(|length| length.parse::<usize>().ok())
        .unwrap_or(0);
    if plain.len() < end + 4 + length {
        return None;
    }
    let body = plain[end + 4..end + 4 + length].to_vec();
    plain.drain(..end + 4 + length);
    Some((first, headers, body))
}

/// A whole reply off the front of `plain`, or `None` until it has arrived.
pub(crate) fn take_reply(plain: &mut Vec<u8>) -> Option<Reply> {
    let (first, headers, body) = take_message(plain)?;
    let status = first.split_whitespace().nth(1)?.parse().ok()?;
    Some(Reply {
        status,
        headers,
        body,
    })
}

/// One connection, counting its requests.
pub(crate) struct Rtsp {
    stream: TcpStream,
    sequence: u32,
    /// (ours, theirs) once paired.
    keys: Option<(Direction, Direction)>,
    sealed: Vec<u8>,
    plain: Vec<u8>,
}

impl Rtsp {
    pub(crate) fn new(stream: TcpStream) -> Self {
        Self {
            stream,
            sequence: 0,
            keys: None,
            sealed: Vec::new(),
            plain: Vec::new(),
        }
    }

    /// Encrypt everything from here on.
    pub(crate) fn encrypt(&mut self, keys: (Direction, Direction)) {
        self.keys = Some(keys);
    }

    /// Send a request and read its reply; a reply that is not 200 is an
    /// error naming the method.
    pub(crate) fn request(
        &mut self,
        method: &str,
        url: &str,
        headers: &[(&str, String)],
        body: &[u8],
    ) -> Result<Reply, String> {
        self.exchange("RTSP/1.0", method, url, headers, body)
    }

    /// The same as an HTTP/1.1 request: an AirPlay video input takes its
    /// playback requests (`/play`, `/playback-info`) as HTTP on the same
    /// connection.
    pub(crate) fn http(
        &mut self,
        method: &str,
        url: &str,
        headers: &[(&str, String)],
        body: &[u8],
    ) -> Result<Reply, String> {
        self.exchange("HTTP/1.1", method, url, headers, body)
    }

    fn exchange(
        &mut self,
        protocol: &str,
        method: &str,
        url: &str,
        headers: &[(&str, String)],
        body: &[u8],
    ) -> Result<Reply, String> {
        self.sequence += 1;
        let mut bytes = request_bytes(protocol, method, url, self.sequence, headers, body);
        if let Some((ours, _)) = &mut self.keys {
            bytes = ours.seal(&bytes);
        }
        self.stream
            .write_all(&bytes)
            .map_err(|error| format!("{method}: {error}"))?;
        let reply = loop {
            if let Some(reply) = take_reply(&mut self.plain) {
                break reply;
            }
            let mut chunk = [0u8; 4096];
            let read = self
                .stream
                .read(&mut chunk)
                .map_err(|error| format!("{method}: {error}"))?;
            if read == 0 {
                return Err(format!("{method}: the receiver closed the connection"));
            }
            match &mut self.keys {
                Some((_, theirs)) => {
                    self.sealed.extend_from_slice(&chunk[..read]);
                    theirs
                        .open(&mut self.sealed, &mut self.plain)
                        .map_err(|error| format!("{method}: {error}"))?;
                }
                None => self.plain.extend_from_slice(&chunk[..read]),
            }
        };
        if reply.status != 200 {
            return Err(format!(
                "{method} {url}: the receiver answered {}",
                reply.status
            ));
        }
        Ok(reply)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_counts_and_says_its_body_length() {
        let bytes = request_bytes(
            "RTSP/1.0",
            "POST",
            "/pair-setup",
            3,
            &[("X-Apple-HKP", "4".into())],
            &[0, 1, 0],
        );
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.starts_with("POST /pair-setup RTSP/1.0\r\nCSeq: 3\r\n"));
        assert!(text.contains("X-Apple-HKP: 4\r\nContent-Length: 3\r\n\r\n"));
        assert!(bytes.ends_with(&[0, 1, 0]));
    }

    /// The Denon AVR-X2800H's reply to the first pair-setup (2026-12-05),
    /// arriving in two pieces.
    #[test]
    fn a_reply_waits_for_its_whole_body() {
        let mut plain =
            b"RTSP/1.0 200 OK\r\nContent-Length: 4\r\nServer: AirTunes/366.0\r\nCSeq: 1\r\n\r\nab"
                .to_vec();
        assert_eq!(take_reply(&mut plain), None);
        plain.extend_from_slice(b"cdRTSP");
        let reply = take_reply(&mut plain).expect("a reply");
        assert_eq!(reply.status, 200);
        assert_eq!(reply.headers["server"], "AirTunes/366.0");
        assert_eq!(reply.body, b"abcd");
        assert_eq!(plain, b"RTSP", "the next reply's start is kept");
    }
}
