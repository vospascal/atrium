//! A connection to a session's control channel: a request line out, a reply
//! line back. `atrium-cli send` and the MCP server's bridged mode both speak
//! it, so the way a reply is waited for and a lost connection is noticed is
//! written once.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::time::Duration;

use serde_json::Value;

/// How long a reply is waited for: the longest a request is allowed (a ten
/// minute capture and the standard minute), and a little over.
const REPLY_WITHIN: Duration = Duration::from_secs(10 * 60 + 90);

/// One connection to `127.0.0.1:<port>`.
pub struct Connection {
    reader: BufReader<TcpStream>,
    writer: TcpStream,
}

impl Connection {
    /// Connect to the session listening on `127.0.0.1:port`.
    pub fn open(port: u16) -> Result<Self, String> {
        let stream = TcpStream::connect(("127.0.0.1", port))
            .map_err(|error| format!("no session is listening on 127.0.0.1:{port}: {error}"))?;
        stream
            .set_read_timeout(Some(REPLY_WITHIN))
            .map_err(|error| error.to_string())?;
        let writer = stream.try_clone().map_err(|error| error.to_string())?;
        Ok(Self {
            reader: BufReader::new(stream),
            writer,
        })
    }

    /// Send `request` and read the one line that answers it, as it came.
    pub fn ask_line(&mut self, request: &Value) -> Result<String, String> {
        writeln!(self.writer, "{request}")
            .map_err(|error| format!("the session closed: {error}"))?;
        let mut line = String::new();
        let read = self
            .reader
            .read_line(&mut line)
            .map_err(|error| format!("no reply: {error}"))?;
        if read == 0 {
            return Err("the session closed the connection".into());
        }
        Ok(line)
    }

    /// Send `request` and read its reply as JSON.
    pub fn ask(&mut self, request: &Value) -> Result<Value, String> {
        let line = self.ask_line(request)?;
        serde_json::from_str(&line).map_err(|error| format!("the reply is not JSON: {error}"))
    }

    /// Whether the session has closed this connection since the last reply:
    /// the app moves its channel to a new engine with every scene and closes
    /// the old connections. A closed connection takes a request without
    /// complaint and fails only when its reply is read, so a client that must
    /// not send twice looks first.
    pub fn is_closed(&self) -> bool {
        let stream = self.reader.get_ref();
        if !self.reader.buffer().is_empty() || stream.set_nonblocking(true).is_err() {
            return true;
        }
        let mut byte = [0u8; 1];
        // Nothing to read is a connection that is open and quiet; a byte, or
        // the end of the stream, is not.
        let closed = match stream.peek(&mut byte) {
            Ok(_) => true,
            Err(error) => error.kind() != std::io::ErrorKind::WouldBlock,
        };
        let _ = stream.set_nonblocking(false);
        closed
    }
}
